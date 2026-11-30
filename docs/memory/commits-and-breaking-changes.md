---
title: Commits and breaking changes
type: memory
permalink: roguelike/memory/commits-and-breaking-changes
summary: commit at slice ends without asking; land by rebase, never a merge commit;
  breaking changes OK
---

# Commits and breaking changes

## Observations
- [rule] Commit without asking, at least at the end of every plan slice. Push/PR still only when asked.
- [rule] Breaking changes (save format, behaviour) need no permission; do them and mention them in the report.
- [rule] A non-building commit is allowed when making it build would need a very large commit or tangled isolation; otherwise keep commits building.
- [rule] Python only for one-off scripts with no simpler tool; prefer Edit (Python edits are error-prone and skip the formatter hook).
- [rule] When sure of a planned direction, keep going rather than stopping to ask.
- [rule] Land a branch on `main` by rebasing it onto `main` and fast-forwarding; never a merge commit. The user, 2026-11-13: "The repo is using rebase commits."
- [why] The user said so on 2026-10-22 in the gui-cycle postmortem, overriding the global "never commit unless asked" rule for this project.
- [apply] Finish a slice → `scripts/check.sh` → commit (conventional, crate-scoped).

## Relations
- part_of [[Memory]]
- relates_to [[Plan the whole task]]
- relates_to [[Fix the need for batch edits]]
