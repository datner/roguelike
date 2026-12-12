/**
 * rq: the RON content query tool (docs/plans/rq.md) as a pi tool.
 *
 * Built in release once per session, then run directly: the guards count
 * calls, so a tool callable from codemode lets one call run many queries.
 * Exit 1 is "nothing found, here is what is near" (a normal result); exit 2 is
 * a usage or parse error.
 */

import { execFile } from "node:child_process";
import path from "node:path";
import { type ExtensionAPI } from "@earendil-works/pi-coding-agent";
import { StringEnum } from "@earendil-works/pi-ai";
import { Type } from "typebox";

const COMMANDS = ["show", "names", "has", "values", "tree", "find", "refs", "fields", "twin"] as const;
const TIMEOUT_MS = 120_000;
const BUILD_TIMEOUT_MS = 20 * 60_000;

const parameters = Type.Object({
  command: StringEnum(COMMANDS, {
    description:
      "show NAME... [--resolved|--range], names [GROUP], has PART [--written], values PART.FIELD, tree [NAME], find TEXT, refs NAME, fields PART, twin [NAME...] (data vs fixtures/data).",
  }),
  args: Type.Optional(Type.Array(Type.String(), { description: "Arguments and flags of the command, one per item." })),
  fixtures: Type.Optional(Type.Boolean({ description: "Query fixtures/data instead of data/." })),
});

type Run = { code: number; stdout: string; stderr: string };

function run(file: string, args: string[], cwd: string, timeout: number, signal?: AbortSignal): Promise<Run> {
  return new Promise((resolve, reject) => {
    execFile(file, args, { cwd, timeout, signal, maxBuffer: 16 * 1024 * 1024 }, (error, stdout, stderr) => {
      if (!error) return resolve({ code: 0, stdout, stderr });
      const code = (error as { code?: unknown }).code;
      if (typeof code === "number") return resolve({ code, stdout, stderr });
      reject(error);
    });
  });
}

export default function rqExtension(pi: ExtensionAPI) {
  let built: Promise<string> | undefined;

  pi.registerTool({
    name: "rq",
    label: "rq",
    description:
      "Query the RON content in data/: show entries by fuzzy name, list names, which entities have a part, field values, inheritance tree, text search, who references an id (data and Rust), a part's fields, data vs fixtures twin. Each hit carries the path:line an edit needs; an empty result names what is near.",
    promptSnippet: "Query the RON content (data/, fixtures/data) by name, part, text or reference",
    promptGuidelines: [
      "Use rq instead of rg, ls or Read on data/ or fixtures/data/: one call answers a lookup with path:line, and a miss names what is near.",
    ],
    parameters,
    async execute(_toolCallId, params, signal, _onUpdate, ctx) {
      const top = await pi.exec("git", ["rev-parse", "--show-toplevel"], { cwd: ctx.cwd, signal });
      const root = top.stdout.trim();
      if (top.code !== 0 || root === "") throw new Error("rq needs a git workspace");

      built ??= run("cargo", ["build", "--release", "-q", "-p", "rq"], root, BUILD_TIMEOUT_MS, signal).then((r) => {
        if (r.code !== 0) throw new Error(`cargo build -p rq failed:\n${(r.stderr || r.stdout).trim()}`);
        return path.join(root, "target/release/rq");
      });
      let bin: string;
      try {
        bin = await built;
      } catch (error) {
        built = undefined; // a failed build is retried on the next call
        throw error;
      }

      const args: string[] = [];
      if (params.fixtures) args.push("--fixtures");
      args.push(String(params.command));
      for (const a of params.args ?? []) args.push(String(a));
      const result = await run(bin, args, root, TIMEOUT_MS, signal);
      const text = (result.stdout + (result.stderr ? `\n${result.stderr}` : "")).trim();
      if (result.code === 0 || result.code === 1) {
        return { content: [{ type: "text", text: text || "(no output)" }], details: { exitCode: result.code, args } };
      }
      throw new Error(text || `rq exited ${result.code}`);
    },
  });
}
