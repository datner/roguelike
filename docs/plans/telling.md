---
permalink: roguelike/plans/telling
title: telling
type: plan
status: done
open_slices: 0
---

# Plan: telling — text that is told is built from facts, by a speaker with an angle
Summary: A death's account, a ruin's epitaph and every later line a person in the world says are built from recorded facts by a speaker who chooses an angle, worded from fragments keyed by fact and role, with ornaments and tics on a budget, so the same facts never give the same shape twice.
Read first: `docs/bible.md` (Tone, The game's own voice, By kind of text), `docs/gdd.md` (Legacy, Judgement), `docs/look.md` (The death screen), `game/CLAUDE.md` (grammar, view, legacy), `docs/plans/legibility.md` (the death chain), ADR 0004, ADR 0005, ADR 0026.

## Goal

The death screen's account is three fixed sentences with slots, and the bible's other told texts
(an epitaph, hearsay, what a teller says of a life) have nothing behind them at all. Fixed
sentences read as a form after the third death, and a pool of whole sentences gives every text
the same shape whatever happened. When this plan is built, a told text starts from what the
simulation recorded, a speaker picks what the text is *about*, and the sentences are assembled
from parts that are worded by the job they do in it. The owner's two examples are the target,
the same facts and voice with a different structure and emphasis:

- "Ana had been tired since well before the third floor of the Caves. Tired is how two goblins
  happen. One of them landed the blow."
- "Ana could put an arrow wherever she liked. The goblin that killed her was close enough to
  touch. There had been two of them, and she had been tired a while."

## Decisions

- [decision] **Three layers, each data.** *Facts* (what happened; code gathers them), *angles* (what a text is about; `data/telling/angles.ron`), *fragments* (the words; `data/telling/fragments/`). A telling is: gather facts, the speaker picks one angle the facts support, a planner chooses and orders facts under that angle's pulls, each (fact, role) is worded by a fragment, a realiser joins them.
- [why] Three layers, not one, because wording alone varies the words and leaves the shape; the angle varies the shape. All three are content, per ADR 0004.
- [decision] **A fact is typed and weighed.** `Fact` is an enum with its numbers and names, plus a `weight` 0–100 saying how much it mattered (two goblins: low; five: high). No fact is ever invented by wording: a fragment names the facts it states, and a test proves a telling states nothing outside its facts.
- [why] Facts are typed and weighed because the account is the game telling the player why they died; legibility forbids a nice line that did not happen.
- [decision] **The facts of a death**, from what the simulation has or can cheaply keep:

| Fact | From | Fires when |
| --- | --- | --- |
| `Blow` (who, with what, how much) | `DeathView.killer`, `amount` | always |
| `Numbers` (n) | `DeathView.outnumbered` | n ≥ 1 |
| `Spent` (rest, stamina, mana, arrows) | budgets at death | a pool the character used this fight is at nil |
| `Asleep`, `JustWoken` | `DeathView.resting`, `just_woken` | set |
| `Cornered` | free tiles beside the character at death | at most one |
| `BadLuck` (missed k of n) | the ledger | k ≥ 3 misses or grazes in the last 5 attacks at 60% or better |
| `NoEffect` (hits, total damage) | the ledger | ≥ 3 hits landed in the fight for under a tenth of the killer's health |
| `OutOfReach` (best skill, the killer's distance) | `Record` skills, the ledger | the best skill is ranged or a spell and the killer stood adjacent for the last 3 turns |
| `Fled` | the ledger | the last 3 moves each ended further from the killer |
| `OwnDoing` | `DeathView.killer` | the killer is terrain, a fall, the character's own spell, or a bleed the character gave themselves (a bleed a creature gave is that creature's; an effect remembers its giver, `Giver`) |
| `Depth` (dungeon, floor, deepest of the lineage?) | `DeathView.floor`, lineage records | in a dungeon |
| `Skill` (best skill, level) | `legacy::record` | always |
| `Hurt` (health entering the fight) | the ledger | under half when the fight began |
| `Favoured` | the ledger's first exchange | the fight began with health over half, no pool spent, at most one enemy beyond the first, and, for a ranged or spell skill, the killer four or more tiles away |
| `Worn` (fights, turns) | the ledger's wear tally | three or more fights since health was last full, or health under a third for 30 turns or more |
| `NoBigBlow` | the ledger | no single blow of the fight took over a third of full health |
| `Fresh` | the ledger | health over two thirds and no pool spent when the fight began |
| `Quick` | the ledger | the fight lasted four exchanges or fewer, or the last blow took half of full health |
| `Nearly` | the killer's health at the blow | the killer was under a fifth of its health |
| `Stayed` | the ledger | health under a third for three turns or more with a free step away from every enemy, none taken |
| `Beyond` | lineage records, the wear tally | the floor is the lineage's deepest and the character arrived on it `Hurt` or `Spent` |

  The upper rows are things that happened; the lower eight are *readings*, judgements over the
  fight as a whole, and they are what angles are mostly made of. More are added with the systems that make them (a deed, a truce, a find used); adding a fact
  is one enum arm, its gathering, and fragments for the roles angles ask of it.
- [decision] **The ledger.** A saved part on the player: the last 16 exchanges of the current fight (who struck whom, the odds shown, the outcome, the damage, the distance, the mover's step), the state the fight began in (health, pools, the killer's distance, the count), and a *wear tally* that outlives a fight (fights since health was last full, turns spent under a third of health, health and pools on arriving at each floor). The exchanges are cleared when no hostile has been in view for 20 turns; the tally when health is full. It reads the same values the log's why-lines print, draws no randomness and changes no rule.
- [why] The ledger keeps the exchanges and the tally because misses, grazes, flight and wasted hits are gone the moment they are logged; the account needs the last minute, not the last blow.
- [decision] **An angle is a reading of the whole death, not a fact put first** (the owner, 2026-11-16: the ironic angle, the slow decline). It is an attitude a teller takes to what happened, and it has reasons for what it shows and hides. An angle in `angles.ron` has:
  - `reading`: conditions over several facts together (present, absent, a weight at least n).
    Each met condition gives a strength, and the angle's `fit` is the weakest of them; an
    angle is a candidate at fit 40 or more. The irony is not "the skill was out of reach", it
    is "they were good at range, the fight was theirs to lose, and they died at arm's length".
  - `wants`: facts it would like told, each with a place (`first`, `early`, `late`, `last`)
    and optionally a role. A pull, not a slot: a wanted fact that is absent is skipped.
  - `shuns`: facts it tries to leave out, each with its reason in a comment. A push, not a
    ban; `never` marks the few that would contradict the angle if told.
  - `tone`: a tag (wry, flat, gentle, hard) that fragments carry too, so the angle leans to
    fragments in its own tone.

  The first set, for the account:

| Angle | What the teller is saying | Reads as that when | Wants, in order | Tries to leave out, and why |
| --- | --- | --- | --- | --- |
| `ironic` | the thing they were good at should have settled it | `Skill` is ranged or a spell, `Favoured` or `Fresh`, `OutOfReach`, and its ammunition or mana is not `Spent` | `Skill` first, `Blow` early, `Numbers` late | `Depth`, `Beyond` (an achievement would cover the shame); `BadLuck` (an excuse) |
| `slow-decline` | they were worn away, and the end was only the last of it | `Worn`, `NoBigBlow`, and `Spent` or `Hurt` | `Spent` or `Hurt` first, `Depth` early, `Blow` last | `Skill` (it did not save them); `BadLuck`, `Quick` never |
| `sudden` | they were fine, and then they were not | `Fresh`, `Quick` | `Blow` first, `Fresh` early | `Depth`, `Skill` (nothing led up to it); `Worn` never |
| `overreach` | they went further than they could carry | `Beyond` | `Depth` first, `Hurt` or `Spent` early, `Blow` last | `BadLuck`, `Numbers` (the choice did it, not the fight) |
| `swarmed` | the count decided it | `Numbers` of 2 or more, not `Favoured` | `Numbers` first, `Blow` early, `Cornered` late | `Skill`, `BadLuck` (no skill or luck answers a count) |
| `robbed` | they did it right and the dice did not care | `BadLuck`, and `Favoured` or `Nearly` | `Nearly` or `Favoured` first, `BadLuck` early, `Blow` last | `Spent`, `Worn`, `Stayed` (there is no lesson, so none is offered) |
| `outclassed` | there was never a way to win it | `NoEffect`, not `Favoured`, not `Nearly` | `NoEffect` first, `Blow` early, `Skill` late | `BadLuck` (it was not luck); `Depth` |
| `stayed` | they could have left | `Stayed` | `Stayed` first, `Hurt` early, `Blow` last | `Cornered` never; `Numbers`, `BadLuck` (reasons to pity them) |
| `caught` | they ran, and not far enough | `Fled` or `Cornered`, not `Stayed` | `Fled` first, `Cornered` early, `Blow` last | `Skill` (they had stopped using it) |
| `unready` | it began without them | `Asleep` or `JustWoken` | that first, `Blow` early | `BadLuck`, `NoEffect`, `Skill` (they never got to try) |
| `own-doing` | nobody else was needed | `OwnDoing` | `Blow` first, `Skill` late | `Numbers`, `Depth` |
| `plain` | someone died, and that is all there is | no other angle fits (a `fallback`), at a fixed fit of 40 | `Blow` first, `Depth` late | everything else |

  `plain` qualifies whenever nothing else does, so a death with nothing notable gets one
  plain line and no invented drama; a death with a reading is told from it (the proof: as
  one candidate among others at 40, `plain` took 46% of the floor bot's deaths). The owner's first example is `slow-decline` and the second `ironic`.
- [decision] **The speaker chooses among the angles that fit.** The chance of each candidate is its fit, times the speaker's temper for it, halved if that voice used it in either of its last two tellings (kept with the ornament bar). The same death can be told as `ironic` by one speaker and `swarmed` by another, and both are true.
- [decision] **A planner turns the angle's pulls into a layout.** Each fact the speaker knows scores its weight, plus 40 if the angle wants it, minus 60 if the angle shuns it; a `never` is removed. The planner takes the angle's first present want as the lead, then the best-scoring facts at 50 or more, to four in all. Wanted facts go to their places; the rest fall in the order things happened (the state going in, the fight, the blow, what it amounted to). A fact without a wanted role takes one from where it lands: the lead is the headline, a fact that explains the one before it (a table of which fact can cause which) is a cause, a light one an aside, the last a close. A shunned fact that still scores 50 (the deepest floor any of the lineage reached, under `ironic`) is told only as an aside, never a sentence of its own: this is "tries to leave out". The rest go untold, and the dim numbers line under the account still carries the exact chain. Why a planner and not a fixed layout per angle: an angle then yields many shapes as the facts around it change, and a new fact needs no change to old angles.
- [decision] **A role is the job a fact does in a text**: `headline` (a sentence of its own, opens), `cause` (explains the fact before it), `aside` (a clause hung on another sentence), `turn` (sets up a contrast with what follows), `close` (the last short sentence). A fragment is keyed by (fact, role) and typed by form (sentence, clause, noun phrase), so "tired" is "Ana had been tired since well before the third floor" as a headline, "and she had been tired a while" as an aside, and "Tired is how two goblins happen" as a cause. Each key has at least three fragments before its angle ships (checked at load).
- [decision] **The realiser joins, it does not write.** It walks the angle's layout, picks a fragment per (fact, role), and joins by form: sentence + sentence with a full stop; sentence + clause with a connective from `connectives.ron` chosen by the pair of roles (", and", ". There had been", "; "). It enforces the bible mechanically: no sentence over fifteen words (a join that would exceed it becomes two sentences), no exclamation mark, at most three sentences for the account's told part.
- [decision] **Referring expressions.** The realiser tracks who has been mentioned. First mention is the full form ("Ana", "two goblins", "a goblin's blow"); later ones are shorter ("she", "one of them", "the goblin that killed her"). A pronoun is used only when the last-mentioned referent of that pronoun is the one meant; a new paragraph starts again from the name.
- [why] Later mentions are shorter, which the fixed account lacks: it repeats "Ana" because it cannot know what came before.
- [decision] **A person has a pronoun.** A `Pronoun` part (she, he, they) beside `Name`, set with the name when a character is made and kept in the `Record`; creatures are "it". This supersedes the look plan's "no pronoun for the character" (the owner's examples use "she" for Ana). Recommended and taken: the pronoun is rolled with the name and shown on the naming screen, where one key changes it.
- [decision] **A speaker.** A telling has a `Speaker`: what they `know` (a filter over facts), their `temper` (weights over angles), up to three `tics`, and a `state` (steady, shaken, grieving, drunk, failing). The **narrator** speaks the account: knows every fact, steady, no tics, the game's own voice. A **person** knows only what could be known: someone at camp when a character died below knows they went down, what they carried and were good at, and that they did not come back (GDD: "dying mid-dive leaves how things looked"). Tempers are data (`data/telling/tempers.ron`: blunt, fond, bitter, pious, practical), each a row of angle weights and a fragment tag it prefers.
- [decision] **The two axes plug in here, and are not built here.** Renown (how widely a life is known) will set how many facts a person's `know` passes, and how worn they are; repute (what it is known as) will add facts of its own (a deed as the teller's beliefs read it) and angles that need them. `judgement` and `tellers` (0.4) add those rows; this plan leaves `know` and `reading` able to read them and builds nothing of either.
- [decision] **Ornaments are budgeted.** An ornament is a signature phrase of a voice ("for what that was worth", "It happens.", "So they say."): a fragment tagged `ornament`, attached to a role. A telling carries at most one, with a 1 in 5 chance, and an ornament just used is barred for the next 12 tellings by that voice. The bar is a short list kept in the lineage file, so it holds across lives. A speaker's tics draw on the same budget, one phrase a telling at most.
- [why] Ornaments are budgeted because the phrase that makes the voice is the first thing a player notices repeating.
- [decision] **Disfluency is for people, never the narrator, and only from state.** Three kinds: self-correction ("Two of them. Three."), trailing off, a word repeated for weight. One a telling at most, only when the speaker's `state` is not steady, at 1 in 3. A self-correction may only correct towards a fact the speaker knows; it is never a way to state a falsehood. Written text (an epitaph cut in stone) has none.
- [decision] **Deterministic and stored as facts.** Choices draw from a new stream, `rng::stream::TELLING`, so a telling never shifts combat or the map. A `Record` keeps the death's facts and the telling's seed, not the sentences, and the text is realised again when shown.
- [why] The record keeps facts and a seed, not sentences, because ADR 0026 keeps records as names so content can change under them; a reworded fragment then improves old accounts and cannot break a save.
- [decision] **It lives in `game`.** `game/src/telling/` (facts, angle, realise, speaker), beside `grammar.rs`, which already builds the log's sentences there; `front::text` lays the result on the death screen and styles nothing. No new crate.
- [decision] **The owner reads samples, not RON.** `scripts/tell.sh` prints tellings for named fact sets (and for N random deaths from the floor bot) grouped by angle, with the fragment ids beside each line; a struck line is struck by id. Every slice that adds words regenerates `docs/telling/samples.md`, and its fragments stay `[Claude]`-marked in the data until the owner has passed that file.
- [decision] **Variety is measured.** A test tells 200 accounts from one fact set and from 50 bot deaths and counts skeletons (angle, fact order, roles, connectives): at least 12 distinct for a rich fact set, no skeleton over a quarter of the tellings, no ornament twice inside its bar, no two consecutive tellings equal.
- [decision] **A floor's arrival is observed, not announced** (slice 5b; the owner, 2026-11-17: "there are obvious signs of goblins" in place of "Goblins live here"). On reaching a floor the log's arrival line is the dungeon's own words for the place ("Stone and standing water.") and then a telling of what lives there, from its traces. It is the one telling the log carries; all other log text stays fixed. Why here: the line then says something true about this floor that the player can act on (a patrol is awake, something new is below), and it is the first test of the realiser on text that is not about a death.
  - *Facts*, gathered by `telling::facts::of_arrival` from the creatures just placed, grouped
    by **family**: a blueprint that has a traces file, or its nearest ancestor that has one,
    so a goblin scout counts as a goblin and a brute as a brute.

