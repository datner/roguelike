---
name: knowledge-base
description: How to search, read and write the project's docs as the basic-memory project `roguelike` (bm_search, bm_read, bm_context, bm_write), and the format of a memory note in docs/memory/. Use before any bm_* call, when asked where the docs say something about X, and when saving a correction or confirmed approach as a memory.
---

# Knowledge base

`docs/` is the basic-memory project `roguelike`: pass `project: "roguelike"` on every `bm_*` call.
Its notes are the GDD, the bible, plans, ADRs, glossary and `docs/memory/`, so `bm_search`, `bm_read` (by
section or line range) and `bm_context` (follow a note's `[[links]]`) work over all of it.
Basic-memory gives every note a frontmatter block (title, type, permalink); keep it, and keep
`MAP.md`'s in `scripts/map.sh`.

## Searching

- `mode: "text"` for an exact identifier (`HashMap`, a command name); the default hybrid for a
  concept.
- Decisions in force: `filters: {"status": {"$in": ["accepted", "proposed"]}}`. ADRs carry
  `status`/`supersedes` in frontmatter; other docs have none, so the filter also drops them.
- Open plans: `filters: {"status": "open"}` with `path: "plans"`. Plans carry `status: open|done`
  and `open_slices`, written from their slice headings by `scripts/plans.sh --sync` (run by
  `scripts/check.sh`).
- `lines` with hybrid mode shows the frontmatter instead of the hit; use `compact`, then `bm_read`
  with `section`.
- `max_tokens` cuts at paragraph ends, so on a list (MAP.md) it returns nothing; read a list by
  `section` or by line range.

## Writing

- Link new docs (plans, ADRs, memory notes) to what they build on with `[[title]]` relations, so
  `bm_context` can walk them. Link only notes that exist (`[[title]]` as bm shows it);
  `scripts/links.sh` rejects the rest.
- A memory is one note in `docs/memory/`, written with `bm_write`: a `# Title`, a short body,
  `## Observations` as `- [rule|why|apply|preference] …`, and `## Relations` with
  `- part_of [[Memory]]` plus links to related notes and docs. Add it to the list in
  `docs/memory/README.md`.
- Update a note rather than adding a near-duplicate; delete one that turns out wrong.
- Facts about the game belong in the GDD, the bible, plans and ADRs, not in memory.
