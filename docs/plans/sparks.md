---
title: sparks
permalink: roguelike/plans/sparks
type: plan
status: done
open_slices: 0
---

# Plan: sparks (growth from danger, not drilling)

Summary: Every creature has a rating computed from its blueprint; a use with stakes charges the character's one spark meter by how far what it faces outrates it, and a full meter sparks something data names (a technique, a style, a proficiency, a lump of xp) in the domain that charged it; every harm a character suffers tempers the skills that answer it; and practice (`p`) is gone.
Read first: `docs/gdd.md` (Growth, Skills, Undecided), `docs/research.md` (Early growth), ADR 0005, ADR 0017, ADR 0018, `docs/plans/growth-felt.md`, `game/CLAUDE.md` (`skill.rs`, `training.rs`, `health.rs`, `effect.rs`, `discovery.rs`).

## Goal

The bench's starting builds die on floors 1–2 and take ~17 floors to reach a fifth level in their
craft; the early game is a struggle with nothing to show for it. Practice was the catch-up, and
drilling a key is the failure other games record (Ultima Online's macroing, Returnal's
proficiency; `docs/research.md`, Early growth). After this plan, danger is what grows a character:
a fight against something stronger fills a meter that pays out a visible spark, and every hurt
teaches its answer. A fresh character's hard first fights are its fastest growth.

## Decisions

