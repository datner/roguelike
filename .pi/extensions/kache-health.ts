/**
 * Cache health in the footer: kache's raw hit rate hides expensive misses, so
 * show the weighted rate and miss time only when they cross the warning line.
 * Heavy checks refresh it; no daemon socket or private kache IPC is involved.
 */

import type { ExtensionAPI, ExtensionContext } from "@earendil-works/pi-coding-agent";

const STATUS_KEY = "kache-health";
const WEIGHTED_FLOOR = 60;
const MISS_TIME_FLOOR_MS = 30 * 60_000;
const TIMEOUT_MS = 10_000;
const HEAVY_TOOLS = new Set(["project_check", "cargo_test", "balance"]);

type KacheStats = {
  daemon_connected?: boolean;
  hit_rate_pct?: number;
  weighted_hit_rate_pct?: number;
  misses?: number;
  miss_elapsed_ms?: number;
  volume?: { below_floor?: boolean };
};

export function isDegraded(stats: KacheStats): boolean {
  if (stats.daemon_connected === false || stats.volume?.below_floor) return true;
  const weighted = stats.weighted_hit_rate_pct;
  const missTime = stats.miss_elapsed_ms ?? 0;
  return (typeof weighted === "number" && weighted < WEIGHTED_FLOOR) || missTime >= MISS_TIME_FLOOR_MS;
}

function duration(ms: number): string {
  const minutes = Math.max(1, Math.round(ms / 60_000));
  if (minutes < 60) return `${minutes}m`;
  return `${Math.floor(minutes / 60)}h${minutes % 60}m`;
}

export function healthText(stats: KacheStats): string | undefined {
  if (!isDegraded(stats)) return undefined;
  if (stats.daemon_connected === false) return "kache offline";
  if (stats.volume?.below_floor) return "kache disk low";
  const weighted = stats.weighted_hit_rate_pct;
  const missTime = stats.miss_elapsed_ms ?? 0;
  const rate = typeof weighted === "number" ? `${Math.round(weighted)}% weighted` : "misses dominating";
  return missTime > 0 ? `kache ${rate} · ${duration(missTime)} misses` : `kache ${rate}`;
}

export default function kacheHealthExtension(pi: ExtensionAPI) {
  let running = false;
  let queued = false;

  async function refresh(ctx: ExtensionContext): Promise<void> {
    if (!ctx.hasUI) return;
    if (running) {
      queued = true;
      return;
    }
    running = true;
    try {
      const result = await pi.exec("kache", ["stats", "--json"], { cwd: ctx.cwd, timeout: TIMEOUT_MS });
      if (result.code !== 0) {
        ctx.ui.setStatus(STATUS_KEY, undefined);
        return;
      }
      let stats: KacheStats;
      try {
        stats = JSON.parse(result.stdout) as KacheStats;
      } catch {
        ctx.ui.setStatus(STATUS_KEY, undefined);
        return;
      }
      const text = healthText(stats);
      ctx.ui.setStatus(
        STATUS_KEY,
        text ? `${ctx.ui.theme.fg("warning", "⚠")} ${ctx.ui.theme.fg("dim", text)}` : undefined,
      );
    } catch {
      ctx.ui.setStatus(STATUS_KEY, undefined);
    } finally {
      running = false;
      if (queued) {
        queued = false;
        void refresh(ctx);
      }
    }
  }

  pi.on("session_start", (_event, ctx) => {
    void refresh(ctx);
  });

  pi.on("tool_execution_end", (event, ctx) => {
    if (HEAVY_TOOLS.has(event.toolName)) void refresh(ctx);
  });

  pi.on("session_shutdown", (_event, ctx) => {
    if (ctx.hasUI) ctx.ui.setStatus(STATUS_KEY, undefined);
  });
}
