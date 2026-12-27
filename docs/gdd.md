---
title: gdd
type: note
permalink: roguelike/gdd
---

# Game design document

How the game works, by system, written so that a new system can be designed from this document
alone. It replaced the vision (`docs/vision.md`, in git history) on 2026-11-15 and is the one
place the game's rules are stated; finished plans and ADRs still call it "the vision". What the world is and how it feels is [[bible]]; the order
things are built in is [[roadmap]]; the evidence is [[research]].

Two marks:

- **Now:** what the game does today, where that is less than the design.
- **[Claude]** a proposal the owner has not ruled on. Build nothing costly on one. All of them are
  listed again in "Still Claude's".
- Everything unmarked is the owner's.

The goal over all of it: a game that is fun and interesting. A rule with no reason to be fun is a
defect, whatever else it achieves.

## Pitch

A turn-based roguelike with permadeath where the history you dig up is your own. A character
becomes what it does, dies or retires, and the next one to come walks into a place that remembers
the last, rightly or wrongly: a shrine where someone fell, a revenant that fights with your old
techniques, a mentor growing frail, a village that thinks your predecessor was wicked.

Under that sits a tactical game: short fights where the obvious attack is sometimes wrong and you
can see why before you act, in dungeons whose rules lean a different way each time you go down.

## Pillars

- [pillar] 1. **You become what you do.** Skills grow by use; things done together lead to discoveries. There are no classes.
- [pillar] 2. **Progress comes from new and hard things.** Repetition teaches less and less; variety and danger restore it. Grinding is not punished, it is pointless.
- [pillar] 3. **Boring-but-useful is one keystroke.** If the best option is dull, it is a single action that runs until done or interrupted.
- [pillar] 4. **Discoveries need stakes.** Inspiration comes only from a use with something at risk: a life in a fight, a rare material in a craft.
- [pillar] 5. **Time is neutral.** No hunger, no clock, nothing that punishes the slow or rewards the fast. Nothing decays during play. Time passes between lives, and that is where decay, ageing and succession happen.
- [pillar] 6. **Content is data.** Every kind of thing is RON composed from reusable parts.
- [pillar] 7. **Every "why?" has an answer on screen.** Each system has one place where it is shown. What you do not know is shown as unknown, never left out.

Three bars from the roadmap stand beside them, for any minute of play: the turn has decisions in
it, the world is somewhere, and the look is this game's and no other's.

## What earns a place

The tests a new thing must pass. They are the fastest way to use this document.

| Thing | Test |
| --- | --- |
| A system | It reads at least two other systems and is read back by at least one; it has one place on screen; that place can be made simple, or the system is cut down until it can |
| A creature | It asks a question the others do not: the naive build loses to it at par, an answer build wins, and well above par strength alone wins |
| A terrain | It does one thing, and gives an existing technique a target |
| A skill | Some system reads it, in one place |
| A style | It changes how its follower acts, not only a number: skills give numbers, styles give behaviour, proficiencies give permission |
| A find | It changes a decision: one bad moment (a tool), how a build plays (a signature find), or what to risk carrying (a valuable) |
| A phase | It cuts both ways for every build, and it changes what the ground or the rules allow, not only a damage figure |
| A remain of a past life | It has a stake: something to take, to lose or to answer for |
| A choice before a dive | It takes one action at most, and no option is always right |
| Any option | It is not strictly better than its neighbour, and it is not a slow, safe, rewarding loop |

## Non-goals

- [non-goal] No classes, and no difficulty setting: the origin is the difficulty choice.
- [non-goal] No stronger start from earlier lives. A lineage gains knowledge and options, never flat power.
- [non-goal] No hunger, wear clock, turn limit or anything else that makes waiting cost.
- [non-goal] No identifying things by use. A find says what it does; knowing more is lore's job.
- [non-goal] No dialogue trees, quest log or written plot. Nobody is chosen and nothing needs saving.
- [non-goal] No world simulated beyond the floor you are on, and no settler needs or economy beyond trade.
- [non-goal] No facing and no flanking. No stealth system: hiding is only being out of sight.
- [non-goal] No creature that learns. Only the player grows.
- [non-goal] No map to memorise: layouts are rolled anew on every dive.
- [non-goal] No upkeep through crafting, and no weight juggling.
- [non-goal] No action that needs the mouse.
- [non-goal] No easier mode without permadeath.

## The core loop

Four loops, each inside the next. A loop is good when it is fun with the outer ones taken away,
and each is built and proven in that order.

| Loop | Length | What it asks | What it gives |
| --- | --- | --- | --- |
| A turn | seconds | The board states a problem: who is winding up, how outnumbered a step leaves you, what the ground offers | An opening made or spent; HP kept or paid |
| A floor | 10–20 min | Which fights to have, which to go round, how to spend the rest budget | Finds, materials, xp from what was new or dangerous |
| A dive | ~45 min a stretch | At each way-landing: go home with what you carry, or go deeper while this phase lasts | What is banked at camp; depth reached; a tale told your way |
| A life | 6–10 h | What to become; when what you came for is enough | An ending; a legacy worth what the life was |
| A lineage | many lives | What to leave, and how to be remembered | A camp with people in it, knowledge of the place, remains below, the endings |

The pull between the loops is the game. The dive serves the life (deeper is newer, and new is how
a character grows). The camp serves the lineage (what is banked and told is what survives). A
player at a way-landing is choosing between the two.

## Rules every system shares

- [rule] **The game says what a thing does, never what it is.** Rules and numbers are stated in full and are true. What a phase, a dungeon or a creature is, and why, is never stated by any screen. This line is how pillar 7 and the bible's "nothing is explained" both hold; without it they read as a contradiction.
- [rule] **The game never lies; people do.** Only people mislead, and their words are marked as theirs ("They say…").
- [rule] **One language of conditions.** Discoveries, endings, judgements, settlers' arrivals, whether a creature talks, signs and revelations are all requirements over the same things: skills, styles, deeds, phases, places, standing, the lineage. Any system can be a condition for any other.
- [rule] **Bonuses add, in one place, under one cap.** Every bonus to a number is an additive percentage, summed in one place, with a cap per kind of number in data. The same place gives the breakdown shown to the player, and the bench reports a build that reaches a cap.
- [rule] **Time.** Within a dive time is counted in ticks and nothing is owed to it. Timed states store a start and a duration. Some states are bounded by the dive (a meal) or the floor (a truce, the rest budget) and have no duration. Between lives time is counted in lives and in the gap.
- [rule] **Only the player learns.** Creatures have the skills in their blueprint.
- [rule] **Determinism.** The same seed and inputs give the same game. It is what makes the why-key, the bench, replays and the daily seed cheap.

## Fights

Everything else stands on a fight being a decision. It is one when the obvious action (bump the
nearest thing) is sometimes wrong and you can see why before you act. Sometimes, not always:
overpowering an encounter is a choice of its own, paid in HP.

