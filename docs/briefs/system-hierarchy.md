---
title: "System hierarchy: what is core, measured"
type: note
permalink: roguelike/briefs/system-hierarchy
---

# System hierarchy: what is core, measured

A work brief, not a plan and not a rule. It hands a measurement and an open design question to the Opus session that writes the plan after `game-split`. `docs/plans/game-split.md`, the ADRs and the owner win over it.

## Where it stands

Repo `roguelike`, branch `main`, at `236cafa3` (2026-12-22). `game-split` stopped at 13e (blocked: `Building` lacks what populate needs). The owner wants it redesigned rather than salvaged: every lettered sub-slice existed because a design blocker was missed, and the plan was revised twice. The split still pays in design, because it keeps exposing tangled logic, coupled systems and ownership problems. The open question is whether it can pay in build time.

Tools from this session:

- `scripts/systems.py [--history DAYS]` prints which systems name which systems' types, the largest cycle, the layers and a replay of past commits. Its docstring says how it counts.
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
- Of the 246, by the most widely named edited type outside the closed lists: named by 8+ systems 94, by 3–7 92, by 0–2 49, closed lists only 11.
- Most edited: `Dungeon` 21 (named by 6), `Fx` 12 (12), `Strike` 12 (14), `Tile` 9 (30), `DamageCause` 9 (8), `Tiles` 8 (12), `Source` 8 (22).

With game-split's target (every system type a closed list names goes into `game-core`), two thirds of game changes rebuild everything, about what the monolith costs. The promise "the kernel changes 0 to 2 times a plan" is probably true of the kernel. It is false of the vocabulary that the same crate holds, and the vocabulary is what design changes. A later session's reassurance rested on the first and was read as the second.

Moving the closed lists, `GameState` and routing to the top crate (option A) is necessary but not enough: 186 of the 246 commits still edit a type that 3 or more systems name.

## Expected hierarchy

Written before measuring, from what a Qud-like is made of:

- **Kernel:** state, queue, bracket, time and energy, rngs, the grid, entities, spawning, holding, `Position`.
- **Core systems**, what every feature is built from:
  - space: tiles, walls, doors, ground, footprints;
  - body: health, damage, damage types, skills and stats;
  - words: grammar, who did what, the facts tellers narrate.
- **Middle:** fight (combat, strike, ranged, ammo, opportunity) and magic (spell, technique, style). Built on the core systems; much depends on them.
- **Auxiliary:** camp, craft, legacy, discovery, vault, dungeon generation, AI, light, rest, sleep, lore, hints, tellers, the view.

## Measured hierarchy

Fan-in is how many other systems name a system's types (non-test code, top module as the system):

| system | fan-in | expected |
|---|---|---|
| kernel | 75 | kernel |
| camp | 29 | auxiliary |
| grammar | 26 | core (words) |
| health | 26 | core (body) |
| damage_type, skill | 21 | core (body) |
| telling | 18 (fan-out 14) | words core, tellers auxiliary |
| damage, movement | 17 | core |
| technique | 16 | middle |
| spell, fx | 15 | middle, auxiliary |
| strike | 14 | middle |

Where it matches:

- Body, words and movement are core, as expected.
- About 25 modules (about 9k lines) are true leaves that nothing names: aim, ammo, area, dive, light, lore, rest, sleep, sprint, training, figure, fix, laid, explore, opportunity, cache, climb, and nearly `ai` (fan-in 4). These could be crates today.

Where it doesn't, and why:

- **camp is the second most named system.** Space vocabulary lives in it: `Footprint`, `Door`, `Ground`, `Walls`, `Camp`. Damage, dungeon, spell, technique and view reach into camp for space.
- **telling is two things.** Core vocabulary (`Who`, `Key`, `Fact`, `Told`) and auxiliary tellers that read legacy, vault, dungeon, equipment and skill_book. legacy names 11 of telling's types, and telling names legacy's back.
- **Magic is not named like core; the count was wrong.** `systems.py` matches type names in comments and in same-named variants. The `Names` hits from `damage_type`, `legacy` and `means_table` are comments, and the `Burst` hits from `skill_book`, `area`, `laid` and `view` are the generic `Shape::Burst` variant. The only real readers of magic are what decides or routes an action (`ai`, `aim`, `opportunity`, `resolve`, `balance`, assembly), plus view's `CostLine` and the kernel's loading code.
- **Core names auxiliary (inversions):**
  - `time` → `Health`; `health` → `SkillBook`;
  - `damage_type` → ranged's `Fire`;
  - `dungeon` → `Fire`, `Health`, telling's `Pools`;
  - `phase` → `Camp`;
  - `fx` → `Strike`, `Spark`, `Told`;
  - `skill_book` → combat's `Dice`, `Odds`;
  - `surface` → camp's `Camp`, `Door`.
- **view and dungeon sit inside the cycle.** I expected both on top: view is presentation, and dungeon is generation.

With the closed lists, state and routing on top, one cycle remains: 29 systems and 26k non-test lines (camp, combat, craft, damage, damage_type, discovery, dungeon, effect, equipment, find, fx, health, hint, legacy, means_table, phase, ranged, skill, skill_book, spell, strike, style, surface, technique, telling, tiles, time, vault, view). Rehoming 13 types that are plainly misfiled (space types out of camp, `Who`/`Key`/`Told`, `Trigger`, `Names`, `Dice`/`Odds`, `BlowMods`, `Fire`) shrinks it only to 26. Grouped into seven candidate crates (body, fight, magic, world, camp, telling, mind), every group points at almost every other one, and body ↔ telling runs both ways. `scripts/systems.py` prints every edge inside the cycle with the type it names.

## Conclusions

- "game-core rarely changes" is the wrong goal. Body and space vocabulary change often while the game is designed, and rebuilding everything then is correct, because everything is built from them.
- The goal that can hold: **work on an auxiliary system never touches core or a sibling.** The roadmap's next plans (camp-growth, prosperity, lineage-first) are camp, legacy and telling work, which are among the most tangled today.
- Cutting crates before the cycle is broken repeats game-split's failure. The hierarchy must exist in the code first, and the measure is structural, not predicted: `scripts/systems.py` prints a cycle of 0.
- The leaves can be lifted at any time, and they are the cheap first win once `game-core` exists.

## Open for the design session

1. Which hierarchy, explicitly: kernel → core systems (space, body, words) → middle (fight, magic) → auxiliary. Is magic middle, or auxiliary over fight? Is dungeon generation core space or auxiliary?
2. Each edge inside the cycle gets one resolution, as game-split's Boundaries decision orders them:
   - a misfiled type moves down;
   - a read that crosses up becomes a command or event the assembly routes;
   - a function becomes one the assembly passes in.
   Start with the inversions listed above, and with camp, telling and technique, the three auxiliary systems named like core.
3. Option A's cost: systems stop taking `&GameState` and read through views, and the closed lists move to `game`. What does that do to `Reads`, `Resolve` and `Building` (ADR 0047)?
4. What to keep from `docs/plans/game-crates.md` (the probe, the visibility rule, the `testing` feature, `Kit`, Starting a game), and in what order relative to breaking the cycle.
5. The `game-core` budget is moot for now. The owner set the measure to 110k and will clamp it once the crate exists.

## Relations

- relates_to [[game-split]]
- relates_to [[glossary]]
