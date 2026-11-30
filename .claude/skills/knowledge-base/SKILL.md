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
  `- part_of [[Memory]]` plus links to related notes and docs. Add it to the list in
  `docs/memory/README.md`.
- Update a note rather than adding a near-duplicate; delete one that turns out wrong.
- Facts about the game belong in the GDD, the bible, plans and ADRs, not in memory.

## Changing a note

`bm_edit` changes a note by heading or by exact text without the file being read first,
touches only the lines it names, and updates the index at once. `Edit` needs the file read, and
the index is only sure to know a plain file change after `bm reindex -p roguelike`.

- Call the `bm_*` tools by default. The CLI form (`bm tool edit PATH --project roguelike
  --command …`) is for scripts and for a single one-line change in a session that has loaded no
  `bm_*` tool. Why: the shell mangles multi-line markdown (backticks, quotes, `$`), which the
  tool takes as plain text.
- Use `bm_edit` when you know the place but have not read the file:
  - `append` to add a line at a note's end; `insert_after_section` / `insert_before_section` to
    add under a heading (a new observation in a memory note, a row under a `##` list).
  - `replace_section` to rewrite one section of a long doc (a GDD system, an ADR's Consequences)
    after reading only that section with `bm_read` `section` or `scripts/doc.sh`.
  - `find_replace` for one exact phrase, such as a slice heading's `— open` to `— done` or a
    renamed `[[link]]`; set `expected_replacements` when it occurs more than once, so a miss
    fails instead of half-applying.
  - `set_metadata` for frontmatter (an ADR's `status`, `supersedes`).
- Use `bm_edit` for every change to a memory note. Why: they are small, sectioned, and searched
  by the next session, so the index should never lag them.
- Use `Edit` when the file is already read for the task, when the change is several scattered
  lines or prose reworked in place, and for a new doc that is not a memory note (`Write`).
- Never use `bm_edit` on what a script owns: a plan's `status` / `open_slices`
  (`scripts/plans.sh --sync`) and `docs/MAP.md` (`scripts/map.sh`).
- Pass `expected_checksum` (from `bm_read`) only when someone else may be editing the note
  meanwhile: the owner in their editor, or another agent on the same doc.
- After a batch of plain `Edit`s to `docs/` that a later search in the same session depends on,
  run `bm reindex -p roguelike` (without `-p` it reindexes every project; `--search` skips the
  embeddings when only text search is needed).
