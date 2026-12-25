---
title: state-split
permalink: roguelike/plans/state-split
type: plan
status: done
open_slices: 0
---

# Plan: state-split

Summary: `GameState` stops being one flat bag of 30 fields: the player's memory, what the lineage keeps, and the turn's bookkeeping each become one named struct, with the save file unchanged.

Read first: `game/src/state/mod.rs` (the struct and `with_map`), `game/src/save.rs` (`to_ron`/`from_ron` pair every field), `game/src/fov.rs`, `game/src/state/render.rs`, `game/src/legacy.rs` (`Record`), `game/CLAUDE.md` (`state.rs`, `save.rs` rules).

## Goal

`GameState` mixes four kinds of data that change for different reasons: the simulation (world, map, rngs, queue, clocks), the player's memory of the world (`visible`, `seen`, `remembered_items`), what the lineage keeps (`hints`, `brought_home`, `met_guardians`, `known_relics`, `first_dive_fixed`), and per-turn bookkeeping (`turn`, `reaping`, `set_off`). A change to one kind today means reading all 30 fields to know which are alike.

After this plan each kind is one field with a name, the save file keeps its exact shape (each sub-struct's fields written where they were), and `with_map`'s constructor is short enough to read. No behaviour changes, so every slice is proven by the existing tests.

## Decisions

- [decision] **The player's memory is `memory: Memory`, holding `visible`, `seen` and `remembered_items`.**
- [why] They are the three grids written only by view updates and read only for drawing and perception; grouped, the rule that they move together is visible in the type.
- [decision] **What the lineage keeps is `kept: Kept`, holding `hints`, `brought_home`, `met_guardians`, `known_relics` and `first_dive_fixed`.**
- [why] Every one of them is carried into `legacy::Record` at the end of a life and seeded back from past records at the start; one field says "this is the lineage's, not the simulation's".
- [decision] **The save format does not change.** `save.rs` writes and reads each sub-struct's fields under the same keys, in the same order, so no `SAVE_VERSION` bump.
- [why] ADR 0008: the version is bumped for a format change; this is a Rust-side grouping the serialised form never sees.
- [decision] **`with_map` builds from a named constructor plus the fields it is given**, not a 60-line literal.
- [why] Every field it sets today is either `Default`-able or one of its five arguments; the literal hides that.

## Slices

### 1. The player's memory into `Memory` — done (development)

Needs: none

Sites: 165 references across the workspace (`state.visible`, `state.seen`, `state.remembered_items`): `game/src/fov.rs`, `game/src/explore.rs`, `game/src/state/render.rs`, `game/src/aim.rs`, `game/src/ai/sight.rs`, `game/src/light.rs`, `game/src/dive.rs`, `game/src/save.rs`, `game/src/properties.rs`, `front/src/` and `gui/src/` where a frontend reads them, and every test that sets them.

- Add `pub struct Memory { pub visible: Grid<bool>, pub seen: Grid<bool>, pub remembered_items: Grid<Option<Appearance>> }` in `game/src/state/mod.rs`, with a `Memory::unseen(map)` constructor.
- Replace the three fields with `pub memory: Memory`, and rewrite every reference as `state.memory.visible` and so on. Beware the same field names on other types (`fov::Sight.visible` is built from it, `Layers`): rewrite only accesses on a `GameState`.
- In `save.rs`, write and read the three under their old keys from `state.memory`.

Done when: `cargo test -q -p game`, `cargo test -q -p front` and `cargo test -q -p gui` pass with the same counts, a save round-trips, and `scripts/check.sh --changed` is green.

### 2. The lineage's cargo into `Kept` — done (development)

Needs: none

Sites: 63 references to `hints`, `brought_home`, `met_guardians`, `known_relics`, `first_dive_fixed`: `game/src/hint.rs`, `game/src/legacy.rs`, `game/src/dive.rs`, `game/src/camp.rs`, `game/src/state/mod.rs`, `game/src/save.rs`, and their tests.

- Add `pub(crate) struct Kept` in `game/src/state/mod.rs` with those five fields and a `Kept::default()`.
- Replace them with `kept: Kept`, rewrite the accesses, and keep the save keys as they are in `save.rs`.

Done when: the three test suites pass with the same counts and `scripts/check.sh --changed` is green.

### 3. `with_map` reads as a constructor — done (mechanical)

Needs: 1, 2

Sites: `game/src/state/mod.rs` `with_map`.

- Add `fn empty(seed: u64, map: Terrain, rngs: Rngs, blueprints: Blueprints, place: crate::dive::Place, first_phase: String) -> Self`, holding every default the literal spells out now (`memory: Memory::unseen(&map)`, `kept: Kept::default()`, empty queues, `player: Entity::DANGLING`).
- `with_map` becomes: `let mut state = Self::empty(...); state.log.push(format!("Seed: {seed}")); state.player = state.spawn_player(origin, player_at)?; state.give(state.player, crate::telling::Ledger::default()); state.stock_quivers()?; crate::fov::update(&mut state); Ok(state)`.

Done when: `scripts/check.sh --changed` is green and `with_map`'s body is under 15 lines.

## Out of scope

- The turn bookkeeping (`turn`, `reaping`, `set_off`): it is already three documented fields the bracket owns.
- Changing the save format, or any field's meaning.
- Splitting `GameState` further (a `Sim` / `View` pair): the three groups above are the ones that change together.
- `light.rs`, `front`'s `Session` fields: separate types.

## Connections

Exempt: an internal regrouping of `GameState`; no game system's behaviour or mechanism changes, and the save format is unchanged.

## Relations

- part_of [[Plans]]
