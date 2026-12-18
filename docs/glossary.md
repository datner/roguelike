---
title: Glossary
type: note
permalink: roguelike/glossary
---

# Glossary

One word per concept, used the same way in plans, agent briefs, agent reports, commits and code. A
word an agent meets in a plan should be the word it greps for in the code. The terms follow the
code's type names where one exists.

`Not:` words are banned in prose: `scripts/glossary.sh`, run by `scripts/check.sh`, rejects them
in the docs, the CLAUDE.md files, agents and skills. Text in backticks is exempt, so a cited type or
quote passes. Only words with no second meaning are banned; for words that have one, `Say:` tells
you which meaning keeps the bare word. Each entry is one `- [term] **word** — …` observation line, unwrapped.

## The world

- [term] **creature** — anything with a body that takes turns: the player, a hostile, a summon. Not: monster, mob, npc.
- [term] **hostile** — a creature on a side against the player's (`Hostile`). "enemy" and "foe" stay relative: an enemy *of* some creature.
- [term] **holder** — a creature that keeps its **ground**, the tiles within `Holds.radius` of its `Home`: it fights there and walks home once its foe is beyond (`dungeon-identity`).
- [term] **the dead** — the restless dead as a family of creatures (`Dead` blueprint): they do not sleep, break or yield (`dungeon-identity`). Not: undead.
- [term] **beast** — a creature that wandered in (`Beast` blueprint): no hands, holds ground or charges (`dungeon-identity`). Not: animal.
- [term] **in line** — a tile in the line-of-sight set (`Memory.los`), computed from the player out to `fov::FAR`: nothing opaque between. Being in line is needed to see, not enough (`darkness`).
- [term] **lit** — a tile some light source reaches (`Memory.lit`). A lit tile in line is seen from far off (`darkness`).
- [term] **eyes** — how far a creature sees (`Eyes`): `dark` (an unlit tile: its **dark sight**), `clear` (a lit creature made out), `far` (a light at all) (`darkness`).
- [term] **glimpse** — a light a creature sees but cannot make out the bearer of; its kind's `Glimpse` says whether it goes to look, keeps away or pays no heed (`darkness`).
- [term] **slit** — an arrow-slit tile (`Tile::Slit`): sight and missiles cross it, nothing walks it (`dungeon-identity`).
- [term] **side** — who fights whom (`Side`, ADR 0015). Not: team. Say: "side panel" in full for the gui's. A handler's side (`event::Side`: actor, on, both) is which end of an action it hears.
- [term] **walk** — explore and travel steps a stop, over a build's cleared floors (the bench's floor rows); a floor may grow richer, never longer to cross (`longer-floors`).
- [term] **tile** — a terrain kind on the map (`map::Tile`). A `Cell` is what the game draws, not terrain.
- [term] **ember** — a small warm point a light source sheds that rises a tile or two and fades; drawn by `gui` as a pure function of the source's `SpawnSeq` and the motion clock (`Layers.flames` says where the sources are), never state; not a game entity, never saved (`embers.rs`). A **flame** (`light::Flame`) is a light source in view, as `Layers` lists them for it.
- [term] **ground look** — the still glyph and shade a floor, wall or chasm tile draws at, from the map and a hash of its position (`game::surface`; the `terrain-look` plan). Say: not "texture"; the moving ground (water, grass, dust) is `gui`'s.
- [term] **fill glyph** — a box-drawing, block or Legacy Computing glyph, which the map stretches to cover its whole tile so neighbours join; every other glyph stays centred at its own width (`map_view::fills`; the `wall-fill` plan). Say: not "tile glyph".
- [term] **floor** — one generated map of a dungeon, visited during a dive. Say: "level" is for skills and attunement, never a floor; a floor's place in its dungeon is its "depth".
- [term] **dungeon** — a themed set of floors, one RON file (`dungeon::Dungeon`).
- [term] **bottom** — a dungeon's last floor (`Dungeon::is_bottom`). Its spawn entries carry `bottom: true` and place there only (the `bottoms` plan).
- [term] **guardian** — the one hostile creature a bottom holds for a phase: an `Encounter` with `bottom: true`, awake, a group of one. Say: not "boss".
- [term] **relic** — the one item a bottom holds for a phase: a `Scatter` with `bottom: true` naming a blueprint with the `Relic(phase)` part and `Keepsake`, so it lies nowhere else. Bringing it to camp is a **homecoming**. Say: not "loot" or "trophy".
- [term] **dive** — one trip from camp into a dungeon, floor after floor (`DiveRun` in the bench). Not: expedition.
- [term] **camp** — the map between dives (`camp::Camp`). Not: hub.
- [term] **phase** — the world's current lean on elements, skills and spawns (`phase::Phase`). Say: never for a part of a plan; that is a slice.
- [term] **palette** — what a phase does to the world's colours: how much colour things keep, the tone the rest leans to, the colour of the held light and of the dark (the `look` plan; until slice 2 only the mock shots have one). Say: "theme" is `gui's` fonts and chrome (`theme.rs`), never a palette.
- [term] **encounter** — a group of creatures placed together on a floor (`dungeon::Encounter`); its creatures are members.
- [term] **spot** — the kind of ground an encounter or fixture is placed on (`dungeon::Spot`).
- [term] **fixture** — a thing placed in the world that is not an item or a creature: a sconce, a campfire; it may light (`Light`) and may block walking (`BlocksMovement`). Dungeons place them from data (`dungeon::Fixture`, the `fixed-lights` plan).
- [term] **warren** — a cave floor of chambers joined by tunnels (`CaveParams.warren`: how many regions besides the largest are kept, each joined by a tunnel; `zone::keep_regions`; the `strata` plan); the goblin-worked middle of the Caves. Say: not "maze".
- [term] **barricade** — a line of rubble across a tunnel's mouth (`Dungeon.barricades`, `dive::barricade`): walked at double cost, so it slows and never blocks. A goblin group stands behind it (`Spot::Mouth`).
- [term] **figure** — a piece of the deep Caves laid out to a rule and framing something: a **hall** (a round chamber holding pillars, a pool or a beast) or an **approach** (a straight way to a hall or the stairs), drawn in the ordinary floor and wall and never remarked on (`figure::dig`; the `strata` plan). Say: not "room" or "structure".
- [term] **mirrored** — a deep Caves floor whose right half answers its left, nearly on floor 7 and exactly at the bottom, where its halls come in mirrored pairs and its rock draws even (`CaveParams.mirror`, `Walls::Even`; the `strata` plan): the deep's readable rule.
- [term] **curve** — a per-floor number in a dungeon's file given as points by floor, straight between them (`dungeon::Amount`; the `strata` plan).
- [term] **vault** — a handmade layout with its creatures and things, stamped into a rolled floor when its conditions hold (`vault::Vault`, `data/vaults/`; the `vaults` plan). Say: not "prefab"; not "room", which is the Castle generator's.
- [term] **rarity** — how often a rolled thing comes up: common, uncommon, rare (`data/rarity.ron`, `rarity::roll`; the `vaults` plan). A roll picks the rarity first at its fixed odds, then an entry within it by weight, so adding an entry never makes another rarity rarer. Say: never "tier", which is a slice's.
- [term] **rope** — the one-armed man's rope (`Tile::Rope`): laid only by his vault, climbed like stairs up to go home. Not the find "a rope down a chasm", which is the **knotted rope**.
- [term] **smoke** — a laid thing (`Obscures`, `Lasts`) a smoke pot lays on the ground it bursts over: `fov` sees the tile but not past it, until it lasts out (`laid.rs`). Walking and missiles pass.
- [term] **caltrops** — a laid thing (`Hazard`) a bag of caltrops lays on the ground it bursts over: whoever steps onto the tile is struck and left off balance; a shove onto it does nothing. They stay for the floor. Code calls the part `Hazard`; in prose say "caltrops" or "a laid hazard", since **hazard** alone is the bench's death share.
- [term] **find** — anything lying about that the find table rolled (`data/finds.ron`, `find::roll`; the `finds` plan). Its kinds: a **tool**, used once for a bad moment (it shatters where thrown, or climbs down a chasm), never healing; a **signature find**, a recipe's product made from the materials of the place it was found; and what a **cache** offers. Say: not "loot" or "drop".
- [term] **signature find** — a find that is a recipe's product, made when rolled (`find::make`) from materials drawn from the **materials of here** (`Dungeon::materials`: what the phase's named scatters lay and its encounters yield), so the Embers' staff burns and the Rime's charm turns cold. Named by its naming slot's material (its first unless the recipe says) ("slag staff"), `Plain`, taken apart it teaches its recipe. Say: not "crafted loot".
- [term] **cache** — the vault that offers three finds; taking one forfeits the others (`Offered`, `Forfeit`; the `finds` plan).
- [term] **zone** — the chunk of world the simulation pages in (`zone.rs`, ADR 0009). Say: "area" is a spell's shape (`area.rs`), "room" is the generator's.

## Content and rules

- [term] **blueprint** — a RON description of a kind of thing, resolved from its parents (`Blueprint`, ADR 0004). Not: prefab. `archetype` in code is hecs storage; in design talk it is the image a player plays toward (a knight), never a class or origin ([[knight-archetype]]).
- [term] **part** — a reusable property a blueprint names, stored as an ECS component (the `add-part` skill). Say: "body part" in full for `BodyPart`.
- [term] **flight look** — how a spell or missile looks while it flies, beside its `Appearance`: its halo (a light it carries), its wake (fading copies behind it, as its glyph or another), its shine (a flicker toward white) (`FlightLook`, a display part, on `Trail`). Each spell names its own; without one, a thing flies as its bare glyph.
- [term] **command** — a requested state change, queued and applied in order (`Command`, ADR 0002). A command with an actor is an action. **Bookkeeping** is not an action: either it has no actor (`UpdateFov`), or it changes only a creature's mind (`Notice`).
- [term] **action** — what anything does, a creature, an item, an effect or a hazard: its actor, verb, what it acts on, means, reach, skills, styles followed and cause (`Action`, `ActionId`, ADR 0037). `PlayerAction` is the player's request for one; the bench's is `Act`. A **reaction** is an action set off by another (a riposte); a **consequence** is one pushed as part of resolving another (a strike's damage). A **verb** is a kind of action (`impl Verb`).
- [term] **bracket** — how every action runs: **Consider** (a question parts may refuse or rewrite, asked as often as a preview likes; a refusal there is free), **Commit** (the actor resolves to act: its cost is charged and `Commit<V>`/`Commit<Any>` told to the actor, what it acts on and what is **near**; the answers resolve whole before the Attempt), **Attempt** (the last chance, for real: a dead participant interrupts, a part may refuse, the cost already spent), **Do** (the one mutation, no hooks), **Done** (a notification with its **exit**: did, refused, interrupted) (ADR 0037, 0038). **Near** (`Side::Near`) is a bystander's side: what stands within `action::NEAR` tiles of the actor or of what it acts on and is neither. A Do with a step worth hooking is split into actions, never given a hook. A **reason** is why an action was refused: a name from `data/reasons.ron` (`ReasonId`), with the holder that refused it (`Why`).
- [term] **weapon reach** — the tiles a weapon strikes across: 1 unless the weapon holds `Reaches(n)` (a spear's 2), read by `strike::weapon_reach`; a reaching blow needs a clear line, no creature or wall between. Not **Reach**, which is how an action finds its target.
- [term] **means** — what an action is: melee, missile, spell, psionic… (`MeansId`, `data/means.ron`, named by an item's `Delivers`); it says whether its strikes roll odds and what damage cause they leave, and parts scope by it. **Reach** is how an action finds what it acts on: contact, shaped (a weapon's shape catches it), flight, footprint, place, own (`Reach`, code).
- [term] **damage type** — how a blow or a spell harms: slashing, fire, psychic… (`DamageTypeId`, `data/damage.ron`; a blow carries a set, `DamageTypes`). Armor resists each by name, the kind it resists least decides (ADR 0012).
- [term] **event** — a fact fired at an entity after something happened, for its parts to handle (ADR 0010). A **question** is fired on a cloned RNG and its pushed commands are thrown away (a Consider, a preview); a **notification** is fired for real (a Done).
- [term] **tick** — the unit of game time (`time::Tick`); `GameState.now` is the current one. A **turn** is one creature acting. `GameState.turn` (`action::Turn`) holds the actions it causes, cleared when it has resolved.
- [term] **rng stream** — one seeded random sequence per subsystem (`Rngs`, ADR 0005). Say: "effects stream" in full for `Fx`; bare "stream" is neither.
- [term] **notice** — a framed box over the map, drawn as a scene's speech, that opens once the floor is calm when an idea forms or the first sign comes into view, and a key puts away (`front`'s `Mode::Notice`, the `notices` plan). Presentation only (ADR 0039). Say: not "popup" or "toast".
- [term] **odds** — a hit's chance with its named reasons (`aim::Chances`). "chance" is fine for the number alone.
- [term] **effect** — a timed change on a creature (`effect.rs`). Not: buff, debuff. Say: "status line" and "status effect" in full.
- [term] **item** — a thing in an inventory or on the ground (`Item`). Equipment is the items worn.
- [term] **rating** — how dangerous a creature is, computed from its blueprint and current health, never written (`rating.rs`, the `sparks` plan). What a creature **faces** is the sum of the awake hostiles' ratings in its view.
- [term] **spark** — something learned on the spot (a technique, a style, a proficiency, a lump of xp, named in data) when the **spark meter** fills; the meter is charged by uses with stakes, more the more a character faces against its own rating (`Spark`, the `sparks` plan). A **spark entry** is `(grant, requires)`, listed per domain in `data/sparks.ron` and on a `Sparks` part (`spark.rs`).
- [term] **tempering** — the skills a harm trains in whoever suffers it (`tempers` on a damage type, `Tempers` on an effect; the `sparks` plan).
- [term] **skill** — trained by use, with a level and xp (ADR 0017). A **proficiency** and an **ability** are their own types (`Proficiency`, `Ability`), not skills.
- [term] **salvage** — taking a carried item apart (`Command::Salvage`, from its `Salvage` part, the `salvage` plan): it is used up, the materials it `returns` come back every time, its recipe, if it has one, is learned the first time (writing has none: it gives vellum). "Take apart" is its word on screen. Say: **study** is a lesson, once per kind, and leaves the item whole.
- [term] **stock** — the shape a material comes in (`Stock`, `data/stocks.ron`: rod, sheet, chunk, point), which with its properties decides the slots it fits (the `stock` plan). Say: not "form" (a technique chain) or "shape" (a weapon's or spell's).
- [term] **working** — a recipe that makes a material into another stock of the same stuff (`RecipeDef.shapes`: flint knapped into points), its product the material's child blueprint in that stock, as many as its quality says (the `stock` plan). Say: not "crafting" alone; its verb is the method's ("knap").
- [term] **method** — how a working works a material ("knap"), named by the recipe and by the material's `Workable`, which says how hard it is; a material that does not name it cannot be worked so. Say: not "means" (what an action is).
- [term] **idea** — a discovery not yet made with at least half its requirements met, or a followed style's invention two levels off, shown under Ideas in the Styles tab (`discovery::IdeaView`). A **thought** is the character's own line pointing at an idea's first hidden requirement, never naming it (`data/thoughts.ron`, the `growth-felt` plan).
- [term] **style** — a set of tags granting combat leans (`Style`, ADR 0019). Not: stance. A style's **fit** is whether what is in hand meets it right now, judged on the use a bump would be: **met**, or **unmet** with a reason per missing need (`style::fit`, `Fit`, `Unmet`, the `self-explaining` plan); training follows the same predicate, so an unmet style does not grow.
- [term] **explanation** — what a skill, proficiency, style or principle does, in words, from `data/explanations.ron` (checked at load: one for each, no numbers in the text; the `self-explaining` plan). Say: a **note** (`Note`) is what looking at a thing reads; a **thought** is the character's own line about an idea.
- [term] **writing** — a lesson book (a manual, treatise, primer or scroll with `Lesson`/`Teaches`), a journal, a memoir or a ruined page: studied for what it holds, then taken apart for vellum (a ruined page **crumbles** when read, `Crumbles`; the `self-explaining` plan).
- [term] **technique** — a special action with body or blade, paid in turns, recharge and stamina (`Technique`, ADR 0024). Say: "move" is walking; "attack" is the verb.
- [term] **form** — techniques performed in order, one group of `Combo` steps (the tri-sword). A **chain** is one go at a form: open from its first step while each next action is its next step, ended by any other action or by its last step; then the form recharges (`Performed`, the `play-fixes` plan). Say: "run" is the bench's.
- [term] **frontier** — known open ground next to ground never seen, where auto-explore goes next (`explore.rs`). A **sliver** is a frontier cluster whose visit would show almost nothing (value under `SLIVER`); once the stairs are known, the first auto-explore pass on a floor leaves them, and exploring again searches them.
- [term] **spell** — a castable effect with a payload and a shape (`Spell`).
- [term] **weapon shape** — what a bump with a weapon does beyond one blow: through, arc or back (`Strikes`, docs/plans/turn-feel.md). Say: "shape" alone is a spell's or technique's area.
- [term] **opening** — a creature that is off balance (`OffBalance`, "off balance" in the look, a `!` over it) or winding up. An action **makes** one or **spends** one: an attack into an opening is sure and pays the larger of its `Spends` and `OffBalance.bonus_pct`, and the action ends the opening at the hit (a wind-up is open but is not spent). Openings never stack; making one again renews it.
- [term] **brace** — the technique `Brace` (reach 0, done to oneself) and the effect `Braced` it leaves: the next blow its bearer takes counts its armor twice (`combat::brace_doubles_armor`) and ends the brace; a blow armor soaks whole leaves its striker open; a shove (rider or `Strikes::Back`) leaves it where it stands (`technique::shove`). It ends at the bearer's next action if no blow came (`effect::end_brace`).
- [term] **block** — a shield turning a whole blow (`Block`, a chance out of 10 000, raised by the Shield skill), rolled after a hit lands; the blow deals nothing and leaves its striker open. Not a **deflection**, which turns a graze. A sure blow into an opening is never blocked.
- [term] **stagger** — a wind-up broken by an opening made on it (a trip, a headbutt, a shove, a shot, the arcane lance); the broken creature is left open. Plain damage does not stagger.
- [term] **quarry** — where a creature last perceived an enemy, which it hunts when it sees none (`Quarry`).
- [term] **flee** — a broken creature's remembered run (`Fleeing`, the `hostiles` plan): it begins when health falls below its morale and ends in calm, a last stand or a rally, never re-decided from what it sees each turn. A **fleer** is a creature fleeing. Say: a skirmisher keeping range is "backing off", not fleeing.
- [term] **opportunity** — the free blow a foe gets when a creature inside its melee reach steps out of it or shoots or casts a bolt there (`Opportunist`, the `opportunity` plan); the creature **provokes** it (`Verb::provokes`, `opportunity::Provoked`; the foes that strike are `opportunity::opportunists`, and each answers the mover's Commit with a `FreeBlow`). Forced movement never provokes; an off-balance foe gets none. A style answers it with a principle: **pinned** — held where it stands by a free blow that landed (`Does::Pins`, the `Held` effect): its step or shot is refused (`pinned`) and it is free again next turn; `Does::Opens` leaves the mover open, `Does::ShootsFree` exempts a shot, `Does::PointBlank` makes the free blow a shot (`opportunity::Answer`, named in the warning). **Skittish** — a hostile that provokes to get away (rats, goblin archers); others fight on.
- [term] **last stand** — a cornered fleer turning to fight, with the `LastStand` effect ("desperate" in the odds).
- [term] **rally** — a fleer reaching its kin: it raises the alarm and hands them its quarry (`Rallies`).
- [term] **steadied** — a creature whose flee has ended; it breaks again only lower (`Steadied`, `Morale.again_below`).
- [term] **draw** — a shooter holding a ranged shot ready (`Drawn`, the `ranged` plan): drawn and held, its next ranged shot is **aimed** (surer, harder, a full hit makes an opening); a step loses the draw. A ranged shot is **snap**, plain or aimed by its draw.
- [term] **cover** — a boulder on the tile beside a creature, on the line from a shooter: missiles at it are less sure (`ranged::in_cover`, the `ranged` plan). Not hiding: tall grass hides.
- [term] **hint** — a log line shown once, the first time the thing it explains happens (`data/hints.ron`: key, trigger, text; `hint::fire`). It says what the thing does and never names a key. A character's seen hints are kept in their `Record`, so a lineage's next character starts having seen them.
- [term] **the one-armed man** — the man leaving camp as a lineage's first character arrives (the GDD's The first dive): his leaving is a scene, `first_arrival` in `data/camp.ron`, whose text is logged in place of `arrival`, hearsay that is partly wrong on purpose. He is no entity and is never met again; what he left below is two vaults on the first dive. Say: never "the wanderer", which is an origin.
- [term] **scene** — an authored sequence of beats played over the map by a frontend (`camp::Scene`: a figure, where he stands, where he leaves to, beats); it changes no state. One exists, the one-armed man's leaving. Say: not "cutscene".
- [term] **beat** — one step of a scene (`camp::Beat`): `Narrate` (a caption), `Say` (the figure's words) or `Leave` (a caption while he walks out; exactly one, last).
- [term] **first dive** — a lineage's first character's dive before they first come home, fixed to `first_dive` in `data/camp.ron` (one phase, one dungeon) while `GameState.kept.first_dive_fixed` holds.
- [term] **telling** — a told text built from facts by a speaker: the account, an epitaph, later anything a person says (the `telling` plan; `telling::tell`, `telling::say` for speech). Say: system text (the log, hints, why-lines, labels) is fixed and is never a telling, but for a floor's arrival observation (`telling` slice 5b).
- [term] **trace** — what a kind of creature leaves that a visitor notices on reaching a floor (a smell, marks, prints, a sound), worded per **family** (a blueprint with a traces file, or its nearest ancestor with one) in `data/telling/traces/`. Say: a **sign** is the GDD's wrong detail (Signs and understanding), never a trace.
- [term] **fact** — one typed thing that happened, with its numbers and a weight for how much it mattered (`telling::Fact`: `Blow`, `Numbers`, `Spent`, `Cornered`, `BadLuck`…; a telling's are `telling::Facts`, a death's from `telling::facts::of_death`, on `DeathView.facts`). Wording never adds one.
- [term] **ledger** — the saved record of the current fight's last exchanges (odds, outcome, damage, distance), which the facts of a death are read from (`telling::Ledger`, a saved part on the player; its exchanges are `ledger::Exchange`, the state a fight began in `FightStart`). The **wear tally** (`ledger::Wear`) is the part that outlives a fight: fights and turns under a third since health was last full, and health and pools on arriving at the floor. Say: the **log** is what the player read; the ledger is what the game kept.
- [term] **angle** — the reading a speaker takes of a whole death or life (`ironic`, `slow-decline`, `robbed`…): conditions over several facts together, the facts it wants told and where, and the facts it tries to leave out, each for a reason (`data/telling/angles.ron`). Each has an **occasion** (`Death`, `Ruin`, `Arrival`), and is a candidate only for its own. Say: an angle pulls and pushes, the planner lays out; a **reading** is a fact that is a judgement over the whole fight (`Favoured`, `Worn`, `Stayed`).
- [term] **role** — the job a fact does in a telling: headline, cause, aside, turn, close. A **fragment** is the wording of one fact in one role.
- [term] **ornament** — a signature phrase of a voice ("for what that was worth"), allowed once a telling at low odds and barred for a while after use. A **tic** is a person's own ornament, on the same budget.
- [term] **speaker** — who tells: what they know (a filter over facts), their temper (which angles they lean to), their tics and their state. The **narrator** is the game's own voice: knows every fact, steady, no tics, never disfluent.
- [term] **intent** — the game's forecast of a hostile's next action, computed from what it would decide now and never stored (`ai::intent`). Say: a **telegraph** is a promised blow with its tiles fixed (`Telegraph`); an intent may change with the player's move.
- [term] **weight** — how hard a blow landed: `Light`, `Solid` or `Heavy` (`fx::Weight`, ADR 0033), a fact about the blow that `gui` shows and `sound` will hear. Say: a "weight" of an item or a fact (`telling`) is another word; here it is only the blow's.
- [term] **held frame** — the stop at a blow's contact (the `motion` plan): every motion on the map waits 0, 40 or 110 ms by the blow's weight, and the struck tile is in reverse video. It is the frontend's, never a wait in `game`.
- [term] **strip** — a shot of one motion: four or five frames at named times on the stopped clock, so a change to it is checked without running the window (`scripts/shots.sh`).
- [term] **ripple** — the pale ring a hit sends out from a creature with `Ripples` (the `ripple` plan): look only, no light. Not: shockwave.
- [term] **cue** — the one sound a kind of event has (`step`, `blow-heavy`, `death`; the `sound` plan), named for what happened, never for how it sounds. A **sounding** is one cue played once: its start, level, side and pitch. Say: a **voice** is a speaker's, never a sound's.
- [term] **gait** — the least time between two footfalls an auto turn plays (`GAIT`), so a fast run is heard as steps; a keyed turn plays every footfall.
- [term] **air** — the sound of a phase when nothing happens: a room tone and its own rare sounds (the Stillness's drip), named in the phase data beside its `weather`. No rule reads it.
- [term] **heard** — what happened out of sight and in earshot: `Fx::Heard`, one line in the log ("You hear fighting to the east.") and a far, dulled cue. Told, never shown on the map.
- [term] **stand-in** — a sound synthesised from a recipe in `gui/assets/sounds.ron`, in place until a recording replaces its row.
- [term] **discipline** — a way of paying for a spell: mana, heat, reagents, HP. Say: a **school** is a spell's family (`School`); a **domain** a skill's (`skill::Domain`).
- [term] **origin** — the background a character starts from (`Origin`, ADR 0025). "class" only to say there are none.
- [term] **legacy** — what a dead character leaves the next of the lineage (`legacy::Legacy`).
- [term] **worth** — what the camp can do with a find that it could not without the dungeons: feed, show or trade out (`prosperity`). Surface-common things have none.
- [term] **purse** — the camp's coin, mostly the inn's till: upkeep is paid from it and it carries over (`prosperity`). **income** is the last few homecomings' sales by tag; newcomers judge the camp by it.
- [term] **cycle** — what one homecoming runs at camp: sales, deliveries, upkeep, decline, at most one newcomer (`prosperity`). Not a length of time.
- [term] **site** — a staked lot with a list of slots, bought or found, that becomes a household's buildings when full (`prosperity`). Say: the **camp site** for the hand-drawn land the camp stands on (`camp-growth`).
- [term] **hold** — a consumable a character spends on a way-landing so that character may start any later dive there; one noun per dungeon; it dies with its character, and its sign stays on the landing (`lineage-first`). Not: the knotted rope, which climbs down.
- [term] **remains** — the last life's body, below where it ended, holding what the gap left of its gear; take, bury or leave (`lineage-first`). Say: **ruins** for what a life leaves at camp.
- [term] **household** — who settles at camp: a trade's workshop and house, or a cottage with no trade, with a back (garden, coop, pen); it takes one lot for all its buildings (`camp-growth`).
- [term] **lot** — a plot of camp land, a set of cells cut from the land between the roads, split finer only when a household comes; a ruin's lot is never merged back (`camp-growth`).
- [term] **lane** — a cut's alley: reserved access between lots, drawn only where a door's walk wears it (`camp-growth`). **wear** is how trodden a camp tile is; it rises with walking and fades each cycle and across a gap.
- [term] **piece** — a piece of furniture in a building: a rigid stamp of blueprint tiles, turned at random, with loose tiles gathered round it (chairs round a table) (`camp-growth`).
- [term] **furniture** — a blueprint with the `Furniture` part (blocks walking unless made walkable) and optionally `KeepsClear(n)`, the tiles round it no other furniture takes. A building's **legend** maps its local glyphs to furniture blueprints (`data/camp/buildings/`, `camp-growth`).
- [term] **base trade** / **service trade** — a building that turns what dives bring home into worth (smith, cook) / one that lives off the people already there (carpenter, healer) (`prosperity`).

## Building it

- [term] **edition** — a numbered state of the game that closes a loop and is given to players (0.0 … 1.0), in `docs/roadmap.md`. Say: never "phase" for it; a phase is the world's.
- [term] **gate** — what must be true for an edition to end: bench targets and a playtest answer, never a date.
- [term] **track** — work the roadmap runs across editions (feel, automation, reaching players, staying alive), one step per edition.
- [term] **plan** — a design doc in `docs/plans/`, built in slices.
- [term] **the reap** — a creature marked `Dead` and kept until the command queue drains, so a queued command reads a tombstone, never a dangling id (`entity-lifetime`). Say: "tombstone" for the `Dead` marker a reaped creature carries; never "despawn" for the reap, which is the despawn it waits for.
- [term] **slice** — one numbered unit of a plan, built and committed by one agent. Say: never "phase" or "step" for it; a step is one bullet of a slice.
- [term] **board task** — a slice's task on the owner's tsk board (`T12`), on its plan's thread, named by the slice's `Task:` line (the `tsk-plans` plan). Its **review checks** are tsk's `--check` items, never "the check", which is `check.sh`.
- [term] **ADR** — a numbered decision in `docs/decisions/`.
- [term] **check** — `scripts/check.sh`; "green" when it passes. Name any other check by its script.
- [term] **build** — a character the bench measures (`balance::Build`). Say: "compile" for cargo's.
- [term] **doll** — a target creature in a bench scenario. Say: `dummy` is the testkit's helper, not a doll.
- [term] **scenario** — where a build and its dolls stand (`balance::Scenario`).
- [term] **bench level** — how trained a build is in one measurement (`balance::Level`): `Start` as the build file and origin give it, or `At(L)`, every skill it has set to L. A build is a kit; its level is a coordinate of each row, never part of its name (rows read `"sabre @10"`).
- [term] **sweep** — the doll bench run at `At(1)` … `At(15)` for every build (`bench/levels.ron`); a build's **strength curve** is its damage per turn across the sweep, and the **frontier** is the best damage any build reaches for its XP to build (the `balance-stats` plan).
- [term] **indicator run** — plain `cargo balance` (~20 s): the committed headlines, run during development to see what moved; never a check. **report run** — `cargo balance --full` (~7 min): the sweep, 200-seed dives with their frozen twins, and the statistics, run only for a balance report (the `balance-stats` plan).
- [term] **checkpoint row** — one row of `bench/raw.json`: a dive at the end of one floor (cumulative XP, turns, HP lost, fights, how it ended). Raw rows are regenerated, never committed.
- [term] **frozen twin** — a dive replayed by the same build, level and seed without `Learner`, so its rising **pressure** (HP lost per fight as a share of max HP, on a floor) is the world's rise alone. **difficulty beta** — the slope of a learning build's log pressure on its twin's over the floors: 0 its growth matches the floors, below 0 it out-paces them, toward 1 the floors gain on it (the `balance-stats` plan).
- [term] **tier** (of the floor bot) — **naive** (the policy, resting, crafting: the floor), **careful** (naive plus `Chokepoint`) or **competent** (careful plus equip, close, flee and ammo tactics, calibrated against the owner's recorded floors); `Build.tier`, the `bot-bracket` plan. Numbers of different tiers are never compared as one. **owner measured** — survival and keypresses per floor from the owner's `floors.csv`.
- [term] **after N dives** — a build dressed with the XP per skill that N dives of its start build give, by arithmetic from measured per-floor XP, never by playing them (`Build.after`, the `bot-bracket` plan). Say: "level N" only for the doll sweep's skill-level axis.
- [term] **hazard** — of the runs entering a floor, the share that die on it. Say: "survival" for the share still alive at a depth.
- [term] **run** — one bench measurement (`balance::Run`). Say: "dive" for the trip, "run" a command only as a verb.
- [term] **bench report** — `bench/report.md`; **agent report** — what a spawned agent returns. Never bare "report" when both are in play.
- [term] **shot** — a gui screenshot from `scripts/shots.sh`, checked against its **reference** in `gui/tests/snapshots/`. Say: "ranged shot" for `aim::Shot`.
- [term] **account** — the death screen's text: the game telling the player how the character died, third person, from the chain's facts, naming no mechanic, with the numbers on one dim line under it (`docs/look.md`, The death screen). Say: an **epitaph** is what people in the world put on a grave, in their words, from what they know; the account knows everything and is never called an epitaph.
- [term] **life line** — the death screen's one sentence under the account about the life as a whole (how deep they got, what they were good at), a telling of occasion `Life` of the facts the account left untold (the `epitaph-fixes` plan).
- [term] **mock shot** — a PNG drawn by `scripts/mocks.sh` from a scene file in `docs/look/scenes/`, to rule on a look before it is built (`docs/look.md`). Say: a **shot** is the built game's, checked against a reference; a mock shot is never checked.
- [term] **front session** — `front::Session`; **agent session** — a Claude session. Bare "session" means the agent's.
- [term] **action kind** — what the floor bot chose on one turn of a fight, as the bench counts it: bump, shaped bump, a technique or spell by name, shot, step back, approach, wait. **won fight** — one that ended with no enemy in view, the build alive and a foe dead.
- [term] **word list** — `docs/words.md`: the lines a player reads that a plan changed, before and after, which the owner corrects in place.
- [term] **brief** — the prompt a spawned agent gets (global CLAUDE.md, Writing for agents).
- [term] **line class** — what a log line is about (`LineClass`: hurt, struck, missed, opening, status, death, growth, hint, plain), decided in `game` from the action that pushed it; the gui colours and bands by it (plan `log-colour`). Say: a **line kind** (`LineKind`) is what a push site says; the class is derived.
- [term] **pack row** — one line of the Inventory tab: equal carried items shown as one stack (`×N`), under its section (Gear, Ammunition, Reading, Tools, Materials, Other), tagged `new` when gained since the tab was last shown, with its verbs (`front::pack`, plan `pack`). Say: "item" for one carried thing; a stack exists only in the view, never in the world.
- [term] **rail**, **lasting thread** — retired: the log's old git-style gutter and the lane joining an effect's lines. The who glyph and source mark replaced them (plan `log-reading`).
- [term] **who glyph** — the first gutter cell of a log line: the glyph, in its colour, of the actor that started what the line reports, on every line (plan `log-reading`). **source mark** — the second cell: how it happened (`game::Source`: melee, ranged, spell, lasting, ground, speech, growth, hint), a quiet glyph chosen to be distinct, not recognised. **HP chip** — the `−N HP (a→b)` that ends a player turn's lines when its health moved.

## Relations

- relates_to [[Plans]]
- relates_to [[gdd]]
