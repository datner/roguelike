/**
 * guards: the project's hard rules, enforced for pi.
 *
 * The rules live once, in .claude/hooks/*.sh. This extension feeds pi's tool
 * calls to them in Claude Code's hook shape ({tool_input: …}) and honours
 * exit 2 as a refusal. Only the rules
 * that came from a real incident are kept (see docs/plans/agent-tooling.md).
 * block-bash-file-reads is one: the longer-floors builders (T8-T12) read
 * whole plans and sources with `cat`, `sed -n` and `head`, their largest
 * source of garbage context. limit-source-reads and kb-first stay out:
 * pi's read truncates itself, and the knowledge base is reached through
 * codemode. lsp-for-symbols is back as a note on the rg's result: without it
 * pi builders made 218 greps and no LSP call (audit, Dec 2026).
 * scripts/test-hooks.sh proves the shell rules.
 *
 * - bash: block-shell-edits, block-bash-file-reads, block-git-add-dirs,
 *   block-unstaged-generated, and block-denied (the `git push`, `cargo run`
 *   and denied-reads rule).
 * - read: the same denied-reads rule (target/, Cargo.lock, …).
 * - edit/write: rustfmt-edited, after the edit.
 *
 * - every tool call against the tier its brief names, so a builder stops
 *   rather than thrash (a `tsk` hand-back always passes). Every tier stops at
 *   its ORIENTATION_CALLS without an edit to a project file: T20, a design
 *   builder, read for 45 calls hoping the code would settle choices only the
 *   plan could, past the skill's 15-call rule that nothing enforced. A note
 *   at ORIENTATION_NUDGE says so before the stop. The edit itself always
 *   passes the stop, and a codemode call is one call, as below.
 * - the main session (no tier) gets MAIN_LOOKUPS calls in a row with no
 *   edit to a project file; past them the call is refused and the turn ends
 *   (`terminate`), so the owner is back in control. A message from the owner
 *   or a project edit starts the count again. It came from settling sparks
 *   slice 4: 27 lookups before writing four decisions the block had already
 *   answered, while the owner's questions waited. A codemode call is one call:
 *   batching lookups is what the owner wants.
 * - a subagent (no tier, no UI: the `subagent` tool runs `pi -p` with
 *   read-only tools) gets SUBAGENT_LOOKUPS instead: it can never edit, so
 *   the main session's five ended every explorer of the RON survey
 *   (2026-12-12) before it reported. Past them the turn ends the same way.
 *
 * - rg context over the cap is clamped (the input rewritten), not refused, and
 *   its result says so; the only rewrite, by the memory note "Guard rewrites
 *   on evidence". Each one is logged as a "guards" session entry.
 * - a codemode script counts one more call per CODEMODE_CHARS_PER_CALL it
 *   returns; a refusal inside a script tells it to use Promise.allSettled.
 *
 * A hook that cannot run (no jq, no script) fails open, as the hooks do;
 * a pi extension error would block every call, which is worse.
 */

import { execFile, spawn } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";
import { isToolCallEventType, type ExtensionAPI, type ExtensionContext } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";

const HOOK_TIMEOUT_MS = 30_000;

const LIMITS = { mechanical: 80, development: 80, design: 120 } as const;
type Tier = keyof typeof LIMITS;
/** A builder's opening calls: the plan's Scout queries, rg lookups the plan wrote on purpose. */
const SCOUT_CALLS = 3;
/** Builders thrash by orienting; no edit by this call means edit or block. */
const ORIENTATION_CALLS = { mechanical: 20, development: 25, design: 30 } as const satisfies Record<Tier, number>;
/** The slice skill's orientation rule: past it, a note rides on each result. */
const ORIENTATION_NUDGE = 15;
/** rg's context cap, block-bash-file-reads.sh's 9: past it the rg is reading the file around a hit. */
const RG_CONTEXT_CAP = 9;
/**
 * A codemode result's size that counts as one more call. A script is one call
 * however much it reads, so in codemode a call budget measured nothing; what a
 * budget protects is context, so a script pays for what it brings back.
 */
