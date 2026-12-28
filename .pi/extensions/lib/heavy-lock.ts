/**
 * One heavy process (a compile or test step of check.sh, a test run, the balance bench) at a time on this
 * machine, across every pi session and worktree. Each one already spreads over
 * every core, so two at once each take twice as long and finish no sooner: in
 * the Dec 2026 builder transcripts a bench run took a median 102 s alone and
 * 179 s beside another session's, a changed check 87 s alone and 185 s beside
 * one, with up to nine running at once. Queueing costs nothing in total time
 * and halves the heat.
 *
 * The lock is a directory (mkdir is atomic) holding the owner's pid and label.
 * A lock whose pid is gone is stale (a session that crashed) and is taken over.
 *
 * scripts/check.sh takes the same lock in bash around its heavy steps only: a
 * change to the directory or owner.json goes in both.
 */

import { mkdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import path from "node:path";
import type { ExtensionContext } from "@earendil-works/pi-coding-agent";

const LOCK = path.join(homedir(), ".cache", "roguelike", "heavy.lock");
const POLL_MS = 2_000;

type Owner = { pid: number; label: string; since: number };

export type HeavyLockState = { seconds: number; owner: string };

/** Footer status for a queued heavy run; omitted once this process owns the lock. */
export function heavyLockStatus(ctx: ExtensionContext): (state: HeavyLockState | undefined) => void {
  return (state) => {
    if (!ctx.hasUI) return;
    const text = state ? `heavy lock ${state.seconds}s · ${state.owner}` : undefined;
    ctx.ui.setStatus(
      "heavy-lock",
      text ? `${ctx.ui.theme.fg("warning", "⏳")} ${ctx.ui.theme.fg("dim", text)}` : undefined,
    );
  };
}

function alive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    // EPERM: the process exists but is not ours; still alive.
    return (error as NodeJS.ErrnoException).code === "EPERM";
  }
}

async function owner(): Promise<Owner | undefined> {
  try {
    return JSON.parse(await readFile(path.join(LOCK, "owner.json"), "utf8")) as Owner;
  } catch {
    return undefined;
  }
}

/**
 * Runs `fn` holding the lock. While another session holds it, `onWait` gets a
 * line saying whose run this waits on, and the wait ends early on `signal`.
 */
export async function withHeavyLock<T>(
  label: string,
  signal: AbortSignal | undefined,
  onWait: (line: string) => void,
  fn: () => Promise<T>,
  onState?: (state: HeavyLockState | undefined) => void,
): Promise<T> {
  await mkdir(path.dirname(LOCK), { recursive: true });
  const started = Date.now();
  for (;;) {
    if (signal?.aborted) throw new Error(`${label} cancelled while waiting for another session's heavy run`);
    try {
      await mkdir(LOCK);
      break;
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "EEXIST") throw error;
    }
    const held = await owner();
    // No owner file: the holder is between mkdir and write (wait a poll), or
    // died there, which an old lock directory shows.
    const orphan = !held && (await stat(LOCK).then((s) => Date.now() - s.mtimeMs > 10_000, () => false));
    if (orphan || (held && !alive(held.pid))) {
      await rm(LOCK, { recursive: true, force: true });
      continue;
    }
    const waited = Math.round((Date.now() - started) / 1000);
    const holder = held?.label ?? "heavy run";
    onWait(`waiting ${waited}s for another session's ${holder} (one heavy run at a time on this machine)`);
    onState?.({ seconds: waited, owner: holder });
    await new Promise((resolve) => setTimeout(resolve, POLL_MS));
  }
  try {
    await writeFile(path.join(LOCK, "owner.json"), JSON.stringify({ pid: process.pid, label, since: Date.now() } satisfies Owner));
    // Replaces the last "waiting" line at once, so a queued run does not look stuck once it has the lock.
    onState?.(undefined);
    onWait(`${label}: lock taken, starting`);
    return await fn();
  } finally {
    onState?.(undefined);
    await rm(LOCK, { recursive: true, force: true });
  }
}
