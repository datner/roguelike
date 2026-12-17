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
 * session file, so a resumed main session keeps watching. Under Rex the main
 * session also mirrors the tasks in motion as status records (`boardRecord`),
 * so its card shows every slice's state without opening a tab. Any failure (no tsk, bad JSON) is silent: no watcher
 * may break a session.
 */

import { execFile } from "node:child_process";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

const POLL_MS = 15_000;
/** A builder's session never runs this; only the session that dispatches does. */
const BUILDER_ENV = "TSK_AGENT";
/** The session entry that records the declaration, read back on resume. */
const ENTRY = "board-watch-main";

type Row = {
  number: number;
  status: string;
  title: string;
  assignee?: string | null;
  steps_done?: number | null;
  steps_total?: number | null;
  review?: { done?: string | null } | null;
  block?: { why?: string | null } | null;
};

/**
 * The board, mirrored into the terminal as OSC 7501 child records of pi's own
 * status (id `T<n>`, below pi's root record), so Rex's card for the main
 * session lists every slice in motion with its state. Open tasks are backlog
 * and left out. tsk's `review` is "done by the agent, waiting on you", which
 * is Rex's `done`; `blocked` waits on a person or the main session.
 */
function boardRecord(row: Row): string | undefined {
  // A blocked task is not mirrored: its own pane reports blocked (tsk's block action), and a blocked child kept the main session's card on blocked.
  const state = row.status === "started" ? "working" : row.status === "review" ? "done" : undefined;
  if (!state) return undefined;
  const b64 = (text: string, max: number) => {
    const line = text.replace(/[\x00-\x1f\x7f]+/g, " ").trim();
    return Buffer.from(line.length > max ? `${line.slice(0, max - 1)}…` : line, "utf8").toString("base64");
  };
  const steps = row.steps_total ? `steps ${row.steps_done ?? 0}/${row.steps_total}` : undefined;
  // A review or blocked record stays until the owner looks: it carries the
  // hand-back's own words (what was done, why it stopped), not just the state.
  const msg =
    row.status === "review"
      ? ["review", row.review?.done ?? row.assignee].filter(Boolean).join(" · ")
      : row.status === "blocked"
        ? ["blocked", row.block?.why ?? row.assignee].filter(Boolean).join(" · ")
        : [row.assignee, steps].filter(Boolean).join(" · ");
  const pairs = [`state=${state}`, `id=T${row.number}`];
  if (state === "working" && row.steps_total) pairs.push(`progress=${Math.round((100 * (row.steps_done ?? 0)) / row.steps_total)}`);
  pairs.push(`title=${b64(`T${row.number} ${row.title}`, 120)}`);
  if (msg) pairs.push(`msg=${b64(msg, 400)}`);
  return pairs.join(":");
}

function writeStatus(pairs: string) {
  process.stdout.write(`\x1b]7501;${pairs}\x1b\\`);
}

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
  /** Mirrored records by id, as last written; only Rex reads them. */
  const mirrored = new Map<string, string>();
  const mirror = !!process.env.REX_BLOCK;
  /**
   * What the main session's root record should say. A settled main session
   * with no slice running waits on the owner: no hand-back will wake it. Rex
   * has no softer state than `blocked` for that (its states are idle,
   * working, done, blocked, error), and `blocked` is what gets the owner's
   * attention. With a slice running it stays pi's `done`: board-watch will
   * wake it.
   *
   *   running --settled-------------> done
   *   done    --board, none started--> waiting   writes blocked
   *   waiting --board, one started---> done      writes done
   *   waiting --overwritten----------> done      (pi already wrote it)
   *   any     --start----------------> running   (pi writes working)
   *
   * pi's reporter owns the root record and rewrites it on its own events (a
   * dialog closing, a session rename): `overwritten`. Writing only on a
   * transition makes Rex alert once, not every poll; the next poll after a
   * settle or an overwrite decides, so waiting shows within one POLL_MS.
   */
  type Phase = "running" | "done" | "waiting";
  type PhaseEvent = "start" | "settled" | "overwritten" | "board-idle" | "board-busy";
  let phase: Phase = "done";

  const WAITING = `state=blocked:app=pi:kind=question:msg=${Buffer.from("Waiting on you: no slice is running", "utf8").toString("base64")}`;

  /** Transitions; an event missing from a phase's row leaves it as is. */
  const TRANSITIONS: Record<Phase, Partial<Record<PhaseEvent, Phase>>> = {
    running: { settled: "done" },
    done: { start: "running", "board-idle": "waiting" },
    waiting: { start: "running", "board-busy": "done", overwritten: "done" },
  };

  const step = (event: PhaseEvent) => {
    const next = TRANSITIONS[phase][event] ?? phase;
    // Only the main session (watching) under Rex speaks for the owner.
    if (mirror && timer && next !== phase) {
      if (next === "waiting") writeStatus(WAITING);
      else if (phase === "waiting" && event === "board-busy") writeStatus("state=done:app=pi");
    }
    phase = next;
  };

  pi.on("agent_start", () => step("start"));
  pi.on("agent_settled", () => step("settled"));
  pi.on("ui_prompt_end", () => step("overwritten"));
  pi.on("session_info_changed", () => step("overwritten"));

  const mirrorBoard = (rows: Row[]) => {
    step(rows.some((row) => row.status === "started") ? "board-busy" : "board-idle");
    if (!mirror) return;
    const seen = new Set<string>();
    for (const row of rows) {
      const record = boardRecord(row);
      if (!record) continue;
      const id = `T${row.number}`;
      seen.add(id);
      if (mirrored.get(id) === record) continue;
      mirrored.set(id, record);
      writeStatus(record);
    }
    // Landed, done or archived: its row goes.
    for (const id of [...mirrored.keys()]) {
      if (seen.has(id)) continue;
      mirrored.delete(id);
      writeStatus(`state=clear:id=${id}`);
    }
  };

  const stop = () => {
    if (timer) clearInterval(timer);
    timer = undefined;
    for (const id of mirrored.keys()) writeStatus(`state=clear:id=${id}`);
    mirrored.clear();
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
      mirrorBoard(rows);
      for (const row of rows) {
        if (row.status !== "review" && row.status !== "blocked") continue;
        // The words are part of the key: a task blocked again (or sent back to review) after a reply is new news.
        const words = (row.status === "review" ? row.review?.done : row.block?.why) ?? "";
        const key = `${row.number}:${row.status}:${words}`;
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
        announced.add(key);
        pi.sendMessage(
          {
            customType: "board-watch",
            // A block is news, not an order: building the slice in the main
            // session is what CLAUDE.md forbids.
            content:
              status === "review"
                ? `T${row.number} (${row.title}) is review on the main session. Load the main-session skill, audit it against .pi/skills/slice/SKILL.md, then land it and \`tsk edit T${row.number} --on owner\`.\n${text}`
                : `T${row.number} (${row.title}) is blocked on the main session. Load the main-session skill. Tell the owner; do not build it here (CLAUDE.md, Sessions: on \`blocked: tier\`, settle the question and re-dispatch one tier up).\n${text}`,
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
      ctx.ui.notify(on ? "Main session: watching the board for hand-backs. Load the main-session skill." : "No longer the main session", "info");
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
