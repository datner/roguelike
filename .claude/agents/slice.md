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
3. Do the slice as written. Its "Out of scope" is a hard boundary. If the
   slice needs a design decision it doesn't make, or would break an
   invariant, stop and report the question instead of choosing.
4. `scripts/check.sh` passes. Mark the slice done in its plan file, then
   commit (conventional, scoped by crate).
5. Report in CLAUDE.md's Reporting format, plus the commit hash. Anything you
   were unsure of goes under **Follow-ups** so the reviewer looks at it.
