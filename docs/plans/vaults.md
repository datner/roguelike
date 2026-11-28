---
permalink: roguelike/plans/vaults
title: vaults
type: note
status: open
open_slices: 4
---

# Plan: vaults — handmade set pieces stamped into rolled floors
Summary: Small handmade layouts in `data/vaults/`, each with its creatures and things, are stamped into a floor by its dungeon's conditions (depth, phase, the first dive, once a dive), aside from or on the way to the stairs; the one-armed man's rope is a vault tile that climbs home.
Read first: `docs/gdd.md` (Terrain, The first dive, Dives), `docs/plans/encounters.md` (Decisions),
`docs/plans/first-hour.md` (Decisions, slice 6), ADR 0004 (content is data), ADR 0005 (streams),
ADR 0008 (saves), ADR 0009 (zones), `game/CLAUDE.md` (`dive.rs`, `dungeon.rs`, `camp.rs`).

## Goal

A rolled floor never says that someone was here before, or that this room is a choice. A vault
does: a sleeping war party round something worth having, a room you can take or leave, the place
where the one-armed man lost his arm. Vaults are data like encounters: a picture of a few tiles,
what stands on them, and when a floor gets one. This plan builds the format, the stamping and the
rope, and the first ordinary Caves vaults; `first-hour` slice 6 then writes his two vaults in it.

## Decisions

- **One file a vault**, `data/vaults/<Key>.ron`, known by its stem, loaded like dungeons
  (`dungeon::read_dir`'s shape) into `Blueprints::vaults()` (a `BTreeMap`, so data order is key
  order). New module `game/src/vault.rs` holds the type, its check and its stamping; `dive.rs`
  calls it. Content with no `data/vaults/` has no vaults.
- **The picture is a layout of fixed characters**, as camp's is: `#` wall, `.` floor, `+` door,
  `:` chasm, `~` deep water, `"` grass, `,` rubble, `0` boulder, `|` rope (below), and a space
  for "keep what the generator laid". Any other character is a key into `things`: what stands
  there, on floor: `things: { 'g': (blueprint: "Goblin", asleep: true), '$': (blueprint: "...") }`.
  `asleep` (default false) makes a member with `Sleeps` start `Dozing`, as `Encounter.asleep` does.
  Why fixed tile characters: they are the gui's own glyphs, so a vault reads in its file as it
  will look.
- **When a floor gets one** (all fields default to "any"):
  - `dungeons: ["Caves"]` (empty: every dungeon);
  - `floors: (from, to)` inclusive depths (default `(1, 999)`);
  - `phases: [..]` as `Encounter.phases`, filtered by the dive's phase;
  - `first_dive: Any | Only | Never` (default `Any`): `Only` stamps it only while
    `first_dive_fixed` holds, `Never` only while it does not. Why: the one-armed man's vaults are
    `Only`, so later lives roll that stretch like any other (`first-hour`, Decisions).
  - `chance: u32`, percent a floor in range (default 100);
  - `once: bool` (default false): at most one floor of `floors` a dive gets it, the floor picked
    by `floor_seed(world, dungeon, phase, dive, 0)` modulo the range's length, so no stream draws
    and every floor of the dive agrees without seeing the others. `once` requires `chance: 100`
    (checked at load). Why: "each exactly once on the first stretch".
  - `site: Aside | OnTheWay` (default `Aside`), below.
- **Checked at load** (`vault::check`, errors as `BlueprintError` like `dungeon::check`): the
  layout is a non-empty rectangle of at most 20×20; every character is a tile character or a key
  of `things`; every `things` blueprint exists; `floors.0 >= 1` and `from <= to`; `chance` in
  1..=100; `once` only with `chance: 100`; every dungeon named exists; at least one walkable tile
  on the layout's border (its way in).
- **Stamped in `dive::build`, after every generated tile and before `region`.** `build` gains
  `first: bool` (the caller passes `state.first_dive_fixed`; the bench and `start` pass what they
  hold). For each vault that applies, in key order: if `chance < 100`, roll it on the map stream;
  draw one of 8 orientations (4 turns × mirror) and up to `SITE_TRIES` (40, a constant in
  `vault.rs`) top-left corners in bounds, all on the map stream; the first that fits is stamped,
  and none fitting drops the vault for that floor. Why last: the generator's and terrain's draws
  stay as they were, so only a floor that gets a vault changes, and a floor with none is the same
  floor as before this plan.