- [decision] **A rating is computed from a blueprint, never written.** `rating = isqrt(offence × defence)`: offence is the mean of `Melee` (min+max over 2, in tenths) × `Speed`/100 × (10 + the effective level of its melee skills)/10; defence is current `Health` × (10 + the armour its worn items give against Slashing)/10. Techniques, spells and ranged attacks add nothing yet.
- [why] The owner asked for a starting point read from the RON, imperfect allowed; health and blow are what the bench's death causes track, and a square root keeps a pair's sum meaningful.
- [decision] **What a character faces is every awake hostile in its view, summed**, against its own rating from the same function with its current health. The ratio `faced × 10000 / own` (basis points) is the **odds of the moment**; a hurt or outnumbered character faces more.
- [why] Lanchester: two goblins are worse than twice one, and the sum of square-rooted ratings is a fair first cut; current health folds tempering's spirit into sparks too.
- [decision] **Imperfection is measured, not hidden.** The bench reports each creature's rating beside the health it cost the bench builds per encounter; ranks that disagree are the rating's to-do list, not a gate.
- [decision] **One spark meter per character** (`Spark` part, saved): `charge`, `threshold`, and `by_domain: Vec<(Domain, u32)>` (charge each domain added since the last spark).
- [why] The owner left it to Claude: one meter keeps early sparks fastest; `by_domain` keeps a fighter's spark martial even when a scroll tips it over.
- [decision] **Charge comes only through `skill::train`** (uses with stakes, after repetition's decay): each trained skill adds `xp × clamp(ratio, 2500, 40000) / 10000` to its domain. Lessons (no stakes) and craft never charge.
- [decision] **Deterministic luck: a meter, not a roll.** A spark fires when `charge ≥ threshold`; the leftover carries over; the next threshold is drawn from 80–120% of `SPARK_THRESHOLD` on a new `rng::stream::SPARK`. Nobody waits more than 1.2 meters or sparks twice off one use.
- [why] The owner's ruling: nobody overly lucky or unlucky. Dota 2's pseudo-random distribution is the precedent.
- [decision] **What a spark brings is data.** The domain is the largest share of `by_domain` (ties by `Domain` order), then `by_domain` clears. The candidates are, in order: the `Sparks([...])` part of the strongest-rated creature faced, then the means' (`Sparks` on the wielded item, style or spell), then the domain's entries in `data/sparks.ron`. Each is a spark entry `(grant, requires)`; the first whose `requires` holds and whose grant the character lacks is given. A spark of nothing never fires: an exhausted list falls back to `Xp`. As built (slice 4): the means are every `Sparks` on what the learner has attached (wielded items, the followed style, spells, techniques), whatever domain charged; the strongest is by rating, ties to the earliest spawned; every charging domain's table must list an `Xp` with no requirements (checked at load), and the fallback is the first one. A technique the character has, a style it knows, a proficiency attached or a recipe known counts as held.
- [decision] **A spark's grant is a `discovery::Grant` plus `Xp({skill: amount})`**, so techniques, styles, proficiencies and recipes reuse discovery's granting; `Requirement` is discovery's too.
- [decision] **No principle is a spark's grant yet.** A principle lives inside a `Style` and switches on at a level of it (ADR 0019); it is not a thing a character holds, so a spark grants a technique, style, proficiency, recipe or `Xp` only.
- [why] Granting a lone principle needs a home for it outside its style, a design of its own; the slice would stall on it.
- [decision] **The means a spark reads are the wielded item and the followed styles, never a spell.** `Command::Spark` stays `{ learner, domain }`; the candidates after the strongest creature are `Sparks` on what `learner` wields, then on each followed style in `style::followed` order. `Sparks` on a spell blueprint loads but is not read until a spark knows its spell.
- [why] The meter fills over many uses, so which spell tipped it is noise; the wielded item and styles are what a character holds when it fires.
- [decision] **A missing `data/sparks.ron` loads as an empty table**, as a missing `telling/` does, so `fixtures/data/` stays untouched; a present file is checked like `discoveries.ron` (every skill and blueprint named exists, a grant's blueprint is of its kind).
- [decision] **First creature entries** (`[Claude]` drafts): Goblin `Xp({"Poise": 30})` (keeping your feet against a shove); GoblinBrute `Proficiency("Footwork")` (stepping out of a telegraphed swing); GoblinArcher `Technique("Lunge")` requiring `Skill("Pierce", 2)` (closing on a shooter); Rat `Xp({"Dodge": 30})`, since nothing yet answers a swarm in a corridor.
- [decision] **Tempering: every harm credits its answer.** A damage type's entry in `data/damage.ron` names `tempers: [skill]`; an effect blueprint (`Bleeding`, `OffBalance`, `Held`, `Burning`…) names `Tempers([skill])`. A learner hurt trains those skills with `BASE_XP × (10 + 100 × dealt / max health) / 10`; one given a harmful effect trains its `Tempers` with `BASE_XP`. Toughness stops being code in `health::hurt`: it is every physical type's `tempers`.
- [why] The owner: the spirit is that being subjected to harm has a correlated upside, not literal scars. Taking hits on purpose is allowed; it costs HP, a limited and fatal resource.
- [decision] **Tempering runs through `skill::train`**, so it decays with repetition against the same kind of thing and charges the spark meter like any use.
- [decision] **Practice is removed**: `PlayerAction::Practice`, `Command::Practice`, `InputEvent::Practice`, `training::practice`, `practice_step`, `p`, its hint and help line. `PRACTICE_*` go. Saves carry nothing of it.
- [decision] **A spark is seen**: `Fx::Spark { at }` and a `Growth` log line, `[Claude]` draft "Something comes clear: {what}." where `{what}` is the grant's name as the Styles and Skills tabs write it. An `Xp` grant has no name: `{what}` is the skill that gained most (ties by skill order), named as the Skills tab writes it.

## Slices

### 1. Rating — done (development)

Needs: none
Scout: `scripts/item.sh --range Taken game/src/damage.rs`; `scripts/item.sh --range Melee Health Speed game/src/entity.rs`; `rg -n 'fn effective_level|fn level|fn spawn' game/src/skill.rs game/src/spawn.rs`; `rg -n '^(pub )?mod ' game/src/lib.rs`; `scripts/map.sh --sigs bench/src`; `rg -ln 'Goblin|Rat' data/entities`
Task: T17

- Add `game/src/rating.rs`: `pub(crate) fn rating(state: &GameState, creature: Entity) -> u32` and `pub(crate) fn faced(state: &GameState, viewer: Entity) -> u32` as in Decisions. Read armour through the same sum `damage::Taken` uses, never a second copy of it.
- Add `pub fn ratings(state: &GameState) -> Vec<(String, u32)>` for the bench: each hostile blueprint's rating, built as the spawner builds it.
- In `bench`, add a Ratings table to the report: rating, and median health lost to it per encounter by the starting builds; order by rating.
  Why: a first builder scouted this and found: `GameState` is not `Clone` and spawning needs `&mut`, so `ratings` builds each blueprint in a scratch `hecs::World` with `state.blueprints.spawn_id` (which also equips); factor the formula as `fn of(world: &World, blueprints: &Blueprints, e: Entity) -> u32` so `rating` and `ratings` share it. Inputs: `Health.current`, `Melee`, `Speed`, `combat::strike(world, blueprints.skills(), e).level` for the melee skill level, `view::total_armor(world, e).of(DamageTypeId::SLASHING)` for armour; `u32::isqrt` works. Hostiles come from `state.blueprints.all()` with `ComponentDef::Hostile`. The only view grid is the player's (`state.memory.visible`, ADR 0007), so `faced` reads that. The bench has no per-hostile measurement: add one (each hostile against every starting build at `Level::Start`, seeds `0..SEEDS`, median of `Run.health`) beside a `Rating` row struct and a `report()` table.
- Test: a goblin rates above a rat and below a goblin brute; two goblins in view face more than one; a hurt viewer rates below itself at full health.

Done when: the tests pass, `cargo balance` writes the Ratings table, `bench/report.*` is committed, the check is green.

### 2. Tempering — done (development)

Needs: none
Scout: `scripts/item.sh --range DamageDef DamageTypeTable game/src/damage_type.rs`; `scripts/item.sh --range train_by_damage game/src/skill.rs`; `scripts/item.sh --range hurt game/src/health.rs`; `scripts/item.sh --range apply_effect game/src/effect.rs`; `rg -n 'trains' game/src data/damage.ron`; `rg -ln 'Bleeding|OffBalance|Held' data/entities`; `rg -n 'Toughness' data/skills.ron data/explanations.ron`
Task: T18

- Add `tempers: Vec<String>` (`#[serde(default)]`) to `DamageDef` and resolve it at load like `trains` (`SkillBook::train_by_damage`); an unknown skill is a load error. Give Slashing, Blunt and Piercing `tempers: ["Toughness"]`; Fire, Cold, Shock their phase's attunement if one exists in `data/skills.ron`, else Toughness.
- Add the part `Tempers(Vec<String>)` and give `Bleeding` Toughness, `OffBalance` Poise, `Held` Unarmed; add others only where a skill answers them.
- In `health::hurt`, replace the Toughness line with training the blow's types' `tempers`, scaled as in Decisions. In `effect::apply_effect`, train a learner target's `Tempers` against the giver (or the effect when none).
- Test: a blow trains each tempered skill more the larger its share of max health; a fall trains nothing; off balance trains Poise; a second identical harm trains less (repetition).

Done when: the tests pass, `cargo balance` is run and `bench/report.*` committed with the numbers that moved named in the commit, the check is green.

### 3. The meter — done (development)

Needs: 1
Scout: `scripts/item.sh --range train grow game/src/skill.rs`; `rg -n 'pub mod stream' -A9 game/src/rng.rs`; `rg -n 'SAVE_VERSION: u32' game/src/save.rs`; `scripts/item.sh --range Command game/src/command/mod.rs`; `rg -n 'Command::Practice' game/src/command/apply.rs`; `rg -n 'Learner' game/src/spawn.rs game/src/entity.rs`; `rg -n 'BASE_XP' game/src/skill.rs`
Task: T19

- Add `rng::stream::SPARK` and the `Spark` part (Decisions), given to every `Learner` at spawn; bump `SAVE_VERSION`.
- In `skill::train`, after `grow`, charge the meter as in Decisions with `rating::faced(state, learner)` against `rating::rating(state, learner)`; when it fires, push `Command::Spark { learner, domain }` and redraw the threshold. The command's apply is empty until slice 4.
- Test: equal odds fill a meter in `SPARK_THRESHOLD / BASE_XP` uses ±20%; four times the odds (the cap) fill it in a quarter of that; a lesson charges nothing; two seeds' gaps between sparks never differ by more than the band; replaying a seed gives the same sparks.

Done when: the tests pass, the check is green.

### 4. What a spark brings — done (design)

Needs: 3
Scout: `scripts/map.sh --sigs game/src/discovery.rs`; `scripts/item.sh --range Grant Requirement Granted game/src/discovery.rs`; `rg -n 'discoveries.ron' game/src`; `rg -n 'Command::Spark' game/src`; `rg -n 'name: "(Goblin|GoblinBrute|GoblinArcher|Rat)"' data/entities`; `rg -n 'Technique|Principle' data/discoveries.ron`
Task: T20
Writes: `data/sparks.ron` (new), `game/src/spark.rs` (new), `game/src/lib.rs`, `game/src/discovery.rs` (granting split out of `inspire` so both call it), `game/src/blueprint.rs` (load and check the table, the `Sparks` part), `game/src/entity.rs`, `game/src/save.rs` (`Sparks` saved, `SAVE_VERSION` bumped), `game/src/command/apply.rs`, `data/entities/Goblin.ron`, `data/entities/GoblinBrute.ron`, `data/entities/GoblinArcher.ron`, `data/entities/Rat.ron`, `docs/MAP.md`

- Add `data/sparks.ron` (`{ Domain: [(grant, requires)] }`), loaded and checked like `data/discoveries.ron`; add `Grant::Xp`-equivalent as a spark grant without changing discoveries' RON.
- Add the part `Sparks(Vec<SparkEntry>)` for creatures, items, styles and spells.
- Apply `Command::Spark` as in Decisions, granting through discovery's granting so a technique or style arrives exactly as a discovered one does.
- Write the first content: per domain three to five entries from what exists (techniques, styles, proficiencies, xp); on Goblin a shove-answer, on GoblinBrute a step out of a telegraphed swing, on GoblinArcher something about closing on a shooter, on Rat something about corridors. Draft words carry `[Claude]`.
- Test: the strongest creature's entry wins over the table; a granted entry is skipped next time; an exhausted list gives xp; a martial-charged meter tipped by a cast gives a martial spark.

Done when: the tests pass, `data/` loads, the check is green.

### 5. A spark seen — done (mechanical)

Needs: 4
Scout: `scripts/item.sh --range Fx game/src/fx.rs`; `rg -n 'Fx::Grew' game front gui -g '*.rs'`; `rg -n 'SkillRises' game gui data`; `rg -n 'Growth' game/src -g '*.rs'`; `scripts/shots.sh --help`
Task: T21

- Add `Fx::Spark { at }`; push it and the `Growth` log line from `Command::Spark`'s apply.
- Draw it in `gui::fx` beside `Fx::Grew` (same rise, its own glyph `*`); give it a cue in `data/` sound recipes as `spark`.
- Update the shots this touches with `scripts/shots.sh --update`.

Done when: a `front` test sees the log line after a spark, `scripts/shots.sh --check` passes, the check is green.

### 6. Practice removed — done (development)

Needs: 3
Scout: `rg -n -i 'practi' game front gui data README.md -g '*.rs' -g '*.ron' -g README.md`; `rg -n 'Auto::Practice|InputEvent::Practice|PlayerAction::Practice|Command::Practice|verbs::Practice' game front gui`; `rg -n 'SAVE_VERSION: u32' game/src/save.rs`; `scripts/item.sh --range practice practice_step game/src/training.rs`
Task: T22

- Remove every item named in Decisions' practice line, the `p` key in `gui`, its help and status-line hints, its `data/hints.ron` entry, and the README's Controls line.
- Remove or rewrite every test that practises; a `front` test that needed a rise gets it from a lesson.
- Bump `SAVE_VERSION` if the saved command or action set changed.

Done when: `rg -n -i practi game front gui data README.md` finds only history in comments, the check is green.

### 7. Numbers and proof — done (development)

Needs: 2, 4, 5, 6
Scout: `rg -n 'SPARK_THRESHOLD' game bench`; `scripts/map.sh --sigs bench/src`; `rg -n 'floors to' bench/targets.ron bench/src`; `rg -n 'Practice|Undecided|spark|tempering|rating' docs/gdd.md docs/glossary.md`; `rg --files docs/decisions | tail -3`
Task: T23
Writes: `game/src/skill.rs` (`SPARK_THRESHOLD`), `bench/targets.ron`, `bench/src/floors.rs` (floor tables), `bench/report.md`, `bench/report.json`, `docs/gdd.md`, `docs/glossary.md`, `docs/decisions/0045-the-meter-and-the-rating.md` (new; 0041 was taken), `docs/MAP.md`

- Set `SPARK_THRESHOLD` so a fresh naive build's first spark lands on floor 1–2 in the Caves in at least 15 of 20 runs; add `floors to first spark` to `bench/targets.ron` (target 1–2) and to the floor tables.
- Run `cargo balance`; commit `bench/report.*`; report what moved.
- Update `docs/gdd.md`: Growth's Practice rule becomes sparks and tempering, the Undecided line goes; check the glossary's **rating**, **spark** and **tempering** against what was built; write ADR 0041 (the meter as deterministic luck, and the rating's formula as the place difficulty is read).

Done when: the target holds in the report, the whole `scripts/check.sh` is green.

## Builder's kit

Slice 5 is `mechanical`; slices 1, 2, 3, 6 and 7 are `development` (slices 1 and 3 tripped as mechanical: see slice 1's Why; 7 sets a number by running the bench and writes an ADR); slice 4 stays `design`. A builder's first call is its `Scout:` queries in one batch, its second is reading `docs/memory/README.md`. Then:

- Find symbols with the LSP, not `rg` alone: `rust_lsp_workspace_symbols` to locate one, `rust_lsp_references` before changing a signature or variant (its list is the sites), `rust_lsp_definition` and `rust_lsp_hover` for a type, `rust_lsp_document_symbols` for a file's outline. They run in `codemode` as `tools.rust_lsp_*`; batch independent lookups in one call.
- An edit's result lists the Rust errors it left (rust-analyzer and cargo check); fix them before the next edit.
- Read a part, not a file: `scripts/item.sh --range NAME [PATH]` (alone in its call), `scripts/map.sh --sigs PATH` (alone), `scripts/doc.sh FILE [PART...]`, `scripts/plans.sh sparks Decisions`.
- One test: `cargo test -p game NAME 2>&1 | tail -30`. The gate: `scripts/check.sh --changed` (the `project_check` tool). Never `cargo run -p gui`.
- A site the Scout misses, a choice the plan does not make, or a 4th outside read: stop and report `blocked: tier`.

## Out of scope

- A mentor raising a domain's charge: the GDD's teaching is not built; when it is, its plan weighs `by_domain` for taught domains.
- Ratings for techniques, spells, ranged attacks and morale: the first cut is blow and health; the bench table says where it is wrong.
- Floor tuning (`longer-floors` slice 6).
- Showing the meter. Whether the player sees it is a question for the owner after play.

## Connections

**Reads**
- skills: `skill::train` charges the meter and tempering trains through it.
- combat: `health::hurt`'s dealt damage and the blow's damage types scale tempering.
- encounters: the awake hostiles in view are what `rating::faced` sums.
- discovery: a spark grants through discovery's `Grant` and checks its `Requirement`.

**Read by**
- techniques: a spark grants a technique as discovery does.
- styles: a spark grants a style as discovery does (a lone principle is a follow-up).
- legacy: *(planned: teaching)* a taught domain's charge counts for more.

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[research]]
- builds_on [[0005-rng-streams]]
- builds_on [[0017-skills]]
- builds_on [[0018-discovery]]
- builds_on [[growth-felt]]
- relates_to [[longer-floors]]
- relates_to [[skills]]
