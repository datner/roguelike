---
title: board
permalink: roguelike/plans/board
type: plan
status: open
open_slices: 4
---

# Plan: board

Summary: The board answers who stands where in one order that survives a save, a drift check proves its index agrees with `Position`, area questions go through `Here` instead of a scan of every positioned entity, the index lives on the board it describes, and what the player sees now is rebuilt instead of saved.

Read first: `docs/briefs/space-api.md` (the question, the measured scans, and its "After the design session" corrections), `game-core/src/base/board.rs`, `game-core/src/base/stands.rs`, `game-core/src/base/state/here.rs`, `game/src/dive.rs` (`enter`), ADR 0005 (the `Stands` exception), ADR 0043 (`position-owner`).
Crate: game-core (layer 0)

## Goal

The board (`board::Board`, glossary) is the map a floor or the camp is laid on. What stands on it is kept twice: each entity's `Position`, and the `Stands` index over it, which sits on `GameState` beside the board rather than in it. The index lists a tile's things in arrival order, and a load rebuilds it in `SpawnSeq` order, so a loaded game can answer `Here::creature()` differently from the game that was saved. About 31 systems still ask "who is near this tile" by scanning every positioned entity, and the board saves `visible`, `los` and `lit`, which `UpdateFov` recomputes every player turn.

After this plan a tile's things come in `SpawnSeq` order, before and after a load; a debug check fails any test the moment the index and `Position` disagree; area questions are `Here`'s; `Stands` is the board's; and the save holds only what the player experienced.

## Decisions

- [decision] **`Position` stays the truth and `Stands` stays a derived index**, written only by the `position-owner` rule's owners and rebuilt on load.
- [why] Every game in the brief's sources (NetHack, Cataclysm, Factorio) keeps the location on the thing and rebuilds the index; the `position-owner` rule (ADR 0043) already makes one writer update both.
- [decision] **A tile's things are in `SpawnSeq` order**, kept so on every `put`, not "in no order anything may depend on".
- [why] `Here::creature()` returns the first match, and arrival order is not what a load rebuilds; a sorted list of 0 to 3 entries costs nothing and makes the order a promise (invariant 3, ADR 0005).
- [decision] **No per-tile flag word.** `Here::blocker()` keeps asking the tile's things.
- [why] Whether a tile blocks depends on `BlocksMovement` and `Dead`, which change without a move; a flag would need every writer of those parts to keep it, the parallel copy this plan removes. Measure first if `blocker` ever shows in a profile.
- [decision] **No `placed::<Q>()` enumerator and no `tile_of` migration.** The 20 whole-floor scans and the 19 that select by another part and read `Position` stay `select`s.
- [why] `Reads::select` already iterates in `SpawnSeq` order, and joining `&Position` in the query is cheaper than a lookup per entity.
- [decision] **`Board::enter` returns nothing; the despawn of what is left behind stays `dive::enter`'s `select`.**
- [why] The despawn order decides which entity ids hecs reuses, so it must be `SpawnSeq` order, and the index is hashed and never iterated (ADR 0005). The `select` already gives that order, once per floor change.
- [decision] **What the player sees now (`visible`, `los`, `lit`) is not saved**; the load path rebuilds it with `fov::update`. `seen` and `remembered_items` stay saved. `Memory` keeps its shape.
- [why] They are recomputed every player turn, so a saved copy is only a way to be stale. Splitting `Memory` into named types, and the named sight questions, are `sight-reads`' (roadmap): this plan does not design them.
- [decision] **A vault needs no per-tile tag.** `Placed.footprint` is read only while a floor is built and populated, as one set of tiles to keep clear; nothing asks which vault a tile is in during play.
- [decision] **A question about the place takes the place; a question about tiles takes the terrain.** "Where are the stairs", "where can a group stand" are the board's; "is this tile open", its glyph, field of view, carving a grid are the terrain's. Generation asks before a board exists, so it keeps `&Terrain`.

## Slices

### 1. One order and a drift check — done (development)

Needs: none
Task: T162
Scout: `scripts/item.sh --range Stands Here::things Here::creature`; `rust_lsp_references` on `Stands::put` and `Stands::leave` (callers in `resolve.rs`, `state/mod.rs`, `state/mutation.rs`, `game/src/assembly/movement.rs`)
Writes: `game-core/src/base/stands.rs`, `game-core/src/base/state/here.rs`, `game-core/src/base/state/mutation.rs`, `game-core/src/base/resolve.rs`, `game-core/src/base/state/mod.rs`, `game-core/src/base/turn.rs`, `game/src/assembly/movement.rs`, `game/src/assembly/tests/stands.rs`, `game/src/assembly/tests/save.rs`

- If any entity can get a `Position` without a `SpawnSeq`, stop and block. Why: `Reads::select` joins `SpawnSeq`, so such an entity is already missing from the index after a load.
- Keep each tile's list in `SpawnSeq` order on `put`; `stands[tile]` and `Here::things()` return it in that order. How the index holds the seq is yours.
- Change `Here::things()`'s doc to promise `SpawnSeq` order.
- Add `Stands::agrees(&self, reads) -> Result<(), String>`: every entity `select`ed with a `Position` is in `by_entity` at that tile and in that tile's list, and the index holds no more entities than that. Never iterate the hashed tables.
- Call it under `debug_assertions` where a player turn's bracket ends, panicking with its message. Why: every game test then catches drift where it starts.
- Test: an older entity stepping onto a tile after a newer one is listed first; a save round-trip keeps every tile's order.

