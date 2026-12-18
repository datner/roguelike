---
title: Seen before done
type: memory
permalink: roguelike/memory/seen-before-done
summary: a visual or UI fix is done only once its output was seen (owner, export, shot), never on green tests or an assumed API
---

# Seen before done

## Observations

- [rule] Never report a drawing, layout or UI fix as done until its output was seen: by the owner, through a text export, or through `scripts/shots.sh`. Green tests prove the rules held, not that it looks right.
- [why] camplab, 2026-12-18: every visual fault (grass inside the inn, chairs by the fire, the forge against the open side) was found by the owner, not by tests; and "the previews wrap now" was reported on an assumption about egui's `horizontal_wrapped` that was wrong, costing the owner a turn.
- [apply] A tool that draws gets a text export early, so Claude can read its output; a generator gets fixed-seed ASCII snapshots as test fixtures. Where nothing can be seen, say "built, not seen" in the report.

## Relations

- part_of [[Memory]]
- relates_to [[GUI terminal look]]
