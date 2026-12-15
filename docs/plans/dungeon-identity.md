---
permalink: roguelike/plans/dungeon-identity
title: dungeon-identity
type: plan
status: done
open_slices: 0
---

# Plan: dungeon-identity

Summary: The Caves and the Castle stop sharing a roster: the Castle holds the restless dead (a sentry that keeps its post, a mourner that moves only unwatched, a bone archer behind arrow slits) and a thinned goblin presence, the Caves keep their goblins and gain beasts that hold ground (a cave bear, a boar that charges, the cave ape rolled deeper), and the Castle gets arrow slits and its own vaults.

Read first: `docs/roadmap.md` (0.1, plan 4), `docs/bible.md` ("Those below", "The place", "Making something new"), `docs/gdd.md` ("Creatures and encounters", "Dives"), ADR 0004 (content is data), ADR 0007 (FOV and AI sight), ADR 0008 (saves), `docs/plans/encounters.md`, `docs/plans/vaults.md`, `docs/plans/finds.md` (the cache), `game/src/ai/mod.rs`, `game/src/ai/sight.rs`, `game/src/state/populate.rs`, `game/src/map.rs`, `game/src/vault.rs`.

## Goal

Today both dungeons field the same goblins and phase natives; the Castle differs only in layout, doors, rubble and lights. The GDD says a dungeon is "a themed set of floors with its own generator, roster and terrain", and the bible says who lives below: goblins (the oldest visitors), the restless dead (those who died below and did not stay down), beasts (they wandered in, hold ground and want to be left alone) and natives (of a phase). After this plan a player can tell which dungeon they are in from what attacks them and how, and each new creature asks one question the player can learn to answer:

- **Cave bear** (Caves, beast): *is what it sits on worth a fight?* It holds its ground and never follows beyond it.
- **Boar** (Caves, beast): *where will you be when it charges?* It sprints and lunges in a line; a step aside, a boulder or rubble answers it.
- **Cave ape** (Caves, beast, from floor 4): *do you wake it?* It is already built for the first dive's vault; now it is rolled as well.
- **Hollow sentry** (Castle, dead): *do you need to pass its door?* It keeps its post, does not sleep or break, and goes back when you leave its ground.
- **Mourner** (Castle, dead): *can you keep your eyes on it?* It stands still while the player sees it and closes while unseen (behind a door, past a corner, in smoke).
- **Bone archer** (Castle, dead): *how do you reach a shooter you cannot walk to?* It shoots through arrow slits from a room you must go round to enter.

Darkness as a trade (the GDD's "Light grants vision", the Castle's halls with their lights out) is its own plan, `darkness`, written next: it replaces ADR 0007's sight assumption and changes every creature's perception, which this plan's six creatures do not need. Portcullises are the slit's rule on a gate and wait for a lever or a key to make them more than a slit (Out of scope).

## Decisions