const CODEMODE_CHARS_PER_CALL = 8_000;
/** A refusal inside a script: one rejected call loses a whole Promise.all (21 scripts in the Dec 2026 audit). */
const NESTED_HINT =
  " (Inside a script: use Promise.allSettled over tool calls, so one refused call does not lose the others.)";

/**
 * Clamps rg's context flags to the cap. A rewrite, not a refusal, because the
 * result keeps the shape the agent asked for, only shorter, and the refusal cost
 * a turn whose fix the guard already knew (38 in the Dec 2026 audit). See the
 * memory note "Guard rewrites on evidence" before adding another rewrite.
 */
export function clampRgContext(command: string): { command: string; changed: string[] } {
  const changed: string[] = [];
  // Quoted text is a pattern, never a flag (`rg 'a -A12 b'`): mask it, same length, so offsets hold.
  const masked = command.replace(/'[^']*'|"(?:[^"\\]|\\.)*"/g, (q) => "_".repeat(q.length));
  const edits: [number, number, string][] = [];
  for (const seg of masked.matchAll(/(?:^|[;&|(\n])\s*(rg\b[^;&|\n]*)/g)) {
    const [whole, rg = ""] = seg;
    const base = (seg.index ?? 0) + whole.length - rg.length;
    for (const f of rg.matchAll(/(\s)(-[ABC]\s*|--(?:after-|before-)?context[=\s]+)(\d+)(?=\s|$)/g)) {
      const [, sp = "", flag = "", n = ""] = f;
      if (Number(n) <= RG_CONTEXT_CAP) continue;
      const at = base + (f.index ?? 0) + sp.length + flag.length;
      edits.push([at, at + n.length, String(RG_CONTEXT_CAP)]);
      changed.push(`${flag.trim()}${n}`);
    }
  }
  let out = command;
  for (const [from, to, text] of edits.reverse()) out = out.slice(0, from) + text + out.slice(to);
  return { command: out, changed };
}
/** The main session's lookups in a row without a project edit before the turn ends. */
const MAIN_LOOKUPS = 15;
/** Past this many, a note rides on each result. */
const MAIN_NUDGE = 10;
/**
 * A builder's calls in a row with no edit and no subagent before a note names
 * the subagents. T32, T42 and T43 (2026-12-15) each chained 20+ rg/read calls
 * tracing one question that a scout answer would have settled, though the
 * tool's own guidelines said to delegate; nothing in their loop pointed at it.
 */
const BUILDER_STREAK = 8;
/** Heavy runs that have a tool; `cargo balance --full` stays bash (a report, not a check). */
const TIMING_BASH = /--no-run\b|--timings\b/m;
const HEAVY_BASH = /(?:^|[;&|(]\s*)((?:cargo\s+(?:test|nextest)\b|cargo\s+balance\b(?![^;&|]*--full)|(?:\.\/)?scripts\/check\.sh\b))/m;
/**
 * A builder's project edits with no tick before a note asks for one. T32 and
 * T43 ticked every step in one call at hand-back (handback refuses unticked
 * steps), so the main session's card read 0% for the whole slice.
 */
const TICK_EVERY = 8;
/** A read-only subagent's calls before its turn ends: room to explore, a stop for a loop. */
const SUBAGENT_LOOKUPS = (() => {
  // The runner sets the agent's own `maxCalls` here (look 12, design 20, default 30);
  // a fixed 30 told a 12-call agent it had 30.
  const n = Number(process.env.PI_SUBAGENT_MAX_CALLS);
  return Number.isInteger(n) && n > 0 ? n : 30;
})();

/** Whether `file` is a project file: inside `root`, not a scratch path. */
function inProject(root: string, file: string | undefined): boolean {
  if (!file) return false;
  const rel = path.relative(root, path.resolve(root, file));
  return rel !== "" && !rel.startsWith("..") && !path.isAbsolute(rel);
}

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

/** A PostToolUse hook's `additionalContext`, rewritten for pi's tools. */
function hookNote(root: string, hook: string, toolInput: Record<string, unknown>): Promise<string | undefined> {
  const script = path.join(root, ".claude/hooks", hook);
  if (!existsSync(script)) return Promise.resolve(undefined);
  return new Promise((resolve) => {
    const child = execFile(
      "bash",
      [script],
      { cwd: root, timeout: HOOK_TIMEOUT_MS, env: { ...process.env, CLAUDE_PROJECT_DIR: root } },
      (error, stdout) => {
        if (error || !stdout.trim()) return resolve(undefined);
        try {
          const text = JSON.parse(stdout)?.hookSpecificOutput?.additionalContext;
          if (typeof text !== "string") return resolve(undefined);
          // The hook speaks Claude Code; pi's LSP is the rust_lsp_* tools.
          resolve(
            text
              .replace(
                /the LSP tool is deferred, load it once with ToolSearch "select:LSP", then workspaceSymbol "([^"]*)", then findReferences \/ incomingCalls/,
                'rust_lsp_workspace_symbols "$1", then rust_lsp_references',
              )
              .replace(/LSP documentSymbol/, "rust_lsp_document_symbols")
              .replace(/\(batches in a Bash call\)/, "")
              // guards refuse item.sh beside other commands.
              .replace(/ and batches with other commands/, ""),
          );
        } catch {
          resolve(undefined);
        }
      },
    );
    child.stdin?.on("error", () => {});
    child.stdin?.end(JSON.stringify({ hook_event_name: "PostToolUse", tool_input: toolInput }));
  });
}

