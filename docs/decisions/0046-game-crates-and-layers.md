---
permalink: roguelike/decisions/0046-game-crates-and-layers
title: 0046-game-crates-and-layers
type: adr
status: accepted
---

# 0046 — `game` is split by kind into layered crates, each with a line budget

Date: 2026-12-19

## Context

`game` is 80k lines in one crate: a one-line change rebuilds its test binary in about a minute with kache off, and nothing said it was growing until that was felt. The plan `game-split` measures it (`scripts/modgraph.sh`, its `## Measured`) and cuts it. This ADR holds the rules the cuts and every later system obey; the cuts themselves are the plan's slices.

## Decision

- [decision] **Split by kind: vocabulary and kernel at the bottom, rules in the middle, routing at the top.** `game-core` (layer 0) is the **kernel**: it holds every component, command payload, event and blueprint family, the closed lists naming them, and the machinery: `World`, `GameState`, the bracket, queue, time, rngs, grids, the content loader, the save code. System crates hold each system's rules as free functions over core's types, in tiers (amended 2026-12-23, next decision). `game` (layer 9) is the assembly: the exhaustive `match`es routing each variant to its system, the event registrations, `with_map`. `front`, `gui`, `bench`, `rq` and `camplab` are layer 10 and name only `game` and listed layer-10 tools.
- [why] In an ECS with a command queue the vocabulary is what systems share, so per-system types would turn each shared read into a sibling dependency; what is truly per-system is the rules, most of the lines and most of the edits, and plain data and free functions need no generics.
- [decision] **System crates sit in three tiers, one layer each (amended 2026-12-23).** Layer 1 holds the **base systems**, what every feature is built from: body (health, damage, damage types, skill growth, effects as timed state), space (tiles, the dungeon's description, phase, light, sight, flight, area) and words (grammar, the ledger's facts), as `game-body`, `game-space`, `game-words` or fewer crates to start. Layer 2 holds the **primary systems**, what a creature can do and what changes how: combat and strike, ranged, ammo, opportunity, technique, spell, style. Layer 3 holds the **auxiliary systems**, whatever decides, reacts or keeps: ai, camp, craft, legacy, telling, discovery, sleep, rest, vault and the rest. A crate may depend on any lower layer. A system's tier follows from what it needs and what needs it (`docs/briefs/system-hierarchy.md`, Tiers), not from taste or line count.
- [why] The split by kind kept only two of the brief's four tiers, so `game-core`'s name came to mean the kernel and the base systems had no home: `effect`, which every system applies, looked like either kernel or a pile of layer-2 exceptions. With tiers, which way two systems connect follows from where they sit, and the crate name stays: `game-core` is the kernel, and the tier is named base so that "core" never means two things.
- [decision] **The closed lists stay closed, each in one file in `game-core`.** `Command`, the component list, `Blueprints`' fields and `Rngs`' streams stay enums, macro lists and struct fields naming every system; there is no runtime registry, no `Box<dyn …>` and no trait layer over them.
- [why] A missing arm is a compile error where a registry makes it a runtime panic or a lost component, and one file names every system for an agent reading text.
- [decision] **A system's rule written as an inherent method on a core type becomes a free function in its system crate.** Constructors, accessors and the type's own invariants stay; an extension trait only where call sites read much worse as functions.
- [why] The orphan rule keeps inherent impls in the type's crate, and rules left there drag core back into the old `game`.
- [decision] **Plan for no early cutoff: a change to a crate recompiles every crate above it.** Cargo marks a dependent dirty when a dependency's inputs change and never compares its output, so a vocabulary change rebuilds everything and that is accepted; the payoff is crate size and parallelism.
- [why] Cargo has no interface-only fingerprint (issue 17439); a separate kernel crate is decided from measured numbers, and revisited if early cutoff lands.
- [decision] **Every crate has a layer in `scripts/units.tsv` and a workspace dependency goes to a strictly lower, listed layer.** The `units` check reads `cargo metadata` for normal, build and dev dependencies and fails an unlisted one, an equal or higher layer, or a layer-10 crate naming anything but `game` and its listed tools.
- [why] Cargo refuses cycles already; what it allows is a web of siblings, which rebuilds as much as one crate did, and dev-dependency cycles that hide coupling. A layer number makes both impossible and a sibling edge a visible, reviewed line.
- [decision] **How two systems connect follows from their tiers (amended 2026-12-23).** Down a tier is a plain dependency (combat uses `effect::bonus`). Within a tier, two systems that call each other or are edited together share a crate; otherwise they talk by a command or event, never a sibling dependency. Up a tier is a misplacement, resolved in this order: a misfiled type or function moves to its tier; a reaction becomes a command or event the owner handles (`effect` firing a rune pushes one and `spell` detonates, instead of `effect` calling `spell::detonate`); a question with several answers becomes a Consider; a call from the turn loop becomes a hook the assembly passes in. The command seam stays closed across every boundary: a system crate reads through `&GameState` and changes the world only by pushing commands.
- [why] Each step down that list adds coupling, and ADR 0002 and 0037 hold only if no crate above core gets a `pub` mutator.
- [decision] **Each crate has a line budget in `units.tsv`; the default is 20k lines and only the owner raises one.** The `units` step counts Rust lines under `<crate>/src`, tests included, and runs in `lint` and in `--changed` whenever a crate's Rust changed. A crate over budget carries its own number and a `why` naming the slice that brings it under; each cut lowers its row, so it only ratchets down.
- [why] A budget anyone may raise is no budget, and lines are the proxy because front-end compile time scales with a unit's source and a count is deterministic where a timing is not.
- [decision] **A game-system plan names its crate when it is written.** It carries a `Crate:` line after `Read first:`, and `scripts/plans.sh --lint` refuses an open plan with a `## Connections` list and no such line; `Exempt:` plans are skipped.
- [why] The cheap time to draw a boundary is before the code exists.
- [decision] **The tools read the crate list from `units.tsv`.** `check.sh --changed`, `scripts/map.sh`, `scripts/item.sh` and the `boundary` step take it from there in layer order; a new crate joins all of them by adding one row, and MAP groups by crate with its layer and role.
- [why] A crate the check, the map and the lookups do not see is one nobody guards.
- [decision] **Visibility inside `game-core` (amended at the lift, docs/plans/core-lift.md).** Every `pub(crate)`, `pub(super)` and `pub(in …)` in core is `pub`, except the fields of `GameState`, `Resolve`, `Building` and `Beside`, which stay `pub(crate)`. `game` reads those fields through accessors (`player()`, `kept()`, `vaults()`, …) and queues commands through `GameState::queue`; only the four types' fields can mutate the live state, and ADR 0002, 0037 and 0047 protect exactly that.
- [why] rustc enforces the crate edge, so the text ratchets (`cut-edges.tsv`, `world-uses/`, `orphans.tsv`) retired; widening everything else avoided reviewing about 730 sites.
- [decision] **`game-core` has a `testing` feature** (`game` enables it in its dev-dependencies and through its own `testing` feature). Core's `#[cfg(test)]` items other than `mod tests` blocks are `#[cfg(any(test, feature = "testing"))]`; the test-only accessors on `GameState` (`world`, `commands`, `*_mut`) sit behind it. Resolver 3 keeps it out of play builds.
- [why] A dependency's `cfg(test)` items are never compiled for its dependents.
- [decision] **`base` is a module in both crates.** `game-core/src/lib.rs` is `pub mod base; pub use base::*;` plus the root re-exports `Blueprints`, `Dir`, `FlightLook` and `Rgb`. Core's files keep their paths under `game-core/src/base/`; `game/src/base/mod.rs` turns each core `mod x;` into `pub use game_core::base::x;`, and `technique/` and `telling/` are split across both crates, `game`'s `mod.rs` re-exporting core's children. Nothing outside `base/` changed a path.
- [why] A path a system names is the same before and after the cut, so the move was a rename and not a rewrite.
- [decision] **Run `scripts/modgraph.sh` before any cut.** It is the measurement the split needed, and it is kept for the next crate that nears its budget.
- [why] A cut chosen without the numbers moves lines, not rebuild cost.

## Consequences

- `scripts/check.sh units` passes on the day this lands because `game`'s row is its current size rounded up; it must only go down. At the lift `game-core` is 25,000 and `game` 70,000.
- Open game-system plans written before this get a `Crate:` line when next touched; `--lint` names them.

## Relations

- relates_to [[game-split]]
- relates_to [[0001-workspace-and-rendering-seam]]
- relates_to [[0002-command-queue]]
- relates_to [[0037-every-action-is-bracketed]]
