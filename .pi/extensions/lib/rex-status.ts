/**
 * Rex program-status child records (OSC 7501), shared by project_check and
 * balance. Spec: https://www.superlogical.com/rex/docs/build/program-status
 * (id up to 8 levels, 32 bytes a segment; title <= 192 bytes; msg <= 2048).
 * Written only inside a Rex pane (REX_BLOCK set); anywhere else the escape
 * would print as garbage. board-watch.ts keeps its own copy for its `T<n>` ids.
 */

export type RexState = "working" | "done" | "error" | "blocked";

const enabled = () => !!process.env.REX_BLOCK;

/** Base64 of one line of text, control characters flattened, cut to `max` bytes. */
function b64(text: string, max: number): string {
  const line = text.replace(/[\x00-\x1f\x7f]+/g, " ").trim();
  let buf = Buffer.from(line, "utf8");
  if (buf.length > max) {
    // Cut on a character boundary: drop continuation bytes left at the edge.
    let end = max - 3;
    while (end > 0 && ((buf[end] ?? 0) & 0xc0) === 0x80) end--;
    buf = Buffer.concat([buf.subarray(0, end), Buffer.from("…", "utf8")]);
  }
  return buf.toString("base64");
}

/** A segment is at most 32 bytes of `[A-Za-z0-9._-]`; anything else becomes `-`. */
export function segment(name: string): string {
  return name.replace(/[^A-Za-z0-9._-]+/g, "-").slice(0, 32);
}

function write(pairs: string[]) {
  process.stdout.write(`\x1b]7501;${pairs.join(":")}\x1b\\`);
}

export function statusRecord(id: string, state: RexState, title?: string, msg?: string) {
  if (!enabled()) return;
  const pairs = [`state=${state}`, `id=${id}`];
  if (title) pairs.push(`title=${b64(title, 192)}`);
  if (msg) pairs.push(`msg=${b64(msg, 2048)}`);
  write(pairs);
}

export function statusClear(id: string) {
  if (!enabled()) return;
  write(["state=clear", `id=${id}`]);
}
