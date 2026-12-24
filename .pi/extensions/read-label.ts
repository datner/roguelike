/**
 * read-label: draws a `read` call as `read <where> <path inside it>`, so a
 * session shows which crate or store a file is in at a glance. Display only:
 * execution and the result renderer are the built-in ones.
 *
 * pi's own docs and anything it has no label for keep the built-in call line.
 */

import path from "node:path";
import { type ExtensionAPI, createReadToolDefinition } from "@earendil-works/pi-coding-agent";
import { Text } from "@earendil-works/pi-tui";

// Crates are named in scripts/units.tsv; the rest are the repo's top-level folders.
const CRATES = ["game-core", "game-base", "game", "front", "gui", "bench", "rq", "camplab"];
const FOLDERS: Record<string, string> = { docs: "docs", data: "data", fixtures: "fixtures", scripts: "scripts", ".pi": "pi" };

/** `[where, rest]` for a path, or undefined when no label fits. */
function label(file: string, cwd: string): [string, string] | undefined {
  const abs = path.resolve(cwd, file.replace(/^@/, ""));
  const store = abs.match(/^\/nix\/store\/[a-z0-9]{32}-([^/]+)\/?(.*)$/);
  if (store) return ["nix store", `${store[1]}/${store[2]}`];
  const rel = path.relative(cwd, abs);
  if (rel.startsWith("..") || path.isAbsolute(rel)) return undefined;
  const [top = "", ...rest] = rel.split(path.sep);
  if (CRATES.includes(top)) return [top, rest.join("/")];
  if (FOLDERS[top]) return [FOLDERS[top], rest.join("/")];
  return ["repo", rel];
}

function range(offset?: number, limit?: number): string {
  if (!offset && !limit) return "";
  const start = offset ?? 1;
  return limit ? `:${start}-${start + limit - 1}` : `:${start}-`;
}

export default function (pi: ExtensionAPI) {
  const original = createReadToolDefinition(process.cwd());
  pi.registerTool({
    ...original,
    renderCall(args, theme, context) {
      const file: string = args.path ?? "";
      // pi's own docs and examples already get a compact line from the built-in renderer.
      const piDocs = /\/pi-monorepo\/(docs|examples)\//.test(file);
      const parts = file && !piDocs ? label(file, process.cwd()) : undefined;
      if (!parts) return original.renderCall!(args, theme, context);
      const text =
        theme.fg("toolTitle", theme.bold(`read ${parts[0]}`)) +
        " " +
        theme.fg("accent", parts[1]) +
        theme.fg("warning", range(args.offset, args.limit));
      return new Text(text, 0, 0);
    },
  });
}
