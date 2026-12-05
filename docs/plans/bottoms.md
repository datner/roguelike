---
title: bottoms
permalink: roguelike/plans/bottoms
type: plan
status: open
open_slices: 4
---

# Plan: bottoms

Summary: Every dungeon's bottom holds a guardian and a relic to bring home, different by phase, and camp names the guardian once the lineage has met it.

Read first: `docs/gdd.md` ("Dungeons", "Phases", "Endings" and the "Now:" lines), `docs/roadmap.md` (0.1, plan 2), ADR 0004 (content is data), ADR 0006 (time), ADR 0026 (legacy keeps names), `docs/plans/depth.md` (the bottom floor), `docs/plans/encounters.md` (how spawn entries are placed), `game/src/dungeon.rs`, `game/src/dive.rs`, `game/src/phase.rs`, `game/src/legacy.rs`.

## Goal

The bottom of every dungeon is worth reaching: a guardian stands on it, something lies behind it worth carrying home, and both change with the phase the dive is in. Today the bottom is a last floor with nothing on it (`dungeon::is_bottom` only places the stairs and logs a line), and the roadmap says this is the first thing in the game worth reaching.

It is also the first ending's groundwork (the GDD's "The first ending is simple: bring home what lies at any dungeon's bottom"): this plan makes the relic exist, makes bringing it home a recorded fact, and leaves turning it into an ending to the `endings` plan. Camp names the guardian before the dive only once the lineage has met it, so the chooser teaches what a bottom holds across lives.

## Decisions

- [decision] **A bottom's guardian and relic are ordinary spawn entries with a `bottom` flag.** `Encounter` and `Scatter` gain `bottom: bool` (default false), filtered as `phases` is; an entry with it places on the bottom only.
- [why] The placement, room choice, phase filter and determinism already exist in `GameState::populate`; a boss needs no new engine, and the content decides who stands there (ADR 0004).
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

### 1. A bottom's own entries — open (mechanical)

Needs: none

Sites: `game/src/dungeon.rs` `Encounter`, `Scatter`, their filters in the populate path and its load checks; `game/src/state.rs` `GameState::populate`.

- Add `#[serde(default)] pub bottom: bool` to `Encounter` and `Scatter`; an entry with `bottom` places only when `Dungeon::is_bottom(floor)`. The flag adds no roll and leaves draw order unchanged.
- Add `Dungeon::bottom_guardians(phase)` and `Dungeon::bottom_relics(phase)`, the blueprint names of the `bottom` entries in that phase.
- Add the load check from `## Decisions`.
- Leave `data/dungeons/` alone.

Done when: tests for floor and phase filtering and for each load failure pass, and `scripts/check.sh --changed` is green.

### 2. Relics brought home — open (mechanical)

Needs: 1

Sites: `game/src/entity.rs` (`with_components!`, item parts), `game/src/dive.rs` `enter`, `game/src/state.rs` `GameState` and its construction, `game/src/save.rs` (saved fields, `SAVE_VERSION`), `game/src/legacy.rs` `Record` and `record`, `game/src/lib.rs`.

- Add the item part `Relic { phase: String }`.
- Add saved `GameState.brought_home: Vec<String>`; bump `SAVE_VERSION`.
- In `dive::enter`, when the place is camp, push each carried relic's blueprint name if new and log a line naming it and its phase.
- Add `pub fn brought_home(&GameState) -> &[String]` and `Record.brought_home`.

Done when: tests with a test blueprint show a carried relic is recorded once, survives save and load, and reaches the record, one left on the floor is not recorded, and `scripts/check.sh --changed` is green.

### 3. Guardians and relics — open (development)

Needs: 2

Sites: `data/entities/`, `data/dungeons/Caves.ron`, `data/dungeons/Castle.ron`, `docs/gdd.md` (the bottom rule's `Now:`), `docs/glossary.md`.

- Write five guardian creature blueprints and five relic item blueprints (`Relic { phase: "<key>" }`), drafted from the bible's phases, with names and looks of their phase.
- In both dungeons, add per phase one guardian encounter and one relic scatter, each `bottom: true, phases: [..]`, `count: 1`, awake.
- Replace the GDD's "**Now:** a last floor with nothing on it" with what is built: guardian and relic by phase; camp naming them comes with slice 4.
- Add `guardian` and `relic` glossary entries if missing.
- Run `cargo balance` and commit `bench/report.*`.

Done when: the data loads with every pair, `scripts/check.sh --changed` is green, and the report lists the names for the owner to review.

### 4. Camp names the guardian once met — open (mechanical)

Needs: 2, 3

Sites: new `game/src/bottom.rs`, the caller of `lore::sight`, `game/src/state.rs` `GameState` and the record merge beside `hints`, `game/src/save.rs`, `game/src/legacy.rs` `Record` and `record`, `game/src/phase.rs` `PhaseView` and `phases`, `front/src/text.rs` `phase_details`.

- Add saved `GameState.met_guardians: BTreeSet<String>`; bump `SAVE_VERSION`; carry it through `Record` as `hints` is.
- Add `bottom::meet`: on a bottom floor, record the `Made` of each living creature in view that is one of the dungeon's guardians for the phase.
- Fill `PhaseView.guardian` and `.relic`.
- `phase_details` prints "Bottom: ?" or "Bottom: <guardian>, holding <relic>".
- Run `scripts/map.sh`, `scripts/shots.sh --check` (commit `--update`d references), and update the GDD's `Now:`.

Done when: tests show a guardian seen on the bottom is named at camp and in the next life, one on another floor is not, and `scripts/check.sh` (whole) is green.

## Out of scope

- The ending itself: turning a homecoming into a character ending is the `endings` plan.
- Boss mechanics beyond a creature with ordinary AI.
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
