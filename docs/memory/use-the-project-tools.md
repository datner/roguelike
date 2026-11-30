---
title: Use the project tools
type: memory
permalink: roguelike/memory/use-the-project-tools
summary: 'start-of-task checklist: knowledge base, LSP (symbols and compile errors),
  rg/Read, Edit; hooks enforce the first two'
---

# Use the project tools

A start-of-task checklist, run at the start of every coding task and again after any long break (context compaction, a background job finishing). The SessionStart hook `.claude/hooks/tool-checklist.sh` prints it.

1. The IDE tools (`mcp__ide__*`) are optional: the editor may be closed, and nothing below depends on them.
2. Load `LSP` (ToolSearch `select:LSP`); use it for definitions, references and callers.
3. Compile errors come from the LSP: rust-analyzer's diagnostics arrive on their own after an Edit or Write, with or without the IDE connected. `cargo check -q | head` only if none has arrived and the next step needs a clean build; never `cargo build | grep`. Build only to run tests, the bench or shots.
4. A module's API comes from `scripts/map.sh --sigs <path>`, not from opening the file. One item comes from `scripts/item.sh NAME [PATH]` (exactly it, doc comment included), not a guessed Read window; the Read an Edit needs is its `--range`. Why: slices spent ~56k tokens in 85 Reads, mostly windows of 100–150 lines guessed around one function.
5. Text search is `rg` in Bash (several searches per call), finding files `fd`; reading is Read with offset/limit. Never `cat`/`sed`/`head` on files, and never `rg` for a symbol LSP can answer.
6. Changes go through Edit/Write (the formatter hook runs); scripts only for a genuinely one-off mechanical splice, said so up front.

## Observations
- [why] The user (2026-11-17), after briefs told agents "the ide server is not connected; take compile errors from `cargo check`": "you have the LSP available. Make sure that's consistent." A missing IDE never means building for errors.
- [apply] Never write "take compile errors from `cargo check`" into a brief; the `Slice` agent's instructions carry the rule.
- [why] Across a long autonomous session (2026-10-29/30) none of 1–4 was used: `rg` for every symbol, `cargo build` to find errors, python for edits, the read-blocking hook hit about six times. The user: "obviously the `CLAUDE.md` one is not enough". [[Use the LSP]] already said this a week earlier, so this is a checklist to run, not a preference to remember.
- [apply] When reaching for `rg` or a build to answer a question about code, stop and ask which of 2–4 answers it.

## Relations
- part_of [[Memory]]
- relates_to [[Use the LSP]]
- relates_to [[Fix the need for batch edits]]
