---
title: Slices by tier
type: note
permalink: roguelike/memory/slices-by-tier
---

# Slices by tier

Every slice in a plan is tagged `mechanical`, `development` or `design` and is sent to Haiku, Sonnet or Opus by that tag. The rules are in `docs/plans/README.md` (Tiers).

## Observations

- [rule] Tag each slice with its tier when writing the plan; send it to the `Slice` agent with `model` set from the tier.
- [rule] A slice trips one tier upward: judge it for the next model, don't send it up blindly. One that trips out of `design` is split in the plan.
- [why] The owner is on a Pro plan and slices were eating the budget; Sonnet taking 350k tokens and 120 tool calls on a slice means Opus would have done it for less.
- [apply] Write plans so most slices are `development`; pull runs of mechanical steps into their own slice; the main session doesn't build slices itself.

## Relations

- part_of [[Memory]]
- relates_to [[Plans]]
- relates_to [[Plan the whole task]]