| Fact | Fires when |
| --- | --- |
| `Dwellers` (family, count) | a member of the family is on the floor; weight by its share of the floor's creatures |
| `Sleeping` (family, count) | members of it are `Dozing` |
| `Roaming` (family, count) | members of it are awake (a patrol) |
| `New` (family) | it lives on no earlier floor of this dungeon in this phase (its encounters' `from` and `phases`) |
| `Unknown` (family) | the player's beast lore has not sighted it |

    A count is told in bands, never digits: `Few` (1–2), `Several` (3–5), `Many` (6 or more).
  - *Angles* carry an `occasion`: `Death` for the account's, `Ruin` for slice 5's, `Arrival`
    for these, and an angle is a candidate only for its own. The first set: `crowded` (a
    `Dwellers` of `Many`, or three families or more: the largest first, the rest as asides),
    `abroad` (`Roaming`: it first, the sleepers late), `asleep` (`Sleeping` and no `Roaming`:
    it first), `newcomer` (`New`: it first, the old families late), `plain` (always, at fit 40:
    the largest `Dwellers` alone).
  - *Fragments* for these facts live per family in `data/telling/traces/<Blueprint>.ron`:
    what a visitor notices of that kind (a smell, marks on the walls, things made and dropped,
    a sound carrying, prints), keyed by (fact, role) and band. They are in the log's voice:
    second person or none, present, an observation and no conclusion (bible, By kind of text:
    a sign). A fragment that names its family is skipped when `Unknown` is among the facts;
    `traces/_.ron` words any family that has no file, naming nothing.
  - *The speaker* is the visitor arriving: knows only these facts, steady, no tics, every
    arrival angle at weight 1, no ornaments. At most two sentences follow the place's words.
  - A sample, the Caves' first floor in the Stillness (four goblins asleep, a scout awake,
    three rats asleep), under `abroad`: "Stone and standing water. Fresh goblin prints cross
    the older ones by the stairs. Somewhere, rats." Under `asleep`, with no scout: "Stone and
    standing water. Snoring, off in the dark. Goblin marks on the walls, low down."

