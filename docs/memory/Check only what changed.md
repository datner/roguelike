---
title: Check only what changed
type: memory
permalink: roguelike/memory/check-only-what-changed
summary: slices run `check.sh --changed`; the whole check at a plan's end and a gate;
  the bench only at a plan's end, never as a refactor's guard
---

# Check only what changed

A slice agent runs `scripts/check.sh --changed`, not the blanket `scripts/check.sh`. It picks steps and crates from the files that differ from HEAD: a `gui/` change runs the docs checks, fmt, clippy and the tests of `gui` only; `game/`, `data/`, the manifests or `scripts/` run everything. The whole check runs at a plan's last slice and by the main session at a gate.

## Observations
- [rule] Agents test only the parts their change can break; the whole check is for a plan's end and a gate
- [why] The user (2026-11-17): "the blanket `check.sh` takes too long. Make the agents only test the parts that are relevant for them to check." Agents were also running it in the background and burning tool calls on waits.
- [apply] Likewise `scripts/shots.sh --check` with the names of the shots a change touches, not all of them, until the plan's last slice.
- [apply] Run the check once, in the foreground, at the end of a slice.
- [rule] The balance bench is not a guard for refactors: run `cargo balance` once, at a plan's end, and list the moved numbers to tune later; no slice's Done-when asks for `cargo balance --check`
- [why] The user (2026-11-27): "no need to run the bench after every little change … otherwise every agent would live for an hour every time. If the numbers change, we'll tune them. The point is a better codebase." The test suite already runs every slice.
- [apply] A slice may reorder RNG draws to simplify code; it updates a test that pinned a seeded draw and names the reorder in the commit.

## Relations
- part_of [[Memory]]
- relates_to [[Slices by tier]]
- relates_to [[Use the project tools]]