---
permalink: roguelike/plans/soldier
title: soldier
type: plan
status: open
open_slices: 1
---

# Plan: soldier

Summary: A fifth origin, the Soldier, who arrives with a spear, a round shield and a padded coat and fights by holding a place: weapons that reach two tiles, shields that block whole blows, bracing to take a blow on armour, and a spear-and-shield style whose defence makes openings; soldiers also appear in the dungeon to fight and to learn from.
Read first: docs/research/soldier.md, docs/research/knight-archetype.md, docs/decisions/0025-origins.md, docs/decisions/0019-styles.md, docs/decisions/0024-techniques.md, docs/decisions/0036-an-opening-is-sure-and-spent-by-an-action.md, docs/events.md (The Strike verb and its paths), docs/gdd.md (Fights; The character/Origins).

## Goal

A player who wants to make their character into a knight needs a start that is plainly short of it but already on the road ([[knight-archetype]]). The research says what that start is ([[soldier]]): a man whose service has ended, armed as soldiers were in every age (spear, shield, a coat, no sword yet), whose trade is holding a place beside others and enduring, not duelling. Today no weapon reaches past arm's length, a shield only turns grazes, "take it on armour" (GDD, Fights) has no rule, and the outnumbered rule has no answer but footwork. This plan builds those as rules any character can use, then the Soldier who starts with them, then soldiers in the dungeon so the player meets the style before or beside choosing it. The knight's own things (the sword, plate, fighting in armour, vows, horses) are later plans; this one leaves them room.

## Decisions

**What the soldier is in this game**

- [decision] **The Soldier's fight is holding a place, and every defence it has makes an opening or a free blow**, never only less damage.
- [why] A soldier's skill was keeping his place in a line ([[soldiers-in-history]]); alone in a dungeon, a doorway or a corridor is the line. Defence that only reduces damage makes fights longer and duller ([[defence-that-attacks]]); this game's fights already run on openings (ADR 0036).
- [decision] **The Soldier starts with a spear, a round shield and a padded coat; no sword and no mail.** The sword and better armour are found, the first steps toward the knight.
- [why] Spear and shield was the soldier's kit in nearly every age, the sword a second weapon and a mark of rank ([[common-soldiers]], [[soldiers-in-history]]); the climb is the fantasy, so the start must be short of it ([[becoming-a-knight]]).
- [decision] **No rations, foraging, carrying or kit upkeep.** The research's soldier-life ideas ([[soldier-life]]) are ruled out by the GDD's non-goals: no hunger or anything that makes waiting cost, no upkeep, no weight juggling (gdd.md, Non-goals). The soldier's endurance is the existing Defence skills, Toughness and Recovery.
- [decision] **Armour costs nothing to wear in this plan.** Stamina is dormant (ADR 0024: no blueprint has a pool, every technique costs 0) and the GDD rules out weight juggling; armour's real cost, effort ([[armour]]), waits for a plan that turns stamina on for everyone. Mail stays out of the Soldier's start, so the start is not the best-armoured.

**Weapon reach**

- [decision] **A weapon may reach two tiles: a `Reaches(i32)` part on the weapon, read by `strike::weapon_reach`** (today a constant 1, written as the seam for this). A reaching weapon strikes at 1 or 2 tiles; the tile between must not hold a creature or a wall, as a `Lunge` needs.
- [why] `weapon_reach` is the one seam the reach rule, the free blow (`opportunity::opportunists`) and the AI's reach read, so one part changes all three. The part is `Reaches`, not `Reach`: `Reach` is the action-finding enum in the [[Glossary]].
- [decision] **The spear**: `Spear`, Piercing, Strength, 2–4, `Reaches(2)`, held in one hand (`Equippable(part: Hand)`), glyph `↑` (U+2191) in wood colour. Its skills are Pierce and the new **Spear** skill (Martial, weight 3), as Sabre is Slash and Sword.
- [why] One-handed, so a shield fits beside it, as with the hoplite's *doru* and every levy's spear ([[soldiers-in-history]]). Strength, not Agility: it is a weapon for holding, not fencing. The glyph is a line pointing out, unlike the missiles' `- | / \`, which `gui/src/fx` turns along their path.

**Shields block**

