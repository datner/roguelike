---
title: bottoms
permalink: roguelike/plans/bottoms
type: plan
status: done
open_slices: 0
---

# Plan: bottoms

Summary: Every dungeon's bottom holds a guardian and a relic to bring home, different by phase, and camp names the guardian once the lineage has met it.

Read first: `docs/gdd.md` ("Dungeons", "Phases", "Endings" and the "Now:" lines), `docs/roadmap.md` (0.1, plan 2), ADR 0004 (content is data), ADR 0006 (time), ADR 0026 (legacy keeps names), `docs/plans/depth.md` (the bottom floor), `docs/plans/encounters.md` (how spawn entries are placed), `game/src/dungeon.rs`, `game/src/dive.rs`, `game/src/phase.rs`, `game/src/legacy.rs`.

## Goal

The bottom of every dungeon is worth reaching: a guardian stands on it, something lies behind it worth carrying home, and both change with the phase the dive is in. Today the bottom is a last floor with nothing on it (`dungeon::is_bottom` only places the stairs and logs a line), and the roadmap says this is the first thing in the game worth reaching.

It is also the first ending's groundwork (the GDD's "The first ending is simple: bring home what lies at any dungeon's bottom"): this plan makes the relic exist, makes bringing it home a recorded fact, and leaves turning it into an ending to the `endings` plan. Camp names the guardian before the dive only once the lineage has met it, so the chooser teaches what a bottom holds across lives.

## Decisions

- [decision] **A bottom's guardian and relic are ordinary spawn entries with a `bottom` flag.** `Encounter` and `Scatter` gain `bottom: bool` (default false), filtered as `phases` is; an entry with it places on the bottom only.
- [why] The placement, room choice, phase filter and determinism already exist in `GameState::populate`; a guardian needs no new engine, and the content decides who stands there (ADR 0004).
- [decision] **The guardian is a hostile creature, awake, one group of one; the relic is one scattered item on the same floor.**
- [why] A sleeping guardian is no guardian, and a relic in a locked vault would need a key the plan does not have.
- [decision] **Five new guardians and five relics, one of each per phase, the same in both dungeons.** Phases: Stillness, Embers, Rime, Tempest, Mire.
- [why] The owner's choice: each dungeon its own bottoms is twice the content to write and balance in 0.1.
- [decision] **The relic is an item part, `Relic { phase: String }`.** Picking it up is an ordinary pick-up; arriving at camp with it carried logs the homecoming and records it.
- [why] The phase is kept by name on the thing, so a relic from an Embers bottom still says so after the phase has turned.
- [decision] **A homecoming is saved on the character, `GameState.brought_home: Vec<String>`** (relic blueprint names, oldest first, each once), and copied to the lineage's `Record.brought_home`. No marker on the item.
- [why] The ending plan must read what was brought home after the dive; pushing only a new name already stops a second record.
- [decision] **Camp names a phase's guardian only once the lineage has met it.** Met guardians are blueprint names (`Made`, never the display `Name`) in `GameState.met_guardians`, carried to `Record`.
- [why] The GDD: "Camp names the guardian before you go, where lore knows it." Lore is what the lineage keeps (ADR 0026, names only).
- [decision] **The new `Record` fields are `#[serde(default)]` and `LINEAGE_VERSION` stays**, as `Record.hints` does.
- [decision] **Meeting a guardian is its own function, `bottom::meet`, beside `lore::sight`.** `sight` is Beast lore and compares display names.
- [decision] **`PhaseView` gains `guardian: Option<String>` and `relic: Option<String>`**, `None` until met or brought home, by this life or any record.
- [why] The chooser is in `front` and draws from `PhaseView`.
- [decision] **A dungeon with any `bottom` entry must have exactly one guardian and one relic for every phase, naming a creature and an item**, or it does not load. A dungeon with none loads as before.
- [why] A typo nine floors down would be found late; the "any" condition lets the engine land before the content.

## Slices

### 1. A bottom's own entries — done (mechanical)

Needs: none

