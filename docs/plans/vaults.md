---
permalink: roguelike/plans/vaults
title: vaults
type: plan
status: done
open_slices: 0
---

# Plan: vaults — handmade set pieces stamped into rolled floors
Summary: Small handmade layouts in `data/vaults/`, each with its creatures and things, are stamped into a floor by a shared rarity roller (a rarity first, then a vault within it by weight) among those whose depth and phase fit, aside from or on the way to the stairs; the one-armed man's rope is a vault tile that climbs home.
Read first: `docs/gdd.md` (Terrain, The first dive, Dives), `docs/plans/encounters.md` (Decisions),
`docs/plans/first-hour.md` (Decisions, slices 6–8), ADR 0004 (content is data), ADR 0005 (streams),
ADR 0008 (saves), ADR 0009 (zones), `game/CLAUDE.md` (`dive.rs`, `dungeon.rs`, `camp.rs`).

## Goal

A rolled floor never says that someone was here before, or that this room is a choice. A vault
does: a sleeping war party round something worth having, a room you can take or leave, the place
where the one-armed man lost his arm. Vaults are data like encounters: a picture of a few tiles,
what stands on them, and when a floor gets one. This plan builds the format, the stamping and the
rope, and the first ordinary Caves vaults; `first-hour` slice 7 then writes his two vaults in it.

## Decisions

