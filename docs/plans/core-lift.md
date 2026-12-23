---
permalink: roguelike/plans/core-lift
title: core-lift
type: plan
status: done
open_slices: 0
---

# Plan: core-lift
Summary: Move `scripts/core.txt`'s files into a `game-core` crate that `game` sits on. Every slice is a group of errors from a compile probe run at `aab4c641`, with its fix decided here.
Crate: game-core (layer 0)
Read first: `docs/briefs/system-hierarchy.md` (Compile probe, Open for the design session), `docs/plans/core-free.md` (Decisions), `docs/decisions/0046-game-crates-and-layers.md`, `docs/decisions/0047-part-access-and-mutation.md`, `docs/plans/game-split.md` (`## Decisions`: Boundaries, Guards), `game/CLAUDE.md`.

## Goal

`core-free` left `core.txt`'s 70 files naming nothing outside the set. This plan makes the boundary real: `game-core` is a crate, `cargo test -p game-core` builds and tests it alone, and `game` depends on it. Only the core set moves. The rest of `game/src/base/` (craft, camp, vault, legacy, dungeon, phase and the others) stays in `game` and is left for the system plans.

`game-split` 13e to 16 failed because each slice was written from a prediction of what rustc would say. This plan was written after the compile (`## Measured`), and each `Done when:` is a probe count.

## Decisions

**Method**

- [decision] **The probe is the spec.** `scripts/probe.sh core` (slice 1) rebuilds the cut in a scratch worktree, without touching the checkout, and prints the error count of each run by group. A slice's `Done when:` is its group at 0.
- [decision] **A builder who meets an error the probe list doesn't name commits what compiles and blocks, pasting the probe output.** The main session amends the same slice and never mints a lettered one. A second block on the same slice goes to the owner and Opus.
- [why] `game-split` minted 13b to 13g, 11b to 11l and 7b/7c from blocks, and each one failed the same way.
- [decision] **Kept from `docs/plans/game-crates.md` (branch `wip/game-crates-draft`):** the probe, the shape of `base` as a module, `Eat`/`Resist` unconditional, `Kit`, the ratchets retiring at the lift. **Dropped:** its slice order, its 413/129/580 counts (taken before core-free and over all of `base/`), and "`Building` gains whatever populate needs" (below).

**The crate's shape**

- [decision] **Only `core.txt`'s files move, under the same paths: `game-core/src/base/<file>`.** `game-core/src/lib.rs` is `pub mod base; pub use base::*;` plus the crate-root re-exports `Blueprints`, `Dir`, `FlightLook` and `Rgb`. `game/src/base/mod.rs` keeps its non-core modules and turns each core `mod x;` into `pub use game_core::base::x;`. `technique/` and `telling/` are split across the two crates: core holds `technique::{defs, perform}` and `telling::record`, and game's `mod.rs` for each re-exports those.
- [why] This is the probe's shape. Nothing outside `base/` changes a path. Flattening `game_core::base::` is cosmetic and left out.
- [decision] **`core.txt` gains its files' child modules: `command/tests.rs`, `state/tests.rs` and `turn/tests.rs`.** A child module can't live in another crate than its parent.

**Visibility and the `testing` feature** (brief, item 4)

