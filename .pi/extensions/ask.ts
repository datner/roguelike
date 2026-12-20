import { spawn, type ChildProcess } from "node:child_process";
import { existsSync } from "node:fs";
import type { ExtensionAPI, ExtensionCommandContext, Theme } from "@earendil-works/pi-coding-agent";
import { getMarkdownTheme } from "@earendil-works/pi-coding-agent";
import {
	Box,
	type Focusable,
	Markdown,
	matchesKey,
	Spacer,
	Text,
	type TUI,
	truncateToWidth,
} from "@earendil-works/pi-tui";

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

export class AskOverlayComponent implements Focusable {
	focused = false;
	private readonly content: Markdown | Text;
	private readonly question: Text;
	private readonly heading: Text;
	private scrollOffset = 0;
	private contentWidth = -1;
	private contentLines: string[] = [];
	private readonly maxVisibleLines = 18;

	constructor(
		private readonly entry: AskEntry,
		private readonly theme: Theme,
		private readonly tui: TUI,
		private readonly done: () => void,
	) {
		this.heading = new Text(
			theme.fg("accent", theme.bold("ASK")) + theme.fg("muted", " · DeepSeek Flash"),
			0,
			0,
		);
		this.question = new Text(theme.italic(entry.question), 0, 0);
		this.content = entry.error
			? new Text(theme.fg("error", entry.error), 0, 0)
			: new Markdown(entry.answer || "(no answer)", 0, 0, getMarkdownTheme());
	}

	private layout(width: number): void {
		const innerWidth = Math.max(1, width - 4);
		if (this.contentWidth === innerWidth) return;
		this.contentWidth = innerWidth;
		this.contentLines = [
			...this.heading.render(innerWidth),
			"",
			...this.question.render(innerWidth),
			"",
			...this.content.render(innerWidth),
		];
		this.scrollOffset = Math.min(this.scrollOffset, this.maxScroll());
	}

	private maxScroll(): number {
		return Math.max(0, this.contentLines.length - this.maxVisibleLines);
	}

	handleInput(data: string): void {
		if (matchesKey(data, "escape") || matchesKey(data, "return") || matchesKey(data, "ctrl+c")) {
			this.done();
			return;
		}
		if (matchesKey(data, "up")) this.scrollOffset = Math.max(0, this.scrollOffset - 1);
		else if (matchesKey(data, "down")) this.scrollOffset = Math.min(this.maxScroll(), this.scrollOffset + 1);
		else if (matchesKey(data, "pageUp")) this.scrollOffset = Math.max(0, this.scrollOffset - this.maxVisibleLines);
		else if (matchesKey(data, "pageDown"))
			this.scrollOffset = Math.min(this.maxScroll(), this.scrollOffset + this.maxVisibleLines);
		else if (matchesKey(data, "home")) this.scrollOffset = 0;
		else if (matchesKey(data, "end")) this.scrollOffset = this.maxScroll();
		else return;
		this.tui.requestRender();
	}

	render(width: number): string[] {
		this.layout(width);
		const innerWidth = Math.max(1, width - 2);
		const border = (text: string) => this.theme.fg("border", text);
		const pad = (text: string) => truncateToWidth(text, innerWidth, "...", true);
		const row = (text: string) => border("│") + pad(text) + border("│");
		const lines = [border(`╭${"─".repeat(innerWidth)}╮`)];

		const visible = this.contentLines.slice(this.scrollOffset, this.scrollOffset + this.maxVisibleLines);
		for (const line of visible) lines.push(row(` ${line}`));
		for (let i = visible.length; i < this.maxVisibleLines; i++) lines.push(row(""));

		const canScroll = this.maxScroll() > 0;
		const position = canScroll
			? ` ${this.scrollOffset + 1}-${Math.min(this.contentLines.length, this.scrollOffset + this.maxVisibleLines)}/${this.contentLines.length}`
			: "";
		const controls = canScroll ? "↑↓ scroll • PgUp/PgDn • " : "";
		lines.push(row(this.theme.fg("dim", `${position} ${controls}Enter/Esc close`)));
		lines.push(border(`╰${"─".repeat(innerWidth)}╯`));
		return lines;
	}

	invalidate(): void {
		this.contentWidth = -1;
	}

	dispose(): void {}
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
	const pending: AskEntry[] = [];
	let presenting = false;

	async function presentNext(ctx: ExtensionCommandContext): Promise<void> {
		if (presenting || pending.length === 0) return;
		const entry = pending.shift();
		if (!entry) return;
		presenting = true;
		try {
			await ctx.ui.custom<void>(
				(tui, theme, _keybindings, done) => new AskOverlayComponent(entry, theme, tui, done),
				{
					overlay: true,
					overlayOptions: { anchor: "center", width: "80%", minWidth: 40, maxHeight: 26, margin: 2 },
				},
			);
		} catch (error) {
			ctx.ui.notify(`Could not show ask answer: ${error instanceof Error ? error.message : String(error)}`, "error");
		} finally {
			presenting = false;
			if (pending.length > 0) void presentNext(ctx);
		}
	}

	function present(ctx: ExtensionCommandContext, entry: AskEntry): void {
		if (!ctx.hasUI || ctx.mode !== "tui") return;
		pending.push(entry);
		void presentNext(ctx);
	}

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
		pending.length = 0;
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
						const entry = { question, error: result.error } satisfies AskEntry;
						pi.appendEntry("ask-result", entry);
						present(ctx, entry);
						return;
					}
					const entry = { question, answer: result.answer } satisfies AskEntry;
					pi.appendEntry("ask-result", entry);
					present(ctx, entry);
				} catch (error) {
					const message = error instanceof Error ? error.message : String(error);
					const entry = { question, error: message } satisfies AskEntry;
					pi.appendEntry("ask-result", entry);
					present(ctx, entry);
				} finally {
					running.delete(job);
				}
			})();
		},
	});
}
