---
permalink: roguelike/plans/game-split
title: game-split
type: plan
status: open
open_slices: 1
---

# Plan: game-split

Summary: `game` becomes a core crate plus crates cut from it along measured lines, so a one-line change rebuilds and tests only the unit it lives in, and only commands still mutate the world.

Read first: `docs/decisions/0001-workspace-and-rendering-seam.md`, `docs/decisions/0002-command-queue.md`, `docs/decisions/0037-every-action-is-bracketed.md`, `game/CLAUDE.md`, `game/Cargo.toml` (the `testing` feature), `game/src/lib.rs` (the module list, `testing`, `testkit`), `scripts/check.sh` (`--changed`'s scoping, `boundary`).

## Goal

A one-line change to `game` rebuilds its test binary in 58 to 60 s with kache off (measured 2026-12-19). Opt-level 0 and 1 both take about 59 s and incremental makes no difference, so the time is rustc's front end over one compilation unit of about 80k lines and 1339 tests, not codegen. Every `cargo test -p game`, every `check.sh --changed` and every builder's test run pays it; with kache on it showed 16 s (`worth.rs`) and 54 s (T73's camp files), the gap probably the cache.

After this plan, an edit inside a cut crate rebuilds that crate's test binary alone, and `game`'s own binary is smaller by every line and test moved out. Where to cut is not guessed: slice 1 measures which modules depend on which, and the cut slices are written from that report.

## Decisions

- [decision] **Cut along the dependency graph, starting where few edges cross.** A module set is a candidate when its inbound edges from the rest of `game` are few enough to invert (a trait, a registry, or moving the caller with it).
- [why] Each crossing edge becomes a `pub` item or an inversion; the fewest crossings is the cheapest cut and the smallest new surface.
- [decision] **`camp` and `worth` are not assumed leaves.** `camp` is reached from `blueprint.rs` and `dive.rs` (9 references each), `state/mod.rs` (6) and `phase.rs` (3); slice 1 says whether it or something else is the first cut.
- [why] The handoff named them as recent and well bounded; the references show inbound edges, which a leaf would not have.
- [decision] **The command seam stays closed across every new crate boundary.** A cut crate never gets `&mut World` or a `pub` mutator of `GameState`: it reads through `&GameState` (or a narrower view) and changes the world only by returning or pushing `Command`s that the core resolves in the bracket. `pub(crate)` items that become `pub` are listed in the cut slice and each is read-only or a constructor.
- [why] ADR 0002 and 0037: only commands change the world and every action runs through the bracket. A `pub` mutator in a new crate would open that seam to every crate that depends on it, `front` included.
- [decision] **Shared test support moves to its own place before the first cut.** `testkit` (data loading, `testkit::data()`) and `testing` (helpers behind the `testing` feature) become reachable from every cut crate's tests: either a `game` `testing` feature they enable as a dev-dependency, or a `game-testkit` crate; the first cut slice picks the one that compiles without a cycle.
- [why] Tests live beside their code and use both; a cut crate whose tests can't reach them can't move its tests, and moving tests is half the win.
- [decision] **Tooling learns the crates in the cut slice that adds them**, not after: `check.sh --changed` scopes by `<crate>/src/<module>` for each new crate, and `scripts/map.sh`, `scripts/item.sh` (their default crate lists), the `boundary` check (no terminal or graphics crate, no `hecs` in frontends) and CLAUDE.md's Layout name it.
- [why] Each of these hard-codes `game front gui bench`; a crate they miss is a crate the check, the map and the builders' lookups don't see.
- [decision] **No slice of this plan runs beside another slice that touches `game`.** Today that is T74 (camp-growth 5), T78 (prosperity 2) and the held T67 and T68 (lineage-first 3, 4). Slice 1 edits no `game` code and may run any time.
- [why] A cut moves files and rewrites paths across `game`; any open slice in `game` would conflict on landing.

## Slices

### 1. Measure the module graph — open (development)

Needs: none

Scout: `rg -n 'packages = \[' -A10 flake.nix`, `rg -n 'add_scope|BASH_REMATCH' scripts/check.sh`, `rg -n '^\s*(pub(\([a-z]+\))? )?mod ' game/src/lib.rs`, `rg -n 'testkit::|testing::' game/src --count-matches`

Writes: `flake.nix` (dev shell packages), `scripts/modgraph.sh`, `docs/plans/game-split.md` (the report under `## Measured`), `docs/MAP.md`

- Add `pkgs.cargo-modules` (with a `# scripts/modgraph.sh` comment like its neighbours) and `pkgs.graphviz` (for `sccmap`) to the dev shell's `packages` in `flake.nix`. The locked nixpkgs carries 0.28.0 (checked 2026-12-19), the first with MSRV 1.98, our toolchain; no flake bump.
  Why: cargo-modules builds on rust-analyzer's name resolution, so glob imports, re-exports, `super::` paths and macro-expanded `use`s are edges that a text search over `crate::` misses.
- Write `scripts/modgraph.sh` around `cargo modules dependencies -p game --lib --no-externs --no-sysroot --no-fns --no-traits --no-types --no-owns --layout none`, run once without and once with `--cfg-test` (non-test and test edges), plus `--features testing` for both. It collapses every DOT node `game::<top>::…` to `<top>`, drops self-edges, and counts edges per module pair. Also count each top-level module's lines and test lines (`tests.rs`, `#[cfg(test)]` modules).
  Why: cargo-modules prints DOT on stdout only, one node per item path, and has no aggregation to top-level modules; test edges decide whether tests can move with a module, non-test edges whether the module can.
- If cargo-modules fails on `game` (load error, a macro it can't expand, minutes of runtime), fall back to counting `crate::<module>` and `use crate::{…}` paths with `rg`, and note the failure under `## Measured`.
- Print the strongly connected components of the collapsed non-test graph (`sccmap` over the collapsed DOT; `--acyclic` stops at one cycle and lists no components), condensed, in topological order, each with its total lines and test lines, its inbound edges from outside it (module and count), and whether it names `World`, `&mut GameState` or a `pub(crate)` mutator of `GameState`.
  Why: a component is the smallest unit that can be cut; the seam column shows which cuts would need a command-returning interface.
- List every module's uses of `testkit` and `testing`.
- Time one change with `KACHE_DISABLED=1 cargo test -p game --no-run --timings` after touching a leaf module, and record whether `game/examples` makes cargo build the non-test lib as a second unit.
  Why: if the examples force a second full unit, that is a cheaper win than any cut and the plan reorders.
- Run it and paste the condensed graph (components over 1k lines, and every component with five or fewer inbound edges) under a new `## Measured` section of this plan, with the three cheapest cuts named by inbound edges and lines moved.

Done when: `scripts/modgraph.sh` runs from the repo root and prints the components; `## Measured` holds its output, the timing and the three candidate cuts; `scripts/check.sh --changed` is green; the slice is marked done and committed.

Slices 2 on (shared test support, the first cut, the tooling it needs, further cuts) are written by an Opus design session from `## Measured`; none is dispatched before they exist.

## Out of scope

- Splitting `front` or `gui`.
- Changing any behaviour, save format or content: every cut is proven by the existing tests passing with the same counts.
- Tuning kache or the profile (`opt-level`, incremental): measured and ruled out as the cause.
- Moving tests into `game/tests/` integration tests without a cut: they would need the same `pub` surface and compile as their own units against all of `game`.

## Connections

Exempt: a build-structure plan; no game system's behaviour or mechanism changes.

## Relations

- part_of [[Plans]]
- builds_on [[0001-workspace-and-rendering-seam]]
- builds_on [[0002-command-queue]]
- builds_on [[0037-every-action-is-bracketed]]
