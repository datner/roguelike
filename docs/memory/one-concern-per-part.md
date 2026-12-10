---
title: One concern per part
type: memory
permalink: roguelike/memory/one-concern-per-part
summary: language/display data get their own component or entry, in the same file unless the words are a body or have no one home
---

# One concern per part

## Observations

- [rule] Data about how something reads or shows (language, display) gets its own component or entry, never extra fields on a mechanical struct (recorded in `game/CLAUDE.md`, Patterns).
- [rule] The separate entry may sit in the same file; a separate file only for words written and reviewed as a body, or whose subjects have no one home.
- [why] Bloating `Technique` with data that doesn't describe it "is a habit that will come back to bite us" (owner, 2026-10-23); the rule avoids noise in the data and changes forced elsewhere for a reason that is only principled.

## Relations

- part_of [[Memory]]
