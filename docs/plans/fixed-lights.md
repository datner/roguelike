---
permalink: roguelike/plans/fixed-lights
title: fixed-lights
type: plan
status: done
open_slices: 0
---

# Plan: fixed lights — every light shines, and the caves and castle have fires of their own
Summary: Every `Light` in the world lights the ground around it, not only the player's: a torch a goblin holds, a torch or lantern lying on the floor, and fixtures (wall sconces, mounted torches, braziers, campfires, a war camp's pyre) that dungeons and vaults place from data.
Read first: `docs/gdd.md` (Look and sound: "Light is the actor"), `docs/look.md` (rules 2 and 4), ADR 0007, ADR 0020, ADR 0004, `docs/plans/vaults.md`, `game/CLAUDE.md` (`light.rs`, `fov.rs`, `dungeon.rs`, `vault.rs`), the `add-part` skill.

## Goal

The owner, in play: a goblin scout given a torch (`data/entities/GoblinScout.ron`) casts no light.
`light::pool` reads one source, `fov::held_light(state.player)`, so only the player's held light
exists. The GDD's rule says "fire throws moving light", and its **Now** says that is not built.
Done, any thing with a `Light` lights what the player sees around it: a scout's torch bobs through
the dark before the scout is near, a dropped torch keeps burning where it fell, castle halls have
sconces and braziers, cave camps have campfires, and the war camp sleeps round a pyre.

## Decisions

