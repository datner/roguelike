---
title: memory
type: schema
entity: memory
version: 1
schema:
  rule(array): string, what to do or not do
  why?(array): string, the correction or reason behind the rule
  apply?(array): string, when it applies
  preference?(array): string, a stated preference
settings:
  validation: warn
  frontmatter:
    summary: string
permalink: roguelike/schemas/memory
---

# Memory schema

What a note in `docs/memory/` (frontmatter `type: memory`, every note but its README) should
carry: a `[rule]` line, usually with its `[why]` and `[apply]`. Validation is `warn`, not strict,
because two existing notes have no `[rule]` line. A `warn` schema never errors, so
`scripts/check.sh` (step `decisions`) checks it only in its periodic `bm schema validate` run.

## Relations
- relates_to [[adr]]
