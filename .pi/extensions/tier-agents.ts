/**
 * Tier agents: start a focused session without the tsk dispatch workflow.
 *
 * /development-agent [plan [slice]]
 * /mechanical-agent [plan [slice]]
 * /design-agent [plan [slice]]
 *
 * A plan without a slice opens a native picker for its ready slices. Selection
 * happens before the session switch, so the discarded options never enter the
 * new agent's context.
 */

import { execFile } from "node:child_process";
import { readdir } from "node:fs/promises";
import path from "node:path";
import { promisify } from "node:util";
import type { ExtensionAPI, ExtensionCommandContext, ModelChangeEntry, ThinkingLevelChangeEntry } from "@earendil-works/pi-coding-agent";
import type { ThinkingLevel } from "@earendil-works/pi-ai";
import type { AutocompleteItem } from "@earendil-works/pi-tui";

const execFileAsync = promisify(execFile);

const AGENTS = {
	development: { family: "sonnet", thinking: "medium" },
	mechanical: { family: "haiku", thinking: "medium" },
	design: { family: "opus", thinking: "high" },
} as const;

type Tier = keyof typeof AGENTS;

type ReadySlice = {
	plan: string;
	number: string;
	title: string;
	tier: string;
	label: string;
};

const SLICE_NUMBER = /^[0-9]+[a-z]?$/;

async function planNames(cwd: string): Promise<string[]> {
	const files = await readdir(path.join(cwd, "docs", "plans"));
	return files
		.filter((file) => file.endsWith(".md") && file !== "README.md")
		.map((file) => file.slice(0, -3))
		.sort();
}

async function plansSh(cwd: string, args: string[]): Promise<string> {
	const { stdout } = await execFileAsync(path.join(cwd, "scripts", "plans.sh"), args, { cwd, encoding: "utf8" });
	return stdout;
}

function parseReady(output: string): ReadySlice[] {
	const slices: ReadySlice[] = [];
	for (const raw of output.split("\n")) {
		const label = raw.trim();
		const match = /^(\S+) ([0-9]+[a-z]?)\. (.*?) \[(\S+) -> [^\]]+\](?: T[0-9]+)?$/.exec(label);
		if (match) slices.push({ plan: match[1]!, number: match[2]!, title: match[3]!, tier: match[4]!, label });
	}
	return slices;
}

async function readySlices(cwd: string, plan: string): Promise<ReadySlice[]> {
	return parseReady(await plansSh(cwd, ["--ready", plan])).filter((slice) => slice.plan === plan);
}

function completions(values: string[], prefix: string): AutocompleteItem[] {
	const lower = prefix.toLowerCase();
	return values.filter((value) => value.toLowerCase().startsWith(lower)).map((value) => ({ value, label: value }));
}

/** Newest available claude-code model of a family, e.g. "sonnet". */
function pickModel(ctx: ExtensionCommandContext, family: string) {
	const pattern = new RegExp(`^claude-${family}(?:-|$)`);
	return ctx.modelRegistry
		.getAvailable()
		.filter((model) => model.provider === "claude-code" && pattern.test(model.id))
		.sort((a, b) => b.id.localeCompare(a.id, undefined, { numeric: true }))[0];
}

function errorMessage(error: unknown): string {
	return error instanceof Error ? error.message : String(error);
}

function kickoffMessage(tier: Tier, plan: string | undefined, slice: string | undefined, sliceTier: string | undefined): string {
	const focus = !plan
		? "We're picking up a development task together."
		: slice
			? `Work with me on slice ${slice} of the \`${plan}\` plan. Run \`scripts/plans.sh ${plan} ${slice}\` and read the plan's Decisions and Read first material before editing. Confirm your understanding and any blocking questions, then implement it with me.`
			: `Work with me on the \`${plan}\` plan.`;
	const handHold =
		tier === "mechanical" && sliceTier && sliceTier !== "mechanical"
			? "Because you are the mechanical agent on a higher-tier slice, ask me to hand-hold you through the plan: work one step at a time, confirm each step with me before proceeding, and keep strict focus on the selected slice."
			: "";
	return [
		`We are working together on a slice outside the normal tsk dispatch workflow. You are the ${tier} agent. Follow CLAUDE.md, but do not create or dispatch a tsk task, add Tier:/Task: lines, push, or hand back through tsk. Work directly with me and commit completed work.`,
		handHold,
		focus,
	]
		.filter(Boolean)
		.join(" ");
}

/**
 * Resolve plan and slice from the args, opening a picker when only a plan is
 * given. Undefined means abort; the user has already been told why.
 */
