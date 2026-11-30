---
title: Fix the need for batch edits
type: memory
permalink: roguelike/memory/fix-the-need-for-batch-edits
summary: repeated multi-site edits mean the design is wrong
---

# Fix the need for batch edits

When a change keeps needing the same edits in many places (e.g. a new component touching entity.rs, blueprint.rs and six spots in save.rs), don't batch them with ad-hoc python. Fix the design so one place suffices, or build a reusable tool for that kind of change; otherwise use Edit/Write.

## Observations
- [rule] Repeated multi-site edits mean the design is wrong; fix the design or build a tool, never script around it
- [why] The user: "if you need to make batch edits, then solve needing to do batch edits, something in the design is wrong… It's good you're saving round trips, but not at the cost of more round trips." Python edits skipped the formatter hook (two commits amended) and half-applied when one replacement failed. (2026-10-29)
- [apply] When the same multi-file edit pattern shows up a second time, stop and propose the design fix or tool before continuing.

## Relations
- part_of [[Memory]]
- relates_to [[Commits and breaking changes]]
