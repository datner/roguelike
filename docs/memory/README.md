---
title: Memory
type: index
permalink: roguelike/memory/readme
---

# Memory

How the user wants Claude to work on this repo: corrections and confirmed approaches, each with its why. Facts about the game itself belong in the vision, plans and ADRs, not here.

A new memory is one note in `docs/memory/` (bm_write, project `roguelike`): a `# Title`, a short body, `## Observations` as `- [rule|why|apply|preference] …`, and `## Relations` with `- part_of [[Memory]]` plus links to related notes and docs. Link only notes that exist (`[[title]]` as bm shows it); never invent a target to link to. Add it to the list below. Update a note rather than adding a near-duplicate; delete one that turns out wrong.

## Notes
- [[Use the project tools]] — start-of-task checklist: IDE, LSP, map --sigs, rg/Read, Edit
- [[Use the LSP]] — LSP first for symbols; rg only for non-symbol text
- [[Fix the need for batch edits]] — repeated multi-site edits mean the design is wrong
- [[Commits and breaking changes]] — commit at slice ends without asking; breaking changes OK
- [[Plan the whole task]] — a requested plan covers every slice
- [[Agent tooling is mine to decide]] — implement agent-facing tooling without asking
- [[One concern per part]] — language/display data get their own component
- [[Keyboard-first controls]] — mouse only complements keyboard flows
- [[GUI terminal look]] — terminal-looking chrome; light, sprites, effects welcome
- [[Suggest bevy_egui move]] — check gui tasks against ADR 0020's triggers
- [[Ponytail mode off]] — don't re-enable; offer the audit after big features
