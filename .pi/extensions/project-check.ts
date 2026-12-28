/**
 * project_check: runs scripts/check.sh, the project's "is it done?" gate.
 *
 * The script stays the single source of truth for what each step does; this
 * extension only maps arguments, streams progress, and reports the outcome.
 * Steps and groups are listed here from scripts/check.sh (STEPS, STEP_GROUPS);
 * a name the script rejects exits 2 and shows up as a failed run.
 */

import { spawn } from "node:child_process";
import { access } from "node:fs/promises";
import path from "node:path";
import {
  DEFAULT_MAX_BYTES,
  DEFAULT_MAX_LINES,
  formatSize,
  truncateTail,
  type ExtensionAPI,
} from "@earendil-works/pi-coding-agent";
import { StringEnum } from "@earendil-works/pi-ai";
import { Type, type Static } from "typebox";
import { parseCheck, Step } from "./lib/check-output.ts";
import { heavyLockStatus, type HeavyLockState } from "./lib/heavy-lock.ts";
import { segment, statusClear, statusRecord } from "./lib/rex-status.ts";

/** Rex child ids this session has written, cleared when the next run starts. */
const shown = new Set<string>();
function report(id: string, state: "working" | "done" | "error", title: string, msg?: string) {
  shown.add(id);
  statusRecord(id, state, title, msg);
}

/** The run's lasting record: `PASS · 15 steps · 2m14s · slowest clippy 92s` or `FAIL tests, clippy · game/src/x.rs:12 name`. */
function summary(steps: Step[], seconds: number, killed: string | null): string {
  const time = seconds >= 60 ? `${Math.floor(seconds / 60)}m${String(seconds % 60).padStart(2, "0")}s` : `${seconds}s`;
  if (killed) return `${killed === "abort" ? "cancelled" : "timed out"} after ${time}`;
  const failed = steps.filter((s) => !s.ok);
  if (failed.length) {
    const first = failed.flatMap((s) => s.tests ?? [])[0];
    const site = first ? ` · ${first.file ? `${first.file}:${first.line ?? "?"} ` : ""}${first.name}` : "";
    return `FAIL ${failed.map((s) => s.name).join(", ")}${site}`;
  }
  const slowest = steps.reduce<Step | undefined>((a, s) => (!a || s.seconds > a.seconds ? s : a), undefined);
  return `PASS · ${steps.length} steps · ${time}${slowest ? ` · slowest ${slowest.name} ${slowest.seconds}s` : ""}`;
}

/** What a codemode script gets: which steps failed, and each failing test's site. */
const outputSchema = Type.Object({
  ok: Type.Boolean(),
  args: Type.Array(Type.String()),
  seconds: Type.Integer(),
  runSeconds: Type.Integer({ description: "Time spent running check.sh, excluding the heavy-lock wait." }),
  waitedSeconds: Type.Integer({ description: "Time spent waiting for another session's heavy run." }),
  waitedOn: Type.Optional(Type.String({ description: "The heavy run this check waited for." })),
  failed: Type.Array(Type.String(), { description: "Names of the failed steps." }),
  steps: Type.Array(Step, { description: "Every step run; a failed one carries its output and parsed test failures." }),
  notes: Type.Array(Type.String(), { description: "Generated files check.sh rewrote: commit them." }),
});

/** Ceiling for a full run; `full` includes the balance nudge and takes minutes. */
const TIMEOUT_MS = 45 * 60_000;
/** Git refs only: no leading dash (would read as an option), no whitespace or shell metacharacters. */
const REF_PATTERN = /^[A-Za-z0-9._/~^@{}-]+$/;

const GROUPS = ["docs", "lint", "tests", "full"] as const;
const STEPS = [
  "fmt", "map", "memory-index", "plan-status", "decisions", "boundary", "units", "cycles", "core", "connections", "plans",
  "links", "glossary", "skills", "rules", "clippy", "test-data", "test", "nudge", "kb-eval",
] as const;

const parameters = Type.Object({
  mode: Type.Optional(
    StringEnum(["changed", "all"] as const, {
      description:
        "changed (default): only what the changed files can break. all: every step except nudge and kb-eval (about 3 minutes); only for a gate, run by the main session, never by a builder. Ignored when steps is given.",
    }),
  ),
  ref: Type.Optional(
    Type.String({
      description: "With mode changed: the git ref to diff against (default HEAD). Ignored otherwise.",
    }),
  ),
  steps: Type.Optional(
    Type.Array(
      StringEnum([...GROUPS, ...STEPS] as const, {
        description:
          "Groups (docs, lint, tests, full) or single steps to run. Exclusive with mode and ref. Pass the array as plain JSON, e.g. [\"fmt\",\"clippy\"], with no backslashes before the brackets or quotes.",
      }),
      { minItems: 1 },
    ),
  ),
});

type Params = Static<typeof parameters>;

