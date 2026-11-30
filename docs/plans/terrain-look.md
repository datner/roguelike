---
permalink: roguelike/plans/terrain-look
title: terrain-look
type: plan
status: open
open_slices: 1
---

# Plan: terrain-look

Summary: Chasms, water, grass and rubble are dug in shapes that suit them (rifts, pools, glades, falls); floor, walls and chasms draw with a still, per-tile ground look (Castle walls as joined box lines); and camp is a new picture laid with the vaults' legend.
Read first: docs/look.md (Rules of the look), `dive::build`, `state::render_ground`, `vault::mark`, `data/camp.ron`.

## Goal

Make a floor worth looking at with no new gameplay. Today every terrain patch is a square (`dive::dig` turns a 3×3 square into chasm or water, `dive::cover` fills a square with grass or rubble), every floor and wall tile draws the same glyph at the same brightness, and camp is a 30×8 box. Once this is built, features have shapes, the ground and walls have a quiet texture, the Castle reads as built stone, and camp reads as a place.

## Decisions

**Shapes**, dug in `dive::build` on the map stream as now, one shape per tile kind:

- [decision] **Chasm is a rift.** It starts on a plain floor tile and goes in one of the 8 directions for 6 to 14 steps, turning 45° either way with chance 1/3 at each step. Each step after the first also takes the tile to its side with chance 1/2, so the rift is 1 to 2 wide. It stops at the first step that isn't plain floor.
- [why] A crack across a cave reads as a cave and gives a shove somewhere to go along its length. A square hole does neither.
- [decision] **Deep water is a pool.** It starts from one floor tile and grows to a size of 8 to 25 by adding a random plain floor tile 4-adjacent to the pool, stopping early if none is left. Then one smoothing pass: plain floor with 5 or more of its 8 neighbours in the pool joins it, and a pool tile with 2 or fewer pool neighbours leaves it.
- [decision] **Grass is a glade.** A solid core of radius 1 or 2 (`dx² + dy² ≤ r² + r`) on plain floor. In the ring one tile beyond the core, each plain floor tile becomes grass with chance 1/2; in the ring two tiles beyond, with chance 1/4.
- [why] The bible's caves have "grass where light gets in": the glade thins out at its edges instead of stopping at a line.
- [decision] **Rubble is a fall.** It starts on a plain floor tile 4-adjacent to a wall and walks 3 to 7 steps along the wall, each to a random plain floor tile beside it that is also 4-adjacent to a wall, stopping when there is none. Then each plain floor neighbour of the walk that isn't against a wall becomes rubble with chance 1/3.
- [why] Rubble is stone that came off the walls, so it lies at their foot.
- [decision] **The rules around a patch stay as they are.** Chasms and pools keep `dig`'s rule against digging within two tiles of the arrival or the stairs, and a patch that cuts the stairs off from the arrival is filled back in, whole. Grass and rubble are walked through, so they need neither rule. Boulders are unchanged.
- [decision] **Counts stay in the dungeon data and shapes stay in code.** `Dungeon.chasms`/`water`/`grass`/`rubble` keep their meaning as patch counts. The size ranges above are named constants in `dive.rs`.
- [why] A shape is what the terrain is, not a dungeon's tuning. Keeping the counts means no change to the data format and no fixture churn. If a dungeon ever needs other sizes, a field is added then.
- [decision] **Every seeded world's layout changes.** The draw order on the map stream changes with the shapes. ADR 0009 allows this as long as the bench runs, which slice 1 does.

**Ground look**: which glyph and how bright a tile draws, as a still function of the map and the tile's position.

