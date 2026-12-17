---
title: strata
permalink: roguelike/plans/strata
type: plan
status: done
open_slices: 0
---

# Plan: strata

Summary: Every number a dungeon's floors are made from (each group, each scatter, each fixture, each kind of terrain, the cave's openness, the arrival line) is a curve over depth, so the Caves change gradually on the way down: natural cave with rats and grass at the top, goblin-worked narrows in the middle, and at the bottom wide halls broken by chasms and still water where the beasts hold ground and the rock is laid out too regularly; a load check holds that every floor brings in or takes away something. Revised after the owner's play: the middle is a warren of tunnels and barricades, figures frame a pool, a beast or the stairs, the deep is mirrored (a rule a player can read), and the arrival line is told from the ground in view.

Read first: `docs/bible.md` (The place: "Deeper is stranger", "The Caves' deep is its own kind of strange", "The deep Caves are too regular"; Those below), `docs/gdd.md` (Par; Dives: "A dungeon"), `docs/plans/dungeon-identity.md` (slices 4 and 6), `docs/plans/encounters.md`, `docs/plans/longer-floors.md`, `docs/plans/terrain-look.md`, ADR 0004 (content is data), ADR 0005 (RNG streams), `game/src/dungeon.rs`, `game/src/dive.rs` (`build`), `game/src/zone.rs` (`generate_cave`).

## Goal

The owner, 2026-12-14: "The caves feel static while going down them. They get harder, but it feels like a clone of the first floor all the way down." Today depth only adds: a group joins at its `from` floor and multiplies by `per_floor`, nothing ever leaves (rats are on floor 9), and the ground (cave tuning, chasms, water, grass, rubble, boulders, lights, the arrival line) is the same on every floor. The GDD promises "deeper is newer" and the bible "deeper is stranger"; the data does "deeper is more".

The owner chose a gradual change over a stark one (2026-12-14), and the deep's strangeness as the Caves' own: the rock is too regular, which after floors of plainly natural cave reads as having a reason in the world (`docs/bible.md`, The place). After this plan:

