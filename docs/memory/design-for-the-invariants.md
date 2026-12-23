---
title: Design for the invariants
type: memory
permalink: roguelike/memory/design-for-the-invariants
summary: design for the system's guarantees (all writes through commands, deterministic); never hedge a design around tests, hypothetical rule-breakers or defensive cases the system rules out
---

# Design for the invariants

## Observations

- [rule] Reason from the guarantees the system already gives (every mutation goes through the command bracket, determinism, closed lists). Never add a flag, fallback, safety net or "what if" branch for a case those guarantees rule out, and never weigh a design by what a test might do to the state.
- [rule] A test that sets up a state by hand (assigning `state.map`, writing `Position` through `parts`) is the test's own business. If it breaks an invariant, the test is wrong. Tests never shape production design.
- [why] Owner, 2026-12-23, designing a tile-occupancy index: Claude kept proposing dirty flags, "debug-only verification", lazy rebuilds, and a sizing risk because tests assign `state.map`. The owner called each one out as caution against situations that cannot happen, and that the reasoning was absurd (by the same logic tests using `unsafe` would force manual memory management).
- [apply] Before listing a risk, name the code path that can cause it in production. If none exists, leave it out. Prefer the one simple mechanism that fits the existing structure (a sibling grid beside `map`, a hecs `ChangeTracker`) over layered safeguards.

## Relations

- part_of [[Memory]]
- relates_to [[Best tool, not the owner's taste]]
