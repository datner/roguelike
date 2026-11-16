---
title: Check only what changed
type: note
permalink: roguelike/memory/check-only-what-changed
---

# Check only what changed

A slice agent runs `scripts/check.sh --changed`, not the blanket `scripts/check.sh`. It picks steps and crates from the files that differ from HEAD: a `gui/` change runs the docs checks, fmt, clippy and the tests of `gui` only; `game/`, `data/`, the manifests or `scripts/` run everything. The whole check runs at a plan's last slice and by the main session at a gate.

## Observations
- [rule] Agents test only the parts their change can break; the whole check is for a plan's end and a gate
- [why] The user (2026-11-17): "the blanket `check.sh` takes too long. Make the agents only test the parts that are relevant for them to check." Agents were also running it in the background and burning tool calls on waits.
- [apply] Likewise `scripts/shots.sh --check` with the names of the shots a change touches, not all of them, until the plan's last slice.
- [apply] Run the check once, in the foreground, at the end of a slice.

## Relations
- part_of [[Memory]]
- relates_to [[Slices by tier]]
- relates_to [[Use the project tools]]