- [rule] **Energy and turns.** Creatures act when they have the energy; faster ones act more often.
- [rule] **Attacks can miss.** Combat skills raise hit chance and damage. A miss can still **graze** (half damage, only the effects meant for grazes). A defender answers two ways: a **perfect dodge** (the body) leaves nothing, and a **deflection** (the gear) turns a graze aside. A shield may also **block**: it turns a whole blow that hit, and leaves the striker open. Each is an outcome other things react to: a riposte follows a dodge, a shield bash a deflection.
- [rule] **Outnumbered is one rule.** Each foe adjacent beyond the first makes you easier to hit. Corridors, corners and doors follow from it.
- [rule] **Openings are the currency.** A creature that is off balance is open. Some actions make an opening (a shove, a trip, a blocked blow, an ambush, a foe stepping onto rubble); others spend one (the heavy techniques hit far harder into it). A style is a way of making and spending openings. **Now:** off balance is made by a trip, a headbutt, a lunge at Fencing 5, waking by harm, a blow turned aside (its striker), a step onto rubble, a shove into a wall, a closed door or a creature, and opening a door onto an awake enemy beside it that you had not seen (caught in the doorway: it cuts both ways, and a dozer does not count). Lunge, Vertical slash, Heavy swing and a bump with a knife spend it for +100%. Every attack into an opening (a bump, a shot, a spell) is sure and pays at least +25% (the larger of its own spend and the opening's bonus); the action ends the opening at the hit, a wind-up counts as open and is not spent, and an opening is short (200 ticks). The trip deals no damage and only makes an opening; making an opening (a trip, a headbutt, a shove, an aimed shot, the arcane lance) staggers a wind-up and leaves it open, while plain damage no longer does. The arcane lance leaves what it hits off balance. It is seen when made: a light shake, streaks at the map's edges, and a `!` over the creature. The bench's twins that never trip beat always-trip builds against dolls by 8–25% (the lance ties its twin), so the trip is not the drift; it pays when needed (a brute's wind-up broken), not in damage per turn.
- [rule] **The bump is a choice.** What a plain attack does depends on the weapon and where you stand: a spear strikes two tiles deep, an axe everyone adjacent, a rapier lunges across a gap, a mace knocks back. **Now:** the rapier strikes through, the sabre in an arc, the bows knock back one tile; no spear, axe or mace. The origins' builds now trip first and bump or shoot after.
- [rule] **Telegraphs, never Simon says.** A heavy blow is announced a turn ahead with its tiles shown, and the telegraph shows target and kind together. The answers trade: step away and lose tempo, interrupt (a hit staggers it, a miss eats the blow), or take it on armour. Stepping back is not free because of what else is true: a second foe, a wall, a blow that covers two tiles.
- [rule] **Intents.** Every hostile shows its next action where it can be known: who the archer draws on, where the wolf will land. **Now:** every hostile in view states its next action: a side-panel "In sight" box, the Look box's "Next:" line, and a tint on the ground a shot, spell or technique would strike.
- [rule] **Retreat works.** Sprinting makes steps cheaper, drains stamina and forbids attacking. Doors close, a parting shot covers a withdrawal, and hostiles have morale: they break and flee too. **Now:** a hostile flees as a state that ends in a last stand (cornered), a rally (it runs for its kin) or calm; opening a door costs a turn and a half where closing costs one, and a creature with no hands cannot open one. A step out of a foe's melee reach, or a shot inside it, gives that foe a free blow first (opportunity); the warning names each foe, its odds and what its blow does. Styles answer it: a brawler's free blow that lands pins (from Brawling 2: the step or shot is not taken, its turn spent, free again next turn), a fencer's leaves the mover open a tile away (from Fencing 3, where a lunge reaches), a bow dancer's shots give no free blow (Bow dancing 3, a short bow in hand) and its own free blow is a point-blank shot that spends an arrow (Bow dancing 4).
- [rule] **Not every fight is mandatory.** Going round, hiding, luring and talking skip one. Fighting gives finds and martial xp; skipping keeps HP and rest budget.
- [rule] **Casting and shooting are fights of their own.** (Taken up by the owner as a direction; unfinished.) The rules above are melee's, and the bench shows every other build dominated. The decision a caster makes each turn is what to pay: a discipline is a risk (mana runs out, heat builds toward a backlash, reagents are cargo, HP is HP). Spells and shots make openings like shoves do (a frozen foot, a pinned cloak), so one currency runs through all three.
- [rule] **Shooting is ground and the draw.** A ranged shot is snap (drawn on the move), plain, or aimed (the shooter drew and held a turn): surer, harder, and a full hit makes an opening. A boulder next to a creature, between it and the shooter, covers it from arrows and from bolts (a spell that flies its line); an area, a touch or a summons ignores it. Archers draw before they loose and take cover; the answer is a step: behind a boulder, out of sight, at its elbow. **Now:** built. The draw is an action (the wait key draws a bow): aimed is +20% to hit and +50% damage; a snap is -20%; a boulder on the tile next to the target takes 25% from an arrow and stops a bolt one time in four; the Caves dig 8 a floor. The goblin archer draws, then looses, and steps into cover when it can. The bench's shooters draw from 4 tiles off, and their action kinds rose from 1.7 to 2.2 a won fight (wanderer, Caves), the shot share fell from 63% to 43%; the bot seeks no cover.
- [rule] **Measured.** Per fight a build wins, the bench reports how many kinds of action it used and what share were plain bumps. Target: three kinds or more at par, none over 60% of turns. **Now:** on the Caves dive all seven origin builds pass (three to five kinds, the commonest at 33% to 56%). The duelist still dies early, a survival miss older than this.

## Creatures and encounters

- [rule] **Each creature asks one question.** The shaman asks who dies first; the wolf says you cannot outrun it; the brute winds up a blow; the skirmisher backs off and shoots; the swarm wants a chokepoint or an area.
- [rule] **Encounters, not single creatures.** A dungeon lists groups: a pack, a war party with its brute in front, an archer post at a chasm edge, a den in a dead end, a loner. Each stands round an anchor on ground it suits.
- [rule] **Some are asleep.** A sleeper wakes when it hears you (twice as far while you sprint), is struck, or is alarmed by a fellow. A blow at a sleeper hits more often and what it wakes starts off balance. Auto-explore goes round sleepers; looking at one shows what it hears.
- [rule] **Roamers** wander the floor from the start, so resting in the open can be found. They never arrive because time passed.
- [rule] **Memory and morale.** A foe that loses sight of you goes to where it last saw you, which makes a lure. A group that is losing breaks. A goblin that breaks runs for its kin and rouses them: a dozer its shout reaches wakes and takes up its quarry.
- [rule] **Some hold ground.** A holder fights only within a set radius of the tile it was placed on, and walks back once its foe is beyond it, so a room or a post stays its own. **Now:** built as the `Holds` part (radius) and the `Home` it is placed on; no creature has it yet, and it reads "returning to its ground" in the forecast.
- [rule] **The mourner moves only unwatched.** While its tile is in your view it holds still and never strikes; out of view it closes in on you by the shortest way, opening doors, if you are within its few path steps, and bumps if beside you. It is the one creature that senses you through walls (ADR 0007). Its answer is to keep it in view, back to a wall, or close a door and step away; smoke and corners turn against you. Its look says so. `[Claude] draft`
- [rule] **Par.** Each depth has a par strength. Deeper is newer and harder, and a kind met for the first time may surprise once; after that lore shows it.

## Terrain

Each terrain does one thing.

| Terrain | Does |
| --- | --- |
| Door | Breaks sight; makes a chokepoint; can be closed behind you, and what has no hands cannot open it |
| Chasm | A shove into it kills, or drops the player a floor |
| Deep water | A shove into it costs a turn hauling out; a kill for what cannot swim |
| Rubble | A step onto it costs two |
| Boulder | Covers whoever stands behind it from missiles across it, arrows and bolts. **Now:** built: a boulder takes 25% off a shot across it and stops a covered bolt one time in four; 8 to a Caves floor, drawn `●`; a shove into one stops and unbalances |
| Arrow slit | A wall that sight and missiles cross, never walked. **Now:** built: a vault lays one with `=`, drawn `'` in the wall's grey (a draft); no vault uses it yet |
| Tall grass | Hides whoever is in it beyond the next tile; burns |
| Darkness | A light is a trade: you see, and you are seen. **Now:** sight is line and light (ADR 0041): you see what is lit and in line, and only the next tile of the dark; a creature sees in the dark by its kind (a goblin 6 tiles, a rat or a beast 8, `Eyes`, [Claude] draft) and makes out a lit one from 11. `L` douses the held light or lights it again, a turn each; a doused light lights nothing wherever it is, dropped or thrown. A glimpsed light draws, repels or is ignored by kind, the dark is drawn black, and the Castle's halls are mostly dark (3 sconces, 1 torch, 1 brazier; the Caves keep their goblin fires), all `[Claude]` drafts (`docs/plans/darkness.md`) |

