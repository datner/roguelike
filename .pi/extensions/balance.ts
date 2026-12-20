/**
 * balance: `cargo balance`, the indicator run (~100 s) after changing numbers.
 * It rewrites bench/report.*; this tool then reads report.json for the numbers
 * off target, which agents grepped out of report.md row by row (session audit,
 * Dec 2026). The model gets what moved and the off-target rows; a codemode
 * script gets them as `structuredContent`. `--full` stays a bash call: it takes
 * minutes and is only for a balance report.
 */

import { readFile } from "node:fs/promises";
import path from "node:path";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";
import { Type, type Static } from "typebox";
import { heavyLockStatus, withHeavyLock } from "./lib/heavy-lock.ts";
import { streamExec } from "./lib/stream-exec.ts";
import { statusClear, statusRecord } from "./lib/rex-status.ts";

const TIMEOUT_MS = 10 * 60_000;
/** Off-target rows the model reads inline; a script gets all of them. */
const SHOWN = 25;
/**
 * A builder's bench runs per session. T40 ran it 17 times and T13 14, each
 * ~100 s, nudging a number and rerunning to see if a target landed: a search
 * by trial that the plan's targets, the report and a decision would settle.
 */
const BUILDER_RUNS = 3;
let builderRuns = 0;

const OffTarget = Type.Object({
  build: Type.String(),
  dive: Type.String(),
  what: Type.String(),
  value: Type.String(),
  range: Type.Array(Type.Number(), { description: "[low, high] of the target." }),
});

const outputSchema = Type.Object({
  ok: Type.Boolean(),
  check: Type.Boolean({ description: "true: compared with the committed report, wrote nothing." }),
  output: Type.String({ description: "What the bench printed: what moved, and the off-target count." }),
  offTarget: Type.Array(OffTarget),
  dominated: Type.Array(Type.Object({ build: Type.String(), by: Type.String() })),
});

export default function balanceExtension(pi: ExtensionAPI) {
  pi.registerTool({
    name: "balance",
    label: "balance",
    description:
      "Run cargo balance, the ~20 s indicator run after changing numbers in content, combat, skills or techniques. Rewrites bench/report.* (commit them with the change) and returns what moved plus the numbers off target. check=true compares with the committed report instead and writes nothing.",
    promptSnippet: "Run the balance bench and get what moved and what is off target",
    promptGuidelines: [
      "Use balance after changing numbers in content, combat, skills or techniques, instead of cargo balance in bash; commit bench/report.* with the change and report which numbers moved.",
    ],
    parameters: Type.Object({
      check: Type.Optional(Type.Boolean({ description: "Compare with the committed report; write nothing." })),
    }),
    outputSchema,
    async execute(_id, params, signal, onUpdate, ctx) {
      const top = await pi.exec("git", ["rev-parse", "--show-toplevel"], { cwd: ctx.cwd, signal });
      const root = top.stdout.trim();
      if (top.code !== 0 || !root) throw new Error("balance needs a git workspace");
      const args = ["balance", ...(params.check ? ["--check"] : [])];
      if (process.env.RL_TASK && ++builderRuns > BUILDER_RUNS)
        throw new Error(
          `bench run ${builderRuns} this slice, past ${BUILDER_RUNS}: the bench is a check, not a search. Set the numbers from the plan's targets and the last report, run it once more only after that change, or block with the tsk tool (why: the number that will not land, options: the values you would try).`,
        );
      statusClear("check-balance");
      statusRecord("check-balance", "working", `cargo ${args.join(" ")}`);
      const say = (line: string) => onUpdate?.({ content: [{ type: "text", text: line }], details: {} });
      const r = await withHeavyLock(
        `cargo ${args.join(" ")}`,
        signal,
        say,
        () => streamExec(`cargo ${args.join(" ")}`, "cargo", args, { cwd: root, signal, timeout: TIMEOUT_MS }, say),
        heavyLockStatus(ctx),
      );
      // Progress lines are noise once the run is over; keep what the bench says about the result.
      const output = `${r.stdout}\n${r.stderr}`
        .split("\n")
        .filter((l) => l.trim() && !/^\s*(Compiling|Finished|Running|Blocking)\b|\d+%/.test(l))
        .join("\n")
        .trim();
      let report: { dives?: { off_target?: Static<typeof OffTarget>[] }; dominated?: { build: string; by: string }[] } = {};
      try {
        report = JSON.parse(await readFile(path.join(root, "bench/report.json"), "utf8"));
      } catch {
        // No report (a failed build): the output says why.
      }
      const offTarget = report.dives?.off_target ?? [];
      const dominated = report.dominated ?? [];
      // The record outlives the run, so it carries the verdict, not just "ran".
      statusRecord(
        "check-balance",
        r.code === 0 ? "done" : "error",
        `cargo ${args.join(" ")}`,
        r.code !== 0
          ? `failed (exit ${r.code})`
          : [`${offTarget.length} off target`, dominated.length ? `${dominated.length} dominated` : "", offTarget[0] ? `first ${offTarget[0].build}/${offTarget[0].dive} ${offTarget[0].what}` : ""]
              .filter(Boolean)
              .join(" · "),
      );
      const structuredContent: Static<typeof outputSchema> = {
        ok: r.code === 0,
        check: params.check === true,
        output,
        offTarget,
        dominated,
      };
      const lines = [`cargo ${args.join(" ")}: ${r.code === 0 ? "ok" : `FAIL (exit ${r.code})`}`, output];
      if (offTarget.length) {
        lines.push("", `off target (${offTarget.length}${offTarget.length > SHOWN ? `, first ${SHOWN}` : ""}):`);
        for (const o of offTarget.slice(0, SHOWN)) {
          lines.push(`  ${o.build} / ${o.dive}: ${o.what} ${o.value}, target ${o.range.join("-")}`);
        }
      }
      if (dominated.length) lines.push("", `dominated: ${dominated.map((d) => `${d.build} by ${d.by}`).join("; ")}`);
      return {
        content: [{ type: "text", text: lines.join("\n") }],
        details: { exitCode: r.code, args },
        structuredContent,
        isError: r.code !== 0,
      };
    },
  });
}
