---
title: Slices by tier
type: memory
permalink: roguelike/memory/slices-by-tier
summary: tag slices mechanical/development/design; dispatch to the tier's pi profile; mechanical means writing, not problem solving; a mechanical slice names its Scout queries; trip one tier up; images go to Haiku
---

# Slices by tier

## Observations

- [rule] Tag each slice with its tier when writing the plan; `tsk dispatch` sends it to the tier's pi profile (`docs/plans/README.md`, Tiers). The main session never builds a slice or scouts for one.
- [why] The main session is the biggest cost; a cheaper model that thrashes costs more than the dearer one that would have done it in a third of the calls.
- [rule] `mechanical` is writing code whose choices are made and sites named; a slice that must solve something is `development` and keeps its own tail (`mod` line, docs, regenerated files). Never a slice of the tail alone, and never tier by size.
- [why] A slice's ~15 calls of overhead outweigh a 2–3 edit tail; the call cap is a checkpoint against adventures, not a size limit.
- [rule] A `mechanical` slice carries a `Scout:` line the child runs first; a query that finds nothing is the child's `blocked: tier`, and the plan is fixed and resent.
- [why] Haiku spent 17–31 of 40 calls orienting before named queries.
- [rule] A slice trips one tier upward: settle the plan's open question first, never send it up blindly. A slice that trips out of `design` is split.
- [rule] Dispatching a written plan runs on a Sonnet main session, design and plan writing on Opus; every handoff prompt starts with its `/model` line.
- [rule] Images (shots, mocks) go to a Haiku agent with a question to answer, never to the main session or a Sonnet or Opus slice.
- [why] Images are the dearest input, and judging one against a written rule is cheap work.

## Relations

- part_of [[Memory]]
- relates_to [[Plans]]
