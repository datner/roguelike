---
title: Memory
type: index
permalink: roguelike/memory/readme
---

# Memory

How the user wants Claude to work on this repo: corrections and confirmed approaches, each with its why. Facts about the game itself belong in the GDD, the bible, plans and ADRs, not here.

How to write one: the `knowledge-base` skill.

## Notes
- [[Actionable status panels]] — status panels lead with decisions and exceptions, not progress heuristics
- [[Best tool, not the owner's taste]] — recommend the technically best design and hold it; a stated preference of the owner's is not an argument
- [[Check once at the end]] — while iterating on a look or a tweak, view the one probe export and stop; run project_check and bless snapshots once, when the owner says it is done
- [[Closed lists stay closed]] — Command, the component list, Blueprints, Rngs stay enums and fields naming every system; never propose a trait registry in their place
- [[Commits and breaking changes]] — commit at slice ends without asking; land by rebase, never a merge commit; breaking changes need no permission
- [[Design for the invariants]] — design for the system's guarantees (all writes through commands, deterministic); never hedge a design around tests, hypothetical rule-breakers or defensive cases the system rules out
- [[Design talk with the owner]] — search the GDD and bible before asking; its words are terms; a story is feeling, not rules
- [[Engine line]] — gui stays on eframe (ADR 0031); stop and ask only at its two lines
- [[Fix the need for batch edits]] — repeated multi-site edits mean the design is wrong
- [[Guard rewrites on evidence]] — a guard rewrites a call instead of refusing only where the result keeps its shape, and only after friction numbers show it helps
- [[GUI terminal look]] — terminal-looking chrome; light, sprites, effects welcome
- [[Human side channels]] — one-off questions use an isolated read-only background agent, and its answer must surface without entering the main model context
- [[Keyboard-first controls]] — mouse only complements keyboard flows
- [[Never run the hanging tests]] — no test takes a second; rewrite a slow one to its essence, never ignore it; a household sweep once hung nine sessions, so sweeps stay small and are not run by filter unasked
- [[One concern per part]] — language/display data get their own component or entry, in the same file unless the words are a body or have no one home
- [[Seen before done]] — a visual or UI fix is done only once its output was seen (owner, export, shot), never on green tests or an assumed API
- [[Slices by tier]] — tag slices mechanical/development/design; dispatch to the tier's pi profile; mechanical means writing, not problem solving; a mechanical slice names its Scout queries; trip one tier up; images go to Haiku

## Relations

- relates_to [[glossary]]
