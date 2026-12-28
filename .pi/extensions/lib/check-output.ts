/**
 * Parsers for scripts/check.sh and cargo test output, shared by project_check
 * and cargo_test. They feed `structuredContent`: a codemode script gets
 * `{ok, failed, tests}` and reads the failing test's file:line without
 * scraping text (session audit, Dec 2026: the check's prose was re-read or
 * re-run to find the one failing test).
 */

import { Type, type Static } from "typebox";

export const TestFailure = Type.Object({
  name: Type.String({ description: "Test path (module::test), or \"(build)\" for a compile error." }),
  file: Type.Optional(Type.String()),
  line: Type.Optional(Type.Integer()),
  message: Type.String({ description: "The panic or error message, first lines only." }),
});
export type TestFailure = Static<typeof TestFailure>;

export const Step = Type.Object({
  name: Type.String(),
  ok: Type.Boolean(),
  seconds: Type.Integer(),
  /** Only on a failed step: its output, as check.sh capped it. */
  output: Type.Optional(Type.String()),
  tests: Type.Optional(Type.Array(TestFailure)),
});
export type Step = Static<typeof Step>;

const MESSAGE_LINES = 6;

/** One check.sh run: `ok   name (Ns)` / `FAIL name (Ns)` + its output, `note …` lines. */
export function parseCheck(output: string): { steps: Step[]; notes: string[] } {
  const steps: Step[] = [];
  const notes: string[] = [];
  let open: { step: Step; lines: string[] } | undefined;
  const close = () => {
    if (!open) return;
    const text = open.lines.join("\n").trim();
    open.step.output = text;
    const tests = parseTests(text).failures;
    if (tests.length) open.step.tests = tests;
    open = undefined;
  };
  for (const line of output.split("\n")) {
    const head = /^(ok|FAIL) +(\S+) \((\d+)s\)(?: \[.*\])?$/.exec(line);
    if (head) {
      close();
      const step: Step = { name: head[2] ?? "", ok: head[1] === "ok", seconds: Number(head[3]) };
      steps.push(step);
      if (!step.ok) open = { step, lines: [] };
      continue;
    }
    if (/^(FAIL: |PASS\b)/.test(line)) {
      close();
      continue;
    }
    // check.sh's own notes (a generated file rewritten) can land after a failed step's output.
    const note = /^note (.*(was stale|rewritten).*)/.exec(line) ?? (open ? null : /^note (.*)/.exec(line));
    if (note) notes.push(note[1] ?? "");
    else if (open) open.lines.push(line);
  }
  close();
  return { steps, notes };
}

export type TestRun = { passed: number; failed: number; ignored: number; failures: TestFailure[] };

/**
 * cargo test's output: each `---- name stdout ----` block's panic site and
 * message, compile errors as "(build)", and the summed `test result:` counts.
 */
export function parseTests(output: string): TestRun {
  const lines = output.split("\n");
  const failures: TestFailure[] = [];
  let passed = 0;
  let failed = 0;
  let ignored = 0;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i] ?? "";
    const result = /^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored/.exec(line);
    if (result) {
      passed += Number(result[1]);
      failed += Number(result[2]);
      ignored += Number(result[3]);
      continue;
    }
    const block = /^---- (\S+) stdout ----$/.exec(line);
    if (block) {
      const failure: TestFailure = { name: block[1] ?? "", message: "" };
      const body: string[] = [];
      for (i++; i < lines.length; i++) {
        const l = lines[i] ?? "";
        if (/^---- \S+ stdout ----$/.test(l) || /^(failures:|test result:)/.test(l)) {
          i--;
          break;
        }
        const site = /panicked at ([^:\s]+):(\d+):\d+:?/.exec(l);
        if (site && failure.file === undefined) {
          failure.file = site[1];
          failure.line = Number(site[2]);
          continue;
        }
        if (/^note: run with `RUST_BACKTRACE/.test(l)) continue;
        if (l.trim() || body.length) body.push(l);
      }
      failure.message = body.join("\n").trim().split("\n").slice(0, MESSAGE_LINES).join("\n");
      failures.push(failure);
      continue;
    }
    const error = /^error(\[E\d+\])?: (.*)/.exec(line);
    if (error && !/^error: (test failed|could not compile|aborting)/.test(line)) {
      const failure: TestFailure = { name: "(build)", message: line.replace(/^error(\[E\d+\])?: /, "") };
      const at = /^\s*--> ([^:\s]+):(\d+):\d+/.exec(lines[i + 1] ?? "");
      if (at) {
        failure.file = at[1];
        failure.line = Number(at[2]);
      }
      failures.push(failure);
    }
  }
  return { passed, failed, ignored, failures };
}
