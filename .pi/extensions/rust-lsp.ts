/**
 * Rust LSP extension: rust-analyzer queries as Pi tools, plus one writer, `rust_code_action`,
 * which lists and applies rust-analyzer's assists (the editor's lightbulb).
 *
 * One rust-analyzer process per workspace root, started on the first tool call and
 * stopped on session_shutdown. Positions are 1-based (as in editors and compiler
 * output); LSP's 0-based, UTF-16 positions never leak to the model. Results come back
 * as compact text (outlines, `path:line:col` hits), not raw LSP JSON, whose ranges and
 * empty fields cost twenty times the tokens of what the model reads.
 *
 * After every successful edit/write of a `.rs` file, the result also carries that
 * edit's errors: rust-analyzer's own (syntax, resolution, types) and rustc's from the
 * cargo check a save triggers. Agents otherwise met a typo only at `cargo test`.
 * The same server answers both, so the check is shared, not a second `cargo check`
 * fighting rust-analyzer's for the target-dir lock.
 *
 * `rust_code_action` is named outside `rust_lsp_*` on purpose: read-only agents (scout)
 * take `rust_lsp_*` by glob, and this one writes files.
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
/** An edit result waits this long for a cold index before giving up on its diagnostics. */
const EDIT_INDEX_TIMEOUT_MS = 90_000;
/** The cargo check after an edit: a cold workspace check takes ~15 s here. */
const EDIT_CHECK_TIMEOUT_MS = 120_000;
const EDIT_MAX_ERRORS = 20;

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
  /** Counts flycheck begins, so a save can tell its own check from one already running. */
  private checksBegun = 0;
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
            // Edits come back in the resolved action and this extension applies them;
            // the server never pushes one (applyEdit false).
            workspace: {
              configuration: true,
              workspaceFolders: true,
              applyEdit: false,
              workspaceEdit: { documentChanges: true },
            },
            textDocument: {
              codeAction: {
                codeActionLiteralSupport: {
                  codeActionKind: {
                    valueSet: ["", "quickfix", "refactor", "refactor.extract", "refactor.inline", "refactor.rewrite", "source", "source.organizeImports"],
                  },
                },
                dataSupport: true,
                resolveSupport: { properties: ["edit"] },
              },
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

  /** Every document's pushed diagnostics: cargo check's land here, for any file an edit broke. */
  allPushed(): [string, unknown[]][] {
    return [...this.pushedDiagnostics.entries()];
  }

  /**
   * Tells the server the document was saved, which starts cargo check, and waits for that
   * check to finish. Returns false when no check started or it outran the timeout, so the
   * caller can say its rustc errors may be stale.
   */
  async saveAndCheck(uri: string, timeoutMs: number, signal?: AbortSignal): Promise<boolean> {
    const begunBefore = this.checksBegun;
    this.notify("textDocument/didSave", { textDocument: { uri } });
    const deadline = Date.now() + timeoutMs;
    // rust-analyzer starts the check right after a save; a check that never begins means
    // checkOnSave is off or the save was coalesced into one already running.
    const beginBy = Date.now() + 5_000;
    for (;;) {
      if (this.dead) throw this.dead;
      if (signal?.aborted) return false;
      const begun = this.checksBegun > begunBefore;
      if (begun && this.checking.size === 0) break;
      if (!begun && this.checking.size === 0 && Date.now() >= beginBy) return false;
      const remaining = deadline - Date.now();
      if (remaining <= 0) return false;
      await new Promise<void>((resolve) => {
        const wake = () => {
          clearTimeout(timer);
          signal?.removeEventListener("abort", wake);
          this.readyWaiters.delete(wake);
          resolve();
        };
        const timer = setTimeout(wake, begun ? remaining : Math.min(remaining, 250));
        this.readyWaiters.add(wake);
        signal?.addEventListener("abort", wake, { once: true });
      });
    }
    // The last publishDiagnostics can trail the progress end by a moment.
    await new Promise((resolve) => setTimeout(resolve, 150));
    return true;
  }

  /**
   * Waits until indexing is done (and, for diagnostics, no cargo check is running).
   * An empty answer from a server that is still indexing looks like a real "no results",
   * so callers must wait here first; on timeout this throws instead of returning.
   */
  async whenReady(needsCheck: boolean, signal?: AbortSignal, timeoutMs = READY_TIMEOUT_MS): Promise<void> {
    const deadline = Date.now() + timeoutMs;
    while (!this.isReady(needsCheck)) {
      if (this.dead) throw this.dead;
      if (signal?.aborted) throw new Error("request was cancelled");
      const remaining = deadline - Date.now();
      if (remaining <= 0) {
        throw new Error(
          `rust-analyzer is still ${this.busyReason(needsCheck)} after ${timeoutMs / 1000}s, so results would be incomplete; try again shortly`,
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
      if (kind === "begin") {
        this.checking.add(token);
        this.checksBegun++;
      }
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
      "workspace/applyEdit": () => ({
        applied: false,
        failureReason: "rust-lsp applies edits only from a resolved code action",
      }),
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

// LSP shapes, only the fields the formatters read.
type Position = { line: number; character: number };
type Range = { start: Position; end: Position };
type Location = { uri: string; range: Range };
type LocationLink = { targetUri: string; targetSelectionRange: Range };
type DocumentSymbol = { name: string; detail?: string; kind: number; range: Range; children?: DocumentSymbol[] };
type SymbolInformation = { name: string; kind: number; location: { uri: string; range?: Range }; containerName?: string };
type Diagnostic = {
  range: Range;
  severity?: number;
  code?: string | number;
  source?: string;
  message: string;
  relatedInformation?: { location: Location; message: string }[];
};

const SYMBOL_KINDS = [
  "", "file", "mod", "namespace", "package", "class", "fn", "property", "field", "constructor",
  "enum", "trait", "fn", "variable", "const", "string", "number", "boolean", "array",
  // rust-analyzer reports impl blocks as Object (19).
  "impl", "key", "null", "variant", "struct", "event", "operator", "type",
];
const SEVERITIES = ["", "error", "warning", "info", "hint"];

/**
 * What a codemode script gets instead of the text: flat records, 1-based, paths
 * relative to the root. Flat on purpose: verbose LSP JSON cost 31-34k chars where
 * the outline lines cost a tenth (session audit, Dec 2026).
 */
const Hit = Type.Object({
  path: Type.String(),
  line: Type.Integer({ description: "1-based start line." }),
  col: Type.Optional(Type.Integer({ description: "1-based UTF-16 column." })),
  end: Type.Optional(Type.Integer({ description: "1-based end line of the item (outlines)." })),
  kind: Type.Optional(Type.String()),
  name: Type.Optional(Type.String()),
  detail: Type.Optional(Type.String({ description: "Signature or type." })),
  container: Type.Optional(Type.String()),
  depth: Type.Optional(Type.Integer({ description: "Nesting in the outline, 0 at the top." })),
  source: Type.Optional(Type.String({ description: "The trimmed source line at the hit." })),
});
type Hit = Static<typeof Hit>;
const hitsSchema = Type.Object({ count: Type.Integer(), hits: Type.Array(Hit) });
const hoverSchema = Type.Object({ text: Type.String() });
const DiagnosticItem = Type.Object({
  line: Type.Integer(),
  col: Type.Integer(),
  severity: Type.String(),
  code: Type.Optional(Type.String()),
  message: Type.String(),
});
const diagnosticsSchema = Type.Object({ count: Type.Integer(), diagnostics: Type.Array(DiagnosticItem) });
const codeActionSchema = Type.Object({
  actions: Type.Array(Type.Object({ title: Type.String(), kind: Type.Optional(Type.String()) }), {
    description: "The actions offered at the position.",
  }),
  applied: Type.Optional(Type.String({ description: "Title of the action applied, when one was." })),
  files: Type.Array(Type.Object({ path: Type.String(), edits: Type.Integer() }), {
    description: "Files the applied action changed, with how many text edits each.",
  }),
});

type TextEdit = { range: Range; newText: string };
type WorkspaceEdit = {
  changes?: Record<string, TextEdit[]>;
  documentChanges?: ({ textDocument: { uri: string }; edits: TextEdit[] } | { kind: string })[];
};
type CodeAction = {
  title: string;
  kind?: string;
  edit?: WorkspaceEdit;
  data?: unknown;
  command?: { command: string };
  disabled?: { reason: string };
};

function overlaps(a: Range, b: Range): boolean {
  const before = (x: Position, y: Position) => x.line < y.line || (x.line === y.line && x.character < y.character);
  return !before(a.end, b.start) && !before(b.end, a.start);
}

/**
 * Applies LSP text edits to a document's text. Positions are UTF-16, as JS strings are,
 * so a character offset is a string index. Edits at the same position keep their order.
 */
function applyTextEdits(text: string, edits: TextEdit[]): string {
  const starts = [0];
  for (let i = 0; i < text.length; i++) if (text.charCodeAt(i) === 10) starts.push(i + 1);
  const offset = (p: Position) =>
    Math.min((starts[p.line] ?? text.length) + p.character, text.length);
  const spans = edits
    .map((edit, index) => ({ from: offset(edit.range.start), to: offset(edit.range.end), text: edit.newText, index }))
    .sort((a, b) => b.from - a.from || b.index - a.index);
  let out = text;
  let limit = Number.POSITIVE_INFINITY;
  for (const span of spans) {
    if (span.to > limit) throw new Error("the action's edits overlap");
    out = out.slice(0, span.from) + span.text + out.slice(span.to);
    limit = span.from;
  }
  return out;
}

type Answer<D> = { text: string; data: D };
const hitsAnswer = (text: string, hits: Hit[]): Answer<Static<typeof hitsSchema>> => ({
  text,
  data: { count: hits.length, hits },
});

function kindName(kind: number): string {
  return SYMBOL_KINDS[kind] || `kind${kind}`;
}

/** 1-based line span, collapsed to one number when the item sits on one line. */
function span(range: Range): string {
  const start = range.start.line + 1;
  const end = range.end.line + 1;
  return start === end ? `${start}` : `${start}-${end}`;
}

function where(uri: string, root: string, position: Position): string {
  return `${relativeUri(uri, root)}:${position.line + 1}:${position.character + 1}`;
}

/** Drops the kind word where the name already says it (`impl Tick`), else prefixes it. */
function label(kind: number, name: string): string {
  const word = kindName(kind);
  return name.startsWith(`${word} `) ? name : `${word} ${name}`;
}

/** `fn name(args) -> ret` for functions, `kind name  detail` for the rest. */
function describe(symbol: DocumentSymbol): string {
  const detail = symbol.detail?.replace(/\s+/g, " ").replace(/\( /g, "(").replace(/,? \)/g, ")");
  if (detail?.startsWith("fn(")) return `fn ${symbol.name}${detail.slice(2)}`;
  return detail ? `${label(symbol.kind, symbol.name)}  ${detail}` : label(symbol.kind, symbol.name);
}

/**
 * An indented outline, one line per item: the span is what a `read` with offset/limit
 * needs, the detail is the signature or type.
 */
function formatDocumentSymbols(value: unknown, file: string): Answer<Static<typeof hitsSchema>> {
  const symbols = (value ?? []) as (DocumentSymbol | SymbolInformation)[];
  if (symbols.length === 0) return hitsAnswer("No symbols.", []);
  const lines: string[] = [];
  const hits: Hit[] = [];
  const walk = (list: DocumentSymbol[], depth: number) => {
    for (const symbol of list) {
      lines.push(`${"  ".repeat(depth)}${span(symbol.range).padEnd(9)} ${describe(symbol)}`);
      const detail = symbol.detail?.replace(/\s+/g, " ").trim();
      hits.push({
        path: file,
        line: symbol.range.start.line + 1,
        end: symbol.range.end.line + 1,
        kind: kindName(symbol.kind),
        name: symbol.name,
        ...(detail ? { detail } : {}),
        depth,
      });
      walk(symbol.children ?? [], depth + 1);
    }
  };
  const first = symbols[0];
  if (first && "location" in first) {
    // Flat SymbolInformation: nesting comes only as a container name.
    for (const symbol of symbols as SymbolInformation[]) {
      const at = symbol.location.range ? span(symbol.location.range) : "?";
      const container = symbol.containerName ? `  (in ${symbol.containerName})` : "";
      lines.push(`${at.padEnd(9)} ${label(symbol.kind, symbol.name)}${container}`);
      const range = symbol.location.range;
      hits.push({
        path: file,
        line: (range?.start.line ?? -1) + 1,
        ...(range ? { end: range.end.line + 1 } : {}),
        kind: kindName(symbol.kind),
        name: symbol.name,
        ...(symbol.containerName ? { container: symbol.containerName } : {}),
      });
    }
  } else {
    walk(symbols as DocumentSymbol[], 0);
  }
  return hitsAnswer(lines.join("\n"), hits);
}

function formatWorkspaceSymbols(value: unknown, root: string): Answer<Static<typeof hitsSchema>> {
  const symbols = (value ?? []) as SymbolInformation[];
  if (symbols.length === 0) return hitsAnswer("No symbols.", []);
  const hits: Hit[] = [];
  const text = symbols
    .map((symbol) => {
      const file = relativeUri(symbol.location.uri, root);
      const range = symbol.location.range;
      const at = range ? `${file}:${range.start.line + 1}` : file;
      const container = symbol.containerName ? `  (in ${symbol.containerName})` : "";
      hits.push({
        path: file,
        line: (range?.start.line ?? -1) + 1,
        ...(range ? { col: range.start.character + 1 } : {}),
        kind: kindName(symbol.kind),
        name: symbol.name,
        ...(symbol.containerName ? { container: symbol.containerName } : {}),
      });
      return `${at}  ${label(symbol.kind, symbol.name)}${container}`;
    })
    .join("\n");
  return hitsAnswer(text, hits);
}

/** `path:line:col  source line`, like rg, so the hits read without opening each file. */
async function formatLocations(value: unknown, root: string): Promise<Answer<Static<typeof hitsSchema>>> {
  const raw = (value == null ? [] : Array.isArray(value) ? value : [value]) as (Location | LocationLink)[];
  const locations = raw
    .map((entry) => ("targetUri" in entry ? { uri: entry.targetUri, range: entry.targetSelectionRange } : entry))
    .sort(
      (a, b) =>
        a.uri.localeCompare(b.uri) ||
        a.range.start.line - b.range.start.line ||
        a.range.start.character - b.range.start.character,
    );
  if (locations.length === 0) return hitsAnswer("No locations.", []);

  const files = new Map<string, string[] | undefined>();
  const lines: string[] = [];
  const hits: Hit[] = [];
  for (const { uri, range } of locations) {
    if (!files.has(uri)) {
      try {
        files.set(uri, (await readFile(fileURLToPath(uri), "utf8")).split("\n"));
      } catch {
        files.set(uri, undefined);
      }
    }
    const source = files.get(uri)?.[range.start.line]?.trim();
    lines.push(source ? `${where(uri, root, range.start)}  ${source}` : where(uri, root, range.start));
    hits.push({
      path: relativeUri(uri, root),
      line: range.start.line + 1,
      col: range.start.character + 1,
      ...(source ? { source } : {}),
    });
  }
  const count = locations.length === 1 ? "" : `${locations.length} locations in ${files.size} file${files.size === 1 ? "" : "s"}\n`;
  return hitsAnswer(count + lines.join("\n"), hits);
}

function formatHover(value: unknown): Answer<Static<typeof hoverSchema>> {
  const contents = (value as { contents?: unknown } | null)?.contents;
  const text = (entry: unknown): string =>
    typeof entry === "string" ? entry : ((entry as { value?: string } | null)?.value ?? "");
  const parts = Array.isArray(contents) ? contents.map(text) : [text(contents)];
  const out = parts.filter((part) => part.trim() !== "").join("\n\n").trim();
  return { text: out || "No hover information.", data: { text: out } };
}

function formatDiagnostics(value: unknown, root: string): Answer<Static<typeof diagnosticsSchema>> {
  const diagnostics = (value ?? []) as Diagnostic[];
  if (diagnostics.length === 0) return { text: "No diagnostics.", data: { count: 0, diagnostics: [] } };
  const lines: string[] = [];
  const items: Static<typeof DiagnosticItem>[] = [];
  for (const diagnostic of diagnostics) {
    const severity = SEVERITIES[diagnostic.severity ?? 1] || "error";
    const code = diagnostic.code === undefined ? "" : `[${diagnostic.code}]`;
    const { line, character } = diagnostic.range.start;
    items.push({
      line: line + 1,
      col: character + 1,
      severity,
      ...(diagnostic.code === undefined ? {} : { code: String(diagnostic.code) }),
      message: diagnostic.message,
    });
    const [first, ...rest] = diagnostic.message.split("\n");
    lines.push(`${line + 1}:${character + 1}  ${severity}${code}  ${first}`);
    for (const more of rest) if (more.trim() !== "") lines.push(`    ${more}`);
    for (const related of diagnostic.relatedInformation ?? []) {
      lines.push(`    ${where(related.location.uri, root, related.location.range.start)}  ${related.message}`);
    }
  }
  return { text: lines.join("\n"), data: { count: items.length, diagnostics: items } };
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

async function truncateResult(output: string): Promise<string> {
  const truncated = truncateHead(output, { maxBytes: DEFAULT_MAX_BYTES, maxLines: DEFAULT_MAX_LINES });
  if (!truncated.truncated) return output;

  // The model gets the head plus the path of the full text, so it can page through with read.
  const directory = await mkdtemp(path.join(tmpdir(), "pi-rust-lsp-"));
  const fullPath = path.join(directory, "result.txt");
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

  function defineTool<T extends TSchema, O extends TSchema>(tool: {
    name: string;
    /** The shape of `structuredContent`, what a codemode script gets. */
    outputSchema: O;
    description: string;
    promptSnippet: string;
    promptGuidelines: string[];
    parameters: T;
    /** Diagnostics also wait for cargo check, which runs after indexing. */
    needsCheck?: boolean;
    /** The text the model reads, already formatted, and the data a script reads. */
    run: (client: RustAnalyzer, params: Static<T>, signal?: AbortSignal) => Promise<Answer<Static<O>>>;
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
      outputSchema: tool.outputSchema,
      async execute(_toolCallId, params, signal, _onUpdate, ctx) {
        try {
          const client = await clientFor(ctx.cwd);
          await client.whenReady(tool.needsCheck === true, signal);
          // pi validates arguments against the schema before execute, so they are a Static<T>;
          // pi's registerTool is typed against typebox, which cannot see this schema's type.
          const answer = await tool.run(client, params as Static<T>, signal);
          return {
            content: [{ type: "text", text: await truncateResult(answer.text) }],
            details: undefined,
            structuredContent: answer.data,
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
    outputSchema: hitsSchema,
    async run(client, params, signal) {
      const uri = await openFile(client, params.file);
      const value = await client.request(
        "textDocument/definition",
        { textDocument: { uri }, position: toPosition(params) },
        { signal },
      );
      return formatLocations(value, client.root);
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
    outputSchema: hitsSchema,
    async run(client, params, signal) {
      const uri = await openFile(client, params.file);
      const value = await client.request(
        "textDocument/references",
        {
          textDocument: { uri },
          position: toPosition(params),
          context: { includeDeclaration: true },
        },
        { signal },
      );
      return formatLocations(value, client.root);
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
    outputSchema: hoverSchema,
    async run(client, params, signal) {
      const uri = await openFile(client, params.file);
      return formatHover(
        await client.request("textDocument/hover", { textDocument: { uri }, position: toPosition(params) }, { signal }),
      );
    },
  });

  defineTool({
    name: "rust_lsp_document_symbols",
    description:
      "Outline a Rust source file: one line per item, indented by nesting, with its 1-based line span, kind, name and signature or type.",
    promptSnippet: "List the items declared in a Rust file via rust-analyzer",
    promptGuidelines: [
      "Use rust_lsp_document_symbols for an outline of a Rust file's items before reading it in full.",
    ],
    parameters: fileSchema,
    outputSchema: hitsSchema,
    async run(client, params, signal) {
      const uri = await openFile(client, params.file);
      return formatDocumentSymbols(
        await client.request("textDocument/documentSymbol", { textDocument: { uri } }, { signal }),
        relativeUri(uri, client.root),
      );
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
    outputSchema: hitsSchema,
    async run(client, params, signal) {
      return formatWorkspaceSymbols(
        await client.request("workspace/symbol", { query: params.query }, { signal }),
        client.root,
      );
    },
  });

  defineTool({
    name: "rust_lsp_diagnostics",
    needsCheck: true,
    description:
      "Get current rust-analyzer diagnostics for a Rust source file (compiler and analysis errors/warnings).",
    promptSnippet: "Get current rustc and rust-analyzer diagnostics for a Rust file",
    promptGuidelines: [
      "Edit and write results on a .rs file already list the errors that edit left (rust-analyzer and cargo check); fix them before moving on. Use rust_lsp_diagnostics for a file you didn't just edit, or for its warnings.",
    ],
    parameters: fileSchema,
    outputSchema: diagnosticsSchema,
    async run(client, params, signal) {
      const uri = await openFile(client, params.file);
      try {
        const report = (await client.request(
          "textDocument/diagnostic",
          { textDocument: { uri } },
          { signal },
        )) as { items?: unknown[] } | null;
        return formatDiagnostics(report?.items ?? [], client.root);
      } catch (error) {
        // Servers without pull diagnostics only push them; report what has arrived.
        if (client.alive && signal?.aborted !== true) return formatDiagnostics(client.pushed(uri), client.root);
        throw error;
      }
    },
  });

  defineTool({
    name: "rust_code_action",
    description:
      "List or apply rust-analyzer's code actions (assists and quick fixes) at a Rust source position or selection. " +
      "Without title: lists the actions offered there. With title: applies that action's edits to disk " +
      "(exact title, or a substring matching one action). Positions are 1-based; character is a UTF-16 column. " +
      "Line numbers shift after an apply: find the next site again before the next call. " +
      "No cargo check runs after an apply; check once after a batch.",
    promptSnippet: "List or apply rust-analyzer assists (e.g. replace a qualified path with a use)",
    promptGuidelines: [
      "Use rust_code_action for a refactor rust-analyzer offers as an assist (import a path, inline, extract, fill match arms) instead of hand edits; list first, then apply by title.",
    ],
    parameters: Type.Object({
      ...positionSchema.properties,
      endLine: Type.Optional(Type.Integer({ minimum: 1, description: "1-based end line of a selection." })),
      endCharacter: Type.Optional(Type.Integer({ minimum: 1, description: "1-based end column of a selection." })),
      title: Type.Optional(Type.String({ description: "The action to apply; omit to list." })),
    }),
    outputSchema: codeActionSchema,
    async run(client, params, signal) {
      const uri = await openFile(client, params.file);
      const start = toPosition(params);
      const end =
        params.endLine === undefined
          ? start
          : toPosition({ line: params.endLine, character: params.endCharacter ?? params.character });
      const range = { start, end };
      // Quick fixes are offered only for the diagnostics the request names.
      const diagnostics = (client.pushed(uri) as Diagnostic[]).filter((d) => overlaps(d.range, range));
      const raw = (await client.request(
        "textDocument/codeAction",
        { textDocument: { uri }, range, context: { diagnostics, triggerKind: 1 } },
        { signal },
      )) as (CodeAction | { title: string; command: string })[] | null;
      // A bare Command (command is a string) has no edit to apply.
      const offered = (raw ?? []).filter((a): a is CodeAction => typeof a.command !== "string" && !("disabled" in a && a.disabled));
      const actions = offered.map((a) => ({ title: a.title, ...(a.kind ? { kind: a.kind } : {}) }));
      const listing = actions.map((a) => `${a.title}${a.kind ? `  [${a.kind}]` : ""}`).join("\n");

      if (params.title === undefined) {
        return {
          text: actions.length === 0 ? "No code actions here." : listing,
          data: { actions, files: [] },
        };
      }

      const wanted = params.title;
      const exact = offered.filter((a) => a.title === wanted);
      const matches = exact.length > 0 ? exact : offered.filter((a) => a.title.includes(wanted));
      if (matches.length === 0) {
        throw new Error(`no action matches "${wanted}" here; offered:\n${listing || "(none)"}`);
      }
      if (new Set(matches.map((a) => a.title)).size > 1) {
        throw new Error(`"${wanted}" matches several actions:\n${matches.map((a) => a.title).join("\n")}`);
      }
      let action = matches[0] as CodeAction;
      if (!action.edit && action.data !== undefined) {
        action = (await client.request("codeAction/resolve", action, { signal })) as CodeAction;
      }
      if (!action.edit) {
        throw new Error(`"${action.title}" resolves to a command, not an edit; rust_code_action applies only edits`);
      }

      const perFile = new Map<string, TextEdit[]>();
      for (const [fileUri, edits] of Object.entries(action.edit.changes ?? {})) {
        perFile.set(fileUri, [...(perFile.get(fileUri) ?? []), ...edits]);
      }
      for (const change of action.edit.documentChanges ?? []) {
        if ("kind" in change) {
          throw new Error(`"${action.title}" creates, renames or deletes a file (${change.kind}); not supported`);
        }
        perFile.set(change.textDocument.uri, [...(perFile.get(change.textDocument.uri) ?? []), ...change.edits]);
      }

      // Read every target first, so a bad path fails before any file is written.
      const targets: { file: string; text: string; edits: TextEdit[] }[] = [];
      for (const [fileUri, edits] of perFile) {
        const file = await resolveRustFile(client.root, fileURLToPath(fileUri));
        targets.push({ file, text: applyTextEdits(await readFile(file, "utf8"), edits), edits });
      }
      const files: { path: string; edits: number }[] = [];
      for (const target of targets) {
        await writeFile(target.file, target.text, "utf8");
        await client.sync(target.file);
        files.push({ path: path.relative(client.root, target.file), edits: target.edits.length });
      }
      return {
        text: `Applied "${action.title}":\n${files.map((f) => `${f.path} (${f.edits} edit${f.edits === 1 ? "" : "s"})`).join("\n")}`,
        data: { actions, applied: action.title, files },
      };
    },
  });

  /** Absolute path of a `.rs` file an edit/write touched, or undefined for anything else. */
  function editedRustFile(event: { toolName: string; input: unknown }, cwd: string): string | undefined {
    if (event.toolName !== "edit" && event.toolName !== "write") return undefined;
    const input = event.input as { path?: unknown } | null;
    if (typeof input?.path !== "string") return undefined;
    const file = path.resolve(cwd, input.path.replace(/^@/, ""));
    return path.extname(file) === ".rs" ? file : undefined;
  }

  // Start (or reuse) the server as soon as a Rust edit is requested, so the first
  // edit's diagnostics do not wait on a cold start plus a full index.
  pi.on("tool_call", (event, ctx) => {
    if (editedRustFile(event, ctx.cwd)) clientFor(ctx.cwd).catch(() => undefined);
  });

  // Edits run in parallel; one save-and-check at a time keeps each result's
  // diagnostics tied to the tree its edit left.
  let editChain: Promise<unknown> = Promise.resolve();

  pi.on("tool_result", async (event, ctx) => {
    if (event.isError) return;
    const file = editedRustFile(event, ctx.cwd);
    if (!file) return;
    const run = editChain.then(() => diagnoseEdit(file, ctx.cwd, ctx.signal));
    editChain = run.catch(() => undefined);
    let text: string | undefined;
    try {
      text = await run;
    } catch (error) {
      text = `(rust diagnostics unavailable: ${error instanceof Error ? error.message : String(error)})`;
    }
    if (!text) return;
    return { content: [...event.content, { type: "text" as const, text: `\n${text}` }] };
  });

  /**
   * Errors after an edit: rust-analyzer's native ones for the file, then rustc's from the
   * cargo check the save starts, across the workspace, since a changed signature breaks
   * its callers. Warnings are left to the check gate: mid-edit, unused imports are noise.
   * Returns undefined when the edit left no errors.
   */
  async function diagnoseEdit(file: string, cwd: string, signal?: AbortSignal): Promise<string | undefined> {
    const client = await clientFor(cwd);
    try {
      await client.whenReady(false, signal, EDIT_INDEX_TIMEOUT_MS);
    } catch {
      return "(rust diagnostics skipped: rust-analyzer is still indexing; run rust_lsp_diagnostics shortly)";
    }
    let uri: string;
    try {
      uri = await client.sync(await resolveRustFile(client.root, file));
    } catch {
      return undefined; // Outside the workspace or gone: not ours to check.
    }

    const native = await client
      .request("textDocument/diagnostic", { textDocument: { uri } }, { signal })
      .then((report) => ((report as { items?: Diagnostic[] } | null)?.items ?? []))
      .catch(() => [] as Diagnostic[]);
    const checked = await client.saveAndCheck(uri, EDIT_CHECK_TIMEOUT_MS, signal);

    const byFile = new Map<string, Diagnostic[]>();
    const add = (fileUri: string, list: Diagnostic[]) => {
      const kept = byFile.get(fileUri) ?? [];
      for (const d of list) {
        if ((d.severity ?? 1) !== 1) continue;
        // rust-analyzer and rustc word the same error differently; position and code match.
        const key = (x: Diagnostic) =>
          `${x.range.start.line}:${x.range.start.character}:${x.code ?? x.message.split("\n")[0]}`;
        if (!kept.some((k) => key(k) === key(d))) kept.push(d);
      }
      if (kept.length > 0) byFile.set(fileUri, kept);
    };
    // rustc's wording first: it carries the notes ("expected due to this").
    add(uri, client.pushed(uri) as Diagnostic[]);
    add(uri, native);
    for (const [other, list] of client.allPushed()) if (other !== uri) add(other, list as Diagnostic[]);

    const stale = checked ? "" : " (cargo check did not finish in time; rustc errors may be missing)";
    if (byFile.size === 0) return stale ? `(rust diagnostics: no errors so far${stale})` : undefined;

    const lines: string[] = [];
    let shown = 0;
    let total = 0;
    // The edited file first: its errors are the ones this edit most likely caused.
    const files = [uri, ...[...byFile.keys()].filter((k) => k !== uri)].filter((k) => byFile.has(k));
    for (const fileUri of files) {
      const list = byFile.get(fileUri) ?? [];
      total += list.length;
      if (shown >= EDIT_MAX_ERRORS) continue;
      const take = list.slice(0, EDIT_MAX_ERRORS - shown);
      shown += take.length;
      lines.push(`${relativeUri(fileUri, client.root)}:`);
      for (const line of formatDiagnostics(take, client.root).text.split("\n")) lines.push(`  ${line}`);
    }
    if (total > shown) lines.push(`… ${total - shown} more errors (rust_lsp_diagnostics FILE lists a file's)`);
    return `Rust errors after this edit${stale}:\n${lines.join("\n")}`;
  }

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
