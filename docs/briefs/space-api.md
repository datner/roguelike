---
title: space-api
type: note
permalink: roguelike/briefs/space-api
---

# The space API: terrain, who stands where, what the player knows

A design brief, not a plan and not a rule: a proposal of mine (Claude, 2026-12-25) from a design
session with the owner, for a later session to weigh and, if the owner takes it up, turn into a
plan. The ADRs and invariants win over it. **Nothing here was compiled or run.** Two things are
measured and flagged below; the rest is design. Evidence from other games is in
[[spatial-state-in-games]], [[spatial-index-sync]] and [[derived-tile-caches]].

**Turned into a plan:** `docs/plans/board.md` (2026-12-25). Where this brief and the plan differ, the
plan wins; the corrections are below, under After the design session.

## The question

What should the API for "the map, what stands on it and what the player knows of it" be, so that
`Stands`, `Here`, `Ground`, `Memory` and the `Position` component are views over a few sources of
truth and not parallel copies? The owner's frame: **what is needed defines the API; what is
available defines the implementation; the work is the most flexible and fastest meeting between
them.** Qud is an analogue, not a technical guide.

## What is there now (2026-12-25)

- `Board` (`game-core/src/base/board.rs`; `Ground` until the rename after this brief): `terrain`,
  `memory`, `vaults`, `halls`, `explore_slivers`, replaced whole by `Board::enter` on a floor change.
  The place type is named `Board` (the owner's pick); `Space` below is the brief's old placeholder.
- `Stands` (`base/stands.rs`): `by_tile` and `by_entity` hash tables over the `Position` component,
  private and never iterated (ADR 0005's second exception), rebuilt on load, written only by the
  `position-owner` rule's owners (ADR 0043). It sits on `GameState`, not in `Ground`.
- `Here` (`base/state/here.rs`): a tile and what stands on it, built over `&GameState`.
- `Fate` (commit `bef52e8f`) is out of this brief's scope.

## What is needed (the API's contract)

Each line is a question the game asks now. Counts are from the scan below.

- Terrain of a tile; off the map is none.
- What stands on a tile (17 single-tile scans; ring of one: 5).
- What stands within a radius of a tile or an entity (6 scans, with different radii; one by walk
  distance); what stands on a set of tiles (2 scans).
- Where one entity is; none for a carried or stowed thing (19 joins only read `Position` to get a
  tile).
- Every positioned entity, in `SpawnSeq` order, never hecs order (20 whole-floor scans).
- What the player sees now and remembers (11 scans start from "visible" and narrow).
- Enter a new place: replace the old whole, keep the travellers, and say what was left behind.
- Writes only through a command's applier (ADR 0002, 0037, 0047).
- Same seed and inputs give the same state; a save round-trips (ADR 0003, 0005, 0006, 0008).

## The API I would write

Callers see one handle and no storage. Names are a proposal; `Space` is a placeholder (the glossary
reserves "floor" for one generated map of a dungeon, and camp is also a place).

Reads, over `&Space`:

```
terrain(tile)        -> Option<Tile>
things_at(tile)      -> iterator of Entity      // order unspecified, never relied on
within(tile, r)      -> iterator of Entity      // Chebyshev; ring order nearest first
on(tiles)            -> iterator of Entity
tile_of(entity)      -> Option<Tile>
blocked(tile)        -> bool                    // movement, from the flag word
placed::<Q>()        -> (Entity, Tile, Q item)  // SpawnSeq order, the only enumerator
known(tile)          -> Unseen | Seen | Remembered(Appearance)
sees(tile)           -> bool                    // visible, in line, lit
regions_at(tile)     -> vault or hall ids
here(tile)           -> Here
```

Writes, applier-only through `Resolve`: `place(entity, tile)`, `lift(entity)`,
`set_terrain(tile, Tile)`, `note(tile, Observation)`, and
`enter(built, travellers) -> Departed`.

Guarantees the API states:

- `things_at` and `tile_of` cannot disagree: there is no second way to ask or to write.
- `enter` is atomic. Nothing of the old place is readable afterwards, and `Departed` is the list of
  what it held that is not travelling, so the despawn list is the API's answer and not a world scan.
- The only enumerator of positioned entities is `placed`, ordered by `SpawnSeq`. Everything hashed is
  private and never iterated (ADR 0005, the `Stands` exception).
- A read that needs every entity says so by calling `placed`; a read about a place never scans.

## The meeting: what each read is best served by

From what is available (hecs queries, `Grid<T>`, ordered maps, hashed lookup that is never
iterated, RON saves with entity indices):

| Read | Access | Implementation |
|---|---|---|
| `terrain`, `blocked` | hot, dense, by tile; FOV and pathing read it | dense `Grid<Tile>` and a flag grid (below) |
| `things_at`, `tile_of` | sparse, both directions | the existing `Stands` shape: private hash tables and a `Vec` per tile |
| `within`, `on` | tile lookups over a ring or a set | `things_at` per tile, ring walk nearest first |
| `placed::<Q>()` | a hecs query joined with `tile_of` | the ordered side is the hecs `select` (`SpawnSeq`); the join is one lookup per entity |
| `known` | per tile, dense, small | dense grids; only what was experienced is saved |
| `sees` | per tile, recomputed every player turn | dense grids, never saved, rebuilt (see below) |
| `regions_at` | rare | the existing list of footprints, a tile lookup built on demand |

Decisions the evidence supports (in this repo's terms, not the owner's):

1. **Location stays the truth and the index stays derived.** NetHack rebuilds its object grid from
   each object's own `ox, oy`; Cataclysm rebuilds `monsters_by_location` from `monsters_list`;
   Factorio re-inserts and does not trust the saved index. The entity carries its position; the
   hashed table is the view. This keeps the `position-owner` rule meaningful. (My earlier lean to
   drop `Position` and keep the index as the only truth is the minority position in the sources and
   I withdraw it.)
2. **One writer updates both sides in one function** (`place`/`lift`), as the Rust Roguelike
   Tutorial's fix and DCSS's `set_position` after a grid swap do. This repo's `position-owner` rule
   already says so.
3. **Add a per-tile flag word** (`blocks movement`, `blocks light`, `occupied`), derived in the
   pass that indexes and never set by a caller. Brogue's `monsterAtLoc` and RogueBasin read the flag
   before the entity lookup; `Here::blocker()` and `can_enter()` today look up entities and test
   `BlocksMovement` each time. The flag is a view like the index.
4. **Name what is saved.** Brogue's `PERMANENT_TILE_FLAGS` is a named subset. Here: `terrain`, the
   vault and hall regions, `seen`, `remembered_items` and the explore state are truth; `visible`,
   `los` and `lit` are recomputed by `UpdateFov` every player turn and are views. They are saved
   today (`Memory`). A new field should not be saved by default.
5. **A derived grid is rebuilt from its inputs and is never patched.** Cataclysm keys a cache by a
   `visibility_inputs` struct and a generation; Cogmind stamps cells with an FOV id so nothing needs
   clearing. Either would let `sees` carry its own freshness.
6. **An invariant check, behind a debug flag.** DFHack's `fix/item-occupancy` states "a tile has
   items exactly when it has `occupancy.item`". The same check over `Stands` and `Position` (every
   positioned entity is in `by_entity` at its own tile and in that tile's `Vec`; nothing else is)
   would catch drift in a test and in the bench.

## Measured: what asks what

Method: the 82 non-test `select`s over `Position` in `game`, `game-base`, `game-core`, `front` and
`bench` were extracted with 4 lines of context, and two cheap agents classified each from its context.
**I did not verify the individual calls**; one scan was left out (81 classified). Counts are to be
trusted to a few either way.

| Class | n | Meaning |
|---|---|---|
| T | 31 | a tile or an area: 17 single tile, 5 ring of one, 6 radius, 2 tile set, 1 walk distance |
| F | 20 | needs every positioned entity: floor change, populate, light, render, "all creatures" |
| J | 19 | selects by another part (`Item`, `Light`, `Hazard`, `Made`) and reads `Position` only for the tile; some do not use it at all (`legacy.rs:255`, `explore.rs:164`) |
| O | 11 | starts from what is visible or remembered and narrows |

Also counted by text: 121 single-entity `Position` reads, 165 `stands[..]` or `.at(..)` uses and 5
`tile_of` calls outside tests. The 165 means most tile questions already go through `Here`; the 82
scans are what has not moved yet.

What follows from it:

- About 22 of the 31 T scans are the single-tile and ring-of-one cases `Here` already answers. The
  rest need `within(tile, r)` and `on(tiles)`; the walk-distance one (`ai/morale.rs:59`) needs its
  own answer or stays a scan.
- The 19 J scans need only `tile_of`; they are the case for `Position` not being a query filter.
- The 11 O scans want `sees(tile)`. Whether to iterate visible tiles and ask `things_at`, or to
  select and filter on `sees(tile_of(e))`, depends on how many tiles are visible against how many
  entities exist. **Not measured.**
- Only the 20 F scans need to enumerate, so `placed` is the one ordered enumerator.

## Open questions

- Name for the place (`Space`, or another; "floor" is the glossary's, "level" is for skills).
- Does `stands` belong inside the place? It is per-place in effect (a floor change leaves only the
  travellers) but tracks entities, and `enter` replaces it only because the despawn empties it.
  With `Departed` as the API's answer, it would belong there.
- Does the flag word pay? It needs the bench: how often `can_enter`, `blocker` and pathing run, and
  what an entity lookup costs against one flag read. **Not measured.**
- Is `visible`/`los`/`lit` worth dropping from the save? It shrinks it and removes a stale-save
  case, and it bumps the save version. The load code checks their sizes against the map, which is a
  check that exists because they are separate arrays.
- Do vaults and halls want a per-tile region tag? I have not read `Placed` and do not know if a vault
  is more than its footprint.
- Walls and doors as tile terrain or as edges (Red Blob Games' note): out of scope unless the
  owner raises it.

## What this does not decide

- `Fate`, `Run` and the rest of `GameState`'s grouping (see the earlier talk): out of scope until
  this is solved, at the owner's request.
- The `Position` component's removal is not proposed. If the J scans show `Position` is never a
  filter, a later session can decide it with this table.

## Possible slices, in an order I would try

1. **Measure.** Classify the 81 scans by hand for the contested ones; bench `can_enter` and
   `blocker` against a flag read; count visible tiles against entities per turn.
2. **The invariant check** over `Stands` and `Position`, in a test and the bench. Cheapest, and it
   says whether drift exists today.
3. **`within` and `on` on `Here`**, then move the T scans to them. Mechanical, ast-grep for the
   single-tile and ring cases.
4. **`tile_of` for the J scans.** Mechanical.
5. **The flag word**, only if slice 1 says it pays.
6. **Move `stands` into the place; `enter` returns `Departed`.** Replaces the `left_behind` scan in
   `dive.rs`.
7. **Split `Memory` into saved and recomputed.** Bumps the save version.

## After the design session (2026-12-25)

Checked against the code with the owner; each changes the proposal above.

- The place is `Board` (renamed from `Ground`, `62b5eac2`); its tiles are `Terrain` (`60db86f6`).
- A tile's things are listed in arrival order and rebuilt in `SpawnSeq` order on load, so
  `Here::creature()` can differ after a load: the order becomes `SpawnSeq`, a promise.
- The flag word is dropped: blocking depends on `BlocksMovement` and `Dead`, which change without a
  move, so a flag would be a parallel copy.
- `placed::<Q>()` and the `tile_of` migration are dropped: `select` is already `SpawnSeq`-ordered and
  joins `Position` cheaper than a lookup.
- `Departed` is dropped: the despawn order decides hecs id reuse, so it needs `SpawnSeq` order, which
  the hashed index cannot give; the `select` in `dive::enter` stays.
- `known(tile)` and `note(tile, ..)` are dropped: `seen` and `remembered_items` are independent, and
  `UpdateFov` writes the whole view at once. Named sight questions are `sight-reads`'.
- `regions_at` is dropped: vault footprints are read only during generation.
- Rule: a question about the place takes the board, a question about tiles takes the terrain;
  generation keeps `&Terrain`.

## Relations

- relates_to [[board]]

- relates_to [[spatial-state-in-games]]
- relates_to [[spatial-index-sync]]
- relates_to [[derived-tile-caches]]
- relates_to [[state-split]]
- relates_to [[game-split]]
- relates_to [[0047-part-access-and-mutation]]