/**
 * The tier a dispatched builder runs on, off its brief: the rl-* profile
 * exports `RL_TASK=<n>` (home.nix), whose notes carry `Tier: <tier>`. Only
 * that env: a regex on the first message budgeted an audit session that
 * merely mentioned "T6". Any doubt (no env, no tsk, no tier line) means no
 * budget, never a block.
 */
async function tierOf(root: string): Promise<{ tier: Tier; task: string } | undefined> {
  const number = /^\d+$/.exec(process.env.RL_TASK ?? "")?.[0];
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
  /** A builder's project edits since its last tsk tick, for the tick note. */
  let editsSinceTick = 0;
  /** Main session: calls since the owner's last message or the last project edit. */
  let lookups = 0;
  /**
   * Codemode scripts running now. pi emits tool_call/tool_result for each
   * tools.* call inside a script too, so without this a codemode of six reads
   * counted seven lookups, and an edit in the batch was followed by its
   * sibling reads ("4 of 5" right after four plan edits).
   */
  let codemodes = 0;
  /** An edit inside the running script: its size must not undo the reset the edit earned. */
  let editedInScript = false;
  /** rg context clamped, by call id, for the note on its result. */
  const clamped = new Map<string, string[]>();
  /**
   * Calls the owner granted through request_allowance. Only a granted prompt
   * raises it, so the model cannot give itself more. A builder keeps it for
   * the task; the main session loses it at the owner's next message.
   */
  let extra = 0;

  pi.registerTool({
    name: "request_allowance",
    label: "request_allowance",
    description:
      "Ask the owner for more tool calls after the guard's call limit has blocked you. Give the reason and how many you need; the owner grants that many, another number, or none. Never call it before the limit blocks you.",
    promptSnippet: "Ask the owner for more calls after the guard's limit blocks you",
    parameters: Type.Object({
      calls: Type.Integer({ minimum: 1, description: "How many more calls you need." }),
      why: Type.String({ description: "What you still have to find or do, and why the calls so far did not settle it." }),
    }),
    async execute(_id, params, _signal, _onUpdate, ctx) {
      const text = (t: string) => ({ content: [{ type: "text" as const, text: t }], details: {} });
      if (!ctx.hasUI) return text("Denied: no owner to ask in this session. Report what is done and what is open.");
      const asked = `+${params.calls} (as asked)`;
      const choice = await ctx.ui.select(`Claude asks for ${params.calls} more calls: ${params.why}`, [
        asked,
        "+5",
        "+custom…",
        "Deny",
      ]);
      let granted = 0;
      if (choice === asked) granted = params.calls;
      else if (choice === "+5") granted = 5;
      else if (choice === "+custom…") {
        const n = Number.parseInt((await ctx.ui.input("How many more calls?", "10"))?.trim() ?? "", 10);
        if (Number.isInteger(n) && n > 0) granted = n;
      }
      if (granted === 0) return text("Denied. Report what you found and what is still open, or ask the owner one question.");
      extra += granted;
      return text(`Granted ${granted} more calls.`);
    },
  });

  pi.on("session_start", () => {
    extra = 0;
    codemodes = 0;
    tier = undefined;
    task = undefined;
    resolved = false;
    calls = 0;
    edited = false;
    lookups = 0;
  });

  // The owner spoke (typed, or steered mid-run): the count starts again.
  pi.on("input", (event) => {
    if (event.source !== "extension") {
      lookups = 0;
      extra = 0;
      // No script outlives a turn; a lost result must not switch the guard off.
      codemodes = 0;
    }
  });

  pi.on("tool_call", async (event, ctx) => {
    const root = ctx.cwd;
    const nested = !!event.parentToolCallId;
    const why = (reason: string) => (nested ? reason + NESTED_HINT : reason);
    if (isToolCallEventType("bash", event)) {
      const { command, changed } = clampRgContext(event.input.command);
      if (changed.length) {
        event.input.command = command;
        clamped.set(event.toolCallId, changed);
        // friction.sh --pi counts these, to judge the rewrite (memory: Guard rewrites on evidence).
        pi.appendEntry("guards", { kind: "rewrite", rule: "rg-context", changed, nested });
      }
    }
    let checks: [string, Record<string, unknown>][] = [];
    /**
     * The count this call adds, taken only once every refusal below has
     * passed: a refused call ran nothing ("Nothing ran"), yet it counted, so
     * two hook refusals in a row spent two of the main session's five.
     */
    let counts: "calls" | "lookups" | undefined;

    // The tier's budget, when the brief names one: the tsk hand-back always
    // passes, everything else counts, and the numbers come from the plan
    // (docs/plans/README.md, Tiers). Unresolved means a person's session.
    if (!resolved) {
      resolved = true;
      const found = await tierOf(root);
      tier = found?.tier;
      task = found?.task;
    }
    // Heavy runs go through their tools, which queue on one machine-wide lock
    // (lib/heavy-lock.ts) and return failures, not logs. Through bash, builders
    // ran the whole game suite again and again to grep a failure (T39: twelve
    // ~45 s runs) and benches beside each other at twice the time.
    if (isToolCallEventType("bash", event)) {
      // A timing run (game-split's levers) must be the only load and run as
      // typed (--no-run or --timings: a build, never a test run): the tool's
      // queue and output summary would change the numbers it is taken for.
      const timing = TIMING_BASH.test(event.input.command);
      const heavy = timing ? undefined : HEAVY_BASH.exec(event.input.command)?.[1];
      if (heavy)
        return {
          block: true,
          reason: why(
            `Blocked: ${heavy.trim()} in bash. Use the tool: cargo_test (package, filter: one failing test, never the whole suite again), balance, or project_check (mode changed, or steps). They queue so only one heavy run uses this machine at a time.`,
          ),
        };
    }
    if (tier) {
      const command = isToolCallEventType("bash", event) ? event.input.command.trim() : "";
      // The tsk tool is the hand-back path too (its brief/tick/handback/block), so it never counts.
      // A codemode call is one call: its nested tools.* calls never count,
      // as the main session's count. T20 hit its stop at "call 30" mostly
      // on reads inside its batches.
      if (
        codemodes === 0 &&
        !command.startsWith("tsk ") &&
        event.toolName !== "tsk" &&
        event.toolName !== "request_allowance"
      ) {
        counts = "calls";
        const next = calls + 1;
        const limit = LIMITS[tier] + extra;
        const blocked = `${next} tool calls, past the ${tier} budget (${limit}). Stop now: if the work is close, ask the owner with request_allowance (calls, why); otherwise commit nothing, run tsk status ${task} blocked --why <what made it hard> --on "main session", and report blocked: tier with what is done and what is not.`;
        if (next > limit) return { block: true, reason: why(blocked) };
        const orient = ORIENTATION_CALLS[tier];
        // The edit itself always passes: the stop says "edit now", and T20's
        // edit and write were refused by it.
        if (next >= orient && !edited && event.toolName !== "edit" && event.toolName !== "write")
          return {
            block: true,
            reason: why(
              `no edit to a project file by call ${orient} (${tier}). Reads are over: edit now, or block with the tsk tool (action block): why = the choice the plan does not make or the site you could not find, options = one suggested answer each.`,
            ),
          };
      }
    } else if (
      (event.toolName === "edit" || event.toolName === "write") &&
      inProject(root, (event.input as { path?: string }).path)
    ) {
      // pi checks every call of a message before any runs, so a lookup sent
      // beside the edit was checked against the count the edit's result would
      // have cleared. The edit resets it when checked; one that then fails
      // costs at most one fresh count.
      lookups = 0;
    } else if (
      codemodes === 0 &&
      event.toolName !== "tsk" &&
      event.toolName !== "request_allowance" &&
      event.toolName !== "edit" &&
      event.toolName !== "write"
    ) {
      // A codemode call is one call: its nested tools.* calls never count.
      counts = "lookups";
      // No UI means print mode: the subagent tool's `pi -p`, never the owner's session.
      const limit = (ctx.hasUI ? MAIN_LOOKUPS : SUBAGENT_LOOKUPS) + extra;
      if (lookups + 1 > limit)
        return {
          block: true,
          terminate: !ctx.hasUI,
          reason: why(
            ctx.hasUI
            ? `${limit} calls since the owner's last message with no edit to a project file. Call request_allowance (calls, why) to ask the owner for more, or end the turn: tell the owner what you found and what you will write, or the one question you need answered.`
            : `${SUBAGENT_LOOKUPS} calls, the subagent budget. The turn ends here: report what you found and what is still open.`,
          ),
        };
    }

    // A symbol lookup by rg is the LSP's job. A note after the fact was ignored
    // (the owner: "the LSP is never used unless I ask"), so it is a refusal now.
    // A builder's first calls are its plan's Scout queries, which are rg lookups
    // by design, so a builder gets the refusal from its 4th call on.
    if (isToolCallEventType("bash", event) && (!tier || calls >= SCOUT_CALLS)) {
      const note = await hookNote(root, "lsp-for-symbols.sh", { command: event.input.command });
      if (note?.includes("looked up definitions")) {
        return {
          block: true,
          reason:
            why(
              "Blocked: a symbol lookup by rg. To read a definition: scripts/item.sh NAME... alone in its bash call (it finds the file; no LSP step first). For uses: rust_lsp_references; for a file's items: rust_lsp_document_symbols; in codemode they are tools.rust_lsp_*. rg stays for text that is not a symbol.",
            ),
        };
      }
    }

    // Counted only once nothing above refused it, so a refused script never
    // leaves the depth raised (pi sends no tool_result for a blocked call).
    if (event.toolName === "codemode") codemodes += 1;

    if (isToolCallEventType("bash", event)) {
      checks = BASH_HOOKS.map((hook) => [hook, { command: event.input.command }]);
    } else if (isToolCallEventType("read", event)) {
      checks = [["block-denied.sh", { file_path: path.resolve(root, event.input.path) }]];
    }

    for (const [hook, input] of checks) {
      const { code, stderr } = await runHook(root, hook, input);
      if (code === 2) return { block: true, reason: why(stderr.trim() || `Blocked by ${hook}`) };
    }
    if (event.toolName === "tsk" && (event.input as { action?: string }).action === "tick") editsSinceTick = 0;
    if (counts === "calls") {
      calls += 1;
      // A builder's lookup streak, for the delegation note: a subagent call ends it.
      lookups = event.toolName === "subagent" ? 0 : lookups + 1;
    } else if (counts === "lookups") lookups += 1;
  });

  // rustfmt after the edit, so style never costs a failed check. Silent.
  pi.on("tool_result", async (event, ctx) => {
    /**
     * Notes go after the result's text, tagged so they can't be read as the
     * tool's output. Each is logged by rule: friction.sh --pi counts them. A new
     * `content` drops the tool's structuredContent unless it is passed on, and a
     * codemode script reads that.
     */
    type Note = { rule: string; text: string } | undefined;
    const append = (notes: Note[]) => {
      const given = notes.filter((n) => !!n);
      if (!given.length) return undefined;
      const nested = !!event.parentToolCallId;
      for (const { rule } of given) pi.appendEntry("guards", { kind: "note", rule, nested });
      return {
        content: [
          ...event.content,
          ...given.map(({ text }) => ({ type: "text" as const, text: `\n<guard>${text}</guard>` })),
        ],
        ...(event.structuredContent === undefined ? {} : { structuredContent: event.structuredContent }),
      };
    };
    let sizeNote: Note;
    if (event.toolName === "codemode") {
      codemodes = Math.max(0, codemodes - 1);
      if (codemodes === 0 && !event.parentToolCallId) {
        const size = event.content.reduce((n, c) => n + (c.type === "text" ? c.text.length : 0), 0);
        const more = Math.floor(size / CODEMODE_CHARS_PER_CALL);
        if (more > 0 && !(editedInScript && !tier)) {
          if (tier) calls += more;
          else lookups += more;
          sizeNote = {
            rule: "script-size",
            text: `This script returned ${Math.round(size / 1000)}k chars, counted as ${more + 1} calls. Filter in the script and return only what the next step needs.`,
          };
        }
        editedInScript = false;
      }
    }
    const rewrite = clamped.get(event.toolCallId);
    clamped.delete(event.toolCallId);
    const clampNote: Note = rewrite && {
      rule: "rg-context",
      text: `rg context ${rewrite.join(", ")} was clamped to ${RG_CONTEXT_CAP} lines, the cap: this output is shorter than you asked. For more of a file, Read at the hit's line with offset/limit.`,
    };
    const file = (event.input as { path?: string }).path;
    // A scratch edit (/tmp) would dodge the orientation stop; only the project counts.
    if ((event.toolName === "edit" || event.toolName === "write") && !event.isError && inProject(ctx.cwd, file)) {
      edited = true;
      lookups = 0;
      editsSinceTick += 1;
      if (codemodes > 0) editedInScript = true;
    }
    // rg exits 1 on no match: the clamp note rides on errors too.
    if (event.isError) return append([clampNote]);
    const nudge: Note =
      tier && codemodes === 0 && !edited && calls >= ORIENTATION_NUDGE
        ? {
            rule: "orientation",
            text: `${calls} calls, no edit yet (stop at ${ORIENTATION_CALLS[tier]}). A question that needs a decision, not a lookup, is a tsk block now; more reading will not settle it.`,
          }
        : !tier && ctx.hasUI && codemodes === 0 && lookups >= MAIN_NUDGE && lookups <= MAIN_LOOKUPS
          ? {
              rule: "main-budget",
              text: `${lookups} of ${MAIN_LOOKUPS} calls with no edit since the owner's message. If no line you are about to write depends on the next lookup, write now.`,
            }
          : tier && codemodes === 0 && lookups >= BUILDER_STREAK && lookups % BUILDER_STREAK === 0
            ? {
                rule: "delegate",
                text: `${lookups} calls in a row with no edit and no subagent. The question they chase (how X spawns, where Y is decided, what a change touches) is one subagent call: scout for code, design or lore for the docs, content for data/. Its answer costs a few hundred tokens; these hits stay in your context for the rest of the slice.`,
              }
            : tier && codemodes === 0 && editsSinceTick >= TICK_EVERY && editsSinceTick % TICK_EVERY === 0
              ? {
                  rule: "tick",
                  text: `${editsSinceTick} edits since your last tick. If a step (a slice bullet) is built and compiles, tick it now with the tsk tool: the board's progress comes only from ticks.`,
                }
              : undefined;
    // An rg for a Rust definition: the rg runs, and its result carries the
    // call that replaces the rg-then-read loop (a note, not a block: blocks
    // got reworded around).
    if (event.toolName === "bash") {
      const note = await hookNote(ctx.cwd, "lsp-for-symbols.sh", event.input as Record<string, unknown>);
      const rqNote = await hookNote(ctx.cwd, "rq-for-data.sh", event.input as Record<string, unknown>);
      return append([
        clampNote,
        note ? { rule: "lsp-for-symbols", text: note } : undefined,
        rqNote ? { rule: "rq-for-data", text: rqNote } : undefined,
        nudge,
      ]);
    }
    if (event.toolName !== "edit" && event.toolName !== "write") {
      return append([sizeNote, nudge]);
    }
    if (!file) return;
    await runHook(ctx.cwd, "rustfmt-edited.sh", { file_path: path.resolve(ctx.cwd, file) });
  });
}
