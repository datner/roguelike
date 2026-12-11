---
title: adr
type: schema
entity: adr
version: 1
schema:
  decision(array): string, what was decided; one per list line in the ADR's Decision
  why?(array): string, why it was chosen over the alternative, moved out of Context
settings:
  validation: strict
permalink: roguelike/schemas/adr
---

# ADR schema

What every ADR in `docs/decisions/` (frontmatter `type: adr`) must carry, so a search with
`items: ["observation"]` answers "what was decided" and "why" from single lines instead of whole
notes. `scripts/check.sh` (step `decisions`)
mirrors it in a gawk pass and runs `bm schema validate --strict` itself every few days;
change that mirror with this schema.

## Relations
- relates_to [[Decisions]]