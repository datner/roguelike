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

Where it doesn't: three cycles, 16 systems, 36 edges. `scripts/systems.py` prints them all with the types named.

- **Body and fight are one knot** (10 systems, about 5.9k lines): combat, damage, effect, fx, health, hint, phase, skill_book, strike, time. The edges that point up:
  - `time` → `Health`, `health` → `SkillBook`: kernel time and core health name higher systems.
  - `skill_book` and `strike` → combat's `Dice`, `Odds`, `BlowMods`: rolling vocabulary filed in combat.
  - `effect` → hint's `Trigger`, `hint` → `Fx`: hints sit inside the body.
  - `combat` names everything else in the knot, which is right for the system on top of it.
- **camp, legacy and telling are one knot**: camp → legacy's `Lineage`, `Record`; legacy → camp's `CampLayout`; legacy → 11 of telling's types; telling → legacy's `Record`.
- **spell, technique and view are one knot**: spell → technique's `RiderDef`, technique → view's `ItemRef`, view → spell's `CostLine`.
- Magic is auxiliary: outside the kernel's loading code, only what decides or routes an action (ai, aim, opportunity, resolve, balance, assembly) names it.

## Conclusions

- "game-core rarely changes" is the wrong goal. Body and space vocabulary change often while the game is designed, and rebuilding everything then is correct, because everything is built from them.
- The goal that can hold: **work on an auxiliary system never touches core or a sibling.** The roadmap's next plans (camp-growth, prosperity, lineage-first) are camp, legacy and telling work, one of the three knots.
- Cutting crates before the cycle is broken repeats game-split's failure. The hierarchy must exist in the code first, and the measure is structural, not predicted: `scripts/systems.py` prints a cycle of 0.
- The leaves can be lifted at any time, and they are the cheap first win once `game-core` exists.

## Open for the design session

1. Which hierarchy, explicitly: kernel → core systems (space, body, words) → fight → auxiliary. Magic is auxiliary (measured above). Is dungeon generation core space or auxiliary?
2. Each edge inside the cycle gets one resolution, as game-split's Boundaries decision orders them:
   - a misfiled type moves down;
   - a read that crosses up becomes a command or event the assembly routes;
   - a function becomes one the assembly passes in.
   Start with the three cycles above, 36 edges in all.
3. Option A's cost: systems stop taking `&GameState` and read through views, and the closed lists move to `game`. What does that do to `Reads`, `Resolve` and `Building` (ADR 0047)?
4. What to keep from `docs/plans/game-crates.md` (the probe, the visibility rule, the `testing` feature, `Kit`, Starting a game), and in what order relative to breaking the cycle.
5. The `game-core` budget is moot for now. The owner set the measure to 110k and will clamp it once the crate exists.

## Relations

- relates_to [[game-split]]
- relates_to [[glossary]]
