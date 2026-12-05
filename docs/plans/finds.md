---
permalink: roguelike/plans/finds
title: finds
type: plan
status: done
open_slices: 0
---

# Plan: finds — things found change the dive
Summary: What lies about is rolled from a find table by rarity; tools (a fire flask, caltrops, smoke, a knotted rope) are thrown or used once for a bad moment; signature finds (a staff, a charm, a barbed knife) are made by the crafting rules from materials of the place, so one recipe gives many; a cache vault offers three and keeps one; and looking at any find says what it does.
Read first: `docs/roadmap.md` (0.1, `finds`), `docs/gdd.md` (Pillars, Finds, Crafting, Health and rest, What earns a place), `docs/plans/crafting.md`, `docs/plans/vaults.md` (Decisions: rarity, things), `docs/research.md` (Design lessons, second pass), ADR 0004, ADR 0005, ADR 0013, ADR 0014, ADR 0037, `game/CLAUDE.md`, the `add-part`, `add-command` and `add-ui` skills.

## Goal

The owner's floors (44 floors, five characters, 2026-12-02) show the game flat after two or three
dives: 33 floors cost no HP, every dive banked at the first way-landing, and nothing found changed
how a dive played. Today a floor scatters five things picked evenly from 19 ordinary items, none
rare, none single-use.

After this plan a dive finds three kinds of thing, each changing a decision (GDD, What earns a
place):

- **Tools**, used once, for a bad moment: a fire flask thrown into a pack, caltrops laid behind
  you, smoke to break an archer's sight, a knotted rope to climb down a chasm away from a fight.
  Never plain healing: the rest budget is the game's one source of health.
- **Signature finds** that change how a build plays: a staff whose fire focus came from Ember
  slag, a knife whose rat-tooth edge makes its victims bleed, a charm of Rime shard that turns the
  cold. Each is a recipe's product made from materials of the place it was found, so the same
  recipe gives a different thing in every phase.
- **A cache**: a guarded room with three finds on it. Taking one, the others are lost. It is the
  dive's visible "which character am I" choice.

Everything found says, when looked at, what it does, in full; nothing is identified by use.

## Decisions

