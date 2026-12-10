---
title: Commits and breaking changes
type: memory
permalink: roguelike/memory/commits-and-breaking-changes
summary: commit at slice ends without asking; land by rebase, never a merge commit; breaking changes need no permission
---

# Commits and breaking changes

## Observations

- [rule] Commit without asking, at least at the end of every slice; push or open a PR only when asked.
- [rule] Land a branch on `main` by rebasing and fast-forwarding, never a merge commit.
- [rule] Breaking changes (save format, behaviour) need no permission; mention them in the report.
- [rule] A commit that does not build is allowed only when making it build would take a very large or tangled commit.
- [rule] When sure of a direction, keep going rather than asking.

## Relations

- part_of [[Memory]]