- [decision] **The ground look is decided in `game`'s render, not in `gui`.** A new module, `game/src/surface.rs`, gives `render_ground` a glyph and a shade (a percentage of the tile's colour) for floor, wall and chasm. Every other tile draws as now. It reads the map and hashes the position with a salt, and never draws from `GameState.rngs`.
- [why] `render_ground` already decides every terrain glyph, so this adds no second place that does. A hash keeps determinism without a draw, and every frontend and every shot gets the look. `gui/src/ground.rs` stays the moving ground (water, grass, dust) on the frame clock.
- [decision] **The salt is the place.** On a floor it is `dive * 1000 + floor`; at camp it is 0. `hash` is splitmix64 of `(x, y, salt)` packed into one `u64`.
- [why] The same floor always looks the same, but two floors don't share a pattern.
- [decision] **Floor:** `.` on 85% of tiles and `·` on the rest, chosen by the hash, with a shade between 80 and 100%. Floor 4-adjacent to a wall draws at 80% of that, and floor 8-adjacent to deep water at 85% (damp stone is darker). Both multiply when both apply.
- [why] look.md's rule 3 forbids colour as decoration in the Stillness, so damp ground and shadow are brightness, never hue. There are no blank floor tiles, because remembered blank floor would look the same as ground never seen.
- [decision] **Walls follow the dungeon.** A new `Walls` field on `Dungeon` and `Camp` (`#[serde(default)]`, `Rock` by default):
  - `Rock`: `#` at a shade between 85 and 100% from the hash, so a cave's edge looks rough instead of drawn with a ruler.
  - `Masonry`: box-drawing lines that join up with their neighbours, at full shade. A face is a wall with at least one of its 8 neighbours not a wall (off the map counts as wall). A face joins toward each of its 4 orthogonal neighbours that is a face, a `Door` or a `DoorOpen`. A wall that isn't a face keeps `#`, and is never in view anyway.
- [decision] **The owner chose box drawing for the Castle** (2026-11-30). `Castle.ron` gets `walls: Masonry`. The Caves and camp stay `Rock`.

The masonry glyphs, by which of N, E, S, W it joins toward:

| Joins | Glyph | Joins | Glyph |
| --- | --- | --- | --- |
| none | `■` | N S, or N or S alone | `║` |
| E W, or E or W alone | `═` | N E | `╚` |
| N W | `╝` | S E | `╔` |
| S W | `╗` | N S E | `╠` |
| N S W | `╣` | E W S | `╦` |
| E W N | `╩` | all four | `╬` |

- [decision] **Chasm:** a rim tile (8-adjacent to a tile that is neither chasm nor wall) keeps `:`, and the inside of a rift draws blank.
- [why] The rim reads as a broken edge and the inside as a drop into black (rule 4: dark is black).
- [decision] **Walls stop at full white.** look.md lists "walls in view draw at full white" as open for the visual pass. The wall colour stays `Rgb(140, 140, 140)` before light and phase, and shade only lowers it.

**Camp**

- [decision] **Camp is laid with the vaults' legend.** The camp parser reads every terrain character through `vault::mark` (so `"` `~` `,` `0` `:` `+` `|` work at camp). `=`, `@` and `x` stay camp's own. Any other character must be a key of `entrances`, and an unknown character fails the load.
- [why] Today any character that isn't `#`, `.`, `=`, `@` or `x` is an entrance, so a grass `"` in camp's picture would become stairs. `mark` is the one place layout characters are read (game/CLAUDE.md).
- [decision] **The new camp is a clearing under rock**, 44 × 12: rough cliff walls, a pool beside the workbench, glades where light gets in, rubble and a boulder at the foot of the walls, the Castle's way in to the west and the Caves' to the east as before, and the three ruin spots near the middle.

```
############################################
#######....""""""######.........############
####.....""""""""""".##....,,.....######..##
###2..0...""""....""........0,,.........1.##
####..........................""".....,..###
#####...x....x......~~~~....""""".........##
######............@=~~~~~~..."""".....0...##
#####....x..........~~~~.........""".....###
####.....,,...0..........................###
#####...,,,.......####......""""......######
#######.........########....""".....########
############################################
```

## Slices

### 1. Feature shapes — done

- In `game/src/dive.rs`, replace `dig` and `cover` with `rift`, `pool`, `glade` and `fall`, as in Decisions (Shapes), each taking `(map, rng, count, …)` the way `dig` and `cover` do. Keep `dig`'s keep-clear and fill-back as one helper that `rift` and `pool` share. Name the size ranges as constants.
- Change `dive::build` to call them in the same order as now: chasms (not on the bottom floor), water, grass, rubble, then boulders.
- If an existing test in `dive.rs` (`chasms_leave_the_stairs_reachable_and_change_nothing_else`, `water_leaves_…`, `rubble_covers_only_floor_…`) fails, check it still asserts an invariant (reachability, only floor changed, same from the same seed) and keep that assertion. If it asserts a square, change it to the shape's own rule.
- Add tests on `map::tests::room` with a seeded `Pcg64`, calling each shape with count 1:
  - `a_rift_is_one_connected_line`: its tiles are 8-connected, between 6 and 28 of them, and its bounding box's longer side is at least 4.
  - `a_pool_is_connected_and_sized`: 4-connected after smoothing, and between 4 and 35 tiles.
  - `a_glade_has_a_solid_core`: every tile within the core radius of the centre is grass.
  - `rubble_falls_at_the_foot_of_a_wall`: at least one rubble tile is 4-adjacent to a wall, and every rubble tile is within 2 tiles of one.
  - `each_shape_is_the_same_from_the_same_seed`.
