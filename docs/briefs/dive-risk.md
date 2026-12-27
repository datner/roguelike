---
title: dive-risk
type: brief
permalink: roguelike/briefs/dive-risk
updated: 2026-12-27
commit: "af425078"
---

# dive-risk

What a session needs before it touches [[stretch-rest]] or [[rolled-casts]]: how rest, health, encounters, tiered rolls and openings work in the code, what the owner turned down, and what is still open. It began as "generate enemies instead of templates"; the root was that a floor's cast is fixed per phase and that rest refills on every floor. Lines marked "scout" were reported by an agent and not read by the author.

## Rest and health

- [find] The regeneration tick runs always, in fights too: 5% of max every 300 ticks until the budget is empty; only death stops it. game/src/rest.rs:73
- [find] Budget is max health × (125 + 10 × Recovery level) / 100. game/src/rest.rs:152:4
- [find] A new floor refills the budget and forgets `Wounds` but does not heal; only camp fills health. This is the function stretch-rest changes. game/src/rest.rs:168:15
- [find] `R` only waits turns; it is refused with a hostile in view, at full health or with no budget. The refusal text is here. game/src/rest.rs:187:8
- [find] `Wounds` is only the enemy harm still able to train Recovery, 2 XP a point healed; it is not an injury. game-core/src/base/entity.rs:1058:12 and game/src/rest.rs:119:4
- [find] `Regeneration { interval, per_floor, share }`, the part to rename. game-core/src/base/entity.rs:1066:12, set only in data/entities/Player.ron:22
- [find] The saved budget, `RestBudget { left }`. game-core/src/base/entity.rs:1082:12, read for the status line at game-base/src/vitals.rs:22
- [find] Recovery's pace is interval × 10 / (10 + level). game/src/rest.rs:58
- [find] Max health is the blueprint's base + 2 × Toughness level; a gain also heals by the gain. game-base/src/health.rs:62:8
- [find] Toughness trains from enemy harm by share of max health, and decays by the attacker's name, 20 / (20 + uses); falls teach nothing. Scout: game-base/src/health.rs:119
- [find] Skill XP is 50 × level², up to level 20. game-core/src/base/skill_book.rs:252:8
- [find] Burying remains is the only heal below camp besides regeneration: half of max. game/src/remains.rs:21:11
- [find] A find that heals is refused at load. Scout: game/src/base/find.rs:142
- [find] Arriving anywhere goes through `enter`, which calls `rest::arrive`. game/src/dive.rs:641, the call at :675
- [find] A landing is every `landing_every` floors and the bottom. game-base/src/dungeon.rs:156:12

## Encounters and rolls

- [find] Groups are placed in list order with an exact count per floor; nothing about who is there is rolled. game/src/start/populate.rs:157:4
- [find] `Encounter { members, count, phases, at, asleep, bottom }`. game-base/src/dungeon.rs:324:12
- [find] `Amount` is a flat number or a curve of (floor, value) points, interpolated. game-core/src/base/curve.rs:11:10
- [find] The Caves' whole cast list. data/dungeons/Caves.ron:60 to :99; the Castle's from data/dungeons/Castle.ron:29
- [find] Non-test readers of `.encounters` to move or keep: game-base/src/dungeon.rs:176, 208, 625, 631, 647, 671, 689, 695, 718; game/src/start/populate.rs:165; game/src/base/telling/traces.rs:211; game/src/base/telling/arrival.rs:20; game/src/balance.rs:913
- [find] Tests that reach into `encounters`: game/src/assembly/tests/state.rs:51, game/src/dive.rs:1710, game/src/base/telling/arrival.rs:606, game/src/base/telling/traces.rs:761
- [find] The load check that every floor changes its kinds, by phase; casts must feed it. game-base/src/dungeon.rs:687:8
- [find] Bottom guardians are checked one per phase; keep them in `encounters`. game-base/src/dungeon.rs:716:4
- [find] What creatures yield becomes a floor's materials, so casts must be read here too. game-base/src/dungeon.rs:193:12
- [find] The tiered roller: `rarity::roll` picks the band, then the weight. game-core/src/base/rarity.rs:98; bands (5, 20, 75) in data/rarity.ron
- [find] `Rarities::new` refuses odds that don't sum to 100; copy it for `danger.ron`. game-core/src/base/rarity.rs:34
- [find] `FindDef` is the entry shape to copy: rarity, weight, dungeons, floors, phases. game/src/base/find.rs:25:12
- [find] The arrival line shows the pattern for a roll that moves no shared stream: a local generator from `floor_seed`. game/src/start/populate.rs:265:4
- [find] The stream constants; add `CAST` beside this. game-core/src/base/rng.rs:22:15
- [find] `floor_seed` gives a floor's own seed from the game's seed, dungeon, phase, dive and floor; `crate::dive` re-exports it. game-core/src/base/dive.rs:34:8
- [find] `new_here` decides "first seen on this floor" from encounters. game/src/base/telling/arrival.rs:10:4
- [find] A creature's rating is isqrt(offence × defence) and needs a spawned creature, so a load check can't use it. game/src/rating.rs:25, :45

