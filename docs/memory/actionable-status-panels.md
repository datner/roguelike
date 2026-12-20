---
title: Actionable status panels
type: memory
permalink: roguelike/memory/actionable-status-panels
summary: status panels lead with decisions and exceptions, not progress heuristics
---

# Actionable status panels

## Observations

- [preference] An always-visible status panel earns its screen space by answering “what needs me, what is moving, what can start, and what is inconsistent”; open-slice counts and completion heuristics are secondary.
- [rule] The plan files describe the work; the tsk board describes its working state. A panel reads both and shows drift instead of inferring status from plan headings alone.
- [rule] Lead with reviews and blocks waiting on the owner, then work in motion, ready tasks, dependency waits, and plan/board drift. Include task ids, assignees, step progress, and the reason a task is waiting.
- [apply] Use a non-capturing overlay for status so the editor keeps focus, refresh after agent runs and periodically while visible, and cap detail without hiding the counts.

## Relations

- part_of [[Memory]]
- relates_to [[Human side channels]]
- relates_to [[Keyboard-first controls]]
