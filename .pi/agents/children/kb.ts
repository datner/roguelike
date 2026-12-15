// Child-only extension: read-only access to the project's basic-memory knowledge
// base for the `design`, `lore` and `content` subagents (.pi/agents/*.md name
// it). It sits outside .pi/extensions so pi's discovery never loads it into the
// main session. Three tools shell out to
// `basic-memory tool …` (no write, edit, move or delete exists here, so a
// confused agent cannot change a doc), with the project pinned from the
// session's own .pi/mcp.json, so the model never has to pass or guess it.
import { execFile } from "node:child_process";
import { readFile } from "node:fs/promises";
import path from "node:path";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";

const MAX_CHARS = 20_000;

/** The `--project` the repo's basic-memory MCP server is pinned to. */
async function projectOf(cwd: string): Promise<string> {
  try {
    const cfg = JSON.parse(await readFile(path.join(cwd, ".pi/mcp.json"), "utf8"));
    const args: string[] = cfg?.mcpServers?.["basic-memory"]?.args ?? [];
    const at = args.indexOf("--project");
    if (at >= 0 && args[at + 1]) return args[at + 1] as string;
  } catch {
    // fall through
  }
  throw new Error("no basic-memory project: .pi/mcp.json has no basic-memory server with --project");
}

function bm(cwd: string, signal: AbortSignal | undefined, sub: string, args: string[]): Promise<string> {
  return projectOf(cwd).then(
    (project) =>
      new Promise<string>((resolve, reject) => {
        execFile(
          "basic-memory",
          ["tool", sub, ...args, "--project", project, "--local"],
          { cwd, signal, maxBuffer: 8 * 1024 * 1024, timeout: 60_000 },
          (error, stdout, stderr) => {
            const out = `${stdout}${error ? `\n${stderr}` : ""}`.trim();
            if (error && !out) return reject(error);
            // The tool's own errors (note not found, with its suggestion) are answers, not crashes.
            resolve(out.length > MAX_CHARS ? `${out.slice(0, MAX_CHARS)}\n[cut: ${out.length - MAX_CHARS} more characters; narrow the query or read a section]` : out);
          },
        );
      }),
  );
}

const text = (t: string) => ({ content: [{ type: "text" as const, text: t }], details: {} });
const list = (flag: string, values: string[] | undefined) => (values ?? []).flatMap((v) => [flag, v]);

export default function (pi: ExtensionAPI) {
  pi.registerTool({
    name: "kb_search",
    label: "KB search",
    description: [
      "Search the project's docs (GDD, bible, glossary, ADRs, plans, memory, MAP.md), ranked.",
      "For a \"why\" or \"what was decided\" question set items to [\"observation\"]: each `- [category] fact` line is indexed alone, so the hit is the answer. Categories: [decision] [why] (ADRs, plans), [rule] [pillar] [test] [non-goal] [proposal] [open] (GDD), [principle] [voice] [check] [fact] (bible), [term] (glossary), [module] (MAP.md: where in the code).",
      "mode \"text\" for an exact identifier; the default hybrid for a concept. Narrow with categories, path (decisions, memory, plans, gdd.md, bible.md) or note_types (plan, memory, adr, map).",
      "Decisions in force: filters {\"status\": {\"$in\": [\"accepted\",\"proposed\"]}} (only ADRs have status); open plans: filters {\"status\":\"open\"} with path plans. Never filter with valid_at.",
    ].join("\n"),
    parameters: Type.Object({
      query: Type.String(),
      items: Type.Optional(Type.Array(Type.Union([Type.Literal("note"), Type.Literal("observation")]))),
      categories: Type.Optional(Type.Array(Type.String())),
      path: Type.Optional(Type.String()),
      note_types: Type.Optional(Type.Array(Type.String())),
      filters: Type.Optional(Type.Record(Type.String(), Type.Unknown(), { description: "Frontmatter filters as an object." })),
      mode: Type.Optional(Type.Union([Type.Literal("hybrid"), Type.Literal("text"), Type.Literal("title"), Type.Literal("permalink")])),
      page: Type.Optional(Type.Integer({ minimum: 1 })),
      page_size: Type.Optional(Type.Integer({ minimum: 1, maximum: 25, description: "Default 8." })),
    }),
    async execute(_id, p, signal, _u, ctx) {
      const args = [p.query, "--page-size", String(p.page_size ?? 8), ...list("--items", p.items), ...list("--categories", p.categories), ...list("--note-types", p.note_types)];
      if (p.path) args.push("--path", p.path);
      if (p.mode) args.push("--mode", p.mode);
      if (p.page) args.push("--page", String(p.page));
      if (p.filters) args.push("--filters", JSON.stringify(p.filters));
      return text(await bm(ctx.cwd, signal, "search", args));
    },
  });

  pi.registerTool({
    name: "kb_read",
    label: "KB read",
    description:
      "Read a doc by path, permalink or exact title. Read a long doc by section (a heading, e.g. \"Decisions\" or \"Rules/Combat\") or line range, never whole; a search hit names the section.",
    parameters: Type.Object({
      identifier: Type.String(),
      section: Type.Optional(Type.String()),
      start_line: Type.Optional(Type.Integer({ minimum: 1 })),
      end_line: Type.Optional(Type.Integer({ minimum: 1 })),
      max_tokens: Type.Optional(Type.Integer({ minimum: 200, description: "Default 3000." })),
    }),
    async execute(_id, p, signal, _u, ctx) {
      const args = [p.identifier, "--max-tokens", String(p.max_tokens ?? 3000)];
      if (p.section) args.push("--section", p.section);
      if (p.start_line) args.push("--start-line", String(p.start_line));
      if (p.end_line) args.push("--end-line", String(p.end_line));
      return text(await bm(ctx.cwd, signal, "read", args));
    },
  });

  pi.registerTool({
    name: "kb_context",
    label: "KB context",
    description: "Follow a doc's [[links]]: the notes it relates to and that relate to it, up to depth hops. Use it to find the ADR behind a rule or the plan behind an ADR.",
    parameters: Type.Object({
      identifier: Type.String(),
      depth: Type.Optional(Type.Integer({ minimum: 1, maximum: 3 })),
    }),
    async execute(_id, p, signal, _u, ctx) {
      return text(await bm(ctx.cwd, signal, "context", [p.identifier, "--depth", String(p.depth ?? 1), "--since", "3650d", "--compact"]));
    },
  });
}