/** The argument list for scripts/check.sh, or an error string for a bad combination. */
function scriptArgs(params: Params): string[] | string {
  if (params.steps?.length) {
    if (params.mode !== undefined) return "steps and mode are exclusive: scripts/check.sh cannot combine them";
    if (params.ref !== undefined) return "ref only applies to mode changed";
    return params.steps.map((step) => String(step));
  }
  if (params.mode === "all") {
    if (params.ref !== undefined) return "ref only applies to mode changed";
    return [];
  }
  if (params.ref !== undefined && !REF_PATTERN.test(params.ref)) {
    return `ref '${params.ref}' is not a plain git ref`;
  }
  return params.ref === undefined ? ["--changed"] : ["--changed", params.ref];
}

function describe(args: string[]): string {
  return args.length === 0 ? "all" : args.join(" ");
}

type RunResult = { code: number | null; output: string; killed: "abort" | "timeout" | null };

function runCheck(
  root: string,
  args: string[],
  signal: AbortSignal | undefined,
  onProgress: (tail: string) => void,
  onLock: (state: HeavyLockState | undefined) => void,
): Promise<RunResult> {
  return new Promise((resolve, reject) => {
    const child = spawn("bash", [path.join(root, "scripts/check.sh"), ...args], {
      cwd: root,
      stdio: ["ignore", "pipe", "pipe"],
    });

    let output = "";
    let killed: RunResult["killed"] = null;
    // check.sh runs steps in parallel and prints `ok|FAIL name (Ns)` as each ends.
    let pending = "";
    // check.sh's `.. name start|done Ns|phase` lines are live progress only: shown as a step list
    // while the run goes, never part of the result. `live` keeps each step's latest word.
    const live = new Map<string, string>();
    const began = Date.now();
    const showLive = () => {
      const secs = Math.round((Date.now() - began) / 1000);
      const rows = [...live].map(([name, what]) => `  ${name.padEnd(12)} ${what}`);
      onProgress(`checking… ${secs}s\n${rows.join("\n")}`);
    };
    const ticker = setInterval(showLive, 2000);
    // One line buffer per stream, so half a line of one never glues onto the other's.
    const chunker = () => {
      let carry = "";
      return (raw: Buffer) => {
        carry += raw.toString("utf8");
        const cut = carry.lastIndexOf("\n") + 1;
        const whole = carry.slice(0, cut);
        carry = carry.slice(cut);
        onWhole(whole);
      };
    };
    const onWhole = (whole: string) => {
      const kept: string[] = [];
      for (const line of whole.split("\n").slice(0, -1)) {
        const mark = /^\.\. (\S+) (.*)$/.exec(line);
        if (!mark) {
          kept.push(line);
          continue;
        }
        const [, name = "", what = ""] = mark;
        if (name === "lock") {
          const waiting = /^waiting (\d+)s for (.*)$/.exec(what);
          onLock(waiting ? { seconds: Number(waiting[1]), owner: waiting[2] ?? "" } : undefined);
          if (waiting) live.set(name, what);
          else live.delete(name);
          continue;
        }
        live.set(name, what === "start" ? "running" : what.replace(/^done /, "done "));
      }
      const text = kept.length > 0 ? `${kept.join("\n")}\n` : "";
      if (whole !== "" && text === "") {
        showLive();
        return;
      }
      output += text;
      pending += text;
      const lines = pending.split("\n");
      pending = lines.pop() ?? "";
      for (const line of lines) {
        const head = /^(ok|FAIL) +(\S+) \((\d+)s\)(?: \[.*\])?$/.exec(line);
        if (head) report(`check-${segment(head[2] ?? "")}`, head[1] === "ok" ? "done" : "error", head[2] ?? "", `${head[3]}s`);
      }
      showLive();
    };
    child.stdout.on("data", chunker());
    child.stderr.on("data", chunker());

    const kill = (reason: "abort" | "timeout") => {
      killed = reason;
      child.kill("SIGTERM");
    };
    const timer = setTimeout(() => kill("timeout"), TIMEOUT_MS);
    const onAbort = () => kill("abort");
    signal?.addEventListener("abort", onAbort, { once: true });

    child.once("error", (error) => {
      clearInterval(ticker);
      clearTimeout(timer);
      signal?.removeEventListener("abort", onAbort);
      reject(error);
    });
    child.once("close", (code) => {
      clearInterval(ticker);
      clearTimeout(timer);
      signal?.removeEventListener("abort", onAbort);
      resolve({ code, output, killed });
    });
  });
}