## Fights

- [find] A hit spends an opening before its riders apply, so one move can use an opening and leave another. game-base/src/effect.rs:130:8
- [find] Brace doubles armour against the next blow or shot; a blow fully soaked leaves its striker open. game/src/combat.rs:43:4 and game/src/combat.rs:55:4
- [find] A technique can need a weapon, skill, style, combo or body part, never a state of its target. game-core/src/base/technique/defs.rs:70:10
- [find] The ten style principles; Riposte is shared by Brawling (4) and Fencing (5). game-core/src/base/entity.rs:1486:10
- [find] Hit, dodge, block, deflect and cover odds are gathered here. game/src/combat.rs:414:15
- [find] A boulder takes 25% off a shot. game/src/ranged.rs:34:18
- [find] Stepping out of reach, or shooting inside it, draws a free blow; no clean withdrawal was found. Scout, sprint and Dash unread: game/src/opportunity.rs:184:15
- [find] Timed effects in data are Bleeding, Braced, Held, LastStand and OffBalance; there is no prone, dazed or blinded.

## Turned down

- [rejected] Healing by striking back: it pays for trading blows, and the owner wants deliberate play.
- [rejected] Anything that needs an "in combat" state: the game has none.
- [rejected] Lasting wounds, a heal on arrival, a healing place on every floor, removing regeneration: more than the problem needs, and Recovery runs on the regeneration tick.
- [rejected] Enemies generated from parts: each kind asks one question, and Beast lore learns kinds by name.
- [rejected] Loose weighted rolls: the owner wants tiers, as in finds, so new content never dilutes the balance.

## Watch out

- [gotcha] `docs/gdd.md:164` says outright that nothing wears down across a dive; stretch-rest reverses it, so the GDD changes in the same slice.
- [gotcha] `per_floor` in bench/src/floors.rs and bench/src/targets.rs is an unrelated name.
- [gotcha] One-question scouts answer; "how does all of X work" spends 30 calls and returns nothing. Name the function.
- [gotcha] `scripts/item.sh` and `scripts/map.sh` go alone in a bash call, and `sed` on a file is refused.
- [gotcha] There are only two sides, so groups can't fight each other until factions.

## Open

- [open] Ranged against melee: stretch-rest makes each hit cost more, which favours whoever is hit least. The bench does not show the gap the owner feels.
- [open] The owner's aims for styles, not yet planned: pit fighter chains openings and grows by being hurt; duelist fights from just out of reach; soldier answers blows with brace, parry and shield.
- [open] Variants of known kinds, by what they carry or how they behave, follow rolled-casts.
- [open] All numbers in both plans are Claude's drafts.

## Relations

- relates_to [[stretch-rest]]
- relates_to [[rolled-casts]]
- relates_to [[gdd]]
