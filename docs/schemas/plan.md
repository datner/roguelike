---
title: plan
type: schema
entity: plan
version: 1
schema:
  decision?(array): string, what was decided; one per list line
  why?(array): string, why it was chosen over the alternative
settings:
  validation: strict
  frontmatter:
    status(enum): [open, done]
    open_slices: integer
permalink: roguelike/schemas/plan
---

# Plan schema

What every plan in `docs/plans/` (frontmatter `type: plan`, written by `scripts/plans.sh --sync`)
carries, so a search can filter on `status` and return a plan's `[decision]` lines one at a time.
Decisions are optional because a plan may have none yet. `scripts/check.sh` (step `decisions`)
mirrors it in a gawk pass and runs `bm schema validate --strict` itself every few days;
change that mirror with this schema.

## Relations
- relates_to [[Decisions]]
- relates_to [[adr]]