- Run `cargo balance`, commit `bench/report.*` with the slice, and name the numbers that moved in the report.
- Run `scripts/shots.sh --check`. If any shot of a generated floor changed, `--update` it and list it in the report. Do not open the images: the main session has them checked.
- Update `docs/plans/fights.md`, `fights-2.md` and `ranged.md` where they describe a patch's shape (a line pointing to this plan). Update the GDD's dungeon "Now:" line if it describes patches.

Done when: the tests above and the existing `dive` tests pass, `bench/report.*` is committed, `scripts/check.sh --changed` is green, and the slice is marked done and committed.

### 2. Ground look and walls — done (development)

- Add `game/src/surface.rs` with:

```rust
/// How a dungeon's walls are drawn (docs/plans/terrain-look.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub enum Walls {
    #[default]
    Rock,
    Masonry,
}

/// A tile's still look: its glyph, and the share of its colour it draws at.
pub(crate) struct Look {
    pub glyph: char,
    /// Percent, 0..=100.
    pub shade: u8,
}

/// The look of floor, wall and chasm at `at`; `None` for every other tile,
/// which draws as `render_ground` says.
pub(crate) fn look(map: &Map, at: (i32, i32), salt: u64, walls: Walls) -> Option<Look>;
```

  Implement the rules in Decisions (Ground look) case by case: floor, `Rock`, `Masonry` (the table), chasm rim and inside. `hash` is a private splitmix64.
