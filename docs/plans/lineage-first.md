---
title: lineage-first
permalink: roguelike/plans/lineage-first
type: plan
status: open
open_slices: 1
---

# Plan: lineage first

Summary: The lineage rhythm arrives in hours: a character fixes a hold on a way-landing to start later dives there, the phase turns on coming home instead of being picked, the last life's remains wait where it fell, the woman keeps the camp's inn, the one-armed man comes back to it with a lie the evidence below can expose, and a lineage bot checks that a third life meets what the first caused.
Read first: `docs/briefs/lineage-first.md` (Settled with the owner), `docs/gdd.md` (Dives; Phases; Legacy; The first dive), `docs/plans/prosperity.md`, `docs/plans/camp-growth.md`, ADR 0026, ADR 0027, ADR 0035, `game/src/dive.rs` (`descend`), `game/src/base/legacy.rs` (`Record`, `Gap`).
Crate: game (layer 9); paths as of 2026-12-25, after `game-split`, `core-lift` and `base-lift`.

## Goal

The premise is meeting your own past, wrongly, again and again. Today it waits for 0.4: every dive starts at floor 1, the player picks the phase, and nothing of a predecessor is met in the dungeons. This plan builds the cheapest parts of that rhythm. Lives reach a bottom inside a session, the wheel turns by itself, and a second life meets the first one's body and the first one's lie. Nothing here adds flat power: a hold dies with its character, and what remains hold is paid for by reaching them.

## Decisions

