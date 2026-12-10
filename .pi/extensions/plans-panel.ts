/**
 * Plans panel: a side panel listing the build plans in docs/plans/ that still have open slices.
 *
 * pi has no sidebar API, so the panel is a non-capturing overlay anchored to the top-right: the
 * editor keeps keyboard focus and the chat stays readable beside it. It opens on session start
 * (interactive mode only), `/plans` shows or hides it, and it re-reads the plans when it opens and
 * after each agent run. A plan is open while one of its slice headings reads `— open`, the same
 * truth scripts/plans.sh uses.
 */

import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import type { ExtensionAPI, ExtensionContext, Theme } from "@earendil-works/pi-coding-agent";
import { type Component, type OverlayHandle, type TUI, truncateToWidth } from "@earendil-works/pi-tui";

const PANEL_WIDTH = 48;
/** Per-plan cap, so one long plan cannot push the rest out of the panel. */
const MAX_SLICE_ROWS = 5;
/** Below this terminal width the panel would cover the chat, so it stays hidden. */
const MIN_TERMINAL_WIDTH = 110;
const PLANS_DIR = path.join("docs", "plans");
const SUMMARY_RE = /^Summary: (.*)$/;
const OPEN_SLICE_RE = /^### ([0-9][0-9a-z +]*)\. (.*) — open(?: \(([a-z]+)\))?$/;

type OpenSlice = { id: string; title: string; tier?: string };
type OpenPlan = { name: string; summary?: string; slices: OpenSlice[] };

/** Plans with at least one open slice, in file-name order (the order `scripts/plans.sh` lists them). */
async function loadOpenPlans(cwd: string): Promise<OpenPlan[]> {
  const dir = path.join(cwd, PLANS_DIR);
  const files = (await readdir(dir)).filter((file) => file.endsWith(".md") && file !== "README.md").sort();
  const plans: OpenPlan[] = [];
  for (const file of files) {
    const text = await readFile(path.join(dir, file), "utf8");
    const slices: OpenSlice[] = [];
    let summary: string | undefined;
    for (const line of text.split("\n")) {
      const heading = OPEN_SLICE_RE.exec(line);
      if (heading) {
        slices.push({ id: heading[1]!, title: heading[2]!, tier: heading[3] });
        continue;
      }
      if (summary === undefined) summary = SUMMARY_RE.exec(line)?.[1];
    }
    if (slices.length > 0) plans.push({ name: file.slice(0, -".md".length), summary, slices });
  }
  return plans;
}

class PlansPanel implements Component {
  private plans: OpenPlan[] = [];
  private problem: string | undefined;

  constructor(private readonly theme: Theme) {}

  set(plans: OpenPlan[], problem: string | undefined): void {
    this.plans = plans;
    this.problem = problem;
  }

  /** Boxed layout after pi-sidebar-panel: rounded border, a title bar, one section per plan. */
  render(width: number): string[] {
    const { theme } = this;
    const inner = Math.max(1, width - 2);
    const border = (text: string) => theme.fg("border", text);
    const row = (text: string) => border("│") + truncateToWidth(text, inner, "…", true) + border("│");
    const rule = () => border(`├${"─".repeat(inner)}┤`);
    const slices = this.plans.reduce((count, plan) => count + plan.slices.length, 0);

    const lines = [
      border(`╭${"─".repeat(inner)}╮`),
      row(theme.bold(theme.fg("accent", ` Open plans (${this.plans.length}, ${slices} slices)`))),
      rule(),
    ];
    if (this.problem) lines.push(row(theme.fg("error", ` Could not read plans: ${this.problem}`)));
    else if (this.plans.length === 0) lines.push(row(theme.fg("dim", " (no open plans)")));

    this.plans.forEach((plan, index) => {
      if (index > 0) lines.push(rule());
      lines.push(row(theme.bold(theme.fg("accent", ` ${plan.name}`))));
      if (plan.summary) lines.push(row(theme.fg("dim", `   ${plan.summary}`)));
      for (const slice of plan.slices.slice(0, MAX_SLICE_ROWS)) {
        const tier = slice.tier ? theme.fg("muted", ` (${slice.tier})`) : "";
        lines.push(row(` ${theme.fg("accent", "○")} ${theme.fg("muted", `${slice.id}.`)} ${slice.title}${tier}`));
      }
      const hidden = plan.slices.length - MAX_SLICE_ROWS;
      if (hidden > 0) lines.push(row(theme.fg("dim", `   … ${hidden} more`)));
    });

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
  let cwd = "";

  /** Re-reads the plans. A read failure shows in the panel rather than failing the agent run. */
  async function refresh(): Promise<void> {
    if (!panel) return;
    try {
      panel.set(await loadOpenPlans(cwd), undefined);
    } catch (error) {
      panel.set([], error instanceof Error ? error.message : String(error));
    }
    tui?.requestRender();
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
    finish?.();
    handle = undefined;
    panel = undefined;
    tui = undefined;
    finish = undefined;
  });
}
