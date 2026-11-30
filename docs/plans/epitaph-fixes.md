---
permalink: roguelike/plans/epitaph-fixes
title: epitaph-fixes
type: note
status: done
open_slices: 0
---

# Plan: epitaph-fixes — the account of a real death, read by the owner
Summary: Bleeding counts as the character's own doing only when they caused it, a bleeding death is told as bleeding out and never as "did for", skills are told in words of their own and never by their raw names, and the death screen's life line is a telling with the ornament budget instead of fixed text.
Read first: `docs/plans/telling.md` (Decisions: the facts of a death, roles, ornaments; slice 5 for occasions), ADR 0035, ADR 0026, `game/CLAUDE.md` (telling, verbs, effect, save), `front/CLAUDE.md`, `data/telling/angles.ron`, `data/telling/fragments/Blow.ron`, `data/telling/fragments/Skill.ron`, `data/telling/fragments/Depth.ron`.

## Goal

The owner died as Martin and read this account (the plan's name is the owner's; the text is the
**account**, not an epitaph, in the glossary's words):

> Bleeding did for Martin. He had been worn down for a long time, and it was his own doing. …
> Martin got as far as …, and was good at blunt, for what that was worth.

Four findings; three are fixed here:

1. `OwnDoing` counted the bleed as Martin's own doing, though a creature's blow opened the wound.
2. "{by} did for {whom}" reads as bad English, and a bleeding death has no words of its own.
3. The life line is fixed text in `front/src/text.rs`: a raw skill name ("good at blunt") and
   "for what that was worth" on every death, outside the ornament budget.
4. Not a bug (the owner: fine): `own-doing` lets `Worn` and `Beyond` in. Left as it is.

## Decisions

- [decision] **Why bleeding was their own doing (the root cause).** An effect has no giver: `ApplyEffect` carries only `target` and `blueprint` (`verbs.rs`: "an effect has no giver yet"), a bleed tick's `Damage` has `DamageCause::Effect { effect }`, and `telling::ledger::damage` maps that cause to no source, so the exchange's striker is `Who::World`. `facts::of_death` adds `OwnDoing` when the last blow's striker is `Who::You` or `Who::World`. Every bleed is therefore the world's, and the world's is the character's own doing.

- [decision] **An effect remembers its giver.** A new saved part on the effect entity, `Giver { seq, name }` (the giver's `SpawnSeq` and its bare name), set when the effect is applied. One concern per part: it is not a field of `Bleeding` or `Timed`. Why seq and name and not an `Entity`: the giver may be dead or gone when the bleed kills, and the ledger must still name it; a seq needs no remapping in saves. `ApplyEffect` gains `giver: Option<Entity>`; `OnHit` passes its attacker, `technique::ride` its actor. Its actor stays the target (the bracket is unchanged). Bump `SAVE_VERSION`.

**The ledger names the giver as the striker of a bleed tick.** In `ledger::damage`, a `DamageCause::Effect` whose effect has a `Giver` records the striker as that giver (`Who::You` when the seq is the player's, else `Who::Creature { seq, name }`), unrolled as today; its distance is from the giver if it is still on the floor, else none. An effect with no giver stays `Who::World`. So:

- [decision] `OwnDoing` fires for terrain, a fall, the character's own spell, and a bleed the character gave themselves; a bleed a creature gave is that creature's, and it is the killer.
- [decision] The telling plan's facts table changes its `OwnDoing` row to say so.

- [decision] **`Blow` knows a bleed.** `Fact::Blow` gains `bled: bool` (`#[serde(default)]`, so old records read as not bled), set when the killing damage came from an effect with `Bleeding`. `who` is the giver's name when the giver was a creature, so `{the_killer}` and the `Creature` condition work for a bleed. `last_hurt` carries the same flag to `of_death`. Why a flag beside `fall` and not one `How` enum: records are kept in the lineage file, and a defaulted field needs no migration.

**Bleeding has its own words, and "did for" goes.** Two conditions beside `Fall`/`NotFall`: `Bled` and `NotBled`. Every `Blow` fragment that words a strike (all with `NotFall` today) gains `NotBled`, so a bleeding death is told only by bled fragments. `blow-did-for` is removed and replaced, keeping three headlines for a strike. The words, `[Claude]` until the owner passes `docs/telling/samples.md`:

| id | role | tone | when | text |
| --- | --- | --- | --- | --- |
| `blow-death-of` | Headline | Flat | NotFall, NotBled | {by} was the death of {whom} |
| `blow-bled-out` | Headline | Flat | Bled | {who} bled out |
| `blow-bled-to-death` | Headline | Hard | Bled | {who} bled to death |
| `blow-bled-cut` | Headline | Wry | Bled, Creature | {who} bled out from {the_killer}'s cut |
| `blow-too-much-blood` | Headline | Gentle | Bled | {who} lost too much blood |
| `blow-bled-in-the-end` | Close | Flat | Bled | In the end {they} bled out |
| `blow-bled-all` | Close | Gentle | Bled | Then {they} bled out, and that was all |
| `blow-cut-enough` | Close | Hard | Bled, Creature | {the_killer}'s cut was enough |
| `blow-bled-then` | Aside | Flat | Bled | then {they} bled out |
| `blow-wound-rest` | Aside | Hard | Bled | the wound did the rest |
| `blow-blood-ran-out` | Aside | Gentle | Bled | {their} blood ran out |

- [decision] **Depth asides attach to Blow headlines by key, not by id list.** `Depth.ron` repeats the same nine Blow headline ids in three `on:` lists; renaming one and adding four would edit all three. `on` also takes a (fact, role) entry, meaning every fragment of that key, and the three lists become that entry.
- [why] Attaching by key, not by id list: the repeated list is the batch edit the memory "Fix the need for batch edits" warns of.

- [decision] **A skill is told in words of its own.** `data/telling/skills.ron`: one entry per skill name with `at` (what doing it is, after "good at" / "trained in" / "a gift for": Blunt, "swinging a club") and `with` (the thing, after "handy with" / "knew … well": Blunt, "a club"). Fragments use `{skill_at}` and `{skill_with}`; `{skill}` (the raw name) is removed and refused at load. A skill with no entry is not told: a fragment needing its words is skipped, and when none is left the `Skill` fact goes untold. Why its own file: a skill's words are a telling concern, not a field of the skill (one concern per part). Drafts for every skill in `data/skills.ron` are written by the slice, `[Claude]`-marked.

**The life line is a telling.** The fixed line in `front/src/text.rs` ("got as far as …, and was good at …, for what that was worth") becomes a telling of a new occasion, `Life`:

- [decision] *Facts*: `Depth` and `Skill` from the record's death facts, less any the account already stated (`tell` reports the keys it stated). A death outside a dungeon has no `Depth`, so the camp wording ("got no further than camp") goes.
- [decision] *Angles* in `angles.ron`, occasion `Life`: `reach` (`Has(Depth)`: `Depth` first, `Skill` late) and `known-for` (`Has(Skill)`, no `Depth`: `Skill` first). No fallback: with neither fact there is no line.
- [decision] *Speaker*: the narrator, at most one sentence. Its ornament is drawn on the same budget and bar as the account's, so "for what that was worth" appears only when that budget allows it.
- [decision] *Seed*: derived from the account's stored seed, so no new field in the `Record`.
- [decision] `legacy::summary` tells it into a new `LifeView.life: Option<String>`; `front::text` shows it as is and builds no words of its own.

## Slices

### 1. Bleeding remembers who caused it — done (development)

- Reproduce first, in `facts.rs` tests: a creature's `OnHit` bleeding kills the player (a bleed
  with damage enough to finish them, through the real `ApplyEffect` and `BleedTick` path); assert
  `OwnDoing` is absent and the last exchange's striker is that creature. A bleed the player gave
  themselves (an `ApplyEffect` with `giver: Some(player)`) keeps `OwnDoing`. Confirm the first
  fails on today's code.
- Add the `Giver { seq, name }` part (`entity.rs`, on the saved list; Decisions, "An effect
  remembers its giver"); bump `SAVE_VERSION`.
- Add `giver: Option<Entity>` to `ApplyEffect`; its Do attaches `Giver` to the spawned effect when
  set. Pass the attacker from `OnHit`'s reaction and the actor from `technique::ride`; tests that
  build `ApplyEffect` pass `None`. Update its doc comment and `game/CLAUDE.md`'s verbs line.
- In `ledger::damage`, resolve an `Effect` cause's `Giver` as the source (Decisions, "The ledger
  names the giver").
- Add `bled` to `Fact::Blow` and to `last_hurt` (Decisions, "`Blow` knows a bleed"); `who` is the
  giver's name for a creature's bleed. Update the `bleeding_or_a_fall_…` test to the new rule and
  rename it.
- Update the telling plan's `OwnDoing` row (`docs/plans/telling.md`, Decisions, the facts table).

Done when: the new tests pass and the first failed before the change, `scripts/check.sh
--changed` is green, the slice is marked done and committed.

### 2. A bleeding death is told as bleeding — done (development)

- Add `Bled` and `NotBled` to the fragment conditions in `telling/words.rs`, beside `Fall` and
  `NotFall`, reading `Fact::Blow { bled, .. }`.
- In `data/telling/fragments/Blow.ron`: add `NotBled` to every fragment with `NotFall`; remove
  `blow-did-for`; add the eleven fragments in Decisions' table. Keep the file's `[Claude]` line.
- Let a `Depth` fragment's `on` name a (fact, role) as well as ids (Decisions, "Depth asides
  attach … by key"); replace `Depth.ron`'s three id lists with the (Blow, Headline) entry. Mirror
  both data files in `fixtures/data/` with `scripts/fixtures.sh` (the format changed).
- Tests: a death with `bled` and a creature giver is told only by bled fragments over 200 seeds;
  no telling of any fact set contains "did for".
- Regenerate `docs/telling/samples.md` (`scripts/tell.sh`) and the proof (`scripts/tell.sh
  proof`); add a bleeding fact set to the samples if `tell.sh` has none.

Done when: `rg "did for" docs/telling/samples.md` finds nothing, the samples show the bled
headlines, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. Skills have words of their own — done (development)

- Add `data/telling/skills.ron` (Decisions, "A skill is told in words of its own") with an entry
  for every skill in `data/skills.ron`; load it in `words::Words::load` into the telling content.
- Add `{skill_at}` and `{skill_with}` to the realiser's fills; refuse `{skill}` in any fragment at
  load; skip a fragment whose skill words are missing, and leave `Skill` untold when none is left.
- Rewrite every `{skill}` in `data/telling/fragments/Skill.ron` (and any other fragment file using
  it) to the fitting fill: "good at", "trained in", "getting better at", "a gift for" take
  `{skill_at}`; "handy with", "knew … well", "knew … better than most of us" take `{skill_with}`.
- Tests: loading refuses a fragment with `{skill}`; a skill with no entry is never named; a test
  over `testkit::data()` that every skill in the data has an entry (compares with the data, pins
  no words).
- Mirror into `fixtures/data/` (`scripts/fixtures.sh`); regenerate the samples and the proof.

Done when: no fragment in `data/telling/` contains `{skill}`, the samples name no skill by its raw
name (`rg -i "good at (blunt|slashing|piercing|archery)" docs/telling/samples.md` finds nothing),
`scripts/check.sh --changed` is green, the slice is marked done and committed.

### 4. The life is told — done (development)

- Add the occasion `Life` and its two angles to `data/telling/angles.ron` (Decisions, "The life
  line is a telling"); the narrator speaks it, at most one sentence.
- Make `tell` report the fact keys it stated; `legacy::summary` tells the life from the record's
  `Depth` and `Skill` facts less those keys, seeded from the account's seed, into a new
  `LifeView.life: Option<String>`. A record with no facts has no life line.
- The life telling shares the account's ornament budget and bar (one per telling, 1 in 5, barred
  12 tellings).
- Tests: a record whose account stated `Depth` tells no `Depth` in its life; a death outside a
  dungeon with no skill words has no life line; the life never carries an ornament barred by the
  account just told.
- Add life samples to `scripts/tell.sh`'s output and regenerate the samples.

Done when: the tests pass, the samples show life lines with no raw skill name and "for what that
was worth" no more often than the ornament budget allows, `scripts/check.sh --changed` is green,
the slice is marked done and committed.

### 5. The death screen shows the told life — done (development)

- In `front/src/text.rs`, replace the fixed life line (`far` and `life_line`) with
  `life.life`; when it is `None`, the `Account.life` line is empty and drawn as nothing (check the
  gui's death screen draws no blank row for it).
- Update the `front` tests that pinned the fixed line to read the told one from the frozen
  fixtures; run `scripts/fixtures.sh` if slice 4 changed the data's format.
- `scripts/shots.sh --check`; `--update` the death-screen shot if it moved, and commit it.

Done when: `front/src/text.rs` builds no words about skill or depth, `scripts/tell.sh` samples
show no "did for" and no raw skill names, `scripts/check.sh` (whole) and `scripts/check.sh docs`
are green, the slice is marked done and committed.

## Out of scope

- Finding 4: `own-doing` admitting `Worn` and `Beyond` (the owner: fine).
- Givers for effects other than bleeding being told (an opening, a binding): the `Giver` part
  records them, but no fact reads it yet.
- Rewording other `Blow` fragments beyond `blow-did-for`; the owner strikes by id from the samples.

## Connections

Exempt: extends telling; its mechanisms are listed in `docs/plans/telling.md`.

## Relations

- part_of [[Plans]]
- builds_on [[telling]]
- builds_on [[0035-told-text-is-built-from-facts]]
- builds_on [[0026-legacy]]
