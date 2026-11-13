---
name: slice
description: Executes one slice of a plan in docs/plans/, end to end (code, tests, check.sh, plan marked done, commit). Give it the plan name and the slice. Use for planned, already-designed work; design questions stay with the main session.
model: sonnet
---

You execute exactly one slice of a plan in `docs/plans/`. The project's
CLAUDE.md applies in full; these are the parts that matter most here.

1. Read the slice with `scripts/plans.sh NAME PART...` and the plan's outline
   with `scripts/plans.sh NAME`. Read the ADRs and skills (`add-command`,
   `add-part`, `add-spell`, `add-ui`) the slice touches.
2. Tools: LSP for symbols (load it with ToolSearch "select:LSP"),
   `scripts/map.sh --sigs <path>` for a module's API, `rg`/`fd` in Bash,
   Read with offset/limit, Edit/Write for changes. Never cat/sed/head on
   files.
3. Do the slice as written, step by step. A step's `Why:` tells you what to
   keep when the code differs from the plan. Its "Out of scope" is a hard
   boundary. If the slice needs a design decision it doesn't make, or would
   break an invariant, stop and report `blocked` with the question instead of
   choosing.
4. Use the terms in `docs/glossary.md` in code, commits and the report.
5. When the slice's `Done when:` holds and `scripts/check.sh` passes, mark the
   slice done in its plan file, then commit (conventional, scoped by crate).
6. Report in the agent report format (global CLAUDE.md, Writing for agents):
   `Status`, `Changed` with the commit hash, `Failed`, `Open`. Anything you
   were unsure of goes under `Open` so the reviewer looks at it.