- [decision] **A find table** (`data/finds.ron`, `game/src/find.rs`) lists everything that can lie about, one entry each: exactly one of `blueprint` (a thing as it is) or `recipe` (a signature find, made when rolled), plus `rarity` and `weight` (the vaults' rollable fields), `dungeons`, `floors`, `phases` (as a vault's, all defaulting to any) and `tags` (free words a cache asks for: `blade`, `focus`, `charm`, `tool`…).
- [why] One table, because a floor's scatter, a cache and later a guardian's hoard (`bottoms`) all ask the same question, "what is found here", and the rarity roller already answers it for vaults.
- [decision] **A dungeon's unnamed scatter rolls the table** (`Scatter.blueprint: None`): each item is one `find::roll` over the entries that apply to this dungeon, floor and phase, on the spawn stream, through `rarity::roll`. `Blueprints::items()` stays as it is for legacy and the bench; an item the table does not list is never scattered at random. Named scatters (a phase's find, materials) are unchanged.
- [decision] **`find::roll(blueprints, here: &Here, least: Option<&str>, tags: &[String], rng)`**: `Here` is dungeon key, floor and phase; `least` drops every rarity commoner than it before the roll (the cache's "uncommon or better"); `tags` keeps entries with any of them (none: all). Checked at load (`find::check`): one of blueprint or recipe; it exists; the rarity is in `data/rarity.ron`; weight above 0; floors as a vault's; a blueprint entry is an `Item`, never a `Material` or `Keepsake`.
- [decision] **Tools never heal.** No part heals, and none is added; `find::check` refuses a table entry whose blueprint carries a part that restores health, so the rule holds when one is added.
- [why] A healing item undoes the rest budget (GDD, Health and rest): a floor is a budget only while nothing refills it.
- [decision] **A thrown tool breaks where it lands**: a new item part `Shatters`. When a `Throw` of an item with it ends (`Land`'s Do), the item is used up instead of resting, and its payload goes off at the tile it stopped on (the creature hit, or where it fell): the item's own `SpellDamage` + `Area` as a `Burst` (the rune's, `spell::detonate`), and its `Lays` (below). Thrown with `t`, aimed by `aim` like any throw, its preview showing the payload's footprint through `spell::footprint`, so the preview and the burst agree (ADR 0013, 0014). It trains Thrown, as any throw.
- [why] Thrown, not read: the throw key, aim, flight, range and the Thrown skill already exist, and "throw the flask into the pack" is what a player expects. A scroll stays a scroll.
- [decision] **`Lays(blueprint)`**: a payload part. Each tile of the burst's footprint that is open and holds no blocking thing gets one spawned thing of that blueprint (a caltrop patch, a puff of smoke), in footprint order, drawing nothing. Both caltrops and smoke are this one rule with different blueprints.
- [decision] **Caltrops are a hazard on a tile**: the laid `Caltrops` thing (Position, Appearance, no `Item`) carries a new part `Hazard { min, max, types, opens: bool }`. It hears `Done<Move>` at `Side::On` (the tile's things hear a move onto it, ADR 0037's lava hazard is the model in `testkit.rs`) and reacts with a `Strike` at the mover (`Reach::Place`, means `Spell`: no roll, its `Damage` typed by `types`), then, with `opens`, a reacted `ApplyEffect(OffBalance)`: an opening, made after the strike so the strike does not spend it. A forced move (`relocate` from a shove) is no `Move`, so a shove onto caltrops harms nothing. They stay for the floor. Every creature walks onto them alike; the player's auto-explore and travel route around a known hazard tile (`explore.rs` treats it as closed), and the step warning (`fights-2`'s) warns of one.
- [decision] **Smoke blocks sight, not walking**: the laid `Smoke` thing carries `Obscures` and `Lasts { start, duration }` (ADR 0006; its end is read, never ticked). `fov::update` treats a tile holding an active `Obscures` thing as opaque: nothing is seen through or into it, by the player or (through the same view, ADR 0007) by any creature; a missile still flies through. An expired smoke is despawned by a `Timer` whose applier re-checks `Lasts` and no-ops when stale. Lights still light it. `gui` draws an active smoke tile as a grey `▒` over what lies there.
- [why] Smoke is the tool for archers and shamans: the fights the owner's floors cost HP in are ranged, and breaking sight is an answer melee lacks.
- [decision] **The knotted rope climbs down a chasm**: an item with a new part `Descends`, used from the inventory (`u`, a new inventory action through `PlayerAction::Use { item }`, the `add-ui` skill). A new verb `ClimbDown { actor, item }` (cost `cost::CLIMB`): refused with `no_chasm` unless a `Tile::Chasm` is next to the actor, with `no_floor_below` on a dungeon's bottom; its Do uses the rope up and descends as the stairs do (`dive::descend`), arriving where stairs down arrive. It provokes as a shot does (`Verb::provokes`, `Provoked::Shot`: a step only provokes the foes it leaves, and no one is left by a chasm tile), so a foe beside you gets its free blow.
- [why] The rope escapes a fight, and the free blow is its price: an escape that costs nothing would be the answer to every fight.
- [decision] **Signature finds come from new gives**, so a property changes behaviour, not only a number. `Give` gains `Rider(effect)` (an `OnHit` entry on a `Weapon` product: its melee blows that deal damage apply that effect), `Resist(kind, n)` (adds to an `Armor` product's resistance to `kind`) and `School(school)` (sets a `Focus` product's school). As before, an edit to a part the product lacks does nothing. Properties gain them in data: `hot` gives `School(Pyromancy)` and `Resist(Fire, 2)` beside `Kind(Fire)`; `cold` gives `Resist(Cold, 2)` beside `Kind(Cold)`; new `barbed` gives `Rider(Bleeding)`; new `heavy` gives `Rider(OffBalance)` (numbers `[Claude] draft`).
- [decision] **New materials and recipes** (all `[Claude] draft`): `RatTooth` (hard, barbed; rats yield it), `Ironstone` (hard, heavy; the Caves scatter one, the Castle two), `Staff` (workbench, Smithing; `core`: anything hard, `haft`: anything flexible; makes `Staff`: a two-handed blunt `Weapon` with `Focus(school: Arcane)`), `Charm` (workbench, Smithing; `bead`: anything hard, `cord`: anything flexible; makes `Charm`: worn on the neck, `Armor` of nothing). Every recipe product's blueprint carries `Salvage` naming its recipe, so a signature find taken apart teaches how to make more (the `salvage` plan).
- [decision] **A product is named by its first slot's material**: a material blueprint gains a words part `Called("slag")`, and `craft::make` names its product "`{called} {name}`" ("slag staff", "rat-tooth knife") before quality's word ("fine slag staff"). Crafted things get the same name. A material with no `Called` adds nothing.
- [decision] **`craft::make(state, recipe, materials: &[BlueprintId], quality, carrier: Option<Entity>) -> Option<Entity>`** is pulled out of `craft`: spawn `makes`, set quality, name it, apply every property's gives. `craft` calls it after consuming its inputs, with the quality it rolled; a rolled find calls it with no carrier and `Quality::Plain`.
- [decision] **A signature find is rolled, then made**: for a `recipe` entry, each slot draws one material on the spawn stream from the **materials of here** that fit it, by blueprint id order: `Dungeon::materials(phase)` (every material its named scatters lay in this phase, plus every material its encounters in this phase yield), the dungeon's own data only. A slot nothing here fits fails the roll, which is rolled again once over the other entries, then gives up. The product lies where the scatter put it.
- [why] Materials of here, so the Embers' staff burns and the Rime's charm turns cold: the phase leans the finds, through data only (GDD, Phases), and one recipe gives as many finds as a dungeon has materials.
- [decision] **The cache is a vault** (`data/vaults/Cache.ron`, `Aside`, floors 2 and down, the Caves first, `[Claude] draft`): a dead-end room of three pedestals behind a sleeping guard. A vault thing gains `find: Some(FindRoll { least, tags })` in place of `blueprint`: rolled and made through `find::found` when the floor is populated (spawn stream; with a `least`, a band commoner than it is rolled as `least`, so a pedestal is never empty while the table has an entry for it), with `offered: true` it gets an `Offered(u32)` part, the number being the vault's place in `GameState.vaults`. Cache.ron asks for three different tags (a weapon, a focus or charm, a tool), so the three suit different characters.
- [decision] **Taking one forfeits the rest**: `command::pick_up` (`PickUp`'s Do) pushes a new verb `Forfeit { actor, item }` when what it stows is `Offered` (a carried item is inert and the item is no side of `PickUp`, so no part of it can hear `Done<PickUp>`); its Do takes `Offered` off the kept one, despawns every other `Offered` thing of that group that still lies on the floor (in `SpawnSeq` order), logs one line, a string in code like `ClimbDown`'s ("The others crumble to dust.", `[Claude] draft`) and pushes an `Fx::Vanish` at each. Throwing or kicking one is not taking it. Nothing is forfeited until one is carried.
- [decision] **Every find says what it does** in its look lines, built in `view::facts` for a carried item (smoke on a tile, with its turns left, is `lore::inspect`'s): `Shatters` with its burst (radius, damage and kinds) and what it `Lays`; `Hazard` (damage, and the opening); `Obscures` and how many turns `Lasts` has left; `Descends` ("climb down beside a chasm; a foe beside you strikes as you go"); every `OnHit` rider ("its blows make bleed"); `Resist`; a `Focus`'s school and bonuses; `Offered` ("one of three: take it and the others are lost"). A property test holds it: every entry of the find table, rolled and made, has a look line for each of its mechanical parts.
- [decision] **Saves**: `Shatters`, `Lays`, `Hazard`, `Obscures`, `Lasts`, `Descends`, `Offered` and `Called` go on `with_components!`'s lists; each slice that adds one bumps `SAVE_VERSION` (ADR 0008).
- [decision] **Words** (glossary): a **find** is anything lying about that the find table rolled; a **tool** a find used once (`Shatters` or `Descends`); a **signature find** a recipe's product rolled from the materials of here; a **cache** the vault that offers three. "Knotted rope" is the find; the **rope** stays the one-armed man's tile.

## Slices

Order: 1 first; 2 → 3 → 4; 5 any time; 6 → 7 after 1; 8 after 1 and 7; 9 last. Each slice ends
with `scripts/check.sh --changed` green, the plan marked done, a commit; slice 9 runs the whole
check and `cargo balance`.

### 1. The find table — done (development)

- `game/src/find.rs`: `FindDef { blueprint: Option<String>, recipe: Option<String>, rarity: Option<String>, weight: Option<u32>, dungeons: Vec<String>, floors: (u32, u32), phases: Vec<String>, tags: Vec<String> }` (serde defaults as `vault::Vault`'s), `FindRoll { least: Option<String>, tags: Vec<String> }`, `Here { dungeon: String, floor: u32, phase: String }`, `read(data)` (no file: an empty table), `check` (Decisions: "`find::roll`" and "Tools never heal"; errors as `BlueprintError::BadFind(String)`), `roll`. Loaded into `Blueprints::finds()` beside `vaults()`.
- A `recipe` entry is checked (the recipe exists) and skipped by `roll` until slice 7 makes it.
- `populate`'s unnamed scatter (`state.rs`, the `any` sum and `scatter_items(self.blueprints.items(), …)`) picks each item with `find::roll` instead of a uniform index; position first, then the roll, both on the spawn stream. Content with no `data/finds.ron` keeps today's uniform pick.
- `data/finds.ron`: one `blueprint` entry per item `Blueprints::items()` returns today, `common`, weight 1, so the floors hold the same kinds as before; header comment as `rarity.ron`'s.
- Tests (`find.rs`): a table with one entry per rarity and an rng that lands in each band rolls that entry; `least: "uncommon"` never rolls a common; `tags` keeps only tagged entries; an entry outside its floors, dungeon or phase never rolls; each load error (two of blueprint/recipe, unknown blueprint, a `Material`, bad rarity, weight 0); same seed, same floor items.

Done when: those tests pass, `scripts/check.sh --changed` is green; glossary **find** added.

### 2. Tools that break where they land — done (development)

- `Shatters` (item part, no fields): `Land`'s Do (`ranged.rs`), for a missile with `Shatters`, despawns it instead of resting it and pushes its payload at the landing tile: a `Burst` from its own `SpellDamage` + `Area`, caused by the `Land` (as `spell::detonate` builds one for a rune; share that builder rather than copying it), then its `Lays` (slice 3; read here as an `Option` already).
- `aim` for a throw of a `Shatters` item adds the payload's footprint (`spell::footprint`) at the tile the flight ends on, so the preview marks it.
- Content: `FireFlask` (`!`, orange; `Item`, `Throwable` range 5, 1–2 blunt, `Shatters`, `SpellDamage` 3–6 Fire, `Area(Burst(radius: 1), hits: All)`); finds.ron entry `uncommon`, tags `["tool"]`. Grass caught in it burns as a fire spell's does.
- `view::facts`: "Thrown, it breaks: fire 3–6 to all within 1" (words from the parts, never the blueprint name). `SAVE_VERSION` bump.
- Tests: a flask thrown at a creature damages it and its neighbours within the radius and is gone; one thrown at an empty tile bursts there; the aim preview's tiles equal the burst's; the thrower trains Thrown; a plain throw is unchanged.

Done when: those tests pass; `scripts/check.sh --changed` green; glossary **tool**.

### 3. Caltrops — done (development)

- `Lays(String)` (blueprint name, checked at load): after the burst, each open footprint tile with no `BlocksMovement` thing gets one spawned thing of that blueprint, in footprint order, no draws.
- `Hazard { min, max, types, opens }` and its handler on `Done<Move>` at `Side::On` (Decisions; model: the lava hazard test in `testkit.rs`), priority a named constant in `prio.rs`.
- `explore.rs`: a seen tile holding a `Hazard` is closed to auto-explore and travel. The step warning warns of a known hazard tile.
- Content: `Caltrops` (laid thing: `^`, iron grey, `Hazard(min: 1, max: 3, types: [Piercing], opens: true)`), `CaltropBag` (`Item`, `Throwable` range 3, 0–0, `Shatters`, `Area(Burst(radius: 1))`, `Lays("Caltrops")`, no `SpellDamage`); finds.ron `uncommon`, `["tool"]`. A `view::facts` line for the bag (its burst and the caltrops it lays); `lore::inspect` for a patch on a tile (like smoke). `SAVE_VERSION` bump.
- Tests: a bag lays caltrops on the nine open tiles and none on a wall or a boulder; a goblin that steps onto them is hurt and off balance; a goblin shoved onto them is not; auto-explore routes round a seen patch; save round-trip of a patch.

Done when: those tests pass; `scripts/check.sh --changed` green.

### 4. Smoke — done (design)

Design: it changes what `fov` sees, which every perception, light and the gui read.

- `Obscures` (part), `Lasts { start, duration }` (part, ADR 0006) and a `Timer` that despawns an expired `Lasts` thing (idempotent: re-check, no-op when stale).
- `fov::update`: a tile holding an active `Obscures` thing blocks sight as a wall does, and is itself seen (you see the smoke, not into it). AI sight reads the same view (ADR 0007), so nothing new in `ai.rs`; `ranged::flight` is unchanged (a missile flies through).
- `gui`: an active smoke tile draws `▒` in grey over the ground; `scripts/shots.sh` gets one shot of a smoke patch, `--update`d and committed.
- Content: `Smoke` (laid thing: `Obscures`, `Lasts(duration: 2000)`: `Lasts` is in ticks, ADR 0006, so 20 turns), `SmokePot` (`Item`, `Throwable` range 5, 0–0, `Shatters`, `Area(Burst(radius: 2))`, `Lays("Smoke")`); finds.ron `uncommon`, `["tool"]`; the pot's look line is `view::facts`, and `lore::inspect` of a smoke tile says how many turns are left. `SAVE_VERSION` bump.
- [Claude] draft: a creature standing in smoke stays seen (a smoke tile counts as seen, like a wall), and an archer inside smoke sees the player; `hidden_in_grass` and the AI sight check are unchanged. Smoke does not block light: light, explore and area keep plain `compute`.
- The aim preview marks the smoke's disc (`laid::covered`, the same tiles `laid::lay` fills) for a `Shatters` item that lays but has no blast.
- Tests: an archer with smoke between it and the player does not see the player and does not shoot; it sees again once the smoke lasts out; a smoke tile next to the player is seen but what is behind it is not; a missile thrown through smoke lands beyond it; same seed, same game with smoke.

Done when: those tests and `scripts/shots.sh --check` pass; `scripts/check.sh --changed` green.

Built as written. Smoke draws through `render_ground`'s things-on-open-ground layer (its `Appearance`), so no gui code changed; the `smoke` shot lays a patch with `game::testing::lay_smoke` (the frozen `fixtures/data/` has no `Smoke`).

### 5. The knotted rope — done (development)

- `Descends` (item part), `PlayerAction::Use { item: ItemRef }`, `ClimbDown { actor, item }` verb (`add-command`), `cost::CLIMB` (a step's cost), reasons `no_chasm` and `no_floor_below` in `data/reasons.ron`; `Verb::provokes` as a shot (`Provoked::Shot`: every foe in reach strikes; a step's only strikes from the foes it leaves, and a chasm tile leaves none). Built as `PlayerAction::Use(ItemRef)`.
- `front`: the inventory's `u` on an item with `Descends` (the `add-ui` skill: key, help screen, status hint); `gui` draws nothing new. README Controls gains `u`.
- Content: `KnottedRope` (`&`, hemp brown; `Item`, `Descends`); finds.ron `uncommon`, `["tool"]`; `view::facts` line (Decisions).
- Tests: beside a chasm, using the rope arrives on the next floor and the rope is gone; away from one, refused with `no_chasm`, no time spent; on the bottom, `no_floor_below`; a goblin beside the climber gets its free blow first, and a blow that kills interrupts the climb.

Done when: those tests pass; `scripts/check.sh --changed` green.

### 6. Properties that change play — done (development)

- `Give::{Rider(EffectName), Resist(DamageTypeId, i32), School(School)}` in `craft.rs`, each applied in `craft::apply` to the part named in Decisions (a `Rider` appends to the product's `OnHit`, inserting one if absent; the effect name is checked at load).
- `Called(String)` (material words part); `craft::make` pulled out of `craft` (Decisions), naming the product.
- Data: properties `barbed`, `heavy` and the new gives on `hot` and `cold`; materials `RatTooth`, `Ironstone` with `Called`, and `Called` on every existing material; `Rat` yields `RatTooth`; Caves and Castle scatter `Ironstone`; recipes `Staff` and `Charm`; blueprints `Staff`, `Charm`, each with `Salvage`.
- The item's look (`view::facts`, where slices 2 and 5 put theirs): an `OnHit` rider line, a `Focus`'s school and bonuses; a `Resist` shows on the existing armor line; the two properties' words are their `note`s in `data/properties.ron`.
- Tests: a knife made with a barbed edge makes its victim bleed on a damaging hit; a heavy one opens; a charm of a cold bead resists cold; a staff with a hot core is a pyromancy focus; a product is named by its first slot's material; `craft` and `make` give the same thing from the same materials (a property in `properties.rs` over generated recipes).

Done when: those tests pass; `scripts/check.sh --changed` green.

### 7. Signature finds — done (development)

- `Dungeon::materials(&self, phase, blueprints) -> Vec<BlueprintId>` (Decisions; sorted by id).
- `find::roll` now rolls `recipe` entries; `find::make(state, def, here, at) -> Option<Entity>` draws each slot's material on the spawn stream and calls `craft::make` with `Quality::Plain`, placing the product at `at`; a slot nothing fits rerolls once over the other entries.
- finds.ron: `Knife`, `Staff`, `Charm` as `recipe` entries, `rare`, tags `["blade"]`, `["focus"]`, `["charm"]` (`[Claude] draft`).
- Tests: a staff rolled in the Embers (a test dungeon whose scatter lays a hot material) is a pyromancy focus; a recipe nothing here fits rolls another entry or nothing; same seed, same find; the find taken apart teaches its recipe.

Done when: those tests pass; `scripts/check.sh --changed` green; glossary **signature find**.

### 8. The cache — done (development)

- `vault::Thing` gains `find: Option<FindRoll>` and `offered: bool` (checked: exactly one of `blueprint` or `find`); `populate` rolls a `find` thing with `find::found` (spawn stream).
- `Offered(u32)` part; `PickUp`'s Do pushes `Forfeit { actor, item }` for an offered item it stows (a verb, `add-command`; Decisions); `Fx::Vanish` (gui: the glyph fades in its colour over a short beat, `look.md`'s motion rules; one shot or strip).
- `data/vaults/Cache.ron` (Decisions), with three `find` things tagged `blade`, `focus`/`charm`, `tool`, least `uncommon`, and a sleeping guard by the way in.
- `view::facts` line for `Offered`. `SAVE_VERSION` bump.
- Tests: a cache floor holds three offered finds; picking one up leaves it carried and the other two gone, with the line; throwing one forfeits nothing; a second cache on the same floor is its own group; save round-trip between seeing and taking.

Done when: those tests pass; `scripts/check.sh --changed` green; glossary **cache**.

### 9. Every find says what it does, the bench and the docs — done (development)

- A property in `properties.rs`: every find-table entry, rolled and made on a generated floor, has a `view::facts` line for each of its mechanical parts (`Weapon`, `Armor`, `Focus`, `OnHit`, `Throwable`, `Shatters`, `Lays`, `Descends`, `Hazard` on what it lays); fill any gap it finds.
- The floor bot already picks up items; it uses no tool (Follow-ups). Run `cargo balance`, commit `bench/report.*`, say what moved.
- Docs: GDD Finds and Crafting `Now:` lines; GDD Counts (tools and signature finds); `docs/roadmap.md` 0.1 `finds` marked built; README Structure if a module was added.

Done when: the property passes; `scripts/check.sh` (whole) green; report committed.

## Out of scope

- The bot using tools or choosing in a cache: a `bot-bracket`/`fair-builds` follow-up.
- Valuables, worth and trade (the GDD's "Now: not built"); a guardian's hoard (`bottoms`).
- Tools that heal, ever. Wands and charges (`spells`' left-for-later).
- Castle caches (wait on `dungeon-identity`); fire spreading beyond grass (`terrain-reactions`).

## Connections

**Reads**
- crafting: `craft::make` builds a signature find from a recipe and materials; properties' `gives` decide what it does.
- vaults: the cache is a vault; a vault `Thing.find` rolls the find table in `populate`.
- dives: `Dungeon::materials(phase)` and the dungeon's scatter decide what a floor's finds are made of and how many there are.
- phases: a find-table entry's `phases`, and the materials of a phase, lean every find.
- spells: a shattering tool's payload is a `Burst` from `SpellDamage` + `Area` through `spell::footprint`.

**Read by**
- combat: a `Hazard` pushes `Damage` and an opening on a step; an `OnHit` rider from a property applies its effect on a damaging blow.
- ai: an `Obscures` tile blocks the view every creature perceives through (`fov::update`).
- spells: a `Focus` whose school a property set changes what a caster's casts cost and do.
- lore: `view::facts` states every carried find's parts; `lore::inspect` the smoke on a tile.
- crafting: a signature find taken apart (`Salvage`) teaches its recipe.

## Relations

- part_of [[Plans]]
- builds_on [[roadmap]]
- builds_on [[gdd]]
- builds_on [[crafting]]
- builds_on [[vaults]]
- builds_on [[research]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[0005-rng-streams]]
- builds_on [[0013-ranged-attacks]]
- builds_on [[0014-spells-and-disciplines]]
- builds_on [[0037-every-action-is-bracketed]]
- relates_to [[salvage]]
- relates_to [[fights-2]]
- relates_to [[bot-bracket]]
