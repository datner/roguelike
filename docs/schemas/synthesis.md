---
title: synthesis
type: schema
entity: synthesis
version: 1
schema:
  conclusion: string, the one-line conclusion the sources imply together
  source(array): string, a fact taken from a source and where it came from
  caveat?(array): string, what would make the conclusion wrong
settings:
  validation: warn
  frontmatter:
    checked: string
permalink: roguelike/schemas/synthesis
---

# Synthesis schema

A synthesis note (frontmatter `type: synthesis`, in `docs/synthesis/`) states a conclusion that
follows from facts in two or more other notes and that none of them states. It is derived, so it
never outranks its sources: if it disagrees with the GDD or an ADR, the source wins and the
synthesis is wrong.

- Open with `[conclusion]`, one line. Then one `[source]` line per fact used, naming its doc.
- Link every source with `- synthesizes [[Source]]` under `## Relations`. The auditor re-checks the
  note when a source changed after `checked:` (a `YYYY-MM-DD` date in frontmatter, set when the
  conclusion was last confirmed against its sources).
- A synthesis is proposed by the `auditor` agent and written only after the owner approves it. A
  rule it implies is not a rule until it is in the GDD or an ADR.

## Relations
- relates_to [[memory]]
