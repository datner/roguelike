---
name: knowledge-base
description: How to search, read and write the project's docs as the basic-memory project `roguelike` (bm_search, bm_read, bm_context, bm_write, bm_edit), when to change a doc with bm_edit and when with Edit, and the format of a memory note in docs/memory/. Use before writing with bm_write or bm_edit, for search filters (decisions in force, open plans), when changing a doc you have not read, and when saving a correction or confirmed approach as a memory.
---

# Knowledge base

`docs/` is the basic-memory project `roguelike`: pass `project: "roguelike"` on every `bm_*` call.
Its notes are the GDD, the bible, plans, ADRs, glossary and `docs/memory/`, so `bm_search`, `bm_read` (by
section or line range) and `bm_context` (follow a note's `[[links]]`) work over all of it.
Basic-memory gives every note a frontmatter block (title, type, permalink); keep it, and keep
`MAP.md`'s in `scripts/map.sh`.

## Searching

- Start a "why" or "what was decided" question with `items: ["observation"]`: every
  `- [category] fact` line is indexed on its own, so it comes back as the answer, not as a whole
  note. The categories: ADRs `[decision]`/`[why]`; memory notes `[rule]`/`[why]`/`[apply]`/
  `[preference]`; the GDD `[rule]`, `[pillar]`, `[test]`, `[non-goal]`; the bible `[principle]`,
  `[voice]`, `[check]`, `[fact]`; the glossary `[term]`; `MAP.md` `[module]` (a source file and what it does: `categories: ["module"]` answers "where in the code"); plans `[decision]`/`[why]` (a plan's intent: its slices' `As built:` notes and later ADRs win over it); GDD and bible `[proposal]` (a `[Claude]`
  line, not yet the owner's) and `[open]` (undecided). Narrow with `categories` or `path`
  (`decisions`, `memory`, `plans`, `gdd.md`). A decision a later ADR replaced is dated
  `@effective[from,to)` (shown with the hit): it held only then. Don't filter with `valid_at`:
  it drops every undated line, which is every decision still in force.
- Narrow by kind with `note_types`: `["plan"]`, `["memory"]`, `["adr"]`, `["map"]`.
- `mode: "text"` for an exact identifier (`HashMap`, a command name); the default hybrid for a
  concept.
- `min_similarity: 0.7` with the default page size 5 scored best on `scripts/kb-eval.sh`: 18/20
  against 17/20 with no floor, 0.3 or 0.5, and 17/20 at page size 3 for every floor. The one
  question it gained is a single point, so treat the floor as optional; page size 5 beats 3.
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
- A memory is one note in `docs/memory/`, written with `bm_write` with `note_type: "memory"`: a `# Title`, a short body,
  `## Observations` as `- [rule|why|apply|preference] …`, and `## Relations` with
  `- part_of [[Memory]]` plus links to related notes and docs. Give it a `summary:` in frontmatter; `scripts/check.sh` writes the README list from it.
- Update a note rather than adding a near-duplicate; delete one that turns out wrong.
- Facts about the game belong in the GDD, the bible, plans and ADRs, not in memory.

## Changing a note

The index watcher picks up plain file changes (a probe's new file and its edit were both
searchable after `bm status --project roguelike --wait`, no reindex), so either tool is safe.

- Change docs with `Edit`/`Write` like any file.
- Use `bm_edit` when you know the place but have not read the file: `append`,
  `insert_after_section` / `insert_before_section`, `replace_section` (read the section first with
  `bm_read` `section`), `find_replace` (set `expected_replacements` when the text recurs),
  `set_metadata` (frontmatter).
- Never use `bm_edit` on what a script owns: a plan's `status` / `open_slices`
  (`scripts/plans.sh --sync`) and `docs/MAP.md` (`scripts/map.sh`).
- Pass `expected_checksum` (from `bm_read`) only when someone else may be editing the note
  meanwhile: the owner in their editor, or another agent on the same doc.
- Prefer the `bm_*` tools to the CLI (`bm tool edit`): the shell mangles multi-line markdown.
