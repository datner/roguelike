---
title: Slices by tier
type: memory
permalink: roguelike/memory/slices-by-tier
summary: tag slices mechanical/development/design; Haiku/Sonnet/Opus; make as many
  mechanical as can be; a mechanical slice names its `Scout:` queries and the child runs them, mechanical means writing, not
  problem solving, never a tail alone, the call cap is a checkpoint; trip one tier up, split past
  design; dispatch on a Sonnet main session; images are looked at by Haiku only
---

# Slices by tier

Every slice in a plan is tagged `mechanical`, `development` or `design` and is sent to Haiku, Sonnet or Opus by that tag. The rules are in `docs/plans/README.md` (Tiers).

## Observations

- [rule] Tag each slice with its tier when writing the plan; send it to the `Slice` agent with `model` set from the tier.
- [rule] A slice trips one tier upward: judge it for the next model, don't send it up blindly. One that trips out of `design` is split in the plan.
- [why] The owner is on a Pro plan and slices were eating the budget; Sonnet taking 350k tokens and 120 tool calls on a slice means Opus would have done it for less.
- [apply] Write plans so as many slices as can be are `mechanical`: name the sites (a query run while planning), write out the code or an ast-grep rewrite, name the tests, end on a tool-decided `Done when:`. The main session doesn't build slices itself.
- [rule] Dispatching a written plan runs on a Sonnet main session; design and plan writing on Opus. Every handoff prompt starts with its `/model` line.
- [why] The owner wants Haiku used as much as it can be (2026-11-28); the main session's model is the biggest cost.
- [rule] A `mechanical` slice carries a `Scout:` line, the queries (`item.sh --range`, `rg -n`, `ast-grep`) that find its sites; the brief copies it and the child runs it first, in one batch. The main session never scouts (owner, 2026-12-08). A query that finds nothing is the child's `blocked: tier`: fix the plan, resend.
- [why] The owner (2026-12-08): the scouting tools are good enough, and the `slice-budget` guardrails stop a child that strays; scouting in the main session cost the dearest model's context and went stale as slices landed.
- [rule] `mechanical` means writing the code, as opposed to solving a complex problem (owner, 2026-12-05: the old definition was too narrow): choices made and sites named, not every line written out. A slice that must solve something is `development` and keeps its own tail (`mod` line, docs, regenerated files). Never a slice of the tail alone.
- [why] The owner (2026-11-28): handing Haiku only data, docs and regenerated files is busywork the delegator already did while writing the brief; a slice's ~15 calls of overhead outweigh a 2–3 edit tail.
- [rule] Haiku's 80-call cap is a checkpoint against adventures, not a size limit (owner, 2026-12-05): review the direction, then send another pass, elevate, or fix it yourself. Straightforward work without a massive context can be 600 calls on Haiku; split only for context. Tier measures complexity only (problem solving, immersive writing), never size (owner, 2026-12-05). Don't have a dearer agent read the project to write out what the mechanical child would read anyway.
- [why] In `vaults` and `first-hour`, 3 of 6 mechanical slices tripped and Haiku spent 17–31 of 40 calls orienting; pushing every slice up a tier would waste the cheap model, so the orienting moved to a cheap scout instead.
- [rule] Looking at images (shots, mocks, references) goes to a Haiku agent with a question to answer ("is the rim drawn on every chasm edge?"), never to the main session or a Sonnet/Opus slice; it returns the answer in words. Plans say which steps are image checks and send them to Haiku.
- [why] The owner (2026-11-30): images are the dearest input, and judging a shot against a written rule is a cheap model's work.
- [rule] A development slice short only of sites and written-out code is specified out by a `spec` child before dispatch, not by the main session; the child retags it `mechanical`, and the main session reviews the diff before dispatching it.
- [why] The author's effort, not the slice's nature, is what keeps most slices at development; that effort is queries and transcription, the cheapest work to delegate.
- [rule] The `slice-budget` hook stops a mechanical run (no edit by call 20, 80 calls) and every tier (a repeated call, a 4th outside read); development and design keep their 80 and 120 counts. Blocks are logged to `.claude/state/slice-guards.jsonl` (plan `slice-guards`).

## Relations

- part_of [[Memory]]
- relates_to [[Plans]]
- relates_to [[Plan the whole task]]
- relates_to [[slice-fanning]]
