---
title: brief
type: schema
entity: brief
version: 1
schema:
  find(array): string, one fact a session needed, with path:line:col where it has a place
  rejected?(array): string, an idea turned down and why
  gotcha?(array): string, what cost a session time or misled it
  open?(array): string, what is not settled yet
settings:
  validation: strict
  frontmatter:
    updated: string
    commit: string
permalink: roguelike/schemas/brief
---

# Brief schema

A brief (frontmatter `type: brief`, in `docs/briefs/`) hands knowledge from one session to the next
on the same plan, so each has less to look up. It is a live document: the session that uses it
corrects and extends it before it ends. It holds facts, not argument; decisions belong in the plan
or an ADR, which win over it.

- Open with a short summary: what is in it, and which plan it serves.
- Then one line per fact. A line never wraps and never ends in `)`.
- `updated:` is the date it was last corrected. `commit:` is the commit its positions were read at,
  quoted. The symbol's name is the truth and the position a hint: `git diff <commit> -- <path>`
  shows whether it moved.
- Link the plans it serves under `## Relations`.

Briefs written before this schema are `type: note` and stay so until someone next works from one.
`scripts/check.sh` (step `decisions`) mirrors this schema; change the mirror with it.

## Relations
- relates_to [[plan]]
