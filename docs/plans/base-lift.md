---
permalink: roguelike/plans/base-lift
title: base-lift
type: plan
status: done
open_slices: 0
---

# Plan: base-lift
Summary: A `game-base` crate (layer 1) holds the base systems (body, space, words) over `game-core`, lifted one cut at a time, each written from what the compiler reports.
Crate: game-base (layer 1)
Read first: `docs/decisions/0046-game-crates-and-layers.md` (the tier decisions, amended 2026-12-23), `docs/briefs/system-hierarchy.md` (Tiers by what each system is), `docs/plans/core-lift.md` (Decisions: Method, The crate's shape; slice 7, the lift), `game/CLAUDE.md`.

## Goal

ADR 0046 now has tiers: kernel (`game-core`), base, primary, auxiliary. The base systems are what every feature is built from, and they still sit in `game`. This plan moves them into one crate, `game-base`, so that primary and auxiliary systems have a real layer to sit on. It is meant to move fast: one cut that sets the pattern, then a probe that writes the rest.

## Decisions

- [decision] **One crate for the whole tier: `game-base`.** It is split into body, space and words only when a cluster has zero edges to its siblings and the split pays (over budget, or its tests slow enough that narrowing them matters).
- [why] Nearly every system above uses both body and space, so a split rebuilds no less above it, and within a tier a split forbids the siblings from calling each other.
- [decision] **Dungeon is base for now.** It is tangled with phase (each names the other) and with space; it can be lifted to auxiliary later, once its generation is separable from its description.
- [decision] **The first cut is phase and dungeon,** with any of health, grammar, skill and tiles still in `game` that come free. Measured 2026-12-23 (`scripts/systems.py --uses`): phase and dungeon name nothing above base and name each other, and space sits under body and words.
- [decision] **Tests that need `testkit` or `with_map` stay in `game` in this plan.** A module's tests move with it only if they compile against `game-base` and `game-core` alone; sorting tests into levels is a later plan.
- [why] A system crate can never depend on `game`, so those tests cannot move down without being rewritten, and the rewrite is its own work.
- [decision] **`game` keeps every path.** It re-exports each moved module where it was (`pub use game_base::phase;`), as `base/` did at the core lift, so nothing outside the moved files changes a `use`.
- [decision] **Method as in `core-lift`:** the probe is the spec, a builder meeting an error the slice doesn't name commits what compiles and blocks with the compiler's output, and the main session amends the same slice, never mints a lettered one.

## Slices

### 1. Lift phase and dungeon into `game-base` — done (development)

Needs: none
Task: T153

Scout: `scripts/probe.sh core` (how the core probe stages a cut), `scripts/systems.py --uses` (what phase and dungeon name), `rg -n 'game-core' Cargo.toml game/Cargo.toml scripts/units.tsv`, `fd '^(phase|dungeon)(\.rs)?$' game/src`

Writes: `game-base/` (`Cargo.toml`, `clippy.toml` like core's, `src/lib.rs`, `CLAUDE.md`), `Cargo.toml`, `game/Cargo.toml`, the moved files and their `mod`/`pub use` lines in `game`, `scripts/units.tsv`, `docs/MAP.md`, `docs/plans/base-lift.md`

- Create `game-base` depending on `game-core` only, with a `testing` feature that enables `game-core/testing`, like `game`'s. Add its `units.tsv` row: layer 1, deps `game-core`, budget 20000. Add `game-base` to `game`'s deps.
- `git mv` phase and dungeon (`game/src/phase.rs`, `game/src/dungeon.rs` and their `game/src/base/` halves) into `game-base/src/`. Replace each with a `pub use game_base::…` where the module was.
- Fix what the compiler names:
  - a use of something above base is fixed as ADR 0046's tier decision orders: a misfiled item moves down, a reaction becomes a command or event;
  - a method that is a rule on a core type becomes a free function.
  
  Any other kind of error: commit what compiles and block with it.
- Take along any of health, grammar, skill and tiles still in `game` whose move compiles with no other change; leave the rest.
- Tests: move each moved file's test module only if it compiles against `game-base` alone; otherwise keep it in `game` (a `#[cfg(test)]` module beside the re-export).

Done when: `cargo test -p game-base` and `cargo test -p game` pass; `scripts/check.sh --changed` is green (`units` sees layer 1); `## Measured` lists what moved and every edge fixed; committed.

### 2. Probe the rest of base; write its slices — done (design)

Needs: 1
Task: T154

Scout: `scripts/systems.py --uses`, slice 1's `## Measured`, `docs/briefs/system-hierarchy.md` (Edges against the tiers)

Writes: `docs/plans/base-lift.md`

- For each remaining base module (damage, area, fov with light, surface, health, the ledger's facts, effect), stage its move as slice 1 did and record the compiler's errors in `## Measured`.
- Write one slice per cut, in order of fewest fixes, each edge with its resolution. Effect goes last; its four up-edges (hint, sleep, spell, technique) are reactions, and their events are the owner's to approve before its slice is dispatched.

Done when: slices 3 on are written from the measured errors; `scripts/plans.sh --lint` passes; committed.

### 3. Lift health — done (mechanical)

Needs: 2
Task: T155

Scout: `## Measured` (health), slice 1's moves, `scripts/item.sh level train_resolve BASE_XP`

Writes: `game-base/src/health.rs`, `game-base/src/lib.rs`, `game/src/health.rs`, `docs/MAP.md`, `docs/plans/base-lift.md`

- `git mv game/src/health.rs game-base/src/health.rs`; add it to `game-base`'s `lib.rs` (`pub mod health;` and the `base` re-export). `game/src/health.rs` becomes `pub use game_base::health::*;` plus its test module (it needs `testkit`).
- Edge (path): `skill::{level, train_resolve, BASE_XP}` become `crate::skill_book::…`.
- `pub(crate)` becomes `pub` only for what `game` calls.

Done when: `cargo test -p game-base` and `cargo test -p game` pass; `scripts/check.sh --changed` is green; `## Measured` says what moved; committed.

### 4. Lift surface — done (mechanical)

Needs: 2
Task: T156

Scout: `## Measured` (surface), `scripts/item.sh of_place`

Writes: `game-base/src/surface.rs`, `game-base/src/lib.rs`, `game/src/surface.rs`, `docs/MAP.md`, `docs/plans/base-lift.md`

- Move `game/src/surface.rs` to `game-base/src/surface.rs` as slice 3 moved health; its tests use only `map` and move with it if they compile.
- Edge (misfiled, stays up): `of_place` reads camp's walls for where the player is; it stays in `game/src/surface.rs` beside the `pub use game_base::surface::*;`.

Done when: `cargo test -p game-base` and `cargo test -p game` pass; `scripts/check.sh --changed` is green; `## Measured` says what moved; committed.

### 5. Lift area; geometry to the kernel — done (development)

Needs: 2
Task: T157

Scout: `## Measured` (area), `scripts/item.sh distance position line compute scan`, `rust_lsp_references` on each

Writes: `game-core/src/base/{ranged,fov}.rs`, `game/src/{ranged,fov}.rs`, `game-base/src/area.rs`, `game-base/src/lib.rs`, `game/src/area.rs`, `docs/MAP.md`, `docs/plans/base-lift.md`

- Edge (misfiled, to the kernel): `ranged::{distance, position, line}` move to core's `base/ranged.rs`, and `fov::compute` with the shadowcast it calls (`scan` and its helpers) to core's `base/fov.rs`. `game`'s `ranged` and `fov` re-export them, so no caller changes a `use`.
- Move `game/src/area.rs` to `game-base/src/area.rs`; its tests need `assembly::tests::map` and stay in `game`.

Done when: `cargo test -p game-core`, `-p game-base` and `-p game` pass; `scripts/check.sh --changed` is green; `## Measured` says what moved; committed.

### 6. Lift the ledger's facts — done (development)

Needs: 2
Task: T158

Scout: `## Measured` (the ledger's facts), `scripts/item.sh budget stamina new_here of_arrival`, `rust_lsp_references` on `of_arrival`

Writes: `game-base/src/telling/{facts,ledger}.rs`, `game-base/src/lib.rs`, `game/src/base/telling/{facts,ledger,mod}.rs`, `game/src/base/{rest.rs,technique/ready.rs}`, `docs/MAP.md`, `docs/plans/base-lift.md`

- Move `facts.rs` and `ledger.rs` from `game/src/base/telling/` to `game-base`, reachable as `crate::base::telling::{facts, ledger}` in both crates (`game`'s `telling/mod.rs` re-exports them).
- Edge (misfiled, to body): `rest::budget` and `technique::stamina` move into `game-base` (beside health); `rest` and `technique` re-export them.
- Edge (misfiled, stays up): `new_here` and `of_arrival` read `Words`' traces to tell the floor just reached; they stay in `game`'s telling, and what they return stays the ledger's `Facts`.
- Tests stay in `game` unless they compile against `game-base` alone.

Done when: `cargo test -p game-base` and `cargo test -p game` pass; `scripts/check.sh --changed` is green; `## Measured` says what moved; committed.

### 7. Lift damage — done (development)

Needs: 3, 5, 6
Task: T159

Scout: `## Measured` (damage), `scripts/item.sh weigh strike_resolve`

Writes: `game-core/src/base/fx.rs`, `game/src/fx.rs`, `game-base/src/damage.rs`, `game-base/src/lib.rs`, `game/src/damage.rs`, `docs/MAP.md`, `docs/plans/base-lift.md`

- Edges `health::{take, hurt}` and `ledger::damage_resolve` are gone by slices 3 and 6.
- Edge (misfiled, to the kernel): `fx::weigh` and `fx::strike_resolve` move to core's `base/fx.rs` (`strike_resolve` calls the kernel `ranged::distance` from slice 5); `game`'s `fx` re-exports them.
- Edge (path): `opportunity::Provoked` becomes `crate::provoked::Provoked`.
- Move `game/src/damage.rs` to `game-base`; its tests stay in `game` unless they compile there.

Done when: `cargo test -p game-core`, `-p game-base` and `-p game` pass; `scripts/check.sh --changed` is green; `## Measured` says what moved; committed.

### 8. Lift fov with light — done (development)

Needs: 5
Task: T160

Scout: `## Measured` (fov with light), `scripts/map.sh --sigs game/src/light.rs`, `rust_lsp_references` on `render_layers`, `render_view`, `obscured`

Writes: `game-base/src/{fov,light}.rs`, `game-base/src/lib.rs`, `game/src/{fov,light,laid}.rs`, `docs/MAP.md`, `docs/plans/base-lift.md`

- Move `fov.rs` and `light.rs` together (they name each other).
- Edge (misfiled, to sight): `laid::obscured` moves into `game-base`'s `fov`; `laid` re-exports it.
- Edge (drawing, stays with the assembly): `render_layers`, `render_view`, `flames` and whatever else in `light` names `camera`, `Camera` or `state::{render_ground, creatures, mounted}` stay in `game/src/light.rs` beside the re-export. The light-as-data half (`Lit`, `sources`, `lit_tiles`, the pool, `Douse`) moves.
- Edge (path): `crate::action::rules_with_act!` becomes core's crate-root macro path.

Done when: `cargo test -p game-base` and `cargo test -p game` pass; `scripts/check.sh --changed` is green; `## Measured` says what moved; committed.

### 9. Lift effect — done (design)

Needs: 3, 7
Task: T161

Approved (owner, 2026-12-24): the four reactions are routed as below, with no behaviour change. The event form ADR 0046 orders (an effect's end heard by its own parts, pushing one generic area verb) changes order and causes, so it is its own plan, `area-sweep` (`docs/briefs/area-sweep.md`), which replaces the two hooks.

Scout: `## Measured` (effect), `docs/events.md` (Hooks), `docs/plans/core-free.md` slice 4 (the `Hooks` form), `scripts/item.sh unbalance_resolve expire_effect_resolve land_resolve detonate_resolve harmed fresh keep Hooks`

Writes: `game-base/src/effect.rs`, `game-base/src/lib.rs`, `game/src/effect.rs`, the reacting systems (`hint`, `sleep`, `technique`, `spell`), `docs/events.md`, `docs/MAP.md`, `docs/plans/base-lift.md`

- Edges (path): `blueprint::ResolvedBlueprint` (core's `blueprints`), `skill::{train_resolve, BASE_XP}` (`skill_book`), `technique::{winding_up, stagger_resolve}` (core's `technique::perform`), `rules_with_act!` ×4. `health::refresh` is gone by slice 3.
- Edges (reactions; routes approved 2026-12-24):
  - `sleep::harmed` moves down to `game-base` (misfiled, ADR 0046 step 1: it reads only `Dozing` and pushes `Wake`, both core). `game` re-exports it; its five callers keep their paths.
  - `hint::{fresh, keep}` and the hint table they read move down to `game-base` (misfiled: they read `blueprints` and `kept` only). `game` re-exports `hint`'s moved items.
  - `technique::land_resolve` and `spell::detonate_resolve` in `expire_effect_resolve` (and the test-only `expire_effect`) become two `Hooks` on `Routing`, core-free slice 4's form, named after the function with its exact signature: `land: fn(&mut Resolve<'_>, Entity, &Telegraph, Option<Cause>)` and `detonate: fn(&mut Resolve<'_>, Entity, (i32, i32), Blast)`, filled in `game/src/assembly/route.rs`. They are called at the same point, so the blow still lands inside `ExpireEffect`. Interim: `area-sweep` removes both.
  - No new command or event, and no rename (`Blast`, `Burst`, `Shape::Burst` wait for `area-sweep`).
- Move `game/src/effect.rs` to `game-base`; its tests need `testkit` and stay in `game`.

Done when: the two hooks are written in `docs/events.md` (Hooks); `cargo test -p game-base` and `cargo test -p game` pass; `scripts/check.sh --changed` is green; `## Measured` says what moved; committed.

## Measured

Slice 1:

- Moved: `phase` and `dungeon` (non-test halves, 554 and 961 lines) to `game-base/src/`. `game/src/base/{phase,dungeon}.rs` keep a `pub use game_base::…::*` and the test modules (they need `testkit`, `assembly::tests` and `start`, all in `game`).
- Edges fixed: none. Both compiled against `game-core` alone. Only visibility changed: `pub(crate)` became `pub` for what `game` calls (`install`, `palette`, `rule`, `current`, `leaned`, `turn`, `grown`, `attuning`, `on_dive`, `check`, `gather`, `candidates`, `check_floors_change`), and `Encounter::of` is behind `cfg(any(test, feature = "testing"))`.
- `health`, `grammar`, `skill`, `tiles` already live in `game-core`; nothing left to take along.
- `game-base` re-exports `game_core::*` and a `base` module, so moved files keep their `crate::` paths. It has no tests of its own yet.

Slice 2 (2026-12-23, at `e226b072`): each cut staged in a scratch worktree as slice 1 did: the non-test half copied to `game-base/src/`, `pub(crate)` made `pub`, `crate::base::<m>::` (the module's core half) read as `game_core::base::<m>::`, `cargo check -p game-base`. Errors by cut, each with what it is:

- **health** (3): `skill::{level, train_resolve, BASE_XP}`. Path only: they are in core's `skill_book`; `game`'s `skill` is a shim merging `skill` and `skill_book`, `game-base`'s `crate::skill` is core's `skill` alone.
- **surface** (1): `crate::camp::camp` in `of_place` (camp's walls when the player is in camp). A reader of where the player is, auxiliary: `of_place` stays in `game`.
- **area** (2): `ranged::line` and `fov::compute`. Both kernel geometry still in `game` (the brief's Edges, 1).
- **the ledger's facts** (`telling/{facts, ledger}.rs`, 4): `base::rest` (`rest::budget`), `base::technique::stamina`, `base::telling::telling` twice (the `Words` table, for its `traces`, in `new_here` and `of_arrival`). `rest::budget` reads only `Regeneration` and `RestBudget`; `stamina` only `Stamina`, `Stats` and phase's `rule`/`grown`: body rules filed above body. `new_here` and `of_arrival` tell the floor just reached: dive's telling, auxiliary.
- **damage** (7): `health::{take, hurt}` (gone once health is lifted), `telling::ledger::damage_resolve` (gone once the ledger is lifted), `fx::{weigh, strike_resolve}` (turn outputs, kernel; `strike_resolve` names `ranged::distance`, kernel after area), `opportunity::Provoked` is private through core's `opportunity` (path: `crate::provoked::Provoked`).
- **fov** alone (3 after the core-half paths): `light::{sources, lit_tiles}` twice and `laid::obscured`. fov and light name each other, so they are one cut.
- **fov with light** (7): `laid::obscured` (reads `Obscures` and `Lasts` only: perception, goes to sight), `crate::camera`/`Camera` and `state::{render_ground, creatures, mounted}` (`assembly/render.rs`) in `render_layers` and `flames` (drawing, stays with the assembly), `action::rules_with_act!` (path: core's macro is at its crate root).
- **effect** (16): paths: `blueprint::ResolvedBlueprint` (core's `blueprints`), `skill::{train_resolve, BASE_XP}`, `technique::{winding_up, stagger_resolve}` (core's `technique::perform`), `rules_with_act!` ×4; `health::refresh` (gone once health is lifted); and the four reactions the brief names: `hint::{fresh, keep}` in `unbalance_resolve`, `sleep::harmed` in the harm path (line 340), `technique::land_resolve` and `spell::detonate_resolve` at an effect's end (`expire`).
- All eight cuts together: 23 errors for body (health, damage, effect), 9 for space (area, fov, light, surface): the same edges, none new between siblings.

Slice 3:

- Moved: `health` (non-test half) to `game-base/src/health.rs`. `game/src/health.rs` keeps a `pub use game_base::health::*` and its test module (it needs `testkit`, `start` and the assembled game).
- Edge fixed (path): `skill::{level, train_resolve, BASE_XP}` became `crate::skill_book::…` (`game-base` has core's `skill` alone; `game`'s `skill` shim merges it with `skill_book`).
- Visibility: `pub(crate)` became `pub` for what `game` calls (`Hardy`, `start`, `from_toughness`, `refresh`, `take`, `heal`, `fill`, `hurt`); `grown` and `Hurt` stay private.

Slice 4:

- Moved: `surface` (the still look: `Look`, `look`, their glyph helpers, and the 10 tests) to `game-base/src/surface.rs`; the tests use only `map` and moved with it. `game/src/surface.rs` keeps `pub use game_base::surface::*;` and `of_place`.
- Edge fixed (misfiled, stays up): `of_place` reads camp's walls for where the player is, so it stays in `game/src/surface.rs`.
- Visibility: `Look` and `look` became `pub` for `game`'s rendering; `Walls` stays core's `base::surface::Walls` and is re-exported by `game_base::surface`. `EVEN_SHADE` and the glyph helpers stay private.

Slice 5:

- Moved to core (`base/ranged.rs`, `base/fov.rs`): `ranged::line` (`distance` and `position` were already there) and `fov::compute` with the shadowcast it calls (`scan`, `Slope`, `Row`, `Quadrant`, `Scan`). `game`'s `ranged` and `fov` re-export them (`scan` is `pub` now, for `fov::look`'s covered line); no caller changed a `use`.
- Moved: `area` (non-test half) to `game-base/src/area.rs`; `tiles` and `centre` became `pub`. `game/src/area.rs` keeps `pub use game_base::area::*;` and its 8 tests (they need `assembly::tests::map::room`).
- Edges fixed: both of area's (`ranged::line`, `fov::compute`), by the move to the kernel.

Slice 6:

- Moved: `facts` (without `of_arrival`, `new_here` and its tests) and `ledger` to `game-base/src/telling/`; `game`'s `telling/mod.rs` re-exports `facts`, `ledger` and `record`, so `crate::base::telling::{facts, ledger}` resolve in both crates.
- Moved (edge, to body): `rest::budget` and `technique::stamina` to `game-base/src/vitals.rs`; `rest` and `technique::ready` re-export them.
- Stays up (edge): `new_here` and `of_arrival` in `game/src/base/telling/arrival.rs`, returning the ledger's `Facts`. The facts tests need `game`'s testkit, so they live there too.
- Visibility: `pub(crate)` became `pub` for what `game` calls (`kind_of`, `of_death`, `find`, `pools`, `blow_resolve`, `damage_resolve`, `keep`, `arrive`, `neighbours`, `open`); `ground` and `GOOD_ODDS` became `pub` for `arrival`.

Slice 7:

- Moved: `damage` (`DamageRules` and its harm lines) to `game-base/src/damage.rs`; `game/src/damage.rs` keeps `pub(crate) use game_base::damage::*;` and the test-only `preview_dealt`.
- Moved (edge, to the kernel): `fx::weigh` and `fx::strike_resolve` to core's `base/fx.rs` (`strike_resolve` calls `base::ranged::distance`); `game`'s `fx` re-exports them. Their tests stay in `game`.
- Edges fixed: `health::{take, hurt}` and `ledger::damage_resolve` resolve through `game-base` now; `Provoked` is `crate::base::provoked::Provoked`.
- Visibility: `DamageRules` became `pub`.

Slice 8:

- Moved: `fov` (without its tests) and light-as-data (`Lit`, `Flicker`, `pool`, `Mix`, `Source`, `sources`, `lit_tiles`, `douse` and `DouseRules`) to `game-base/src/{fov,light}.rs`. `game/src/fov.rs` keeps `pub use game_base::fov::*;` and its tests (they need `testkit` and `assembly::tests::map`).
- Moved (edge, misfiled): `laid::obscured` into `game-base`'s `fov`; callers in `game` reach it by `crate::fov::obscured`.
- Stays up (edge, drawing): `render_layers`, `Layers`, `Flame`, `flames`, `Mounted`, `Creature`, `shade` and the test-only `lit_by` in `game/src/light.rs` beside `pub use game_base::light::*;`. Their tests stay there too.
- Edge (path): `rules_with_act!` is `game_core::rules_with_act!`.
- Visibility: `pub(crate)` became `pub` for what `game` calls (`pool`, `sources`, `Source`, `lit_tiles`, `douse`, and fov's `eyes`, `within`, `held`, `held_light`, `light_item`, `sight_radius`, `View`, `look`, `keep`, `update`, `hidden_in_grass`, `in_grass_beyond`).

Slice 9:

- Moved: `effect` (non-test half) to `game-base/src/effect.rs`; `game/src/effect.rs` keeps `pub use game_base::effect::*;` and both test modules (they need `testkit`). The test-only `expire_effect` is behind `cfg(any(test, feature = "testing"))`.
- Moved (edge, misfiled): `sleep::harmed` to `game-base/src/sleep.rs` (`game`'s `sleep` re-exports it); `hint`'s table, `Trigger`, `pending`, `fire`, `fire_in`, `fresh` and `keep` to `game-base/src/hint.rs` (`game/src/base/hint.rs` re-exports them and keeps the test helpers `own`, `teach`, `shown` and the tests). `game-base`'s `base` re-exports `hint`.
- Hooks: `land` and `detonate` on `Hooks` (`game-core/src/base/command/bracket.rs`), filled in `assembly/route.rs` with `technique::land_resolve` and `spell::detonate_resolve`, called where the direct calls were in `expire_effect_resolve` and `expire_effect`. `GameState::hooks()` reads the table from a crate over core (`routing` stays `pub(crate)`). The test-only twins `technique::land` and `spell::detonate` lost their last caller and are gone.
- Edges (path): `blueprints::ResolvedBlueprint`, `skill_book::{train, train_resolve, BASE_XP}`, `technique::perform::{winding_up, stagger, stagger_resolve}`, `crate::rules_with_act!` ×4.
- Visibility: `pub(crate)` became `pub` for every function in the moved files.

## Out of scope

- Primary and auxiliary crates (their own plans, written once `game-base` exists).
- Sorting tests into the four levels and the `integration-tests` crate (a later plan).
- Lifting dungeon generation to auxiliary.
- Splitting `game-base` into body, space and words.

Exempt: a build-structure plan; no game system's behaviour or mechanism changes.

## Relations

- implements [[0046-game-crates-and-layers]]
- follows [[core-lift]]
