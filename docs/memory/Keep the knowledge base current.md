---
title: Keep the knowledge base current
type: memory
permalink: roguelike/memory/keep-the-knowledge-base-current
summary: design answers go into their ADR/plan the same turn; each slice updates the
  docs for what it changed
---

# Keep the knowledge base current

The docs are how the next session, and the owner, get answers ("where does armor apply?", "can a Done's push race a Do's?"). They must answer as the code and the decisions stand now, not as of the last doc-only slice.

## Observations
- [rule] When a design question is worked through with the owner, write the answer into the ADR or plan it belongs to in the same turn, with the worked case, before moving on
- [rule] A slice updates the docs that describe what it changed (`docs/events.md`, the crate's CLAUDE.md, the recipe skill) in its own commit; a plan's docs slice only sweeps for what was left stale
- [why] The user (2026-11-27): "keep the knowledge base updated throughout so it accurately answers questions like we just worked through."
- [apply] Plans put a "docs describe the system as this slice left it" line in every slice's Done-when (as `modular-resolution` does)

## Relations
- part_of [[Memory]]
- relates_to [[Design talk with the owner]]
- relates_to [[Plans]]