- [decision] **Holding ground is two parts**: `Holds { radius: i32 }` (blueprint part) and `Home { x: i32, y: i32 }` (saved component), inserted beside `Holds` wherever a creature is first placed (`populate`'s encounter placement and a vault thing's spawn) with the tile it was placed on. A holder perceives and fights as any hostile while its foe stands within `radius` of home (king-move distance, as hearing counts); once its foe or remembered quarry is beyond it, it forgets the quarry and steps home (`Gait::Home`), and at home with nothing in reach it waits.
- [why] One rule gives the bear, the sentry and any later guardian: "beasts hold ground" (bible) and "go round it" (GDD, a creature asks one question) both need the chase to end at a place the player can see.
- [decision] **A holder never breaks**: the bear and the sentry carry no `Morale`; the boar and the ape keep theirs. A fleeing holder would leave its ground and undo its question.
- [decision] **The mourner's rule is `Unwatched`** (blueprint part): while its tile is in the player's view (`can_see_player`'s test) it holds still (a new `Plan::Watched`, no command but a wait); while unseen it steps toward the player by the existing path search if the player is within `Unwatched.range` path steps, else it waits. It senses the player through walls only for this step. Adjacent and unwatched (the player turned to fight something else with it beside a door or corner they do not see), it bumps as any hostile; watched, it never strikes.
- [why] ADR 0007 makes "the player sees me" equal "I see the player", so a creature that acts only when unseen needs a sense of its own; a short path range keeps it from crossing the floor. It makes smoke, doors and corners matter in a second way, and its answer (keep it in view, back toward a wall, close a door and step away) is learnable.
- [decision] **The mourner is drawn as ordinary**: no glyph change while moving; its moves happen out of view, so the player sees only that it is nearer when they look back. Its look line says what it does ("It does not move while you watch it.") because nothing is identified by use (bible check 2).
- [decision] **Arrow slits are a tile**: `Tile::Slit`, a wall that sight and missiles cross and nothing walks: `is_transparent` and `ranged::flight`'s clear test pass it, `is_way` and walking refuse it, `fov` treats it as transparent. Drawn as `'` in the wall's colour (`state/render.rs`, `[Claude] draft`). Laid only by vaults, legend char `=` (free in `vault.rs`'s legend). The rooms generator does not cut slits.
- [why] A slit is the Castle's built answer to the GDD's "terrain is a question" with no new rule but one tile: you see and are shot at, you cannot close, you must go round. Vaults place it with its archer, so it always means something.
- [decision] **The bone archer** inherits the goblin archer's shooting (`Draws`, `TakesCover` dropped, `Skirmish` dropped, it stands at its slit) with `Holds { radius: 0 }`: it never leaves its tile, so the slit's room stays its.
- [decision] **The dead do not sleep, flee, rally or yield.** No `Sleeps`, `Morale`, `Rallies` or `Yields` on a new `Dead` base blueprint (inherits `Humanoid`; resists nothing: `[Claude] draft`); sentry, mourner and bone archer inherit it. The traces family for all three is `Dead` (`data/telling/traces/Dead.ron`), so an arrival line names signs of the dead once, not per kind.
- [decision] **Beasts inherit a `Beast` base** (inherits `Creature`; the cave ape moves under it): no hands, so they never open doors (a handless hunter forgets a quarry behind a closed door, already built). Traces family `Beast` (`data/telling/traces/Beast.ron`).
- [decision] **The boar is data only**: `SprintAi`, `TechniqueAi`, `techniques: ["Gore"]`, `Speed(110)`, `Morale`. `Gore` is a new technique blueprint shaped as `Lunge` (`Dash(tiles: 1)`, `Blow`, reach 2) without `Lunge`'s `requires: [Wielding(["Pierce"])]` (a boar wields nothing) and with `riders: [Effect("OffBalance")]`, so its charge lands as an opening; a step off its line answers it. Numbers `[Claude] draft`.
- [decision] **Rosters** (counts `[Claude] draft`, retuned in slice 6 against `longer-floors`' targets):
  - Caves: as now, plus a cave bear at `Den` from floor 2 (`count: 1`, awake: it holds and does not need to sleep), a boar pair from floor 3 (`per_floor: 1` from 5), a cave ape at `Den` asleep from floor 4.
  - Castle: goblins cut to one scout and one pack (the oldest visitors pass through); the brute, the archer, the shaman and the single goblins removed; hollow sentries at `Door` (built as curves, `[(1, 1), (4, 2), (8, 3)]`), mourners from floor 2 (curve `[(2, 1), (4, 2), (6, 0), (7, 2), (10, 0), (11, 2)]`: the load check wants every floor to change its kinds, so the goblin pack and scout come and go on curves too), bone archers only through vaults. Phase natives and the bottom unchanged.
- [decision] **Castle vaults** (`dungeons: ["Castle"]`, `[Claude] draft` layouts): `Guardroom` (a room whose one wall toward a corridor is slits, a bone archer behind each of two, the door on the far side; `OnTheWay`), `Ossuary` (a dead-end hall of three mourners and a find; `Aside`), and the cache's Castle twin `CastleCache` (the `Cache` vault with a hollow sentry for its guard in place of a sleeper).
- [decision] **Every new creature is a hostile in `properties.rs`' `HOSTILES`** so the determinism property drives it, and each gets a bench scenario row in `bench/scenarios.ron` (real blueprints at the offsets their question needs). The gate's "naive-loses, answer-wins" needs a per-creature answer policy the bench lacks; this plan adds the rows and leaves the policy to `fair-builds` (Out of scope).
- [decision] **Saves**: `Holds`, `Home` and `Unwatched` join `with_components!`'s lists; `Tile::Slit` joins the map's saved tiles; each slice that adds one bumps `SAVE_VERSION` (ADR 0008).
- [decision] **Words** (glossary): **holder** a creature with `Holds`; its **ground** the tiles within its radius of `Home`; the **dead** the restless dead as a family; a **slit** the arrow-slit tile.

## Slices

### 1. Holding ground — done (development)

Needs: none
Task: T28
Scout: `scripts/item.sh --range Plan Gait decide route remember Route Dozing populate SAVE_VERSION with_components stamp_floor Thing`, then `cargo rq has Sleeps`
Writes: `game/src/entity.rs`, `game/src/ai/mod.rs`, `game/src/ai/intent.rs`, `game/src/ai/tests.rs`, `game/src/state/populate.rs`, `game/src/vault.rs`, `game/src/save.rs`, `docs/glossary.md`, `docs/gdd.md`

- Add `Holds { radius: i32 }` (blueprint part) and `Home { x: i32, y: i32 }` (saved component) to `entity.rs`; add both to `with_components!` and bump `SAVE_VERSION`.
- Where `populate` places an encounter member and where `vault::stamp_floor` spawns a thing, insert `Home` at the placed tile when the blueprint has `Holds`. Why: one source for home, so a vault holder and an encounter holder behave alike.
- In `ai::plan` (the branch list `decide` and `intent` share): for a holder, treat a perceived enemy or remembered quarry beyond `radius` of `Home` (king-move distance) as absent and clear the quarry (`remember(…, None)` in `decide`'s apply path); with nothing in reach and not at home, step toward home as `Plan::Step(Gait::Home, dir)`; at home, wait. Add `Gait::Home` and its intent text.
- Tests: a holder chasing the player stops at its radius and walks home; a holder with the player inside its ground bumps as before; a holder struck from beyond its ground by a missile does not leave it; a holder's `Home` survives save and load; same seed, same game.
- In the GDD's "Creatures and encounters", one `**Now:**` sentence for holding ground.

Done when: those tests pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. The mourner's rule — done (design)

Needs: none
Task: T29
Scout: `scripts/item.sh --range Plan decide can_see_player perceives step_toward path_step opens_doors SAVE_VERSION with_components`, then `rg -n 'Note|fn facts' game/src/view.rs`
Writes: `game/src/entity.rs`, `game/src/ai/mod.rs`, `game/src/ai/intent.rs`, `game/src/ai/tests.rs`, `game/src/save.rs`, `game/src/view.rs`, `docs/gdd.md`

Design: it gives a creature a sense outside the player's view, the first break in ADR 0007's assumption, kept narrow.

- Add `Unwatched { range: i32 }` (blueprint part) to `entity.rs` and `with_components!`; bump `SAVE_VERSION`.
- In `ai::plan`: an `Unwatched` creature whose tile is in the player's view plans `Plan::Watched` (it waits; intent text "still while watched"); unseen, it plans the first step of a shortest way to the player (`path::reach`, not `step_toward`, whose straight step would trap it in a nook behind a wall) if the player is within `range` path steps, opening a closed door as any handed creature does, else waits. Its bump is the ordinary branch.
- If the existing perception gate keeps an unseen creature from reaching the plan branch (it plans `Idle` before), put the `Unwatched` branch ahead of it. Why: an unseen creature normally perceives nothing, by ADR 0007.
- Add to ADR 0007 one `[decision]` line: `Unwatched` senses the player by path distance while unseen; it is the only exception until `darkness`.
- Look line (`lore::inspect`, where a creature's look is built; `view::facts` is for items): an `Unwatched` creature says "It does not move while you watch it." (`[Claude] draft`).
- Tests: a mourner in view does not move over ten player waits; one behind a closed door with the player within range opens it and closes in; one beyond range waits; a smoke patch between it and the player lets it step; same seed, same game.

Done when: those tests pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. Arrow slits — done (development)

Needs: none
Task: T30
Scout: `scripts/item.sh --range Tile is_open is_transparent is_way is_clear mark flight passable`, then `rg -n 'Tile::Rope' game/src/state/render.rs game/src/vault.rs`, then `rg -n 'Tile::Boulder' gui/src/app/shots.rs`
Writes: `game/src/map.rs`, `game/src/vault.rs`, `game/src/state/render.rs`, `game/src/ai/path.rs` (only if `passable` does not read `is_way`), `game/src/ranged.rs` (only if `flight` does not read the map's clear test), `gui/src/app/shots.rs`, `docs/gdd.md`, the shot references `scripts/shots.sh --update` writes

- Add `Tile::Slit`: transparent and clear for sight and missiles, never walked, not a way for pathing. Bump `SAVE_VERSION` if tiles are saved by variant.
- Vault legend: `=` lays `Tile::Slit`.
- Draw it in `state/render.rs`'s tile arm (`'` in the wall's colour, `[Claude] draft`); add one shot (in `gui/src/app/shots.rs`, set as the boulder shot sets tiles) of a slit wall with a creature behind it; `scripts/shots.sh --update`.
- Tests: the player sees through a slit; an arrow loosed across one lands beyond it; nothing walks onto one (player bump refused, creature path goes round); a vault with `=` lays it.
- GDD "Dives" or terrain line: one `**Now:**` sentence for slits.

