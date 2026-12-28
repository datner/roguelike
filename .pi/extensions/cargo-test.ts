/**
 * cargo_test: one crate's tests, or the ones a filter names, with a short
 * answer. Through bash, `cargo test` output was piped to tail and re-run with
 * a different tail to find the failing assertion (session audit, Dec 2026).
 * Here the model reads pass/fail counts and each failure's file:line and
 * message; a codemode script gets the same as `structuredContent`.
 */

import { readFile } from "node:fs/promises";
import path from "node:path";
import { DEFAULT_MAX_LINES, truncateTail, type ExtensionAPI } from "@earendil-works/pi-coding-agent";
import { Type, type Static } from "typebox";
import { parseTests, TestFailure } from "./lib/check-output.ts";
import { heavyLockStatus, withHeavyLock } from "./lib/heavy-lock.ts";
import { streamExec } from "./lib/stream-exec.ts";

const TIMEOUT_MS = 20 * 60_000;
/** A build that fails without a parseable error still shows why, from its tail. */
const RAW_TAIL_BYTES = 6_000;
const NAME = /^[A-Za-z0-9_:-]+$/;

/**
 * `--features` for a crate that has the `testing` feature. Without it `-p game`
 * and check.sh's `-p game -p game-core` resolve different features, and each
 * compiles its own copy of the game crates (Dec 2026: 47 s for no change).
 * scripts/check.sh (run_tests) passes the same.
 */
async function testingFeature(cwd: string, crate: string): Promise<string[]> {
  const manifest = await readFile(path.join(cwd, crate, "Cargo.toml"), "utf8").catch(() => "");
  return /^testing = /m.test(manifest) ? ["--features", `${crate}/testing`] : [];
}

const parameters = Type.Object({
  package: Type.Optional(Type.String({ description: "Crate to test (-p), e.g. game. Default: the workspace." })),
  filter: Type.Optional(
    Type.String({ description: "Test name filter, e.g. combat:: or a test's name; substring match like cargo test." }),
  ),
  exact: Type.Optional(Type.Boolean({ description: "Match the filter as the full test path (--exact)." })),
});

const outputSchema = Type.Object({
  ok: Type.Boolean(),
  passed: Type.Integer(),
  failed: Type.Integer(),
  ignored: Type.Integer(),
  failures: Type.Array(TestFailure, { description: "Failing tests and compile errors, each with its site." }),
});

export default function cargoTestExtension(pi: ExtensionAPI) {
  pi.registerTool({
    name: "cargo_test",
    label: "cargo test",
    description:
      "Run cargo test for a crate or a filter. Returns pass/fail/ignored counts and each failure's test name, file:line and message (compile errors as \"(build)\"), not the whole log.",
    promptSnippet: "Run cargo tests and get the failures with file:line, not the log",
    promptGuidelines: [
      "Use cargo_test to run one test or one crate's tests instead of cargo test in bash; project_check stays the gate before reporting done.",
    ],
    parameters,
    outputSchema,
    async execute(_id, params, signal, onUpdate, ctx) {
      for (const [key, value] of [["package", params.package], ["filter", params.filter]] as const) {
        if (value !== undefined && !NAME.test(value)) throw new Error(`${key} '${value}' is not a crate or test name`);
      }
      // --no-fail-fast: one run names every failing test, not only the first crate's.
      const args = ["test", "--quiet", "--no-fail-fast"];
      if (params.package) args.push("-p", params.package, ...(await testingFeature(ctx.cwd, params.package)));
      else args.push("--workspace");
      if (params.filter) args.push(params.filter);
      if (params.exact) args.push("--", "--exact");
      const say = (line: string) => onUpdate?.({ content: [{ type: "text", text: line }], details: {} });
      const r = await withHeavyLock(
        `cargo ${args.join(" ")}`,
        signal,
        say,
        () => streamExec(`cargo ${args.join(" ")}`, "cargo", args, { cwd: ctx.cwd, signal, timeout: TIMEOUT_MS }, say),
        heavyLockStatus(ctx),
      );
      const output = `${r.stdout}\n${r.stderr}`;
      const run = parseTests(output);
      const ok = r.code === 0;
      const structuredContent: Static<typeof outputSchema> = { ok, ...run };

      const lines = [
        `cargo ${args.join(" ")}: ${ok ? "PASS" : `FAIL (exit ${r.code})`}, ${run.passed} passed, ${run.failed} failed, ${run.ignored} ignored`,
      ];
      if (ok && run.passed === 0 && params.filter) lines.push(`no test matched '${params.filter}'`);
      for (const f of run.failures) {
        const at = f.file ? ` ${path.normalize(f.file)}:${f.line ?? "?"}` : "";
        lines.push("", `${f.name}${at}`, ...f.message.split("\n").map((l) => `  ${l}`));
      }
      if (!ok && run.failures.length === 0) {
        lines.push("", truncateTail(output.trim(), { maxBytes: RAW_TAIL_BYTES, maxLines: DEFAULT_MAX_LINES }).content);
      }
      return {
        content: [{ type: "text", text: lines.join("\n") }],
        details: { exitCode: r.code, args },
        structuredContent,
        isError: !ok,
      };
    },
  });
}
