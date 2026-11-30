---
title: Ponytail mode off
type: memory
permalink: roguelike/memory/ponytail-mode-off
summary: don't re-enable; offer the audit after big features
---

# Ponytail mode off

The user turned ponytail mode off (2026-10-31) after it was judged redundant here: CLAUDE.md's scope discipline and report format already cover it, and its closing-line rule conflicts slightly with the report format. `/ponytail:ponytail-audit` found real bugs (a lineage wipe on a failed read, saves only on quit).

## Observations
- [rule] Don't suggest re-enabling the mode; when a big feature lands or before a release, offer the audit once
- [why] The mode cost tokens every session without changing decisions; the audit gave a fresh look that caught data-loss gaps.

## Relations
- part_of [[Memory]]
- relates_to [[Commits and breaking changes]]