Done when: the tests pass, the whole test suite runs with the drift check on, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. Area questions through `Here` — open (development)

Needs: 1
Task: T163
Scout: `ast-grep --lang rust -p 'select::<$Q>()' game game-base game-core front bench` filtered to queries naming `Position`; `scripts/item.sh --range Here::ring`; `scripts/item.sh fov::within area::within`
Writes: `game-core/src/base/state/here.rs`, `game/src/assembly/tests/stands.rs`, and each file whose scan moves (from the Scout query; the brief's table counts about 31)

- Read `fov::within` and `area::within` first. If one already yields the tiles within `r` of a tile, nearest first, build on it rather than adding a third circle.
- Add `Here::around(r) -> impl Iterator<Item = Here>`: rings `0..=r`, nearest first, each in `ring`'s order.
- Move each scan that asks about one tile, a ring or a radius around a tile to `state.here(at)` with `things()`, `ring` or `around`. A scan over a set of tiles becomes a `flat_map` over `here(t).things()`.
- Leave a scan that needs every positioned entity, selects by another part, starts from what is visible, or measures walk distance (`ai/morale.rs`). Why: those are slices 3 and 4's or `sight-reads`' questions, not area questions.
- If a moved scan changes a result order that a test pins, check the old order was arbitrary before updating the test; if it was meaningful, keep that order explicitly.

Done when: no scan asking about one tile, a ring or a radius remains, the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. The index lives on the board — open (development)

Needs: 1
Task: T164
Scout: `rust_lsp_references` on `GameState::stands`; `scripts/item.sh --range Board Board::enter`; `scripts/item.sh --range from_ron game-core/src/base/save.rs`
Writes: `game-core/src/base/board.rs`, `game-core/src/base/state/mod.rs`, `game-core/src/base/state/here.rs`, `game-core/src/base/state/mutation.rs`, `game-core/src/base/resolve.rs`, `game-core/src/base/save.rs`, `game/src/assembly/movement.rs`

- Move `stands` from `GameState` into `Board`, `#[serde(skip)]`, rebuilt on load as now.
- `Board::enter` starts the new board with an empty index. Why: `dive::enter` has despawned everything but the travellers before it, and places the travellers after it.
- Keep `dive::enter`'s despawn `select` as it is (Decisions).

Done when: `GameState` has no `stands` field, the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 4. What the player sees now is rebuilt, not saved — done (development)

Needs: none
Task: T165
Scout: `scripts/item.sh --range Memory game-core/src/base/state/mod.rs`; `scripts/item.sh fov::update fov::keep`; `rust_lsp_references` on `save::from_ron` (callers in `front/src/saves.rs`, `front/src/session/notice.rs`, `game/src/base/origin.rs`)
Writes: `game-core/src/base/state/mod.rs`, `game-core/src/base/save.rs`, `game/src/lib.rs` or the module that exports `game::save`, `game/src/assembly/tests/save.rs`

- Mark `Memory`'s `visible`, `los` and `lit` `#[serde(skip)]`; drop their size checks on load; bump `SAVE_VERSION`.
- Rebuild them on load with `fov::update`, in the lowest crate that can call it, so every caller of `game::save::from_ron` gets a rebuilt view. If load has no seam there, stop and block. Why: `game-core` cannot call `game-base`.
- Test that a loaded state's `visible`, `los` and `lit` equal the saved state's. If they differ, stop and block: something the view reads is not saved.

Done when: the save holds no `visible`, `los` or `lit`, the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 5. Place questions on the board — open (design)

Needs: 3
Task: T166
Scout: `rust_lsp_references` on `map::Terrain` (about 140), kept to callers that run during play, not generation; `scripts/item.sh tiles_of stairs_of floor_candidates`
Writes: `game-core/src/base/board.rs`, and each live-play caller that moves

- Sort the `&Terrain` parameters of code that runs during play into tile questions and place questions (Decisions).
- For the place questions that more than one system asks (the stairs, open spots away from given tiles, the unexplored edge), add one `Board` method each and move their callers to it. Leave a question one caller asks where it is.
- Leave generation (`dungeon`, `vault`, `figure`, `zone`, `dive`'s floor building) on `&Terrain`.

Done when: each place question asked by two or more live-play systems is one `Board` method, the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

## Out of scope

- The flag word, `placed::<Q>()`, a `Departed` list, per-tile region tags (Decisions).
- Named sight questions (`sees`, `in_line`, the tall-grass rule) and splitting `Memory` into types: `sight-reads`.
- The area verb and what it catches: `area-sweep`, which uses slice 2's `Here::around`.
- Removing the `Position` component.
- How the camp's terrain is grown (`camp-growth`): it reaches the board as a `Floor` through `Board::enter`, which this plan does not change.

## Connections

Exempt: an internal restructure of the board and its reads; no game system's mechanism changes. The one visible effect, a tile's things in `SpawnSeq` order, fixes a load disagreeing with the game that was saved.

## Relations

- part_of [[Plans]]
- relates_to [[space-api]]
- relates_to [[state-split]]