export default function projectCheckExtension(pi: ExtensionAPI) {
  pi.registerTool({
    name: "project_check",
    label: "project check",
    description:
      "Run scripts/check.sh, the project's completion gate. Default mode changed checks only what the changed files can break; mode all runs every step except the slow nudge and kb-eval; steps runs named steps or groups. Output is quiet on success; on failure the failing steps' output is returned. Run it before reporting a task done.",
    promptSnippet: "Run the project's completion gate (scripts/check.sh) and report its failures",
    promptGuidelines: [
      "Use project_check before saying a Rust or docs change is done; mode changed is the normal check; mode all (3 minutes) only for the main session at a gate, never a builder and never right after a passing changed run; steps reruns one failing step.",
      "Array parameters such as steps are plain JSON: [\"fmt\",\"clippy\"], never backslash-escaped brackets or quotes.",
    ],
    parameters,
    outputSchema,
    async execute(_toolCallId, params, signal, onUpdate, ctx) {
      const args = scriptArgs(params);
      if (typeof args === "string") throw new Error(args);

      const top = await pi.exec("git", ["rev-parse", "--show-toplevel"], { cwd: ctx.cwd, signal });
      const root = top.stdout.trim();
      if (top.code !== 0 || root === "") throw new Error("project_check needs a git workspace");
      const script = path.join(root, "scripts/check.sh");
      await access(script).catch(() => {
        throw new Error(`no scripts/check.sh under ${root}`);
      });

      const isAll = params.steps === undefined && params.mode === "all";
      // A builder works in a linked worktree; the main checkout runs the gate at landing.
      const gitDir = await pi.exec("git", ["rev-parse", "--git-dir", "--git-common-dir"], { cwd: ctx.cwd, signal });
      const [dir, common] = gitDir.stdout.trim().split("\n");
      const inWorktree = gitDir.code === 0 && path.resolve(root, dir ?? "") !== path.resolve(root, common ?? "");
      if (isAll && inWorktree) {
        throw new Error(
          "mode all refused in a worktree: a builder runs mode changed and hands back; the main session runs the full gate when it lands the slice.",
        );
      }

      const label = describe(args);
      const started = Date.now();
      let waitedSeconds = 0;
      let waitedOn: string | undefined;
      const lockStatus = heavyLockStatus(ctx);
      const onLockState = (state: HeavyLockState | undefined) => {
        lockStatus(state);
        if (state) {
          waitedSeconds = state.seconds;
          waitedOn = state.owner;
        }
      };
      for (const id of shown) statusClear(id);
      shown.clear();
      // The steps a mode or group expands to are unknown here, so the run as a
      // whole is the working record and each step reports as it finishes.
      // Named steps are known: show them working now.
      report("check-run", "working", `check ${label}`);
      for (const step of params.steps ?? []) {
        if (!(GROUPS as readonly string[]).includes(String(step))) report(`check-${segment(String(step))}`, "working", String(step));
      }
      // check.sh takes the heavy lock itself, only for the steps that need it.
      const result = await runCheck(
        root,
        args,
        signal,
        (tail) => {
          onUpdate?.({ content: [{ type: "text", text: `${label}: ${tail}` }], details: {} });
        },
        onLockState,
      )
        .catch((error: unknown) => {
          report("check-run", "error", `check ${label}`, "failed to run");
          throw error;
        })
        .finally(() => lockStatus(undefined));
      const seconds = Math.round((Date.now() - started) / 1000);
      const runSeconds = Math.max(0, seconds - waitedSeconds);
      const { steps, notes } = parseCheck(result.output);
      // Step records are live progress only. done/error records outlive the run
      // until the owner looks, so what stays is one record worth reading: the
      // verdict, what failed and where, or the slowest step of a pass.
      for (const id of shown) if (id !== "check-run") statusClear(id);
      shown.clear();
      report("check-run", result.code === 0 && !result.killed ? "done" : "error", `check ${label}`, summary(steps, seconds, result.killed));

      if (result.killed === "abort") throw new Error(`project_check ${label} was cancelled after ${seconds}s`);
      if (result.killed === "timeout") throw new Error(`project_check ${label} timed out after ${seconds}s`);

      const truncated = truncateTail(result.output.trimEnd(), {
        maxBytes: DEFAULT_MAX_BYTES,
        maxLines: DEFAULT_MAX_LINES,
      });
      const verdict = result.code === 0 ? "PASS" : `FAIL (exit ${result.code})`;
      const timing =
        waitedSeconds > 0
          ? ` · ${runSeconds}s running · ${waitedSeconds}s heavy-lock wait${waitedOn ? ` for ${waitedOn}` : ""}`
          : "";
      const notice = truncated.truncated
        ? `\n[Output truncated: showing last ${truncated.outputLines} of ${truncated.totalLines} lines ` +
          `(${formatSize(truncated.outputBytes)} of ${formatSize(truncated.totalBytes)}).]`
        : "";
      const text = `project_check ${label}: ${verdict} in ${seconds}s${timing}\n${truncated.content}${notice}`;

      const structuredContent: Static<typeof outputSchema> = {
        ok: result.code === 0,
        args,
        seconds,
        runSeconds,
        waitedSeconds,
        ...(waitedOn ? { waitedOn } : {}),
        failed: steps.filter((s) => !s.ok).map((s) => s.name),
        steps,
        notes,
      };
      return {
        content: [{ type: "text", text }],
        details: { exitCode: result.code, args, seconds, runSeconds, waitedSeconds, waitedOn },
        structuredContent,
        isError: result.code !== 0,
      };
    },
  });
}
