---
title: Check once at the end
type: memory
permalink: roguelike/memory/check-once-at-the-end
summary: while iterating on a look or a tweak, view the one probe export and stop; run project_check and bless snapshots once, when the owner says it is done
---

# Check once at the end

## Observations

- [rule] While iterating on a small change (a fence, a door, a tweak the owner is judging by eye), do not run `project_check`, bless snapshots or commit after each edit. Render the one probe (a throwaway test writing the export), look, and edit again.
- [why] 2026-12-26: the owner stopped me after I ran the full check and a commit on every one-line fence change; each run costs about 40 s and a commit, and the owner reads the picture, not the gate.
- [apply] Run `project_check` and `CAMPLAB_BLESS=1` once when the owner calls the change done or asks for a commit. Remove the probe test then.

## Relations

- part_of [[Memory]]
- relates_to [[Seen before done]]
