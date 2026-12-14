---
title: strata
permalink: roguelike/plans/strata
type: plan
status: open
open_slices: 3
---

# Plan: strata

Summary: Every number a dungeon's floors are made from (each group, each scatter, each fixture, each kind of terrain, the cave's openness, the arrival line) is a curve over depth, so the Caves change gradually on the way down: natural cave with rats and grass at the top, goblin-worked narrows in the middle, and at the bottom wide halls broken by chasms and still water where the beasts hold ground and the rock is laid out too regularly; a load check holds that every floor brings in or takes away something.

Read first: `docs/bible.md` (The place: "Deeper is stranger", "The Caves' deep is its own kind of strange", "The deep Caves are too regular"; Those below), `docs/gdd.md` (Par; Dives: "A dungeon"), `docs/plans/dungeon-identity.md` (slices 4 and 6), `docs/plans/encounters.md`, `docs/plans/longer-floors.md`, `docs/plans/terrain-look.md`, ADR 0004 (content is data), ADR 0005 (RNG streams), `game/src/dungeon.rs`, `game/src/dive.rs` (`build`), `game/src/zone.rs` (`generate_cave`).

## Goal

The owner, 2026-12-14: "The caves feel static while going down them. They get harder, but it feels like a clone of the first floor all the way down." Today depth only adds: a group joins at its `from` floor and multiplies by `per_floor`, nothing ever leaves (rats are on floor 9), and the ground (cave tuning, chasms, water, grass, rubble, boulders, lights, the arrival line) is the same on every floor. The GDD promises "deeper is newer" and the bible "deeper is stranger"; the data does "deeper is more".

The owner chose a gradual change over a stark one (2026-12-14), and the deep's strangeness as the Caves' own: the rock is too regular, which after floors of plainly natural cave reads as having a reason in the world (`docs/bible.md`, The place). After this plan:

- Every per-floor number in a dungeon's file can be a curve: a few `(floor, value)` points, straight between them. A kind enters, peaks and fades; terrain rises and falls.
- The Caves descend through three moods with no hard line between them: **natural** (floors 1–3: open chambers, grass, shallow water, rats, goblin scouts and packs), **goblin-worked** (4–6: narrower ways, rubble, more fires, war parties, shamans, rats gone, grass gone), **deep** (7–9: wide halls, chasms, deep water, goblins thinning, beasts holding ground, the phase's natives thickest, **figures** in the rock).
- A load check holds the gradualness: every floor of every phase brings in a kind or takes one away, so "a clone of the first floor" cannot come back by a tuning pass.

## Decisions

- [decision] **`Amount` is a per-floor number**: an untagged serde enum, `Flat(u32)` (a bare `4`, as today) or `Curve(Vec<(u32, u32)>)` (`[(1, 2), (5, 0)]`: points by floor, strictly increasing). `Amount::at(floor)` is 0 before the first point, the last value after the last, and between two points the straight line rounded to nearest with halves up, in integer arithmetic (`(a*(x1-f) + b*(f-x0)) * 2 + (x1-x0)) / (2*(x1-x0))`). `dungeon::check` rejects an empty curve and points out of order. In `game/src/dungeon.rs`.
- [why] One shape answers "enters", "peaks", "fades" and "grows" for every field, and a bare number keeps every untouched field reading as it does now. Integers keep it deterministic and exact.
- [decision] **`Amount` replaces `count`, `per_floor` and `from`** on `Encounter`, `Scatter` and `Fixture`: one field `count: Amount`. `grow` and the `from` and `per_floor` fields go. The migration writes each old entry as the exact curve it was: `count: c, per_floor: p, from: s` becomes `[(s, c), (L, c + p*(L - s))]` with `L` the dungeon's `floors` (or `count: c` when `p` is 0 and `s` is 1, `[(s, c)]` when only `s` is set), so every seeded world is unchanged by slice 1.
- [why] Two ways to say a number per floor is the batch-edit smell (memory: Fix the need for batch edits); the curve says everything the triple did.
- [decision] **Terrain, vaults and the cave's openness are `Amount`s too**: `chasms`, `water`, `grass`, `rubble`, `boulders`, `vaults`, and `CaveParams.wall_chance`, now in hundredths (`45` for `0.45`; `45.0 / 100.0` is the same `f64` as `0.45`, so worlds are unchanged). `Generator::generate` takes the floor. The Castle's `RoomsParams` stay flat (Out of scope).
- [decision] **The arrival line is a list by depth**: `arrival` is a string (every floor) or `[(1, "…"), (4, "…"), (7, "…")]`, each line from its floor down to the next. `telling`'s arrival facts (what dwells, what sleeps, what is new) still follow it unchanged, and they already say when a kind is new to the dive.
- [decision] **A figure** is a piece of the deep Caves laid out to a rule: a **round chamber** (a disc of floor, radius 4–7, cut into solid rock beside the cave and joined to it by a straight way), a **colonnade** (single-tile wall pillars on an even grid, every third tile, over an open stretch of floor at least 9×7), or a **straight way** (a passage of exact width 2 or 3 running dead straight 12–30 tiles between two parts of the cave). `figures: Amount` on `Dungeon`; a Cave-generator floor only. Dug in `dive::build` right after the stairs and before the chasms, so pools and rifts may break a figure (the deep is "broken by chasms and deep water"), and a floor with no figure draws nothing for them, so it is the floor it was.
- [why] The owner, 2026-12-14: too regular "would register as a game issue" alone, but after natural floors it reads as made for a reason. So a figure uses only the ordinary floor and wall tiles and their ordinary ground look: the shape is the sign, and it is never remarked on (bible: the wrong detail is never remarked on). A new tile or glyph would turn a wrongness into a feature.
- [decision] **Figures never break the floor**: the cave stays one 8-connected region (pillars are single tiles at spacing 3, so none can cut it; a round chamber is reached by its straight way), never within 4 tiles of the arrival or the stairs, never over a vault (vaults stamp after). A figure that cannot fit is skipped, drawing on, never retried forever (a bounded number of tries, as `rift` does).
- [decision] **The Caves' curves** (Stillness; `[Claude] draft`, tuned in slice 4). Each floor has an entry or exit, which the load check holds:

  | Entry | Curve | Enters | Leaves |
  | --- | --- | --- | --- |
  | Rat pack (Den, asleep) | `[(1, 2), (3, 1), (4, 1), (5, 0)]` | 1 | 5 |
  | Goblin scout | `[(1, 1), (7, 1), (8, 0)]` | 1 | 8 |
  | Goblin pack of 2 (asleep) | `[(1, 1), (5, 2), (7, 1), (8, 0)]` | 1 | 8 |
  | Goblin + archer (Edge) | `[(2, 1), (5, 2), (7, 1), (8, 0)]` | 2 | 8 |
  | Cave bear (Den) | `[(3, 1), (9, 2)]` | 3 | — |
  | Brute + goblin (asleep) | `[(4, 1), (6, 2), (8, 1), (9, 0)]` | 4 | 9 |
  | Goblin + shaman | `[(5, 1), (7, 1), (8, 0)]` | 5 | 8 |
  | Boar pair | `[(6, 1), (9, 2)]` | 6 | — |
  | Cave ape (Den, asleep) | `[(7, 1), (9, 1)]` | 7 | — |
  | Phase natives (each phase's) | `[(1, 1), (9, 3)]` | 1 | — |

  Terrain: `grass` `[(1, 8), (3, 4), (5, 0)]` (light gets in only near the top); `water` `[(1, 2), (9, 8)]`; `chasms` `[(1, 2), (6, 3), (8, 7)]` (none on the bottom, as now); `rubble` `[(1, 2), (5, 8), (8, 2)]` (goblin walls in the middle); `boulders` `[(1, 8), (9, 4)]`; `figures` `[(4, 0), (5, 1), (9, 5)]` (the first on floor 5, after four natural floors); `wall_chance` `[(1, 44), (5, 50), (8, 42)]` (open, narrower, open again). Fixtures: torches `[(1, 2), (5, 4), (8, 0)]`, campfire `[(1, 1), (5, 2), (7, 0)]`. The shaman's group stands at `Grass` today; with no grass from floor 5 it falls back to `Open` (as `Spot` already does), so it is written at `Open`.
- [why] Gradual, but something visibly new on every floor: a kind met for the first time surprises once (GDD, Par), and the last floor of a stretch already shows the next, so the way-landing's "bank or push on" is chosen knowing what is below. Goblins peak in the middle and thin out deep ("even goblins don't come this far"); beasts rise and hold the deep (bible: beasts hold ground); natives thicken toward the bottom (bible: a bottom is where the phase is thickest).
- [decision] **The arrival lines** (`[Claude]`, the owner's words to rule): floors 1–3 "Stone and standing water." (as now), 4–6 "Stacked stone and old smoke.", 7–9 "Wide halls. The water lies still." None names the regularity.
- [decision] **The load check: every floor changes.** `dungeon::check` holds, for each phase in `data/phases.ron` and each floor from 2 to `floors`, that the set of blueprints placed by encounters standing on that floor (`stands_on` and `count.at(floor) > 0`) differs from the floor above's. It runs on every dungeon, so the Castle's roster must meet it too when `dungeon-identity` slice 5 writes it. Slice 3 turns it on.
- [why] A tuning pass that flattens a curve would bring the owner's complaint back unseen; a tool catches it.
- [decision] **Words** (glossary): **figure** a piece of the deep Caves laid out to a rule (round chamber, colonnade, straight way); **curve** a per-floor number given as points by floor (`Amount::Curve`). Say "depth" for a floor's place, as now.

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, and is marked done here first.

### 1. Amounts over depth — done (development)

Needs: none
Task: T37
Scout: `scripts/item.sh --range Dungeon Encounter Scatter Fixture grow Generator CaveParams generate_cave build`, then `cargo rq show Caves Castle`, then `cargo rq show Caves Castle --fixtures`, then `rg -n 'per_floor|from:|on_floor|wall_chance' game/src bench front/src fixtures/data/dungeons data/dungeons`
Writes: `game/src/dungeon.rs`, `game/src/zone.rs`, `game/src/dive.rs`, `game/src/state/populate.rs`, `game/src/vault.rs`, `game/src/telling/facts.rs`, `data/dungeons/*.ron`, `fixtures/data/dungeons/*.ron`, tests' dungeons

- `Amount` (Decisions) with `at(floor)` and its checks in `dungeon.rs`; unit tests: `a_flat_amount_is_the_same_on_every_floor`, `a_curve_is_zero_before_its_first_point_and_its_last_after`, `a_curve_rounds_halves_up_between_points` (`[(1, 2), (3, 1)]` at floor 2 is 2), `a_curve_out_of_order_fails_the_check`.
- `count: Amount` on `Encounter`, `Scatter`, `Fixture`; remove `per_floor`, `from` and `grow`; each `on_floor` reads `count.at(floor)`. Terrain fields, `vaults` and `wall_chance` (hundredths) become `Amount`; `Generator::generate(seed, floor)`; `dive::build` reads each at its floor.
- `arrival`: a string or a list by depth (Decisions); `populate` takes the line for the floor.
- Migrate `data/dungeons/` and `fixtures/data/dungeons/` to the exact curves (Decisions); no number moves.
- No new floor test: the existing seeded-floor tests passing with no expected value changed are the proof that the migration is exact.

Done when: every existing test passes with no expected value changed, `cargo balance` shows no number moved (no `bench/report.*` change), `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. Figures — done (design)

Needs: 1
Task: T38
Scout: `scripts/item.sh --range build rift pool glade fall boulders keep_largest_region place_stairs_down`, then `cargo rq show Caves`, then `rg -n 'fn ' game/src/surface.rs`
Writes: `game/src/figure.rs` (new), `game/src/dive.rs`, `game/src/dungeon.rs`, `game/src/lib.rs`, `data/dungeons/Caves.ron`, `scripts/shots.sh`'s list and a shot reference, `docs/glossary.md`

- `figures: Amount` on `Dungeon` (default 0); `figure::dig(map, stream, n, arrival, stairs)` lays `n` figures of the three kinds (Decisions), each by a bounded number of tries, called in `dive::build` after the stairs and before `rift`. Kinds chosen by the map stream with equal weight.
- Tests: `a_floor_with_figures_is_one_region` (property over seeds: 8-connected, arrival and stairs reachable), `no_figure_lies_near_the_arrival_or_the_stairs`, `a_floor_with_no_figure_is_the_floor_it_was` (same map as with the field absent), `figures_come_from_the_seed`.
- Set the Caves' `figures` curve (Decisions) so a shot can show it; add a shot of a deep Caves floor (`--update` its reference), cropped to a figure.
- This slice is `design` because whether a figure reads as made for a reason and not as a generator bug is judged by eye on the shot: if it reads as a bug, change its proportions (a colonnade's spacing, a chamber's roundness) before handing back, and say what was tried.

Done when: the four tests pass, the deep-floor shot is committed and named in the hand-back, `scripts/shots.sh --check` and `scripts/check.sh --changed` are green, the slice is marked done and committed.

### 3. The Caves descend — open (development)

Needs: 1, 2
Task: T39
Scout: `cargo rq show Caves`, then `cargo rq refs Rat GoblinScout GoblinShaman CaveBear Boar CaveApe`, then `scripts/item.sh --range check game/src/dungeon.rs`
Writes: `data/dungeons/Caves.ron`, `game/src/dungeon.rs`, `docs/gdd.md`, `bench/report.*`

Waits on `dungeon-identity` slice 4 (T31): the cave bear, the boar and the cave ape as a rolled kind must exist.

- Write the Caves' curves, terrain, fixtures and arrival lines from Decisions (the table replaces every Stillness and all-phase encounter; the Embers' war party and shamans keep their phase entries as curves; each phase's natives take the natives' curve; bottoms unchanged).
- Turn on the load check (Decisions); test `every_floor_of_the_caves_changes_its_kinds` (the check over `testkit::data()`'s Caves) and `a_dungeon_whose_floors_repeat_fails_the_check` (two floors with the same kinds).
- If the Castle fails the check, give its existing entries the smallest curves that pass and say so in the hand-back; its roster is `dungeon-identity`'s.
- GDD "A dungeon" **Now:** line: the Caves change with depth (curves; figures from floor 5).
- Run `cargo balance`; commit `bench/report.*`; report which numbers moved.

Done when: the two tests pass, `cargo balance` ran and its report is committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 4. Tuned by depth — open (development)

Needs: 3
Task: T40
Scout: `cargo rq show Caves`, then `rg -n 'Off target' bench/report.md`, then `rg -n 'floor|survival' bench/targets.ron`
Writes: `data/dungeons/Caves.ron`, the beasts' blueprints, `bench/report.*`, `docs/plans/strata.md`

This slice takes the Caves half of `dungeon-identity` slice 6.

- Tune the Caves' curves (never removing an entry or exit floor the check needs) and the beasts' numbers until the careful bot is on `bench/targets.ron`'s floor and survival targets and no beast is any build's top killer by more than twice the next.
- Record the tuned curves as a `[decision]` line here.

Done when: the targets hold in `bench/report.md`, `scripts/check.sh --changed` is green, the slice is marked done and committed.

## Out of scope

- The Castle's descent (its own strangeness, its own curves): after `dungeon-identity` slice 5 gives it a roster, a `strata` follow-up or a Castle plan. Its `RoomsParams` stay flat here.
- The phase's own ground spreading toward the bottom (ash, ice, mud): `terrain-reactions`.
- Figures outside the Caves, and any reason for them; the bible keeps the reason unsaid.
- Finds and materials changing with depth (finds already lean by floor through `data/finds.ron`).
- Sounds or ambience by depth.

## Connections

**Reads**
- encounters: `Encounter.count` (an `Amount`) and `Spot` decide which groups stand on a floor and where; `stands_on` with `count.at(floor)` feeds the every-floor check.
- dives: `dive::build` reads every terrain `Amount`, `wall_chance` and `figures` at the floor it builds.
- phases: each phase's natives and phase-only entries follow their curves; the check runs per phase in `data/phases.ron`.
- vaults: `vaults` is an `Amount` read by `vault::stamp_floor`'s caller; vaults stamp after figures, so a figure never lies under one.

**Read by**
- telling: the arrival line's `Dwellers` and new-kind facts read the roster each floor places, so a kind entering is told on arrival.
- encounters: `Spot::Grass` and `Spot::Den` candidates change as the grass and wall curves change the ground.
- combat: chasms and deep water rising with depth make a shove a kill more often deep down (`fights-2`'s rules, unchanged).

## Relations

- part_of [[Plans]]
- builds_on [[bible]]
- builds_on [[gdd]]
- builds_on [[dungeon-identity]]
- builds_on [[encounters]]
- builds_on [[longer-floors]]
- builds_on [[terrain-look]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[0005-rng-streams]]
- relates_to [[depth]]
- relates_to [[vaults]]
- relates_to [[telling]]