- [decision] **A `Block(u32)` part on a shield turns a whole blow aside, a chance out of 10 000, rolled after a hit lands and before any graze or deflection roll.** A blocked blow deals nothing and leaves its striker open (the `unbalance` a deflection already calls, `strike.rs`). Only the best worn `Block` counts, as with `Deflect`. A sure blow into an open creature is never blocked (ADR 0036).
- [why] Grazes are the dodge's and the buckler's: turning half-damage blows. A shield that stops a clean blow is the different rule the research found in every game (DCSS's SH, Qud's Block, [[shields]]). Rolling it on a hit keeps the miss, perfect dodge and graze order of ADR 0017 untouched. An open soldier cannot block, which is how a foe answers one.
- [decision] **The new Shield skill (Defence, weight 1) adds `BP_PER_DEFENCE_LEVEL` per level to `Block`**, exactly as Deflection adds to `Deflect` (`combat.rs`, `base_odds`), and trains as Deflection trains.
- [decision] **The round shield**: `RoundShield`, named "round shield", `Equippable(part: Hand)`, `Block(1500)`, glyph `◯` (U+25EF), wood colour. The buckler keeps `Deflect` and gains no `Block`. The kite shield `⛨` stays kept for a later, knightly shield ([[map-glyphs]]).
- [why] The round shield is the foot soldier's in every age the research covers: the hoplite's *aspis*, the levy's and the housecarl's ([[soldiers-in-history]], [[common-soldiers]]). The kite shield was made long to cover a rider's leg, a mounted man's and a knight's ([[shields]]); the world has no date, so the shield that fits any age is the soldier's. Size trades handiness for cover: the buckler parries grazes, the round shield stops blows. 15% before skill is a starting number; the bench sets it. `◯` read as the largest, cleanest round shape beside `⊕ ◎ ⍟ ⛨` at map size (`look`, strip `/tmp/glyphcmp/out8/roundshield@3x.png`).

**Bracing**

- [decision] **Brace is a technique (`Brace`, reach 0, recharge 600, no `requires`) that marks its user `Braced` until its next action: the next blow it takes counts its armour twice, it cannot be shoved, and if that blow's damage is wholly soaked, the striker is left open.**
- [why] It is the GDD's "take it on armour" (Fights: a telegraphed heavy blow is answered by stepping away, interrupting, or taking it on armour), the one of the three answers with no rule ([[defence-that-attacks]]). Spending a turn to brace is the cost; an opening is the reward. Anyone may learn it; the Soldier starts with it.

**The style: Spear and shield**

- [decision] **A style `Spear and shield` (its own skill of that name, Martial, weight 1) follows Pierce, Spear and Shield.** Its principles and invention:
  - **Holds, from 1:** while it holds a `Block` shield and did not step on its last action, each foe adjacent counts one fewer for the outnumbered rule (`combat::outnumbered`).
  - **Shield-blow, from 3:** a blow it blocks shoves the striker back one tile, on top of the opening the block makes. It is to blocking what Riposte is to the perfect dodge, and hangs on the same seam (`style.rs`, `Done<Strike>`).
  - **Stands fast, from 5:** a foe that steps into its weapon's reach takes a free blow, the mirror of the free blow for stepping out (`opportunity.rs`).