- **A site fits when**, with the vault stamped: its footprint is at least `VAULT_CLEARANCE` (6)
  from the arrival and the stairs down and overlaps no earlier vault; its way in is reached from
  the arrival; and the stairs down are reached from the arrival. For `Aside` the stairs must be
  reached *without stepping on the footprint*: a vault is always a choice. For `OnTheWay` the
  shortest walk from arrival to stairs (unweighted, through `Tile::is_open`) must pass within 2
  tiles of one of the vault's things: every first dive walks past it. Reachability is a plain
  flood fill in `vault.rs`, no RNG.
- **What a floor knows about its vaults.** `Floor.vaults: Vec<Placed>` (`key`, the footprint's
  tiles, its things as `(tile, Thing)`); `dive::enter` moves them into `GameState.vaults`, saved
  (`SAVE_VERSION` bumps) and cleared on every floor change. Why saved: encounters and tests read
  it after load, and a later telling of a place may.
- **Things before encounters.** `populate` spawns every placed vault's things first (through
  `GameState::spawn`, on the spawn stream only if a blueprint's spawn draws), then encounters as
  now; an encounter's anchor and members never stand on a vault's footprint. Why: a vault is
  arranged by hand, and a goblin pack wandered into it would spoil the picture.
- **The rope is a tile that climbs home** (the owner's call). `Tile::Rope` (`|`): walked and seen
  through like floor, and `Ascend` on it does what it does on stairs up: home to camp, which is
  coming home (the phase turns, `first_dive_fixed` clears). Only a vault lays it, and only the
  one-armed man's vault does, so it exists only on a first dive. Why: his true line is "Follow it
  and you find the way back up"; it is how he got out with one arm, and it means a first life is
  never trapped two floors from home. The GDD's "between landings the only way is down" keeps
  this one authored exception. Auto-explore and travel treat it as they treat stairs up.
- **Ordinary vaults in this plan are the Caves'**: a sleeping war party round something worth
  having, and a room taken or left (a dead-end room of good things whose way in passes a den).
  The guarded cache waits on `finds` (a cache is a find); the Castle's wait on `dungeon-identity`.
  Numbers are the owner's to tune; the bench reports.
- **Words.** A **vault** is a handmade layout stamped into a floor (glossary); not "room" (a
  room is the Castle generator's).

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, marked done here first;
the last runs it whole.

### 1. Vaults in data — open (development)

- Add `game/src/vault.rs`: `Vault { layout, things, dungeons, floors, phases, first_dive, chance,
  once, site }`, `Thing { blueprint, asleep }`, `FirstDive`, `Site`, `#[serde(deny_unknown_fields)]`,
  defaults as in Decisions; `vault::check` with every rule in Decisions.
- Load `data/vaults/*.ron` into `Blueprints::vaults()` the way dungeons load; no directory means
  none.
- Add one test vault under `fixtures/data/vaults/` (a 5×5 room with one thing) through
  `scripts/fixtures.sh`'s copy rules; `data/vaults/` starts empty (a `.gitkeep`).
- Tests: a good vault loads; each check refuses its case with its message (inline RON strings).
- Update `game/CLAUDE.md` (a `vault.rs` rule) and the `dungeon.rs` line that points at it.

Done when: the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 2. Stamping — open (development)

- If slice 1 is not done, stop and report.
- Add `first: bool` to `dive::build`; pass `state.first_dive_fixed` from `descend` and the new
  game, and what the bench holds from `balance`.
- In `vault.rs`: `applies(vault, dungeon_key, floor, phase, first, world_seed, dive)`,
  `orient(layout, n)` (8 orientations), `fits(..)` and `stamp(..)` as Decisions says, with
  `SITE_TRIES` and `VAULT_CLEARANCE` as named constants. Call them from `build` after
  `boulders`, before `region`.
- Add `Floor.vaults: Vec<Placed>` and `GameState.vaults` (saved; bump `SAVE_VERSION`), moved in
  `dive::enter`.
- `populate`: spawn vault things first (asleep ones with `Sleeps` get `Dozing`), then encounters;
  `Spot::candidates` and `gather` skip footprint tiles (pass the set in, keep them pure).
- Tests, on blueprints built inline with a test vault on a generated Caves-like floor:
  same seed, same floor and same vaults; a floor no vault applies to is tile-for-tile the floor
  the old `build` made (compare against `build` with no vaults loaded); over 200 seeds an `Aside`
  vault never stands on the shortest walk and the stairs stay reachable without its footprint,
  and an `OnTheWay` vault's thing is within 2 of it; `once` lands on exactly one floor of its range
  per dive; `Only` never appears when `first` is false, `Never` never when true; vault things
  spawn where the layout put them, asleep ones dozing; no encounter member stands on a footprint.
- Add to `properties.rs`' invariants: the stairs down are reachable from the arrival on every
  floor.

Done when: the tests pass, `cargo balance` shows `bench/report.*` unchanged (no vault in `data/`
yet), `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. The rope — open (development)

- If slice 2 is not done, stop and report.
- Add `Tile::Rope` (`map.rs`): open like floor (`Tile::is_open`), its layout character `|`.
- `command::reject_input`'s `Ascend` arm accepts `Tile::Rope` as it does `Tile::StairsUp`;
  `dive::ascend` logs "You climb the rope back to camp." in place of its stairs line when the
  player stands on a rope, beside the existing line.
- `explore`: the rope is a way up wherever stairs up are one.
- gui: draw it through the `add-ui` recipe and `docs/look.md`'s rules for terrain (a rope colour
  from the palette, never a new hue); `scripts/shots.sh --check`, `--update` the references
  this moves.
- The status line's "stairs underfoot" key hint (first-hour) also holds on a rope.
- Tests: `Ascend` on a rope goes home, turns the phase and clears `first_dive_fixed`; on floor
  with no rope or stairs it is refused as before; a save with a rope tile round-trips.

Done when: the tests pass, the shots are checked, `scripts/check.sh --changed` is green, the
slice is marked done and committed.

### 4. The Caves' first vaults — open (development)

- If slice 3 is not done, stop and report.
- Add `data/vaults/WarCamp.ron`: a goblin war party asleep round a fire pit (a brute and goblins,
  as the Caves' war party encounter lists them), with two or three things worth having among
  them, drawn from item blueprints that carry `Material` or are weapons above the floor's par;
  Caves, floors 3–9, `chance` 25, `Aside`.
- Add `data/vaults/TakeOrLeave.ron`: a dead-end room of three good things whose one way in passes
  a rat den (asleep), behind rubble; Caves, floors 2–9, `chance` 20, `Aside`.
- Mark both files' numbers `// [Claude] draft`: the owner tunes them.
- Run `cargo balance`; commit `bench/report.*` and list in the report what moved.
- Update the GDD's Terrain "vaults" line to "**Now:**" what is built, and the roadmap's `vaults`
  entry to built; check `docs/glossary.md`'s **vault** entry still fits.

Done when: both vaults load and are placed on some floors over the bench's seeds,
`bench/report.*` is committed, `scripts/check.sh` (whole) is green, the slice is marked done and
committed.

## Out of scope

- The one-armed man's two vaults, what took the arm and the first sign: `first-hour` slice 6.
- The guarded cache (waits on `finds`), the Castle's vaults (waits on `dungeon-identity`), vaults
  for a dungeon's bottom (`bottoms`).
- Vaults that change by phase beyond `phases` filtering, or react to terrain (`terrain-reactions`).
- Vault-to-vault structure (a vault naming another), vaults bigger than 20×20, whole hand-made
  floors.
- A rope as a find the player carries and ties (`finds`' "a rope down a chasm").
- Telling a vault's story on arrival.

## Connections

**Reads**
- dives: `dive::build` passes the dungeon, depth, dive and `first_dive_fixed` to `vault::applies`,
  and stamps after the generator's tiles and the stairs it placed
- phases: `Vault.phases` is filtered by the dive's phase in `vault::applies`
- encounters: a vault thing with `asleep` and `Sleeps` starts `Dozing`, as an asleep encounter's
  member does

**Read by**
- encounters: `Spot::candidates` and `gather` skip `GameState.vaults` footprints in `populate`
- dives: `Tile::Rope` is accepted for `Ascend` in `command::reject_input`, so a rope ends the dive
  and turns the phase as a way-landing does

## Relations
- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[encounters]]
- builds_on [[first-hour]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[0005-rng-streams]]
- builds_on [[0008-save-games]]
- builds_on [[0009-zones-and-camera]]
- relates_to [[roadmap]]
- relates_to [[dives]]
