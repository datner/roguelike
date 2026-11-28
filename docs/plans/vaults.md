---
permalink: roguelike/plans/vaults
title: vaults
type: note
status: open
open_slices: 4
---

# Plan: vaults — handmade set pieces stamped into rolled floors
Summary: Small handmade layouts in `data/vaults/`, each with its creatures and things, are stamped into a floor by a shared rarity roller (a rarity first, then a vault within it by weight) among those whose depth and phase fit, aside from or on the way to the stairs; the one-armed man's rope is a vault tile that climbs home.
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
- **Rarity is rolled before the thing** (the owner's call), by a roller shared with what comes
  after vaults (`finds`' drops, item scatter). `data/rarity.ron` lists the rarities, rarest
  first, each with its odds in percent: `[(name: "rare", odds: 5), (name: "uncommon", odds: 20),
  (name: "common", odds: 75)]` (numbers `// [Claude] draft`). Checked at load: at least one,
  names unique, odds above 0, summing to 100. A rollable entry names its `rarity` (default the
  last, most common) and a `weight` (default 1).
  - **One draw picks the rarity**: 0..100 against the bands, rarest first, so each rarity's odds
    are exactly its number. Why one draw and not a check per rarity: checked one by one, the
    uncommon's real odds would be its number times what the rare left over.
  - **A second draw picks the entry** among that rarity's entries that apply here, by weight.
    Why: adding a common vault never makes a rare one rarer, and weight tunes within a rarity.
  - **An empty rarity falls to the next commoner one**, never to a rarer one; with none left,
    nothing. Why: a rare vault only allowed from floor 6 must not leave floors 1–5 empty; the
    rare odds are an upper bound, and the commoner rarities take up what is left.
  - `game/src/rarity.rs`: `Rarities` (the table, in `Blueprints`, content without the file gets
    a single `common` at 100) and `roll<'a, T>(rarities, entries: &'a [T], rarity_of, weight_of,
    rng) -> Option<&'a T>`, generic so items reuse it; it draws only from the `rng` it is given.
  - Glossary: **rarity** (common, uncommon, rare). Not "tier", which is a slice's.
- **When a floor gets one.** The dungeon says how many: `Dungeon.vaults: u32` (default 0), the
  rolls a floor makes. Each roll goes through the roller over the vaults that apply here and are
  not yet on this floor; a roll that finds no site places nothing. A vault applies by (all
  default to "any"):
  - `dungeons: ["Caves"]` (empty: every dungeon);
  - `floors: (from, to)` inclusive depths (default `(1, 999)`);
  - `phases: [..]` as `Encounter.phases`, filtered by the dive's phase;
  - and carries `rarity`, `weight`, and `site: Aside | OnTheWay` (default `Aside`), below.
- **The first dive is code, not data** (the owner's call). The format knows nothing of the first
  dive. `vault::FIRST_DIVE: [&str; 2] = ["LostArm", "FirstSign"]` names the one-armed man's two
  vaults; their files carry only `layout`, `things` and `site`, and no condition of theirs is
  read. They are never rolled as ordinary vaults. While `first_dive_fixed` holds, each is stamped
  on exactly one floor above the dungeon's first way-landing (`Dungeon::is_landing`), that floor
  picked by `floor_seed(world, dungeon, phase, dive, 0)` modulo the count of such floors, so no
  stream draws and every floor of the dive agrees without seeing the others; with no such floor,
  or no such file, nothing is placed. Why: the first dive is one authored scene, not a feature a
  vault opts into; a data flag for it would be read by two files and mean nothing elsewhere.
  Mods that want another first dive edit those two files or the code.
- **Checked at load** (`vault::check`, errors as `BlueprintError` like `dungeon::check`): the
  layout is a non-empty rectangle of at most 20×20; every character is a tile character or a key
  of `things`; every `things` blueprint exists; `floors.0 >= 1` and `from <= to`; `rarity` is
  in `data/rarity.ron`; `weight` above 0; every dungeon named exists; at least one walkable tile on the layout's border (its way
  in).
- **Stamped in `dive::build`, after every generated tile and before `region`.** `build` gains
  `first: bool` (the caller passes `state.first_dive_fixed`; the bench and `start` pass what they
  hold). The first dive's vaults go first, when `first` holds and this is their floor; then the
  dungeon's `vaults` rolls, each through `rarity::roll` on the map stream; for each vault placed,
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

### 1. Rarity, and vaults in data — open (development)

- Add `game/src/rarity.rs` and `data/rarity.ron` as Decisions says (`Rarities`, its load check,
  `roll`), loaded into `Blueprints`; copy the file to `fixtures/data/`.
- Tests for `roll`, with tables and entries of the test's own over many seeded draws: each
  rarity is picked at its odds within a tolerance; adding entries to one rarity leaves the
  others' rates unchanged; weights split a rarity as given; an empty rarity falls to the next
  commoner one and never to a rarer one; nothing applicable gives `None`; same seed, same picks.
- Add `game/src/vault.rs`: `Vault { layout, things, dungeons, floors, phases, rarity, weight,
  site }`, `Thing { blueprint, asleep }`, `Site`, `FIRST_DIVE`, `#[serde(deny_unknown_fields)]`,
  defaults as in Decisions; `vault::check` with every rule in Decisions. Add `Dungeon.vaults`
  (`serde(default)`).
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
- In `vault.rs`: `applies(vault, dungeon_key, floor, phase)` for ordinary vaults,
  `first_dive_floor(dungeon, world_seed, dungeon_key, phase, dive, index)` for `FIRST_DIVE`'s,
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
  and an `OnTheWay` vault's thing is within 2 of it; with `first`, each `FIRST_DIVE` vault lands on
  exactly one floor above the first way-landing per dive, and without it on none, nor is it ever
  rolled as an ordinary vault; vault things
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
  Caves, floors 3–9, `uncommon`, `Aside`.
- Add `data/vaults/TakeOrLeave.ron`: a dead-end room of three good things whose one way in passes
  a rat den (asleep), behind rubble; Caves, floors 2–9, `common`, `Aside`.
- Give `data/dungeons/Caves.ron` `vaults: 1`.
- Mark the new numbers (`vaults`, rarities, `data/rarity.ron`'s odds) `// [Claude] draft`: the
  owner tunes them.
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
- Moving item scatter (`Dungeon.items`) or encounters onto `rarity::roll`: `finds` decides how
  drops roll, on this roller.
- Rarity odds that shift with depth or phase.

## Connections

**Reads**
- dives: `dive::build` passes the dungeon and depth to `vault::applies`, and `first_dive_fixed`
  and the dive to `vault::first_dive_floor`, and stamps after the generator's tiles and the
  stairs it placed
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