- [decision] **Inside `game-core`, every `pub(crate)`, `pub(super)` and `pub(in …)` becomes `pub`, with one exception: the fields of `GameState`, `Resolve`, `Building` and `Beside` stay `pub(crate)`.** `with_components!` and `rules_with_act!` get `#[macro_export]` and are re-exported as `pub use crate::NAME;`.
- [why] With everything widened, the probe's `game` lib compiles except for the groups below, so no list of 730 sites needs review. What ADR 0002, 0037 and 0047 protect is mutating the live state, and only those four types' fields can do that from outside their methods. Slice 1 measures the `seam` group (`game` naming a protected field), which this session's probe widened and so didn't count. If it is 0, slice 5 is marked done unbuilt.
- [decision] **`game-core` has a `testing` feature, and core's `#[cfg(test)]` items other than `mod tests` blocks become `#[cfg(any(test, feature = "testing"))]`.** `game` gets `testing = ["game-core/testing"]`, and its `[dev-dependencies]` add `game-core` with `features = ["testing"]`.
- [why] A dependency's `cfg(test)` items are never compiled for its dependents. Without the feature, 615 of `game`'s test errors include about 200 on core's test helpers (`state::tests` in 32 files, `prio::TEST_PART`, `Blueprints::with_unchecked`/`set_means`, `Reasons::listing`, `MeansTable::listing`, `skill_book::train`, `content::table`). With the feature, they're gone. Resolver 3 keeps the feature out of play builds.
- [decision] **`Command::Eat` and `Command::Resist` exist unconditionally (`#[doc(hidden)]`), and so do their routing arms.**
- [why] A variant gated on a feature in one crate, with its match arm gated on `cfg(test)` in another, breaks exhaustiveness whenever the two disagree, and in `cargo test --workspace` they do (features unify, `cfg(test)` doesn't).

**Where test support lives** (brief, item 4)

- [decision] **Core's test fixtures leave `state::tests` and `command::tests` for `game-core/src/base/fixture.rs`, behind `testing`:** `bare_state`, `bare_state_with`, `bare_state_seeded`, `test_blueprints`, `test_body` and `player_position` (what `game` uses: 56, 37, 8, 27, 1 and 1 sites). The `tests` modules keep only tests.
- [why] With the feature applied as above, core's lib still fails to build with 24 errors, all in `state/tests.rs`, `command/tests.rs` and `content.rs`. They come from the feature exposing whole test modules that name `testkit`, `assembly`, `phase`, `dungeon`, `camera` and `combat`. The fixtures need none of those, so they can be split off.
- [decision] **Correction (T150's block):** four of the six do need `game`. `bare_state_with` and `bare_state_seeded` (so `bare_state`) call `start::with_map` (`game/src/start.rs:179`), and `test_blueprints` calls `phase::with_phases`, `dungeon::with_dungeons`, `phase::tests::test_phases` and `skill::tests::book`; none of `start`, `phase`, `dungeon` or `skill` is in `core.txt`. So core's `fixture.rs` holds only `test_body` and `player_position`. `bare_state`, `bare_state_with`, `bare_state_seeded` and `test_blueprints` go to `game/src/testkit.rs` beside `Kit`, and a core test that uses one of them is a test that plays a game: it moves to `assembly/tests/` under the next decision. `core.txt` and the core budget don't change.
- [decision] **`testkit.rs` stays in `game` as `#[cfg(test)]`. Its `impl Spawn` becomes `pub(crate) trait Kit` with `impl Kit for Spawn`, and its callers `use crate::testkit::Kit`.** There is no `game-testkit` crate in this plan.
- [why] About 290 of `game`'s test errors are `Spawn` methods (`health` 98, `make` 72, `item` 69, `spell` 20, `equipped_on` 16, `hostile` 8, `look` 7), an inherent impl on a core type. Kit's methods name game's systems (health, spell, equipment), so it can't sit in core. A shared testkit crate is a question for the first system crate's probe, which will show what its tests need.
- [decision] **A core test that plays a game (it names `testkit`, `assembly`, `light`, `camera`, `ai`, `phase`, `dungeon`, `camp`, `vault`, `combat` or a start) moves to `game/src/assembly/tests/<module>.rs`, changed only in its paths. A core test that needs data and a bare state uses `fixture.rs`.**
- [why] There are 191 core test errors, in `state/tests` 72, `save` 34, `command/tests` 26, `turn/tests` 16, `blueprints` 10 and 13 files at 7 or fewer. Core's behaviour should be provable without the game.

**Starting a game** (`game-split` 13e's block)

- [decision] **The named starts and populate become free functions in `game::start` (`game/src/start.rs`, from `assembly/new.rs` and `assembly/populate.rs`), over core's public API.** `GameState::new(` becomes `start::new(`. They use only what core already offers. A private core item they need shows up in the probe's `private` group and becomes one `pub fn` in core, listed in `scripts/core-api.txt`. `Building` gets no new capability in this plan.
- [why] The probe's `game` lib errors are 2 inherent `impl GameState` blocks (`new.rs`, `populate.rs`) and their 40 callers. A rule can't be an inherent method on a core type across the crate edge, and an extension trait would hide which crate starts a game. The draft's "`Building` gains whatever populate needs" was a prediction, so it is dropped.

**Content tables**

- [decision] **The six `impl Table for` a std collection of a local type (`BTreeMap<String, Dungeon>`, `Vec<FindDef>`, `Vec<OriginDef>`, `Vec<Phase>`, `SparkTable`, `BTreeMap<String, Vault>`) become local newtypes (`Dungeons(BTreeMap<…>)`, …) with `Deref`, in the same module. Each module's reader free function returns the inner value as today.**
- [why] `Table` moved into core with `content.rs`, and `Vec<T>` is foreign, so each impl is an orphan (E0117). The old probe never saw this because `Table` was then in `game`. A newtype is the idiomatic fix and keeps `Content`'s lookup by type.

**Budget** (brief, items 4 and 5)

- [decision] **Approved by the owner (2026-12-22); slice 7 applies it:** in `scripts/units.tsv`, a new row `game-core 0 25000 - the kernel, closed lists and core vocabulary (docs/plans/core-lift.md)`, and `game` lowered from 110000 to 70000.
- [why] After the move, `game-core` is 21,775 lines with its tests and `game` is 62,898. The probe doesn't yet count what slice 4 moves out, so 25k leaves room. The brief says the owner set 110k for the whole and will clamp once the crate exists. The rows change at the lift, not before: `game` holds about 84k lines until then, so a 70k row would fail `check.sh units`.

**Out of the old ratchets**

- [decision] **The text ratchets retire at the lift (slice 6):** `scripts/cut-edges.tsv`, `scripts/world-uses/`, `scripts/state-mut.tsv` and `scripts/orphans.tsv`, with their `units.sh` functions and fixtures. `owners.tsv`, `core-api.txt`, `core.txt` with `systems.py --core-max 0`, the layers and the budgets stay.
- [why] rustc enforces the boundary they stood in for. The probe found the six orphans that `orphans.tsv` didn't list.

## Slices

### 1. The probe script — done (development)

Needs: none
Task: T145

Scout: `## Measured` (the groups to reproduce), `scripts/core.txt`, `game/src/base/mod.rs`, `game/src/base/technique/mod.rs`, `game/src/base/telling/mod.rs`, `Cargo.toml`, `game/Cargo.toml`

Writes: `scripts/probe.sh` (new), `docs/plans/core-lift.md` (`## Measured`)

- `scripts/probe.sh core` creates, or resets to `HEAD`, a detached worktree at `target/probe/`, and never touches the checkout it runs from. In it, it:
  - `git mv`s each `core.txt` file to `game-core/src/base/` under the same path;
  - writes core's `base/mod.rs` (core modules only, as `pub mod`) and turns game's core `mod x;` lines into `pub use game_core::base::x;`, including the split `technique/` and `telling/`;
  - writes `game-core/Cargo.toml` (`game`'s dependencies, `proptest` as a dev-dependency, `testing = []`, a copy of `game/clippy.toml`) and `lib.rs` per Decisions;
  - adds the workspace member and `[profile.dev.package.game-core] opt-level = 1`, plus `game`'s dependency and dev-dependency with `testing`;
  - applies the visibility rule with its exception, the two macro exports, and the `testing` rule (Decisions).
- It runs `cargo check --message-format short` on `-p game-core --lib`, `-p game-core --tests`, `-p game --lib` and `-p game --tests`, plus `-p front -p gui -p bench -p camplab` once `game --lib` is clean. It prints each run's count, then the counts by group: `path` (E0432, E0433, E0425), `private` (E0603, E0624), `seam` (an error naming a protected field), `orphan` (E0116, E0117, E0119, E0210), `method` (E0599, by method and type), `other`. `--list GROUP [RUN]` prints a group's lines, and `--keep` leaves the worktree.
- Run it at `HEAD` and record the counts and the new `seam` count in `## Measured`. If `seam` is 0, say so: slice 5 is then marked done.

Done when: `scripts/probe.sh core` prints the four runs with their groups, and its counts are in `## Measured`; `scripts/check.sh --changed` is green; committed.

### 2. Core names core by its definitions — done (mechanical)

Needs: none
Task: T146

Scout: `scripts/item.sh --range MAX_SLOTS with_components rules_with_act`, the lines below

Writes: `game/src/base/blueprints.rs`, `game/src/base/style_def.rs`, `game/src/base/input.rs`, `game/src/base/command/mod.rs`, `game/src/base/entity.rs`, `game/src/base/turn.rs`, the `with_components!`/`rules_with_act!` call sites the compiler lists

- `blueprints.rs`: `crate::base::style::StyleDef` becomes `crate::base::style_def::StyleDef`, and `crate::base::technique::{Missing, Names, RiderDef, TechniqueDef}` becomes `crate::base::technique::defs::{…}`.
- `style_def.rs`: `technique::{Missing, Names}` becomes `technique::defs::{Missing, Names}`.
- `input.rs`: `crate::base::craft::MAX_SLOTS` becomes `MAX_SLOTS` (defined in the same file).
- `command/mod.rs`: `crate::base::technique::Perform` becomes `crate::base::technique::perform::Perform`.
- Both macros get `#[macro_export]`, and their `pub(crate) use NAME;` lines become `pub use crate::NAME;`. Fix the call sites' paths where the compiler asks for it.

Done when: the probe's core lib run is 0 (the slice-1 script, or `cargo check -p game` here if slice 1 hasn't landed); `cargo test -p game` passes with the count unchanged; `scripts/check.sh --changed` is green; committed.

### 3. Content tables as newtypes — done (development)

Needs: none
Task: T147

Scout: `scripts/item.sh Table`, `rust_lsp_references` on each table type's readers (`dungeon.rs:531`, `find.rs:60`, `origin.rs:33`, `phase.rs:367`, `spark.rs:60`, `vault.rs:227` in `game/src/base/`)

Writes: `game/src/base/{dungeon,find,origin,phase,spark,vault}.rs`, their readers' callers, `game/src/assembly/content.rs`

- Wrap each of the six tables in a local newtype with `Deref` (Decisions, Content tables), keeping `NAME`, `needs` and `build`. The callers of `Content::get::<T>` and `blueprints.table::<T>()` name the newtype.

Done when: the probe's game lib `orphan` group has no E0117; `cargo test -p game` passes with the count unchanged and saves load (the save tests pass unchanged); `scripts/check.sh --changed` is green; committed.

### 4. Starting a game leaves `GameState` — done (development)

Needs: 1
Task: T148

Scout: `scripts/probe.sh core --list orphan`, `scripts/probe.sh core --list method`, `rust_lsp_document_symbols` on `game/src/assembly/new.rs` and `game/src/assembly/populate.rs`, `rust_lsp_references` on `GameState::new`, `new_as`, `new_in_lineage`, `with_map`, `populate`, `stock_quivers`

Writes: `game/src/start.rs` (new), `game/src/assembly/new.rs` (deleted), `game/src/assembly/populate.rs` (into `start.rs` or kept as free functions), `game/src/assembly/mod.rs`, `game/src/lib.rs`, `game/src/balance.rs`, `game/src/balance/floors.rs`, `game/src/dive.rs`, the core files that need a new `pub fn`, `scripts/core-api.txt`, every caller `rust_lsp_references` lists (`front`, `gui`, `bench`, `camplab`, game tests)

- Turn every method of the two `impl GameState` blocks into a free function in `game::start` (Decisions, Starting a game). Rewrite callers one name at a time, and delete starts that have no callers.
- A core item the free functions can't reach becomes `pub` in core with one line in `core-api.txt`, listed in the commit message. A protected field (Decisions, Visibility) is never widened: block with the site.

Done when: the probe's game lib run has `orphan` E0116 at 0 and no `method` error on `GameState`; no `impl GameState` is left outside `game/src/base/`; `cargo test -p game` passes with the count unchanged; `scripts/check.sh --changed` is green; committed.

### 5. The seam at the edge — done (development)

Needs: 1, 4
Task: T149

If slice 1 records `seam` at 0, this slice is marked done with that note and is never dispatched.

Scout: `scripts/probe.sh core --list seam`

Writes: `game/src/base/state/mod.rs`, `game/src/base/resolve.rs`, the `game` files the probe lists, `scripts/core-api.txt`

- At each site where `game` names a protected field: if it only reads, add a read accessor (`&self -> &T`). If an applier writes, go through `r.beside()` or `Mutate`. If neither fits, block with the site.
- Building a state (T149's block, settled): core's `read_raw` takes `events` and `routing` as arguments, as `GameState::empty` already does, and `game/src/save.rs` passes them instead of assigning them. `base/origin.rs` is `game`'s, so `spawn_player` can't set `player` either: core gets one `pub fn seat_player(&mut self, player: Entity)` (doc: assembly only, before the first turn), listed in `core-api.txt`, and `start.rs` calls it. `with_map` is unchanged. No field joins `Beside`.

Done when: the probe's `seam` group is 0; `core-api.txt`'s new lines are listed in the commit; `scripts/check.sh --changed` is green; committed.

### 6. Test support crosses the edge — done (development)

Needs: 1, 2
Task: T150

Scout: `scripts/probe.sh core --list path core-tests`, `scripts/probe.sh core --list path game-tests`, `scripts/probe.sh core --list method game-tests`, `scripts/map.sh --sigs game/src/testkit.rs`, `scripts/item.sh Eat Resist`

Writes: `game/src/base/fixture.rs` (new), `game/src/base/mod.rs`, `game/src/base/state/tests.rs`, `game/src/base/command/tests.rs`, `game/src/base/turn/tests.rs`, the core files whose tests move, `game/src/assembly/tests/` (new), `game/src/assembly/mod.rs`, `game/src/testkit.rs`, `game/src/base/testkit_verbs.rs`, `game/src/base/command/mod.rs`, `game/src/assembly/route.rs`, `game/Cargo.toml`, `scripts/core.txt` (adds `base/fixture.rs` and the three `tests.rs`), every test file that needs `use crate::testkit::Kit`

- Move `test_body` and `player_position` into `fixture.rs`, and `bare_state`, `bare_state_with`, `bare_state_seeded` and `test_blueprints` into `testkit.rs` (Decisions, the correction), and gate core's non-`mod tests` `cfg(test)` items with `testing` (Decisions, Where test support lives). Add the `testing` feature wiring to `game`, and point the 130 or so `state::tests::` uses at `fixture` or `testkit`.
- Move each core test that plays a game to `assembly/tests/<module>.rs`, and fix the private `Move`, `Wait` and `Attack` imports by path.
- Turn `impl Spawn` into `Kit`. Make `Eat` and `Resist` unconditional, with their arms.
- Commit per group of files. If you run over budget, block after a commit, with the probe output.
- Record in `## Measured` the core set's line count with and without tests, for the budget.

Done when: the probe's core tests run is 0 and its game tests run has no `path` or `method` error outside the groups of slices 4 and 5; `cargo test -p game` passes with the count unchanged; the line counts are in `## Measured`; `scripts/check.sh --changed` is green; committed.

### 7. Lift `game-core` — done (development)

Needs: 2, 3, 4, 5, 6
Task: T151

Scout: `scripts/probe.sh core` (every run at 0), `rg -n 'cut-edges|world-uses|state-mut|orphans' scripts/units.sh scripts/check.sh`, `scripts/systems.py`'s docstring (paths it reads)

Writes: `game-core/` (`Cargo.toml`, `clippy.toml`, `src/lib.rs`, `src/base/` by `git mv`), `Cargo.toml`, `game/Cargo.toml`, `game/src/base/mod.rs`, `game/src/base/technique/mod.rs`, `game/src/base/telling/mod.rs`, `scripts/core.txt` (paths now under `game-core/src/`), `scripts/systems.py`, `scripts/units.tsv`, `scripts/units.sh`, `scripts/check.sh`, the retired ratchet files and fixtures, `game/CLAUDE.md`, `game-core/CLAUDE.md` (new), `docs/decisions/0046-game-crates-and-layers.md`, `docs/MAP.md`, `docs/plans/core-lift.md`

- Do for real what the probe does. Apply the approved budget rows (Decisions, Budget). Retire the text ratchets (Decisions). Point `systems.py --core` at the new paths, so `check.sh core` still runs.
- Amend ADR 0046 with the visibility rule, the `testing` feature and the shape of `base` as a module.
- Time a one-line edit in a system module and in `game-core` with kache off (`cargo test -p game --no-run`, two runs each), and record it in `## Measured`.

Done when: `cargo test -p game-core` and `cargo test -p game` pass, with counts that sum to the old count; `front`, `gui`, `bench` and `camplab` build; `scripts/check.sh units` and `core` pass; the timings are in `## Measured`; `scripts/check.sh --changed` is green; committed.

## Measured

**After slice 7 (the lift):** `game-core` and `game` tests: 25 and 1319 pass. Edit-loop timings, kache off, `touch` of one file then `cargo test -p game --no-run` (two runs each): `game/src/rest.rs` 64 s and 58 s (only `game` rebuilds); `game-core/src/base/scratch.rs` 80 s and 92 s (core, then `game`). With kache on, a worktree editing a system module reuses `game-core` built by another worktree, so only `game` compiles; that cross-worktree case was not timed. Core visibility: `GameState`'s fields stay `pub(crate)`; `game` reads them through accessors and `GameState::queue`, and tests through accessors behind `testing`.

**After slice 6 (`c7a9ea72`):** the core set (`core.txt`, 71 files with `base/fixture.rs`) is **15,701 lines**, of which about 200 are the `mod tests` blocks left in it (pure-core ones); the game-playing tests (5,798 lines in `game/src/assembly/tests/`, including `state`, `command` and `turn`) moved out, and the set was 21,860 lines with them. `scripts/probe.sh core`: `core-tests` **0**. One difference from the plan: `GameState.world` is `pub(crate)` (was `pub(in crate::base)`) so the moved tests reach it; slice 7's lift resolves it (a core accessor or a `Beside` field). Fields and types the moved tests read were made `pub` (`Reasons.0`, `MeansTable.0`, `DamageTypeTable.0`, `SkillBook.defs`/`core` at `pub(crate)`, `Loader.wanted`).

**After slices 2 and 3 (`scripts/probe.sh core` at `895006a8`):** `core-lib` **0**, `core-tests` **191** (path 161, private 7, method 21, other 2), `game-lib` **372** (path 87, **seam 231**, orphan 2, method 40, other 12), `game-tests` not reached, `deps` skipped. `seam` is measured: **231**, so slice 5 stays open. The 2 orphans left are the E0116s (`impl GameState` in `assembly/new.rs` and `populate.rs`: slice 4); the E0117s are gone.

**`scripts/probe.sh core` at `3a199b80` (slice 1, the rule as written in Decisions, 15 s):** `core-lib` **6** (path 5, other 1), `core-tests` **197** (path 166, private 7, method 21, other 3), `game-lib` and `game-tests` **not reached** (cargo stops at `game-core`'s failed lib), `deps` skipped. `seam` is **0 in the runs reached, and unmeasured**: it needs `game --lib` to compile against core, which waits on slice 2's six lib errors (`style` and `technique::{Missing, Names, RiderDef, TechniqueDef, Perform}` imports, `craft::MAX_SLOTS`, a `&str` for a `String` at `blueprints.rs:843`). Slice 5 is not marked done: rerun `scripts/probe.sh core` after slice 2 and read `seam`. The macros need no re-export: `#[macro_export]` alone puts them at the crate root, and a `pub use` beside them is E0252.

2026-12-22, at `aab4c641`, in the scratch worktree `/tmp/core-probe` (scripts at `/tmp/probe/`, not committed). `core.txt`'s 70 files and their three `tests.rs` children were `git mv`ed to `game-core/src/base/`, with core visibility widened to `pub`.

- **Core lib:** 9 errors, all paths: 5 imports name core items through non-core re-exports (`style::StyleDef`, `technique::{Missing, Names, RiderDef, TechniqueDef}` twice, `craft::MAX_SLOTS`, `technique::Perform`), 2 macros lack `#[macro_export]`, and the `Blueprints` root re-export path is wrong. After those (slice 2): **0**.
- **Core tests** (no `testing`): **191**. By file: `state/tests` 72, `save` 34, `command/tests` 26, `turn/tests` 16, `blueprints` 10, `tiles` 7, `skill_book` 6, 11 files at 3 or fewer. By missing name: `testkit` 84, `time` (`take_turn`) 28, `assembly` 22, `phase` 20, `camp` 16, `view` 14, `dungeon` 14, `save::from_ron` 12, `vault` 10, `light` 10, others at 8 or fewer. `GameState` starts: 21. Private `Move`/`Wait`/`Attack`: 7.
- **`game` lib on core:** **48**. `orphan` 8: E0117 ×6 (`impl Table for` a std collection: dungeon, find, origin, phase, spark, vault) and E0116 ×2 (`impl GameState` in `assembly/new.rs` and `populate.rs`). `method` 40: those impls' callers in `new.rs`, `populate.rs`, `balance.rs`, `balance/floors.rs` and `dive.rs`. No `private` errors: the widening leaves none.
- **`game` tests on core** (no `testing`): **615**. E0599 432: `Spawn` ~290 (testkit's inherent impl), `GameState` starts/populate ~85, `Blueprints::with_unchecked`/`set_means` 10, `Reasons`/`MeansTable::listing` 6. Paths ~170: `state::tests` (~130 uses), `prio::TEST_PART`/`TEST_WATCH`, `skill_book::train`, `content::table`, `map`/`command`/`zone::tests`, `testkit_verbs`, `dispatch`. Plus the lib's 9 orphans.
- **With the `testing` rule** applied to every core `cfg(test)` except `mod tests` blocks: core lib under `--features testing` fails with **24**, all in `state/tests.rs` 20, `command/tests.rs` 3 and `content.rs` 1, because the feature exposes test modules that name game (`testkit`, `assembly`, `phase`, `dungeon`, `camera`, `combat`, `GameState::with_map`/`new`). This is slice 6's fixture split. `game`'s own test errors behind it were not reached.
- **Not measured:** `seam` (everything was widened), `front`/`gui`/`bench`/`camplab` (they wait on `game`), and build times.
- **Lines after the move:** `game-core` 21,775 (with tests; 65 `cfg(test)` sites), `game` 62,898.

**Design flaws the cut exposes:**

- Content tables keyed by a std collection can't cross a crate edge (slice 3).
- The kernel type carries the game's starts and population (slice 4).
- Core's tests need the whole game, and its shared fixtures sit in modules of tests that play games (slice 6).
- About 290 test sites go through one inherent impl on a core type (slice 6).

## Out of scope

- The system crates (auxiliary and primary), and the rest of `game/src/base/`. The probe didn't show any of them coming for free: each still names `game` (systems.py `--all`).
- Flattening `game_core::base::` paths.
- Splitting `front` or `gui`.
- Any change in behaviour: no number moves, saves load byte for byte, and `balance` isn't run.
- Brief items 1 to 3 (which hierarchy, the remaining cycle edges, Option A's views). None of them blocks this lift.

## Follow-ups

- The first system-crate plan, written from `probe.sh system NAME MODULE...` run against `game-core` once it exists. It decides `game-testkit` from what the system tests need.
- Clamping `game-core`'s budget to its measured size after slice 7 (owner).

## Connections

Exempt: a build-structure plan; no game system's behaviour or mechanism changes.

## Relations

- part_of [[Plans]]
- follows [[core-free]]
- relates_to [[game-split]]
