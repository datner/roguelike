/**
 * Plans panel: a non-capturing board view anchored to the top-right.
 *
 * The plan files say what a slice is; the tsk board says where it stands. The panel joins the
 * board's live rows with `plans.sh --drift` and leads with facts that change what the owner does:
 * reviews and blocks waiting on them, work in motion, ready slices, dependencies, and drift.
 */

import { execFile } from "node:child_process";
import path from "node:path";
import { promisify } from "node:util";
import type { ExtensionAPI, ExtensionContext, Theme } from "@earendil-works/pi-coding-agent";
import { type Component, type OverlayHandle, type TUI, truncateToWidth } from "@earendil-works/pi-tui";

const execFileAsync = promisify(execFile);
const PANEL_WIDTH = 58;
const MIN_TERMINAL_WIDTH = 120;
const REFRESH_MS = 30_000;
const MAX_ROWS = 3;

type Handoff = {
  on?: string;
  why?: string;
  needs?: string;
  done?: string;
  feedback?: string;
};

type BoardTask = {
  number: number;
  title: string;
  status: string;
  assignee?: string | null;
  thread?: string | null;
  steps_done: number;
  steps_total: number;
  after?: Array<{ task: number; done: boolean }>;
  block?: Handoff;
  review?: Handoff;
};

type Snapshot = {
  tasks: BoardTask[];
  drift: string[];
  problem?: string;
  loaded?: boolean;
};

function waitsOnUser(task: BoardTask): boolean {
  if (task.status !== "blocked" && task.status !== "review") return false;
  const handoff = task.block ?? task.review;
  return !handoff?.on || handoff.on === "you";
}

function waitingOn(task: BoardTask): string {
  if (task.status === "started") return task.assignee ?? "agent";
  const handoff = task.block ?? task.review;
  const on = handoff?.on;
  if (!on || on === "you") return "you";
  if (on.startsWith("task:")) return `T${on.slice("task:".length)}`;
  if (on.startsWith("agent:")) return on.slice("agent:".length);
  if (on.startsWith("other:")) return on.slice("other:".length);
  return on;
}

function isReady(task: BoardTask): boolean {
  return (task.status === "open" || task.status === "ready") && (task.after ?? []).every((dep) => dep.done);
}

function splitTitle(title: string): { id?: string; title: string } {
  const match = /^([0-9]+[a-z]?)\.\s+(.*)$/.exec(title);
  return match ? { id: match[1], title: match[2]! } : { title };
}

function handoffReason(task: BoardTask): string {
  const handoff = task.block ?? task.review;
  return handoff?.why ?? handoff?.needs ?? handoff?.done ?? handoff?.feedback ?? "waiting for you";
}

function shortenDrift(line: string): string {
  const match = /^([a-z0-9-]+) ([0-9]+[a-z]?)\. .* \((T[0-9]+)\): done in the plan, ([a-z]+) on the board$/.exec(line);
  return match ? `${match[1]} ${match[2]} · ${match[3]} · plan done / board ${match[4]}` : line;
}

async function loadBoard(cwd: string): Promise<BoardTask[]> {
  const { stdout } = await execFileAsync("tsk", ["list", "--json"], { cwd, encoding: "utf8" });
  const value: unknown = JSON.parse(stdout);
  if (!Array.isArray(value)) throw new Error("tsk list did not return a JSON array");
  return value as BoardTask[];
}

async function loadDrift(cwd: string): Promise<string[]> {
  const script = path.join(cwd, "scripts", "plans.sh");
  const { stdout } = await execFileAsync(script, ["--drift"], { cwd, encoding: "utf8" });
  return stdout
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
    .map(shortenDrift);
}

class PlansPanel implements Component {
  private snapshot: Snapshot = { tasks: [], drift: [], loaded: false };

  constructor(private readonly theme: Theme) {}

  set(snapshot: Snapshot): void {
    this.snapshot = snapshot;
  }

