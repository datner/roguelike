---
title: "System hierarchy: what is core, measured"
type: note
permalink: roguelike/briefs/system-hierarchy
---

# System hierarchy: what is core, measured

A work brief, not a plan and not a rule. It hands a measurement and an open design question to the Opus session that writes the plan after `game-split`. `docs/plans/game-split.md`, the ADRs and the owner win over it.

## Where it stands

The core is free (2026-12-22): `scripts/core.txt`'s 70 files (19135 lines) name nothing outside the set; `scripts/systems.py --core-max 0` exits 0.

Repo `roguelike`, branch `main`, at `236cafa3` (2026-12-22). `game-split` stopped at 13e (blocked: `Building` lacks what populate needs); `docs/plans/core-free.md` replaced 13e to 16 and is done (2026-12-22): `scripts/systems.py --core` is 0, so the kernel's edges below are closed and the core lift is next. The owner wants it redesigned rather than salvaged: every lettered sub-slice existed because a design blocker was missed, and the plan was revised twice. The split still pays in design, because it keeps exposing tangled logic, coupled systems and ownership problems. The open question is whether it can pay in build time.

Tools from this session:

- `scripts/systems.py [--history DAYS] [--system S]` prints which systems name which systems' types, every cycle with its edges, the layers, one system's edges, and a replay of past commits. Uses are resolved by rust-analyzer's SCIP index (cached in `target/systems.scip`, about 20 s to rebuild), so comments and same-named variants no longer count. The first measurement in this brief matched names as text and overcounted badly; the numbers below are the resolved ones. Its docstring says how it counts.
- `/tmp/lift`, a scratch worktree (not committed), compiles `game/src/base` as a `game-core` crate through `#[path]`, without moving a file. Recreate it from the steps under Compile probe.
- `docs/plans/game-crates.md` on branch `wip/game-crates-draft` (`afab73c1`, not on `main`, so it can't be dispatched) is a draft rewrite of game-split's tail around that probe. Its lift mechanics hold, but its order is wrong (Conclusions).

## Compile probe

A `game-core` crate whose `lib.rs` is `#[path = "../../game/src/base/mod.rs"] pub mod base; pub use base::*;`, plus four root re-exports (`Blueprints`, `Dir`, `FlightLook`, `Rgb`). `game` sits on it through `pub use game_core::base;`.

- Core lib: 0 errors. Base's non-test code is already self-contained.
- Core tests: 413 errors. `testkit` 159, functions through testkit globs 125, `Blueprints` path 18, `assembly` 10, `light`, `ai`, `lore`, `camera` 11, private `Move`/`Wait`/`Attack` imports 10, `GameState::{place, populate, occupied}` 8.
- `game` lib, after one ast-grep rule turns base's 730 `pub(crate)`/`pub(super)`/`pub(in …)` into `pub` and two macros gain `#[macro_export]`: 129 errors.
  - 84: the inherent `on`, `cost` and `ask` of the 28 verbs 13c moved, left private.
  - 42: `impl GameState` in `assembly/new.rs` and `populate.rs` with its callers (13e's block).
  - 3: rules types `route.rs` looks for in the wrong module.
  - No orphan trait impl anywhere. `orphans.tsv` was tracking a problem the compiler doesn't have.
- `game` tests: 580 errors. About 280 come from testkit's `impl Spawn`, about 45 from starts and populate, and the rest from `cfg(test)` items in base (`state::tests` in 32 files).

So the lift itself is close. Each of the text ratchets (`cut-edges`, `world-uses`, `orphans`) read empty or near empty while about 1,100 compile errors remained, and none of them measured the boundary the compiler enforces.

## What changes when core is edited

`scripts/systems.py --history 75`: 390 `feat`/`fix`/`balance`/`content` commits touched `game/` or `data/`.

- Data only: 17. Rules only: 127. Edits a type that is in `base` today: 246, nearly two thirds.
- Of the 246, by the most widely named edited type outside the closed lists: named by 8+ systems 69, by 3–7 91, by 0–2 75, closed lists only 11.
- Most edited: `Dungeon` 21 (named by 6), `Fx` 12 (11), `Strike` 12 (9), `Tile` 9 (30), `DamageCause` 9 (8), `Source` 8 (20).

With game-split's target (every system type a closed list names goes into `game-core`), two thirds of game changes rebuild everything, about what the monolith costs. The promise "the kernel changes 0 to 2 times a plan" is probably true of the kernel. It is false of the vocabulary that the same crate holds, and the vocabulary is what design changes. A later session's reassurance rested on the first and was read as the second.

Moving the closed lists, `GameState` and routing to the top crate (option A) is necessary but not enough: 160 of the 246 commits still edit a type that 3 or more systems name.

## Expected hierarchy

Written before measuring, from what a Qud-like is made of:

- **Kernel:** state, queue, bracket, time and energy, rngs, the grid, entities, spawning, holding, `Position`.
- **Base systems**, what every feature is built from:
  - space: tiles, walls, doors, ground, footprints;
  - body: health, damage, damage types, skills and stats;
  - words: grammar, who did what, the facts tellers narrate.
- **Primary:** combat, strike, ranged, ammo, opportunity, and magic (spell, technique, style). Built on the base systems; much depends on them. (Not "fight": the tier may hold more than fighting.)
- **Auxiliary:** camp, craft, legacy, discovery, vault, dungeon generation, AI, light, rest, sleep, lore, hints, tellers, the view.

## Measured hierarchy

Fan-in is how many other systems name a system's types (non-test code, top module as the system):

| system | fan-in | expected |
|---|---|---|
| kernel | 71 | kernel |
| grammar | 26 | core (words) |
| health | 23 | core (body) |
| damage_type | 20 | core (body) |
| skill | 19 | core (body) |
| fx | 14 | auxiliary |
| reason | 12 | core |
| combat, hint | 11 | middle, auxiliary |
| movement | 10 | core |
| strike | 9 | middle |
| technique, spell, view, skill_book | 7–8 | middle, auxiliary |
| telling | 6 | words core, tellers auxiliary |
| camp | 4 | auxiliary |

The text count had camp at 29, telling at 18 and technique at 16: almost all of it was comments and same-named types (camp's `Footprint` is a shell's lot, and spell and technique each have a private `Footprint` of their own).

Where it matches:

- Body, words and movement are core, as expected; camp, telling, legacy, dungeon and magic sit high.
- The layers already exist for most of the game. With the closed lists, state and routing on top, the layers read: L0 the leaf vocabulary (grammar, damage_type, skill, movement, reason, means, surface, fov, …), L1 tiles, dungeon, climb, ammo, …, L2 the body knot, L3 ranged, equipment, light, rest, discovery and the camp knot, L4 lore and the magic knot, L5 ai, aim, craft, resolve, style, up to vault and dive at L8.

Where it didn't (until `docs/plans/untangle.md`): three cycles, 13 systems. They are broken and `check.sh` holds `--cycles 0`. As of 2026-12-22 `scripts/systems.py` prints these layers (closed lists, state and routing on top; the knot is `fov`, 1 system):

- L0: area, attack, bottom, camera, damage_type, figure, fix, grammar, ledger, means, movement, origin, reason, save, skill, surface, fov
- L1: ammo, blow, climb, dungeon, explain, explore, fx, health, means_table, phase, reasons, sprint, thought, tiles, training
- L2: cache, camp, damage, hint, light, rooms, skill_book, time, verbs
- L3: craft, discovery, effect, equipment, rest, strike, technique, telling
- L4: combat, find, laid, legacy, lore, ranged, spark, spell, style
- L5: ai, aim, resolve, vault, view
- L6: dive, opportunity, sleep
- Magic is auxiliary: outside the kernel's loading code, only what decides or routes an action (ai, aim, opportunity, resolve, balance, assembly) names it.

## Kernel, measured per file

`scripts/systems.py --split-kernel` (2026-12-22) counts each kernel file in `base/` as a system of its own and puts nothing on top. The kernel is then no layer: 36 kernel files and 21 systems form one cycle of 57. Three kinds of file make it:

- **Machinery that names a system's type.** About 16 edges, each one enumerable:
  - `state`: `CampLayout` (camp), `ExploreItems` (explore), `Sight` (fov), `Fx` (fx), `Subject` (grammar), `Energy` (time), `DeathView` (view);
  - `resolve`: `Fx`, `SkillBook` (skill_book), `DeathView`;
  - `event`: `Sight`; `turn`: `Position` (assembly), `ReasonId` (reason); `action`: `Means`, `ReasonId`, `SkillId`; `time`: `Energy`; `zone`: `Amount` (dungeon).
- **Aggregates that name every system by design:** `command` (13 systems' verbs), `content` and `blueprints` (20+ systems' tables), `save`, and `verbs`. These are the closed lists; they sit above the systems wherever they live.
- **`entity.rs`, a grab bag:** 146 component types used outside it, most by 3 to 6 systems, plus the components of damage_type, health, skill, spark, technique, telling and ledger. It is the systems' vocabulary filed under the kernel, not kernel.

What the bracket requires (`action`, `turn`) is only leaves: `Means`, `ReasonId`, `SkillId` (L0, nothing out) and `Position`. So the bracket can be kernel if those leaves sit at or below it; nothing above requires it to be primary. The state's edges are fields that hold a system's data (`Fx`, `Sight`, `CampLayout`, `DeathView`, `ExploreItems`, `Energy`). Each is either a misfiled type that moves down or a field that leaves the kernel's state. Those 16 edges, not a taste in tiers, decide where the kernel ends.

Caveat: default mode counts only types defined in `base/`; `--all` counts every symbol and has not been run per kernel file.

## Tiers by what each system is, against what it names

`scripts/systems.py --all` (every symbol: functions, consts, variants, not only base's types) is what a crate cut sees. It finds 201 system edges the type count missed, and one cycle of 45 systems. The type count's L0–L6 hold for types only: the systems still call each other's functions both ways. `--types` prints the per-type table behind this section.

Each system's tier below comes from what it is in the game: what it needs to exist, and what needs it to exist. Each edge that points the other way is listed with the resolution it gets.

- **Kernel:** state, queue and bracket, clock, rngs, map, entity storage, spawning, content loading, holding (with `equipped`, `wielded`), `Position`, where the player is (`dive::Place`), geometry (`ranged::{distance, position, line}`, the shadowcast `fov::compute`), and the turn's outputs: `fx`, `grammar::Subject`, `hint::Trigger`, `reason`/`reasons`, `means`, `skill::SkillId`. The bracket needs only `Means`, `ReasonId`, `SkillId` and `Position`, all leaves, so it is kernel.
- **Base, body:** skill growth (`skill_book`), damage types and armor, health, damage, effects as timed state.
- **Base, space:** tiles, walls, the dungeon's description (`Dungeon`: floors by depth, materials, walls, read by 10 systems, none for generation), the world's phase (`Phase`, `current`), light, then sight on top of light (ADR 0041), flight (a projectile's path and `Trail`), `area` with its footprints.
- **Base, words:** grammar and the ledger's facts.
- **Primary:** what a creature can do, and what changes how it does it: blow, strike and combat (one system in two files today), ranged and ammo, opportunity, technique, spell, style.
- **Auxiliary:** whatever decides, reacts or keeps: ai, sleep, sprint, lore, discovery, spark, training, thought, craft, camp, legacy, telling, origin, fix, bottom, dive, vault, find, figure, rooms, rest, explore, hint's conditions. The frontend's readers (`view`, `aim`, `resolve`, `explain`) sit with the assembly.

**Skill.** Skill growth is core: body, damage and every action grow it, and it names no spell and no sight. It names four things above it, none of them needed:

- `blow::{Dice, Odds}`, through `skill_book::{melee, missile, cast, after_blow_resolve}`. These are strike's rules (how a blow grows skill) filed in skill_book; they move up to strike.
- `style::{following, thriving}` and `phase::attuning` scale growth: a question growth asks and style and phase answer (a Consider), not calls.
- `style::invent_resolve` and `discovery::inspire_resolve` react to growth: an event.

**Edges against the tiers, by resolution** (game-split's Boundaries order):

1. **Misfiled; moves to its tier:**
   - geometry in ranged (`distance`, `position`, `line`; named by ai, ammo, area, camp, combat, fx, lore, technique) goes to the kernel;
   - `ranged`'s `Trail` and `Flight` path (spell 15 uses, technique 12) go to flight;
   - `spell::footprint::Cover` and `base::spell::occupied` (technique, strike) go to area;
   - `view::total_armor` (lore, spell, aim) goes to body;
   - `ai::Fleeing` (opportunity, sleep) goes to body;
   - perception helpers outside sight (`ai::sight::in_view`, `explore::visible_hostile`, `sleep::seen_sleepers`, `laid::obscured`) go to sight;
   - `surface::Walls` (dungeon) goes to space;
   - `light`'s use of `camera` is drawing and goes to the assembly;
   - phase's dive rules (`on_dive`, its reads of `Dungeon` and `Place`) go up to auxiliary while `Phase` stays in space;
   - `CampLayout` is given to a game by type (`GameState.given`), no longer a state field (core-free, slice 5).
2. **Reaction to an action; becomes an event or handler the assembly routes:**
   - `telling::ledger::{blow, damage, arrive}_resolve` from strike, damage and dive;
   - `sleep::harmed` from effect, strike and technique;
   - `lore::first_cast_resolve` from spell;
   - `discovery::inspire_resolve` from craft and skill_book;
   - `style::invent_resolve` from skill_book and `style::unmet_followed` from equipment;
   - `rest::arrive` and `fov::update` from dive;
   - a shattering flask (`spell::shatter_resolve`, `blast_of` from ranged) pushes a command;
   - an effect's end (`spell::detonate_resolve`, `technique::{stagger, land}_resolve` from effect) is a handler of the effect's owner.
3. **A question with several answers; becomes a Consider:** growth's modifiers (above), and `phase::leaned` from damage.
4. **The turn loop calls systems; becomes hooks the assembly passes in (growth and equipping: built as `Hooks` on `Routing`, core-free slice 4):** `time` calls `ai::{decide, morale, notice, route}`, `sleep::stir`, `sprint::decide`, `effect::end_brace`, `technique::end_chain`, `fx::tell_heard` and `resolve::command`, as `ROUTING` already does for commands.

**Left open:** auxiliary systems reach each other: camp ↔ legacy (`Legacy::keep`, `CampLayout`), discovery ↔ thought, discovery to craft, technique and style, vault to find, find to craft, legacy and lore to telling. Camp, legacy and telling are one design (the lineage), so "never touches a sibling" may be the wrong goal for them; the next plans (camp-growth, prosperity, lineage-first) are exactly that group.

## Conclusions

- "game-core rarely changes" is the wrong goal. Body and space vocabulary change often while the game is designed, and rebuilding everything then is correct, because everything is built from them.
- The goal that can hold: **work on an auxiliary system never touches core or a sibling.** The roadmap's next plans (camp-growth, prosperity, lineage-first) are camp, legacy and telling work, one of the three knots.
- Cutting crates before the cycle is broken repeats game-split's failure. The hierarchy must exist in the code first, and the measure is structural, not predicted: `scripts/systems.py` prints a cycle of 0.
- The leaves can be lifted at any time, and they are the cheap first win once `game-core` exists.

## Open for the design session

1. Which hierarchy, explicitly: kernel → base systems (space, body, words) → primary → auxiliary. Not chosen by taste: a system's tier follows from what it requires and what requires it (Kernel, measured per file). Magic is auxiliary (measured above). Is dungeon generation base space or auxiliary? (Tiers decided in ADR 0046, amended 2026-12-23; this question stays open.)
2. Each edge inside the cycle gets one resolution, as game-split's Boundaries decision orders them:
   - a misfiled type moves down;
   - a read that crosses up becomes a command or event the assembly routes;
   - a function becomes one the assembly passes in.
   The three cycles are broken (untangle) and the core's edges are closed (core-free); apply the same resolutions to what remains in the auxiliary systems.
3. Option A's cost: systems stop taking `&GameState` and read through views, and the closed lists move to `game`. What does that do to `Reads`, `Resolve` and `Building` (ADR 0047)?
4. Decided in `docs/plans/core-lift.md` (2026-12-22), from a fresh probe at `aab4c641`: the probe, the visibility rule (protected fields excepted), the `testing` feature with a core `fixture.rs`, `Kit` in `game`, starts as free functions in `game::start`, and the lift before the system crates.
5. The `game-core` budget: the owner approved `core-lift`'s 25k for `game-core` and 70k for `game` (2026-12-22); slice 7 writes them to `units.tsv`.

## Relations

- relates_to [[game-split]]
- relates_to [[glossary]]
