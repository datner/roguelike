/**
 * /complaint [note]: the user disputes the working agent's last message
 * (usually about the plan or slice it is on). A persistent Opus reviewer
 * judges it against that plan.
 *
 * - The plan and slice come from the `work-target` entry the /<tier>-agent
 *   commands write; their `plans.sh` text is attached so the reviewer does not
 *   have to rediscover them.
 * - The reviewer is a file-backed child session (header `parentSession` = this
 *   session's file), recorded here as a `complaint-child` entry so later
 *   complaints resume it with its researched context.
 * - It has the full tool suite (it may edit the plan; edits elsewhere are flagged), and a hard budget (tool calls,
 *   dollars) so a petty complaint cannot run away.
 */

import { execFile } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";
import { promisify } from "node:util";
import { createAgentSession, SessionManager } from "@earendil-works/pi-coding-agent";
import type { ExtensionAPI, ExtensionCommandContext } from "@earendil-works/pi-coding-agent";

const execFileAsync = promisify(execFile);

const CHILD_ENTRY = "complaint-child";
const TARGET_ENTRY = "work-target";

/** Per complaint, not per session: a resumed reviewer gets a fresh allowance. */
const SOFT_CALLS = 12; // told to wrap up
const HARD_CALLS = 18; // aborted
const MAX_COST_USD = 1.5; // aborted
const MAX_CONTEXT_TOKENS = 120_000; // aborted: the reviewer's context is the bill

const REVIEWER_PROMPT = `You review one complaint. A working agent is implementing a plan in this repository; the user disputes its last message. Follow CLAUDE.md.

How to review:
- Treat the attached plan and slice as the authority on what the agent was asked to do. Judge the agent's message against them first.
- Verify only the specific claims in dispute, with a few targeted lookups (rq, scripts/item.sh, the LSP, a knowledge-base search). Do not survey the codebase, read whole files or re-derive the design.
- You have a small budget (about ${SOFT_CALLS} tool calls). When you have enough to rule, stop and answer.
- If the complaint is right and the fault is in the plan, fix the plan: edit only the plan file under docs/plans/ named in the attached plan, with the smallest change that settles the point. Touch no other file, and run no builds, tests or the balance bench.
- Answer in this shape: **Verdict** (one line: agent right, wrong or partly), **Why** (the evidence, with path:line), **Do instead** (the corrected answer or next step). Say so plainly if the complaint is unfounded.`;

type ChildData = { sessionFile: string; target?: string };
type Target = { tier?: string; plan: string; slice?: string };

function errorMessage(error: unknown): string {
	return error instanceof Error ? error.message : String(error);
}

function textOf(content: unknown): string {
	if (typeof content === "string") return content;
	if (!Array.isArray(content)) return "";
	return content
		.filter((block) => block?.type === "text" && typeof block.text === "string")
		.map((block) => block.text as string)
		.join("\n")
		.trim();
}

type BranchEntry = { type: string; customType?: string; data?: unknown; message?: { role?: string; content?: unknown } };

function branchOf(ctx: ExtensionCommandContext): BranchEntry[] {
	return ctx.sessionManager.getBranch() as unknown as BranchEntry[];
}

function lastAssistantText(branch: BranchEntry[]): string | undefined {
	for (let i = branch.length - 1; i >= 0; i--) {
		const entry = branch[i]!;
		if (entry.type === "message" && entry.message?.role === "assistant") {
			const text = textOf(entry.message.content);
			if (text) return text;
		}
	}
	return undefined;
}

function latestCustom<T>(branch: BranchEntry[], customType: string): T | undefined {
	for (let i = branch.length - 1; i >= 0; i--) {
		const entry = branch[i]!;
		if (entry.type === "custom" && entry.customType === customType) return entry.data as T;
	}
	return undefined;
}

function targetKey(target: Target | undefined): string | undefined {
	return target ? `${target.plan} ${target.slice ?? ""}`.trim() : undefined;
}

async function planText(cwd: string, target: Target): Promise<string> {
	const args = target.slice ? [target.plan, target.slice] : [target.plan];
	try {
		const { stdout } = await execFileAsync(path.join(cwd, "scripts", "plans.sh"), args, {
			cwd,
			encoding: "utf8",
			maxBuffer: 1 << 20,
		});
		return stdout.trim();
	} catch (error) {
		return `(could not read the plan: ${errorMessage(error)})`;
	}
}

/** Files git sees as changed; a before/after diff shows what the reviewer touched. */
async function dirtyFiles(cwd: string): Promise<Set<string>> {
	try {
		const { stdout } = await execFileAsync("git", ["status", "--porcelain"], { cwd, encoding: "utf8" });
		return new Set(stdout.split("\n").filter(Boolean).map((line) => line.slice(3)));
	} catch {
		return new Set();
	}
}

function pickOpus(ctx: ExtensionCommandContext) {
	return ctx.modelRegistry
		.getAvailable()
		.filter((model) => model.provider === "claude-code" && /^claude-opus(?:-|$)/.test(model.id))
		.sort((a, b) => b.id.localeCompare(a.id, undefined, { numeric: true }))[0];
}