- [decision] **One file a vault**, `data/vaults/<Key>.ron`, known by its stem, loaded like dungeons (`dungeon::read_dir`'s shape) into `Blueprints::vaults()` (a `BTreeMap`, so data order is key order). New module `game/src/vault.rs` holds the type, its check and its stamping; `dive.rs` calls it. Content with no `data/vaults/` has no vaults.
- [decision] **The picture is a layout of fixed characters**, as camp's is: `#` wall, `.` floor, `+` door, `:` chasm, `~` deep water, `"` grass, `,` rubble, `0` boulder, `|` rope (below), and a space for "keep what the generator laid". Any other character is a key into `things`: what stands there, on floor: `things: { 'g': (blueprint: "Goblin", asleep: true), '$': (blueprint: "...") }`. `asleep` (default false) makes a member with `Sleeps` start `Dozing`, as `Encounter.asleep` does. Why fixed tile characters: they are the gui's own glyphs, so a vault reads in its file as it will look.
- [decision] **Rarity is rolled before the thing** (the owner's call), by a roller shared with what comes after vaults (`finds`' drops, item scatter). `data/rarity.ron` lists the rarities, rarest first, each with its odds in percent: `[(name: "rare", odds: 5), (name: "uncommon", odds: 20), (name: "common", odds: 75)]` (numbers `// [Claude] draft`). Checked at load: at least one, names unique, odds above 0, summing to 100. A rollable entry names its `rarity` (default the last, most common) and a `weight` (default 1).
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
- [decision] **When a floor gets one.** The dungeon says how many: `Dungeon.vaults: u32` (default 0), the rolls a floor makes. Each roll goes through the roller over the vaults that apply here and are not yet on this floor; a roll that finds no site places nothing. A vault applies by (all default to "any"):
  - `dungeons: ["Caves"]` (empty: every dungeon);
  - `floors: (from, to)` inclusive depths (default `(1, 999)`);
  - `phases: [..]` as `Encounter.phases`, filtered by the dive's phase;
  - and carries `rarity`, `weight`, and `site: Aside | OnTheWay` (default `Aside`), below.
- [decision] **The first dive is code, not data** (the owner's call). The format knows nothing of the first dive. `vault::FIRST_DIVE: [&str; 2] = ["LostArm", "FirstSign"]` names the one-armed man's two vaults; their files carry only `layout`, `things` and `site`, and no condition of theirs is read. They are never rolled as ordinary vaults. While `first_dive_fixed` holds, each is stamped on exactly one floor above the dungeon's first way-landing (`Dungeon::is_landing`), that floor picked by `mix(floor_seed(world, dungeon, phase, dive, 1), index)` (`index` the vault's place in `FIRST_DIVE`; `floor_seed`'s floor 0 is floor 1's seed) modulo the count of such floors, so no stream draws and every floor of the dive agrees without seeing the others; with no such floor, or no such file, nothing is placed.
- [why] The first dive is code, not data, because the first dive is one authored scene, not a feature a vault opts into; a data flag for it would be read by two files and mean nothing elsewhere. Mods that want another first dive edit those two files or the code.
- [decision] **Checked at load** (`vault::check`, errors as `BlueprintError` like `dungeon::check`): the layout is a non-empty rectangle of at most 20×20; every character is a tile character or a key of `things`; every `things` blueprint exists; `floors.0 >= 1` and `from <= to`; `rarity` is in `data/rarity.ron`; `weight` above 0; every dungeon named exists; at least one walkable tile on the layout's border (its way in).
- [decision] **Stamped in `dive::build`, after every generated tile and before `region`.** `build` gains `stamp: Option<&Stamp>`: the content's vaults and rarities, and `first` (`descend` passes `state.first_dive_fixed`, which the bench clears with `lift_first_dive`; a new game with no camp passes false, since only a camp has a first dive); tests that build bare floors pass `None`. The first dive's vaults go first, when `first` holds and this is their floor; then the dungeon's `vaults` rolls, each through `rarity::roll` on the map stream; for each vault placed, draw one of 8 orientations (4 turns × mirror) and up to `SITE_TRIES` (40, a constant in `vault.rs`) top-left corners in bounds, all on the map stream; the first that fits is stamped, and none fitting drops the vault for that floor; a first-dive vault is never dropped for that: it then tries every corner in rows, drawing nothing, and takes the first that fits (terrain-look's larger shapes left seed 12 under the nudge without a site in 40 draws). Why last: the generator's and terrain's draws stay as they were, so only a floor that gets a vault changes, and a floor with none is the same floor as before this plan.
- [decision] **A site fits when**, with the vault stamped: its footprint is at least `VAULT_CLEARANCE` (6) from the arrival and the stairs down and overlaps no earlier vault; its way in is reached from the arrival; and the stairs down are reached from the arrival. For `Aside` the stairs must be reached *without stepping on the footprint*: a vault is always a choice. For `OnTheWay` the shortest walk from arrival to stairs (unweighted, through `Tile::is_open`) must pass within 2 tiles of one of the vault's things: every first dive walks past it. Reachability is a plain flood fill in `vault.rs`, no RNG.
- [decision] **What a floor knows about its vaults.** `Floor.vaults: Vec<Placed>` (`key`, the footprint's tiles, its things as `(tile, Thing)`); `dive::enter` moves them into `GameState.vaults`, saved (`SAVE_VERSION` bumps) and cleared on every floor change. Why saved: encounters and tests read it after load, and a later telling of a place may.
- [decision] **Things before encounters.** `populate` spawns every placed vault's things first (through `GameState::spawn`, on the spawn stream only if a blueprint's spawn draws), then encounters as now; an encounter's anchor and members never stand on a vault's footprint (`GameState::place` counts footprint tiles as occupied, so `Spot::candidates` and `gather` stay as they are). The footprint is every tile the layout lays, spaces (kept tiles) excluded.
- [why] Things spawn before encounters because a vault is arranged by hand, and a goblin pack wandered into it would spoil the picture.
- [decision] **The rope is a tile that climbs home** (the owner's call). `Tile::Rope` (`|`): walked and seen through like floor, and `Ascend` on it does what it does on stairs up: home to camp, which is coming home (the phase turns, `first_dive_fixed` clears). Only a vault lays it, and only the one-armed man's vault does, so it exists only on a first dive.
- [why] The rope climbs home because his true line is "Follow it and you find the way back up"; it is how he got out with one arm, and it means a first life is never trapped two floors from home. The GDD's "between landings the only way is down" keeps this one authored exception. Auto-explore never heads for stairs up, so it leaves the rope alone too; the status line's climb prompt (`view.rs`' `stairs_up`) holds on it.
- [decision] **Ordinary vaults in this plan are the Caves'**: a sleeping war party round something worth having, and a room taken or left (a dead-end room of good things whose way in passes a den). The guarded cache waits on `finds` (a cache is a find); the Castle's wait on `dungeon-identity`. Numbers are the owner's to tune; the bench reports.
- [decision] **Words.** A **vault** is a handmade layout stamped into a floor (glossary); not "room" (a room is the Castle generator's).

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, marked done here first;
the last runs it whole.

Sites below were found by query on 2026-11-28 (`497056f`). If a named line has moved, find it by
the code quoted beside it, not by the number.

### 1. Rarity — done (mechanical)

- Add `game/src/rarity.rs` (`mod rarity;` in `lib.rs`, `pub use rarity::{Rarities, Rarity};`
  beside the other content types), with this API; bodies below:

  ```rust
  /// One rarity: its name and its odds in percent (docs/plans/vaults.md).
  #[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
  #[serde(deny_unknown_fields)]
  pub struct Rarity { pub name: String, pub odds: u32 }

  /// The rarities, rarest first, their odds summing to 100.
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub struct Rarities(Vec<Rarity>);

  impl Default for Rarities // one `common` at 100: content without `data/rarity.ron`
  impl Rarities {
      pub(crate) fn new(list: Vec<Rarity>) -> Result<Self, BlueprintError>
      pub fn all(&self) -> &[Rarity]
      pub fn knows(&self, name: &str) -> bool
      /// The last, most common: what an entry that names none has.
      pub fn commonest(&self) -> &str
  }
  /// Reads `data/rarity.ron`; content without one has `Rarities::default()`.
  pub(crate) fn read(data: &Path) -> Result<Rarities, BlueprintError> // `hint::read`'s shape
  pub(crate) fn roll<'a, T>(
      rarities: &Rarities,
      entries: &'a [T],
      rarity_of: impl Fn(&T) -> &str,
      weight_of: impl Fn(&T) -> u32,
      rng: &mut Pcg64,
  ) -> Option<&'a T>
  ```

- `Rarities::new` refuses, in this order, with `BlueprintError::BadRarity(String)` (a new variant
  beside `BadDungeon` at `blueprint.rs:325`, displayed `"rarity.ron: {why}"` in the `Display` arm
  beside `BadDungeon`'s at `blueprint.rs:371`): an empty list, `"lists no rarity"`; a name twice,
  `"{name:?} is listed twice"`; odds 0, `"{name:?} has odds 0"`; a sum other than 100, `"the odds
  sum to {sum}, not 100"`.
- `roll`'s body, in order: draw `band = rng.random_range(0..100u32)`; walk the rarities rarest
  first adding up odds, and start at the first whose running sum exceeds `band`; from there toward
  the commonest, take the first rarity with entries whose `rarity_of` is its name; draw
  `rng.random_range(0..total)` over their summed `weight_of` and return the entry that draw falls
  in, in slice order. No rarity with entries: `None`, with no second draw.
- `Blueprints` (`blueprint.rs`): add `rarities: crate::rarity::Rarities` after `hints` (line 251;
  `Blueprints` derives `Default`, so `Rarities`' default fills it), `pub fn rarities(&self) ->
  &Rarities`, and `pub fn with_rarities(mut self, rarities: Rarities) -> Self` beside
  `with_hints` (line 863). In `load_content` add `.with_rarities(crate::rarity::read(data)?)`
  on the line after `.with_dungeons(dungeon::read_dir(&data.join("dungeons"))?)?` (line 477).
- Add `data/rarity.ron`, a list as in Decisions: `rare` 5, `uncommon` 20, `common` 75, each line
  marked `// [Claude] draft`. Leave `fixtures/data/` alone: it loads without the file.
- Tests in `rarity.rs` (`mod tests`), each on the table `rare` 10, `uncommon` 30, `common` 60
  unless named, with entries `(rarity, weight, name)` tuples of the test's own, the rng
  `Pcg64::new(7, crate::rng::stream::MAP)`, and 10 000 rolls:
  - `each_rarity_comes_at_its_odds`: one entry each; each rarity's count is within 200 of 100 ×
    its odds.
  - `more_entries_in_one_rarity_leave_the_others_alone`: one common entry, then five, on two rngs
    of the same seed; the rare and uncommon counts are exactly equal across the two runs.
  - `weights_split_a_rarity`: table `common` 100 alone, entries weighted 1 and 3; the second's
    count is within 200 of 7 500.
  - `an_empty_rarity_falls_to_the_next_commoner`: no uncommon entry; rare within 200 of 1 000,
    common within 200 of 9 000.
  - `an_empty_rarity_never_falls_to_a_rarer`: only a rare entry; it comes within 200 of 1 000
    times and every other roll is `None`.
  - `nothing_to_roll_is_none`: an empty slice gives `None`.
  - `the_same_seed_rolls_the_same`: 100 rolls on two rngs of the same seed give equal names.
  - `a_bad_table_is_refused`: each refusal above, from `Rarities::new`, its error's text
    containing its message.
  - `no_file_means_one_common`: `read(Path::new("no/such/dir"))` equals `Rarities::default()`.

Done when: `cargo test -p game rarity` passes, `scripts/check.sh --changed` is green, the slice is
marked done and committed.

### 2. The rope — done (mechanical)

- Add the variant last in `Tile` (`map.rs:39`, after `Boulder`):

  ```rust
  /// A rope (`|`): walked and seen through like floor; `Ascend` on it climbs
  /// home as stairs up do. Only a vault lays one (docs/plans/vaults.md).
  Rope,
  ```

- `Tile::is_open` (`map.rs:45`): add `| Tile::Rope` after `| Tile::Workbench`.
- The one exhaustive match on `Tile`, the glyphs in `state.rs:735`: add
  `Tile::Rope => ('|', Rgb(170, 120, 60)),` after the `Tile::Boulder` arm. Why the door's
  brown: a rope is fibre as a door is wood, and `docs/look.md` adds no hue for terrain.
- `view.rs:46`: `stairs_up: tile == Some(&crate::map::Tile::StairsUp),` becomes
  `stairs_up: matches!(tile, Some(crate::map::Tile::StairsUp | crate::map::Tile::Rope)),` (the
  status line's climb prompt, `front/src/prompt.rs:59`, reads it).
- `command::reject_input` (`command.rs:619`): the `on_stairs` closure becomes
  `|at| { let here = state.map.get(at.x, at.y); here == Some(&stairs) || (stairs ==
  Tile::StairsUp && here == Some(&Tile::Rope)) }`.
- `dive::ascend` (`dive.rs:501`): before its `enter(..)` call, read `let on_rope =
  state.world.get::<&Position>(actor).is_ok_and(|at| state.map.get(at.x, at.y) ==
  Some(&Tile::Rope));`; replace `state.log.push("You climb back to camp.");` with
  `state.log.push(if on_rope { "You climb the rope back to camp." } else { "You climb back to
  camp." });`.
- Tests:
  - `a_rope_climbs_home` (`camp.rs` `mod tests`): `at_entrance(shipped(), &fixed.dungeon, &[])`
    (`fixed` read as `a_first_character_is_held_to_the_first_dive_until_they_come_home` reads it),
    `take_turn(.., PlayerAction::Descend)`, then `state.map.set` the player's tile to `Tile::Rope`
    and `take_turn(.., PlayerAction::Ascend)`; `state.place == Place::Camp`,
    `!state.first_dive_fixed`, and `state.log.recent_with_kind(50)` holds "You climb the rope back
    to camp.".
  - `a_rope_is_open_ground` (`map.rs` tests): `Tile::is_open(Some(&Tile::Rope))`.
  - `a_rope_tile_survives_a_round_trip` (`save.rs` `mod tests`): `new_game(1)`, set one tile to
    `Tile::Rope`; `reload(&state, data_blueprints().with_camp(None)).map == state.map`.
- Run `scripts/shots.sh --check`; no reference should move (no map has a rope yet). If one does,
  stop and report.

Done when: `cargo test -p game rope` passes, `scripts/shots.sh --check` is clean,
`scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. Vaults in data — done (mechanical)

- If slices 1 and 2 are not done, stop and report.
- Make `dungeon::read_dir` (`dungeon.rs:330`) generic, body unchanged:
  `pub(crate) fn read_dir<T: serde::de::DeserializeOwned>(dir: &Path) -> Result<BTreeMap<String,
  T>, BlueprintError>`. Its one caller (`blueprint.rs:477`) infers `Dungeon`.
- Add `Dungeon.vaults`, after `items` (`dungeon.rs:55`):
  `/// Vaults rolled on each floor (docs/plans/vaults.md). #[serde(default)] pub vaults: u32,`.
  Every `Dungeon { .. }` literal without a `..` base that the LSP then reports missing a field
  (`dungeon.rs:411`, `test_dungeon`, at least) gains `vaults: 0,`.
- Add `game/src/vault.rs` (`mod vault;`, `pub use vault::{Site, Thing, Vault};`):

  ```rust
  #[derive(Debug, Clone, PartialEq, Deserialize)]
  #[serde(deny_unknown_fields)]
  pub struct Vault {
      pub layout: Vec<String>,
      #[serde(default)] pub things: BTreeMap<char, Thing>,
      #[serde(default)] pub dungeons: Vec<String>,
      #[serde(default = "any_floor")] pub floors: (u32, u32), // (1, 999)
      #[serde(default)] pub phases: Vec<String>,
      #[serde(default)] pub rarity: Option<String>, // None: `Rarities::commonest`
      #[serde(default = "one")] pub weight: u32,
      #[serde(default)] pub site: Site,
  }
  #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
  #[serde(deny_unknown_fields)]
  pub struct Thing { pub blueprint: String, #[serde(default)] pub asleep: bool }
  #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
  pub enum Site { #[default] Aside, OnTheWay }

  /// The one-armed man's vaults, placed by code on a first dive (Decisions).
  pub const FIRST_DIVE: [&str; 2] = ["LostArm", "FirstSign"];
  pub const MAX_SIDE: usize = 20;

  /// What a layout character lays.
  pub(crate) enum Mark { Keep, Tile(Tile), Thing(char) }
  /// ' ' Keep; '#' Wall, '.' Floor, '+' Door, ':' Chasm, '~' DeepWater, '"' Grass,
  /// ',' Rubble, '0' Boulder, '|' Rope; anything else Thing(ch).
  pub(crate) fn mark(ch: char) -> Mark
  pub(crate) fn check(key: &str, vault: &Vault, blueprints: &Blueprints) -> Result<(), BlueprintError>
  /// `data/vaults/*.ron` when the directory exists, else none.
  pub(crate) fn read(data: &Path) -> Result<BTreeMap<String, Vault>, BlueprintError>
  ```

- `check` refuses with `BlueprintError::BadVault { vault: String, why: String }` (a new variant
  beside `BadDungeon`, displayed `"vault {vault:?}: {why}"`), in this order:
  1. no rows or an empty first row: `"the layout is empty"`;
  2. a row of another length: `"every row of the layout must be as long as the first"`;
  3. more than `MAX_SIDE` rows or columns: `"the layout is larger than 20×20"`;
  4. a `Mark::Thing(ch)` not a key of `things`: `"{ch:?} is neither a tile nor a key of things"`;
  5. a `things` key whose `mark` is not `Mark::Thing`: `"{ch:?} is a tile and cannot be a key of
     things"`;
  6. a `Thing.blueprint` with `blueprints.id(..)` `None`: `"things names unknown blueprint
     {name:?}"`;
  7. `floors.0 == 0 || floors.0 > floors.1`: `"floors must start at 1 and not end before they
     start"`;
  8. a `rarity` that `!blueprints.rarities().knows(..)`: `"rarity {r:?} is not in rarity.ron"`;
  9. `weight == 0`: `"weight must be above 0"`;
  10. a `dungeons` entry with `blueprints.dungeon(..)` `None`: `"names unknown dungeon {d:?}"`;
  11. no border cell whose mark is a `Mark::Thing` or a `Mark::Tile(t)` with
      `Tile::is_open(Some(&t))`: `"no way in: no open tile on the layout's border"` (a space does
      not count: what the generator keeps there is unknown).
- `Blueprints`: add `vaults: BTreeMap<String, crate::vault::Vault>` beside `rarities`, `pub fn
  vaults(&self) -> &BTreeMap<String, Vault>`, and `pub fn with_vaults(mut self, vaults) ->
  Result<Self, BlueprintError>` checking each as `with_dungeons` does (`blueprint.rs:997`). In
  `load_content` add `.with_vaults(crate::vault::read(data)?)?` on the line after
  `.with_rarities(..)`. Why there: `check` reads dungeons and rarities.
- Add `data/vaults/.gitkeep`; nothing else under `data/vaults/` yet. Leave `fixtures/data/` alone.
- Tests in `vault.rs` `mod tests`, on `crate::state::tests::test_blueprints()` (it has blueprints
  `Goblin` and `Bone` and dungeon `Test`) and RON strings parsed with `ron_options()`. The good
  vault: `(layout: ["###", "#g.", "###"], things: {'g': (blueprint: "Goblin", asleep: true)},
  dungeons: ["Test"])`:
  - `a_good_vault_passes_its_check`: `check` is `Ok`; its defaults read back as `floors (1, 999)`,
    `weight 1`, `Site::Aside`, `rarity None`.
  - `a_bad_vault_is_refused`: one case for each of the 11 rules, each the good vault with one
    field changed; the error's text contains the rule's message.
  - `marks_read_as_the_tiles_they_draw`: `mark` of each of the ten tile characters gives its
    tile (space `Keep`), and `'g'` gives `Thing('g')`.
  - `no_vault_directory_means_none`: `read(Path::new("no/such/dir"))` is an empty map.
- Docs: in `game/CLAUDE.md` add after the `dungeon.rs` rule: "`vault.rs` — vaults are data
  (`data/vaults/<Key>.ron`, checked at load by `vault::check`); the first dive's two are named
  by `FIRST_DIVE` in code and never rolled; a vault's layout characters are `mark`'s, nowhere
  else." and `rarity.rs` — "`rarity.rs` — every rarity roll goes through `rarity::roll` on the
  caller's stream; rarities are data (`data/rarity.ron`)."

Done when: `cargo test -p game vault` passes, `scripts/check.sh --changed` is green, the slice is
marked done and committed.

### 4. Floors carry their vaults — done (development)

- If slice 3 is not done, stop and report.
- `vault.rs`: add

  ```rust
  /// A vault as stamped on this floor (saved in `GameState.vaults`).
  #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
  pub struct Placed {
      pub key: String,
      /// Every tile the layout laid, kept tiles excluded.
      pub footprint: Vec<(i32, i32)>,
      pub things: Vec<((i32, i32), Thing)>,
  }
  ```

  and in `dive.rs`, beside `Floor`:

  ```rust
  /// What `build` may stamp: the content's vaults and rarities, and whether
  /// the first dive's two are due (`GameState.first_dive_fixed`).
  pub(crate) struct Stamp<'a> {
      pub vaults: &'a BTreeMap<String, crate::vault::Vault>,
      pub rarities: &'a crate::rarity::Rarities,
      pub first: bool,
  }
  ```

- `dive::build` (`dive.rs:133`) gains a last parameter `_stamp: Option<&Stamp<'_>>` (unused until
  slice 5). Rewrite its 14 test calls in one go:
  `ast-grep run -l rust -p 'build($A, $B, $C, $D, $E, $F)' -r 'build($A, $B, $C, $D, $E, $F, None)' -U game/src/dive.rs`
  (lines 718, 740, 741, 759, 771, 786, 821, 823, 842, 847, 849, 884, 889, 891 as of now; line
  468 is `descend`'s, rewritten next by hand).
- `descend` (`dive.rs:468`): `let next = build(state.seed, &found, &dungeon, &phase, dive, floor,
  Some(&Stamp { vaults: state.blueprints.vaults(), rarities: state.blueprints.rarities(), first:
  state.first_dive_fixed }));`.
- `GameState::new`'s floor (`state.rs:303`): pass `Some(&crate::dive::Stamp { vaults:
  blueprints.vaults(), rarities: blueprints.rarities(), first: false })`.
- `Floor` (`dive.rs:117`) gains `pub vaults: Vec<crate::vault::Placed>`; its two literals
  (`dive.rs:187` in `build`, `dive.rs:333` in `camp_floor`) get `vaults: Vec::new()`.
- `GameState` gains `pub(crate) vaults: Vec<crate::vault::Placed>` after `first_dive_fixed`
  (`state.rs:204`), `vaults: Vec::new()` in its literal (`state.rs:599`). Save it: a field
  `vaults: Vec<crate::vault::Placed>` after `first_dive_fixed` in the save struct (`save.rs:154`),
  `vaults: state.vaults.clone(),` (`save.rs:382`) and `vaults: save.vaults,` (`save.rs:516`);
  `SAVE_VERSION` 90 → 91 (`save.rs:47`).
- `dive::enter` (`dive.rs:344`): after `state.place = place;` add `state.vaults = next.vaults;`.
- `GameState::place` (`state.rs:451`): `let occupied = self.occupied();` becomes `let mut occupied
  = self.occupied();` followed by `occupied.extend(self.vaults.iter().flat_map(|placed|
  placed.footprint.iter().copied()));` with the comment `// A vault is arranged by hand: no
  encounter stands in one (docs/plans/vaults.md).`
- `GameState::populate` (`state.rs:380`): before the `for encounter in ..` loop, spawn every
  placed thing:

  ```rust
  let things: Vec<_> = self.vaults.iter().flat_map(|placed| placed.things.clone()).collect();
  for ((x, y), thing) in things {
      let spawned = self.spawn(Spawn::blueprint(&thing.blueprint).at(x, y))?;
      if thing.asleep && self.world.satisfies::<&crate::entity::Sleeps>(spawned) {
          // Entity just spawned, so the insert cannot miss.
          let _ = self.world.insert_one(spawned, crate::entity::Dozing);
      }
  }
  ```

- Tests in `state.rs` `mod tests`, each from `GameState::new(3, test_blueprints())` (it starts on
  `Test` floor 1), with `state.vaults` set by hand, then `state.populate()`:
  - `a_placed_vaults_things_stand_where_it_put_them`: one `Placed` whose `things` puts a `Bone` on
    the first `Tile::Floor` (row-major) that is not the player's tile; after `populate` an entity
    named "bone" stands there.
  - `no_encounter_stands_in_a_vault`: one `Placed` whose `footprint` is every open tile with `x <
    map.width / 2` and no things; after `populate` no entity with `BlocksMovement` but the player
    stands on a footprint tile.
  - `vaults_survive_a_round_trip` (`save.rs` `mod tests`): `new_game(1)` with one `Placed` in
    `state.vaults`; `reload(&state, data_blueprints().with_camp(None)).vaults == state.vaults`.

Done when: `ast-grep run -l rust -p 'build($A, $B, $C, $D, $E, $F)' game/src/dive.rs` prints
nothing, the three tests pass, `scripts/check.sh --changed` is green, the slice is marked done
and committed.

### 5. Stamping — done (development)

- If slice 4 is not done, stop and report.
- In `vault.rs`, as Decisions says (When a floor gets one; The first dive is code; Stamped in
  `dive::build`; A site fits when), with constants `SITE_TRIES: usize = 40` and `VAULT_CLEARANCE:
  i32 = 6`:
  - `applies(vault: &Vault, dungeon_key: &str, floor: u32, phase: &str) -> bool`: `dungeons` empty
    or holds the key, `floors.0 <= floor <= floors.1`, `phases` empty or holds the phase.
  - `first_dive_floor(dungeon: &Dungeon, world_seed: u64, dungeon_key: &str, phase: &str, dive:
    u32, index: u64) -> Option<u32>`: the floors `1..` before the first `is_landing`; none gives
    `None`; else `1 + mix(floor_seed(world_seed, dungeon_key, phase, dive, 1), index) % count`.
  - `orient(layout: &[Vec<char>], n: u8) -> Vec<Vec<char>>`: `n % 4` quarter turns clockwise,
    mirrored left–right first when `n >= 4`.
  - `fits(..) -> bool` and `stamp(..) -> Placed`, and one `stamp_floor(map, rng, stamp, found,
    dungeon_key, phase, dive, floor, world_seed, arrival, stairs) -> Vec<Placed>` that `build`
    calls; reuse `dive.rs`' `reachable` and `zone::region` where they fit, and write the
    shortest walk (`OnTheWay`) as a breadth-first search over `Tile::is_open`.
- `dive::build`: rename `_stamp` to `stamp`; after the `boulders` block and before `region`, `let
  vaults = stamp.map(|stamp| vault::stamp_floor(..)).unwrap_or_default();`, and `vaults` into the
  `Floor`. Why `None` draws nothing: a test floor without vaults stays the floor it was.
- Tests in `vault.rs`, on blueprints built inline (a test vault keyed `"Test"`, the `Test`
  dungeon with `vaults: 1` and `floors: 9`, `landing_every: 3`, and `Rarities::default()`):
  - `orientations_turn_and_mirror`: a 2×3 layout's 8 orientations are the 8 expected arrays.
  - `a_floor_and_its_vaults_come_from_its_seed`: the same `build` twice gives equal maps and
    `vaults`.
  - `no_vault_leaves_the_floor_as_it_was`: `build(.., None)` and `build(.., Some(&Stamp {
    vaults: &BTreeMap::new(), .. }))` give equal maps, for 20 seeds.
  - `an_aside_vault_is_a_choice`: over 200 seeds, every floor with a placed `Aside` vault has its
    stairs down reached from the arrival without stepping on a footprint tile.
  - `an_on_the_way_vault_is_passed`: over 200 seeds, every placed `OnTheWay` vault has a thing
    within 2 tiles of the shortest walk from arrival to stairs.
  - `the_first_dives_vaults_land_once_above_the_first_landing`: with `first`, over 50 dives,
    each `FIRST_DIVE` key appears on exactly one of floors 1–2 and never below; without `first`,
    never; with `first` and the key also eligible as an ordinary vault, it still appears once.
  - `vault_things_and_sleepers_start_where_laid`: a vault with an inline blueprint that has
    `Sleeps`, `asleep: true`; after `descend` onto a floor holding it, that creature stands on its
    laid tile with `Dozing`.

Done when: the tests above pass, `cargo balance` leaves `bench/report.*` unchanged (no vault in
`data/` yet), `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 6. The Caves' first vaults — done (development)

- If slice 5 is not done, stop and report.
- Add `data/vaults/WarCamp.ron` as written (no fire-pit tile exists; the spoils lie among them):

  ```ron
  // A goblin war party asleep round its spoils (docs/plans/vaults.md).
  // [Claude] draft: the owner tunes the layout, the party and the spoils.
  (
      layout: [
          "#########",
          "#..,.,..#",
          "#g.f.b.g#",
          "....B....",
          "#g.h.f.g#",
          "#..,.,..#",
          "#########",
      ],
      things: {
          'g': (blueprint: "Goblin", asleep: true),
          'B': (blueprint: "GoblinBrute", asleep: true),
          'f': (blueprint: "Flint"),
          'b': (blueprint: "GoblinBone"),
          'h': (blueprint: "RatHide"),
      },
      dungeons: ["Caves"],
      floors: (3, 9), // [Claude] draft
      rarity: "uncommon", // [Claude] draft
      site: Aside,
  )
  ```

- Add `data/vaults/TakeOrLeave.ron`:

  ```ron
  // A dead-end room of good things whose one way in passes a rat den (docs/plans/vaults.md).
  // [Claude] draft: the owner tunes the layout and what lies in it.
  (
      layout: [
          "#########",
          "#f..h..b#",
          "#.......#",
          "####,####",
          "  #r,r#  ",
          "  #.r.#  ",
          "  #,.,#  ",
          "  ##.##  ",
      ],
      things: {
          'r': (blueprint: "Rat", asleep: true),
          'f': (blueprint: "Flint"),
          'h': (blueprint: "RatHide"),
          'b': (blueprint: "GoblinBone"),
      },
      dungeons: ["Caves"],
      floors: (2, 9), // [Claude] draft
      site: Aside,
  )
  ```

- `data/dungeons/Caves.ron`: add `vaults: 1, // [Claude] draft` after its `items: [..]` list
  (line 62 opens it).
- Test in `vault.rs`, `every_shipped_vault_finds_a_site`, on `testkit::data()`: for each vault not
  in `FIRST_DIVE`, each dungeon it names, and seeds 0..50, `build` floor `floors.0` with that
  dungeon's `vaults` set to 1 and a `Stamp` holding only this vault (its `rarity` set to `None`)
  and `Rarities::default()`; at least one floor's `vaults` holds it.
- Run `cargo balance`; commit `bench/report.*`; list in the report what moved.
- `docs/gdd.md:224`: `sleeping war party round something worth having. **Now:** planned.`
  becomes `sleeping war party round something worth having. **Now:** the Caves have the war
  party and a room taken or left, one roll a floor; the guarded cache waits on finds.`
- `docs/roadmap.md:219`: `` 4. `vaults` — handmade `` becomes `` 4. `vaults` — built: handmade ``.

Done when: `cargo test -p game every_shipped_vault_finds_a_site` passes, `bench/report.*` is
committed, `scripts/check.sh` (whole) is green, the slice is marked done and committed.

## Out of scope

- The one-armed man's two vaults, what took the arm and the first sign: `first-hour` slices 6–8.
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
