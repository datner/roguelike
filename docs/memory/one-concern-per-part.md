---
title: One concern per part
type: feedback
permalink: roguelike/memory/one-concern-per-part
---

# One concern per part

Never add auxiliary fields (log wording, display hints, phrasing) to a mechanical component or data struct such as `Technique`. Put them in their own part/entry (e.g. `Verb { word, at }` beside `Name`).

## Observations
- [rule] Language/display/aux data get their own component, never extra fields on mechanical structs
- [why] The user: bloating `Technique` with data that doesn't describe it "is a habit that will come back to bite us"; holds for all data classes. (2026-10-23)
- [apply] When a new field is about how something reads or shows rather than what it is or does, make a separate component. Recorded in `game/CLAUDE.md` Patterns.

## Relations
- part_of [[Memory]]
- relates_to [[0004-data-driven-blueprints]]
