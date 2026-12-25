---
title: longer-floors
permalink: roguelike/plans/longer-floors
type: plan
status: done
open_slices: 0
---

# Plan: longer-floors

Summary: A floor holds more to do rather than more to walk: a dungeon's data sets its floor's size and how far apart its groups stand, a way-landing's stairs up stand beside its stairs down across the floor, new vaults give floors more set pieces, and the Caves and Castle are retuned until a cleared floor takes 150–300 keypresses with no more walking between stops than today.

Read first: `docs/gdd.md` ("Pacing", "Dives", "Health and rest", "Creatures and encounters"), `docs/roadmap.md` (0.1, plan 3), ADR 0004 (content is data), ADR 0005 (streams), ADR 0009 (zones), `docs/plans/depth.md` (Decisions: the way back), `docs/plans/encounters.md` (Decisions), `docs/plans/vaults.md` (Decisions), `docs/plans/floor-bot.md` (Decisions: two counts of actions), `docs/plans/bot-bracket.md` (Decisions: the owner's floors, Calibration), `bench/targets.ron`, `game/src/dive.rs`, `game/src/zone.rs`, `game/src/rooms.rs`, `game/src/state.rs` (`populate`, `place`), `game/src/balance/floors.rs`.

## Goal

Floors are short and free. The bench's floor bot runs 30–130 keypresses a floor against the 150–300 target, and dies on floors 1–2 to goblins (naive builds reach floor 3 in 0–25% of runs against 60–90%). The owner's 44 recorded floors (`floors.csv`, 2026-12-05) say the other half: 33 cost no health, a non-landing floor takes 25–310 keypresses (about 90 typical), and every landing floor took 1–4, because the stairs up are where you arrive, so every dive banked at the first way-landing without paying for it.

This plan makes a floor richer, not longer to cross (the owner's words: "making floors longer or larger does not mean more tedious to traverse, it means floors provide a richer experience"). Room comes from a per-dungeon floor size, groups stand apart so fights come one at a time instead of as a pile-up, a landing is a whole floor whose far side holds both the way home and the way down, and more vaults give a floor more set pieces. A new measure, **walk** (steps per stop), keeps it honest: the tuning may add things to do, never distance between them. With `bottoms`, it makes the first way-landing a choice: the floor is paid either way, and at its far side you bank or push on.

## Decisions

- [decision] **Richer, not longer to cross.** A floor grows only as far as what is on it needs; the bench's walk (explore and travel steps a stop, over cleared floors) may not rise above `bench/targets.ron`'s `walk`, set in slice 1 to the largest value any build shows today.
- [why] The owner's rule; keypresses count an explore run as one, so a bigger empty floor would pass the keypress target while being duller to play.
- [decision] **A floor's keypresses are judged on cleared floors**, those left by stairs (`FloorRun.died_to` is `None`); the floor a run dies on is left out of the keypress spread and the walk.
- [why] Bots that die on floor 1 pull the spread down today (the duelist's 34) and say nothing about how long a floor is.
- [decision] **A floor's size is its generator's**: `CaveParams` and `RoomsParams` gain `width` and `height`, defaulting to `ZONE_WIDTH` × `ZONE_HEIGHT` (160×60). ADR 0009 gains the line; the constants stay as the defaults.
- [why] The owner's choice (2026-12-05): room for more groups without pile-ups. On the generator because the generator lays the tiles; with no key in the data every layout is as it was.
- [decision] **Groups stand apart.** `Dungeon.spacing` (default 0): a group's anchor is at least `spacing` tiles (Chebyshev, as things move) from every creature already on the floor, vault creatures included. A group with no such anchor is not placed, as a group with no anchor at all is not today.
- [why] Today groups are kept only 12 tiles from the player and not from each other, so two goblin packs can stand in one room; the bots' early deaths are mostly goblins. Spacing 0 draws exactly as before, so the engine lands without moving a seed.
- [decision] **A way-landing's stairs up stand beside its stairs down, at the far side.** `place_stairs_up` (no RNG): among the tiles reachable from the arrival (`region`), outside every vault footprint, within 2–4 tiles (Chebyshev) of the stairs down, the last in BFS order from the arrival (the farthest walk); with none, the farthest reachable tile other than the stairs down; with none, the arrival. On the bottom, which has no stairs down, the farthest reachable tile outside every vault. Supersedes `depth`'s "the way back is where you arrive".
- [why] The owner's choice (2026-12-05): the landing floor is paid either way, and banking or pushing on is one choice made in one place, after it. Dives always start at floor 1 today, so nothing arrives at a landing expecting stairs; the unbuilt "a dive may start at any way-landing" rule (GDD, Dives) arrives at the far side's stairs when it is built.
- [decision] **The side panel's way back** reads "here, on the stairs up" when standing on them, "this floor, by the stairs down" on a landing elsewhere, and "this floor, across it" on the bottom; other floors keep "floor N".
- [decision] **Not by more health.** The tuning slice moves only dungeon data (size, spacing, encounter `count`, `per_floor`, `from`, `asleep`, `at`, scatter counts, vault rolls) and adds vaults; never a creature's or player's health or damage, the rest budget, or code numbers.
- [why] The roadmap's line; combat balance is `fair-builds`', and floor 1 is made survivable by fewer pile-ups and a gentler first floor, floors below by what is on them.
- [decision] **A gradient by depth**: floor 1 is the gentlest (fewer, smaller or sleeping groups) and the count of groups and vault rolls grows below it through `per_floor` and `from`; the tuning slice sets the numbers.
- [why] The naive bots die on floors 1–2; the owner's floors 4 and below cost nothing. The same dungeon must teach a new player and cost an experienced one.
- [decision] **New vaults: four**, written in slice 5: two with no `dungeons` key (any dungeon), one for the Caves, one for the Castle; each a choice in the GDD's sense (safety or greed, a guarded thing, a way round), from existing creatures, things, tiles and finds. Their words are `[Claude]` drafts.
- [why] Three rolled vaults exist, all Caves-only; more rolls a floor with three to draw from would repeat. The Castle's own creatures and terrain are `dungeon-identity`'s; these use what exists.
- [decision] **The Caves, tuned (slice 6):** `spacing: 8`; the goblin pack 1 group (was 2); the archer group gains `per_floor: 1`; scatter `(count: 8)` (was 5); `vaults: 1` and the size unchanged. Tried and dropped: spacing 10 (the duelist's walk 217 steps a stop, over the 208 target), `vaults: 2` (walk 258), a scout or den from floor 2 (walk 310+).
- [decision] **The Castle, tuned (slice 6):** `spacing: 8`, `vaults: 2`; the pack 1 group with `per_floor: 1`, single goblins 2 groups with `per_floor: 1`, scouts 2; scatter `(count: 8, per_floor: 1)` (was 4). Tried and dropped: a 200×70 floor with 90 attempts (the competent wanderer's keypresses 450); `per_floor` on the archer, shaman and brute and spacing 10 (the new test finds no room on floors 7–9, and the archer on floor 1 is pinned by `a_placed_archer_has_arrows`). The bench stays under its keypress target: the best data reached is 6–125, and survival is no better than before; it goes to `fair-builds`.
- [decision] **The bench is the slice's measure; the owner's next play is the plan's.** After slice 6, the owner plays at least two dives of two origins; the plan holds when their `floors.csv` shows a non-landing floor's median keypresses inside 150–300 and most floors from the first landing down costing health. If not, a further tuning slice is written from those numbers.
- [why] The bots are not calibrated (`bot-bracket` slice 7 waits on the owner's runs); the same play feeds that calibration.

## Slices

### 1. Walk and cleared floors on the bench — done (development)

Needs: none
Task: T8

Sites: `game/src/balance/floors.rs` (`FloorRun`, the bot's explore and travel branch, where a run of explore steps is counted as one keypress), `bench/src/floors.rs` (`FloorSummary` and the spread at `reached`, the Off target lines), the struct that loads `bench/targets.ron` (in `bench/src/`), `bench/targets.ron`, `docs/glossary.md`.

- Add to `FloorRun`: `/// Steps taken inside explore and travel runs (docs/plans/longer-floors.md, walk).` `pub walked: u32`, and `/// Explore and travel runs begun: each one a stop when it ends.` `pub stops: u32`. Count them where the bot's run steps are taken and where a run begins (the same place that counts the run as one keypress).
- In `bench/src/floors.rs`, build `FloorSummary`'s keypress spread from cleared floors only (`died_to.is_none()`), and add `walk: f64` = summed `walked` ÷ summed `stops` over the cleared floors of every run (0 with no stops). Write `walk` into `report.json`'s floor rows beside `keypresses`.
- Judge the keypress target in Off target on the cleared-floor spread.
- Add `walk: f64` to `bench/targets.ron` with the comment `// Most explore and travel steps a stop on a cleared floor, over every dive and build (docs/plans/longer-floors.md): floors grow richer, not longer to cross.` and to its loader; add the Off target line `"{build} in {dive}: walk {walk:.1} steps a stop (at most {cap})"` when a dive-build's walk is above it.
- Run `cargo balance`; set `walk` to the largest dive-build walk in the run, rounded up to a whole step, rerun, and commit `bench/report.*` and `targets.ron` with it.
- Add the glossary entry `- [term] **walk** — explore and travel steps a stop, over a build's cleared floors (the bench's floor rows); a floor may grow richer, never longer to cross (\`longer-floors\`).`
- Test, in `bench/src/floors.rs`'s tests (its `floor(keypresses, fights)` helper): a summary over one cleared floor (walked 30, stops 3, keypresses 100) and one death floor (died_to `Some("goblin")`, keypresses 5) has keypresses median 100 and walk 10.0.

Done when: the test passes, `bench/report.md` carries walk with no walk line in Off target, the report says which builds' keypresses moved now that death floors are left out, and `scripts/check.sh --changed` is green.

### 2. A floor's size in its generator — done

Needs: none

Sites: `game/src/zone.rs`: `CaveParams` (struct, offset≈56), `CaveParams::check`, `generate_cave` (the `wanted` line), `cave_attempt` (the `Grid::new` and the two loop bounds), test literals `test_cave` (≈264) and the two `CaveParams { .. }` literals in its tests (≈334, ≈347); `game/src/rooms.rs`: `RoomsParams` (≈14), `RoomsParams::check` (the `max_size + 2 > ZONE_HEIGHT` line), `generate_rooms` (the `Grid::new`, the two `random_range` bounds and `let (cx, cy)`), test literals at ≈208, ≈228, ≈288; `docs/decisions/0009-zones-and-camera.md` (`## Decision`). No `CaveParams` or `RoomsParams` literal exists outside these files.

- In `zone.rs`, after `CAVE_ATTEMPTS` or the zone constants: `pub(crate) fn zone_width() -> i32 { ZONE_WIDTH }` and `pub(crate) fn zone_height() -> i32 { ZONE_HEIGHT }`, each with `/// Serde's default for a generator's size (ADR 0009).`
- Add to both `CaveParams` and `RoomsParams`, after their last field:
  ```rust
  /// The floor's size in tiles (docs/plans/longer-floors.md); a zone's when absent (ADR 0009).
  #[serde(default = "crate::zone::zone_width")]
  pub width: i32,
  #[serde(default = "crate::zone::zone_height")]
  pub height: i32,
  ```
- In both `check`s, first: `if self.width < 20 || self.height < 10 { return Err("width must be at least 20 and height at least 10"); }`. In `RoomsParams::check`, replace `self.max_size + 2 > ZONE_HEIGHT` with `self.max_size + 2 > self.height.min(self.width)`.
- Replace every `ZONE_WIDTH` with `params.width` and `ZONE_HEIGHT` with `params.height` in `generate_cave`, `cave_attempt` and `generate_rooms`. Drop the imports that become unused; keep the constants and their `lib.rs` re-export.
- In each test literal, add `width: ZONE_WIDTH, height: ZONE_HEIGHT` (import from `crate::zone` in `rooms.rs`'s tests if needed). Leave `data/dungeons/` alone: every layout must stay as it was.
- Add under ADR 0009's `## Decision`, after the zones line: `- [decision] **A floor's size is its generator's** (2026-12-05, docs/plans/longer-floors.md): \`CaveParams\` and \`RoomsParams\` carry \`width\` and \`height\`, defaulting to \`ZONE_WIDTH\` × \`ZONE_HEIGHT\`, so a dungeon's data sizes its floors and a dungeon that names none is laid out as before.`

Tests, every name starting `generator_size_`:
- in `zone.rs`: `generator_size_cave_follows_its_params`: `generate_cave(7, &CaveParams { width: 90, height: 40, ..test_cave() }).0` is 90×40 with wall on all four borders; `generator_size_defaults_to_a_zone`: `ron::from_str::<CaveParams>("(wall_chance: 0.45, iterations: 5, wall_birth: 5, wall_survival: 4, min_floor_fraction: 0.35)")` has `width == ZONE_WIDTH` and `height == ZONE_HEIGHT`; `generator_size_too_small_is_refused`: `CaveParams { width: 10, ..test_cave() }.check()` is `Err`.
- in `rooms.rs`: `generator_size_rooms_follow_their_params`: `generate_rooms(7, &RoomsParams { width: 70, height: 30, ..<the ≈208 literal's values> }).0` is 70×30.

Done when: `cargo test -p game generator_size 2>&1 | tail -4` shows `4 passed; 0 failed`, `cargo test -p game same_seed 2>&1 | tail -3` (the existing generation tests) passes, and `scripts/check.sh --changed` prints nothing and exits 0.

### 3. Groups stand apart — done

Needs: none

Sites: `game/src/dungeon.rs`: `Dungeon` (field, after `vaults`), the `test_dungeon` literal (≈593, the only `Dungeon` literal listing every field); `game/src/state.rs`: `GameState::populate` (the `self.place(encounter, from)?` call, ≈705), `GameState::place` (≈798–864), new `GameState::creature_tiles` (after `occupied`, ≈866); `game/src/dungeon.rs` test `a_group_anchors_on_its_spot_when_the_floor_has_one` (its `state.place(&encounter, (1, 1))` call, ≈1282).

- `Dungeon` gains, after `vaults`: `/// How far apart groups stand: a group's anchor is at least this many tiles from every creature already on the floor (docs/plans/longer-floors.md). 0 keeps none.` `#[serde(default)] pub spacing: i32`. `test_dungeon` sets `spacing: 0`.
- Add `fn creature_tiles(&self) -> Vec<(i32, i32)>`: the `Position` of every entity with `Position` and `Health`, the player excepted.
- `place` gains a last parameter `spacing: i32`. At its top, after `occupied`:
  ```rust
  // Groups keep apart (docs/plans/longer-floors.md); none kept at 0, which draws as before.
  let others = if spacing > 0 { self.creature_tiles() } else { Vec::new() };
  let apart = |(x, y): (i32, i32)| {
      others.iter().all(|&(ox, oy)| (x - ox).abs().max((y - oy).abs()) >= spacing)
  };
  ```
  Add `&& apart((x, y))` to the `spot` filter. Replace the `choose_spawn_position(..)` call in the `Open` branch with
  ```rust
  {
      let open: Vec<(i32, i32)> = crate::map::floor_candidates(&self.map, &occupied)
          .into_iter()
          .filter(|&(x, y)| {
              (x - from.0).abs().max((y - from.1).abs()) >= CREATURE_MIN_DISTANCE && apart((x, y))
          })
          .collect();
      (!open.is_empty()).then(|| open[self.rngs.spawn.random_range(0..open.len())])
  }
  ```
  Why: the same candidates and the one draw `choose_spawn_position` makes, so spacing 0 moves no seed. Drop `choose_spawn_position` from `state.rs`'s imports only if no other use is left (the item scatter at ≈905 uses it).
- `populate` passes `dungeon.spacing`; the test at ≈1282 passes `0`.
- Update the `place` doc comment: the anchor is also at least `spacing` from every creature already placed.

Tests, in `dungeon.rs`'s tests beside the one at ≈1271, every name starting `group_spacing_`:
- `group_spacing_keeps_anchors_apart`: `bare_state_seeded(0)` with `map::tests::room()`; place `Encounter::of(&[("Goblin", 1)], 1)` four times with spacing 8 from (1, 1), each returning `true`; every pair of `goblin_tiles(&state)` is at least 8 apart (Chebyshev).
- `group_spacing_stops_when_there_is_no_room`: the same room, spacing 40: the first `place` returns `true`, the second `false`, and `goblin_tiles` has 1.
- `group_spacing_zero_draws_as_before`: for seeds 0..5, a clone of `state.rngs.spawn` drawn with `crate::map::choose_spawn_position(&state.map, &[(1, 1)], (1, 1), CREATURE_MIN_DISTANCE, &mut rng)` names the tile where `state.place(&encounter, (1, 1), 0)` puts the one goblin (a fresh `bare_state_seeded(seed)` and room each time; if `occupied()` lists more than the player's tile in that state, pass what it lists).

Done when: `cargo test -p game group_spacing 2>&1 | tail -4` shows `3 passed; 0 failed`, and `scripts/check.sh --changed` prints nothing and exits 0.

### 4. The way back across the landing — done (development)

Needs: none
Task: T11

Sites: `game/src/zone.rs` (new `place_stairs_up` after `place_stairs_down`); `game/src/dive.rs:build` (the `if found.is_landing(floor)` block after `near`); tests that take the stairs up where they arrive: `game/src/dive.rs` (5 `Ascend`s, `the descend` test asserting `StairsUp` at arrival ≈995, `only_landings_have_a_way_back_and_the_bottom_no_way_down` ≈1247), `game/src/time.rs` (2), `game/src/camp.rs` (1), `game/src/state.rs` `the_player_starts_on_the_stairs_up_nearest_the_centre` (≈1900), `front/src/session/tests.rs` (1); `front/src/text.rs` (the `Way back` text ≈598 and its tests ≈1286, ≈1298); `game/src/dungeon.rs` (`landing_every`'s doc: "stairs up to camp where you arrive"); `docs/gdd.md` (Dives: the way-landings rule); the shots.

- Add `pub(crate) fn place_stairs_up(map: &mut Terrain, arrival: (i32, i32), down: Option<(i32, i32)>, keep_off: &[(i32, i32)]) -> (i32, i32)` as in Decisions (way back): `region` from the arrival over a fresh `seen` grid, minus `keep_off`; with `down`, the last tile in that order within Chebyshev 2..=4 of it, else the last tile that is not `down`; with no `down`, the last tile; with no tile at all, the arrival. Set it to `Tile::StairsUp` and return it. No RNG.
- In `build`, replace `map.set(arrival.0, arrival.1, Tile::StairsUp)` with `place_stairs_up(&mut map, arrival, stairs, &footprints)`, `footprints` every tile of every `vaults[i].footprint`. Keep it after `near` is computed, and keep `near` computed before it, so nothing placed on `near` changes.
- Where a test ascends right after arriving, move the player onto the floor's `StairsUp` first. Add one helper for it (`testkit`: `pub(crate) fn to_stairs_up(state: &mut GameState)`, relocating the player to the first `StairsUp` tile in row-major order) rather than a copy in each test; the front's test uses `game::testing` if `testkit` is not reachable from it (add the helper there instead, then).
- Rewrite the arrival assertions: on a landing the map holds one `StairsUp`, it is not the arrival unless the floor is too small, and on a floor with stairs down it is within 4 of them; the bottom's is the farthest reachable tile. Add `stairs_up_stand_beside_the_stairs_down` (zone.rs: a 12×3 corridor, arrival (1, 1), stairs down at (10, 1): stairs up at (8, 1)), `stairs_up_on_the_bottom_are_farthest` (same corridor, no `down`: (10, 1)), `stairs_up_keep_off_a_vault` (with `keep_off` holding (8, 1): (7, 1)), and `stairs_up_fall_back_to_the_arrival` (a lone floor tile).
- `front/src/text.rs`: the way back as in Decisions (way back text); `PlaceView` or `Underfoot` already says whether the player stands on stairs up (`underfoot(..).stairs_up`); pass what `text` needs without adding a rule to `front`. Update its two tests and add one for "this floor, by the stairs down".
- Fix `landing_every`'s doc comment, and in the GDD's way-landings rule add: "A landing's way back stands beside its way down, across the floor from where you arrive: the floor is paid either way, and the choice is made at its far side."
- Run `scripts/shots.sh --check`; commit the `--update`d references of the shots that moved (fixture floors that are landings move their stairs).

Done when: the four new tests pass, every existing test passes, the shots are current, and `scripts/check.sh --changed` is green.

### 5. Four more vaults — done

Needs: none
Task: T12

Sites: `data/vaults/` (new files), `docs/glossary.md` only if a new word arrives.

- Read `docs/plans/vaults.md` (Decisions) and the three rolled vaults (`Cache.ron`, `TakeOrLeave.ron`, `WarCamp.ron`) for the format and the kind of choice a vault offers.
- Write four vaults as in Decisions (new vaults): two with no `dungeons` key, one `dungeons: ["Caves"]`, one `dungeons: ["Castle"]`. Each offers a choice: a thing worth having held behind a cost, a risk, or a way round (a sleeping group across the only way in, a find on an island in deep water, a cache behind rubble watched by an archer, a shut door before a guarded room). Use only creatures, things, tiles and find rolls that exist; spread their `from`/`to` depths so floor 1 gets at most one of them, and give each a rarity and weight.
- Mark every name and line in them `// [Claude] draft`.
- Leave `vaults:` in the dungeons as they are; slice 6 sets the rolls.
- Add `every_rolled_vault_fits_somewhere` to `vault.rs`'s tests beside `his_vaults_fit_every_first_dive` (reading `testkit::data()`): every vault not in `FIRST_DIVE`, on some dungeon and floor it applies to, is stamped by `dive::build` on at least one of seeds 1..=40, the dungeon cloned with `vaults: 3`. It names no number of the content.

Done when: `cargo test -p game vault 2>&1 | tail -3` passes with the new files loaded, `scripts/check.sh --changed` is green, and the report lists the four with the choice each offers, for the owner to review.

### 6. Floors tuned to the target — done (development)

Needs: 1, 2, 3, 4, 5
Scout: `rg --files data/dungeons`; `rg -n 'fn place|fn populate' game/src/dungeon.rs`; `rg -n 'Now:' docs/gdd.md`
Task: T13
Writes: `data/dungeons/Caves.ron`, `data/dungeons/Castle.ron`, `game/src/dungeon.rs` (one new test), `bench/report.md`, `bench/report.json`, `docs/gdd.md` (Pacing's `Now:`), `docs/plans/longer-floors.md` (Decisions)

Sites: `data/dungeons/Caves.ron`, `data/dungeons/Castle.ron`, `bench/report.*`, `docs/gdd.md` (Pacing's `Now:`), this plan's Decisions (the numbers chosen), `game/src/dungeon.rs` tests (one new test).

- Add `every_group_finds_room_on_every_data_floor` (dungeon.rs tests, reading `testkit::data()`): for every dungeon, phase, floor 1..=its `floors` and seeds 1..=3, run the floor's encounter loop as `populate` does through `place` with the dungeon's `spacing`; every call returns `true`. It names no number, so it guards the tuning, not the content.
- Tune the Caves and the Castle by Decisions ("Not by more health", "A gradient by depth"): `width`/`height`, `spacing`, encounter `count`, `per_floor`, `from`, `asleep`, `at`, scatter counts and `vaults` rolls (the Castle's from 0). Run `cargo balance` after each change. Why: each change moves every seeded world; tune one lever at a time and keep what moved the numbers.
- Aim, in the indicator run's Off target: no keypresses line for the naive and careful builds in the Caves and the Castle (starting phase); no walk line for any build; and each naive Caves build's floor-3 survival no lower than in the report slice 1 committed, rising toward 0.6–0.9.
- If survival cannot rise without moving health or damage, stop at the best data reached and say so in the report with the numbers; it goes to `fair-builds`, not to this plan.
- Write the chosen numbers into this plan's Decisions as one `[decision]` line each for the Caves and the Castle; replace the GDD Pacing `**Now:**` with what the bench says now.
- Commit `bench/report.*` with the data.

Done when: the new test passes, `bench/report.*` is committed with the data, the report lists per Caves and Castle build keypresses, walk and floor-3 survival before and after, names any build still off target and the lever tried, and `scripts/check.sh` (whole) is green.

## Out of scope

- Combat numbers, creature health, the player's health and the rest budget (`fair-builds`).
- New creatures, the Castle's own roster and terrain (`dungeon-identity`).
- Starting a dive at a way-landing (GDD, Dives: not built).
- The phase turning on homecoming (`phases`).
- Calibrating the bots to the owner (`bot-bracket` slice 7).
- Multiple zones per floor (ADR 0009's later world).

## Connections

**Reads**
- vaults: `place_stairs_up` keeps off every footprint `vault::stamp_floor` placed, and `GameState::place`'s spacing counts a vault's creatures as already on the floor.
- encounters: `Dungeon.spacing` decides in `GameState::place` where each group's anchor may stand, after every group placed before it.

**Read by**
- dives: `dive::build` sizes the floor through its generator's `width` and `height` and puts a landing's stairs up beside its stairs down, so `dive::ascend` follows crossing the floor.
- legacy: a relic reaches `dive::bring_home` only by the bottom's stairs up, now at its far side from the arrival.

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[roadmap]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[0005-rng-streams]]
- builds_on [[0009-zones-and-camera]]
- builds_on [[depth]]
- builds_on [[encounters]]
- builds_on [[vaults]]
- builds_on [[floor-bot]]
- builds_on [[bot-bracket]]
- relates_to [[bottoms]]
- relates_to [[rest]]
- relates_to [[finds]]
