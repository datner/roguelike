/**
 * guards: the project's hard rules, enforced for pi.
 *
 * The rules live once, in .claude/hooks/*.sh. This extension feeds pi's tool
 * calls to them in Claude Code's hook shape ({tool_input: …}) and honours
 * exit 2 as a refusal. Only the rules
 * that came from a real incident are kept (see docs/plans/agent-tooling.md).
 * block-bash-file-reads is one: the longer-floors builders (T8-T12) read
 * whole plans and sources with `cat`, `sed -n` and `head`, their largest
 * source of garbage context. limit-source-reads, kb-first and
 * lsp-for-symbols stay out: pi's read truncates itself, and the others
 * are nudges, not incidents. scripts/test-hooks.sh proves the shell rules.
 *
 * - bash: block-shell-edits, block-bash-file-reads, block-git-add-dirs,
 *   block-unstaged-generated, and block-denied (the `git push`, `cargo run`
 *   and denied-reads rule).
 * - read: the same denied-reads rule (target/, Cargo.lock, …).
 * - edit/write: rustfmt-edited, after the edit.
 *
 * - every tool call against the tier its brief names, so a builder stops
 *   rather than thrash (a `tsk` hand-back always passes; mechanical stops at
 *   ORIENTATION_CALLS without an edit).
 *
 * A hook that cannot run (no jq, no script) fails open, as the hooks do;
 * a pi extension error would block every call, which is worse.
 */

import { execFile, spawn } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";
import { isToolCallEventType, type ExtensionAPI, type ExtensionContext } from "@earendil-works/pi-coding-agent";

const HOOK_TIMEOUT_MS = 30_000;

const LIMITS = { mechanical: 80, development: 80, design: 120 } as const;
type Tier = keyof typeof LIMITS;
/** Mechanical builders thrash by orienting; no edit by this call means stop. */
const ORIENTATION_CALLS = 20;

const BASH_HOOKS = [
  "block-shell-edits.sh",
  "block-bash-file-reads.sh",
  "block-git-add-dirs.sh",
  "block-unstaged-generated.sh",
  "block-denied.sh",
] as const;

type HookResult = { code: number; stderr: string };

function runHook(root: string, hook: string, toolInput: Record<string, unknown>): Promise<HookResult> {
  const script = path.join(root, ".claude/hooks", hook);
  if (!existsSync(script)) return Promise.resolve({ code: 0, stderr: "" });
  return new Promise((resolve) => {
    const child = spawn("bash", [script], {
      cwd: root,
      env: { ...process.env, CLAUDE_PROJECT_DIR: root },
      stdio: ["pipe", "ignore", "pipe"],
    });
    let stderr = "";
    const timer = setTimeout(() => child.kill("SIGKILL"), HOOK_TIMEOUT_MS);
    child.stderr.on("data", (chunk: Buffer) => (stderr += chunk.toString()));
    child.on("error", () => {
      clearTimeout(timer);
      resolve({ code: 0, stderr: "" });
    });
    child.on("close", (code) => {
      clearTimeout(timer);
      resolve({ code: code ?? 0, stderr });
    });
    child.stdin.on("error", () => {});
    child.stdin.end(JSON.stringify({ hook_event_name: "PreToolUse", tool_input: toolInput }));
  });
}

/**
 * The tier a dispatched builder runs on, off its brief: the session's first
 * user message names a task (`T<n>`), whose notes carry `Tier: <tier>`. The
 * task comes back with it because the budget's hand-back must name it. Any
 * doubt (no task, no tsk, no tier line) means no budget, never a block.
 */
async function tierOf(ctx: ExtensionContext, root: string): Promise<{ tier: Tier; task: string } | undefined> {
  const first = ctx.sessionManager
    .getEntries()
    .find((entry) => entry.type === "message" && entry.message.role === "user");
  if (first?.type !== "message" || first.message.role !== "user") return undefined;
  const number = /\bT(\d+)\b/.exec(JSON.stringify(first.message.content))?.[1];
  if (!number) return undefined;
  const task = `T${number}`;
  const json = await new Promise<string | undefined>((resolve) => {
    execFile("tsk", ["list", task, "--json"], { cwd: root, timeout: 10_000 }, (error, stdout) => {
      resolve(error ? undefined : stdout);
    });
  });
  if (!json) return undefined;
  let notes: unknown;
  try {
    notes = (JSON.parse(json) as { notes?: unknown }[])[0]?.notes;
  } catch {
    return undefined;
  }
  if (typeof notes !== "string") return undefined;
  const found = /^Tier: (mechanical|development|design)\s*$/m.exec(notes)?.[1];
  return found === "mechanical" || found === "development" || found === "design" ? { tier: found, task } : undefined;
}

export default function guardsExtension(pi: ExtensionAPI) {
  let tier: Tier | undefined;
  let task: string | undefined;
  let resolved = false;
  let calls = 0;
  let edited = false;

  pi.on("session_start", () => {
    tier = undefined;
    task = undefined;
    resolved = false;
    calls = 0;
    edited = false;
  });

  pi.on("tool_call", async (event, ctx) => {
    const root = ctx.cwd;
    let checks: [string, Record<string, unknown>][] = [];

    // The tier's budget, when the brief names one: the tsk hand-back always
    // passes, everything else counts, and the numbers come from the plan
    // (docs/plans/README.md, Tiers). Unresolved means a person's session.
    if (!resolved) {
      resolved = true;
      const found = await tierOf(ctx, root);
      tier = found?.tier;
      task = found?.task;
    }
    if (tier) {
      const command = isToolCallEventType("bash", event) ? event.input.command.trim() : "";
      if (!command.startsWith("tsk ")) {
        calls += 1;
        const limit = LIMITS[tier];
        const blocked = `${calls} tool calls, past the ${tier} budget (${limit}). Stop now: commit nothing, run tsk status ${task} blocked --why <what made it hard> --on "main session", and report blocked: tier with what is done and what is not.`;
        if (calls > limit) return { block: true, reason: blocked };
        if (tier === "mechanical" && calls >= ORIENTATION_CALLS && !edited)
          return { block: true, reason: "no edit by call 20: report blocked: tier, naming what you could not find." };
      }
    }

    if (isToolCallEventType("bash", event)) {
      checks = BASH_HOOKS.map((hook) => [hook, { command: event.input.command }]);
    } else if (isToolCallEventType("read", event)) {
      checks = [["block-denied.sh", { file_path: path.resolve(root, event.input.path) }]];
    }

    for (const [hook, input] of checks) {
      const { code, stderr } = await runHook(root, hook, input);
      if (code === 2) return { block: true, reason: stderr.trim() || `Blocked by ${hook}` };
    }
  });

  // rustfmt after the edit, so style never costs a failed check. Silent.
  pi.on("tool_result", async (event, ctx) => {
    if (event.toolName === "edit" || event.toolName === "write") edited = true;
    if (event.isError) return;
    if (event.toolName !== "edit" && event.toolName !== "write") return;
    const file = (event.input as { path?: string }).path;
    if (!file) return;
    await runHook(ctx.cwd, "rustfmt-edited.sh", { file_path: path.resolve(ctx.cwd, file) });
  });
}
