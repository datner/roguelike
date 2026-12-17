/**
 * tsk: the task board as one tool, for the main session and for slice builders.
 *
 * The bare CLI left both sides to improvise its sharp edges: a hand-back with
 * no commit or unticked steps, a relaunch refused because the old rex tab was
 * still open, a landing that stopped on a dirty tree, a dispatch of a slice
 * whose plan was never pushed, `tsk list` unfiltered flooding the context.
 * Each action here checks what the process requires before it touches the
 * board, and says what to do when it refuses.
 *
 * Builders (RL_TASK set by the rl-* profile) get brief, show, tick, handback
 * and block, on their own task only. The main session gets board, show,
 * dispatch, land and finish. A call outside a role's list is refused, so a
 * builder cannot mark anything done and the main session cannot build.
 *
 * Landing resolves conflicts in generated files itself: parallel slices all
 * rewrite docs/MAP.md's sizes and their plan's `open_slices`, so nearly every
 * landing used to stop on a conflict nobody had to decide. Those files are
 * rebuilt from the tree, so either side is taken and the generator rerun; only
 * a conflict in a file someone wrote stops the landing.
 */

import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";
import { StringEnum } from "@earendil-works/pi-ai";
import { Type, type Static } from "typebox";

const BUILDER_ACTIONS = ["brief", "show", "tick", "handback", "block"] as const;
const MAIN_ACTIONS = ["board", "show", "dispatch", "reply", "land", "finish"] as const;
/** Who a builder's hand-back waits on: board-watch wakes the main session for this exact text. */
const MAIN_SESSION = "main session";

const parameters = Type.Object({
  action: StringEnum(
    ["board", "brief", "show", "tick", "handback", "block", "dispatch", "reply", "land", "finish"] as const,
    {
      description:
        "Builder: brief (your task's notes, steps, block, review), show, tick (steps), handback (review: needs a clean tree, a commit, all steps ticked, one check per Done-when clause), block (why, needs, options). Main session: board (open tasks by status), show, dispatch (checks the plan is pushed; again closes the old tab), reply (answer a blocked task's block and send it to its running agent, so a plan gap needs no relaunch), land (cherry-pick a review task's commits onto main; resolves and regenerates MAP, memory index and plan frontmatter itself, stops only on other conflicts), finish (done, close its tab, clean, delete the landed branch).",
    },
  ),
  task: Type.Optional(
    Type.String({ description: "T-number, e.g. T19 or 19. A builder's own task is the default and the only one allowed." }),
  ),
  thread: Type.Optional(Type.String({ description: "board: only this thread (a plan's name)." })),
  steps: Type.Optional(
    Type.Array(Type.String(), { description: "tick: step short ids, or 1-based positions, to mark done." }),
  ),
  done: Type.Optional(Type.String({ description: "handback: what was done; defaults to the last commit's subject and hash." })),
  checks: Type.Optional(
    Type.Array(Type.String(), { description: "handback: one per clause of Done when:, each backed by output you saw." }),
  ),
  why: Type.Optional(Type.String({ description: "block: the one thing that stops the work." })),
  needs: Type.Optional(Type.String({ description: "block: what would unblock it." })),
  options: Type.Optional(Type.Array(Type.String(), { description: "block: one suggested answer each." })),
  text: Type.Optional(Type.String({ description: "reply: the answer to the block, sent to the running builder." })),
  again: Type.Optional(Type.Boolean({ description: "dispatch: relaunch a dispatched task (closes its old tab first)." })),
});
type Params = Static<typeof parameters>;

/**
 * What a codemode script gets: the board as rows, a task as its tsk JSON, any
 * other action as its message. Scripts parsed the board's text before (session
 * audit, Dec 2026). Errors stay thrown: a script's catch gets the reason.
 */
const BoardRow = Type.Object({
  number: Type.Integer(),
  title: Type.String(),
  status: Type.String(),
  assignee: Type.Optional(Type.String()),
  thread: Type.Optional(Type.String()),
  waitsOn: Type.Array(Type.Integer(), { description: "Open tasks this one runs after." }),
});
const outputSchema = Type.Object({
  action: Type.String(),
  message: Type.String({ description: "The text the model reads." }),
  board: Type.Optional(Type.Array(BoardRow)),
  task: Type.Optional(Type.Unknown({ description: "brief/show/tick: the task as tsk list --json gives it." })),
});

