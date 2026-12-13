---
title: Word list
type: note
permalink: roguelike/words
---

# Word list

The word list shows each line the setting plan changed, before and after, so the owner corrects words in one file and never hunts through source. Plan: `docs/plans/setting.md`.

To correct a word, edit its `After` cell; an agent then applies the difference to the source and the tests that pin it.

## Slice 2: names and the data's lines

| Where | Before | After |
| --- | --- | --- |
| `data/dungeons/Caves.ron` name | the caves | the Caves |
| `data/dungeons/Caves.ron` arrival | Goblins prowl these caves. | Stone and standing water. Goblins live here. (telling slice 5c: "Stone and standing water."; the floor's traces follow it in the log line) |
| `data/dungeons/Castle.ron` arrival | Cold halls open around you; goblins hold the castle. | Cold halls open around you. (telling slice 5c: the floor's traces follow it) |
| `data/dungeons/Castle.ron` name | the castle | the Castle |
| `data/phases.ron` Stillness name | the stillness | the Stillness |
| `data/phases.ron` Embers name | the embers | the Embers |
| `data/phases.ron` Rime name | the rime | the Rime |
| `data/phases.ron` Tempest name | the tempest | the Tempest |
| `data/phases.ron` Mire name | the mire | the Mire |
| `data/phases.ron` Stillness wait | You wait until the deep air settles. | You wait. The air below goes still. |
| `data/camp.ron` arrival | You are at camp. Two ways lead down: the caves to the east, the castle to the west. | You are at camp. Two ways lead down: the Caves to the east, the Castle to the west. |
| `data/origins.ron` Duelist summary | Trained with the rapier, the off hand kept free; fencing is already second nature. | Trained with the rapier, the off hand kept free. Already fences. |
| `data/origins.ron` Hedge mage summary | Self-taught in a little fire and a little of the arcane: three spells and a torch. | Taught themself a little fire and a little else. Three spells and a torch. |

Checked and kept: every blueprint `Name` and `Note` that reaches the Caves floor, `data/properties.ron` notes, `data/legacy.ron` gap names.

## Slice 3: the screens

| Where | Before | After |
| --- | --- | --- |
| Title screen title (`front/src/menu.rs`) | Roguelike | Those Who Came |
| Window title (`gui/src/main.rs`) | Roguelike | Those Who Came |
| Menu, a living character is in the way (`front/src/menu.rs`) | {name} still lives: continue them, or delete them to start anew. | {name} is still alive. Continue, or delete them to start again. |
| Menu, delete screen body (`front/src/menu.rs`) | Its save cannot be recovered. | This cannot be undone. |
| Menu, delete screen heading (`front/src/menu.rs`) | Delete {name}? | Delete {name}. |
| Log on continuing (`front/src/title.rs`) | Welcome back, {character}. | {character} goes on. |
| Death chain (`front/src/text.rs`) | : killed by the goblin's blow (5); outnumbered by 2; 3 rest left; The caves, floor 3 | Killed by the goblin's blow (5). Outnumbered by 2. 3 rest left. The Caves, floor 3. |
| Death chain, rest spent (`front/src/text.rs`) | 0 rest left | No rest left. |
| Death status line (`front/src/session.rs`) | You died on turn {n}{chain}. Press any key to return to the title. | You are dead. {chain} Any key: title. |
| Death window, last line (`front/src/session.rs`) | Their camp will stand in ruins for whoever comes next. | The camp will be ruins when the next one comes. |
| Throw chooser title (`gui/src/modes.rs`) | Throw what? | Throw |
| Cast chooser title | Cast what? | Cast |
| Technique chooser title | Perform what? | Perform |
| Phase chooser title | Wait for which phase? | Wait for |
| Recipe chooser title | Make what? | Make |

Checked and kept: the rest of the strings in `front/src` (menu, title, session, text, overlay, targeting, crafting) and `gui/src` (panels, modes, fx), key hints, and the errors for broken saves.

## Slice 4: the log (3 lines)

| Where | Before | After |
| --- | --- | --- |
| Alarm shout (`game/src/sleep.rs`) | The goblin shouts! | The goblin shouts. |
| Rune going off (`game/src/spell.rs`) | The rune bursts! | The rune bursts. |
| A discovery (`game/src/discovery.rs`) | Inspiration! You discover Footwork. | Inspiration. You discover Footwork. |

Read 172 lines (every `log.push` and `Subject::sentence` in `game/src`), kept 169, changed 3. Lines only a spell school, a native, the Castle or crafting at camp can produce were read for the exclamation mark and the folk name only.

## log-reading: harm and merged lines

| Where | Before | After |
| --- | --- | --- |
| A blow's harm (`game/src/damage.rs`) | The goblin takes 3 damage. | The goblin's knife cuts you for 3. (the weapon's name, then the damage type's verb from `data/damage.ron`; "blow" with nothing wielded) |
| A missile's or spell's harm | The goblin takes 3 damage. | Your shot pierces the goblin for 2. / Your spell hurts the goblin for 3. |
| A lasting effect's harm | You take 1 damage. | You bleed for 1. (the effect's `Verb`) |
| Harm with no source (a fall) | You take 3 damage. | unchanged |
| A stagger and the opening after it | The goblin brute staggers. It starts reeling. | The goblin brute staggers and starts reeling. (clauses of one subject join with "and") |
| Equal lines in a row | You wait. You wait. | You wait. ×2 |

## Play fixes

| Where | Before | After |
| --- | --- | --- |
| A sleeper first in view (`game/src/sleep.rs`, `note`) | — | The goblin is asleep. |
| The first auto-explore pass stops with only slivers left (`game/src/explore.rs`, `NOOKS`) | Nothing left to find here; > goes deeper. | Only nooks and crannies are left; explore again to search them. |

## Hostiles

Said only when the player can see the creature (`docs/plans/hostiles.md`).

| Where | Before | After |
| --- | --- | --- |
| A shaken creature breaks (`game/src/ai.rs`, `break_off`) | — | The goblin runs. |
| A fleer calms (`game/src/ai.rs`, `steady`) | — | The goblin steadies. |
| A cornered fleer turns (`game/src/ai.rs`, `stand`) | — | The goblin turns on you. / The goblin turns on the rat. |
| A fleeing creature with `Stumbles` loses its step (`game/src/command.rs`, `stumbles`) | — | The goblin stumbles. |
| A creature opens a door onto an awake enemy beside it that it did not perceive (`game/src/command.rs`, `open_door`) | — | The goblin is caught in the doorway. / You are caught in the doorway. |
| Its last stand begins and ends (`data/entities/LastStand.ron`, `Quiet`) | The goblin starts desperate. / The goblin stops desperate. | — (the turn on you says it; the odds preview still reads "desperate +20") |

## Ranged (`docs/plans/ranged.md`)

| Where | Before | After |
| --- | --- | --- |
| A hostile's intent while its archer's draw does not hold (`front/src/text.rs`, `words`) | — | draws on you |
| The wait key with a bow ready and a hostile in view (`game/src/ranged.rs`, `draw`) | — | You draw. / The goblin archer draws. |
| An aimed shot's odds reasons (`game/src/combat.rs`) | — | aimed +20 |
| Status line while the draw holds (`front/src/text.rs`) | — | Drawn, after Sprinting, before Turn |

## Intents: what a hostile will do next

Shown in the side panel's "In sight" box (`Name intent`, six rows, then "and n more") and as "Next: {intent}." in the Look box. `{target}` is "you" or "the goblin". A technique takes the log's own verb (its `Verb` part), so "shoves" and "shoots" read as the log does.

| Where | Before | After |
| --- | --- | --- |
| Intent, asleep | — | asleep |
| Intent, has not perceived or remembered an enemy | — | has not seen you |
| Intent, walking its round | — | on its round |
| Intent, heading for where it last saw an enemy | — | searching |
| Intent, closing in | — | closing |
| Intent, backing off, shaken | — | fleeing |
| Intent, running to its kin to rouse them | — | running for help |
| Intent, backing off to keep range | — | backing off |
| Intent, stepping into a closed door to open it | — | opens the door |
| Intent, a bump on an adjacent enemy | — | strikes {target} |
| Intent, a technique | — | {verb} {target}, e.g. shoves you, shoots you; without a verb, {Name}: {target} |
| Intent, a spell | — | casts {spell} at {target}, e.g. casts blood bolt at you |
| Intent, a telegraph is up | — | winding up its {technique}, e.g. winding up its heavy swing |
| Intent, nothing to do | — | waiting |
| Side panel box title | — | In sight |
| Side panel, past six hostiles | — | and {n} more |
| Look box line | — | Next: {intent}. |

## Look, slice 4: the page

The play screen, the title menu and the death screen as `docs/look.md` rules them (`docs/plans/look.md`). The death screen's text is the **account** (`docs/glossary.md`): third person and the name, never "you", its told part naming no mechanic. `{name}` is the character's, `{floor}` an ordinal word up to "ninth" and the number after, `{skill_at}` and `{skill_with}` the best skill's words from `data/telling/skills.ron` ("swinging a club", "a club"; never its raw name), `{n}` a count in words up to ten and digits after.

| Where | Before | After |
| --- | --- | --- |
| Status line, on a floor | The caves, floor 2 of 9 (the embers: fire)  Rest: 18  Turn: 40  Seed: 3 | The Caves, floor 2 of 9    Phase the embers, leaning fire    Rest 18    Turn 40 |
| Status line, at camp | Camp  Turn: 2  Seed: 3 | Camp    Turn 2 |
| Status line, outnumbered, sprinting | Outnumbered: 2 / Sprinting | Outnumbered 2 / Sprinting, each after Rest, before Turn |
| Status line, dead | You are dead. Killed by the goblin's blow (5). No rest left. Any key: title. | {name} is dead. Any key: title. |
| Title menu hint | ↑↓ select  Enter choose  Esc quit | ↑↓ Enter |
| In sight row | Goblin strikes you | goblin  strikes you |
| In sight, more than fit | and {n} more after six rows | and {n} more, in as many rows as the column has room for |
| Death screen, heading | {name} is dead. | {name} is dead. |
| Death screen, the origin | — | A wanderer. |
| Death screen, the told part | (the six rows above, see "telling: the account") | built from the death's facts, see "telling: the account" |
| Death screen, how far | The Caves, floor 3. | The **life line**: a telling of the `Life` occasion (angles `reach`, `known-for` in `angles.ron`), one sentence of the `Depth` and `Skill` the account left out, e.g. "Ana got as far as the third floor of the Caves." (`LifeView.life`); "for what that was worth" only when the narrator's ornament budget allows it |
| Death screen, how far, at camp | camp | No `Depth`, so only what the account left of `Skill`; with nothing left, no line (the camp wording is gone) |
| Death screen, the numbers (dim) | Killed by the goblin's blow (5). Outnumbered by 2. No rest left. | Blow 5. Outnumbered by 2. Rest 0. |
| Death screen, the camp | The camp will be ruins when the next one comes. | The camp will be ruins by the time anyone else comes. |
| Death screen, the hint | any key: title | Any key |
| Death screen, the life line | {name}, Pit fighter: killed by the goblin's blow in the caves, floor 3, turn 812. Best: Bow 8, Dodge 4. | (gone from this screen; the Fallen list keeps it) |

## growth-felt: thoughts

What an idea still lacks, in the character's words (`data/thoughts.ron`, `docs/plans/growth-felt.md`).
Shown in quotes under an idea in the Styles tab: the first unmet requirement's. Footwork's two are the
plan's sample; the rest are **[Claude]**.

| Idea | Missing | Thought |
| --- | --- | --- |
| Footwork | Dodge | "My feet are steady enough. I'm just still standing where the blows land." |
| Footwork | Poise | "I get out of the way often enough. I just never land where I meant to." |
| Fencing | Melee | "The grip and the point feel right. I just haven't fought up close enough." |
| Fencing | Pierce | "One hand on the hilt, the other free. My blows cut when they should go in." |
| Fencing | One-handed | "The point goes in well enough. I still want both hands on the hilt." |
| Fencing | Empty offhand | "One hand does the work. The other keeps holding something it doesn't need." |
| Brawling | Melee | "I can slip a blow and land one. I just haven't been in enough fights." |
| Brawling | Unarmed | "I know a fight, and I'm hard to catch. I still reach for something to hold." |
| Brawling | Dodge | "My fists land well enough. Theirs land on me just as often." |
| Bow dancing | Archery | "Up close, my hands and feet do well. It's the shooting that lags." |
| Bow dancing | Unarmed | "I shoot well enough. When one gets close I have nothing to hit it with." |
| the cleave | Melee | "The edge bites when it lands. I just haven't been in the thick of it enough." |
| the cleave | Slash | "I've stood in the press often enough. I keep stabbing when I should swing wide." |
| Ember-hardened | Toughness | "The heat doesn't surprise me any more. My body still gives too easily." |
| Ember-hardened | Embers attunement | "I can take a beating. I haven't spent long enough in the heat." |
| the broadhead | Fletching | "I know what a shot needs from the arrow. Mine aren't there yet." |
| the broadhead | Bow | "My arrows are good ones. I just don't shoot well enough to tell." |
| the lunge (Fencing) | more of the style | "There's a step and a thrust in this, done as one. I nearly have it." |
| the shove (Brawling) | more of the style | "Sometimes I don't want to hit them. I want them further away." |
| the push kick (Bow dancing) | more of the style | "My hands are full when they get close. My feet aren't." |
| the parting shot (Bow dancing) | more of the style | "I step back to shoot anyway. The two could be one movement." |

## Salvage: taking apart

Taking a carried thing apart (`docs/plans/salvage.md`). Lines marked in the log are said when the
player acts; the refusals cost no time.

| Where | Before | After |
| --- | --- | --- |
| Log, what it returned | (new) | You keep a sapling. / You keep a sapling and a flint. |
| Log, refused: not carried | (new) | You do not carry that. |
| Log, refused: nothing to take apart | (new) | You cannot take that apart. |
| Log, refused: nothing to keep, recipe known | (new) | It is scrap already. Apart, it would be smaller scrap. |
| Item facts | (new) | take apart: sapling, how to make shortbow |
| Inventory hint, a thing that can be taken apart | (new) | Enter equip  x take apart  d drop  Tab equipment  Esc close |
| Inventory hint, a lesson that can be taken apart | (new) | r study  x take apart  d drop  Tab equipment  Esc close |
| Context menu label | (new) | Take apart |
| README, Controls | (new) | `x` takes a thing apart, if it can be: the materials it is made of, and the first time, how to make it. |

## telling: the account

The death screen's told part and the Fallen list's life line, built from the death's recorded facts by `telling::tell` (`docs/plans/telling.md`, slice 3). They replace the fixed sentences for the killer, the crowd and rest (the six rows of the death screen table that said them). The words are `data/telling/`; `docs/telling/samples.md` shows them by angle.

| Where | Before | After |
| --- | --- | --- |
| Death screen, the told part | A goblin's blow ended it. There were three of them, and Ana had been tired for a while. | One to three sentences under an angle the death fits, for example: Ana had been tired since well before the third floor of the Caves. Tired is how two goblins happen. One of them landed the blow. |
| Death screen, a fall | The fall into the chasm ended it. | Bek fell into the chasm on the fourth floor of the Caves. |
| Death screen, a death by a hazard of one's own | (nothing) | Bek fell into the chasm. No creature killed him; he did it to himself. |
| Death screen, a record from before facts | A goblin's blow ended it. | One plain line: The goblin's blow did for Ana on the third floor of the caves. |
| Fallen list, a life's line | Ana, Wanderer: killed by the goblin's blow in the caves, floor 3, turn 9. Best: Bow 4. | Ana, Wanderer: The goblin's blow did for Ana. Turn 9. Best: Bow 4. (the first sentence of the same telling) |
| Fallen list, an abandoned life | Ana: abandoned in camp, turn 9. | (unchanged) |

## self-explaining: explanations

What each skill, proficiency, style and principle does, shown in the Skills and Styles tabs
(`docs/plans/self-explaining.md`). The source is `data/explanations.ron`: correct a line there or
here, and an agent applies the difference. Every line is **[Claude]**; the principles' are
`style::says`'s lines, moved to data unchanged.

| Where | Before | After |
| --- | --- | --- |
| Skill, Melee | — | Every melee blow uses it, armed or not, and each one at an enemy raises it. With the blow's other skills, its level makes blows land more often and hit harder. |
| Skill, Unarmed | — | A blow struck without a weapon uses it, and each one at an enemy raises it. With the blow's other skills, its level makes blows land more often and hit harder. |
| Skill, Pierce | — | Any blow or missile dealing piercing damage uses it, and each one at an enemy raises it. With the strike's other skills, its level makes strikes land more often and hit harder. |
| Skill, Slash | — | Any blow or missile dealing slashing damage uses it, and each one at an enemy raises it. With the strike's other skills, its level makes strikes land more often and hit harder. |
| Skill, Blunt | — | Any blow or missile dealing blunt damage uses it, and each one at an enemy raises it. With the strike's other skills, its level makes strikes land more often and hit harder. |
| Skill, Dagger | — | Blows and throws with a dagger use it, and each one at an enemy raises it. With the strike's other skills, its level makes strikes land more often and hit harder. |
| Skill, Sword | — | Blows with a sword use it, and each one at an enemy raises it. With the blow's other skills, its level makes blows land more often and hit harder. |
| Skill, One-handed | — | A blow with a weapon held in one hand uses it, and each one at an enemy raises it. With the blow's other skills, its level makes blows land more often and hit harder. |
| Skill, Empty offhand | — | A blow with a weapon while every other hand is empty uses it, and one at an enemy raises it. With the blow's other skills, its level makes blows land more often and hit harder. |
| Skill, Thrown | — | Every throw uses it, and each one at an enemy raises it. With the throw's other skills, its level makes throws land more often and hit harder. |
| Skill, Archery | — | Everything loosed from a launcher uses it, and each one at an enemy raises it. With its other skills, its level makes what is loosed land more often and hit harder. |
| Skill, Bow | — | Arrows loosed from a bow and blows struck with one use it; each one at an enemy raises it. With the strike's other skills, its level makes strikes land more often and hit harder. |
| Skill, Short bow | — | It marks a use made with a short bow in hand, for the techniques and styles that need one. |
| Skill, Fencing | — | Every use that counts and keeps to fencing, while it is followed, raises it. Its level switches on the style's principles and invents its techniques. |
| Skill, Brawling | — | Every use that counts and keeps to brawling, while it is followed, raises it. Its level switches on the style's principles and invents its techniques. |
| Skill, Bow dancing | — | Every use that counts and keeps to bow dancing, while it is followed, raises it. Its level switches on the style's principles and invents its techniques. |
| Skill, Dodge | — | Every blow or missile an enemy aims at you raises it. Each level makes blows and missiles aimed at you land less often. |
| Skill, Poise | — | Every blow or missile an enemy aims at you raises it, a perfect dodge most of all. Each level makes a perfect dodge more likely, a blow that meets nothing at all. |
| Skill, Deflection | — | Every blow or missile an enemy aims at you while you wear something that deflects raises it. Each level makes that thing turn them aside more often. |
| Skill, Toughness | — | Taking damage in a fight raises it, though a fall does not. Each level adds to your maximum health, and what it adds comes healed. |
| Skill, Recovery | — | Healing back wounds taken in a fight raises it. Each level makes healing come sooner and lets each floor's rest budget go further. |
| Skill, Magic | — | Every spell uses it, and each cast that catches an enemy raises it. With the spell's other skills, its level makes casts stronger and less likely to fizzle. |
| Skill, Pyromancy | — | Spells of fire use it, and each cast that catches an enemy raises it. With the spell's other skills, its level makes casts stronger and less likely to fizzle. |
| Skill, Arcane | — | Arcane spells use it, and each cast that catches an enemy raises it. With the spell's other skills, its level makes casts stronger and less likely to fizzle. |
| Skill, Hemomancy | — | Spells of blood use it, and each cast that catches an enemy raises it. With the spell's other skills, its level makes casts stronger and less likely to fizzle. |
| Skill, Bolt | — | A damaging spell with no area uses it, and each cast that catches an enemy raises it. With the spell's other skills, its level makes casts stronger and less likely to fizzle. |
| Skill, Burst | — | A spell that bursts over an area uses it, and each cast that catches an enemy raises it. With the spell's other skills, its level makes casts stronger and less likely to fizzle. |
| Skill, Cone | — | A spell that spreads in a cone uses it, and each cast that catches an enemy raises it. With the spell's other skills, its level makes casts stronger and less likely to fizzle. |
| Skill, Beam | — | A spell that runs out in a line uses it, and each cast that catches an enemy raises it. With the spell's other skills, its level makes casts stronger and less likely to fizzle. |
| Skill, Nova | — | A spell that bursts out all around the caster uses it, and each cast that catches an enemy raises it. With the spell's other skills, its level makes casts stronger and less likely to fizzle. |
| Skill, Chain | — | A spell that leaps from its target to others nearby uses it, and one that catches an enemy raises it. With the spell's other skills, its level makes casts stronger and less likely to fizzle. |
| Skill, Rune | — | A spell laid on the ground to burst later uses it. With the spell's other skills, its level makes such casts stronger and less likely to fizzle. |
| Skill, Summoning | — | A spell that calls a creature to fight beside the caster uses it. With the spell's other skills, its level makes such casts less likely to fizzle. |
| Skill, Channeling | — | Paying mana for a cast that catches an enemy raises it. Its level lowers what a spell costs in mana, never to nothing. |
| Skill, Bloodletting | — | Paying health for a cast that catches an enemy raises it. Its level lowers what a spell costs in health, never to nothing. |
| Skill, Scroll lore | — | Reading a scroll that catches an enemy raises it. Its level makes a scroll less likely to fizzle. |
| Skill, Beast lore | — | Seeing a kind of creature for the first time raises it. Its level shows more when looking at a creature: its health, then its armor. |
| Skill, Arcana | — | Casting a spell for the first time raises it. Its level shows which spells a creature knows when looked at, then how hard they hit. |
| Skill, Embers attunement | — | Every use that counts on a dive in the Embers raises it. Each level softens for you the hardships the Embers bring, never their element's strength. |
| Skill, Rime attunement | — | Every use that counts on a dive in the Rime raises it. Each level softens for you the hardships the Rime brings, never its element's strength. |
| Skill, Tempest attunement | — | Every use that counts on a dive in the Tempest raises it. Each level softens for you the hardships the Tempest brings, never its element's strength. |
| Skill, Mire attunement | — | Every use that counts on a dive in the Mire raises it. Each level softens for you the hardships the Mire brings, never its element's strength. |
| Skill, Scavenging | — | Seeing a dead creature leave something behind raises it. Each level makes every death more likely to leave something. |
| Skill, Fletching | — | Making arrows and bows raises it, a new material more than a known one. Its level against a recipe's difficulty sways whether the thing comes out crude, plain or fine. |
| Skill, Smithing | — | Making blades and armor raises it, a new material more than a known one. Its level against a recipe's difficulty sways whether the thing comes out crude, plain or fine. |
| Proficiency, Footwork | — | Perfect dodges come more often, so more blows and missiles meet nothing at all. |
| Proficiency, EmberHardened | — | Fire does less harm, an answer to the heat the Embers lean on you. |
| Style, Fencing | — | A duelist's art. Blows that keep to it train it, and in time it turns a foe's mistakes into openings and free blows. |
| Style, Brawling | — | Fighting with the body alone. Blows that keep to it train it, and in time it pins foes and punishes their misses. |
| Style, BowDancing | — | Close work with a bow in hand, the legs doing the rest. Uses that keep to it train it; in time arrows come back and close shots draw no free blow. |
| Principle, Riposte | — | after a perfect dodge, strike back once, free (from `style::says`) |
| Principle, SteadyClose | — | shooting with a foe alongside costs no accuracy (from `style::says`) |
| Principle, Gather | — | arrows on or next to your tile go back in the quiver (from `style::says`) |
| Principle, Pins | — | a free blow that lands holds them where they are (from `style::says`) |
| Principle, Opens | — | a free blow that lands leaves them open (from `style::says`) |
| Principle, ShootsFree | — | your shots give no free blow (from `style::says`) |
| Principle, PointBlank | — | your free blow is a shot, bow drawn (from `style::says`) |
| Hint, `style_unmet` | — | A style grows only from blows that keep to it, and what you hold now does not keep to yours. |

## notices: boxes

The words of a notice (`docs/plans/notices.md`): the box an idea or the first sign opens over the map once the floor is calm. The idea's thought is `data/thoughts.ron`'s, shown as the Styles tab shows it; the sign's title and note are the Look box's for its tile. All **[Claude]** until the owner reads them.

| Where | Before | After |
| --- | --- | --- |
| Idea box, title row (`gui`, notice of an idea) | — | An idea: Footwork |
| Idea box, body, the first unmet thought (`data/thoughts.ron`, Footwork, Dodge) | — | "My feet are steady enough. I'm just still standing where the blows land." |
| Idea box, body, no thought (`data/thoughts.ron`, nothing for it) | — | Poise 2 + 1 more |
| Sign box, title (`data/entities/BlueFlame.ron`, `Name`) | — | blue flame |
| Sign box, body (`data/entities/BlueFlame.ron`, `Note`) | — | A flame on bare stone, with nothing under it to burn. It is blue. It leans, though no air moves. |
| Prompt while the words type (`gui`, notice) | — | Any key: finish |
| Prompt once the words are all shown (`gui`, notice) | — | Any key: put away |

## Relations

- part_of [[Plans]]
- relates_to [[setting]]
- relates_to [[telling]]
