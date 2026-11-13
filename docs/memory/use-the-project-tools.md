---
title: Use the project tools
type: feedback
permalink: roguelike/memory/use-the-project-tools
---

# Use the project tools

A start-of-task checklist, run at the start of every coding task and again after any long break (context compaction, a background job finishing). The SessionStart hook `.claude/hooks/tool-checklist.sh` prints it.

1. Check the IDE tools (`mcp__ide__*`) are there; if not, say so.
2. Load `LSP` (ToolSearch `select:LSP`); use it for definitions, references and callers.
3. Compile errors come from IDE diagnostics, not `cargo build | grep`; build only to run tests, the bench or shots.
4. A module's API comes from `scripts/map.sh --sigs <path>`, not from opening the file.
5. Text search is `rg` in Bash (several searches per call), finding files `fd`; reading is Read with offset/limit. Never `cat`/`sed`/`head` on files, and never `rg` for a symbol LSP can answer.
6. Changes go through Edit/Write (the formatter hook runs); scripts only for a genuinely one-off mechanical splice, said so up front.

## Observations
- [why] Across a long autonomous session (2026-10-29/30) none of 1–4 was used: `rg` for every symbol, `cargo build` to find errors, python for edits, the read-blocking hook hit about six times. The user: "obviously the `CLAUDE.md` one is not enough". [[Use the LSP]] already said this a week earlier, so this is a checklist to run, not a preference to remember.
- [apply] When reaching for `rg` or a build to answer a question about code, stop and ask which of 2–4 answers it.

## Relations
- part_of [[Memory]]
- relates_to [[Use the LSP]]
- relates_to [[Fix the need for batch edits]]