type Step = { short_id: string; text: string; done: boolean };
type Task = {
  number: number;
  title: string;
  status: string;
  assignee?: string;
  thread?: string;
  notes?: string;
  steps?: Step[];
  after?: { task: number; done: boolean }[];
  block?: { why?: string; needs?: string; options?: string[]; on?: string; by?: string } | null;
  review?: { done?: string; checks?: { text: string; state: string }[]; on?: string; by?: string } | null;
  activity?: { kind: string; detail?: { branch?: string } | null }[];
};

export default function tskExtension(pi: ExtensionAPI) {
  const own = /^\d+$/.exec(process.env.RL_TASK ?? "")?.[0];
  const builder = own !== undefined;

  async function sh(cwd: string, cmd: string, args: string[], signal?: AbortSignal) {
    const r = await pi.exec(cmd, args, { cwd, signal, timeout: 120_000 });
    return { code: r.code, out: `${r.stdout}${r.stderr}`.trim(), stdout: r.stdout.trim() };
  }

  async function root(cwd: string, signal?: AbortSignal): Promise<string> {
    const top = await sh(cwd, "git", ["rev-parse", "--show-toplevel"], signal);
    if (top.code !== 0) throw new Error("tsk needs a git workspace");
    return top.stdout;
  }

  function number(params: Params): string {
    if (builder) {
      const asked = params.task?.replace(/^T/i, "");
      if (asked !== undefined && asked !== own) throw new Error(`you are T${own}; the tsk tool only touches your own task`);
      return own!;
    }
    const n = params.task?.replace(/^T/i, "");
    if (!n || !/^\d+$/.test(n)) throw new Error("task is required: a T-number such as T19");
    return n;
  }

  async function load(cwd: string, n: string, signal?: AbortSignal): Promise<Task> {
    const r = await sh(cwd, "tsk", ["list", `T${n}`, "--json"], signal);
    if (r.code !== 0) throw new Error(`tsk list T${n} failed: ${r.out}`);
    const task = (JSON.parse(r.stdout) as Task[])[0];
    if (!task) throw new Error(`no task T${n}`);
    return task;
  }

  function render(t: Task, withNotes: boolean): string {
    const lines = [
      `T${t.number} ${t.title} [${t.status}]${t.assignee ? ` @${t.assignee}` : ""}${t.thread ? ` #${t.thread}` : ""}`,
    ];
    if (t.after?.length) lines.push(`after: ${t.after.map((a) => `T${a.task}${a.done ? " (done)" : " (open)"}`).join(", ")}`);
    if (withNotes && t.notes) lines.push("", t.notes.trim());
    if (t.steps?.length) {
      lines.push("", "steps:");
      t.steps.forEach((s, i) => lines.push(`  ${i + 1}. [${s.done ? "x" : " "}] ${s.short_id}  ${s.text}`));
    }
    if (t.block) {
      const b = t.block;
      lines.push("", `block (by ${b.by}, on ${b.on}): ${b.why ?? ""}`);
      if (b.needs) lines.push(`  needs: ${b.needs}`);
      for (const o of b.options ?? []) lines.push(`  option: ${o}`);
    }
    if (t.review) {
      const r = t.review;
      lines.push("", `review (by ${r.by}, on ${r.on}): ${r.done ?? ""}`);
      for (const c of r.checks ?? []) lines.push(`  [${c.state}] ${c.text}`);
    }
    return lines.join("\n");
  }

  /** Rex windows a dispatch of this task left open (labelled t<N>-<profile>); empty off rex. */
  async function taskWindows(cwd: string, n: string, signal?: AbortSignal): Promise<string[]> {
    const r = await sh(cwd, "rex", ["window", "ls", "--json"], signal);
    if (r.code !== 0) return [];
    try {
      const wins = (JSON.parse(r.stdout) as { windows?: { window_id: string; label: string }[] }).windows ?? [];
      return wins.filter((w) => new RegExp(`^t${n}-`).test(w.label)).map((w) => w.window_id);
    } catch {
      return [];
    }
  }

  async function closeWindows(cwd: string, n: string, signal?: AbortSignal): Promise<number> {
    const ids = await taskWindows(cwd, n, signal);
    for (const id of ids) await sh(cwd, "rex", ["window", "close", id], signal);
    return ids.length;
  }

  function planOf(t: Task): string | undefined {
    return /^Plan:\s*(\S+\.md)/m.exec(t.notes ?? "")?.[1];
  }

  /** Files rebuilt whole by a generator; a conflict in one is resolved by regenerating it. */
  const GENERATED = new Set(["docs/MAP.md", "docs/memory/README.md"]);
  /** Frontmatter keys `plans.sh --sync` writes from a plan's slice headings. */
  const SYNCED_KEY = /^(type|status|open_slices):/;

  /**
   * Takes main's side of every conflict hunk in a plan whose hunks touch only the
   * synced frontmatter keys; false (file untouched) if any hunk touches anything else.
   */
  async function resolvePlanFrontmatter(cwd: string, file: string): Promise<boolean> {
    const full = path.join(cwd, file);
    const lines = (await readFile(full, "utf8")).split("\n");
    const out: string[] = [];
    let side: "ours" | "base" | "theirs" | null = null;
    for (const line of lines) {
      if (line.startsWith("<<<<<<< ")) side = "ours";
      else if (side && line.startsWith("||||||| ")) side = "base";
      else if (side && line === "=======") side = "theirs";
      else if (side && line.startsWith(">>>>>>> ")) side = null;
      else if (side) {
        if (line.trim() && !SYNCED_KEY.test(line)) return false;
        if (side === "ours") out.push(line);
      } else out.push(line);
    }
    await writeFile(full, out.join("\n"));
    return true;
  }

  /** Reruns every generator check.sh would; returns the generated paths it changed. */
  async function regenerate(cwd: string, signal?: AbortSignal): Promise<string[]> {
    for (const [cmd, args] of [
      ["scripts/map.sh", []],
      ["scripts/memory-index.sh", []],
      ["scripts/plans.sh", ["--sync"]],
    ] as const) {
      const r = await sh(cwd, cmd, [...args], signal);
      if (r.code !== 0) throw new Error(`${cmd} failed while landing:\n${r.out}`);
    }
    const st = await sh(cwd, "git", ["status", "--porcelain", "--", ...GENERATED, "docs/plans"], signal);
    return st.stdout ? st.stdout.split("\n").map((l) => l.slice(3)) : [];
  }

  /**
   * Resolves a stopped cherry-pick whose conflicts are all in generated files and
   * continues it; returns the paths it could not resolve (the cherry-pick is left stopped).
   */
  async function resolveGenerated(cwd: string, signal?: AbortSignal): Promise<string[]> {
    const u = await sh(cwd, "git", ["diff", "--name-only", "--diff-filter=U"], signal);
    const files = u.stdout.split("\n").filter(Boolean);
    if (!files.length) return ["(no conflicted paths found)"];
    const real: string[] = [];
    const resolved: string[] = [];
    for (const f of files) {
      if (GENERATED.has(f)) {
        await sh(cwd, "git", ["checkout", "--ours", "--", f], signal);
        resolved.push(f);
      } else if (/^docs\/plans\/[^/]+\.md$/.test(f) && (await resolvePlanFrontmatter(cwd, f))) resolved.push(f);
      else real.push(f);
    }
    // Staged either way, so a stopped landing lists only the files someone has to decide.
    if (resolved.length) await sh(cwd, "git", ["add", "--", ...resolved], signal);
    if (real.length) return real;
    const changed = await regenerate(cwd, signal);
    if (changed.length) await sh(cwd, "git", ["add", "--", ...changed], signal);
    const c = await sh(cwd, "git", ["-c", "core.editor=true", "cherry-pick", "--continue"], signal);
    if (c.code !== 0) throw new Error(`cherry-pick --continue failed after resolving generated files:\n${c.out}`);
    return [];
  }

  // Set per call in execute, so every return carries its action without passing it around.
  let action = "";
  const text = (s: string, extra: { board?: Static<typeof BoardRow>[]; task?: Task } = {}) => ({
    content: [{ type: "text" as const, text: s }],
    details: {},
    structuredContent: { action, message: s, ...extra } satisfies Static<typeof outputSchema>,
  });

  pi.registerTool({
    name: "tsk",
    label: "tsk board",
    description:
      "The tsk task board with this project's process built in. Builders: brief, show, tick, handback, block on their own task. Main session: board, show, dispatch, land, finish. Prefer it to the tsk CLI: it refuses a hand-back with no commit, unticked steps or no checks, a dispatch of an unpushed plan, and a landing on a dirty tree, and it closes the old tab on a relaunch.",
    promptSnippet: "Work the tsk board: brief/tick/handback/block (builders); board/dispatch/land/finish (main session)",
    promptGuidelines: [
      "Use the tsk tool, not the tsk CLI, for the brief, ticking steps, handing back and blocking (builders), and for the board, dispatch, landing and finishing a task (main session).",
    ],
    parameters,
    outputSchema,
    async execute(_id, params, signal, _update, ctx) {
      action = String(params.action);
      const allowed: readonly string[] = builder ? BUILDER_ACTIONS : MAIN_ACTIONS;
      if (!allowed.includes(action)) {
        throw new Error(
          `${action} is not for ${builder ? `a builder (T${own})` : "the main session"}; allowed: ${allowed.join(", ")}`,
        );
      }
      const cwd = await root(ctx.cwd, signal);

      switch (action) {
        case "board": {
          const r = await sh(cwd, "tsk", ["list", "--json"], signal);
          if (r.code !== 0) throw new Error(r.out);
          const tasks = (JSON.parse(r.stdout) as Task[]).filter(
            (t) => t.status !== "done" && (!params.thread || t.thread === params.thread),
          );
          const order = ["blocked", "review", "started", "ready", "open"];
          const lines: string[] = [];
          for (const status of order) {
            const group = tasks.filter((t) => t.status === status);
            if (!group.length) continue;
            lines.push(`${status.toUpperCase()}`);
            for (const t of group) {
              const waits = (t.after ?? []).filter((a) => !a.done).map((a) => `T${a.task}`);
              const tail = [
                t.assignee ? `@${t.assignee}` : "",
                t.thread ? `#${t.thread}` : "",
                waits.length ? `after ${waits.join(",")}` : "",
              ].filter(Boolean);
              lines.push(`  T${t.number} ${t.title} ${tail.join(" ")}`.trimEnd());
            }
          }
          const order_ = new Map(order.map((s, i) => [s, i]));
          const board = tasks
            .filter((t) => order_.has(t.status))
            .sort((a, b) => (order_.get(a.status) ?? 0) - (order_.get(b.status) ?? 0))
            .map((t) => ({
              number: t.number,
              title: t.title,
              status: t.status,
              ...(t.assignee ? { assignee: t.assignee } : {}),
              ...(t.thread ? { thread: t.thread } : {}),
              waitsOn: (t.after ?? []).filter((a) => !a.done).map((a) => a.task),
            }));
          return text(lines.join("\n") || "no open tasks", { board });
        }

        case "brief":
        case "show": {
          const t = await load(cwd, number(params), signal);
          return text(render(t, true), { task: t });
        }

        case "tick": {
          const n = number(params);
          if (!params.steps?.length) throw new Error("tick needs steps: short ids or 1-based positions");
          const t = await load(cwd, n, signal);
          const done: string[] = [];
          for (const ref of params.steps) {
            const step =
              t.steps?.find((s) => s.short_id === ref) ??
              (/^\d+$/.test(ref) ? t.steps?.[Number(ref) - 1] : undefined) ??
              t.steps?.find((s) => s.short_id.startsWith(ref));
            if (!step) throw new Error(`no step '${ref}' on T${n}; steps: ${t.steps?.map((s) => s.short_id).join(", ")}`);
            if (step.done) continue;
            const r = await sh(cwd, "tsk", ["steps", `T${n}`, "toggle", step.short_id], signal);
            if (r.code !== 0) throw new Error(r.out);
            done.push(step.short_id);
          }
          const after = await load(cwd, n, signal);
          return text(`ticked ${done.length ? done.join(", ") : "nothing new"}\n${render(after, false)}`, { task: after });
        }

        case "handback": {
          const n = number(params);
          const t = await load(cwd, n, signal);
          const problems: string[] = [];
          const dirty = await sh(cwd, "git", ["status", "--porcelain"], signal);
          if (dirty.stdout) problems.push(`the tree is not clean; commit or revert:\n${dirty.stdout}`);
          const ahead = await sh(cwd, "git", ["rev-list", "--count", "origin/main..HEAD"], signal);
          if (ahead.code === 0 && Number(ahead.stdout) < 1) problems.push("no commit on this branch beyond origin/main");
          const open = (t.steps ?? []).filter((s) => !s.done);
          if (open.length) problems.push(`steps not ticked (tick them, or rename/remove ones that no longer apply): ${open.map((s) => s.short_id).join(", ")}`);
          if (!params.checks?.length) problems.push("checks is empty: one entry per clause of Done when:, each backed by output you saw");
          if (problems.length) throw new Error(`not handed back:\n- ${problems.join("\n- ")}`);
          const last = await sh(cwd, "git", ["log", "-1", "--format=%s (%h)"], signal);
          const args = ["status", `T${n}`, "review", "--on", MAIN_SESSION, "--done", params.done ?? last.stdout];
          for (const c of params.checks!) args.push("--check", c);
          const r = await sh(cwd, "tsk", args, signal);
          if (r.code !== 0) throw new Error(r.out);
          return text(`handed back T${n} on the ${MAIN_SESSION}. Stop now; do not mark it done.`);
        }

        case "block": {
          const n = number(params);
          if (!params.why) throw new Error("block needs why: the one thing that stops the work");
          const args = ["status", `T${n}`, "blocked", "--on", MAIN_SESSION, "--why", params.why];
          if (params.needs) args.push("--needs", params.needs);
          for (const o of params.options ?? []) args.push("--option", o);
          const r = await sh(cwd, "tsk", args, signal);
          if (r.code !== 0) throw new Error(r.out);
          // The builder's own pane shows blocked, not the main session's card (board-watch no longer mirrors blocked rows).
          if (process.env.REX_BLOCK) {
            const msg = Buffer.from(params.why.replace(/[\x00-\x1f\x7f]+/g, " ").trim().slice(0, 200), "utf8").toString("base64");
            process.stdout.write(`\x1b]7501;state=blocked:app=pi:kind=question:msg=${msg}\x1b\\`);
          }
          return text(`T${n} blocked on the ${MAIN_SESSION}. Stop now; leave the work in the tree.`);
        }

        case "reply": {
          const n = number(params);
          if (!params.text) throw new Error("reply needs text: the answer to the block");
          const r = await sh(cwd, "tsk", ["reply", `T${n}`, "--send", "--", params.text], signal);
          if (r.code !== 0) throw new Error(r.out);
          return text(`${r.out}\nSent to T${n}'s running agent. Check its tab: if it did not pick the reply up, dispatch with again=true.`);
        }

        case "dispatch": {
          const n = number(params);
          const t = await load(cwd, n, signal);
          if (t.status === "done") throw new Error(`T${n} is done`);
          const waits = (t.after ?? []).filter((a) => !a.done).map((a) => `T${a.task}`);
          if (waits.length) throw new Error(`T${n} runs after ${waits.join(", ")}, which are not done`);
          await sh(cwd, "git", ["fetch", "-q", "origin"], signal);
          const plan = planOf(t);
          const needed = [".pi/skills/slice/SKILL.md", ...(plan ? [plan] : [])];
          const stale = [];
          for (const file of needed) {
            const onOrigin = await sh(cwd, "git", ["ls-tree", "origin/main", "--", file], signal);
            const same = await sh(cwd, "git", ["diff", "--quiet", "origin/main", "HEAD", "--", file], signal);
            if (!onOrigin.stdout) stale.push(`${file} is not on origin/main`);
            else if (same.code !== 0) stale.push(`${file} on origin/main differs from main`);
          }
          if (stale.length) {
            throw new Error(`builders start from origin/main, which is behind: ${stale.join("; ")}. Push main (git push, from the main session), then dispatch.`);
          }
          if (params.again) {
            const closed = await closeWindows(cwd, n, signal);
            const r = await sh(cwd, "tsk", ["dispatch", `T${n}`, "--again"], signal);
            if (r.code !== 0) throw new Error(r.out);
            return text(`${closed ? `closed ${closed} old tab(s); ` : ""}${r.out}`);
          }
          const r = await sh(cwd, "tsk", ["dispatch", `T${n}`], signal);
          if (r.code !== 0) {
            const hint = /already dispatched/.test(r.out) ? "\nIt ran before: dispatch with again=true (the old tab is closed for you)." : "";
            throw new Error(`${r.out}${hint}`);
          }
          return text(r.out);
        }

        case "land": {
          const n = number(params);
          const t = await load(cwd, n, signal);
          if (t.status !== "review") throw new Error(`T${n} is ${t.status}: only a review task is landed`);
          const branch = [...(t.activity ?? [])].map((a) => a.detail?.branch).find((b) => b);
          if (!branch) throw new Error(`T${n} has no recorded branch`);
          const dirty = await sh(cwd, "git", ["status", "--porcelain"], signal);
          if (dirty.stdout) throw new Error(`main has uncommitted changes; commit or stash them first (a cherry-pick refuses on a dirty tree):\n${dirty.stdout}`);
          const cherry = await sh(cwd, "git", ["cherry", "HEAD", branch], signal);
          const todo = cherry.stdout.split("\n").filter((l) => l.startsWith("+")).map((l) => l.slice(2));
          if (!todo.length) return text(`nothing to land: every commit of ${branch} is already on main`);
          const log: string[] = [];
          for (const sha of todo) {
            const r = await sh(cwd, "git", ["cherry-pick", sha], signal);
            let note = "";
            if (r.code !== 0) {
              const real = await resolveGenerated(cwd, signal);
              if (real.length) {
                throw new Error(
                  `cherry-pick of ${sha.slice(0, 7)} stopped on conflicts in:\n${real.join("\n")}\nGenerated files (MAP, memory index, plan frontmatter) are resolved by tsk land; these are not. Resolve them, git add those paths, GIT_EDITOR=true git cherry-pick --continue, then project_check (changed), commit what it regenerates, and finish.`,
                );
              }
              note = " (generated files regenerated)";
            }
            log.push(sha.slice(0, 7) + note);
          }
          // Main moved under the slice, so its generated files may be stale even without a conflict.
          const stale = await regenerate(cwd, signal);
          if (stale.length) {
            await sh(cwd, "git", ["add", "--", ...stale], signal);
            const a = await sh(cwd, "git", ["commit", "--amend", "--no-edit"], signal);
            if (a.code !== 0) throw new Error(`amending regenerated files into the landed commit failed:\n${a.out}`);
            log.push(`amended with regenerated ${stale.join(", ")}`);
          }
          return text(`landed ${log.join(", ")} from ${branch}. Next: project_check (changed), then tsk finish.`);
        }

        case "finish": {
          const n = number(params);
          const t = await load(cwd, n, signal);
          const branch = [...(t.activity ?? [])].map((a) => a.detail?.branch).find((b) => b);
          const out: string[] = [];
          const done = await sh(cwd, "tsk", ["status", `T${n}`, "done"], signal);
          if (done.code !== 0) throw new Error(done.out);
          out.push(done.out);
          out.push(`closed ${await closeWindows(cwd, n, signal)} tab(s)`);
          const clean = await sh(cwd, "tsk", ["clean", `T${n}`], signal);
          out.push(clean.out);
          // tsk keeps a cherry-picked branch ("not merged"); delete it only when every commit is on main.
          if (branch) {
            const cherry = await sh(cwd, "git", ["cherry", "HEAD", branch], signal);
            // A conflict resolution changes the patch id, so also match by subject on main.
            const pending = cherry.stdout.split("\n").filter((l) => l.startsWith("+")).map((l) => l.slice(2));
            let unmatched = 0;
            for (const sha of pending) {
              const subject = (await sh(cwd, "git", ["log", "-1", "--format=%s", sha], signal)).stdout;
              const onMain = await sh(cwd, "git", ["log", "--format=%s", `${branch}..HEAD`], signal);
              if (!onMain.stdout.split("\n").includes(subject)) unmatched += 1;
            }
            if (cherry.code === 0 && unmatched === 0) {
              const del = await sh(cwd, "git", ["branch", "-D", branch], signal);
              out.push(del.code === 0 ? `deleted ${branch} (all its commits are on main)` : del.out);
            } else {
              out.push(`kept ${branch}: it has commits not on main`);
            }
          }
          return text(out.filter(Boolean).join("\n"));
        }

        default:
          throw new Error(`unknown action ${action}`);
      }
    },
  });
}