Done when: those tests and `scripts/shots.sh --check` pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 4. Beasts in the Caves — done (development)

Needs: 1
Task: T31
Scout: `scripts/item.sh --range HOSTILES`, then `cargo rq show CaveApe CaveApeDoll Rat GoblinBrute Lunge Caves`, then `cargo rq refs CaveApe`, then `rg -n 'name:' bench/scenarios.ron`
Writes: `data/entities/Beast.ron`, `data/entities/CaveBear.ron`, `data/entities/Boar.ron`, `data/entities/Gore.ron`, `data/entities/CaveApe.ron`, `data/dungeons/Caves.ron`, `data/telling/traces/Beast.ron`, `game/src/properties.rs`, `bench/scenarios.ron`, `bench/report.*`, `docs/gdd.md`

- Write `Beast.ron` (inherits `Creature`, no hands) and move `CaveApe` under it; write `CaveBear` (`Holds { radius: 4 }`, no `Morale`, heavy and slow, `HeavySwing`) and `Boar` with its `Gore` technique (Decisions), each creature with `Name`, `Appearance`, `Note` saying what it does, `Yields` of an existing material, and `[Claude] draft` marks on every number and word.
- Add the Caves entries of Decisions' rosters; the cave ape entry is ordinary (not `bottom`, not vault-only).
- Write `traces/Beast.ron`: three fragments per fact the slice-2 checks of `telling` ask, `[Claude]`.
- Add `CaveBear` and `Boar` to `HOSTILES`; add a scenario row each to `bench/scenarios.ron` (the bear 3 tiles away, the boar 6).
- Run `cargo balance`; commit `bench/report.*`; report which numbers moved.