Sites: `game/src/dungeon.rs:Encounter` (field), `game/src/dungeon.rs:Encounter::of` (literal), `game/src/dungeon.rs:Encounter::stands_on` (new), `game/src/dungeon.rs:Scatter` (field), `game/src/dungeon.rs:Scatter::stands_on` (new), `game/src/dungeon.rs:Dungeon::bottom_guardians` and `Dungeon::bottom_relics` (new), `game/src/dungeon.rs:check` (calls the new `check_bottoms`), `game/src/dungeon.rs:check_bottoms` (new), `game/src/dungeon.rs:tests::test_dungeon` (`Scatter` literal), `game/src/find.rs` the test closure `scatter` (`Scatter` literal, in the `tests` module near `use crate::dungeon::Scatter`), `game/src/state.rs:GameState::populate` (the encounter loop's filter and the `here` scatter filter), `game/src/telling/facts.rs:new_here` (its two encounter filters). No other `Encounter { .. }` or `Scatter { .. }` literal lists every field (the rest use `..Encounter::of(..)`).

- `Encounter` and `Scatter` each gain, after their last field, `/// Places on a dungeon's bottom floor only (docs/plans/bottoms.md); a bottom's guardian or relic.` `#[serde(default)] pub bottom: bool`. `Encounter::of` and the two `Scatter` literals set `bottom: false`. A RON entry without it is as before.
- Add `pub fn stands_on(&self, dungeon: &Dungeon, phase: &str, floor: u32) -> bool` to both `impl Encounter` and `impl Scatter`: `self.in_phase(phase) && (!self.bottom || dungeon.is_bottom(floor))`. It rolls nothing, so draw order is unchanged.
- In `GameState::populate`, replace `.filter(|e| e.in_phase(&phase))` on `dungeon.encounters` with `.filter(|e| e.stands_on(&dungeon, &phase, floor))` and `.filter(|scatter| scatter.in_phase(&phase))` on `dungeon.items` with `.filter(|scatter| scatter.stands_on(&dungeon, &phase, floor))`. Leave the fixtures filter as it is.
- In `new_here`, replace its two encounter `.filter`s with the one `.filter(|encounter| (1..floor).any(|above| encounter.stands_on(dungeon, phase, above) && encounter.on_floor(above) > 0))`, so a bottom guardian never counts as living on a floor above the bottom.
- Add to `impl Dungeon`: `pub fn bottom_guardians(&self, phase: &str) -> Vec<&str>` = the `lineup()` names of every encounter with `bottom && in_phase(phase)`, in file order; and `pub fn bottom_relics(&self, phase: &str) -> Vec<&str>` = the `blueprint` of every scatter with `bottom && in_phase(phase)` (one with `blueprint: None` is skipped), in file order. Neither reads `floor`.
- Add `fn check_bottoms(dungeon: &Dungeon, blueprints: &Blueprints) -> Result<(), String>` and call it at the end of `check` before `Ok(())` as `check_bottoms(dungeon, blueprints).map_err(bad)?`. Its cases, in order, each returning `Err` of a text:
  - no encounter and no scatter has `bottom`: `Ok(())` at once, so a dungeon with none loads as before;
  - a scatter with `bottom` and `blueprint: None`: "a bottom item must name its blueprint";
  - for each `phase` of `blueprints.phases()`: `bottom_guardians(&phase.key).len() != 1` gives `format!("phase {:?} needs exactly one bottom guardian, has {n}", phase.key)`, then `bottom_relics(&phase.key).len() != 1` the same with "relic";
  - each name in `bottom_guardians` whose blueprint (`blueprints.get(name)`) has no `ComponentDef::Health` gives `format!("bottom guardian {name:?} is not a creature")`; each name in `bottom_relics` whose blueprint has no `ComponentDef::Item` gives `format!("bottom relic {name:?} is not an item")` (match with `.components.iter().any(..)` as `Dungeon::materials` does; names are known to exist, `check` has tested them above).
- Leave `data/dungeons/` alone.

Tests, in `dungeon.rs`'s `tests` module, every name starting `bottom_entry_`. Helpers: `fn with_bottoms(dungeon: Dungeon) -> Dungeon` pushes, for each phase of `"Still"` and `"Embers"`, an `Encounter { bottom: true, phases: vec![phase.into()], ..Encounter::of(&[("GoblinShaman", 1)], 1) }` onto `encounters` and a `Scatter { count: 1, per_floor: 0, phases: vec![phase.into()], blueprint: Some("Shiv".into()), bottom: true }` onto `items`; `fn load(dungeon: Dungeon) -> Result<Blueprints, BlueprintError>` is `crate::state::tests::test_blueprints().with_dungeons(BTreeMap::from([("Lair".to_string(), dungeon)]))`; `fn count_named(state: &GameState, noun: &str) -> usize` counts entities whose `Name` is `noun`.
- `bottom_entry_stands_only_on_the_bottom_floor`: for `floors` 1 and 2, `GameState::new(5, blueprints)` on `with_bottoms(Dungeon { floors, encounters: vec![], items: vec![], ..test_dungeon() })` (blueprints from `load`, key `"Test"` instead of `"Lair"`: build it inline as `game_with` does); at floors 1 the state holds one "goblin shaman" and one "shiv" (the `Still` entries only), at 2 none of either.
- `bottom_entry_stands_on_checks_phase_and_floor`: with `Dungeon { floors: 3, ..test_dungeon() }`, a bottom `Encounter` and a bottom `Scatter` (each `phases: vec!["Embers".into()]`) are `stands_on` true at ("Embers", 3), false at ("Embers", 2) and at ("Still", 3); a non-bottom `Encounter::of(&[("Goblin", 1)], 1)` is true at ("Still", 2).
- `bottom_entry_names_follow_the_phase`: a `Dungeon` with bottom encounters `GoblinShaman` (phases `Still`), `Goblin` (phases `Embers`) and bottom scatters `Shiv` (`Still`), `Bone` (no phases): `bottom_guardians("Still") == ["GoblinShaman"]` (the non-bottom goblin of `test_dungeon` is not listed), `bottom_guardians("Embers") == ["Goblin"]`, `bottom_relics("Still") == ["Shiv", "Bone"]`, `bottom_relics("Embers") == ["Bone"]`.
- `bottom_entry_dungeon_with_every_phase_covered_loads`: `load(with_bottoms(test_dungeon()))` is `Ok`.
- `bottom_entry_load_fails_without_a_guardian_in_a_phase`: `with_bottoms` then `encounters.retain(|e| !(e.bottom && e.in_phase("Embers")))`; `Err(BadDungeon { why, .. })` with `why` containing "Embers" and "guardian".
- `bottom_entry_load_fails_with_two_guardians_in_a_phase`: `with_bottoms` then push `Encounter { bottom: true, ..Encounter::of(&[("Goblin", 1)], 1) }` (no phases, so every phase); `why` contains "guardian".
- `bottom_entry_load_fails_without_a_relic_in_a_phase`: `with_bottoms` then `items.retain(|s| !(s.bottom && s.in_phase("Still")))`; `why` contains "Still" and "relic".
- `bottom_entry_load_fails_when_a_guardian_is_no_creature`: `with_bottoms`, then the first bottom encounter's `members[0].blueprint = "Shiv".into()`; `why` contains "creature".
- `bottom_entry_load_fails_when_a_relic_is_no_item`: the first bottom scatter's `blueprint = Some("Goblin".into())`; `why` contains "item".
- `bottom_entry_load_fails_when_a_relic_names_no_blueprint`: the first bottom scatter's `blueprint = None`; `why` contains "must name".

Done when: `cargo test -p game bottom_entry 2>&1 | tail -4` shows `10 passed; 0 failed`, and `scripts/check.sh --changed` prints nothing and exits 0.

### 2. Relics brought home — done (mechanical)

Needs: 1

Sites: `game/src/entity.rs:Relic` (new struct, after `Offered`) and its entry in the `plain` list of `with_components!` (after `Offered`); the `use crate::entity::{..}` lists of `game/src/blueprint.rs` and `game/src/save.rs` (add `Relic` beside `Offered`/`Lays`: the macros name the type); `game/src/state.rs:GameState` (field) and `GameState::bare_as` (its literal, beside `hints`); `game/src/save.rs:Save` (field), `write` (the `Save` literal), `read` (the `GameState` literal), `SAVE_VERSION`; `game/src/dive.rs:enter` (one call) and `dive::bring_home` (new); `game/src/legacy.rs:Record` (field), `legacy::record` (its literal) and `legacy::brought_home` (new); `game/src/lib.rs` (the `pub use legacy::{..}` line); `front/src/text.rs` the test fn `record` (its `Record` literal). `Record` is built in no other place with every field (the rest spread `..record(..)` or `..life(..)`).

- `entity.rs`: `/// Item part: a bottom's relic (docs/plans/bottoms.md). The phase's key, so a relic from an Embers bottom still says so after the phase has turned.` `#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)] pub struct Relic { pub phase: String }`. In a blueprint it reads `Relic(phase: "Embers")`.
- `GameState`: `/// Relic blueprint names (`Made`) this character brought home, oldest first, each once. Saved, and written into the `Record`.` `pub(crate) brought_home: Vec<String>`, starting `Vec::new()` in `bare_as`. `Save` gets `brought_home: Vec<String>`, written `state.brought_home.clone()` and read back `save.brought_home`. `SAVE_VERSION` goes from 101 to 102.
- `dive::enter`: inside its closing `if state.place == Place::Camp { unstash(state); }` call `bring_home(state);` after `unstash`. `fn bring_home(state: &mut GameState)`:
  - `held` is `holding::attached(&state.world, player)` extended with `holding::carried(&state.world, player)`;
  - for each `item` in `held` that has a `Relic` and a `Made`, collect `(made, noun, phase)` into a `Vec` first (borrows end): `noun` is the item's `Name` or else `made`, `phase` the display name of the phase whose `key` is the relic's `phase` in `state.blueprints.phases()` (its `name`), else the key; an item with no `Relic` or no `Made` is skipped;
  - then for each tuple, in held order, skip it when `state.brought_home` already holds `made`; else push `made` and `state.log.push(format!("You bring the {noun} home from {phase}."))`.
  A relic the player does not hold (on the floor, in camp) never reaches it.
- `legacy.rs`: `Record` gains, after `hints`, `/// The relics this life brought home (`GameState.brought_home`), by blueprint name; `default`, so a lineage file from before still loads and `LINEAGE_VERSION` stays.` `#[serde(default)] pub brought_home: Vec<String>`; `record` sets `brought_home: state.brought_home.clone()`; `pub fn brought_home(state: &GameState) -> &[String] { &state.brought_home }`. `lib.rs` re-exports it: `pub use legacy::{LifeView, Record, brought_home, summary};`. `text.rs`'s test `record` gets `brought_home: vec![]`. Do not merge records into `brought_home` in `new_in_lineage` (it is this life's only).