  render(width: number): string[] {
    const { theme } = this;
    const inner = Math.max(1, width - 2);
    const border = (text: string) => theme.fg("border", text);
    const row = (text: string) => border("│") + truncateToWidth(text, inner, "…", true) + border("│");
    const rule = () => border(`├${"─".repeat(inner)}┤`);
    const tasks = this.snapshot.tasks.filter((task) => task.status !== "done");
    const needsYou = tasks.filter(waitsOnUser);
    const moving = tasks.filter(
      (task) => task.status === "started" || ((task.status === "blocked" || task.status === "review") && !waitsOnUser(task)),
    );
    const ready = tasks.filter(isReady);
    const waiting = tasks.filter(
      (task) => (task.status === "open" || task.status === "ready") && !isReady(task),
    );

    const lines = [
      border(`╭${"─".repeat(inner)}╮`),
      row(theme.bold(theme.fg("accent", " Plans / board"))),
      row(
        theme.fg(
          "dim",
          ` ${needsYou.length} for you · ${moving.length} moving · ${ready.length} ready · ${waiting.length} waiting`,
        ),
      ),
    ];

    if (this.snapshot.problem) lines.push(row(theme.fg("error", ` ${this.snapshot.problem}`)));
    else if (!this.snapshot.loaded) lines.push(row(theme.fg("dim", " Loading board…")));

    const taskHeader = (task: BoardTask, icon: string, color: "accent" | "warning" | "success" | "muted") => {
      const { id } = splitTitle(task.title);
      const where = [task.thread ?? "board", id].filter(Boolean).join(" ");
      return row(` ${theme.fg(color, icon)} ${theme.fg("accent", `T${task.number}`)} ${theme.fg("muted", where)}`);
    };

    const section = (title: string, rows: string[]) => {
      if (rows.length === 0) return;
      lines.push(rule(), row(theme.bold(theme.fg("toolTitle", ` ${title}`))), ...rows);
    };

    if (needsYou.length > 0) {
      const rows = needsYou.slice(0, MAX_ROWS).flatMap((task) => [
        taskHeader(task, "!", "warning"),
        row(`   ${theme.fg("warning", task.status)} · ${handoffReason(task)}`),
      ]);
      if (needsYou.length > MAX_ROWS) rows.push(row(theme.fg("dim", `   … ${needsYou.length - MAX_ROWS} more`)));
      section("Needs you", rows);
    }

    if (moving.length > 0) {
      const rows = moving.slice(0, MAX_ROWS).flatMap((task) => {
        const steps = task.steps_total > 0 ? ` · ${task.steps_done}/${task.steps_total} steps` : "";
        return [
          taskHeader(task, "●", "accent"),
          row(`   ${theme.fg("accent", task.status)} · ${waitingOn(task)}${steps}`),
        ];
      });
      if (moving.length > MAX_ROWS) rows.push(row(theme.fg("dim", `   … ${moving.length - MAX_ROWS} more`)));
      section("In motion", rows);
    }

    if (ready.length > 0) {
      const rows = ready.slice(0, MAX_ROWS).flatMap((task) => [
        taskHeader(task, "○", "success"),
        row(`   ${splitTitle(task.title).title} · ${task.assignee ?? "unassigned"}`),
      ]);
      if (ready.length > MAX_ROWS) rows.push(row(theme.fg("dim", `   … ${ready.length - MAX_ROWS} more ready`)));
      if (waiting.length > 0) rows.push(row(theme.fg("dim", `   ${waiting.length} waiting on dependencies`)));
      section("Ready", rows);
    }

    if (this.snapshot.drift.length > 0) {
      const rows = this.snapshot.drift.slice(0, MAX_ROWS).map((line) => row(` ${theme.fg("warning", line)}`));
      if (this.snapshot.drift.length > MAX_ROWS) {
        rows.push(row(theme.fg("dim", `   … ${this.snapshot.drift.length - MAX_ROWS} more`)));
      }
      section("Plan / board drift", rows);
    }

    if (lines.length === 3 && this.snapshot.loaded && !this.snapshot.problem) {
      lines.push(row(theme.fg("dim", " Nothing live on the board.")));
    }
    lines.push(border(`╰${"─".repeat(inner)}╯`));
    return lines;
  }

  invalidate(): void {}
}

export default function plansPanelExtension(pi: ExtensionAPI) {
  let panel: PlansPanel | undefined;
  let handle: OverlayHandle | undefined;
  let tui: TUI | undefined;
  let finish: ((value: void) => void) | undefined;
  let refreshTimer: ReturnType<typeof setInterval> | undefined;
  let refreshing = false;
  let cwd = "";

  async function refresh(): Promise<void> {
    if (!panel || refreshing) return;
    refreshing = true;
    try {
      const [board, drift] = await Promise.allSettled([loadBoard(cwd), loadDrift(cwd)]);
      const problems: string[] = [];
      const tasks = board.status === "fulfilled" ? board.value : [];
      const driftLines = drift.status === "fulfilled" ? drift.value : [];
      if (board.status === "rejected") problems.push(`board: ${board.reason instanceof Error ? board.reason.message : String(board.reason)}`);
      if (drift.status === "rejected") problems.push(`drift: ${drift.reason instanceof Error ? drift.reason.message : String(drift.reason)}`);
      panel.set({ tasks, drift: driftLines, problem: problems.join(" · ") || undefined, loaded: true });
    } finally {
      refreshing = false;
      tui?.requestRender();
    }
  }

  function open(ctx: ExtensionContext) {
    if (handle) return;
    cwd = ctx.cwd;
    void ctx.ui.custom<void>(
      (screen, theme, _keybindings, done) => {
        tui = screen;
        finish = done;
        panel = new PlansPanel(theme);
        return panel;
      },
      {
        overlay: true,
        // Not a modal: keys still go to the editor while the panel shows.
        overlayOptions: {
          anchor: "top-right",
          width: PANEL_WIDTH,
          margin: { top: 1, right: 1 },
          nonCapturing: true,
          visible: (termWidth) => termWidth >= MIN_TERMINAL_WIDTH,
        },
        onHandle: (overlay) => {
          handle = overlay;
          void refresh();
          refreshTimer = setInterval(() => {
            if (handle && !handle.isHidden()) void refresh();
          }, REFRESH_MS);
          refreshTimer.unref();
        },
      },
    );
  }

  pi.registerCommand("plans", {
    description: "Plans panel: /plans [on|off|status] (no argument toggles)",
    handler: async (args, ctx) => {
      if (!ctx.hasUI) return;
      const arg = args?.trim() ?? "";
      const shown = handle !== undefined && !handle.isHidden();
      if (arg === "status") {
        ctx.ui.notify(`Plans panel: ${shown ? "shown" : "hidden"}`, "info");
        return;
      }
      const show = arg === "on" ? true : arg === "off" ? false : !shown;
      if (!handle) {
        if (show) open(ctx);
        return;
      }
      handle.setHidden(!show);
      if (show) await refresh();
    },
  });

  pi.on("session_start", (_event, ctx) => {
    if (ctx.hasUI) open(ctx);
  });

  pi.on("agent_settled", async () => {
    if (handle && !handle.isHidden()) await refresh();
  });

  pi.on("session_shutdown", () => {
    if (refreshTimer) clearInterval(refreshTimer);
    refreshTimer = undefined;
    finish?.();
    handle = undefined;
    panel = undefined;
    tui = undefined;
    finish = undefined;
  });
}