- Every per-floor number in a dungeon's file can be a curve: a few `(floor, value)` points, straight between them. A kind enters, peaks and fades; terrain rises and falls.
- The Caves descend through three moods with no hard line between them: **natural** (floors 1–3: open chambers, grass, shallow water, rats, goblin scouts and packs), **goblin-worked** (4–6: narrower ways, rubble, more fires, war parties, shamans, rats gone, grass gone), **deep** (7–9: wide halls, chasms, deep water, goblins thinning, beasts holding ground, the phase's natives thickest, **figures** in the rock).
- A load check holds the gradualness: every floor of every phase brings in a kind or takes one away, so "a clone of the first floor" cannot come back by a tuning pass.

The owner's play after slice 3 (2026-12-14, a hedge mage in the Stillness, floors 1–9): the change is there but hard to notice unless you know to look for it, except for the pillars on the last two floors. The goblin floors felt like the floors above, only *smaller*, not *narrower* (a higher `wall_chance` shrinks the largest cave region; it does not narrow its ways). Figures read at first as accidental geometry, later as missing content ("hallways lead nowhere in particular, so why are they there?"), and on a floor that is otherwise still plainly cave the pillars mean nothing. The arrival lines are good words but describe things the floor does not show. Slice 4 waits on a revision answering this.

The revision (2026-12-14), from that play: the changes were numbers and the player sees shapes, so each mood gets a shape of its own and a cue seen on arrival. The goblin-worked floors become a **warren** (chambers joined by winding tunnels, barricades of stacked rubble at their mouths, torches along them): narrower, not smaller. Figures stop being decals and **frame something** (a way leads to a chamber or the stairs, pillars hold up a hall, a chamber holds a pool or a den). The deep takes a **readable rule** (the owner, 2026-12-14: readable over felt, "a good contrast to the irregular caves above"): the floor is **mirrored**, faintly on floor 7 and exactly on the bottom, so a player who has read it knows the half they have not seen. And the arrival line is told from what the arrival shows, so it never names what is not there.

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
  | Cave bear (Den) | `[(3, 1), (9, 2)]` (tuned in slice 4 to `[(4, 1), (9, 2)]`) | 3 | — |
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
- [decision] **The warren** (slice 5): `CaveParams.warren: Amount` (default 0) is how many cave regions besides the largest are kept, largest first, each at least `WARREN_MIN` (40) tiles, and joined into one: each kept region, in order of size, is joined to the nearest already-joined one by a **tunnel**, a walk from the nearest pair of their floor tiles that steps toward its goal two times in three and sideways one in three (map stream), cut 1 wide, 2 wide where the walk turns. With `warren` 0 nothing changes and nothing is drawn, so floors 1–3 are the floors they were. A high `wall_chance` with a `warren` gives many small chambers and long tunnels where today it gives one small cave.
- [decision] **Barricades**: `barricades: Amount` on `Dungeon`: that many tunnel mouths (a tunnel's first tile beside a kept region) get a line of `Rubble` across the tunnel there, stacked stone a goblin piled. Rubble is walked at double cost, so a barricade slows and does not block. `Spot::Mouth`: floor inside a chamber within 2 tiles of a tunnel mouth, so a goblin group stands behind its barricade. Torches (`Spot::Wall`) are unchanged; their curve rises in the warren.
- [decision] **Figures frame something** (slice 6), replacing the three free kinds: a **hall** is a round chamber (as now) with one of a ring of eight single pillars two in from its rim (its four straight and four diagonal points; a pillar every third tile round the ring was tried and read as scatter), a round pool of `DeepWater` at its centre (radius a third of the hall's), or neither, by the map stream; an **approach** is a straight way (as now), laid only from the cave to a hall's mouth or to the stairs down, never alone. From floor 7 (`approach_stairs: u32` on `Dungeon`, the first floor it holds; 0 never) the stairs down stand at the far end of an approach when one fits: a blind way cut from the farthest floor that has room straight into rock, the stairs in a niche at its end, the old stairs tile floor again. A hall's tiles are kept on the floor (`GameState.halls`), since the map alone cannot tell a hall from a cave. The free colonnade and the free way are removed. `Spot::Hall`: floor inside a hall; the cave bear and the cave ape take `at: Hall` (falling back to `Den` as `Spot` already falls back), so a hall holds a beast's ground.
- [why] The owner: ways that "lead nowhere in particular" read as missing content. A figure that holds a pool, a beast or the stairs is about something, though its reason is never given.
- [decision] **The mirrored deep** (slice 7): `CaveParams.mirror: Amount` in hundredths (default 0). In `cave_attempt`, after the random fill and before smoothing, each tile of the right half takes its mirror image's (left-right) value with this chance in hundredths, drawn from the map stream; at 100 the floor is an exact mirror, and smoothing, region keeping and the warren run as before. Then figures are laid in mirrored pairs when `mirror` is 100 (a figure's twin is laid if its mirror image fits, else neither). The arrival and the stairs are placed as now; the Caves' curve `[(6, 0), (7, 90), (9, 100)]` (`[Claude] draft`; slice 7 raised floor 7 from 55: smoothing washed a 55 mirror out, so the floor-7 shot showed none). A mirrored pair's halls each keep to their own half and keep clear of the arrival and the stairs and of their mirror images, so on an exact mirror a twin fits wherever its hall does; chasms and pools, laid after, may break either. With `mirror` 0 the stream is not drawn from, so floors 1–6 are as they were.
- [why] Readable over felt (the owner): a player who sees that one side answers the other can use it, to guess where the unexplored half's ways and stairs lie. Mirror symmetry is one rule a glance can learn, and the most unlike the organic floors above.
- [decision] **The deep's walls draw even**: `walls` becomes a list by depth as `arrival` is (`Rock` or `[(1, Rock), (7, Even)]`), and `Walls::Even` draws the cave's `#` at one shade with no variation. The rock looks as ordered as it is laid out; no new glyph, so the wrong detail stays unremarked.
- [decision] **The arrival is told from the ground** (slice 8): `Fact::Ground { what: String, band: Band }` for the ground the player sees on arriving (the first sight after `dive::enter`): `water`, `chasm`, `grass`, `barricade` (rubble in a line of 3 or more), `fire` (a lit fixture in view), `tunnel` (the arrival's tile has at most 2 open neighbours in a row of 4 tiles); bands as `Dwellers`. Its fragments are data (`data/telling/traces/` gains a ground entry per `what`, three fragments each, `[Claude]`, worded from the owner's approved lines: "Stone and standing water.", "Stacked stone and old smoke.", "Wide halls. The water lies still."). The Caves' `arrival` list is removed (an empty `arrival` is allowed); the Castle keeps its line. Nothing names the mirror or the figures. As built: the ground's traces live in `traces/_.ron` (a `what` field on a `Ground` trace; only `_.ron` words the ground), and `traces::tell_ground` tells the heaviest two in view (`facts::GROUND` weighs them: barricade, fire, chasm, water, tunnel, grass) as sentences of their own before the families' telling, which the visitor's arrival angles tell unchanged (`Key::FAMILIES`).
- [why] The owner: the lines are good but "don't reflect reality as it is in the floor". A line built from what is in view cannot say what is not there.
- [decision] **Tuned curves** (slice 4, Caves): the goblin pack `[(3,1),(5,2),(7,1),(8,0)]`, the scout `[(2,1),(7,1),(8,0)]`, the archer pair `[(3,1),(5,2),(7,1),(8,0)]`, the rat pack `[(1,1),(2,0),(3,1),(4,1),(5,0)]`, the cave bear `[(4,1),(9,2)]`. Each floor still changes its kinds (the load check holds). Beasts' own numbers untouched: no beast leads any build's deaths in `bench/report.md`; goblins do.
- [decision] **Words** (glossary): **warren** a cave floor of chambers joined by tunnels (`CaveParams.warren`); **barricade** a line of rubble across a tunnel's mouth; **figure** now a hall or an approach; **mirrored** a floor whose right half answers its left; **curve** a per-floor number given as points by floor (`Amount::Curve`). Say "depth" for a floor's place, as now.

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

### 3. The Caves descend — done (development)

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

### 4. Tuned by depth — done (development)

Needs: 5, 6, 7, 8
Task: T40
Scout: `cargo rq show Caves`, then `rg -n 'Off target' bench/report.md`, then `rg -n 'floor|survival' bench/targets.ron`
Writes: `data/dungeons/Caves.ron`, the beasts' blueprints, `bench/report.*`, `docs/plans/strata.md`

This slice takes the Caves half of `dungeon-identity` slice 6.

- Tune the Caves' curves (never removing an entry or exit floor the check needs) and the beasts' numbers until the careful bot is on `bench/targets.ron`'s floor and survival targets and no beast is any build's top killer by more than twice the next.
- Record the tuned curves as a `[decision]` line here.

Done when: the targets hold in `bench/report.md`, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 5. The warren — done (development)

Needs: 3
Task: T45
Scout: `scripts/item.sh --range CaveParams generate_cave cave_attempt smooth keep_largest_region region floor_candidates`, then `scripts/item.sh --range Spot build fall`, then `cargo rq show Caves`, then `rg -n 'wall_chance' game/src data/dungeons fixtures/data/dungeons`
Writes: `game/src/zone.rs`, `game/src/dungeon.rs`, `game/src/dive.rs`, `data/dungeons/Caves.ron`, a shot reference, `docs/glossary.md`

- `CaveParams.warren`, the kept regions and their tunnels (Decisions) in `zone.rs`: `keep_largest_region` becomes `keep_regions(map, rng, warren)`; at `warren` 0 it is today's and draws nothing.
- `barricades: Amount` on `Dungeon` and its rubble lines, laid in `dive::build` after `fall`; `Spot::Mouth`.
- Tests: `a_warren_is_one_region` (property over seeds and `warren` 1–6: 8-connected, arrival and stairs reachable), `a_cave_with_no_warren_is_the_cave_it_was` (same map as with the field absent), `a_barricade_lies_across_a_tunnel_and_can_be_walked`, `a_mouth_is_inside_a_chamber_beside_a_tunnel`.
- Caves: `wall_chance` `[(1, 44), (4, 52), (6, 52), (7, 44)]`, `warren` `[(3, 0), (4, 3), (5, 6), (6, 6), (7, 0)]`, `barricades` `[(3, 0), (4, 2), (6, 3), (7, 0)]`, rubble's free patches `[(1, 2), (4, 2), (7, 2)]`, torches `[(1, 2), (5, 6), (7, 0)]`; the goblin-and-archer group `at: Mouth` (all `[Claude] draft`).
- Add a shot of a floor-5 Caves floor, cropped to a tunnel and its barricade; `--update` it.

Done when: the four tests pass, the shot is committed, `scripts/shots.sh --check` and `scripts/check.sh --changed` are green, the slice is marked done and committed.

### 6. Figures frame something — done (design)

Needs: 5
Task: T46
Scout: `scripts/item.sh --range dig chamber colonnade way band game/src/figure.rs`, then `scripts/item.sh --range build place_stairs_down Spot`, then `cargo rq show Caves CaveBear CaveApe`
Writes: `game/src/figure.rs`, `game/src/dive.rs`, `game/src/dungeon.rs`, `data/dungeons/Caves.ron`, the deep-floor shot reference, `docs/glossary.md`

- Halls and approaches (Decisions) replace the three free kinds in `figure::dig`; `approach_stairs` and the stairs at an approach's end; `Spot::Hall`; the bear and the ape `at: Hall`.
- Tests: `a_floor_with_figures_is_one_region` and `no_figure_lies_near_the_arrival_or_the_stairs` kept; `every_approach_ends_at_a_hall_or_the_stairs`, `a_hall_pool_leaves_a_ring_of_floor_round_it`, `from_approach_stairs_the_stairs_stand_at_an_approachs_end_when_one_fits`.
- `design` because it is judged by eye: redraw the deep-floor shot; a hall must read as a place made for what is in it, never as a decal. Say in the hand-back what was tried.

Done when: the five tests pass, the shot is committed and named in the hand-back, `scripts/shots.sh --check` and `scripts/check.sh --changed` are green, the slice is marked done and committed.

### 7. The mirrored deep — done (design)

Needs: 6
Task: T47
Scout: `scripts/item.sh --range cave_attempt CaveParams dig Walls look of_place`, then `cargo rq show Caves Castle`, then `rg -n 'walls' game/src/camp.rs game/src/vault.rs`
Writes: `game/src/zone.rs`, `game/src/figure.rs`, `game/src/surface.rs`, `game/src/dungeon.rs`, `data/dungeons/Caves.ron`, two shot references

- `CaveParams.mirror` (Decisions) in `cave_attempt`; figures in mirrored pairs at 100; `walls` by depth and `Walls::Even`.
- Tests: `at_mirror_100_a_cave_is_its_own_mirror_image` (before figures, every tile equals its mirror's), `at_mirror_0_a_cave_is_the_cave_it_was`, `at_mirror_100_every_figure_has_its_twin`, `even_walls_draw_one_shade`.
- Shots of floors 7 and 9, whole (the symmetry is the point), so the owner can judge whether floor 7's partial mirror is noticed and floor 9's read. `design` for that judgement: if floor 7 shows nothing, raise its point and say so.

Done when: the four tests pass, both shots are committed and named in the hand-back, `scripts/shots.sh --check` and `scripts/check.sh --changed` are green, the slice is marked done and committed.

### 8. The ground told on arrival — done (design)

Needs: 5
Task: T48
Scout: `scripts/item.sh --range of_arrival arrival Fact Key announce_arrival`, then `rg -n 'Dwellers' game/src/telling data/telling`, then `cargo rq show Caves Castle`
Writes: `game/src/telling/facts.rs`, `game/src/telling/words.rs` (its checks), `game/src/state/populate.rs`, `game/src/dungeon.rs`, `data/telling/traces/` and its fragments, `data/dungeons/Caves.ron`, `docs/telling/samples.md` if it is generated

- `Fact::Ground` and its key (Decisions), computed in `of_arrival` from the tiles in the player's sight; the ground's fragments, three per `what`, in the owner's approved voice.
- An empty `arrival` allowed; the Caves' list removed.
- Tests: `an_arrival_tells_no_ground_it_does_not_see` (a floor with no water in view never words water), `an_arrival_beside_a_barricade_tells_stacked_stone`, and `telling`'s existing checks (no fact outside its facts, no digit) over the new facts.
- `design` because it is wording: in the hand-back, quote ten arrival lines from floors 1–9 of one seed.

Done when: the tests pass, ten lines are quoted in the hand-back, `scripts/check.sh --changed` is green, the slice is marked done and committed.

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