Tests, in `dive.rs`'s `tests` module, every name starting `relic_home_`. Helpers: `fn idol_camp() -> GameState` is `at_camp`'s state with `state.blueprints = state.blueprints.clone().with_unchecked("Idol", vec![ComponentDef::Name(Name("idol".into())), ComponentDef::Item, ComponentDef::Relic(Relic { phase: "Embers".into() })])` (as `craft.rs` does for its test material); `fn dive_with_idol(state: &mut GameState, carried: bool)` is `walk_to_the_entrance`, `take_turn(Descend)`, then `state.spawn(Spawn::blueprint("Idol").carried_by(player))` when `carried`, else `.at(x, y)` on the player's own `Position`, `.unwrap()`; then `take_turn(Ascend)`.
- `relic_home_carried_relic_is_recorded_once_and_logged`: `dive_with_idol(&mut state, true)`; `brought_home(&state) == ["Idol"]` and the log holds "You bring the idol home from the embers."; dive again, carrying a second Idol: `brought_home(&state)` is still `["Idol"]` and exactly one log line (`state.log.recent(50)`) contains "home from the embers".
- `relic_home_left_on_the_floor_is_not_recorded`: `dive_with_idol(&mut state, false)`; `brought_home(&state)` is empty and no log line contains "bring the idol".
- `relic_home_survives_save_and_load`: after the carried dive, `crate::save::from_ron(&crate::save::to_ron(&state).unwrap(), state.blueprints.clone()).unwrap()` has `brought_home(&loaded) == ["Idol"]`.
- `relic_home_reaches_the_record`: after the carried dive, `crate::legacy::record(&state, "Ana").brought_home == ["Idol"]`.

