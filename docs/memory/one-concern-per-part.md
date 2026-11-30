---
title: One concern per part
type: memory
permalink: roguelike/memory/one-concern-per-part
summary: language/display data get their own component or entry, in the same file
  unless the words are a body or have no one home
---

# One concern per part

Never add auxiliary fields (log wording, display hints, phrasing) to a mechanical component or data struct such as `Technique`. Put them in their own part/entry (e.g. `Verb { word, at }` beside `Name`).

## Observations
- [why] The user (2026-11-30): what the rule avoids is noise in the data, and a change in one place forcing changes elsewhere for a reason that is only principled, with no technical one.
- [apply] The separate entry may sit in the same file as what it describes. A separate file only for words written and reviewed as a body, or whose subjects have no one home; never one that just repeats names across files.
- [rule] Language/display/aux data get their own component, never extra fields on mechanical structs
- [why] The user: bloating `Technique` with data that doesn't describe it "is a habit that will come back to bite us"; holds for all data classes. (2026-10-23)
- [apply] When a new field is about how something reads or shows rather than what it is or does, make a separate component. Recorded in `game/CLAUDE.md` Patterns.

## Relations
- part_of [[Memory]]
- relates_to [[0004-data-driven-blueprints]]