- [decision] **A light source is anything in the world with a `Light`, or a creature holding one.** Sources: every entity with `Position` and `Light` (an item on the floor, a fixture), and every creature with `Position` whose `fov::held_light` is some (the player among them). An item carried in a pack has no `Position` and lights nothing.
- [decision] **Lights do not change sight.** A light only lights tiles already in the player's view; only the player's held light widens the player's sight radius, as today. ADR 0007's assumption (uniform lighting for AI sight) holds unchanged. Why: seeing a lit hall from beyond sight radius, or hiding in the dark from a creature, is darkness as a rule, which ADR 0007 says breaks the shared view; that is a plan of its own (Out of scope).
- [decision] **A light is blocked by walls.** Each source lights only tiles in its own view: `fov::compute(&state.map, source, radius)`, intersected with the player's `visible`. The player's held light already equals the player's view, so its pool does not change. Computed on each `render_layers` call, never stored: no state, no save change. Why not cached per turn: a handful of sources with radius ≤ 11 is a few hundred tiles a frame, and a cache is state that can go stale.
- [decision] **What is lit is simulation; the flicker is look.** Slice 1 splits the pool: `pub(crate) fn sources(state) -> Vec<Source>` (every light, with its position, `Light`, `SpawnSeq` and whether it is the player's held one) and `pub(crate) fn lit_tiles(state, &Source) -> Vec<((i32, i32), f32)>` (the tiles it reaches at rest and the falloff left there, blocked by walls, no flicker, not limited to the player's view); `pool` shades those with the flicker and keeps what the player sees. Neither draws or stores anything.
- [why] The owner's direction (2026-12-01): vision will come from light — light sources are seen, a creature can see your light, and a player with no torch can spot a torch-bearer one-sidedly from the dark. That plan (Out of scope) reads `sources` and `lit_tiles` once a turn from the simulation; splitting them now costs nothing and spares it unpicking a render-only pool.
- [decision] **A fixture on a wall is drawn over the wall, never in place of it.** A fixture whose tile is not `Tile::is_open` (a wall) leaves the cell's wall glyph and sprite as `render_ground` makes them; `Layers` gains `mounted: Vec<Mounted>` (`at: (i32, i32)` screen tile, `glyph`, `fg`, `sprite`), only for tiles in view, and the gui draws each over its wall at a smaller scale (60%, centred), in its own vivid colour, not tinted by the tile's light (the owner's ruling). `Layers::flat` (and so `render_view`, one glyph a cell) keeps the wall glyph but gives it the fixture's colour (`palette.world` of its `fg`), never dimmed by the falloff: a wall glyph bright in fire's colour marks the fixture in a terminal. No new part: "on a wall" is read from the tile. A floor fixture is drawn as today.
- [why] A fixture that replaced the wall glyph would break the wall's joined lines (`Masonry`) and its still look; the owner, 2026-12-01.
- [decision] **Fire moves its light, not only its strength.** Today one `Flicker` scales the whole pool at once, so every tile brightens and dims together around a fixed centre: a dimming LED, however irregular its timing (the owner, 2026-12-01). The flame instead (1) leans: one direction at a time, a draught's, wandering over seconds, the pool's reach stretched on that side and pulled in on the other and its heart going over with it, by whole tiles (light is drawn per tile, so the first try's half-tile sway read as nothing: the owner, 2026-12-01, "exactly identical"), harder as a gutter blows the flame over, upright in a flare; (2) has an uneven edge: the reach varies slowly with the angle around the source, in a few broad lobes that turn and swell, never a per-tile tremble; (3) flickers at the rim, steady at the heart: tiles near the source change little, the outer pool carries most of the swing. It stays a pure function of the clock and the source's `SpawnSeq`, a hash, never an RNG; `Flicker::REST` is still the still frame. The numbers are the design slice's, ruled on by the owner in motion.
- [decision] **Superseded by the owner: overlapping pools blend** (`light::Mix`: each takes its share of the dark left, tints weighted by strength, the most falloff left). What was first built: **Where pools overlap, the brightest wins.** Per tile, the source whose `Lit.strength_bp` is highest gives the tile's `Lit` and its fade; ties go to the lower `SpawnSeq`. Why not additive: brightest-wins needs no new blending rule in `look.md`, and overlapping fires read as one pool.
- [decision] **The player's held light takes the phase's light colour** (`Flicker::colour(&palette)`); every other light shines in its own `Light.tint` (the flicker moves its reach and strength, not its hue). Why: the owner (2026-12-01) wants the first dive's blue flame to shine blue; the held light keeps the phase palette (look rule 2), so the player's pool and its shots do not move. A lantern and a pyre author their tint in data. Built in slice 1; `BlueFlame` now carries a `Light` (radius 5, blue, [Claude] draft numbers).
- [decision] **Each source flickers on its own.** `Flicker` keeps the clock it was made at: add a private field `seconds: Option<f32>` (`None` in `REST`). New `pub fn Flicker::of(self, seq: u64) -> Flicker`: `REST` stays `REST`; otherwise `Flicker::at(seconds + offset)`, `offset = (seq % 97) as f32 * 0.37`. The player's held light uses `flicker` itself, unshifted, so the shots of the player's pool do not move. The gui's calls to `render_layers` do not change. No RNG and no clock in `game` (the seconds come from the frontend, as today).
- [decision] **"Beyond the pool looks remembered" stays keyed on the player's held light.** With a torch in hand, a tile in view outside every pool is drawn as remembered (today); a tile inside any pool is lit. Without one, nothing changes but the pools. Why: a sconce must not darken the view of a player with no torch.
- [decision] **A fixture is a blueprint with `Position`, `Appearance` and `Light`, no `Item` and no `Health`.** It is drawn as "things like a ruin" are (`render_ground` already draws any entity with neither `Item` nor `Health`). It is not picked up, has no actions, and is not remembered once out of view (like a ruin). Glossary: **fixture**.
- [decision] **Fixtures on the floor block walking** (`BlocksMovement`): a campfire, a brazier, a pyre. Fixtures on a wall stand on the wall tile itself (a sconce, a mounted torch) and need nothing. Floor fixtures are placed only where blocking cannot cut a way (`Spot::Clear`, below).
- [decision] **Two new spots** in `dungeon::Spot`, used by fixtures (encounters may use them too): `Wall` is a `Tile::Wall` with at least one orthogonal neighbour that `Tile::is_open`; `Clear` is a `Tile::Floor` whose 8 neighbours are all `Tile::Floor` (not stairs, door, grass, water). `Spot::allows` returns false for every non-`Floor` tile after the `Grass` arm, so `Wall` gets its arm before that line.
- [why] `Wall` needs an orthogonal neighbour because a sconce seen only across a diagonal corner reads as floating in rock; `Clear` needs floor all round because an obstacle with open ground on every side can never disconnect two tiles, so no path is lost.
- [decision] **Dungeons place fixtures from data**: `Dungeon.fixtures: Vec<Fixture>` (`#[serde(default)]`), a new struct in `dungeon.rs` written out in slice 3, with `on_floor`/`in_phase` like `Scatter`'s. `dungeon::check` refuses an unknown blueprint (as for items). Placed in `populate` after the items, on the map stream, each one drawn uniformly from `at.candidates(&map)` minus tiles already holding a fixture and vault footprints; none placed when the spot has no candidates (no fallback to `Open`: a wall fixture on the floor would be wrong).
- [why] Fixtures are placed after the items so every draw before them is unchanged: creatures and items stay where seeded worlds put them; floors with fixtures change only from there on.
- [decision] **Vaults place fixtures as things**: a vault's `things` already spawn any blueprint, so the war camp's pyre is a `'p'` in its layout. A floor fixture in a vault is placed by hand, so `Clear` does not apply; the layout must leave a way round it.
- [decision] **Lanterns are items**, as torches are: held, they are a hand light; lying on the floor they glow (first decision). The castle scatters a few lit on its floors.
- [decision] **Content is a [Claude] draft**: names, glyphs, radii and counts below are for the owner to tune. Glyphs stay in printable ASCII so the font has them.
- [decision] **No save change.** Fixtures are ordinary spawned entities with saved components (`Position`, `Light`, `Appearance`, `BlocksMovement`); the new fields are dungeon data, not saved. No `SAVE_VERSION` bump.

## Slices

### 1. Every light shines — done (development)

In `game/src/light.rs` (read `scripts/item.sh pool render_layers lit_by Flicker game/src/light.rs`) and `game/src/fov.rs`:

- Add `Flicker.seconds: Option<f32>` and `Flicker::of` (Decisions). Every constructor of `Flicker` sets it (`at` → `Some(seconds)`, `REST` → `None`, `clamped` keeps it).
- Add `pub(crate) struct Source { light: Light, at: Position, seq: SpawnSeq, held_by_player: bool }` and `pub(crate) fn sources(state: &GameState) -> Vec<Source>`: entities with `Position` + `Light` (no `Health` needed), then creatures (`Position` + `Health`) with `fov::held_light`, sorted by `SpawnSeq`. The phase's `LightReach` grows the player's held light only, as today.
- Add `pub(crate) fn lit_tiles(state: &GameState, source: &Source) -> Vec<((i32, i32), f32)>`: `fov::compute(&state.map, (at.x, at.y), radius)`, each tile within `radius` with its `fade` at rest (Decisions: simulation, no flicker, no player view).
- Rewrite `pool` over them: per source in reach of the camera's area, scale its reach by the source's flicker (`flicker` for the player's, `flicker.of(seq)` for others), keep the tiles the player sees (the player's own light needs no `fov::compute`: the player's `visible` is that view), compute the `Lit` as today; keep the brightest (Decisions).
- `render_layers`: `held` stays the player's held light (Decisions).
- Keep `lit_by` (`cfg(test)`) working over the new pool.

Tests in `light.rs` (inline blueprints, `bare_state`):
- `a_creature_holding_a_torch_lights_the_ground_round_it`: a creature with an equipped `Light` item 4 tiles from a player without one, both in view: a tile beside the creature has a `Lit`, a tile far from both has none.
- `a_light_on_the_floor_lights_round_it`: an item with `Light` and `Position`, no holder: the tile next to it is lit.
- `a_light_does_not_shine_through_a_wall`: a source with a wall between it and a tile the player sees (pillar room or a wall placed by hand): that tile has no `Lit` from it.
- `the_brightest_light_wins_where_pools_overlap`: two sources of different `tint_bp` overlapping on one tile: that tile's `strength_bp` equals the stronger one's alone.
- `lights_do_not_widen_sight`: a lit creature beyond `fov::RADIUS` of a torchless player: `state.visible` is the same as with no light.
- `lit_tiles_ignore_the_players_view`: a source far outside the player's view still has `lit_tiles`.
- `each_light_flickers_on_its_own`: `Flicker::at(1.0).of(1) != Flicker::at(1.0).of(2)`, and `Flicker::REST.of(5) == Flicker::REST`.

Docs: `game/CLAUDE.md`'s `light.rs` line ("every `Light` in view lights round it, blocked by walls, brightest wins; only the held light widens sight"); `docs/gdd.md` rule "Light is the actor": its **Now** (lights other than the player's shine; fire's moving light is still not built); ADR 0007 Consequences: one line, "Other lights (a creature's torch, a fixture) only light tiles already in view; they never widen sight (docs/plans/fixed-lights.md)."

Done when: the named tests pass; `scripts/shots.sh --check` is green (the player's pool is unchanged; if a shot holds another light and moves, look at it, then `--update` and commit it); `scripts/check.sh --changed` is green.

### 2. Fire that moves — done (design)

Ruled by the owner, 2026-12-01, on the second try: "This is good, continue to the end". The first try (2775b7b: a sway of ±0.5 tile on two unrelated axes, lobes of 15%) the owner ruled "exactly identical" to before and "not organic at all". Measured (`light::tests::how_alive`, ignored, prints: a reach-11 torch over a minute at 10 fps), it moved the pool's bright centre 0.16 tile rms (0.01 before) and put 2.7% of its light to one side at the median (0.4% before): per-tile light shows that as a few levels of colour. Rebuilt: a lean, `Flicker.lean`, a first harmonic on the reach (35% at most) in one direction for the whole flame that wanders over seconds (three-speed noise, more in a draught, hard over in a gutter, upright in a flare, both followed through the last 0.6 s so the flame bends and never hops), the heart going over with it (`sway` = 3 × lean, a tile at most), lobes 2, 3, 5 up to 20% together and drifting quicker; the swing weighted 0.2 at the heart to 1 at the rim (`Flicker::swing_at`) as before; the `sway` shot and the ignored `sway_clip` test for a clip. Targets, set from the measure: the centre at least a tile from rest rms (the first try's 0.16 read as nothing), at most 0.5 tile in one frame (a first build that followed gutters at once hopped a tile, and Haiku read the hops as kicks), light at least 10% to one side at the median. Measured: the centre 1.25 tile rms (2.8 at most), 0.48 tile a frame at most, lopsided 17.8% at the median (41% p95), 14 tiles a frame changing shape visibly with the whole pool's dimming taken out (7.9 before, 11.5 at the first try). The ruling is in `docs/look.md` (Rulings).

In `game/src/light.rs` (`Flicker`, `pool`) and `docs/look.md` (the light's rule and the owner's flicker ruling); read both first.

- `Flicker` gains the flame's lean (one direction, whole tiles at the rim; see Decisions) with its heart's sway, and its lobes (a few angular harmonics whose phase and size drift slowly). `Flicker::of(seq)` gives each source its own.
- `pool` measures distance from the swayed centre, scales reach by the lobe at each tile's angle, and applies the strength swing weighted by distance (near the source little, at the rim most). The held light takes the same treatment.
- Keep: a pure function of the time, `REST` still, the ease out of rest, no tile changing faster than the shiver does today.
- Show the owner: a short gif or frame strip of a torch pool in a room and a corridor (the gui's capture path or `scripts/mocks.sh`), before and after. Record the ruling in `docs/look.md` in place of the old flicker ruling.

Tests: `rest_is_still` (`REST` gives the same pool as before this slice); `the_pool_sways` (two times give pools whose brightest tile differs, or whose left and right halves trade strength); `the_heart_is_steadier_than_the_rim` (over a sample of times, the strength range at distance 1 is smaller than at 3/4 of reach); `the_flicker_is_a_function_of_time` (same seconds and seq, same pool).

Done when: the named tests pass; the owner has ruled; `scripts/shots.sh --check` green with any moved shot looked at and `--update`d; `scripts/check.sh --changed` green.

### 3. Fixtures and where they stand — done (development)

In `game/src/dungeon.rs` and the floor's populate step (find it with the LSP: callers of `Scatter::on_floor`):

- `Spot::Wall`, `Spot::Clear` (Decisions), with their doc lines.
- `Fixture` (below, with `on_floor`/`in_phase` as `Scatter` has them), `Dungeon.fixtures` (`#[serde(default)]`), `dungeon::check` for its blueprint names and phases (as items are checked).

  ```rust
  /// Fixtures (docs/plans/fixed-lights.md) on a dungeon's floors.
  #[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
  #[serde(deny_unknown_fields)]
  pub struct Fixture {
      pub blueprint: String,
      pub count: usize,
      #[serde(default)]
      pub per_floor: usize,
      #[serde(default)]
      pub phases: Vec<String>,
      /// Where it stands: `Wall` for one on a wall, `Clear` for one that blocks.
      #[serde(default)]
      pub at: Spot,
  }
  ```
- Placement in populate after the items (Decisions).
- A fixture with `BlocksMovement` must stop walking: check `Move` refuses a step onto a tile holding a non-creature `BlocksMovement` entity, and that the pathers (`explore.rs`, `ai` routes, `Roams`' farthest tile) treat such a tile as not a way. Where one does not, make it read the same check (one function, beside where `Move` decides it); do not change how creatures block each other.
- Test content in `testkit`/inline: a `Sconce` blueprint (`Appearance`, `Light`) and a `Fire` (`Appearance`, `Light`, `BlocksMovement`).

Tests:
- `spot_wall_is_a_wall_beside_open_ground` and `spot_clear_has_floor_all_round` on `map::tests::room` with tiles set by hand.
- `fixtures_are_placed_by_their_spot`: a dungeon with one `Wall` and one `Clear` fixture: after `dive::build`, the first stands on a `Tile::Wall`, the second on a floor tile whose 8 neighbours are floor.
- `a_floor_with_fixtures_is_the_same_for_the_same_seed` (generation determinism).
- `fixtures_leave_creatures_and_items_where_they_were`: the same seed with and without a `fixtures` entry gives the same positions for every creature and item.
- `a_blocking_fixture_cannot_be_walked_onto`: `Move` into it is refused, no time spent; and `explore` routes round it (a corridor of floor with the fixture in a 3-wide room).
- `a_dungeon_naming_an_unknown_fixture_fails_to_load`.

Docs: `game/CLAUDE.md`'s `dungeon.rs` line (fixtures are data, placed after items); `docs/glossary.md`: **fixture** ("a thing placed in the world that is not an item or a creature: a sconce, a campfire; it may light and may block walking"); the comment block at the top of `data/dungeons/Caves.ron` gains one sentence for `fixtures`.

Done when: the named tests pass and `scripts/check.sh --changed` is green.

### 4. Wall fixtures drawn over their wall — done (design)

Ruled by the owner, 2026-12-01, on the `sconce` shot (`gui/tests/snapshots/sconce.png`: a castle `Masonry` run with a wall sconce mounted by hand through `game::testing::mount_sconce`, slice 6's `WallSconce` draft, since the frozen `fixtures/data/` has no fixture). The first shot had the hero's torch three tiles below, merging with the sconce's pool, and the `Y` pale under its own light. Ruled: retake it without the hero's light (`game::testing::snuff_held_lights`, a wider crop), and draw the `Y` in the fixture's own vivid colour, never tinted by the tile's light. Built so; the ruling is in `docs/look.md` (Rulings).

Crosses `game` (`light::render_layers`, `Layers`, `state::render_ground`) and `gui` (the map painter); read `docs/look.md` and `gui/CLAUDE.md` first.

- `render_ground` skips an entity with no `Item`/`Health` whose tile is not `Tile::is_open`; `render_layers` collects those in view into `Layers.mounted` (Decisions); `Layers::flat` ignores them; re-export `Mounted` from `lib.rs` if the gui needs the type.
- The gui draws each `Mounted` after the ground and before creatures, its glyph (or sprite) at 60% of the tile, centred, in its own colour (not tinted by the tile's light; the owner's ruling).
- A shot (`scripts/shots.sh`): a `Masonry` wall run with a sconce in it, lit. Show it to the owner as the draft; record the ruling in `docs/look.md` (a line under the rules for fixtures).

Tests: `a_wall_fixture_keeps_the_wall_glyph` (`render_view` at a sconce's wall shows the wall's glyph in the sconce's colour, brighter than the wall beside it, and `render_layers(..).mounted` holds the sconce); `a_floor_fixture_replaces_the_floor_glyph` (as today); `a_mounted_fixture_out_of_view_is_not_listed`.

Done when: the named tests pass; `scripts/shots.sh --check` is green with the new shot committed (`--update`); `scripts/check.sh --changed` is green.

### 5. Embers rise from fires — done (development)

The owner (2026-12-01) finds the fire's light still not organic and wants particles; they do not care about the nuances of the look for now. Every number below is decided: build it as written, do not tune by taste. Drawing only; `gui` on the `Painter` (ADR 0020 names particles as a `gui` effect, ADR 0031 keeps eframe). Beside `gui/src/dust.rs`, read its module line and `Effects::dust` first: embers are built the same way.

- `game`, read-side only (no state, no save, no RNG): `Layers` gains `flames: Vec<Flame>` (`at: (i32, i32)` screen tile, `seq: SpawnSeq`, `tint: Rgb`), one per light source (`light::sources`) whose tile is in view, the tint as the pool is shaded with it (the player's held light: the phase's light colour, as in Decisions). Every light in the game is a flame (torch, lantern, sconce, pyre, the blue flame), so no warm/cold test: all emit, each in its own tint. `Layers::flat` ignores them; re-export `Flame` from `lib.rs`. Write the collection beside where slice 4 collects `mounted` if that is built, else beside the creatures'.
- New `gui/src/embers.rs` (module line in `gui/CLAUDE.md`, as `dust.rs` has) holds the pure part; `Effects::embers(&self, flames, layout, started, now) -> Vec<Ember>` in `fx.rs` (motion clock, as `dust`: none with `still` or `no_embers`; a new `Effects::no_embers` field that `testing::harness` sets, so existing shots do not move, and the `embers` strip clears); `app.rs` draws them with `embers::draw` right after `dust::draw`.
- The rule, a pure function of the flame's `SpawnSeq` and the motion clock in seconds `t`, never an RNG stream, never the wall clock:
  - Each flame has ember slots `n` born every `PERIOD = 0.4` s (2.5 a second): ember `n` is born at `n * PERIOD + hash(seq, n, 0) * 0.2` s and lives `LIFE = 1.6` s (so at most 5 alive per flame: the birth jitter lets a fifth overlap; built so, test `a_flame_has_a_few_alive`; the shot is at 6.0, 6.7 and 7.4 s because none is born at 0 s). Why: a slot grid makes "alive at `t`" a lookup over `n = floor((t - LIFE) / PERIOD) ..= floor(t / PERIOD)`, with no stored particles.
  - With `u = age / LIFE` in `[0, 1)` and `h(k) = hash(seq, n, k)` in `[0, 1)`: it starts `(h(1) - 0.5) * 0.4` tiles off the tile's centre sideways and `0.1` tile above it; it rises `1.8 * u * (2 - u)` tiles (fast, then slowing: smoke rises slowest at the top); it drifts sideways `0.35 * sin(TAU * (0.8 * u + h(2))) * u` tiles (a slow wobble, growing as it rises); its radius is `(0.07 - 0.04 * u)` of a tile, at least 1 px; its alpha is `0.9 * min(u / 0.1, 1) * (1 - u)` (in quickly, out slowly).
  - Colour: the flame's tint with each channel moved 40% of the way to 255 (a spark is brighter than the light it throws). Drawn as filled circles, normal blending, over the map and under the sliding creatures.
  - `hash` is a splitmix64 of `seq`, `n` and `k` mapped to `[0, 1)` (a pure fn in `embers.rs`).
  - At most `CAP = 36` embers alive at once overall (ADR 0020's "few dozen" line): flames ordered by distance to the player's screen tile, then `seq`, emit in that order until the cap; the rest of a far flame's embers are dropped, not thinned.

Tests (`gui/src/embers.rs`): `an_ember_is_a_function_of_seed_and_time` (same `seq`, `n`, `t` give equal values; a different `seq` gives a different start offset for some `n` in `0..8`); `an_ember_stays_in_bounds` (over `seq` in `0..50`, `t` in steps of 0.05 s up to 20 s: height in `[0, 1.8]`, sideways in `[-0.55, 0.55]`, alpha in `[0, 0.9]`, radius in `[0.03, 0.07]` tiles; none alive before its birth or at `LIFE`); `a_flame_has_at_most_four_alive`; `embers_are_capped` (60 flames in view at `t = 10`: `Effects::embers` returns at most 36, and the nearest flame's four are all there); `no_embers_with_motion_off` (`still` returns none); `a_flame_out_of_view_has_none` (a flame at a screen tile outside the layout gives none).

Shot: `embers` in `app/shots.rs` (add to `SHOTS` and `scripts/shots.sh`'s header, as `dust` is): the hero with the held torch in the open, at 0.0, 0.7 and 1.4 s on the stopped clock after clearing `no_embers` (set up like `dust_sheet`), each frame cropped to 5 × 4 tiles with the hero's tile at the bottom centre, so the strip is about 1000 × 250 px or less. Docs: `docs/look.md` gets the shot and one line ("embers: `PERIOD`, `LIFE` and the rest are draft numbers from `fixed-lights` slice 5, tuned by eye later"); `docs/gdd.md`'s "Light is the actor" rule's `Now:` gains "Fires shed embers that rise a tile or two and fade (`fixed-lights` slice 5)"; `game/CLAUDE.md`'s `light.rs` line names `Layers.flames`; `docs/glossary.md`: **ember**. Check the new `ember`/`flame` names do not collide with existing items (`rg -n "struct Flame|struct Ember"`).

Done when: the named tests pass; `scripts/shots.sh --check` is green with the `embers` reference committed (`--update`) and every other shot unmoved; a Haiku look at the `embers` crop (only Haiku looks at images) reports small warm specks above the hero's tile that thin out and rise at most two tiles, none below the hero and none past the crop's top, and a `scripts/check.sh --changed` that is green.

### 6. Fires in the caves and the castle — done (mechanical)

New files in `data/entities/` (all `[Claude]` drafts, say so in the first comment line):

```ron
// WallSconce.ron — [Claude] draft. An iron cup of fire on a castle wall (docs/plans/fixed-lights.md).
(
    components: [
        Name("wall sconce"),
        Appearance(glyph: 'Y', fg: (255, 170, 60), bg: (0, 0, 0)),
        Light(radius: 6, tint: (255, 150, 50), tint_bp: 3500),
    ],
)
```
```ron
// MountedTorch.ron — [Claude] draft. A torch jammed in a crack of the rock.
(
    components: [
        Name("mounted torch"),
        Appearance(glyph: '/', fg: (255, 170, 60), bg: (0, 0, 0)),
        Light(radius: 7, tint: (255, 150, 50), tint_bp: 3800),
    ],
)
```
```ron
// Brazier.ron — [Claude] draft. A bowl of coals on legs, in a castle hall.
(
    components: [
        Name("brazier"),
        Appearance(glyph: 'u', fg: (255, 130, 50), bg: (0, 0, 0)),
        Light(radius: 8, tint: (255, 150, 50), tint_bp: 4500),
        BlocksMovement,
    ],
)
```
```ron
// Campfire.ron — [Claude] draft. A goblin cookfire, ringed with stones.
(
    components: [
        Name("campfire"),
        Appearance(glyph: '^', fg: (255, 140, 50), bg: (0, 0, 0)),
        Light(radius: 8, tint: (255, 150, 50), tint_bp: 4500),
        BlocksMovement,
    ],
)
```
```ron
// Pyre.ron — [Claude] draft. A war party's bonfire, piled high.
(
    components: [
        Name("pyre"),
        Appearance(glyph: 'A', fg: (255, 120, 40), bg: (0, 0, 0)),
        Light(radius: 11, tint: (255, 150, 50), tint_bp: 5500),
        BlocksMovement,
    ],
)
```
```ron
// Lantern.ron — [Claude] draft. Held, a smaller and steadier light than a torch.
(
    components: [
        Name("lantern"),
        Appearance(glyph: '%', fg: (255, 200, 110), bg: (0, 0, 0)),
        Item,
        Equippable(part: Hand),
        Light(radius: 9, tint: (255, 170, 80), tint_bp: 3500),
    ],
)
```

`data/dungeons/Caves.ron`, after `items`:
```ron
    // Fixtures (docs/plans/fixed-lights.md): goblin fires. [Claude] draft
    fixtures: [
        (blueprint: "MountedTorch", count: 2, at: Wall),
        (blueprint: "Campfire", count: 1, at: Clear),
    ],
```
`data/dungeons/Castle.ron`, after `items`:
```ron
    // Fixtures (docs/plans/fixed-lights.md): the halls are kept lit. [Claude] draft
    fixtures: [
        (blueprint: "WallSconce", count: 6, at: Wall),
        (blueprint: "MountedTorch", count: 2, at: Wall),
        (blueprint: "Brazier", count: 2, at: Clear),
    ],
```
and in Castle's `items`, one line: `(count: 1, blueprint: "Lantern"),`.

`data/vaults/WarCamp.ron`: the third layout row `"....B...."` stays (the way through); the second row `"#g.f.b.g#"` becomes `"#g.fpb.g#"` and `things` gains `'p': (blueprint: "Pyre"),`. If `vault::check` refuses `'p'` (a `mark` character), use `'P'`.

Then: `cargo balance` (fixtures block and lights draw nothing, so numbers should hold; commit `bench/report.*` and name any number that moved), `scripts/check.sh full`, mark the plan done (`status: done`, `open_slices: 0`).

Done when: `cargo test -p game` loads the data (a bad name fails the load test); `scripts/check.sh full` is green; the plan is marked done.

## Out of scope

- Vision from light (the owner's direction, 2026-12-01; its own plan, after this one): light sources are seen from beyond sight radius; a creature can see your light, to an artificially limited degree that enriches play and never draws a swarm to the player; with no torch you spot a torch-bearer one-sidedly while you stand in the dark. It breaks ADR 0007's shared view (a new ADR), so it needs its own sight rules, noticing limits and bench numbers. It reads `light::sources` and `lit_tiles` from slice 1.
- Fire that spreads, burns or hurts: stepping into a campfire, lighting grass from a brazier, putting a fixture out, carrying a pyre's fire.
- Taking a mounted torch or sconce off the wall.
- Remembering fixtures once out of view, sprites for fixtures, light colours per source.
- Sound for fires (`air`).

## Connections

Exempt: extends light (`light.rs`) and dungeon generation, and builds no system of its own. Light reads the world's `Light` parts (held, lying, fixed) and the map's walls; generation places fixtures from dungeon data and vault things. Nothing reads light but drawing, as before.

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[look]]
- builds_on [[0007-fov-and-ai-sight]]
- builds_on [[0020-windowed-frontend-egui]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[vaults]]
