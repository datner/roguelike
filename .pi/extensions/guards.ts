/**
 * guards: the project's hard rules, enforced for pi.
 *
 * The rules live once, in .claude/hooks/*.sh. This extension feeds pi's tool
 * calls to them in Claude Code's hook shape ({tool_input: …}) and honours
 * exit 2 as a refusal, as .opencode/plugins/harness.js does. Only the rules
 * that came from a real incident are kept (see docs/plans/agent-tooling.md);
 * the token-economy nudges (kb-first, limit-source-reads, lsp-for-symbols,
 * block-bash-file-reads) and slice-budget are deliberately not ported:
 * pi's read truncates itself, and a dispatched builder is its own session.
 *
 * - bash: block-shell-edits, block-git-add-dirs, block-unstaged-generated,
 *   and block-opencode-denied (run as HARNESS=opencode: it is the `git push`,
 *   `cargo run` and denied-reads rule, not opencode-specific in effect).
 * - read: the same denied-reads rule (target/, Cargo.lock, …).
 * - edit/write: rustfmt-edited, after the edit.
 *
 * A hook that cannot run (no jq, no script) fails open, as the hooks do;
 * a pi extension error would block every call, which is worse.
 */

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";
import { isToolCallEventType, type ExtensionAPI } from "@earendil-works/pi-coding-agent";

const HOOK_TIMEOUT_MS = 30_000;

const BASH_HOOKS = [
  "block-shell-edits.sh",
  "block-git-add-dirs.sh",
  "block-unstaged-generated.sh",
  "block-opencode-denied.sh",
] as const;

type HookResult = { code: number; stderr: string };

function runHook(root: string, hook: string, toolInput: Record<string, unknown>): Promise<HookResult> {
  const script = path.join(root, ".claude/hooks", hook);
  if (!existsSync(script)) return Promise.resolve({ code: 0, stderr: "" });
  return new Promise((resolve) => {
    const child = spawn("bash", [script], {
      cwd: root,
      env: { ...process.env, CLAUDE_PROJECT_DIR: root, HARNESS: "opencode" },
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

export default function guardsExtension(pi: ExtensionAPI) {
  pi.on("tool_call", async (event, ctx) => {
    const root = ctx.cwd;
    let checks: [string, Record<string, unknown>][] = [];

    if (isToolCallEventType("bash", event)) {
      checks = BASH_HOOKS.map((hook) => [hook, { command: event.input.command }]);
    } else if (isToolCallEventType("read", event)) {
      checks = [["block-opencode-denied.sh", { file_path: path.resolve(root, event.input.path) }]];
    }

    for (const [hook, input] of checks) {
      const { code, stderr } = await runHook(root, hook, input);
      if (code === 2) return { block: true, reason: stderr.trim() || `Blocked by ${hook}` };
    }
  });

  // rustfmt after the edit, so style never costs a failed check. Silent.
  pi.on("tool_result", async (event, ctx) => {
    if (event.isError) return;
    if (event.toolName !== "edit" && event.toolName !== "write") return;
    const file = (event.input as { path?: string }).path;
    if (!file) return;
    await runHook(ctx.cwd, "rustfmt-edited.sh", { file_path: path.resolve(ctx.cwd, file) });
  });
}
