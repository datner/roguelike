---
title: stretch-rest
permalink: roguelike/plans/stretch-rest
type: plan
status: open
open_slices: 1
---

# Plan: stretch-rest (the rest budget spans a stretch)

Summary: The rest budget lasts from camp to the way-landings instead of refilling on every floor, so harm wears down across a dive.
Read first: `docs/briefs/dive-risk.md` (live: what the code does now), `docs/gdd.md` (Health and rest; Dungeons: way-landings), `docs/plans/rest.md`, `docs/plans/sturdiness.md`, ADR 0006.
Crate: game (its rules stay in `game/src/rest.rs`)

## Goal

The GDD says nothing wears down across a dive because the budget refills on every floor, and that
rising danger and carried worth are enough. The owner's play (2026-12-27) says they are not: a dive
is decisions without risk. A new character runs dry between two fights on one floor, and a grown one
(Recovery 10: 225% of max health a floor) rarely thinks of the budget at all. Once this is built, one
budget covers the floors between way-landings: a bad fight can be overspent on, and is paid for below.

## Decisions

- [decision] **The budget belongs to the stretch.** Camp fills it. Arriving on a floor leaves it as it is, except on the floor below a way-landing, which gives part of it back, never above full.
- [why] Going home then restores everything and going on restores some, so a way-landing is a gamble and not only a bank.
- [decision] **Only the budget's span changes.** Regeneration, its pace, `R`, Toughness and Recovery's two payoffs stay as they are. No healing place, healing item, lasting wound or heal on arrival is added.
- [decision] **Starting numbers** (`[Claude]`, the owner's to tune): `per_stretch: 250` percent of max health, plus Recovery's 10 points a level as now; `landing_pct: 50` of a full budget comes back below a landing.
- [why] Over three floors that is 250% for a new character against 375% now, and 350% at Recovery 10 against 675%: it tightens most for the character the early floors no longer test.
- [decision] **Wounds are owed until camp.** `Wounds` is forgotten on arriving at camp, no longer on every floor.
- [why] Harm now outlives a floor, so healing it on the next one is still healing a real wound and trains Recovery.
- [decision] **The refusal reads "You have no rest left."** The status line keeps its place and its word.

## Slices

### 1. The budget spans the stretch — open (development)

Needs: none
Scout: `scripts/item.sh --range Regeneration arrive refill full_budget budget_of rest_refusal is_landing`; `cargo rq has Regeneration`; `cargo rq twin Player`; `cargo rq find "rest budget"`; `rg -n 'per_floor' game game-core game-base --glob '*.rs'`
Writes: `game-core/src/base/entity.rs`, `game/src/rest.rs`, `data/entities/Player.ron`, `fixtures/data/entities/Player.ron`, the Recovery text `cargo rq find` names, `docs/gdd.md`, `docs/words.md`, `bench/report.*`

- Rename `Regeneration.per_floor` to `per_stretch` and add `landing_pct: u32`; set 250 and 50 in `Player.ron` and its fixture.
- If a saved entity carries `Regeneration`, bump `SAVE_VERSION`.
- In `rest::arrive`: at camp, refill, forget `Wounds` and fill health, as now. On a floor whose floor above `is_landing`, add `landing_pct` percent of the full budget, capped at the full budget. On any other floor change nothing.
  Why: a dive starts from camp with a full budget, so a dive begun at a way-landing needs no case of its own.
- Change the refusal to "You have no rest left." and the Recovery text to speak of the stretch, not the floor.
- Test: a budget part spent on floor 1 is the same on floor 2; below a landing it rises by the share and never passes full; camp fills it; a wound taken on one floor and healed on the next trains Recovery. Read the shares from the part, never pin the numbers.
- Update the GDD: the time rule, the Health and rest rules, the feed table's Rest row and the numbers table.
- Run the balance bench once, commit the report, and list which numbers moved in the hand-back.

Done when: the tests above pass, no `per_floor` is left on `Regeneration`, the GDD no longer says nothing wears down across a dive, the bench report is committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

## Out of scope

- Ranged against melee: harm costs more after this, which favours whoever is hit least. That is answered in fights, not in healing.
- What a floor holds (`rolled-casts`).
- Teaching the floor bot to hoard its rest.

## Connections

**Reads**
- dives: `Dungeon::is_landing` decides where part of the budget comes back, read in `rest::arrive`
- skills: Recovery's level deepens the budget (`rest::budget_of`)
- health: max health scales the budget

**Read by**
- training: `Wounds` healed on a later floor train Recovery (`rest::repay`)
- dives: what is left of the budget is what a way-landing's choice weighs

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[rest]]
- builds_on [[sturdiness]]
- relates_to [[rolled-casts]]
- relates_to [[dive-risk]]
