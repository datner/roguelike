---
title: Closed lists stay closed
type: memory
permalink: roguelike/memory/closed-lists-stay-closed
summary: Command, the component list, Blueprints, Rngs stay enums and fields naming every system; never propose a trait registry in their place
---

# Closed lists stay closed

## Observations

- [rule] The lists that name every system (`Command`, the `with_components!` list, `Blueprints`' fields, `Rngs`' streams, the event registrations) stay closed enums, macro lists and struct fields. Never propose a trait object, `Box<dyn …>` or runtime registry in their place, even to cut a dependency.
- [rule] To decouple, move behaviour away from the list (free functions in another module or crate, the exhaustive match in one place), not the list itself.
- [why] A missing arm is a compile error where a registry makes it a runtime `panic!` or a lost save component; and an agent learns every system by reading one file as text, where a registry scatters it across impls only the type system joins.
- [context] This was Claude's advice, which the owner accepted against his own taste for trait-based systems (2026-12-19). A trait per list (payloads implementing it beside their types) was then considered for `game-split` and rejected on its merits: the vocabulary is shared between systems, so per-system types become sibling dependencies. Judge each case on the merits, not on taste ([[Best tool, not the owner's taste]]).

## Relations

- part_of [[Memory]]
- relates_to [[game-split]]