Done when: `cargo test -p game relic_home 2>&1 | tail -4` shows `4 passed; 0 failed`, and `scripts/check.sh --changed` prints nothing and exits 0.

### 3. Guardians and relics — done (development)

Needs: 2

Sites: `data/entities/`, `data/dungeons/Caves.ron`, `data/dungeons/Castle.ron`, `docs/gdd.md` (the bottom rule's `Now:`), `docs/glossary.md`.

- Write five guardian creature blueprints and five relic item blueprints (`Relic { phase: "<key>" }`), drafted from the bible's phases, with names and looks of their phase.
- In both dungeons, add per phase one guardian encounter and one relic scatter, each `bottom: true, phases: [..]`, `count: 1`, awake.
- Replace the GDD's "**Now:** a last floor with nothing on it" with what is built: guardian and relic by phase; camp naming them comes with slice 4.
- Add `guardian` and `relic` glossary entries if missing.
- Run `cargo balance` and commit `bench/report.*`.

Done when: the data loads with every pair, `scripts/check.sh --changed` is green, and the report lists the names for the owner to review.

### 4. Guardians met are remembered — done (mechanical)

Needs: 2, 3

Sites: new `game/src/bottom.rs`, the caller of `lore::sight`, `game/src/state.rs` `GameState` and the record merge beside `hints`, `game/src/save.rs`, `game/src/legacy.rs` `Record` and `record`.

- Add saved `GameState.met_guardians: BTreeSet<String>`; bump `SAVE_VERSION`; carry it through `Record` as `hints` is.
- Add `bottom::meet`: on a bottom floor, record the `Made` of each living creature in view that is one of the dungeon's guardians for the phase.
- Add saved `GameState.known_relics: BTreeSet<String>`, merged at new game from every record's `brought_home`. `brought_home` stays this life's only, so `endings` never reads an earlier life's relic as this character's.
- Run `scripts/map.sh`.

Done when: tests show a guardian seen on the bottom is in `met_guardians` and in the next life's, one on another floor is not, and `scripts/check.sh --changed` is green.

### 5. Camp names the guardian once met — done (mechanical)

Needs: 4

Sites: `game/src/phase.rs` `PhaseView` and `phases`, `front/src/text.rs` `phase_details`, `docs/gdd.md` (the bottom rule's `Now:`).

- Add `PhaseView.guardian` from `met_guardians`, and `.relic` from `brought_home` and `known_relics` together.
- `phase_details` prints "Bottom: ?" (neither known), "Bottom: <guardian>", "Bottom: ?, holding <relic>" or "Bottom: <guardian>, holding <relic>".
- Run `scripts/shots.sh --check` (commit `--update`d references) and update the GDD's `Now:`.

Done when: tests show a met guardian is named in `phases`, an unmet one is not, and `scripts/check.sh` (whole) is green.

## Out of scope

- The ending itself: turning a homecoming into a character ending is the `endings` plan.
- Guardian mechanics beyond a creature with ordinary AI.
- Different guardians per dungeon.
- Balance of the guardians' numbers: content drafts until the bench measures them.
- The bottom's relic counting for a want or an origin (`endings`).
- The phase turning on homecoming (`phases`).

## Connections

**Reads**
- dives: the bottom floor is built by `dive::build` and entered by `dive::enter`; `dive::ascend` is how a relic comes home.
- encounters: the guardian and relic are spawn entries, placed in the same order as groups and items.
- phases: which bottom entry applies is the dive's phase, and the chooser lists them by phase.

**Read by**
- legacy: met guardians and relics brought home are kept in the lineage's `Record`, by name (ADR 0026).
- ai: the guardian is a hostile that decides like any other creature.
- telling: a relic brought home is a fact a later account can tell.

## Relations

- part_of [[Plans]]