- [why] Holds is the shield wall in a corridor ([[shields]], Battle Brothers' Shieldwall); stillness is the cost. Shield-blow is the *schiltslac* of I.33 ([[shields]]). Stands fast is the spear hedge against charges ([[common-soldiers]]) and Battle Brothers' Spearwall; with a reaching spear it fires a tile early. All three make a free blow or an opening, never only less damage.
- [decision] **The style invents nothing at first; Brace is its technique, given by the origin.** The knight's half-sword and murder-stroke are another style's, from a fight book ([[fighting-in-armour]]).

**The origin**

- [decision] **The Soldier origin**: key `Soldier`, blueprint `Soldier` (inherits `Player`), skills Pierce 1, Spear 1, Shield 1, Toughness 1; equipment Spear, RoundShield, PaddedCoat, TalismanOfLight (both hands are full, so its light hangs on the neck, as the Duelist's); techniques Trip, Brace; knows and follows `Spear and shield`.
- [decision] **The padded coat**: `PaddedCoat`, `Equippable(part: Body)`, `Armor(blunt: 2, slashing: 1)`, glyph `[`.
- [why] Padding stopped blunt blows and was every soldier's first armour ([[armour]]); it differs from the leather the Wanderer and Pit fighter wear (slashing 1, blunt 1), so the kinds start to matter.
- [decision] **Mail is found, not given**: `MailShirt`, `Equippable(part: Body)`, `Armor(slashing: 3, piercing: 1, blunt: 1)`, glyph `[`, added to the finds of the deeper floors.
- [why] Mail stopped cuts well and thrusts poorly ([[armour]]): the first real armour on the road to the knight, and points and blunt weapons keep their reason.

**Words**

- [decision] **The origin's summary: "Served in someone's line until the pay stopped. A spear, a shield, and the habit of standing still."** The style is *Spear and shield*, the technique *Brace*, the block's log line "turns the blow on its shield".
- [why] `lore` passed all four against the bible's voice (2026-12-17); a summary may name its kit, as the Duelist's names the rapier. The owner left the choice to Claude.

**Soldiers in the dungeon**

- [decision] **A soldier creature (blueprint `LoneSoldier`, named "soldier"): a humanoid with a spear, a round shield and a padded coat, `Spear and shield` at 3**, on the middle floors, alone. It blocks, shield-blows and holds a doorway as the player's Soldier would.
- [why] The player meets the style as a foe before or beside choosing it, and a soldier without an army is a deserter or a survivor ([[soldiers-in-fiction]]). A creature with a style uses its principles as the player's does (ADR 0019). It is named "soldier", not "deserter": a name is what a person seeing it would call it, and "deserter" judges a past no one can see (`lore`'s check of the bible, 2026-12-17).
- [decision] **The Castle's Hollow Sentry carries a round shield.** The Castle is the built place; its guards should guard.

## Slices

### 1. Weapons that reach — done (development)

Needs: none
Task: T57
Scout: `scripts/item.sh weapon_reach game/src`, `tools.rust_lsp_references` on `weapon_reach` (game/src/strike.rs:162), `scripts/item.sh opportunists game/src/opportunity.rs`, `cargo rq show Lunge Sabre`, `rg -n 'Strikes\(' game/src/entity.rs game/src/blueprint.rs`
Writes: `game/src/entity.rs`, `game/src/blueprint.rs`, `game/src/strike.rs`, the AI's reach site if `weapon_reach`'s references show one, `data/entities/Spear.ron`, `data/skills.ron`, `data/telling/skills.ron` (if a skill needs its line), tests in `game/src/strike.rs` or its test module, `gui/src/theme.rs` (font coverage of `↑`), `docs/glossary.md`, `docs/MAP.md`

- Add `Reaches(pub i32)` (weapon part, blueprint `ComponentDef` variant) with a doc comment on why it is not `Reach`.
- Make `weapon_reach` read the weapon's `Reaches`, defaulting to 1.
- If a reaching strike at 2 would pass through a creature or wall, refuse it as `Lunge`'s reach-2 blow refuses.
  Why: a spear cannot strike past a man standing between.
- Add the `Spear` skill (Martial, weight 3) and `Spear.ron` per Decisions.
- Test: a spear hits a foe two tiles away across open floor; does not across a creature or a wall; a free blow (`opportunity`) fires when a foe steps from 2 to 3 tiles away from a spear holder; a knife still reaches 1.
- Add `↑` to the map-glyph coverage test in `gui/src/theme.rs` (or the source-marks test if map-glyphs has not landed).
- Add the glossary term **weapon reach** (`Reaches`): the tiles a weapon strikes across; not `Reach`.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. Shields that block — done (development)

Needs: none
Task: T58
Scout: `scripts/item.sh base_odds resolve game/src/combat.rs`, `tools.rust_lsp_references` on `Deflect` (game/src/entity.rs:1293) and on `Outcome::Deflected`, `rg -n 'Deflection' game/src --glob '!*tests*'`, `cargo rq show Buckler`
Writes: `game/src/entity.rs`, `game/src/blueprint.rs`, `game/src/combat.rs`, `game/src/strike.rs`, `gui/src/theme.rs`, the log site for `Deflected` and its line, the training site for Deflection, `game/src/combat/odds_tests.rs`, `data/skills.ron`, `data/entities/RoundShield.ron`, `docs/events.md` (the Strike path), `docs/gdd.md` (Fights: the deflection line), `docs/glossary.md`, `docs/MAP.md`

- Add `Block(pub u32)` (equipment part) and `Outcome::Blocked(Entity)`.
- In `base_odds`, find the best worn `Block` as `Deflect` is found, and add `BP_PER_DEFENCE_LEVEL × level(Shield)`.
- In `resolve`, roll the block on a hit, before graze and deflection; a blocked blow deals nothing and calls `unbalance` on the striker as a deflected melee blow does.
- Never roll a block on a sure blow (an opening).
- Train the Shield skill where Deflection trains.
- Log a block as a deflection is logged, with its own words ("turns the blow on its shield").
- Add the `Shield` skill and `RoundShield.ron` per Decisions.
- Add `◯` to the map-glyph coverage test in `gui/src/theme.rs` (or the source-marks test if map-glyphs has not landed).
- Test in `odds_tests.rs`: Shield level raises block odds by `BP_PER_DEFENCE_LEVEL`; a blocked blow deals 0 and opens the striker; a blow into an open blocker is never blocked; a buckler (no `Block`) never blocks.
- Write the order miss → perfect dodge → hit → block → graze → deflection into `docs/events.md`'s Strike path.
  Why: no doc gives the whole order of one attack (found writing this plan).
- Add the glossary term **block**: a shield turning a whole blow (`Block`); not a deflection, which turns a graze.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. Bracing — done (development)

Needs: none
Task: T59
Scout: `cargo rq show Trip Shove OffBalance`, `scripts/item.sh perform ride game/src/technique`, `scripts/item.sh armor_reduces_damage game/src/combat.rs`, `scripts/item.sh dealt game/src/damage.rs`, `scripts/item.sh unbalance game/src/effect.rs`
Writes: `data/entities/Brace.ron`, `data/entities/Braced.ron` (the effect), `game/src/combat.rs` or a new handler beside `armor_reduces_damage`, `game/src/technique/shove.rs` (refuse a shove on the braced), tests, `data/telling/` lines for the technique and effect as other techniques have them, `docs/glossary.md`, `docs/MAP.md`

- Add the `Brace` technique and the `Braced` effect per Decisions, as data where the effect system allows.
- On the next blow a braced creature takes, double its armour against it; then end `Braced`.
- If that blow's damage after armour is 0, `unbalance` the striker.
- A shove (technique rider or `Strikes(Back)`) leaves a braced creature where it stands.
- End `Braced` at the creature's next action if no blow came.
- Test: a braced creature takes a blow with armour doubled; a wholly soaked blow opens the striker; a braced creature is not shoved; `Braced` ends on the next action.
- Add the glossary term **brace**.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 4. The style: Spear and shield — done (development)

Needs: 1, 2
Task: T60
Scout: `cargo rq show Fencing Brawling`, `scripts/item.sh register game/src/style.rs`, `rg -n 'Riposte' game/src/style.rs game/src/entity.rs`, `scripts/item.sh outnumbered game/src/combat.rs`, `rg -n 'Footwork' game/src`, `scripts/item.sh opportunists register game/src/opportunity.rs`
Writes: `data/entities/SpearAndShield.ron`, `data/skills.ron`, `game/src/entity.rs` (`Does` variants), `game/src/style.rs`, `game/src/combat.rs`, `game/src/opportunity.rs`, `data/telling/` lines for the principles as Fencing's have them, tests, `docs/gdd.md` (Styles), `docs/MAP.md`

- Add the style and its skill per Decisions, with `Does::Holds`, `Does::ShieldBlow`, `Does::StandsFast`.
- Holds: in `outnumbered`, subtract one for a defender that follows a style granting it, holds a `Block` shield, and did not step on its last action (read it as `Footwork` reads movement).
- Shield-blow: on `Done<Strike>` with `Outcome::Blocked`, shove the striker one tile, beside the Riposte handler.
- Stands fast: in `opportunity`, a holder also gets a free blow when a foe's step ends inside its weapon's reach from outside it.
  Why: the free blow for stepping out already decides reach, perception and enmity; stepping in is the same test with the inequality turned.
- Test each principle at its level and not below it; Holds lapses after a step; Stands fast fires with a spear at 2 tiles and with a knife at 1.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 5. Armour by kind — done (mechanical)

Needs: none
Task: T61
Scout: `cargo rq show LeatherArmor HideJerkin`, `cargo rq refs LeatherArmor`
Writes: `data/entities/PaddedCoat.ron`, `data/entities/MailShirt.ron`, `data/finds.ron`, `gui/src/theme.rs` (no new glyph: `[` is ASCII)

- Write `PaddedCoat.ron` and `MailShirt.ron` per Decisions, copying `LeatherArmor.ron`'s shape.
- Add `PaddedCoat` too, `(blueprint: Some("PaddedCoat"), rarity: Some("common"), weight: Some(1))`: `find::tests::the_shipped_table_lists_every_item` requires every Item in `data/finds.ron`. Any later slice that adds an Item does the same.
- Add `MailShirt` as its own entry in `data/finds.ron` (HideJerkin is only a recipe output there, not a find): `(blueprint: Some("MailShirt"), rarity: Some("uncommon"), weight: Some(1), floors: (5, 9))`. The shortest dungeon, Caves, has 9 floors, so 5 to 9 is its deeper half; the Castle (12) gets it too.
- Run `cargo rq show PaddedCoat MailShirt` and confirm both resolve.

Done when: `cargo rq show PaddedCoat MailShirt` resolves both, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 6. The Soldier origin — done (development)

Needs: 1, 2, 3, 4, 5
Task: T62


Scout: `cargo rq show Duelist PitFighter`, `rg -n 'key:' data/origins.ron`, `ls bench/builds`, `rg -n 'variety|survival' bench/targets.ron`
Writes: `data/origins.ron`, `data/entities/Soldier.ron`, `bench/builds/soldier.ron`, `bench/targets.ron`, `bench/report.*`, `docs/gdd.md` (The character/Origins: five origins), `README.md` (if it lists the origins), `docs/MAP.md`

- Add the origin and its blueprint per Decisions, with the summary from Decisions.
- Add a bench build `soldier` with `origin: "Soldier"`, and add it to `variety` and `survival` in `bench/targets.ron`.
- Run `balance` (at most 3 runs); if the soldier is far off the other origins' survival, move `RoundShield`'s `Block` or the coat's armour, and report the numbers.
- Update the GDD's Origins list.

Done when: `GameState::new_as` with `"Soldier"` starts a game (a test like the other origins'), the bench report carries the soldier's row, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 7. Soldiers in the dungeon — open (development)

Needs: 4, 5
Task: T63
Scout: `cargo rq show HollowSentry Goblin`, `cargo rq refs HollowSentry`, `rg -n 'HollowSentry' data/*.ron`
Writes: `game/src/blueprint.rs` (a creature blueprint follows a style: see the first bullet), `game/src/spawn.rs` if needed, `data/entities/LoneSoldier.ron`, the floor tables that place middle-floor humanoids, `data/entities/HollowSentry.ron`, `data/telling/` lines a creature needs (as `HollowSentry` has them), `bench/report.*`, `docs/MAP.md`

- A creature blueprint cannot follow a style yet (only an origin attaches one, `origin.rs:190`). Add an optional `style: Option<String>` to `Blueprint`, modelled on `spells`/`techniques` (resolve it to an id, inherit and replace it in flatten, check the id names a style), and in `spawn_id` spawn it and `holding::attach` it to the owner. One style followed; no carried ones. A test: a blueprint with `style` spawns attached, so `style::followed` finds it.
- Add the soldier creature per Decisions (glyph `p`, a creature letter not yet used), placed alone on the middle floors.
- Give the Hollow Sentry a `RoundShield` in its equipment.
- Run `balance` and report which numbers moved.

Done when: a test or `cargo rq show LoneSoldier` shows the creature resolves with its style at 3, the bench report is committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

## Out of scope

- Armour's cost to the wearer (stamina or speed): a plan that turns stamina on for everyone.
- The knight's own road: the sword as a mark, plate, fighting in armour from a fight book ([[fighting-in-armour]]), vows ([[chivalry-and-vows]]), horses ([[warhorses]]), guarding others ([[protecting-others]]).
- Shields that cover against missiles from one side (the research's Cover idea), and shield walls of several creatures.
- How the Soldier's service ended as a choice at the start (Battle Brothers' backgrounds, [[soldiers-in-games]]).

## Connections

**Reads**
- combat: `Block` is rolled in `combat::resolve` beside `Deflect`; Holds changes `combat::outnumbered`; Brace changes the armour step (`damage::Taken::dealt`)
- skills: the Spear and Shield skills, Shield's level read in `combat::base_odds` as Deflection's is
- techniques: Brace is a `Technique`; Shield-blow and Brace reuse `Rider::Shove` and `effect::unbalance`

**Read by**
- origins: the Soldier origin starts with the spear, round shield, coat, Brace and the style (`data/origins.ron`) *(planned: soldier 6)*
- styles: `Spear and shield` grants Holds, Shield-blow and Stands fast through `Does`, read in `style.rs`, `combat.rs` and `opportunity.rs`
- ai: a creature's reach comes from `weapon_reach`, so a spear-carrying foe strikes and takes free blows at 2 tiles *(planned: soldier 1)*

## Relations

- part_of [[Plans]]
- builds_on [[soldier]]
- builds_on [[knight-archetype]]
- builds_on [[0025-origins]]
- builds_on [[0019-styles]]
- builds_on [[0024-techniques]]
- relates_to [[shields]]
- relates_to [[armour]]
- relates_to [[defence-that-attacks]]
- relates_to [[map-glyphs]]
