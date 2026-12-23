/**
 * /chore <small task>: an isolated cheap agent does one tiny edit ("rewrite
 * this function", "add this config key") and the extension commits it.
 *
 * Economy comes from what the child is not given: no extensions, MCP, skills,
 * context files or thinking, no shell, and a hard wall-clock cap. It runs in
 * the background, so the main session's context never sees the work, only a
 * one-line notice.
 *
 * - Needs a clean tree: the commit then holds exactly the chore, never the
 *   owner's other changes. A chore that touches nothing commits nothing.
 * - The child ends with `COMMIT: <conventional message>`; the commit uses it.
 * - No shell means no checks run: run `project_check` after if it matters.
 */

import { execFile, spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import { existsSync } from "node:fs";
import { promisify } from "node:util";
import type { ExtensionAPI, ExtensionCommandContext } from "@earendil-works/pi-coding-agent";

const execFileAsync = promisify(execFile);

const CHORE_MODEL = "opencode-go/deepseek-v4.1-flash";
const TIMEOUT_MS = 120_000;

const SYSTEM_PROMPT = `You do one very small chore in this repository, then stop.
- Look only at what the chore names: grep or read the exact lines you need, never whole files or the wider codebase.
- Make the smallest edit that does it, with the edit tool. No refactors, no extras, no new files unless asked. Match the surrounding style; no unwrap/expect in library Rust code outside tests.
- You cannot run commands. Do not claim anything was tested.
- If the chore is not small or is ambiguous, change nothing and say why in one line.
- Your final line must be: COMMIT: <conventional commit message scoped by crate, e.g. "feat(game): add X", "docs: fix Y">`;

function errorMessage(error: unknown): string {
	return error instanceof Error ? error.message : String(error);
}

function piInvocation(args: string[]): { command: string; args: string[] } {
	const entry = process.argv[1];
	if (entry && existsSync(entry)) return { command: process.execPath, args: [entry, ...args] };
	return { command: "pi", args };
}

async function git(cwd: string, args: string[]): Promise<string> {
	const { stdout } = await execFileAsync("git", args, { cwd, encoding: "utf8" });
	return stdout;
}

type Result = { output: string; error?: string };

function runChild(cwd: string, chore: string, signal: AbortSignal): Promise<Result> {
	const args = [
		"--print",
		"--no-session",
		"--no-extensions",
		"--no-mcp",
		"--no-skills",
		"--no-prompt-templates",
		"--no-context-files",
		"--no-themes",
		"--no-approve",
		"--tools",
		"read,grep,find,ls,edit,write",
		"--thinking",
		"off",
		"--system-prompt",
		SYSTEM_PROMPT,
		"--model",
		CHORE_MODEL,
		`Chore:\n${chore}`,
	];
	return new Promise((resolve) => {
		let stdout = "";
		let stderr = "";
		let child: ChildProcess;
		try {
			const inv = piInvocation(args);
			child = spawn(inv.command, inv.args, { cwd, shell: false, stdio: ["ignore", "pipe", "pipe"] });
		} catch (error) {
			resolve({ output: "", error: errorMessage(error) });
			return;
		}
		const stop = () => child.kill("SIGTERM");
		const timer = setTimeout(stop, TIMEOUT_MS);
		signal.addEventListener("abort", stop, { once: true });
		child.stdout?.on("data", (d: Buffer) => (stdout += d.toString()));
		child.stderr?.on("data", (d: Buffer) => (stderr += d.toString()));
		child.on("error", (error) => resolve({ output: stdout.trim(), error: error.message }));
		child.on("close", (code, sig) => {
			clearTimeout(timer);
			signal.removeEventListener("abort", stop);
			const output = stdout.trim();
			if (signal.aborted) resolve({ output, error: "aborted" });
			else if (sig) resolve({ output, error: `timed out or killed (${sig})` });
			else if (code !== 0) resolve({ output, error: stderr.trim() || `pi exited with code ${code}` });
			else resolve({ output });
		});
	});
}

export default function choreExtension(pi: ExtensionAPI) {
	const running = new Set<AbortController>();

	pi.on("session_shutdown", () => {
		for (const job of running) job.abort();
	});

	async function chore(ctx: ExtensionCommandContext, task: string, job: AbortController): Promise<string> {
		const { cwd } = ctx;
		const { output, error } = await runChild(cwd, task, job.signal);
		const changed = (await git(cwd, ["status", "--porcelain"])).trim();
		if (error) {
			return changed
				? `Chore failed (${error}); left uncommitted changes:\n${changed}`
				: `Chore failed (${error}); nothing changed.`;
		}
		if (!changed) return `Chore changed nothing: ${output.split("\n").pop() ?? ""}`;
		const message = /^COMMIT:\s*(.+)$/m.exec(output)?.[1]?.trim() || `chore: ${task.slice(0, 60)}`;
		await git(cwd, ["add", "-A"]);
		await git(cwd, ["commit", "-m", message]);
		const files = changed.split("\n").length;
		return `Chore committed: ${message} (${files} file${files === 1 ? "" : "s"})`;
	}

	pi.registerCommand("chore", {
		description: "Do one tiny edit with a cheap isolated agent and commit it",
		handler: async (args, ctx) => {
			const task = args.trim();
			if (!task) {
				ctx.ui.notify("Usage: /chore <small task>", "warning");
				return;
			}
			try {
				if ((await git(ctx.cwd, ["status", "--porcelain"])).trim()) {
					ctx.ui.notify("Chore needs a clean tree: commit or stash first.", "warning");
					return;
				}
			} catch (error) {
				ctx.ui.notify(`git failed: ${errorMessage(error)}`, "error");
				return;
			}
			const job = new AbortController();
			running.add(job);
			ctx.ui.notify("Chore running in the background…", "info");
			void (async () => {
				try {
					const message = await chore(ctx, task, job);
					ctx.ui.notify(message, message.startsWith("Chore committed") ? "info" : "warning");
				} catch (error) {
					ctx.ui.notify(`Chore error: ${errorMessage(error)}`, "error");
				} finally {
					running.delete(job);
				}
			})();
		},
	});
}
