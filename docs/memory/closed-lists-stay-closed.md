---
title: Closed lists stay closed
type: memory
permalink: roguelike/memory/closed-lists-stay-closed
summary: Command, the component list, Blueprints, Rngs stay enums and fields naming every system; never propose a trait registry in their place
---

# Closed lists stay closed

## Observations

- [rule] The lists that name every system (`Command`, the `with_components!` list, `Blueprints`' fields, `Rngs`' streams, the event registrations) stay closed enums, macro lists and struct fields. Never propose a trait object, `Box<dyn …>` or runtime registry in their place, even to cut a dependency.
- [rule] Traits are welcome: each variant's payload implements a trait, and the enum's impl is one exhaustive `match` over them (static dispatch). To decouple, move the payload types and impls away from the list; the list itself stays one file.
- [why] A missing arm is a compile error where a registry makes it a runtime `panic!` or a lost save component; and an agent learns every system by reading one file as text, where a registry scatters it across impls only the type system joins.
- [context] This was Claude's advice in an earlier session, which the owner accepted against his own taste: he likes trait-based systems (2026-12-19). The rule is against runtime registries, not traits: a trait on each variant's payload, dispatched by the closed enum's exhaustive match, keeps both.

## Relations

- part_of [[Memory]]
- relates_to [[game-split]]
