import { spawn, type ChildProcess } from "node:child_process";
import { existsSync } from "node:fs";
import type { ExtensionAPI, ExtensionCommandContext } from "@earendil-works/pi-coding-agent";
import { getMarkdownTheme } from "@earendil-works/pi-coding-agent";
import { Box, Markdown, Spacer, Text } from "@earendil-works/pi-tui";

const SYSTEM_PROMPT = `You are a lightweight, read-only research assistant.
Answer the user's question directly and concisely. Use the available read-only tools only when inspecting the current project is necessary.
Never modify files, run shell commands, or change the project. If the question lacks context, state your assumption rather than asking follow-up questions.`;
const ASK_MODEL = "opencode-go/deepseek-v4.1-flash";

interface RunningAsk {
	controller: AbortController;
	child?: ChildProcess;
}

interface AskResult {
	answer: string;
	error?: string;
	aborted: boolean;
}

interface AskEntry {
	question: string;
	answer?: string;
	error?: string;
}

function getPiInvocation(args: string[]): { command: string; args: string[] } {
	const entry = process.argv[1];
	if (entry && existsSync(entry)) {
		return { command: process.execPath, args: [entry, ...args] };
	}
	return { command: "pi", args };
}

function runAsk(ctx: ExtensionCommandContext, question: string, job: RunningAsk): Promise<AskResult> {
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
		"read,grep,find,ls",
		"--thinking",
		"off",
		"--system-prompt",
		SYSTEM_PROMPT,
	];

	args.push("--model", ASK_MODEL);
	args.push(`Question:\n${question}`);

	return new Promise((resolve) => {
		let stdout = "";
		let stderr = "";
		let settled = false;
		let killTimer: ReturnType<typeof setTimeout> | undefined;

		const finish = (result: AskResult) => {
			if (settled) return;
			settled = true;
			if (killTimer) clearTimeout(killTimer);
			job.controller.signal.removeEventListener("abort", abort);
			resolve(result);
		};

		const abort = () => {
			if (settled || !job.child || job.child.killed) return;
			job.child.kill("SIGTERM");
			killTimer = setTimeout(() => {
				if (!settled) job.child?.kill("SIGKILL");
			}, 5_000);
		};

		let child: ChildProcess;
		try {
			const invocation = getPiInvocation(args);
			child = spawn(invocation.command, invocation.args, {
				cwd: ctx.cwd,
				shell: false,
				stdio: ["ignore", "pipe", "pipe"],
			});
			job.child = child;
		} catch (error) {
			finish({ answer: "", error: error instanceof Error ? error.message : String(error), aborted: false });
			return;
		}

		child.stdout?.on("data", (data: Buffer) => {
			stdout += data.toString();
		});
		child.stderr?.on("data", (data: Buffer) => {
			stderr += data.toString();
		});
		child.on("error", (error) => {
			finish({ answer: stdout.trim(), error: error.message, aborted: false });
		});
		child.on("close", (code, signal) => {
			const answer = stdout.trim();
			if (job.controller.signal.aborted) {
				finish({ answer, aborted: true });
			} else if (code !== 0 || signal) {
				const diagnostic = stderr.trim() || `pi exited with ${signal ? `signal ${signal}` : `code ${code}`}`;
				finish({ answer, error: diagnostic, aborted: false });
			} else {
				finish({ answer, aborted: false });
			}
		});

		if (job.controller.signal.aborted) abort();
		else job.controller.signal.addEventListener("abort", abort, { once: true });
	});
}

export default function askExtension(pi: ExtensionAPI) {
	const running = new Set<RunningAsk>();

	pi.registerEntryRenderer("ask-result", (entry, _options, theme) => {
		const data = entry.data as AskEntry;
		const box = new Box(1, 1, (text) => theme.bg("customMessageBg", text));
		const heading =
			theme.fg("accent", theme.bold("ASK")) +
			theme.fg("muted", " · DeepSeek Flash");
		box.addChild(new Text(heading, 0, 0));
		box.addChild(new Spacer(1));
		box.addChild(new Text(theme.italic(data.question), 0, 0));
		box.addChild(new Spacer(1));
		if (data.error) {
			box.addChild(new Text(theme.fg("error", data.error), 0, 0));
		} else {
			box.addChild(new Markdown(data.answer || "(no answer)", 0, 0, getMarkdownTheme()));
		}
		return box;
	});

	pi.on("session_shutdown", () => {
		for (const job of running) job.controller.abort();
	});

	pi.registerCommand("ask", {
		description: "Ask an isolated read-only agent a one-off question",
		handler: async (args, ctx) => {
			const question = args.trim();
			if (!question) {
				ctx.ui.notify("Usage: /ask <question>", "warning");
				return;
			}

			const job: RunningAsk = { controller: new AbortController() };
			running.add(job);
			ctx.ui.notify("Ask running in the background…", "info");

			void (async () => {
				try {
					const result = await runAsk(ctx, question, job);
					if (result.aborted) return;
					if (result.error) {
						pi.appendEntry("ask-result", { question, error: result.error } satisfies AskEntry);
						ctx.ui.notify("Ask failed", "error");
						return;
					}
					pi.appendEntry("ask-result", { question, answer: result.answer } satisfies AskEntry);
					ctx.ui.notify("Ask answered", "info");
				} catch (error) {
					const message = error instanceof Error ? error.message : String(error);
					pi.appendEntry("ask-result", { question, error: message } satisfies AskEntry);
					ctx.ui.notify("Ask failed", "error");
				} finally {
					running.delete(job);
				}
			})();
		},
	});
}
