/**
 * board-watch: tells the main session when a dispatched builder hands a task back.
 *
 * A builder files its hand-back `--on "main session"`, which tsk counts as "in
 * motion", so nothing on the board marks it as waiting; a review sat unseen
 * until the owner looked. This polls `tsk list --json` and, when a task enters
 * `review` or `blocked` on the main session, posts a message that wakes the
 * agent. A task already handed back when the session starts is announced once,
 * as it is also unseen. Any failure (no tsk, bad JSON) is silent: no watcher
 * may break a session.
 */

import { execFile } from "node:child_process";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

const POLL_MS = 15_000;
/** A builder's session never runs this; only the session that dispatches does. */
const BUILDER_ENV = "TSK_AGENT";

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
function detail(cwd: string, number: number): Promise<string> {
  return new Promise((resolve) => {
    execFile("tsk", ["list", `T${number}`, "--json"], { cwd, timeout: 10_000, maxBuffer: 8_000_000 }, (error, stdout) => {
      if (error) return resolve("");
      try {
        const task = (JSON.parse(stdout) as Record<string, any>[])[0];
        if (!task) return resolve("");
        const record = task.status === "review" ? task.review : task.block;
        if (!record || !String(record.on ?? "").includes("main session")) return resolve("");
        const lines = [`on: ${record.on}`];
        if (record.done) lines.push(`done: ${record.done}`);
        if (record.why) lines.push(`why: ${record.why}`);
        for (const check of record.checks ?? []) lines.push(`check: ${check.text}`);
        resolve(lines.join("\n"));
      } catch {
        resolve("");
      }
    });
  });
}

export default function boardWatch(pi: ExtensionAPI) {
  if (process.env[BUILDER_ENV]) return;
  let timer: ReturnType<typeof setInterval> | undefined;
  const announced = new Set<string>();

  pi.on("session_start", (_event, ctx) => {
    const cwd = ctx.cwd;
    if (timer) clearInterval(timer);
    announced.clear();
    const poll = async () => {
      const rows = await board(cwd);
      if (!rows) return;
      for (const row of rows) {
        if (row.status !== "review" && row.status !== "blocked") continue;
        const key = `${row.number}:${row.status}`;
        if (announced.has(key)) continue;
        const text = await detail(cwd, row.number);
        // Handed to someone else (the owner): not this session's to audit.
        if (!text) continue;
        announced.add(key);
        pi.sendMessage(
          {
            customType: "board-watch",
            content: `T${row.number} (${row.title}) is ${row.status} on the main session. Audit it against .pi/skills/slice/SKILL.md, then land it and \`tsk edit T${row.number} --on owner\`.\n${text}`,
            display: true,
          },
          { triggerTurn: true, deliverAs: "followUp" },
        );
      }
    };
    void poll();
    timer = setInterval(() => void poll(), POLL_MS);
    timer.unref();
  });

  pi.on("session_shutdown", () => {
    if (timer) clearInterval(timer);
    timer = undefined;
  });
}