Done when: the load checks and tests pass, `cargo balance` ran and its report is committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 5. The dead in the Castle — done (development)

Needs: 1, 2, 3
Task: T32
Scout: `scripts/item.sh --range HOSTILES applies check`, then `cargo rq show GoblinArcher Humanoid Goblin Castle Cache`, then `rg -n 'name:' bench/scenarios.ron`
Writes: `data/entities/Dead.ron`, `data/entities/HollowSentry.ron`, `data/entities/Mourner.ron`, `data/entities/BoneArcher.ron`, `data/dungeons/Castle.ron`, `data/vaults/Guardroom.ron`, `data/vaults/Ossuary.ron`, `data/vaults/CastleCache.ron`, `data/telling/traces/Dead.ron`, `game/src/properties.rs`, `bench/scenarios.ron`, `bench/report.*`, `docs/gdd.md`, `docs/bible.md`

- Write `Dead.ron` and the three dead (Decisions), every number and word `[Claude] draft`, each `Note` saying what it does.
- Rewrite the Castle's encounters to Decisions' roster; write the three Castle vaults (`dungeons: ["Castle"]`); check each lays on a generated Castle floor (`vault::check` and a populate test over seeds 1–20).
- Write `traces/Dead.ron`, `[Claude]`.
- Add the three to `HOSTILES` and a scenario row each (sentry adjacent at a door tile is not expressible: put it 2 tiles away; mourner 5; bone archer 5 with a slit is not expressible either: 5 in the open).
- GDD "Dives": replace "sharing one roster" with the two rosters; bible "Those below": no change unless a draft name needs the owner (list it in the report).
- Run `cargo balance`; commit `bench/report.*`; report which numbers moved.