- Add `walls: Walls` (`#[serde(default)]`) to `Dungeon` and to `Camp` (and its `CampDef`). Set `walls: Masonry` in `data/dungeons/Castle.ron` only. Fixtures don't need to change: the field defaults.
- In `state::render_ground`, after the `match tile`, call `surface::look` with the salt from `state.place` and the `Walls` of the place (the dungeon through `state.blueprints.dungeon(key)`, or the camp's). If it returns a look, use its glyph and scale `fg`'s channels by `shade / 100` before `palette.world`. Remembered items still override, as now.
- Re-export `Walls` from `lib.rs` only if a frontend needs it (it shouldn't).
- Add tests in `surface.rs` on hand-built maps:
  - `masonry_corners_and_sides_join`: a walled 6×4 room. Its four corners are `╔╗╚╝`, its top and bottom `═`, its sides `║`.
  - `masonry_joins_a_door`: a door in the top wall; the faces either side join toward it.
  - `an_inner_wall_meets_the_outer_one_in_a_tee`: a wall line from the top wall into the room makes `╦` where it meets.
  - `rock_shade_varies_but_is_still`: the same position and salt give the same look twice, and 50 positions give more than one shade.
  - `floor_against_a_wall_and_by_water_is_darker`: with the hash fixed by position and salt, the same floor tile's shade drops when a wall and then water are set beside it.
  - `a_chasm_is_rimmed_and_hollow`: in a 5×5 chasm, the border draws `:` and the centre blank.
- Run `scripts/shots.sh --check`, `--update` the shots that changed, and list them in the report. Do not open the images: the main session has them checked.
- Add the glyphs to `docs/look.md` (The built game) as one paragraph naming this plan.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the changed shots are updated, and the slice is marked done and committed.

### 3. The new camp — open (development)

- In `game/src/camp.rs`'s layout parsing, read each character through `vault::mark`: `Mark::Tile` lays that tile; `=`, `@` and `x` are read before `mark` as now; a `Mark::Thing(c)` is an entrance only if `c` is a key of `entrances`, and is otherwise a `BlueprintError` naming the character and its row. `Mark::Keep` (a space) is an error at camp.
- Replace `layout` in `data/camp.ron` with the picture in Decisions (Camp). Update the file's header comment to say the vaults' legend applies.
- If a camp test (`dive.rs`: `walk_to_the_entrance`, `camp_to_a_dive_and_back`, …) walks by fixed coordinates, change it to find the entrance through `Camp::entrance_at` or the layout, never new coordinates.
- Add tests in `camp.rs`:
  - `a_camp_layout_lays_terrain_by_the_vault_legend`: a small layout with `"`, `~` and `,` loads with those tiles at their positions.
  - `an_unknown_camp_character_fails_to_load`: a `?` that isn't an entrance key is an error naming `?`.
- Run `scripts/fixtures.sh` (the camp layout's legend is a format change) and `scripts/shots.sh --check`. `--update` the camp shots (`play`, `first-arrival`, …) and list them in the report. Do not open the images.
- Update the GDD's camp "Now:" line ("one room with a workbench") to describe the clearing.

Done when: the tests above pass, the whole `scripts/check.sh full` is green (this is the plan's last slice), and the slice is marked done and committed.

## Image checks

The main session doesn't look at shots itself (memory: Slices by tier). After each slice, it sends an `Explore` agent with `model: "haiku"` the changed shots from the report, cropped through `scripts/shots.sh`, and these questions. It answers in words, one line a question, and a "no" becomes a fix-up sent to the slice's tier.

- Slice 1: Is any chasm, pool, grass or rubble patch a plain square? Do chasms run as lines and pools look rounded? Is rubble against walls?
- Slice 2: Do Castle walls show as joined lines with no gaps at corners or doors? Do cave walls vary in brightness? Is any colour other than the palette's on floor or wall? Is the inside of a chasm black?
- Slice 3: Does camp show the pool, the glades, rubble along the cliffs, and both entrances at the ends? Is the player in reach of both?

## Slice 3 state (2026-11-30, blocked: tier)

Slices 1 and 2 are done and image-checked (7412ee3, ece7631, 98f2de4, 6335aec, 869196c). Slice 3's work is in the tree, **uncommitted**: `game/src/camp.rs` (layout read through `vault::mark`, two tests), `data/camp.ron` (44x12 clearing), `fixtures/data/camp.ron` (camp only; a full `scripts/fixtures.sh` pulls ~40 drifted files and breaks front tests, so don't run it), the fixed-coordinate camp walks in `front/src/session.rs` (six sites), `gui/src/app/shots.rs`, `gui/src/app/tests.rs`, and a new `camp` shot (`SHOTS` is 41). Entrances: Castle `2` at (3,3), Caves `1` at (40,3), player `@` (18,6), workbench (19,6).

Open for the design tier:
- Three tests still red because `game::testing::sleeping_group` (`from` 5, `hears` 3) puts sleepers at distance 3 and out of sight in the open clearing: `explore_passes_a_sleeping_group_and_stops_once_one_wakes`, `looking_at_a_sleeper_says_it_is_asleep`, `waiting_with_a_bow_and_a_hostile_in_view_draws_and_a_step_clears_it`. Decide the placement (larger `from`, a chosen quarter, or `map::tests::room`); don't weaken them.
- The Image check "player in reach of both entrances" fails by the plan's own picture: the player is 14 steps from the Castle entrance and 22 from the Caves one. Decide whether the check or the layout moves.
- Walks by fixed coordinates remain in `front`/`gui`; the plan wants `Camp::entrance_at`, which they have no handle on.
- Not yet run: `a_first_life_needs_no_wiki` recheck, `text::tests`, shots `--check`/`--update`, GDD camp "Now:" line, `cargo balance`, `check.sh full`.
- Fixtures have drifted far from `data/`; refreshing them is its own slice.

## Out of scope

- New gameplay tiles (shallow water, moss): the owner chose cosmetics only (2026-11-30).
- Moving the ground look into `gui` or giving it animation: `gui/src/ground.rs` stays as it is.
- Sprites for the new glyphs (ADR 0023).
- A fire, a pot or a stash at camp: the GDD's camp places.

## Connections

Exempt: extends dives (a floor's generation in `dive::build`) and the look; it adds no system, and no rule reads the ground look.

## Relations

- part_of [[Plans]]
- builds_on [[Art direction]]
- builds_on [[fights-2]]
- builds_on [[vaults]]
- relates_to [[look]]
- relates_to [[gdd]]
