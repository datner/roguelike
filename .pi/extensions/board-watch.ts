/**
 * board-watch: tells the main session when a dispatched builder hands a task back.
 *
 * A builder files its hand-back `--on "main session"`, which tsk counts as "in
 * motion", so nothing on the board marks it as waiting; a review sat unseen
 * until the owner looked. This polls `tsk list --json` and, when a task enters
 * `review` or `blocked` on the main session, posts a message that wakes the
 * agent. Tasks already handed back when the session starts are only noted,
 * never announced: every new session would replay the backlog and wake the
 * agent on work it must not touch.
 *
 * A session watches only once the owner declares it the main session with
 * `/main` (`/main off` stops it). It used to assume every interactive session
 * was the main one, so a side session talking with the owner was woken to
 * audit hand-backs that were not its job. The declaration is kept in the
 * session file, so a resumed main session keeps watching. Any failure (no tsk, bad JSON) is silent: no watcher
 * may break a session.
 */

import { execFile } from "node:child_process";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

const POLL_MS = 15_000;
/** A builder's session never runs this; only the session that dispatches does. */
const BUILDER_ENV = "TSK_AGENT";
/** The session entry that records the declaration, read back on resume. */
const ENTRY = "board-watch-main";

type Row = { number: number; status: string; title: string };

function board(cwd: string): Promise<Row[] | undefined> {
  return new Promise((resolve) => {
    execFile("tsk", ["list", "--json"], { cwd, timeout: 10_000, maxBuffer: 8_000_000 }, (error, stdout) => {
      if (error) return resolve(undefined);
      try {
        resolve(JSON.parse(stdout) as Row[]);
      } catch {
        resolve(undefined);
      }
    });
  });
}

/** The hand-back's own text, for the message: what was done and what to check. */
function detail(cwd: string, number: number): Promise<{ status: string; text: string } | undefined> {
  return new Promise((resolve) => {
    execFile("tsk", ["list", `T${number}`, "--json"], { cwd, timeout: 10_000, maxBuffer: 8_000_000 }, (error, stdout) => {
      if (error) return resolve(undefined);
      try {
        const task = (JSON.parse(stdout) as Record<string, any>[])[0];
        if (!task) return resolve(undefined);
        const record = task.status === "review" ? task.review : task.block;
        if (!record || !/main/.test(String(record.on ?? ""))) return resolve(undefined);
        const lines = [`on: ${record.on}`];
        if (record.done) lines.push(`done: ${record.done}`);
        if (record.why) lines.push(`why: ${record.why}`);
        for (const check of record.checks ?? []) lines.push(`check: ${check.text}`);
        resolve({ status: task.status, text: lines.join("\n") });
      } catch {
        resolve(undefined);
      }
    });
  });
}

export default function boardWatch(pi: ExtensionAPI) {
  if (process.env[BUILDER_ENV]) return;
  let timer: ReturnType<typeof setInterval> | undefined;
  const announced = new Set<string>();

  const stop = () => {
    if (timer) clearInterval(timer);
    timer = undefined;
  };

  const start = (cwd: string) => {
    stop();
    announced.clear();
    let first = true;
    const poll = async () => {
      const seeding = first;
      const rows = await board(cwd);
      if (!rows) return;
      first = false;
      for (const row of rows) {
        if (row.status !== "review" && row.status !== "blocked") continue;
        const key = `${row.number}:${row.status}`;
        if (announced.has(key)) continue;
        // The backlog at session start is not news.
        if (seeding) {
          announced.add(key);
          continue;
        }
        const info = await detail(cwd, row.number);
        // Handed to someone else (the owner): not this session's to audit.
        if (!info) continue;
        // The status may change between list and detail; word the message by the detail.
        const { status, text } = info;
        announced.add(`${row.number}:${status}`);
        pi.sendMessage(
          {
            customType: "board-watch",
            // A block is news, not an order: building the slice in the main
            // session is what CLAUDE.md forbids.
            content:
              status === "review"
                ? `T${row.number} (${row.title}) is review on the main session. Audit it against .pi/skills/slice/SKILL.md, then land it and \`tsk edit T${row.number} --on owner\`.\n${text}`
                : `T${row.number} (${row.title}) is blocked on the main session. Tell the owner; do not build it here (CLAUDE.md, Sessions: on \`blocked: tier\`, settle the question and re-dispatch one tier up).\n${text}`,
            display: true,
          },
          { triggerTurn: true, deliverAs: "followUp" },
        );
      }
    };
    void poll();
    timer = setInterval(() => void poll(), POLL_MS);
    timer.unref();
  };

  pi.registerCommand("main", {
    description: "Declare this the main session: watch the board for hand-backs (`/main off` stops)",
    handler: async (args, ctx) => {
      const on = args.trim() !== "off";
      pi.appendEntry(ENTRY, { on });
      if (on) start(ctx.cwd);
      else stop();
      ctx.ui.setStatus("board-watch", on ? "main session" : undefined);
      ctx.ui.notify(on ? "Main session: watching the board for hand-backs" : "No longer the main session", "info");
    },
  });

  pi.on("session_start", (_event, ctx) => {
    stop();
    // Only the owner's interactive session: a `pi -p` subagent started in the
    // repo would get the wake-up mid-run and abort ("Agent is already processing").
    if (ctx.mode !== "tui") return;
    // The last declaration in this session file wins; none means a side session.
    let on = false;
    for (const entry of ctx.sessionManager.getEntries())
      if (entry.type === "custom" && entry.customType === ENTRY) on = !!(entry.data as { on?: boolean } | undefined)?.on;
    ctx.ui.setStatus("board-watch", on ? "main session" : undefined);
    if (on) start(ctx.cwd);
  });

  pi.on("session_shutdown", stop);
}