Elements meet terrain in ways a player can predict: water carries lightning and freezes to a floor
in the Rime, mud holds, fire spreads and leaves ash. A phase then changes what the ground lets you
do. **Now:** planned (`terrain-reactions`).

Handmade **vaults** are placed by the generators: a safety-or-greed room, a guarded cache, a
sleeping war party round something worth having. **Now:** the Caves have the war
party and a room taken or left, one roll a floor; the guarded cache is built (Finds).

## Health and rest

- [rule] HP comes back from a **rest budget per floor**: about 1 to 1.5 full heals. Waiting is one keystroke. Arriving on a floor refills it; camp heals in full.
- [rule] So a floor is a budget and an avoided fight is HP kept. There is no healing item: a potion that heals would undo the budget.
- [rule] Health grows with Toughness and Recovery.
- [rule] Because the budget refills on every floor, nothing wears down across a dive. What rises is the danger of the floors and the worth of what is carried. That is enough only if something worth carrying exists: see Finds.

## Finds

**Now:** built (`docs/plans/finds.md`). An unnamed scatter rolls a find table (`data/finds.ron`: 27 entries by rarity, a phase and floor leaning it); four tools, a fire flask and a smoke pot thrown (they break where they land: a burst, caltrops or a smoke that blocks sight for 20 turns laid), caltrops, and a knotted rope used beside a chasm to climb down (a foe beside you gets its free blow); three signature finds, a knife, a staff and a charm, made when rolled from the materials of the place (the Embers' staff burns, a rat-tooth knife bleeds), and a cache (`data/vaults/Cache.ron`, floors 2 and down) of three finds where taking one crumbles the others. Looking at any find says what it does, a property test holds it. The bot picks finds up and uses no tool, and chooses nothing in a cache (a follow-up). The design:

- [rule] **Tools**: used once, for a bad moment. Smoke, a fire flask, caltrops, a rope down a chasm. Never plain healing.
- [rule] **Signature finds**: they change how a build plays. A staff, a charm, a weapon with a property, rolled by the crafting rules over materials, so one rule gives many.
- [rule] **A cache**: a room offering one of three. The dive's visible "which character am I" choice.
- [rule] **Materials**: what crafting uses (see Crafting).
- [rule] **Valuables**: things with a worth and no use (silver, grave goods, a native's heart). They are what most people come for. Carried, they are at risk; banked, they are what a character has to trade, to pay with in a parley, and to leave behind. Materials have a worth too. Things are bartered by worth or sold for coin, and Haggling moves the rate. Why: the dive is meant to push its luck, and a build that ignores crafting would otherwise carry nothing it can lose. Valuables reach into talking (paying), deeds (robbing a grave), wants (below), camp (trade) and legacy (a stash someone finds). **Now:** the `Worth` part is built (`game/src/worth.rs`): a value and one tag of `Ore`, `Food`, `Trophy`, `Goods`, on the finds that pass the three uses (feed, show, trade out: materials, the relics, a loaf); surface-common things have none. Nothing spends it yet.
- [rule] Every find shows what it does. **Now:** built: the Look box lists each mechanical part of a carried find (melee, armor, a focus's school, an `OnHit` rider, a throw, what a broken tool lays and what that does, a rope's descent, a cache's "one of three"), and smoke on a tile says its turns left.

## Dives

- [rule] **A dungeon** is a themed set of floors with its own generator, roster and terrain. Layouts are rolled anew on every dive. **Now:** two, the Caves (9 floors) and the Castle (12). The Caves change with depth, by curves (a number per floor given as points, `Amount::Curve`; figures from floor 5: halls holding pillars, a pool or a beast, each reached by a straight approach, and from floor 7 the stairs down at an approach's end; from floor 7 the floor is mirrored, its right half answering its left, nearly on floor 7 and exactly at the bottom, where the halls come in mirrored pairs, and the rock draws at one even shade): goblins peak in the middle and are gone by floor 8, rats leave at floor 5, and the field beasts that hold ground rise and hold the deep (a cave bear from floor 4, boars from floor 6, a cave ape asleep from floor 7; the bear and the ape take a hall where one is dug, a den where none is); each phase's natives thicken toward the bottom; grass thins out by floor 5, rubble peaks mid-way, chasms and water grow. A load check holds that every floor places different kinds than the floor above, in every phase. The two dungeons now have their own rosters. **Now:** the Castle holds the restless dead (a hollow sentry at doors, a mourner from floor 2, bone archers only behind arrow slits in its vaults: bone archers behind the slits of `Guardroom`, three mourners in `Ossuary`, a hollow sentry in `CastleCache`) and a thinned goblin presence (one pack and a scout, the oldest visitors passing through); the Caves keep their goblins and the beasts. Every count is a `[Claude]` draft, tuned in `dungeon-identity` slice 6. The roadmap gives the Castle darkness.
- [rule] **Way-landings.** A dungeon's data says which floors have a way back to camp: every third floor and the bottom. Between landings the only way is down. A landing's way back stands beside its way down, across the floor from where you arrive: the floor is paid either way, and the choice is made at its far side.
- [rule] **Recall** takes you home from anywhere, at a price: crafted or bought, so rare until camp has a maker or a trader. **Now:** not built.
- [rule] **Every dungeon has a bottom, and it differs by phase.** At it are a guardian and something to bring home. Camp names the guardian before you go, where lore knows it, so the dive is planned against it. **Now:** a last floor holds, per phase, one awake guardian and one relic, the same pair in both dungeons: the standing figure and the stopped hourglass (the Stillness), the ash giant and the live coal (the Embers), the frozen man and the loaf of bread (the Rime), the storm stag and the glass rod (the Tempest), the mossy horse and the rooted knife (the Mire). A relic is a plain thing with no effect. Camp names the guardian once the lineage has met it, and the relic once any life has brought it home; until then it reads `?`.
- [rule] **Coming home banks** what you carry, heals you, and lets you tell your side of what happened.
- [rule] **A way-landing is also a way down.** A dive may start at any way-landing this character has reached in that dungeon. Why: the pacing targets do not add up without it. A floor is 10–20 minutes and a life is 8–15 dives over 6–10 hours, which is about one three-floor stretch a dive; a bottom is 9–12 floors, three or four hours from the first floor. Starting every dive at floor 1 means a character either re-walks floors that teach nothing, which pillar 2 calls pointless and pillar 3 says should be one keystroke, or never sees a bottom. **Now:** a dive starts at floor 1, or at a way-landing the character fixed with a hold (`Hold`; the Caves' iron piton, the Castle's postern key, named by the dungeon's `hold`, found in its `items` from floor 5; used on the stairs up of a way-landing it stays there, spent, as a sign). At a dungeon's entrance holding landings the descend key offers the start list; the landings are kept on the character, never in the record, so the next character starts at floor 1.
- [rule] **What going home costs is the phase.** With the rule above alone, going home would be free and no way-landing would be a decision. So the phase turns when you come home (see Phases): this phase's deeper floors, natives and bottom are gone until it comes round again. Push on and you keep the phase and risk the cargo and the life; go home and you keep the cargo and lose the phase.

### The first dive

The hooks of this game (the place is not what it seems; what you dig up is someone's history)
must be obvious on a lineage's first dive, not hours in. The owner's ways to do it: script part
of the first dive; or open with the character already talking to someone at camp, a wanderer who
dove twice, lost his arm, and is leaving, and who tells you something; or a mysterious stranger.

Take the wanderer, and author only what his words need. In plans, code and data he is **the
one-armed man**, since Wanderer is an origin.

- [rule] **A lineage's first character arrives as he is leaving.** He says three or four lines and goes, and is never seen again. The lines are hearsay like any other: one is true and useful, one is wrong, and one is about a thing below that did not fit. They play as a short scene over the camp, his words over him, and he walks off into the dark; then they stay in the log (the owner, 2026-12-05: "it should be a bit of a cutscene"; `docs/plans/first-scene.md`). A key moves the scene on, Esc skips it.
- [rule] **The camp is his.** The fire, the workbench and the pot are what he left, which is why a first life has them.
- [rule] **His rope is a way home.** It hangs in the place he lost the arm and climbs to camp like stairs up: how he got out with one arm, and why his true line is "follow it and you find the way back up". It is the one authored exception to "between landings the only way is down", and exists only on a first dive (the owner's call; the `vaults` plan).
- [rule] **What he left is below.** On the first stretch: his rope, and the place where he lost the arm, with what took it still there and what he dropped still beside it. It is above par for its depth and can be gone round. So the first life already digs up a predecessor's history, before the player has a predecessor of their own. He believed a goblin took it, and a player must be able to work out why he believed it while seeing that what is there is something else; nobody mistakes a giant rat for a goblin (the owner's ruling, 2026-11-28; `first-hour` slice 7b). **[Claude]** It is a cave ape, a beast, asleep in its den: risen, a goblin's height, one forearm ending in a claw long and flat as a blade, and a goblin's bone by it. In torchlight, in caves goblins live in, that is a big goblin with a cleaver. His sabre lies beside it, and a corridor round reaches the rope out of its hearing.
- [rule] **The thing that did not fit is the first sign**, placed by a vault so that every first dive meets it. **[Claude]** A blue flame on bare stone, with nothing to burn, leaning in still air: the torch that burned blue in his telling.
- [rule] **Only this is authored**: his lines and two vaults in an otherwise rolled layout. Nothing is taken out of the player's hands, and later lives get no such scene.
- [rule] **Not the stranger.** Someone who knows more than they say is a narrator who knows, which the bible rules out. The wanderer knows only what happened to him, and is wrong about part of it.

As built (the `first-hour` plan):

- [rule] **His lines** are the beats of a scene, `first_arrival` in `data/camp.ron` (figure, where he stands, where he leaves to, beats: `Narrate`, `Say`, `Leave`). Their text is logged in order in place of `arrival` when a game starts with no records (`GameState::new_in_lineage` with an empty slice); every later character gets `arrival`. They are fixed lines, outside the telling, because one is wrong on purpose and a telling never states a falsehood. He is no entity: he is gone when the player can act. The loaded scene carries his walk (`camp::Scene.path`) for a frontend to play (`Camp::scene`). **Now:** `front` steps through its beats (a key moves on, Esc skips, the log fills as they play; ADR 0039) and the window draws them on its own clock: the camp fades in, lines type out in a caption or over him, and he walks off, fading; a key or click finishes what is playing first, and with motion off lines show whole and he does not walk (`gui/src/scene.rs`). The spoken lines and his two tiles are `[Claude]` drafts until the owner rewrites them.
- [rule] **The first dive is fixed** by `first_dive: (phase, dungeon)` in `data/camp.ron`. A lineage's first character (the same condition) has `GameState.kept.first_dive_fixed` set, saved with them, and `dive::ascend` clears it on first coming home. While it holds and the camp has a `first_dive` (`camp::fix`), no other phase can be waited for and no other dungeon entered; the refusals are reasons from `data/reasons.ron` (`sky_holds`, `way_shut`), checked in `phase::refusal` and `command::reject_input`. Deleting the field lifts the fix; the bench lifts it with `GameState::lift_first_dive`.

## Phases

- [rule] **A phase leans the whole world one way, for everyone**, you included: an element that is stronger, a rule that bends. It has natives made for it, floors and finds only it has, its own materials and its own bottoms. It cuts both ways and is never simply better.
- [rule] **A phase is a set of leans on any system.** An element is one kind of lean, and only the first phases have one.

  | Phase | Element | Rule it bends now | Opposite |
  | --- | --- | --- | --- |
  | the Stillness | none | none | not yet seen |
  | the Embers | fire | held light reaches further | the Rime |
  | the Rime | cold | stamina comes back more slowly | the Embers |
  | the Tempest | shock | ranged falloff | the Mire |
  | the Mire | acid | steps cost more | the Tempest |

  Later phases lean something that is no element: growth, memory, light, regret, appetite.
- [rule] **Other systems read the phase.** A style may thrive in one; a discovery may need its stakes in one; a dungeon faction's strength and mood shift with it; its materials carry its properties into crafting and cooking.
- [rule] **Attunement** is one skill per phase. It grows like any skill, by uses that pass a test while in that phase, not by time spent there, which would reward idling. It pays off in one place: how much of the phase's hardships you bear, as a sailor stands firm on a swaying deck. Each level takes 5% off a hardship (the Rime's slower stamina, the Mire's dearer steps), at most 75%; a boon (the Embers' reach of light) and the element's damage stay whole for everyone.
- [rule] **Phases have opposites**, arranged on a wheel. **Now:** the opposite is data that nothing reads.
- [rule] **A phase can be understood**, and an understood phase shows a further one (the Embers shows the Pyre). Understanding is lineage knowledge. See "Signs and understanding" below.
- [rule] **A dive is fixed to the phase it began in.**
- [rule] **How a phase is reached. Now:** built (`docs/plans/lineage-first.md`): the phase turns as below and nobody picks it. The bible forbids a person choosing, summoning or steering a phase, and under pillars 3 and 5 together anything reachable by waiting is free, so "waiting for a phase" would be choosing one under another name; the wait verb and its key are gone. The first dive stays fixed. Coming home says the new phase's air in one camp line; the gap's roll has a range per gap in `data/legacy.ron`.
- [rule] **The phase turns when you come home.** There is one phase for the world. It moves one place along the wheel each time a character returns from a dive that reached a way-landing, and by a rolled amount across the gap between lives. Nobody waits for a phase and nobody picks one. What the player chooses is which dungeon to enter in the phase that has come, and how far to go while it lasts. A dive to the first way-landing and home is the way to let a bad phase pass, and it is play, with its own xp and cargo.
  - Camp shows the phase, its known leans, its known natives and the guardians known at each
    bottom. What comes next is shown once the lineage has seen that turn of the wheel, and as "?"
    before. So the wheel is learned, across lives, and a late character can plan two dives ahead
    ("reach the second landing now; the Embers come after the Mire").
  - The first character of a lineage arrives in the Stillness.
  - This changes pillar 5's "only when you choose to wait" and pillar 3's example. Time stays
    neutral: the wheel counts dives, never ticks, and no action is slower or faster for it.

### Signs and understanding

How a phase comes to be understood, and what that gives.

- [rule] **A sign** is one observable thing about a phase that does not fit its folk name: a detail on a floor, how a native dies, what its material does in a recipe, what is at its bottom. Each phase has a handful, each written as a condition (where, how deep, in which dungeon, having done what). Seeing a sign takes being there, so it has stakes.
- [rule] Signs seen are lineage lore, kept in the journal as plain observations with no conclusion drawn.
- [rule] **Understanding** a phase is holding enough of its signs. It is the lineage's, not the character's. It gives: the further phase's name, its leans shown, an attunement skill for it, and lore of its natives.
- [rule] **The further phase was always there.** Now and then the wheel brings the Pyre where the Embers would be, from the first life on. A lineage that has not understood the Embers sees "the Embers" at camp with one more line, "something is different", and leans shown as "?". It is harder. A lineage that has understood sees the Pyre named, with its leans, and can prepare. Nothing about the place changed.
- [rule] **The first sign is on the first dive**, and it is made obvious (see "The first dive"). **Planned** (`notices`): coming into view, it opens a notice over its tile with what the Look box says of it.
- [rule] **The Stillness** is a phase like the others. What it embodies is the owner's to settle between two: it is the third of a trio about change (the Tempest the sudden, the Mire the gradual, the Stillness no change at all), or it is kept for the true ending.

## The character

```
origin ──> starting skills, abilities, a want
skills ──combinations──> proficiencies (passive, permanent)
   │                └──> styles (active) ──invent──> techniques / spells / recipes
   └── grow by use, practice and lessons
abilities: from what the creature is; never learned, never on a scroll
```

### Origins

- [rule] An origin is what a character is when they arrive: abilities, a few starting skills, a kit, maybe a style in progress. **Now:** Wanderer, Duelist, Hedge mage, Pit fighter, Soldier (spear, round shield, padded coat; follows Spear and shield; Brace).
- [rule] Origins need not be equally strong; choosing one is the difficulty choice.
- [rule] An origin is the same start on every life of a lineage.
- [rule] **Heirs** are origins a lineage has earned (see Legacy). An heir starts differently, never stronger.
- [rule] **An origin carries a want**: the reason this person came, written as a condition (a worth brought home, a kind of thing found, a depth seen, someone's fate learned). Meeting it is a character ending (see Endings). Why: a life is "an arc of becoming" with nothing that says when it has arrived, and the only goal on offer is a dungeon's bottom, the same for everyone. A want gives each origin its own first goal and makes "enough, or one more dive" a question from the first hour.
- [rule] **A want must never fight the player's own wants or become a chore.** The player wants to progress and to chase a build; a want that pulls against that, or that asks for something dull, is a defect. The rules that keep it so:
  - A want is an offer of an ending, never a duty. Ignoring it costs nothing: no penalty, no
    timer, no reminder beyond its line in the journal.
  - Its condition is over what a life gathers by diving at all (worth banked, depth reached,
    something from a bottom, a place found), never over how to play. No want names a skill, a
    style, a weapon, a kind of kill or a count of anything.
  - It lies on the way down. Nothing in it sends a character back over floors already walked, and
    nothing in it is met by repeating a safe action.
  - It is sized to come due about when a life has become something: around the middle of a full
    life. So it is met by a character the player already cares about, and the question it asks is
    the interesting one: stop here, with this, or go on.
  - Meeting it ends nothing by itself. The character may go on, and what they came for is then
    one more thing at risk.

### Skills

- [rule] Flat, overlapping tags, not a tree. An action's level is the weighted average of its skills, specific ones weighing more: general skills carry between tools, specific ones reward keeping to one.
- [rule] Each skill pays off in one place. Most raise a number; a few unlock information or an action at thresholds (Lore shows a creature's resistances).
- [rule] Domains, as they come online: martial, defence, magic, disciplines, lore, body, senses, care, handling, attunement, social, tongues, life skills. **Now:** 45 skills; no social skills or tongues; three of seven life skills.
- [rule] **Social**: Persuasion (whether a parley lands), Insight (telling a truce from a trap), Deceit (your own lies; a deed if found out), Haggling (the rate of a trade), Intimidation.
- [rule] **Tongues**: one per language, grown by novelty and lessons. Thresholds turn noise into speech, then parley, then hearing their lies.

### Growth

Three sources.

- [rule] **Use**, if it passes its domain's test: *stakes* (something at risk), *novelty* (first time with this kind of thing), *odds* (it could have failed) or *consumption* (it used up something finite). Worth decays with repetition against the same kind of thing.
- [rule] **Sparks**: a use with stakes also charges the character's one **spark meter**, more the more it faces against its own **rating** (the sum of the awake hostiles' ratings in view, over its own). When the meter fills, something is learned on the spot: a technique, style, proficiency, recipe or a lump of xp, named in data (the creature faced, then what the character wields or follows, then the domain's table in `data/sparks.ron`). The meter is deterministic luck: the leftover carries over and the next threshold is drawn from 80–120% of a base, so nobody is far luckier or unluckier than another (ADR 0045). A fresh build's first spark lands on floor 1–2 of the Caves (a bench target). Practice (`p`) is gone.
- [rule] **Tempering**: every harm credits what answers it. A damage type or a harmful effect names the skills it tempers; whoever suffers it trains them (more for a larger share of max health), through the same use rule, so it decays with repetition and charges the spark meter. Taking hits on purpose is allowed: HP is the price.
- [rule] **Lessons**: once per kind of thing, a large amount. Dissecting a corpse, taking a thing apart, studying a rune, watching an enemy use a style, reading a manual.
- [rule] **What an earlier life teaches quickens; it does not grant.** A lesson earned in this life (a dissection, a thing taken apart) gives its xp at once. A lesson from a predecessor (a memoir, a mentor, a tale) gives none: it marks the skill as taught up to the lesson's cap, and below that mark every use that passes its test is worth several times more. Why: a mentor who hands over levels at camp is a stronger start by another name, and the roadmap's rule is that a tenth life is not plainly easier than a first. Taught skills still have to be used, with stakes, in the dungeon; the heir reaches the interesting part of a build sooner and is no safer on the way. A character can hold a few teachings at once, so which to take is a choice.

### Discovery

- [rule] Requirements over skills and styles (`Brawling 20 + Berserking 20`) unlock, at a moment of inspiration during a use with stakes, a **proficiency** (passive, permanent), a **style** or a **recipe**. Proficiencies can also come from outside: a teacher, an item, a body change.
- [rule] The **journal** shows half-formed ideas once some requirements are met. **Now:** each idea carries a thought, the character's own words in quotes, that points at what is still missing without naming a skill or a number (`data/thoughts.ron`); a skill's rise is three quiet marks (its name and level rising from the visitor, a bright log line, "risen" on its row in the Skills tab), never a window. **Planned** (`notices`): an idea forming, and the first sign coming into view, open a notice over the map once no hostile is in view, a box with the thought (or the sign's look) that a key puts away.

### Styles

- [rule] One active style per domain (martial, magic, crafting). A hybrid fills every slot it spans. Switching costs an action.
- [rule] A style grows by use while followed; an action conforms when its skills include the style's.
- [rule] A fresh style does nothing, good or bad. **Principles** switch on at style levels and change how you act: a riposte after a dodge, hits that cost HP and add damage.
- [rule] Styles **invent** at milestones in their own domain: techniques, spells, recipes.
- [rule] **Advanced styles** need mastered ones (Brawling + Berserking inspire Savage Warfare) and must be reachable within one life. **Now:** four styles, none advanced; *Spear and shield* (Pierce, Spear, Shield) holds a place: from 1, behind a block shield and unmoved, each foe beside counts one fewer for being outnumbered; from 3 a blocked blow shoves its striker back; from 5 a foe stepping into its weapon's reach takes a free blow.

### Techniques, spells and abilities

- [rule] **Techniques** are special actions with body or blade, paid in turns, recharge and stamina; learned from a teacher or manual, or invented by a style.
- [rule] **Spells** say what they do (a payload and a shape; forms × elements × modifiers). The caster's **discipline** says what casting costs: mana, heat, reagents, HP.
- [rule] **Abilities** come from what the creature is. There is no scroll of an ability.
- [rule] All three share the effect half (payloads, shapes, the aim preview) and differ in source and payment.

## Crafting

- [rule] **Options, never upkeep.** Crafting makes things you could not otherwise have from what the dives gave you. Every build may ignore it; a build that does trades or sells its materials (see Finds), so no haul is worthless.
- [rule] **Materials have properties** (hard, light, flexible, conductive, cold, holy, rotten). Creatures, ruins and phases supply them. Few kinds, many properties.
- [rule] **Recipes** are mostly rules over properties ("a blade from anything hard, a grip from anything flexible"), and the product takes the properties of what went in. A few are authored and make one specific thing.
- [rule] [Claude] **A slot also names the stocks it takes** (rod, sheet, chunk, point): properties say what a material is like, its stock what it is, so a hide is never a shaft (docs/plans/stock.md).
- [rule] **Mostly at camp**, in its places. The basics are yours from the first life (a fire, a workbench, a cooking pot); settlers bring specialist places and their recipes. Only trivial or essential crafts are done in a dive.
- [rule] **Growth**: consumption and novelty; low skill can make a worse product. Batches are one keystroke. A rare material can inspire; a common one never does.
- [rule] **Recipes come from** discovery, crafting styles, taking a thing apart, teachers, faction secrets, a predecessor's notes.
- [rule] **Each life skill pays off in one place**: scavenging (what bodies and ruins yield), fletching (arrows), smithing (weapons, armour, repair), tinkering (devices, traps), alchemy (potions, oils, reagents), cooking (meals), scribing (scrolls, manuals, recalls).
- [rule] **Cooking**: a meal is composed like any recipe and lasts the dive ahead. It is a choice before a dive. A dish can be discovered and become a signature; feeding people is a deed.
- [rule] **Scribing**: a character can write manuals of their own techniques for whoever comes next. It costs what they would otherwise spend on themselves and needs real expertise.
- [rule] **Things carry their maker.** A masterwork survives the gap better; a renowned maker's work becomes a relic. Crafts carry tags for judgement: poisons and bone-craft make a reputation.
- [rule] **Now:** materials, property recipes (a property can carry a rider, a resistance or a focus's school, and a product is named by its first material), signature finds rolled from the same rules (`craft::make`), the workbench, taking things apart (writing taken apart for vellum), Scavenging, Fletching, Smithing. Not yet: the maker's mark, cooking, scribing, alchemy, tinkering, specialist places, a stash of materials.

## Camp

- [rule] **Camp starts as yours alone.** A fire, a workbench, a pot, a stash, and whatever earlier lives left in ruins. (For a lineage's first character, see "The first dive".) **Now:** a clearing under rock (`data/camp.ron`, laid with the vaults' legend): a workbench beside a pool, glades, rubble and boulders at the cliffs' foot, three ruin slots near the middle, the Castle's way down at the west end and the Caves' at the east.
- [rule] **Before a dive**, each in one action at most: which dungeon, the meal, the teller, a teaching.
- [rule] **Settlers come for reasons**, each a condition over the lineage. A handful of people, each with a role (teacher, trader, healer, storyteller), a reason and a few beliefs. They arrive from the first retirement on.
- [rule] **Places last; people change.** A settler founds a place (an inn, a shrine, a forge, a library) and it outlives them. After a short gap the same person, older; after a medium one a named successor; after a long one the place is abandoned or taken up by a newcomer.
- [rule] **Camp opinion is what its people think**, and beliefs drift with succession.
- [rule] **Tellers.** Tales need a teller, and the teller is a place. With none, an unwitnessed death is "vanished" and nothing is judged. An inn's rumour mill tells the worst reading, a storyteller a random one, a bard paid in advance the one you chose.
- [rule] **Trade** is with settlers and with those below who will deal, by barter or for coin. **Now:** at camp a carried thing with worth sells (inventory `c`): its worth goes into the camp's purse at once and the thing is gone. The purse is the lineage's, kept across lives; each homecoming is a cycle that closes its sales into income (the last three homecomings) and pays upkeep, none yet (`docs/plans/prosperity.md`).
- [rule] **What the inn gives.** **Now:** coming home heals in full and free, whatever the inn is. From the alehouse up the stash is locked: a gap takes from it what one a size shorter would, and the shortest takes nothing. The crossroads inn keeps one box for each character, three things at most, and no gap touches it (inventory `b`). Each thing left costs a fee drawn on what they have sold since coming home, never on the camp's purse; what they have not used lapses at the next dive. An inn that has fallen in standing gives what the lower tier gives; it takes nothing new for a box, and still hands one over. The numbers are data (`data/camp/households.ron`).
- [rule] **A woman keeps the inn.** She is the one-armed man's wife or kin, come looking for him. **Now:** she is there from a lineage's first homecoming, or from the next life's start if its first character never came home, and she stays across lives with the same temper. Everything the inn says is hers. She asks each new character after the man, and tells them of the last life as the inn heard it, if it ended below. Until she comes the inn says nothing and keeps no box. She is a figure, not a creature: she blocks her tile, takes no turns and cannot be fought (`keeper` in `data/camp.ron`, `telling::keeper`; `docs/plans/lineage-first.md`, slice 4).
- [rule] **The box answers to its tally** (inventory `t`), given at the first deposit and given up to have the box. A life that died below has it on its remains, always; one that died at camp leaves it in its ruin, if the gap leaves it; one that was abandoned walked off with it. Only the next life can claim the box. When that life ends too, what the unclaimed box is worth goes to the camp's purse. The innkeeper says all this in words, never a number, and while such a box waits she says so at each homecoming.
- [rule] **Once there is a village, a death ruins only the character's own things.**
- [rule] **Nothing changes at camp during a dive.** Camp grows by lives.

## Endings

- [rule] **Many endings.** Character endings close one life's story. A few world endings close the lineage's. One is the true ending.
- [rule] **The first ending is simple**: bring home what lies at any dungeon's bottom (the roadmap's recommendation). It must come within the first three lives.
- [rule] **The origin's want, met, is a character ending.**
- [rule] **The other kinds of character ending**: a bottom's thing brought home; a faction's highest standing; an advanced style mastered. Each is a condition, and the journal shows the ones in reach.
- [rule] **At an ending a character may retire or go on.** Retiring is never required and should be very attractive. Going on risks everything for a larger life.
- [rule] **A retirement is worth what the life was**: depth, discoveries, deeds. Retiring a short life gives little, so retiring early is never the best line.
- [rule] **World endings** run through factions and through what the lineage has understood.
- [rule] **The true ending is reached by understanding, not by force**: it is open to a lineage that has understood every phase, the Stillness last, and it is one character's dive. What is at the end explains nothing. One character can still do it all as the first of its line.
- [rule] **Now:** a life ends by dying or being abandoned.

## Legacy

- [rule] When a life ends a **record** is written: name, origin, where and how it ended, best skills, styles, techniques, recipes, notable items, deeds.
- [rule] The next character finds what is left, through channels that already exist: memoirs and technique books are lessons; the journal shows the requirements of styles found; recipe notes are recipes; what was kept at camp is items. What was carried into the dungeon is lost unless the character died at camp or retired.
- [rule] **The gap** is rolled when a character is made and decides how much survived. It is counted in lives and years, never turns. Its sizes run behind the scenes: a short gap is days to weeks, a medium one months to years, a long one decades up to millennia. The player is never told a number; characters keep no calendar, and the world reads as timeless, never as "ten thousand years and nothing changed". Ruins stack; only the last few are kept.
- [rule] **Few things are remembered, and they are ranked.** A life leaves at most a handful of remains, chosen by renown. The rest is a line in the Fallen list.
- [rule] **Revelations belong to the lineage**: lore, signs, understandings, the wheel. A new lineage starts from nothing.
- [rule] **The second life already differs.** From the first death on, the new character's arrival is told in two or three lines made from the record and the gap, and the last life's remains are placed where it ended. Judgement, settlers and tellers still wait for the first retirement. Why: the first ending is 5–8 hours in, and everything that makes this game unlike others waits behind it; the hook should be felt at the first death.
- [rule] **Now:** ruins, memoirs and journals at camp; where time has worn a journal away, a ruined page holds one passage (the first discovery) and crumbles once read, and a life with no discovery leaves neither. A death's account is told from the facts the life recorded (`telling`): the death panel and the Fallen list read one telling, in the character's own pronoun (chosen on the naming screen; an empty name takes one from `data/names.txt`). A ruin keeps an epitaph, told again each time you look at it, and a dive's arrival line in the log tells the floor's traces (what dwells there, what sleeps, what is new) in one line.
- [rule] **Remains are below, ruins at camp.** A life that ended on a floor leaves its remains there: the next character's first dive to reach that depth in that dungeon finds them, away from the stairs, holding what the gap left of its gear (the gap's `survives`, as for the ruins' stash) and told by the narrator from the record's facts. Stood on, they are taken (the gear, as found, into the pack), buried, or left; taking or burying ends them, leaving keeps them for the next dive there. Only the last life's remains are placed. A way-landing the last life held shows its spent hold there as a sign, and no start. Ruins are the camp's memory of every kept life, and stay at camp.
- [rule] **Burying is a small boon.** Burying the remains takes five turns, restores half the burier's greatest health, and the narrator tells one line of the life as it goes into the ground; the gear goes down with them. [Claude] boon, chosen in `lineage-first` slice 3: a heal answers the cost of reaching the depth without a lasting power, and pays only a character who arrives hurt, which is the choice between it and the gear.

### Judgement

- [rule] **Deeds** are facts with tags (blood magic, a rescue, a truce broken), recorded as they happen. The first with moral weight: breaking a truce, killing what was not threatening you, robbing a grave.
- [rule] **People judge deeds through beliefs**, so the same deed reads differently to different people. A deed big enough can outweigh a bias and reframe a life.
- [rule] **Two axes.** *Renown* is how widely a life is known (unknown, local, known, legend): it decides how much survives and for how long. *Repute* is what it is known as (hero, wicked, holy, scholar, wild, oathbreaker): it decides what kind of thing is left.

  | Repute | Leaves |
  | --- | --- |
  | unknown | whatever lasted, and no one to say whose |
  | known locally | a grave and an epitaph |
  | hero | a shrine, a relic that does not decay, a tale that teaches, perhaps a blessing |
  | wicked | haunted ruins, a revenant with the dead character's techniques, tainted gear, a dark journal |
  | holy | relics that heal or bless, a sacred site with a sign in it |
  | scholar | a library whose memoirs teach to a higher cap |

- [rule] **A name gathers what is said.** A person has one short given name. Deeds and retelling add to it: "Ivan" in life, "Ivan the killer" in death. The addition is hearsay, differs by teller, and can change again when the tale does.
- [rule] **Tales are told at camp.** Coming home lets you tell your side; dying mid-dive leaves how things looked. A dive risks being misremembered as well as dying.
- [rule] **Understandings.** A legacy can split a belief (people now tell sorcery from magic), and that changes how every later life is judged.
- [rule] **Judgement is legible.** Camp shows what is said of you and why; the legacy screen names who told the tale.
- [rule] **It acts on the living too.** Standing with a creed or a dungeon faction is what it believes you did, and decides who teaches you, who trades, who talks and who attacks.

### Mentors and heirs

- [rule] A retired character lives at camp as a **mentor**: a teacher whose teaching goes higher than any memoir's cap. Their legacy does not decay while they live.
- [rule] Mentors age by lives and decline visibly one life ahead. Dying of age gives the best legacy: full renown, nothing decayed. Two or three generations are alive at once.
- [rule] A retirement bounds the next two gaps, so the mentor is met at least twice.
- [rule] **Heirs.** A known life can leave an origin ("Squire of Ana"), and so can other lineage events. The world recognises a fixed number beyond the base ones; recognising a new one forgets one.

## Factions

- [rule] **Factions hold beliefs.** Each has beliefs, wants, relations with other factions, and members. Who fights whom is a lookup in those relations. **Now:** two sides.
- [rule] **Dungeon factions** live below: goblins, the restless dead, phase natives. Beasts are no faction: territorial, not hostile on principle.
- [rule] **Creeds** live above, carried by settlers: an order of the oath-sworn, a persecuted circle of hemomancers, scholars, wardens of the Stillness, traders.
- [rule] **Standing is perception, not a number.** There is no absolute good; "wicked" is wicked in someone's eyes.
- [rule] **Ways to belong differ**: joined (vows), affiliated (favour), born into (an origin), or adopted by how they see you, wanted or not. Their enemies then treat you as one of them.
- [rule] **Factions reach everything**: styles taught only to the favoured, discoveries that need standing, origins that start inside one, strength that shifts with the phase, world endings. Standing fades with the gap; legend does not.

### Situations

- [rule] The player's view is the reality bubble: a floor exists only while you are on it.
- [rule] A dungeon places **situations**: who is there, how arranged, in what state. A skirmish at a chokepoint, its aftermath, a camp with captives, a border.
- [rule] Participants are engaged with each other whatever the player sees. The whole scene wakes when the player first perceives any part of it. Leave, and you return to the aftermath it really produced. Fighting out of sight is heard.

### Talking

- [rule] **Parley is at a distance**, aimed like a throw, and is off with a faction once blood is drawn on that floor. A creature willing to talk may hail first: it halts and a short chooser opens (parley, pay, refuse).
- [rule] **Whether a creature talks is a condition**: only when losing, only the clever, only in its tongue, only if you carry something it knows. The restless dead never do.
- [rule] **Talk is not truth.** A truce can be a trap. Insight is how you tell.
- [rule] **Every outcome costs**: paying costs worth; a truce binds you for the floor and breaking it is a deed; a failed parley gives up the distance; sparing gives no finds. Talk gives information, passage or trade, trains the social skills, and can inspire.

## How the systems feed each other

The experiment of this game is a system as interconnected as possible. This table is the check.

| System | Reads | Is read by | Thin or missing |
| --- | --- | --- | --- |
| Fights | skills, styles, terrain, phase leans, intents | growth (stakes), deeds, rest | casting has no decisions of its own |
| Rest | fights, floor | dive decisions | nothing carries between floors |
| Finds | crafting rules, phase, depth | builds, trade, talking, legacy | **Now** a `Worth` on materials and relics; nothing spends it yet |
| Dives | dungeons, phase, landings | everything | **Now** no start at a landing; going home costs nothing |
| Phases | the wheel, lineage lore | fights, finds, crafting, factions, styles, discovery, attunement | reached by free choice; opposites read by nothing |
| Skills | every action | every number | none |
| Discovery | skills, styles, stakes, phase, standing | styles, recipes, journal, legacy | none |
| Styles | skills, phase | fights, invention, endings | few of them |
| Crafting | materials, phase, skills | finds, legacy, judgement (tags), camp | non-crafters had no use for materials |
| Camp | lineage, gap | every choice before a dive | empty for the first lives |
| Endings | conditions | retiring, renown | undefined beyond the first |
| Legacy | record, gap, judgement | lessons, remains, heirs, camp | **Now** lessons from earlier lives grant xp |
| Judgement | deeds, beliefs, tellers | remains, standing, settlers | nothing to judge until factions exist |
| Factions | beliefs, phase, standing | fights, talking, styles, origins, endings | not built |

## Content

- [rule] **Kinds**: dungeons, floors and generators, encounters, creatures, terrain, vaults, situations, phases, signs, finds, materials, properties, recipes, skills, styles, discoveries, techniques, spells, origins and wants, deeds, beliefs, factions, settlers and places, endings.
- [rule] All of it is RON blueprints composed from parts. One rule over many materials is preferred to a catalogue.
- [rule] **A new creature, phase or dungeon arrives whole**: with its question, its bench scenario, its intent, its motion, its sound, its lore and its name in the setting.
- [rule] **Counts** (now, and the floor for 1.0): dungeons 2, 4; creatures 21, 45; phases 5, 8; origins 4, 8; styles 3, 20 with 6 advanced; discoveries 7, 60; tools and signature finds 7, 80; vaults 12, 60; situations 0, 60; creeds 0, 5.
- [rule] Width follows depth: one dungeon made excellent before a third is added.

## Interface

- [rule] **Keyboard first.** The mouse only complements. The game looks like a terminal: glyphs, thin rules, one typeface.
- [rule] **One keystroke** for anything dull: auto-explore, rest, practice, a batch of crafting.
- [rule] **See it before you commit**: the aim preview, the warning before a telegraphed tile, how outnumbered a step leaves you, a phase's leans before you enter.
- [rule] **Numbers explain themselves**: inspecting a number lists its sources and its cap.
- [rule] **The log answers "why?"**: a key on a line expands its cause.
- [rule] **A death names its chain**, not only the last blow. **Now:** the death panel tells it as a person would, from recorded facts, with the numbers on one dim line under it.
- [rule] **Unknown is shown as unknown**: "?", "you can't tell".
- [rule] **Hints** are log lines shown once, when the thing they explain first happens. Never a window.
- **Each system's place**:

  | System | Where it is shown |
  | --- | --- |
  | Skills, attunement | Skills tab |
  | Styles and principles | Styles tab |
  | Discovery, signs, endings in reach | Journal |
  | Techniques, spells | Chooser, then the aim preview |
  | Lore | Look cursor |
  | Bonuses and caps | Inspecting a number |
  | Fights | Telegraphed tiles and intents on the map; outnumbered count; the why-key |
  | Rest budget, current phase | Status line |
  | Phases, the wheel as known | Camp, before a dive |
  | Crafting, worth | Recipe list; the stash |
  | Carried things | Inventory tab: sections, stacks, `new` first, each row's verbs |
  | Judgement, renown | Camp: what is said of you and why |
  | Beliefs, standing | Looking at a person |
  | Legacy | The arrival lines; "Since Ana's time…"; the Fallen list |
  | Death | Death panel |

- [rule] If a system's place cannot be made simple, the system is cut down until it can.

## Pacing

Counted in actions (about 1000 an hour; an auto-explore or practice run is one).

| Thing | Target |
| --- | --- |
| A normal fight; a dangerous one | 3–8 actions; 10–20 |
| A floor | 150–300 actions, 10–20 min |
| Rest budget | 1–1.5 full heals a floor |
| Way-landings | every 3 floors, ~45 min apart |
| A dungeon's bottom | 9–12 floors |
| First style principle | within 1–2 dives of following the style |
| First discovery | within the first life's first 2 dives |
| First sign | on the first dive |
| An advanced style | by the middle of a full life |
| A full life | 8–15 dives, 6–10 h |
| A typical early death | after 1–3 dives |
| First ending | within the first 3 lives |
| Mastery | one life masters one or two domains, never all |
| Mentors | useful for the next life, faded by the one after |

**Now:** the bench's floors run 6–110 keypresses a cleared floor (the Caves' naive builds 14–103, the Castle's 8–80), under the 150–300 target: the floor tuning (`docs/plans/longer-floors.md`) found no data-only setting that lifts them without lengthening the walk, so the shortfall goes to `fair-builds` and the owner's play. Early lives are far too lethal (a naive pit fighter reaches floor 3 in 25% of Caves runs, the duelist 10%, the hedge mage 0%), nobody reaches a bottom, and melee dominates.

## Look and sound

The direction; [[bible]] says what it must mean.

- [rule] **Glyphs, made beautiful.** The terminal look stays as chrome and constraint.
- [rule] **The phase is the palette.** Each phase recolours the whole world, so a shot names its phase without a caption. The Stillness is nearly without colour. **Now:** a phase carries a palette (`data/phases.ron`, ADR 0032), a grade `game` lays on every world cell; only the Stillness (Ash) has one, the other phases keep today's colours. The page, the title and the death screen are built to the ruled mock shots (`docs/look.md`).
- [rule] **Light is the actor.** Torches flicker, fire throws moving light, darkness is black. **Now:** fires shed embers that rise a tile or two and fade (`fixed-lights` slice 5); the held light is a soft pool in the dark that flickers in reach, strength and warmth on the window's clock; a chasm's edge catches it as a `░` rim. Every other light (a creature's torch, one on the floor, the first sign's blue flame) lights the ground in view round it, blocked by walls, in its own colour; none widens sight. Fire moves its light: each pool leans lopsided with its flame, one way at a time, by whole tiles at the rim (hard over in a gutter, upright in a flare), bulges in drifting tongues, and holds steady near the flame while its rim comes and goes (`fixed-lights` slice 2; the owner's ruling on the look is pending).
- [rule] **Light grants vision.** Light sources are seen; creatures can see your light, to an artificially limited degree that enriches play and never draws a swarm to the player; with no torch you spot a torch-bearer one-sidedly while you stand in the dark. **Now:** light sources are seen from up to 20 tiles in line, and a player in the dark sees a torch-bearer who does not see them (ADR 0041). Creatures reacting to a light they cannot make out (a glimpse) is built (`docs/plans/darkness.md`).
- [rule] **Nothing teleports.** Creatures slide; an attack leans in and the struck recoils; a heavy blow holds a frame. Length follows importance: a fifth of a second for a weak hit, up to a second and a half for the rare big one, and input never waits more than a second. **Now:** every step, blow, recoil and death plays on the window's clock (a held frame by weight, a death through blood, the player's over 1.5 s); F3 or `--still` turns motion off.
- [rule] **The ground is alive.** Water shimmers, grass bends where something hides, embers drift. **Now:** water swaps `~` and `≈` and breathes, grass leans where something steps on or off it, and dust hangs in the held light; hiding and embers wait for their rules.
- [rule] **The page is plain and careful.** Thin rules, one typeface, ornament from box characters, a title and a death screen given room.
- [rule] **Sound** is the phase's air first (wind, drip, fire), then one sound per kind of event, heard through walls where the log would say "you hear". Music last. **Now:** the phase's air (a room tone and far drips, `air` in `data/phases.ron`), one cue per kind of event timed to its motion, and a fight out of sight heard and said in the log; F4 mutes. Every sound is a synthesised stand-in from a recipe (`gui/assets/sounds.ron`), none recorded and none ruled on by the owner; a spell has no cue of its own, and live output through an audio device is not yet verified.

## Platforms

Desktop first. Phones (Android) later, not soon. The rendering seam makes it a frontend's job:
`game` and `front` build as they are, and eframe runs on Android. What it takes: data embedded in
the app, saves in the app's own storage, a touch layer onto the same `front` flows (tap a tile,
buttons for the action keys; keyboard-first stays the rule on desktop), and a portrait layout
with the map full screen and panels as overlays.

## Still Claude's

None in this document: the owner took up all seven on 2026-11-16 (casting and shooting as a
direction, unfinished). [[bible]] still has one: the Castle's wrong detail.

## Undecided

- [open] What the Stillness embodies: the third of the change trio, or part of the true ending.
- [open] Whether starting a dive at a way-landing stays as it is; the owner may revisit it.
- [open] Whether a character's carrying is limited, and by what, given no weight juggling.
- [open] What the opposites on the wheel do in rules, if anything.
- [open] Whether a death after one dive ages a mentor as much as a full life does.
- [open] How much a legacy is worth: the cap on a teaching, how much survives a long gap.
- [open] Which revelations persist across a lineage, and how fully.
- [open] Whether settlers can leave or turn when camp opinion sours.
- [open] What the world endings are.
- [open] How many teachings a character can hold.
- [open] What the worst reading of a tale gains anyone, so that the inn is ever the right teller.

## Relations

- relates_to [[bible]]
- relates_to [[roadmap]]
- relates_to [[research]]
- relates_to [[Glossary]]
