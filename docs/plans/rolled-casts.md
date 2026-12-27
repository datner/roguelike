---
permalink: roguelike/plans/rolled-casts
title: rolled-casts
type: plan
status: open
open_slices: 3
---

# Plan: rolled-casts (who holds this floor)

Summary: Each floor rolls who holds it, by danger and then by rarity, so a floor known from an earlier dive or life is a new question.
Read first: `docs/briefs/dive-risk.md` (live: what the code does now), `docs/gdd.md` (Creatures and encounters, Finds, Situations), `docs/plans/encounters.md`, `docs/plans/strata.md`, `docs/plans/finds.md` (Decisions: the find table), ADR 0004, ADR 0005, ADR 0045.
Crate: game-base (the cast and its checks, beside `Encounter`); the roll is called from `game/src/start/populate.rs`

## Goal

`Dungeon.encounters` gives each group an exact count per floor, so in one phase a floor has the same
creatures on every dive and in every life; only the layout and where they stand change. Once this is
built, a floor rolls a **cast**: goblins hold it, beasts have it, or it is near empty because of one
thing far above par. Content can be added to it for years without moving how dangerous floors are.

## Decisions

- [decision] **A cast is a floor's groups, authored together.** `Cast { name, danger, rarity, weight, floors, phases, groups, sign }`, listed in `Dungeon.casts`; `groups` are `Encounter`s. One cast is rolled for a floor.
- [why] A cast is written whole, so its groups make sense together; loose groups rolled one by one would give a mix with no holder.
- [decision] **Two tiered rolls, danger first.** The first picks the danger (quiet, usual, heavy) by fixed odds. The second picks a cast of that danger with `rarity::roll`, as `finds` does: the rarity's band, then `weight` inside it.
- [why] A new cast shares only the odds of its own danger and rarity. It can never make floors safer or deadlier on average, and never makes the rare things rarer by being common.
- [decision] **A danger is a strength band, not a label.** `data/danger.ron` gives each danger its odds and its band in percent of par; `Dungeon.par` is an `Amount` by floor. A cast's strength is the sum of its creatures' ratings (ADR 0045).
- [why] Fixed odds alone still drift if a "usual" cast is written too strong. With the band, swapping one cast for another of its danger keeps the balance.
- [decision] **The bench judges the band, the loader judges the coverage.** A cast outside its band is a number off target in the report. Loading fails if any floor and phase lacks a commonest-rarity cast for any danger.
- [why] A rating needs a spawned creature, and content numbers move while tuning. An uncovered danger would quietly hand its odds to another, which is the dilution this avoids.
- [decision] **Starting numbers** (`[Claude]`, the owner's to tune): quiet 25%, usual 50%, heavy 25% of floors; bands 40–70, 85–115 and 135–170 percent of par. Par starts as what each floor's rolled groups sum to today.
- [decision] **Some groups are never rolled.** Phase natives and bottom guardians stay in `encounters` with their counts, placed as now, before the cast. They are outside the cast's band.
- [decision] **The roll is the floor's own.** It draws from a local generator seeded by `dive::floor_seed` on a new `stream::CAST`, as the arrival's telling does, so it moves no shared stream and a save needs no new field.
- [decision] **The first dive is not rolled.** While `kept.first_dive_fixed` holds, the danger is usual and the rarity the commonest.
- [decision] **A cast is read on arrival.** The telling already names the families it finds. A cast may add a `sign`, one observed line, never the danger's name. A heavy or rare cast must have one.
- [why] A risk is a thing judged before it is taken; without a sign a heavy floor is only an ambush.
- [decision] **"Deeper is newer" is read over what could stand there.** `check_floors_change` and the telling's `new_here` read every group a floor could hold, rolled or not.

## Slices

### 1. The cast and its rolls — open (development)

Needs: none
Scout: `scripts/item.sh --range Encounter Dungeon check check_floors_change materials place_encounters announce_arrival new_here Rarities FindDef`; `scripts/item.sh roll game-core/src/base/rarity.rs`; `rg -n '\.encounters' game game-base bench front rq --glob '*.rs'`; `rg -n 'TELLING' game game-core game-base --glob '*.rs'`
Writes: `game-base/src/dungeon.rs`, `game-core/src/base/rng.rs`, `game/src/start/populate.rs`, `game/src/base/telling/arrival.rs`, `game/src/base/telling/traces.rs`, `game/src/balance.rs`, `data/danger.ron`, `fixtures/data/danger.ron`, `docs/glossary.md`, `docs/MAP.md`

- Add `Cast`, `Dungeon.casts` and `Dungeon.par` (both default empty), and the `danger.ron` table: name, odds, band. Refuse odds that don't sum to 100, as `Rarities::new` does.
- Add `Dungeon::groups()`, every `Encounter` in `encounters` and in the casts with the floors and phases it can stand on. Move every reader of `.encounters` that asks what could live here onto it. `place_encounters` and the bottom's checks keep reading `encounters`.
- Extend `dungeon::check` to the casts' blueprints, phases and amounts, a sign on each heavy or rare cast, and the coverage rule. A dungeon with no casts skips the coverage rule.
- Add the pure `cast_of(dungeon, blueprints, phase, floor, seed, fixed)`; place its groups in `populate` after the fixed ones, and add its `sign` to the arrival line.
- Test with dungeons built in the test: one address always gives one cast; over many seeds each danger's share is its odds; **adding a second cast to one danger and rarity leaves every other share unchanged**; an uncovered danger is refused; the first dive gets the usual, commonest cast; a dungeon with no casts places what it did.
- Add **cast**, **danger** and **sign (of a cast)** to the glossary. If "sign" clashes with a phase's sign, name the field `trace` everywhere.

Done when: the tests above pass, `data/dungeons` is unchanged and its floors are as they were, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. The bench reads the bands — open (development)

Needs: 1
Scout: `scripts/item.sh --range rating place_encounters`; `scripts/map.sh --sigs bench/src/targets.rs`; `rg -n 'encounters|lineup' game/src/balance.rs bench/src --glob '*.rs'`
Writes: `game/src/balance.rs`, `bench/src/targets.rs`, `bench/src/floors.rs`, `bench/report.*`

- Expose the rating of a freshly spawned blueprint, and a cast's sum on a floor.
- Report each dungeon's casts by floor: danger, rarity, strength as a percent of par, and off target when outside the band.
- Report the sum of today's groups that slice 3 will roll, by floor.
  Why: par starts from it.
- In the dive tables, split deaths by the danger of the floor they fell on.

Done when: the report lists today's strength by floor and would list a cast outside its band (tested on a built dungeon), the report is committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. The Caves' casts — open (design)

Needs: 2
Scout: `cargo rq show GoblinScout GoblinArcher GoblinBrute GoblinShaman CaveBear Boar CaveApe LoneSoldier Rat`; `cargo rq find encounters`; `scripts/doc.sh docs/bible.md voice check`
Writes: `data/dungeons/Caves.ron`, `bench/report.*`, `docs/gdd.md`, `docs/roadmap.md`

- Set `par` from slice 2's figures.
- Move the goblins, rats, beasts and lone soldier into casts. For each stretch write at least one common cast for each danger, plus one uncommon and one rare cast. Use only creatures that exist.
- Make the holders differ in what they ask: goblins posted and patrolling, beasts awake in their halls, one far-above-par sleeper on an otherwise quiet floor.
- Keep the Embers' own war party and shamans as casts of that phase. Keep natives and guardians in `encounters`.
- Write each sign to the bible's voice and checks, marked `[Claude]`.
- Run the balance bench at most three times; bring every cast inside its band, and report which numbers moved.

Done when: no Caves cast is off target, the load check passes in every phase, the GDD's encounter rules say what is built, the report is committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

## Out of scope

- The Castle's casts: written after the owner has played the Caves'.
- New creatures, and variants of known kinds by what they carry or how they behave: the next plan, as more to fill casts with.
- Creatures generated from parts.
- Groups fighting each other: there are two sides today (`situations`, with factions).
- Better finds on heavy floors.

## Connections

**Reads**
- phases: `Cast.phases` limits which casts a floor can roll
- dives: `dive::floor_seed` and the floor pick the cast
- combat: a creature's rating prices a cast (`rating.rs`)

**Read by**
- encounters: the cast's groups are what `populate` places
- telling: the arrival line tells the cast's families and its sign (`announce_arrival`)
- crafting: `Dungeon::materials` reads what the casts' creatures yield

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[encounters]]
- builds_on [[strata]]
- builds_on [[finds]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[0005-rng-streams]]
- builds_on [[0045-the-meter-and-the-rating]]
- relates_to [[stretch-rest]]
- relates_to [[dive-risk]]
