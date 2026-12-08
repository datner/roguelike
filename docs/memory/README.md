---
title: Memory
type: index
permalink: roguelike/memory/readme
---

# Memory

How the user wants Claude to work on this repo: corrections and confirmed approaches, each with its why. Facts about the game itself belong in the GDD, the bible, plans and ADRs, not here.

How to write one: the `knowledge-base` skill.

## Notes
- [[Agent tooling is mine to decide]] — implement agent-facing tooling without asking
- [[Answer from the knowledge base]] — explain the game from `bm_search` first; code only to check; fix the docs where they're wrong
- [[Audit agent transcripts]] — after an agent returns and the next is dispatched, audit its transcript (Explore, jq) and fix what it did wrong at the cause
- [[Check only what changed]] — slices run `check.sh --changed`; the whole check at a plan's end and a gate; the bench only at a plan's end, never as a refactor's guard
- [[Commits and breaking changes]] — commit at slice ends without asking; land by rebase, never a merge commit; breaking changes OK
- [[Design talk with the owner]] — search the GDD and bible before asking; its words are terms; a story is feeling, not rules
- [[Engine line]] — gui stays on eframe (ADR 0031); stop and ask only at its two lines
- [[Fix the need for batch edits]] — repeated multi-site edits mean the design is wrong
- [[GUI terminal look]] — terminal-looking chrome; light, sprites, effects welcome
- [[Keep the knowledge base current]] — design answers go into their ADR/plan the same turn; each slice updates the docs for what it changed
- [[Keyboard-first controls]] — mouse only complements keyboard flows
- [[One concern per part]] — language/display data get their own component or entry, in the same file unless the words are a body or have no one home
- [[OpenCode and T3 Code harness parity]] — OpenCode runs the Claude hooks through a plugin; every tier dispatches there to its provider's copy of its model, and basic-memory is the one way into docs on both harnesses
- [[Plan the whole task]] — a requested plan covers every slice
- [[Ponytail mode off]] — don't re-enable; offer the audit after big features
- [[Slices by tier]] — tag slices mechanical/development/design; Haiku/Sonnet/Opus; make as many mechanical as can be; a mechanical slice names its `Scout:` queries and the child runs them, mechanical means writing, not problem solving, never a tail alone, the call cap is a checkpoint; trip one tier up, split past design; dispatch on a Sonnet main session; images are looked at by Haiku only
- [[Use the LSP]] — LSP first for symbols; rg only for non-symbol text
- [[Use the project tools]] — start-of-task checklist: knowledge base, LSP (symbols and compile errors), rg/Read, Edit; hooks enforce the first two

## Relations

- relates_to [[glossary]]