async function resolveTarget(
	ctx: ExtensionCommandContext,
	plan: string | undefined,
	slice: string | undefined,
): Promise<{ plan?: string; slice?: string; sliceTier?: string } | undefined> {
	if (!plan) return {};
	try {
		if (!(await planNames(ctx.cwd)).includes(plan)) throw new Error(`Unknown plan: ${plan}`);
		if (slice) {
			const stdout = await plansSh(ctx.cwd, [plan, slice]);
			return { plan, slice, sliceTier: /\b(?:open|done) \((mechanical|development|design)\)/.exec(stdout)?.[1] };
		}
		const slices = await readySlices(ctx.cwd, plan);
		if (slices.length === 0) {
			ctx.ui.notify(`${plan}: no slices are ready to execute`, "info");
			return undefined;
		}
		const selected = await ctx.ui.select(`${plan}: choose a slice`, slices.map((item) => item.label));
		const chosen = slices.find((item) => item.label === selected);
		return chosen ? { plan, slice: chosen.number, sliceTier: chosen.tier } : undefined;
	} catch (error) {
		ctx.ui.notify(errorMessage(error), "error");
		return undefined;
	}
}

async function argumentCompletions(prefix: string): Promise<AutocompleteItem[] | null> {
	const cwd = process.cwd();
	const parts = prefix.trim().split(/\s+/);
	const trailing = /\s$/.test(prefix);
	try {
		if (parts.length <= 1 && !trailing) return completions(await planNames(cwd), parts[0] ?? "");
		if (parts.length === 1 || (parts.length === 2 && !trailing)) {
			const plan = parts[0]!;
			const slices = await readySlices(cwd, plan);
			return completions(slices.map((slice) => `${plan} ${slice.number}`), prefix);
		}
	} catch {
		// An unknown plan or a failing script just means no suggestions.
	}
	return null;
}

export default function (pi: ExtensionAPI) {
	// The setup entries below record the tier's model and thinking level but do
	// not apply them to the runtime; replay the latest of each when a session starts.
	pi.on("session_start", (_event, ctx) => {
		let modelChange: ModelChangeEntry | undefined;
		let thinkingLevel: ThinkingLevelChangeEntry | undefined;
		for (const entry of ctx.sessionManager.getEntries()) {
			if (entry.type === "model_change") modelChange = entry;
			if (entry.type === "thinking_level_change") thinkingLevel = entry;
		}
		if (modelChange) {
			const model = ctx.modelRegistry.getProvider(modelChange.provider)?.getModels().find((candidate) => candidate.id === modelChange.modelId);
			if (model) pi.setModel(model);
		}
		if (thinkingLevel) pi.setThinkingLevel(thinkingLevel.thinkingLevel as ThinkingLevel);
	});

	for (const [tier, config] of Object.entries(AGENTS) as [Tier, (typeof AGENTS)[Tier]][]) {
		pi.registerCommand(`${tier}-agent`, {
			description: `Start a focused ${tier} session (optionally: [plan [slice]])`,
			getArgumentCompletions: argumentCompletions,
			handler: async (args, ctx) => {
				if (!ctx.hasUI || ctx.mode === "json" || ctx.mode === "print") {
					ctx.ui.notify(`${tier}-agent requires an interactive session`, "error");
					return;
				}

				const parts = args.trim().split(/\s+/).filter(Boolean);
				if (parts.length > 2 || (parts[1] !== undefined && !SLICE_NUMBER.test(parts[1]))) {
					ctx.ui.notify(`Usage: /${tier}-agent [plan [slice]]`, "error");
					return;
				}

				const model = pickModel(ctx, config.family);
				if (!model) {
					ctx.ui.notify(`No claude-code ${config.family} model is available`, "error");
					return;
				}

				const target = await resolveTarget(ctx, parts[0], parts[1]);
				if (!target) return;
				const kickoff = kickoffMessage(tier, target.plan, target.slice, target.sliceTier);

				await ctx.waitForIdle();
				await ctx.newSession({
					setup: async (sessionManager) => {
						sessionManager.appendModelChange(model.provider, model.id);
						sessionManager.appendThinkingLevelChange(config.thinking);
						// /complaint reads this to tell its reviewer which plan and slice this session works on.
						if (target.plan) {
							sessionManager.appendCustomEntry("work-target", { tier, plan: target.plan, slice: target.slice });
						}
					},
					withSession: async (replacementCtx) => {
						await replacementCtx.sendUserMessage(kickoff);
					},
				});
			},
		});
	}
}