export default function complaintExtension(pi: ExtensionAPI) {
	let busy = false;
	let abort: AbortController | undefined;

	pi.on("session_shutdown", () => abort?.abort());

	pi.registerCommand("complaint", {
		description: "Send the agent's last message to a persistent Opus reviewer, judged against the session's plan",
		handler: async (args, ctx) => {
			if (busy) {
				ctx.ui.notify("A complaint is already being reviewed.", "warning");
				return;
			}
			const model = pickOpus(ctx);
			if (!model) {
				ctx.ui.notify("No Opus model available.", "error");
				return;
			}
			const branch = branchOf(ctx);
			const last = lastAssistantText(branch);
			if (!last) {
				ctx.ui.notify("No assistant message to complain about.", "warning");
				return;
			}
			const note = args.trim();
			const target = latestCustom<Target>(branch, TARGET_ENTRY);
			const prior = latestCustom<ChildData>(branch, CHILD_ENTRY);
			const resume = prior && existsSync(prior.sessionFile) ? prior : undefined;
			const parent = ctx.sessionManager.getSessionFile();

			busy = true;
			abort = new AbortController();
			ctx.ui.setStatus("complaint", "complaint: Opus reviewing…");
			ctx.ui.notify(resume ? "Complaint sent to the existing reviewer…" : "Opening a reviewer session…", "info");

			let session: Awaited<ReturnType<typeof createAgentSession>>["session"] | undefined;
			let unsubscribe: (() => void) | undefined;
			let stopped: string | undefined;
			try {
				const sessionManager = resume
					? SessionManager.open(resume.sessionFile)
					: SessionManager.create(ctx.cwd, undefined, parent ? { parentSession: parent } : undefined);
				({ session } = await createAgentSession({
					cwd: ctx.cwd,
					model,
					thinkingLevel: "high",
					sessionManager,
					// The full suite: it may need to fix the plan. Scope is held by the prompt and audited after the run.
				}));
				const live = session;
				abort.signal.addEventListener("abort", () => void live.abort(), { once: true });

				// Budget: count this complaint's calls and spend, not the whole child's history.
				const startCost = live.getSessionStats().cost;
				const dirtyBefore = await dirtyFiles(ctx.cwd);
				let calls = 0;
				let warned = false;
				const stop = (why: string) => {
					if (stopped) return;
					stopped = why;
					void live.abort();
				};
				unsubscribe = live.subscribe((event) => {
					if (event.type === "tool_execution_start") {
						calls++;
						if (calls > HARD_CALLS) stop(`tool-call limit (${HARD_CALLS})`);
						else if (calls > SOFT_CALLS && !warned) {
							warned = true;
							void live.steer("Budget nearly spent. Make no more lookups unless one is essential; give your Verdict now.");
						}
					}
					if (event.type === "tool_execution_end" || event.type === "turn_end") {
						const stats = live.getSessionStats();
						if (stats.cost - startCost > MAX_COST_USD) stop(`cost limit ($${MAX_COST_USD})`);
						const used = stats.contextUsage?.tokens;
						if (used && used > MAX_CONTEXT_TOKENS) stop(`context limit (${MAX_CONTEXT_TOKENS} tokens)`);
					}
				});

				const key = targetKey(target);
				const sections: string[] = [];
				if (!resume) sections.push(REVIEWER_PROMPT);
				if (target && (!resume || resume.target !== key)) {
					sections.push(
						`The working agent's current target is slice ${target.slice ?? "(whole plan)"} of the \`${target.plan}\` plan (${target.tier ?? "unknown"} tier agent). Plan text, from scripts/plans.sh:\n<plan>\n${await planText(ctx.cwd, target)}\n</plan>`,
					);
				} else if (!target && !resume) {
					sections.push("No plan or slice is recorded for the working session; judge the message on its own merits.");
				}
				sections.push(resume ? "A new complaint about the agent's latest message:" : "The agent's last message:");
				sections.push(`<agent_message>\n${last}\n</agent_message>`);
				sections.push(note ? `The user's complaint: ${note}` : "The user gave no reason; judge it against the plan.");
				await live.prompt(sections.join("\n\n"));

				const answer = live.getLastAssistantText() ?? "(no answer)";
				if (!resume && live.sessionFile) {
					pi.appendEntry(CHILD_ENTRY, { sessionFile: live.sessionFile, target: key } satisfies ChildData);
				} else if (resume && resume.target !== key && live.sessionFile) {
					pi.appendEntry(CHILD_ENTRY, { sessionFile: live.sessionFile, target: key } satisfies ChildData);
				}
				const stats = live.getSessionStats();
				const changed = [...(await dirtyFiles(ctx.cwd))].filter((file) => !dirtyBefore.has(file));
				const stray = changed.filter((file) => !file.startsWith("docs/plans/"));
				const edits =
					(changed.length ? `\n\nReviewer edited: ${changed.join(", ")}` : "") +
					(stray.length ? `\n\n⚠ Outside docs/plans/: ${stray.join(", ")} (the reviewer was told not to)` : "");
				const footer = `${edits}\n\n_${stopped ? `stopped: ${stopped}; ` : ""}reviewer cost so far $${stats.cost.toFixed(2)}_`;
				// triggerTurn wakes the working agent so it acts on the ruling; deliverAs queues it if it is mid-run.
				pi.sendMessage(
					{
						customType: "complaint",
						content: `**Opus review** of your last message${note ? ` (user's complaint: ${note})` : ""}. The user disputed it and an independent reviewer ruled. Read the verdict, then correct course: acknowledge what was wrong, re-read any plan text the reviewer edited, and carry on. If you disagree, say why briefly and ask the user rather than arguing.\n\n${answer}${footer}`,
						display: true,
					},
					{ triggerTurn: true, deliverAs: "followUp" },
				);
			} catch (error) {
				ctx.ui.notify(`Complaint failed: ${errorMessage(error)}`, "error");
			} finally {
				unsubscribe?.();
				session?.dispose();
				busy = false;
				abort = undefined;
				ctx.ui.setStatus("complaint", undefined);
			}
		},
	});
}
