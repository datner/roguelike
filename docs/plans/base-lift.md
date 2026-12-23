---
permalink: roguelike/plans/base-lift
title: base-lift
type: plan
status: open
open_slices: 1
---

# Plan: base-lift
Summary: A `game-base` crate (layer 1) holds the base systems (body, space, words) over `game-core`, lifted one cut at a time, each written from what the compiler reports.
Crate: game-base (layer 1)
Read first: `docs/decisions/0046-game-crates-and-layers.md` (the tier decisions, amended 2026-12-23), `docs/briefs/system-hierarchy.md` (Tiers by what each system is), `docs/plans/core-lift.md` (Decisions: Method, The crate's shape; slice 7, the lift), `game/CLAUDE.md`.

## Goal

ADR 0046 now has tiers: kernel (`game-core`), base, primary, auxiliary. The base systems are what every feature is built from, and they still sit in `game`. This plan moves them into one crate, `game-base`, so that primary and auxiliary systems have a real layer to sit on. It is meant to move fast: one cut that sets the pattern, then a probe that writes the rest.

## Decisions

- [decision] **One crate for the whole tier: `game-base`.** It is split into body, space and words only when a cluster has zero edges to its siblings and the split pays (over budget, or its tests slow enough that narrowing them matters).
- [why] Nearly every system above uses both body and space, so a split rebuilds no less above it, and within a tier a split forbids the siblings from calling each other.
- [decision] **Dungeon is base for now.** It is tangled with phase (each names the other) and with space; it can be lifted to auxiliary later, once its generation is separable from its description.
- [decision] **The first cut is phase and dungeon,** with any of health, grammar, skill and tiles still in `game` that come free. Measured 2026-12-23 (`scripts/systems.py --uses`): phase and dungeon name nothing above base and name each other, and space sits under body and words.
- [decision] **Tests that need `testkit` or `with_map` stay in `game` in this plan.** A module's tests move with it only if they compile against `game-base` and `game-core` alone; sorting tests into levels is a later plan.
- [why] A system crate can never depend on `game`, so those tests cannot move down without being rewritten, and the rewrite is its own work.
- [decision] **`game` keeps every path.** It re-exports each moved module where it was (`pub use game_base::phase;`), as `base/` did at the core lift, so nothing outside the moved files changes a `use`.
- [decision] **Method as in `core-lift`:** the probe is the spec, a builder meeting an error the slice doesn't name commits what compiles and blocks with the compiler's output, and the main session amends the same slice, never mints a lettered one.

## Slices

### 1. Lift phase and dungeon into `game-base` — done (development)

Needs: none
Task: T153

Scout: `scripts/probe.sh core` (how the core probe stages a cut), `scripts/systems.py --uses` (what phase and dungeon name), `rg -n 'game-core' Cargo.toml game/Cargo.toml scripts/units.tsv`, `fd '^(phase|dungeon)(\.rs)?$' game/src`

Writes: `game-base/` (`Cargo.toml`, `clippy.toml` like core's, `src/lib.rs`, `CLAUDE.md`), `Cargo.toml`, `game/Cargo.toml`, the moved files and their `mod`/`pub use` lines in `game`, `scripts/units.tsv`, `docs/MAP.md`, `docs/plans/base-lift.md`

- Create `game-base` depending on `game-core` only, with a `testing` feature that enables `game-core/testing`, like `game`'s. Add its `units.tsv` row: layer 1, deps `game-core`, budget 20000. Add `game-base` to `game`'s deps.
- `git mv` phase and dungeon (`game/src/phase.rs`, `game/src/dungeon.rs` and their `game/src/base/` halves) into `game-base/src/`. Replace each with a `pub use game_base::…` where the module was.
- Fix what the compiler names:
  - a use of something above base is fixed as ADR 0046's tier decision orders: a misfiled item moves down, a reaction becomes a command or event;
  - a method that is a rule on a core type becomes a free function.
  
  Any other kind of error: commit what compiles and block with it.
- Take along any of health, grammar, skill and tiles still in `game` whose move compiles with no other change; leave the rest.
- Tests: move each moved file's test module only if it compiles against `game-base` alone; otherwise keep it in `game` (a `#[cfg(test)]` module beside the re-export).

Done when: `cargo test -p game-base` and `cargo test -p game` pass; `scripts/check.sh --changed` is green (`units` sees layer 1); `## Measured` lists what moved and every edge fixed; committed.

### 2. Probe the rest of base; write its slices — open (design)

Needs: 1
Task: T154

Scout: `scripts/systems.py --uses`, slice 1's `## Measured`, `docs/briefs/system-hierarchy.md` (Edges against the tiers)

Writes: `docs/plans/base-lift.md`

- For each remaining base module (damage, area, fov with light, surface, health, the ledger's facts, effect), stage its move as slice 1 did and record the compiler's errors in `## Measured`.
- Write one slice per cut, in order of fewest fixes, each edge with its resolution. Effect goes last; its four up-edges (hint, sleep, spell, technique) are reactions, and their events are the owner's to approve before its slice is dispatched.

Done when: slices 3 on are written from the measured errors; `scripts/plans.sh --lint` passes; committed.

## Measured

Slice 1:

- Moved: `phase` and `dungeon` (non-test halves, 554 and 961 lines) to `game-base/src/`. `game/src/base/{phase,dungeon}.rs` keep a `pub use game_base::…::*` and the test modules (they need `testkit`, `assembly::tests` and `start`, all in `game`).
- Edges fixed: none. Both compiled against `game-core` alone. Only visibility changed: `pub(crate)` became `pub` for what `game` calls (`install`, `palette`, `rule`, `current`, `leaned`, `turn`, `grown`, `attuning`, `on_dive`, `check`, `gather`, `candidates`, `check_floors_change`), and `Encounter::of` is behind `cfg(any(test, feature = "testing"))`.
- `health`, `grammar`, `skill`, `tiles` already live in `game-core`; nothing left to take along.
- `game-base` re-exports `game_core::*` and a `base` module, so moved files keep their `crate::` paths. It has no tests of its own yet.

## Out of scope

- Primary and auxiliary crates (their own plans, written once `game-base` exists).
- Sorting tests into the four levels and the `integration-tests` crate (a later plan).
- Lifting dungeon generation to auxiliary.
- Splitting `game-base` into body, space and words.

Exempt: a build-structure plan; no game system's behaviour or mechanism changes.

## Relations

- implements [[0046-game-crates-and-layers]]
- follows [[core-lift]]
