/**
 * Rust LSP extension: read-only rust-analyzer queries as Pi tools.
 *
 * One rust-analyzer process per workspace root, started on the first tool call and
 * stopped on session_shutdown. Positions are 1-based (as in editors and compiler
 * output); LSP's 0-based, UTF-16 positions never leak to the model. Results come back
 * as JSON with file URIs rewritten to workspace-relative paths.
 */

import { spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import { mkdtemp, readFile, realpath, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import {
  DEFAULT_MAX_BYTES,
  DEFAULT_MAX_LINES,
  formatSize,
  truncateHead,
  type ExtensionAPI,
} from "@earendil-works/pi-coding-agent";
import { Type, type Static, type TSchema } from "typebox";

const QUERY_TIMEOUT_MS = 60_000;
const STARTUP_TIMEOUT_MS = 120_000;
const SHUTDOWN_GRACE_MS = 1_500;
/** How long a tool call waits for indexing before reporting it as still in progress. */
const READY_TIMEOUT_MS = 180_000;

type RequestOptions = { timeoutMs?: number; signal?: AbortSignal };

type PendingRequest = {
  resolve: (value: unknown) => void;
  reject: (error: Error) => void;
};

type OpenDocument = { version: number; text: string };

/** Minimal JSON-RPC 2.0 over stdio with LSP `Content-Length` framing. */
class RustAnalyzer {
  readonly root: string;
  private readonly child: ChildProcessWithoutNullStreams;
  private buffer: Buffer = Buffer.alloc(0);
  private nextId = 1;
  private readonly pending = new Map<number, PendingRequest>();
  private readonly documents = new Map<string, OpenDocument>();
  private readonly pushedDiagnostics = new Map<string, unknown[]>();
  private stderrTail = "";
  private dead?: Error;
  // Readiness: rust-analyzer says when indexing is done (quiescent) and reports each cargo check.
  private quiescent = false;
  // cargo check starts shortly after indexing ends, so diagnostics also need a check
  // that finished after the latest quiescence; a check still running counts as busy.
  private checkedSinceQuiescent = false;
  private readonly checking = new Set<string>();
  private readonly readyWaiters = new Set<() => void>();

  private constructor(root: string, child: ChildProcessWithoutNullStreams) {
    this.root = root;
    this.child = child;
  }

  static async start(root: string): Promise<RustAnalyzer> {
    const child = spawn("rust-analyzer", [], { cwd: root, stdio: "pipe" });
    const client = new RustAnalyzer(root, child);

    child.stdout.on("data", (chunk: Buffer) => client.receive(chunk));
    child.stderr.on("data", (chunk: Buffer) => {
      client.stderrTail = (client.stderrTail + chunk.toString("utf8")).slice(-2_000);
    });
    child.stdin.on("error", (error) => client.die(new Error(`stdin failed: ${error.message}`)));
    child.on("error", (error) => client.die(new Error(`could not start rust-analyzer: ${error.message}`)));
    child.on("exit", (code, signal) => {
      const detail = client.stderrTail.trim();
      client.die(
        new Error(`rust-analyzer exited (${signal ?? code})${detail ? `: ${detail.slice(-500)}` : ""}`),
      );
    });

    const rootUri = pathToFileURL(root).href;
    try {
      await client.request(
        "initialize",
        {
          processId: process.pid,
          rootUri,
          workspaceFolders: [{ uri: rootUri, name: path.basename(root) }],
          capabilities: {
            general: { positionEncodings: ["utf-16"] },
            workspace: { configuration: true, workspaceFolders: true, applyEdit: false },
            textDocument: {
              definition: { linkSupport: true },
              references: {},
              hover: { contentFormat: ["markdown", "plaintext"] },
              documentSymbol: { hierarchicalDocumentSymbolSupport: true },
              diagnostic: {},
              publishDiagnostics: { relatedInformation: true, versionSupport: true },
            },
            window: { workDoneProgress: true },
            experimental: { serverStatusNotification: true },
          },
          trace: "off",
        },
        { timeoutMs: STARTUP_TIMEOUT_MS },
      );
      client.notify("initialized", {});
    } catch (error) {
      await client.stop();
      throw error;
    }
    return client;
  }

  get alive(): boolean {
    return this.dead === undefined;
  }

  /** Sends the current file contents to the server, opening or updating the document as needed. */
  async sync(absolutePath: string): Promise<string> {
    const uri = pathToFileURL(absolutePath).href;
    const text = await readFile(absolutePath, "utf8");
    const previous = this.documents.get(uri);
    if (!previous) {
      this.documents.set(uri, { version: 1, text });
      this.notify("textDocument/didOpen", {
        textDocument: { uri, languageId: "rust", version: 1, text },
      });
    } else if (previous.text !== text) {
      const version = previous.version + 1;
      this.documents.set(uri, { version, text });
      this.notify("textDocument/didChange", {
        textDocument: { uri, version },
        contentChanges: [{ text }],
      });
    }
    return uri;
  }

  /** Diagnostics the server pushed for a document, used when pull diagnostics are unsupported. */
  pushed(uri: string): unknown[] {
    return this.pushedDiagnostics.get(uri) ?? [];
  }

  /**
   * Waits until indexing is done (and, for diagnostics, no cargo check is running).
   * An empty answer from a server that is still indexing looks like a real "no results",
   * so callers must wait here first; on timeout this throws instead of returning.
   */
  async whenReady(needsCheck: boolean, signal?: AbortSignal): Promise<void> {
    const deadline = Date.now() + READY_TIMEOUT_MS;
    while (!this.isReady(needsCheck)) {
      if (this.dead) throw this.dead;
      if (signal?.aborted) throw new Error("request was cancelled");
      const remaining = deadline - Date.now();
      if (remaining <= 0) {
        throw new Error(
          `rust-analyzer is still ${this.busyReason(needsCheck)} after ${READY_TIMEOUT_MS / 1000}s, so results would be incomplete; try again shortly`,
        );
      }
      await new Promise<void>((resolve) => {
        const wake = () => {
          clearTimeout(timer);
          signal?.removeEventListener("abort", wake);
          this.readyWaiters.delete(wake);
          resolve();
        };
        const timer = setTimeout(wake, remaining);
        this.readyWaiters.add(wake);
        signal?.addEventListener("abort", wake, { once: true });
      });
    }
  }

  private isReady(needsCheck: boolean): boolean {
    if (!this.quiescent) return false;
    return !needsCheck || (this.checkedSinceQuiescent && this.checking.size === 0);
  }

  private busyReason(needsCheck: boolean): string {
    if (!this.quiescent) return "indexing";
    if (this.checking.size > 0) return "running cargo check";
    return needsCheck ? "waiting for cargo check" : "busy";
  }

  private wakeWaiters(): void {
    for (const wake of [...this.readyWaiters]) wake();
  }

  request(method: string, params: unknown, options: RequestOptions = {}): Promise<unknown> {
    const { timeoutMs = QUERY_TIMEOUT_MS, signal } = options;
    if (this.dead) return Promise.reject(this.dead);
    if (signal?.aborted) return Promise.reject(new Error(`${method} was cancelled`));

    const id = this.nextId++;
    return new Promise<unknown>((resolve, reject) => {
      const settle = (finish: () => void) => {
        clearTimeout(timer);
        signal?.removeEventListener("abort", onAbort);
        this.pending.delete(id);
        finish();
      };
      const cancel = (reason: string) => {
        settle(() => reject(new Error(reason)));
        this.safeNotify("$/cancelRequest", { id });
      };
      const timer = setTimeout(() => cancel(`${method} timed out after ${timeoutMs / 1000}s`), timeoutMs);
      const onAbort = () => cancel(`${method} was cancelled`);

      this.pending.set(id, {
        resolve: (value) => settle(() => resolve(value)),
        reject: (error) => settle(() => reject(error)),
      });
      signal?.addEventListener("abort", onAbort, { once: true });
      try {
        this.write({ jsonrpc: "2.0", id, method, params });
      } catch (error) {
        settle(() => reject(error instanceof Error ? error : new Error(String(error))));
      }
    });
  }

  async stop(): Promise<void> {
    if (!this.dead) {
      try {
        await this.request("shutdown", null, { timeoutMs: 2_000 });
        this.notify("exit", null);
      } catch {
        // A wedged server is killed below; shutdown is best effort.
      }
    }
    if (this.child.exitCode === null && this.child.signalCode === null) {
      const exited = new Promise<void>((resolve) => this.child.once("exit", () => resolve()));
      const grace = new Promise<void>((resolve) => setTimeout(resolve, SHUTDOWN_GRACE_MS));
      await Promise.race([exited, grace]);
      if (this.child.exitCode === null && this.child.signalCode === null) this.child.kill();
    }
    this.die(new Error("rust-analyzer was stopped"));
  }

  private notify(method: string, params: unknown): void {
    this.write({ jsonrpc: "2.0", method, params });
  }

  private safeNotify(method: string, params: unknown): void {
    try {
      this.notify(method, params);
    } catch {
      // The server may already be gone; the pending request has been rejected anyway.
    }
  }

  private write(message: Record<string, unknown>): void {
    if (this.dead) throw this.dead;
    const body = Buffer.from(JSON.stringify(message), "utf8");
    this.child.stdin.write(Buffer.concat([Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, "ascii"), body]));
  }

  private die(error: Error): void {
    if (this.dead) return;
    this.dead = error;
    for (const entry of [...this.pending.values()]) entry.reject(error);
    this.pending.clear();
    this.wakeWaiters();
  }

  private receive(chunk: Buffer): void {
    this.buffer = Buffer.concat([this.buffer, chunk]);
    for (;;) {
      const headerEnd = this.buffer.indexOf("\r\n\r\n");
      if (headerEnd < 0) return;
      const header = this.buffer.subarray(0, headerEnd).toString("ascii");
      const match = /(?:^|\r\n)Content-Length:\s*(\d+)/i.exec(header);
      if (!match) {
        this.die(new Error("rust-analyzer sent a frame without Content-Length"));
        return;
      }
      const length = Number(match[1]);
      const bodyStart = headerEnd + 4;
      if (this.buffer.length < bodyStart + length) return;
      const body = this.buffer.subarray(bodyStart, bodyStart + length);
      this.buffer = this.buffer.subarray(bodyStart + length);
      try {
        this.handle(JSON.parse(body.toString("utf8")));
      } catch (error) {
        this.die(new Error(`could not parse rust-analyzer message: ${String(error)}`));
        return;
      }
    }
  }

  private handle(message: any): void {
    const hasMethod = typeof message.method === "string";

    // Response to one of our requests.
    if (!hasMethod && typeof message.id === "number") {
      const entry = this.pending.get(message.id);
      if (!entry) return;
      if (message.error) {
        entry.reject(new Error(`LSP error ${message.error.code ?? ""}: ${message.error.message ?? "request failed"}`));
      } else {
        entry.resolve(message.result);
      }
      return;
    }

    if (!hasMethod) return;

    // Server-to-client request: answer it so rust-analyzer does not block on us.
    if (message.id !== undefined) {
      this.answerServerRequest(message.id, message.method, message.params);
      return;
    }

    if (message.method === "experimental/serverStatus") {
      const quiescent = message.params?.quiescent === true;
      if (quiescent && !this.quiescent) this.checkedSinceQuiescent = false;
      this.quiescent = quiescent;
      this.wakeWaiters();
      return;
    }

    if (message.method === "$/progress" && String(message.params?.token ?? "").includes("flycheck")) {
      const token = String(message.params.token);
      const kind = message.params?.value?.kind;
      if (kind === "begin") this.checking.add(token);
      if (kind === "end") {
        this.checking.delete(token);
        this.checkedSinceQuiescent = true;
      }
      this.wakeWaiters();
      return;
    }

    if (message.method === "textDocument/publishDiagnostics") {
      this.pushedDiagnostics.set(message.params?.uri, message.params?.diagnostics ?? []);
    }
  }

  private answerServerRequest(id: number | string, method: string, params: any): void {
    const rootUri = pathToFileURL(this.root).href;
    const answers: Record<string, () => unknown> = {
      // Null means "use defaults": this extension is read-only and sets no server config.
      "workspace/configuration": () => (params?.items ?? []).map(() => null),
      "workspace/workspaceFolders": () => [{ uri: rootUri, name: path.basename(this.root) }],
      "workspace/applyEdit": () => ({ applied: false, failureReason: "rust-lsp is read-only" }),
      "window/workDoneProgress/create": () => null,
      "client/registerCapability": () => null,
      "client/unregisterCapability": () => null,
    };
    const answer = Object.hasOwn(answers, method) ? answers[method] : undefined;
    const reply = answer
      ? { jsonrpc: "2.0", id, result: answer() }
      : { jsonrpc: "2.0", id, error: { code: -32601, message: `unsupported method: ${method}` } };
    try {
      this.write(reply);
    } catch {
      // Dead server: nothing to answer.
    }
  }
}

/** Converts LSP results to what the model reads: 1-based positions, relative paths. */
function normalize(value: unknown, root: string): unknown {
  if (Array.isArray(value)) return value.map((entry) => normalize(entry, root));
  if (!value || typeof value !== "object") return value;

  const record = value as Record<string, unknown>;
  const isPosition = typeof record.line === "number" && typeof record.character === "number";
  const out: Record<string, unknown> = {};
  for (const [key, entry] of Object.entries(record)) {
    if (typeof entry === "string" && /uri$/i.test(key) && entry.startsWith("file:")) {
      out[key] = relativeUri(entry, root);
    } else if (isPosition && (key === "line" || key === "character") && typeof entry === "number") {
      out[key] = entry + 1;
    } else {
      out[key] = normalize(entry, root);
    }
  }
  return out;
}

function relativeUri(uri: string, root: string): string {
  try {
    const relative = path.relative(root, fileURLToPath(uri));
    if (relative === "") return ".";
    if (relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) return uri;
    return relative;
  } catch {
    return uri;
  }
}

async function formatResult(value: unknown, root: string): Promise<string> {
  const output = JSON.stringify(normalize(value, root), null, 2) ?? "null";
  const truncated = truncateHead(output, { maxBytes: DEFAULT_MAX_BYTES, maxLines: DEFAULT_MAX_LINES });
  if (!truncated.truncated) return output;

  // The model gets the head plus the path of the full JSON, so it can page through with read.
  const directory = await mkdtemp(path.join(tmpdir(), "pi-rust-lsp-"));
  const fullPath = path.join(directory, "result.json");
  await writeFile(fullPath, output, "utf8");
  return [
    truncated.content,
    "",
    `[Output truncated: showing ${truncated.outputLines} of ${truncated.totalLines} lines ` +
      `(${formatSize(truncated.outputBytes)} of ${formatSize(truncated.totalBytes)}). Full result: ${fullPath}]`,
  ].join("\n");
}

/** Resolves a model-supplied path to a Rust file that lies inside the workspace root. */
async function resolveRustFile(root: string, input: string): Promise<string> {
  const file = await realpath(path.resolve(root, input.replace(/^@/, "")));
  const relative = path.relative(root, file);
  if (relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new Error("file must be inside the workspace");
  }
  if (path.extname(file) !== ".rs") throw new Error("file must be a Rust source file (.rs)");
  if (!(await stat(file)).isFile()) throw new Error("path must refer to a file");
  return file;
}

const fileSchema = Type.Object({
  file: Type.String({ description: "Rust source path relative to the workspace root, or an absolute path inside it." }),
});

const positionSchema = Type.Object({
  file: Type.String({ description: "Rust source path relative to the workspace root, or an absolute path inside it." }),
  line: Type.Integer({ minimum: 1, description: "1-based source line." }),
  character: Type.Integer({ minimum: 1, description: "1-based UTF-16 column; tabs count as one character." }),
});

export default function rustLspExtension(pi: ExtensionAPI) {
  // One server per workspace root; a failed start is dropped so the next call retries.
  let session: { root: string; client: Promise<RustAnalyzer> } | undefined;

  async function clientFor(cwd: string): Promise<RustAnalyzer> {
    const root = await realpath(cwd);
    if (session?.root === root) {
      try {
        const client = await session.client;
        if (client.alive) return client;
      } catch {
        // Fall through and start a fresh server.
      }
    }
    const previous = session;
    session = undefined;
    if (previous) await previous.client.then((client) => client.stop(), () => undefined);

    const starting = RustAnalyzer.start(root);
    session = { root, client: starting };
    starting.catch(() => {
      if (session?.client === starting) session = undefined;
    });
    return starting;
  }

  async function openFile(client: RustAnalyzer, file: string): Promise<string> {
    return client.sync(await resolveRustFile(client.root, file));
  }

  function defineTool<T extends TSchema>(tool: {
    name: string;
    description: string;
    promptSnippet: string;
    promptGuidelines: string[];
    parameters: T;
    /** Diagnostics also wait for cargo check, which runs after indexing. */
    needsCheck?: boolean;
    run: (client: RustAnalyzer, params: Static<T>, signal?: AbortSignal) => Promise<unknown>;
  }) {
    pi.registerTool<T>({
      name: tool.name,
      label: tool.name.replaceAll("_", " "),
      // Declared to the model: as codemode-only tools no builder ever called
      // them (pi transcripts, Dec 2026) and rg filled the gap.
      exposure: "direct",
      description: tool.description,
      promptSnippet: tool.promptSnippet,
      promptGuidelines: tool.promptGuidelines,
      parameters: tool.parameters,
      async execute(_toolCallId, params, signal, _onUpdate, ctx) {
        try {
          const client = await clientFor(ctx.cwd);
          await client.whenReady(tool.needsCheck === true, signal);
          // pi validates arguments against the schema before execute, so they are a Static<T>;
          // pi's registerTool is typed against typebox, which cannot see this schema's type.
          const value = await tool.run(client, params as Static<T>, signal);
          return {
            content: [{ type: "text", text: await formatResult(value, client.root) }],
            details: undefined,
          };
        } catch (error) {
          throw new Error(`Rust LSP failed: ${error instanceof Error ? error.message : String(error)}`);
        }
      },
    });
  }

  defineTool({
    name: "rust_lsp_definition",
    description:
      "Find the definition of the symbol at a Rust source position. Positions are 1-based; character is a UTF-16 column.",
    promptSnippet: "Jump to the definition of a Rust symbol via rust-analyzer",
    promptGuidelines: [
      "Use rust_lsp_definition to find where a Rust symbol is defined instead of grepping for its name.",
    ],
    parameters: positionSchema,
    async run(client, params, signal) {
      const uri = await openFile(client, params.file);
      return client.request(
        "textDocument/definition",
        { textDocument: { uri }, position: toPosition(params) },
        { signal },
      );
    },
  });

  defineTool({
    name: "rust_lsp_references",
    description:
      "Find references to the symbol at a Rust source position, including its declaration. Positions are 1-based; character is a UTF-16 column.",
    promptSnippet: "Find all references to a Rust symbol via rust-analyzer",
    promptGuidelines: [
      "Use rust_lsp_references to list every use of a Rust symbol before renaming or changing its signature.",
    ],
    parameters: positionSchema,
    async run(client, params, signal) {
      const uri = await openFile(client, params.file);
      return client.request(
        "textDocument/references",
        {
          textDocument: { uri },
          position: toPosition(params),
          context: { includeDeclaration: true },
        },
        { signal },
      );
    },
  });

  defineTool({
    name: "rust_lsp_hover",
    description:
      "Get rust-analyzer hover information for the symbol at a Rust source position. Positions are 1-based; character is a UTF-16 column.",
    promptSnippet: "Get the type and docs of a Rust symbol via rust-analyzer",
    promptGuidelines: [
      "Use rust_lsp_hover to read the inferred type and docs of a Rust expression or binding at a known position.",
    ],
    parameters: positionSchema,
    async run(client, params, signal) {
      const uri = await openFile(client, params.file);
      return client.request("textDocument/hover", { textDocument: { uri }, position: toPosition(params) }, { signal });
    },
  });

  defineTool({
    name: "rust_lsp_document_symbols",
    description: "List symbols declared in a Rust source file, including their ranges and nesting.",
    promptSnippet: "List the items declared in a Rust file via rust-analyzer",
    promptGuidelines: [
      "Use rust_lsp_document_symbols for an outline of a Rust file's items before reading it in full.",
    ],
    parameters: fileSchema,
    async run(client, params, signal) {
      const uri = await openFile(client, params.file);
      return client.request("textDocument/documentSymbol", { textDocument: { uri } }, { signal });
    },
  });

  defineTool({
    name: "rust_lsp_workspace_symbols",
    description: "Search Rust workspace symbols by name using rust-analyzer.",
    promptSnippet: "Search Rust symbols across the workspace by name via rust-analyzer",
    promptGuidelines: [
      "Use rust_lsp_workspace_symbols to locate a Rust type or function by name across the whole workspace.",
    ],
    parameters: Type.Object({
      query: Type.String({ description: "Symbol name or partial name to search for." }),
    }),
    async run(client, params, signal) {
      return client.request("workspace/symbol", { query: params.query }, { signal });
    },
  });

  defineTool({
    name: "rust_lsp_diagnostics",
    needsCheck: true,
    description:
      "Get current rust-analyzer diagnostics for a Rust source file (compiler and analysis errors/warnings).",
    promptSnippet: "Get current rustc and rust-analyzer diagnostics for a Rust file",
    promptGuidelines: [
      "Use rust_lsp_diagnostics to check a Rust file for compile errors and warnings after editing it.",
    ],
    parameters: fileSchema,
    async run(client, params, signal) {
      const uri = await openFile(client, params.file);
      try {
        const report = (await client.request(
          "textDocument/diagnostic",
          { textDocument: { uri } },
          { signal },
        )) as { items?: unknown[] } | null;
        return report?.items ?? [];
      } catch (error) {
        // Servers without pull diagnostics only push them; report what has arrived.
        if (client.alive && signal?.aborted !== true) return client.pushed(uri);
        throw error;
      }
    },
  });

  pi.on("session_shutdown", async () => {
    const current = session;
    session = undefined;
    if (!current) return;
    await current.client.then((client) => client.stop(), () => undefined);
  });
}

function toPosition(params: { line: number; character: number }) {
  return { line: params.line - 1, character: params.character - 1 };
}