Done when: the load checks and tests pass, `cargo balance` ran and its report is committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 6. Rosters tuned — done (development)

- [decision] **Castle roster, tuned (slice 6):** hollow sentry health 16→12, melee 2–4→2–3, curve `[(1, 1), (5, 2), (9, 3)]` (was 4, 8); mourner health 10→8, melee 2–5→2–4, curve `[(2, 1), (4, 1), (6, 0), (7, 1), (10, 0), (11, 1)]` (was `(4, 2)`, `(7, 2)`, `(11, 2)`). Result: no new creature is a top killer by more than twice the next in any Castle row (mourner 4 vs goblin 2 for the careful pit fighter is the widest; sentry 8 vs archer 6 for the careful duelist). The Caves are not touched here (moved to `strata` slice 4); the survival targets are Caves floor-3 rows and did not move. Keypresses per floor in the Castle stay under target as `longer-floors` left them (goes to `fair-builds`).

Needs: 4, 5

The Caves half moves to `strata` slice 4 (the owner, 2026-12-14: the Caves change with depth); this slice tunes the Castle only.
Task: T33
Scout: `cargo rq show Caves Castle`, then `rg -n 'Off target' bench/report.md`, then `rg -n 'floor|survival' bench/targets.ron`
Writes: `data/dungeons/Caves.ron`, `data/dungeons/Castle.ron`, the five new creature blueprints, `bench/report.*`, `docs/plans/dungeon-identity.md`

- Tune counts and the new creatures' numbers until the Caves and the Castle are on `bench/targets.ron`'s floor and survival targets for the careful bot, as `longer-floors` slice 6 left them, and no new creature is any build's top killer by more than twice the next.
- Record the tuned numbers as a `[decision]` line here, as `longer-floors` did.
- Commit `bench/report.*`; report which numbers moved.

Done when: the targets hold in `bench/report.md`, `scripts/check.sh --changed` is green, the slice is marked done and committed.

## Out of scope

- Darkness as a trade: light seen from beyond sight, creatures seeing your light, dark halls (`darkness`, written: `docs/plans/darkness.md`).
- Portcullises, levers, keys.
- A per-creature answer policy for the bench ("naive loses, answer wins"): `fair-builds`.
- A restless dead wearing a dead ancestor's things or name (bible: "a line that goes on long enough meets its own"): a `legacy` follow-up once the dead exist.
- Sounds per creature beyond the existing event cues; sprites for the new creatures.
- Rats and goblins elsewhere unchanged; the phase natives and the bottoms unchanged.

## Connections

**Reads**
- encounters: `Dungeon.encounters` and `Spot` place the new groups; `populate` inserts `Home` at a holder's placed tile.
- vaults: `vault::stamp_floor` lays slits (`=`) and spawns vault holders with `Home`; Castle vaults are filtered by `dungeons`.
- ai: `ai::plan` gains the holder branch (`Gait::Home`) and `Unwatched`'s `Plan::Watched`, reading `can_see_player` and `ai::path`.
- dives: which dungeon a floor belongs to chooses the roster (`Dungeon` data).

**Read by**
- combat: `Tile::Slit` is clear to `ranged::flight`, so missiles cross it and a slit archer shoots without being reached.
- telling: the `Beast` and `Dead` traces families word the arrival line from `Dwellers`/`Sleeping` facts.
- encounters: a holder's ground changes where a fight can be ended (leaving it clears the quarry).
- phases: natives still spawn in both dungeons by `phases`, now beside different rosters *(planned: `darkness` leans the Castle's light by phase)*.

## Relations

- part_of [[Plans]]
- builds_on [[roadmap]]
- builds_on [[bible]]
- builds_on [[gdd]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[0007-fov-and-ai-sight]]
- builds_on [[0008-save-games]]
- builds_on [[encounters]]
- builds_on [[vaults]]
- builds_on [[finds]]
- relates_to [[longer-floors]]
- relates_to [[telling]]
- relates_to [[fair-bench]]