- [decision] **A hold fixes a way-landing for its character.** A hold is a consumable. Used on a way-landing, it lets that character start any later dive there. Each dungeon has one hold noun (the Caves' is not the knotted rope, which climbs down; a castle's is a postern key), named in the dungeon's data. Holds are scarce, not rare, are found below, and are sold at the inn (`prosperity`).
- [why] Owner, 2026-12-17: the GDD's way-landing start makes a bottom reachable in a session (`docs/gdd.md`, Dives: "the pacing targets do not add up without it"), and a cost keeps it a choice. One verb and one noun per dungeon keep each dungeon's character, and the player learns one thing.
- [decision] **A hold dies with its character.** Fixed landings are kept on the character, never written to the record, and the next character starts at floor 1. A used hold stays on its landing as a sign, a worn thing the next character sees, and it is no start.
- [why] Owner, 2026-12-18: reaching a predecessor's body is the cost of what it left, and an inherited start would skip it. A fresh character rarely reaches that depth anyway, so the start would only help the very skilled.
- [decision] **The phase turns when you come home, and the chooser goes.** `WaitForPhase` and the camp's phase list are removed. Coming home from a dive that reached a way-landing moves the wheel one place. The gap between lives moves it by a roll from legacy's gap. The first dive stays fixed (`first_dive` in `data/camp.ron`).
- [why] The GDD's rule (`docs/gdd.md`, Phases: "nobody waits for a phase and nobody picks one"). Waiting for a phase is the anti-pillar, and going home costs the phase, which is what makes pushing on a choice.
- [decision] **The last life's remains lie where it ended.** A record that ended on a floor leaves remains in that dungeon. The first dive of any later character to reach that floor (a depth, since floors are rerolled) stamps them on arrival. They hold the record's gear as the gap left it: legacy's `Gap.survives` decides what lasts, as it does for ruins. They offer three choices: take, bury, or leave. Only the last life's remains are placed. Ruins stay at camp, as built.
- [why] The GDD (Legacy: "the last life's remains are placed where it ended") was never built. Owner, 2026-12-17: remains may hold gear, because reaching them is the cost. Remains and ruins are different things: remains are the body below, ruins are the camp's memory. That ends the apparent contradiction between the GDD and the `legacy` plan.
- [decision] **The woman keeps the inn.** She is the one-armed man's wife or kin, come looking for him. She arrives at the first character's first homecoming, or at the next life's start if that character never came home. She keeps the lean-to, which is the inn's first stage (`prosperity`), and speaks as the camp's teller: her homecoming lines about the fallen are a `telling` speaker with her own angle.
- [why] Owner, 2026-12-17. She is the camp's first person with a reason to stay (the dungeons pay) and a reason she came (him). "The teller is a place" (`docs/gdd.md`, Judgement): the inn is that place.
- [decision] **The one-armed man comes back as the trader when the inn becomes an alehouse,** drawn by its fame on the roads. Asked about his friend, he lies (told from a false set of facts) or says nothing.
- [why] Owner, 2026-12-17: the man who opened the first hour returns as a figure with a wrong tale, the brief's E1.
- [decision] **Evidence exposes him, and all of it is optional.** The den (`LostArm`) gains the friend's remains with a locket, and the man's severed hand with its ring. Showing him the locket or the ring, or saying "I saw him leave" (only the first character can say it, because only they saw him go), exposes him. He is thrown out and the camp loses its trader.
- [decision] **He is the household `the trader`, and the only one.** It is no longer drawn by goods income: it arrives when the inn becomes an alehouse, and never again once he is thrown out. While he trades there, what is bought for a building site arrives after 1 homecoming instead of `arrives` (3); without him, 3.
- [why] Owner, 2026-12-28. Selling never needed a trader, so losing him would otherwise cost nothing; slower orders are a price the player feels, and nothing gets locked.
- [why] Owner, 2026-12-17. Evidence found by reaching a place, and a line only the witness can say, make the lineage's memory into play. Unengaged, the story still moves with the gap.
- [decision] **After he is exposed, she stays a few months, then leaves without a word.** She leaves at the first homecoming after a medium or longer gap, or after a few homecomings, whichever comes first. The inn then stands empty for a few homecomings or until a gap. Then a stranger, a random keeper, takes it up. While it is empty, the inn sells nothing and lends nothing, and the purse is kept untouched. There is still always an inn.
- [why] Owner, 2026-12-18. Cycles, not dates: the player never sees a count. The empty inn is what her leaving costs, felt as a stretch without holds.
- [decision] **A lineage bot is the judge of the bet.** The bench gains a run of five lives in a row. It reports how often a later life meets what an earlier one caused: remains reached, a hold's sign seen, the man exposed.
- [why] Brief, wildcards: it is the only automated judge of the premise. Shortening the life (the brief's F1) waits on its numbers (owner, 2026-12-17).

## Slices

### 1. Holds and the way-landing start — done (development)

Needs: none
Task: T65
Scout: `scripts/item.sh --range descend game/src/dive.rs`; `scripts/item.sh --range is_landing game/src/dungeon.rs`; `scripts/item.sh --range Kept game/src/state/mod.rs`; `cargo rq show KnottedRope Caves`; `cargo rq has Descends`; `rg -n 'enter\|descend' front/src/session/play.rs`
Writes: `game/src/dive.rs`, `game/src/dungeon.rs`, `game/src/state/mod.rs`, `game/src/verbs.rs`, `game/src/entity.rs`, `data/dungeons/*.ron`, `data/entities/` (one hold per dungeon), `front/src/session/`, `fixtures/data/`, `docs/gdd.md`, `docs/glossary.md`

- Add a `Holds` part. Each dungeon names its hold blueprint, and a dungeon without one has no way-landing start.
- Add a `Fix` verb that spends a hold on the way-landing the character stands on. It records the landing on the character (`Kept.held`, by dungeon and floor) and leaves the hold on the tile as a sign.
- At a dungeon's entrance, if the character holds landings there, offer a start list (floor 1 and each held landing). `descend` starts on the chosen floor.
- Keep `held` out of the `Record`, and test that the next character starts at floor 1.
- Set the hold's find chance in the dungeon's tables. Test fixing, starting there, and refusal off a landing.
- Change the GDD's Dives `Now:` line.

Done when: the tests pass, a front test drives a held-landing start, `scripts/check.sh` is green, the slice is marked done and committed.

### 2. The phase turns on coming home — done (development)

Needs: none
Task: T66
Scout: `scripts/item.sh --range WaitForPhase game/src/verbs.rs`; `scripts/item.sh --range wait_for wait_refusal phases game/src/phase.rs`; `scripts/item.sh --range start_waiting front/src/session/play.rs`; `scripts/item.sh --range Gap build_ruins game/src/legacy.rs`; `rg -n 'WaitForPhase\|ChoosePhase' front gui`
Writes: `game/src/phase.rs`, `game/src/verbs.rs`, `game/src/dive.rs`, `game/src/legacy.rs`, `game/src/cost.rs`, `data/legacy.ron`, `front/src/session/`, `gui/src/` (the key and help line), `README.md`, `docs/gdd.md`

- On `Ascend` to camp from a dive that reached a way-landing, move `state.phase` one place along the wheel. Say it in one camp line: the phase's air, never its name as a number.
- Across the gap, move it by a roll on legacy's RNG stream, with a range per gap in `data/legacy.ron`.
- Remove `WaitForPhase`, its cost, the `ChoosePhase` list and the key. The first dive stays fixed.
- Test the turn after a landing, no turn after a dive that reached none, and the roll across each gap.
- Update README's Controls and the GDD's Phases.

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 3. Remains where they fell — done (design)

Needs: 1
Task: T67
Scout: `scripts/item.sh --range Record record Gap LINEAGE_VERSION game/src/base/legacy.rs`; `scripts/item.sh --range Place game-core/src/base/dive.rs`; `scripts/item.sh --range first_dive_floor game/src/base/vault.rs`; `scripts/item.sh --range tell game/src/base/telling/tell.rs`; `cargo rq show AbandonedCamp`
Writes: `game/src/base/legacy.rs`, `game/src/dive.rs`, `game/src/base/vault.rs`, `game-core/src/base/verbs.rs`, `game/src/base/telling/`, `data/entities/Remains.ron`, `data/telling/`, `data/legacy.ron`, `docs/gdd.md`, `docs/glossary.md`

- Keep the last record's remains pending in the lineage file: dungeon, floor, and gear filtered by the gap's `survives`.
- On arrival at that depth in that dungeon, place them on a reached tile away from the arrival. A held landing's sign is placed the same way when the next character reaches it.
- Remains offer take (the gear, as found), bury (a small boon and a told line, the boon chosen in this slice and recorded in the GDD) and leave. Taking or burying clears them, and leaving keeps them for the next dive there.
- Remains are told by `telling` from the record's facts, as the camp's ruins are.
- Settle in the GDD and the `legacy` plan that remains are below and ruins at camp.
- Test placement at depth, that the gap takes what `survives` says, and each choice.

Not beside `prosperity` slice 2: both bump the lineage file version.

Done when: the tests pass, the remains' shot is seen, `scripts/check.sh` is green, the slice is marked done and committed.

### 4. The woman at the inn — done (design)

Needs: none
Task: T68

Waits on `prosperity` slices 6 (the keeper's words) and 7 (the inn's services); dispatch after both land.

Scout: `scripts/item.sh --range arrival_lines Scene game/src/base/camp/scene.rs`; `scripts/item.sh --range populate game/src/start/populate.rs`; `scripts/item.sh --range tell_as game/src/base/telling/tell.rs`; `cargo rq find keeper`
Writes: `game/src/base/camp/`, `game/src/start/populate.rs`, `game/src/base/telling/`, `data/entities/` (the woman), `data/telling/`, `data/camp.ron`, `docs/bible.md` (her lines' voice, owner-checked), `docs/gdd.md`

- Spawn her at the inn from the first character's first homecoming, or at the next life's start if that character never came home.
- Make her the keeper prosperity's services speak through.
- Give her a `telling` speaker with her angle (she asks after the one-armed man, and tells the fallen as the inn heard them). Her lines are checked with the `lore` agent against the bible's voice.
- Test her arrival on both paths and that her lines hold no digits.

Done when: the tests pass, her first homecoming is seen in a shot, `scripts/check.sh` is green, the slice is marked done and committed.

### 5. The one-armed man's return and exposure — open (design)

Needs: 3, 4
Task: T69

Waits on `prosperity` slice 5 too (the inn's stages); dispatch after it lands.

Scout: `cargo rq show LostArm CaveApe Sabre`; `scripts/item.sh --range Kept game-core/src/base/state/mod.rs`; `scripts/item.sh --range Facts game-core/src/base/telling/record.rs`; `rg -n 'first_dive_fixed' game/src game-core/src`
Writes: `data/vaults/LostArm.ron`, `data/entities/` (the friend's remains, the locket, the hand, the ring, the man as trader), `data/camp/households.ron`, `data/prosperity.ron`, `game/src/base/camp/`, `game/src/base/prosperity.rs`, `game-core/src/base/verbs.rs`, `game-core/src/base/state/mod.rs` (`Kept`), `game/src/base/telling/`, `game/src/base/legacy.rs`, `bench/src/lineage.rs`, `data/telling/`, `docs/gdd.md`, `docs/bible.md`

- Add the friend's remains, locket, severed hand and ring to the den.
- Record on the lineage who saw the man leave (the first character, by name) and keep it across lives.
- When the inn becomes an alehouse, he arrives as the trader (the household `the trader`, no longer drawn by income). Asked about his friend, he lies from a false fact set or says nothing.
- While he trades, a bought order arrives after 1 homecoming instead of 3; the faster count is data beside `arrives`.
- Add a camp verb, `Confront`, listing what the character can show (the locket, the ring) or say ("I saw him leave", only for the witness). Using it throws him out for good: no trader comes again, and orders are back to 3 homecomings.
- After that, she leaves as the Decisions say. The inn stands empty (no sales, no lending, the purse kept), then a stranger keeper takes it, drawn from a list.
- Rewrite the `[Claude]` drafts (his lines, the sabre beside the ape, "a goblin took it") with the owner. Test each path, including no evidence at all.
- Count the man exposed per later life in the lineage bot (`bench/src/lineage.rs`, slice 6's count left to this slice).

Done when: the tests pass, each path is driven through a `front::Session`, `scripts/check.sh` is green, the slice is marked done and committed.

### 6. The lineage bot — done (development)

Needs: 1, 2, 3
Task: T70

The competent bot it runs is built (`bot-bracket` slice 6).

Scout: `scripts/map.sh --sigs bench/src`; `scripts/item.sh --range run_all bench/src/jobs.rs`; `scripts/item.sh --range new_in_lineage game/src/start.rs`
Writes: `bench/src/lineage.rs`, `bench/src/main.rs`, `bench/targets.ron`, `bench/report.*`, `game/src/balance/`, `game/src/remains.rs`, `game/src/dive.rs`, `game-core/src/base/state/`

- Give `game::balance` a public way to run one competent life from a lineage start (`start::new_of`, then the dressed bot), so the bench never reaches into the game's internals.
- Teach that bot to come home at a landing, fix a hold it can, and start at a held landing.
- Count remains reached and holds' signs seen in the life's kept state, set where the game resolves them; the bench reads them and counts nothing by inference.

- Run five lives in a row with the competent bot over N seeds, through deaths, gaps and homecomings.
- Count per later life: remains reached, a hold's sign seen and a held-landing start used (the man exposed is slice 5's). "Reached" and "seen" are counted where the floor lays them on arrival at their depth (`remains::lay`).
- Add the lineage bot to the indicator run (the report's Lineage section, 8 lineages a build) and `cargo balance --lineage`, which plays it alone and prints only that section. Its targets are guesses, marked so, for the owner's F1 call.

Done when: the run produces its headline on the shipped data, `scripts/check.sh` is green, the slice is marked done and committed.

## Out of scope

- Shortening the life (F1): it waits on slice 6's numbers.
- Judgement, settlers, tellers beyond the woman, creeds and heirs (0.4).
- The talking system: confronting him is a verb with a list, not a conversation.
- How the inn's stages are built and laid out (`prosperity`, `camp-growth`).

## Follow-ups

- Remains of earlier lives than the last, chosen by renown (`docs/gdd.md`, Legacy).
- What the stranger keeper believes and tells.

## Connections

**Reads**
- legacy: the record's place and gear, and the gap's `survives` and roll *(planned: lineage-first 3)*
- settlers: the inn and its stages decide when she keeps it and when he returns *(planned: lineage-first 4)*
- telling: her lines and his lie are speakers over facts *(planned: lineage-first 4)*

**Read by**
- dives: a dive starts at a held landing
- phases: the wheel turns on coming home
- legacy: remains wait below for the next character *(planned: lineage-first 3)*

## Relations

- part_of [[Plans]]
- builds_on [[Lineage first]]
- builds_on [[prosperity]]
- builds_on [[camp-growth]]
- builds_on [[0026-legacy]]
- builds_on [[0027-phases]]
- builds_on [[0035-told-text-is-built-from-facts]]
- relates_to [[dives]]
- relates_to [[legacy]]
- relates_to [[telling]]