## Slices

### 1. Facts and the ledger — done (design)

- Add `game/src/telling/` with `Fact`, `Facts` (a list with weights) and the `Ledger` part
  (Decisions, The ledger); record an exchange where the log's why-line is built; clear it by
  the 20-turn rule; save it and bump `SAVE_VERSION`.
- Add `telling::facts::of_death(state) -> Facts` (Decisions, The facts of a death) and put the
  result on `DeathView`; keep the fields the numbers line reads.
- Add the `Pronoun` part and its field in `Record` (bump `LINEAGE_VERSION`; an old record
  reads as "they"); roll it with the name; show and change it on the naming screen
  (`front::title`), with its key in `gui/src/input.rs` and README Controls.
- Test: each fact fires exactly when its row says, driven by a `front::Session` or a built
  state (a cornered death, three misses at good odds, an empty quiver); the ledger draws no
  randomness (same seed and inputs, same state with it on); pin no number from `data/`.
- Write the ADR (told text is built from facts by angle and role; the ledger; facts are stored,
  sentences are not) and the glossary entries' code names.

Done when: the tests pass, a save round-trips the ledger, `scripts/check.sh` is green, the
slice is marked done and committed.

### 2. Angles, fragments and the realiser — done (design)

- Add `data/telling/angles.ron`, `data/telling/fragments/<fact>.ron`, `connectives.ron` and
  their loader with the load-time checks (every (fact, role) an angle asks for has three
  fragments; a fragment states only facts it names; no fragment has an exclamation mark or a
  word the bible bans, from a list in the loader's test).
- Add `rng::stream::TELLING` and `telling::tell(facts, speaker, seed) -> Telling` (lines, each
  with the fact ids it states): choose an angle by fit and temper, plan the layout, pick fragments,
  join by form and connective, apply referring expressions, enforce the sentence limits
  (Decisions, The realiser; Referring expressions).
- Add the planner (Decisions, A planner turns the angle's pulls into a layout) with the
  table of which fact can cause which in `data/telling/causes.ron`.
- Write the twelve angles and the fragments they need for the narrator, in the amended voice,
  each fragment tagged with a tone; the owner's two examples must be reachable word for word
  from the data, the first under `slow-decline` and the second under `ironic`.
- Add `scripts/tell.sh` and generate `docs/telling/samples.md` (Decisions, The owner reads
  samples).
- Test: a telling states no fact outside its facts; `plain` alone fires on a bare death;
  each angle is a candidate on a fact set built for it and never on one that fails its
  `reading`; a `never` fact is never told; a shunned fact is told only as an aside and only
  when it scores 50; an `ironic` telling of the tired archer opens on the skill and has no
  sentence about depth; a `slow-decline` one opens on the condition and names no skill; the
  variety measure (Decisions, Variety is measured) holds without ornaments.

Done when: `scripts/tell.sh` prints both of the owner's examples among its samples for the
tired archer's facts, the tests pass, `scripts/check.sh` is green, the slice is marked done
and committed. Then the main session stops for the owner to read `docs/telling/samples.md`.

Built with these departures: a fragment may name other facts it states (`needs`), lean on the
sentence before it (`after`) and hang only on given fragments (`on`); the third form is a
`Phrase` with no subject, not a noun phrase. `Fact::Blow` gained `who` (the killer's bare
name). `slow-decline` also shuns `OutOfReach` and `Favoured`, and `OutOfReach` weighs 60, so
the owner's examples come from the planner's rules. A want lists alternatives; only the first
present counts as wanted. `Words` loads apart from `Blueprints` (slice 3 wires it). A shunned
fact scores at most 40 under the 0-100 weights, so it is never told in play yet.
`scripts/tell.sh` covers the named sets only; the floor-bot deaths are slice 7's.

Fix-up after the owner's read of the samples: `Fact::Blow` gained `fall` (from `DamageCause::Fall`) and a fall is worded as something the character did; `OwnDoing` and `Skill` fragments say what happened and name the skill; depth is told as a phrase or clause that reads on; `Depth` with the deepest floor weighs `DEEPEST` (110, above the cap) so a shun leaves it 50 and `ironic` tells it as an aside. The owner's examples are now `slow-decline` seed 59 and `ironic` seed 507.

### 3. The account — done (development)

- Replace `front::text`'s fixed account with `telling::tell` for the narrator; keep the dim
  numbers line, the hairline and the camp line as they are.
- Store the facts and the seed in `Record`; show the first sentence of the same telling as a
  life's line in the Fallen list.
- Move the changed words in `docs/words.md` to a table for this plan; update the `death` shot
  on the frozen fixtures (`scripts/shots.sh --update`, read it once, cropped).
- Test: the account on the death screen and in the Fallen list are the same telling; the same
  seed and inputs give the same account; a record without facts (an older lineage file) shows
  the `plain` line.

Done when: the `death` shot shows a told account over the numbers line, the tests pass,
`scripts/check.sh` is green, the slice is marked done and committed.

Built with these departures: `Words` loads with `Blueprints` (`Blueprints::telling`), the first
slice to read it; `LifeView.told` holds the telling's sentences and `front::text` lays them
out; `Record` gained `facts` and `seed` as serde defaults, so the lineage version stays; the
`death` shot waited on the dying hold and showed the dark before the account, so `killed_scene`
now runs the clock past it; `fixtures/data/telling/` is a copy of `data/telling/`.

### 4. Ornaments — done (development)

- Add the `ornament` tag, the one-a-telling rule, the 1 in 5 chance and the bar of 12, with
  the bar's list in the lineage file (Decisions, Ornaments are budgeted).
- Write the narrator's ornaments (six to ten), each attached to the roles it may close.
- Test: over 500 tellings no ornament repeats inside its bar and none carries two; the bar
  survives a save and a new life of the lineage.
- Regenerate `docs/telling/samples.md`.

Done when: the tests pass, the samples show ornaments on about one telling in five,
`scripts/check.sh` is green, the slice is marked done and committed.

Built with these departures: an ornament is no fragment of a fact but its own row in
`data/telling/ornaments.ron` (`id`, `form` Sentence or Phrase, `text`, `closes`: the roles of
the last sentence it may follow); a Sentence ornament is a line with no `told` and counts
toward the three sentences. The bar is a window of the voice's last 12 tellings, one entry each
(`Speaker.bar`, `None` for a plain telling), kept in the lineage file on each `Record.bar` (the
bar its death was told under, so the same record tells the same account) and carried to a new
life by `legacy::bar` into the saved `Bar` part (`SAVE_VERSION` 83). The roll is drawn after
the words, so no telling's words moved. `Speaker.recent` (angle history) is still not kept
across lives; slice 5 decides that with the speakers.

### 5. Speakers and the epitaph — done (design)

- Add `Speaker` (`know`, `temper`, `tics`, `state`) and `data/telling/tempers.ron` (Decisions,
  A speaker); the narrator becomes the speaker with every fact, steady, no tics.
- Add the camp's speaker for a ruin: rolled from the lineage seed and the gap when the ruin is
  built (`legacy::build_ruins`), knowing only what camp could know of that life (went down,
  origin, best skill, what was carried, did not come back; a death at camp: all of it).
- Add fragments in a person's words for the facts they can know, tagged by temper, and three
  angles that need no fact from below (`went-down`: they left and that is all that is known;
  `what-they-had`: the thing they were good at or carried; `who-says`: the teller's distance,
  ending on hearsay).
- Show the epitaph when a ruin at camp is looked at (`lore::inspect`), under its name.
- Test: an epitaph for a life that died below states no fact from below; two tempers given the
  same record choose different angles more often than not over 100 seeds; tics obey the
  ornament budget.
- Regenerate `docs/telling/samples.md` with a section per temper.

Done when: looking at a ruin at camp shows an epitaph that differs by temper and seed, the
tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

Built with these departures: what camp knows is six new facts, `WentDown`, `NotBack`,
`Origin`, `Carried` (a weapon first), `Ago` (the gap's name; the teller's distance, heavier
the longer ago) and `Hearsay` (the teller was not there), gathered by `facts::of_life` beside
the death's own; `Speaker.know` is `Know::Only(facts::CAMP_KNOWS)` for a life that ended
below and `Know::All` for one that ended at camp. `who-says` ends on `Hearsay` as its close.
`plain` gained `Not(Ago)`, so a ruin's teller never takes the narrator's plain line; no
`occasion` was needed. A person's words are fragments with `person: true` (the narrator never
says them; a person falls back on the narrator's where they have none for a (fact, role)),
and `tempers: [...]` leans a temper to one (×3, as tone does). A temper's tics are ornament
rows in its `tempers.ron` row; a person has up to three, drawn from the narrator's budget
rules in `adorn`. The ruin keeps an `Epitaph` part (about, facts, speaker, seed; `SAVE_VERSION`
84), its teller rolled on a local `TELLING` generator from the world seed, the record's seed
and the gap, so the legacy stream's draws did not move; `lore::inspect` puts the epitaph
before the note. Decided: the narrator's `recent` angles persist as the bar does, on each
`Record.recent` and in the saved `Bar` part (now `ornaments` and `recent`), carried by
`legacy::bar`; a ruin's teller tells once, so its history starts empty. `state` is always
`Steady` until slice 6. `fixtures/data/telling/` is copied from `data/telling/` again.

### 5b. Traces on arrival — done (design)

- If angles have no `occasion` yet, add it (Decisions, A floor's arrival is observed) and tag
  the account's angles `Death` and slice 5's `Ruin`.
  Why: `plain` fits every fact set, so without it an account's angle could tell an arrival.
- Add the facts `Dwellers`, `Sleeping`, `Roaming`, `New`, `Unknown`, the count bands, and
  `telling::facts::of_arrival(state) -> Facts`, grouping creatures by family through the
  blueprints' `inherits`.
- Add the arrival speaker and the five `Arrival` angles to `angles.ron`, and the loader for
  `data/telling/traces/` with the load-time checks of slice 2 (three fragments per (fact,
  role) an arrival angle asks for, in `_.ron` and in each family's file; no digit; no
  fragment that names its family without being marked so).
- Write `traces/_.ron` (every family falls back to it), marked `[Claude]`.
- Test: an arrival telling states no fact outside its facts and no digit; with a family
  `Unknown`, no line names it; `abroad` fires only with a waking member; `newcomer` fires on
  the first floor a family lives on and not below it; a death never gets an `Arrival` angle
  and an arrival never a `Death` one; `of_arrival` and the telling draw from no stream but the
  seed they are given.

Done when: `of_arrival` and the arrival angles tell a floor's traces from `_.ron` in tests and
through `scripts/tell.sh`, nothing in `populate` has changed yet, the tests pass,
`scripts/check.sh --changed` is green, the slice is marked done and committed.

Built with these departures: `tell` and `candidates` take the `Occasion`; `plain`'s `Not(Ago)`
is gone, and the arrival's fallback angle is also named `plain` (names are unique within an
occasion; `Words::angle(occasion, name)`). A ruin's teller now takes only `Ruin` angles, even
for a life that ended at camp. An arrival is told by `traces::tell`, its own planner: a floor
has several facts of one key, so each of an angle's wants claims one fact (a family not yet
told first), the rest fill in by score with one fact a family, a fact of the lead's key is an
aside, and at most two sentences. Three new conditions: `Band(key, band)`, `Families(n)` and
`Either([...])`; `Has` reads the heaviest fact of its key. Weights: `Dwellers` its share of
the floor's creatures, `Roaming` 50 plus half its share, `Sleeping` 40 plus half, `New` 80,
`Unknown` 0 (never told). `New` never fires on a dungeon's first floor, where every family is
on no earlier floor. A trace (`traces::Trace`) is its own row, not a `Fragment`: it names its
`fact`, `bands` and whether it `names` its family, and has no slot. `ResolvedBlueprint` keeps
`inherits`; `with_telling` checks the family files against the blueprints. `of_arrival` is
`pub` until 5c calls it. `samples::arrivals` are the sample floors `scripts/tell.sh` prints.

### 5c. Traces data and the arrival line — done (development)

Split from 5b (the mechanism) so each fits one slice; 5b's loader and checks are done.

- Write the traces of the families on the Caves in the Stillness (`Goblin`, `GoblinBrute`,
  `GoblinShaman`, `Rat`) in `data/telling/traces/`, marked `[Claude]`, in the voice of
  `docs/bible.md` (The game's own voice); the phases' natives and the Castle's kinds use
  `_.ron` until they get their own.
- In `GameState::populate`, after the items, replace `log.push(dungeon.arrival)` with the
  place's words and the telling joined in one line, its seed drawn from
  `rng::stream::TELLING`; keep a generator's own arrival (`Rooms`) first. Remove from each
  dungeon's `arrival` the clause the telling now says ("Goblins live here."; the Castle's "goblins
  hold the castle"), and from the frozen fixtures through `scripts/fixtures.sh`.
- Update the shots whose log shows an arrival (`scripts/shots.sh --check`, then `--update`
  only those; read one, cropped).
- Add a section per arrival angle to `docs/telling/samples.md` through `scripts/tell.sh`,
  and the before and after of each dungeon's `arrival` to `docs/words.md`.
- Test: a family's file passes the load-time checks; same seed and inputs, same arrival line;
  building a floor draws nothing new from the map, spawn or combat streams.

Done when: entering a Caves floor logs the place's words and a told line of its traces that
differs by floor and seed, the tests pass, `scripts/check.sh --changed` is green, the slice is
marked done and committed.

### 6. Disfluency — done (development)

- Add the three kinds, the state gate and the 1 in 3 chance (Decisions, Disfluency); the
  narrator and written text never get one.
- Add `telling::say(facts, speaker, seed)` for spoken text, the same telling with disfluency
  allowed, and a `samples.md` section of shaken, grieving and failing speakers.
- Test: a steady speaker's 500 tellings have none; a self-correction's final value is a fact
  the speaker knows; no telling has two.

Done when: the samples show spoken tellings with at most one disfluency each and none for the
narrator, the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

Built with these departures: `say(words, occasion, about, facts, speaker, seed)` takes `tell`'s
arguments and runs the same telling with `stumble` after the ornament's roll, so no telling's
words moved; it stumbles only for a person (`temper` set) whose `State` is not `Steady`, and
`Telling.stumble` records which (`Stumble::Corrected(key)`, `Trailed`, `Repeated`). A
self-correction re-says a number a told fact holds (`Numbers`, `BadLuck`, `NoEffect`) as "two,
no, three" and ends on the fact's own number. A trail is a sentence from `data/telling/stumbles.ron`
(`Words.stumbles`, by state) added when the telling has room, else the last full stop turns to
dots; a repeat doubles a word of its `weights`. A kind the telling has no place for gives way to
another, so a stumble is a little under 1 in 3. Nothing in play sets a speaker's `State` yet
(always `Steady`); who is shaken, grieving or failing is for the slice that has them speak.

### 7. Proof — done (development)

- Run `scripts/tell.sh` over 50 floor-bot deaths per origin; list under `Open:` any angle that
  never fired and any fact that fired in over half the deaths (its row is too loose).
- Update `docs/gdd.md` (Legacy, Interface: `Now:` lines), `docs/bible.md` (By kind of text:
  Death and Epitaph rows point here), `README.md`, `game/CLAUDE.md` (the telling module) and
  `docs/roadmap.md`.
- Run `scripts/plans.sh --sync`.

Departure: `scripts/tell.sh` had no floor-bot mode; `tell.sh proof` (the example's `proof`
argument, `balance::dive_death`) writes `docs/telling/proof.md`. Raised to development for it.

Done when: the report names the angles' firing rates, the docs are updated,
`scripts/check.sh` is green, the slice is marked done and committed.

## Out of scope

- Renown, repute, beliefs, deeds and tellers chosen before a dive (`judgement`, `tellers`).
- Anyone to talk to: parley lines, settlers' talk, the one-armed man's lines (`talking`,
  `settlers`, `first-hour`). They call `telling::say` when they are built.
- The log, hints, why-lines, looking at a thing, menus and labels: system text stays fixed,
  but for a floor's arrival observation (slice 5b).
- The arrival of the next character (two or three told lines from the record and the gap): a
  follow-up once the account is passed.
- A language model at run time, or any text the owner has not been able to read as a fragment.
- Translation.

## Connections

**Reads**
- combat: the `Ledger` part records each exchange's odds, outcome and damage where the
  why-line is built; `telling::facts::of_death` reads it for `BadLuck`, `NoEffect`, `Fled`.
- health: rest, stamina and mana at nil become `Spent`; `DeathView.resting` and `just_woken`
  become `Asleep` and `JustWoken`.
- legacy: `legacy::record` gives `Skill` and `Depth`; lineage records say whether a floor is
  the lineage's deepest.
- skills: the best skill's kind (ranged, spell, melee) decides `OutOfReach`.
- encounters: the creatures a floor's encounters placed, and which of them are `Dozing`,
  become `Dwellers`, `Sleeping` and `Roaming` in `telling::facts::of_arrival`; an encounter's
  `from` and `phases` decide `New` *(planned: telling slice 5b)*.
- lore: a family the player's beast lore has not sighted is `Unknown`, and no fragment names
  it *(planned: telling slice 5b)*.
- judgement: a deed as a teller's beliefs read it becomes a fact, and repute a condition in an
  angle's `reading` *(planned: judgement)*.

**Read by**
- legacy: `Record` stores the death's `Facts`, the telling's seed and the `Pronoun`; the
  lineage file stores the ornament bar; `legacy::build_ruins` rolls a ruin's speaker.
- lore: `lore::inspect` of a ruin returns its epitaph from `telling::tell`.
- talking: a creature's or settler's lines come from `telling::say` with the speaker's
  `state` *(planned: talking)*.
- settlers: what a settler knows of a past life is a `Speaker.know` filter *(planned:
  settlers)*.

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[bible]]
- builds_on [[roadmap]]
- builds_on [[legibility]]
- builds_on [[legacy]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[0026-legacy]]
- relates_to [[look]]
- relates_to [[first-hour]]
- relates_to [[setting]]
