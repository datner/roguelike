---
name: knowledge-base
description: How to search, read and write the project's docs as the basic-memory project `roguelike` (bm_search, bm_read, bm_context, bm_write, bm_edit), when to change a doc with bm_edit and when with Edit, and the format of a memory note in docs/memory/. Use before writing with bm_write or bm_edit, for search filters (decisions in force, open plans), when changing a doc you have not read, and when saving a correction or confirmed approach as a memory.
---

# Knowledge base

`docs/` is the basic-memory project `roguelike`: pass `project: "roguelike"` on every `bm_*` call. Its notes are the GDD, bible, plans, ADRs, glossary and `docs/memory/`; `bm_search`, `bm_read` (by section or line range) and `bm_context` (follow `[[links]]`) work over all of it. Keep each note's frontmatter (title, type, permalink).

## Searching

- A "why" or "what was decided" question starts with `items: ["observation"]`: each `- [category] fact` line is indexed alone, so it comes back as the answer. Categories: ADRs and plans `[decision]`/`[why]` (a plan's intent; its slices' `As built:` notes and later ADRs win); memory `[rule]`/`[why]`/`[apply]`/`[preference]`; GDD `[rule]`, `[pillar]`, `[test]`, `[non-goal]`, `[proposal]` (a `[Claude]` line, not yet the owner's), `[open]`; bible `[principle]`, `[voice]`, `[check]`, `[fact]`; glossary `[term]`; `research/` `[history]`, `[fiction]`, `[mechanic]` (another game's rule), `[lesson]`, `[idea]` (Claude's, unapproved; format in `research/README.md`); `MAP.md` `[module]` (`categories: ["module"]` answers "where in the code"). Narrow with `categories`, `path` (`decisions`, `memory`, `plans`, `research`, `gdd.md`) or `note_types` (`plan`, `memory`, `adr`, `map`).
- A decision a later ADR replaced is dated `@effective[from,to)`. Don't filter with `valid_at`: it drops every undated line, which is every decision still in force.
- `mode: "text"` for an exact identifier; the default hybrid for a concept.
- Decisions in force: `filters: {"status": {"$in": ["accepted", "proposed"]}}` (only ADRs carry `status`). Open plans: `filters: {"status": "open"}` with `path: "plans"`.
- `lines` with hybrid mode shows frontmatter instead of the hit; use `compact`, then `bm_read` with `section`. `max_tokens` cuts at paragraph ends, so on a list (MAP.md) it returns nothing: read it by `section` or line range.

## Writing

- Link new docs to what they build on with `[[title]]` relations (only notes that exist; `scripts/links.sh` rejects the rest).
- A memory is one note in `docs/memory/` (`bm_write`, `note_type: "memory"`): a `# Title`, `## Observations` as `- [rule|why|apply|preference] …`, `## Relations` with `- part_of [[Memory]]`, and a `summary:` in frontmatter (`scripts/check.sh` writes the README list from it). Update a note rather than adding a near-duplicate; delete one that turns out wrong. Game facts belong in the GDD, bible, plans and ADRs, not in memory.

- A synthesis (`type: synthesis`, `docs/synthesis/`, schema `docs/schemas/synthesis.md`) is a conclusion drawn from two or more notes that none states. The `auditor` agent proposes one; write it only after the owner approves. It never outranks its sources: link each with `- synthesizes [[Source]]` and set `checked:` to the date you last confirmed it.

## Changing a note

- Change docs with `Edit`/`Write`; use `bm_edit` when you know the place but haven't read the file (`append`, `insert_after_section`/`insert_before_section`, `replace_section` after reading it, `find_replace` with `expected_replacements`, `set_metadata`). Prefer `bm_*` to the CLI: the shell mangles multi-line markdown.
- Never `bm_edit` what a script owns: a plan's `status`/`open_slices` (`scripts/plans.sh --sync`) and `docs/MAP.md`.
- Pass `expected_checksum` only when someone else may be editing the note meanwhile.
