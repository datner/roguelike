---
title: Answer from the knowledge base
type: memory
permalink: roguelike/memory/answer-from-the-knowledge-base
summary: explain the game from `bm_search` first; code only to check; fix the docs
  where they're wrong
---

# Answer from the knowledge base

To explain how the game works (a system, a seam, what goes through what), search the knowledge base first with `bm_search` and answer from what it says. Read code only to check a claim or fill a gap the docs leave. If the code disagrees with the docs, fix the docs in the same turn before answering.

## Observations
- [rule] To explain the game or its architecture, `bm_search` the `roguelike` project first and answer from its notes (events.md, ADRs, glossary, plans).
- [why] The owner directs that the knowledge base holds what is known. Going to the code instead means the explanation can't be trusted to match the docs, and a gap in the docs goes unrecorded.
- [apply] If the code contradicts a note (for example, unbracketed commands with an actor while the docs said "no actor"), correct the note and its ADR or glossary entry in the same turn, then answer.
- [apply] An explanation that needed the code means the docs had a gap; write the missing fact back into the doc that should have held it.

## Relations
- part_of [[Memory]]
- relates_to [[Keep the knowledge base current]]
- relates_to [[events]]
- [apply] Enforced by `.claude/hooks/kb-first.sh` (docs reads blocked until a `bm_search`) and step 2 of the SessionStart checklist; searching needs no skill load.