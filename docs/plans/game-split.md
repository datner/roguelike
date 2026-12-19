---
permalink: roguelike/plans/game-split
title: game-split
type: plan
status: open
open_slices: 2
---

# Plan: game-split

Summary: `game` becomes a core crate plus crates cut from it along measured lines, so a one-line change rebuilds and tests only the unit it lives in, only commands still mutate the world, and a checked line budget per crate keeps any of them from growing back into one slow unit.

Read first: `docs/decisions/0001-workspace-and-rendering-seam.md`, `docs/decisions/0002-command-queue.md`, `docs/decisions/0037-every-action-is-bracketed.md`, `game/CLAUDE.md`, `game/Cargo.toml` (the `testing` feature), `game/src/lib.rs` (the module list, `testing`, `testkit`), `scripts/check.sh` (`--changed`'s scoping, `boundary`).

## Goal

A one-line change to `game` rebuilds its test binary in 58 to 60 s with kache off (measured 2026-12-19). Opt-level 0 and 1 both take about 59 s and incremental makes no difference, so the time is rustc's front end over one compilation unit of about 80k lines and 1339 tests, not codegen. Every `cargo test -p game`, every `check.sh --changed` and every builder's test run pays it; with kache on it showed 16 s (`worth.rs`) and 54 s (T73's camp files), the gap probably the cache.

After this plan, an edit inside a cut crate rebuilds that crate's test binary alone, and `game`'s own binary is smaller by every line and test moved out. Where to cut is not guessed: slice 1 measures which modules depend on which, and the cut slices are written from that report.

## Decisions

- [decision] **The first cut is `game-core`; systems are lifted off it after.** Slice 1 sorts every item into kernel (bracket, queue, time, rngs, grids, loading, `World`/`GameState`, and the traits below), system (a system's types and rules together), and assembly (the closed lists and their exhaustive matches, registrations, `with_map`); `game-core` is drawn first from the kernel.
- [why] Systems can only depend on a core that exists; cutting a system first would make it depend on all of `game`, which is the web this plan rules out.
- [decision] **Within that, take the system with the fewest crossings first.** A module set is a candidate when its inbound edges from the rest of `game` are few enough to invert (a trait, a registry, or moving the caller with it).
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
- [decision] **A crate's size is checked, so `game` never grows back into one unit.** A `units` step in `check.sh` counts each workspace crate's Rust lines, tests included, against a budget in `scripts/units.tsv` (one `crate<TAB>max_lines<TAB>why` line each) and fails a crate over it, naming the crate, its lines, the budget and its three largest top-level modules. It runs in `lint` and in `--changed` whenever a crate's Rust changed.
- [why] `game` reached 80k lines one slice at a time and nothing said so until a rebuild took a minute. Lines are the proxy because rebuild time is the front end's, which scales with a unit's source (59 s for 80k lines: about 0.75 s per thousand), and a line count is deterministic where a timing is not.
- [decision] **The default budget is 20k lines, about 15 s of front end with kache off**; a crate over it in `units.tsv` carries its own number and a `why` naming the slice that brings it under. Raising a budget is the owner's call, asked in the slice that would cross it.
- [why] A budget anyone may raise is no budget; asking costs one question, a split later costs a plan like this one. 15 s keeps a builder's test loop short enough that a slice's checks are not most of its time.
- [decision] **A new game system lands in its own crate, or names the crate it joins and why.** A game-system plan gets a `Crate:` line after `Read first:` (`Crate: game-camp (new)` or `Crate: game (core: it is read by the bracket)`), and `scripts/plans.sh --lint` refuses an open plan without one.
- [why] The cheap time to draw a boundary is before the code exists: a new crate costs a `Cargo.toml`, a cut later costs moving files, `pub(crate)` turned `pub` and every open slice blocked. The line makes the choice explicit in the design session, where Opus is already deciding the seams.
- [decision] **The closed lists stay closed, each in one file, and dispatch statically to traits.** `Command`, the component list, `Blueprints`' families, `Rngs`' streams and the event registrations stay enums, macro lists and struct fields that name every system, matched exhaustively. Each variant's payload implements a kernel trait (`Apply` for commands, the component and blueprint-family traits below), and the enum's impl of that trait is one `match` calling each payload's. No runtime registry: no `TypeId` map, no `inventory`, no `Box<dyn …>` a system inserts at startup.
- [why] Owner, 2026-12-19: the lists are closed on purpose (a missing arm is a compile error, where a registry makes it a runtime `panic!` or a lost component; one file names every system for an agent reading text), and he likes trait-based systems. Static dispatch through a closed enum keeps both: a variant with no arm fails to compile, a payload with no impl fails to compile, and the enum is still the index.
- [decision] **Split by system, with the traits at the bottom and the closed lists at the top.** Three layers, dependencies down only:
  - `game-core` (layer 0): the kernel. `World`, `GameState`, the bracket and queue, time, rngs, grids, the content loader, the event bus, and the traits every system implements (`Apply`, a component trait carrying its save and blueprint hooks, a blueprint-family trait for loading). It names no system: it reaches commands and components only through those traits (generic or a type parameter on `GameState`, decided in the first cut from slice 1's measure).
  - system crates (layer 1: `game-camp`, `game-combat`, …): each system's own types (its command payloads, components, blueprint family, events) and its rules, implementing core's traits for its own types; the orphan rule allows that because the types are local.
  - `game` (layer 9): the assembly. The closed lists (`Command`, the component list, `Blueprints`, the event registrations, `with_map`), each naming the systems' types, and their one-`match` trait impls. The only game crate `front`, `gui`, `bench` and `camplab` may name.
- [why] A change to a system, its types included, rebuilds that crate and the thin assembly, never core or the other systems; only a change to a kernel trait rebuilds everything. Each system reads as its types plus its impls, and the assembly's lists stay the one file that names them all. Cargo refuses crate cycles; what the layers rule out is a web of system crates calling each other.
- [decision] **The save system may be rebuilt to fit this.** Saves need not load across this plan (owner, 2026-12-19: not yet a phase where it matters); the cut that moves components replaces `saved_components!` with whatever the component trait makes simplest (each component's own (de)serialiser, the assembly's list choosing by tag) and bumps `SAVE_VERSION` without a migration.
- [why] Keeping the byte format would pin the component list's order and shape in core; freeing it lets the list live in the assembly with the rest.
- [decision] **A type a closed list names lives in its system's crate; a type two systems share moves into `game-core` only if it is data with no system's rules.** `Rngs`' streams and the `Blueprints` families shared by several systems are judged case by case in the cut slice.
- [why] Core holding only the kernel and shared data is what keeps it small; slice 1 measures how many types are shared.
- [decision] **Every crate has a layer number in `units.tsv`; a workspace dependency must go to a strictly lower layer and be listed.** The `units` step reads `cargo metadata` and checks normal, build and dev dependencies alike. Core 0, systems 1 (a system that needs another goes to 2, listed, with a `why`), assembly 9, frontends and tools 10.
- [why] A layer number makes a cycle impossible by construction and makes a sibling edge a visible, reviewed line. Dev-dependencies are checked because cargo allows a dev-dependency cycle (`game-core`'s tests using `game-camp`), which compiles the kernel twice and hides the coupling in tests.
- [decision] **Two systems talk through core, not to each other.** When system A needs system B's rule, the first choice is a command or event B handles (the assembly's match routes it); the second is a shared data type moved down into `game-core`, with no rule of B's in it; a listed layer-2 dependency is the last, with its `why`.
- [why] Each step down that list adds coupling. Core's budget is lower than a system's, so moving code into it is a cost the slice weighs, not an escape hatch.
- [decision] **A system crate's tests load only the kernel and that system.** `game-testkit` (layer 1, dev-dependency only) builds a `GameState` from a list of systems the test names and loads only their content; a test that needs two systems names both, and lives in the higher one or in the assembly.
- [why] A testkit that loads the whole game would depend on the assembly and put the dev-dependency cycle back. A test that needs every system is an assembly test and runs at the assembly's cost, which is honest.
- [decision] **`docs/MAP.md` stays one line per file, grouped by crate in layer order, and names the closed lists.** `scripts/map.sh` takes its crate list from `scripts/units.tsv` (layer order, then name) instead of its hard-coded `game front gui bench`, heads each crate's section with its layer and one-line role from the tsv's `why`, and lists `game-core` first. Under `game`'s (the assembly's) heading it names the files holding the closed lists (`Command`, the component list, `Blueprints`, `Rngs`, the registrations), marked as the index of every system, and under `game-core`'s it names the traits a system implements.
- [why] MAP is in every session's context and grows with files, not items, so the split adds only a few crate headings and changes paths; its size stays what it is. Layer order means an agent reads the kernel's traits before the systems that implement them and can tell from the heading which way a dependency may point. Naming the closed-list files keeps what the owner values in them: one text file that lists every system, found from the map without a search.
- [decision] **The module graph stays measurable.** `scripts/modgraph.sh` (slice 1) is kept, takes a crate name, and the gate's report records each crate's largest component; the ADR that records this plan's crate structure names it as the tool to run before a cut.
- [why] The next time a crate nears its budget, the measurement this plan needed is one command, not a slice.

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
- Sort each top-level module's lines into kernel, system (naming which) and assembly (the exhaustive matches in `command/apply.rs`, the registrations in `state/mod.rs`, `content.rs`'s table list, `with_components!` and the save macros). For each closed list, report every kernel site that names a concrete variant or component today (the bracket, time, `fov`, `GameState`'s fields), and every type named by two or more systems.
  Why: the kernel's size decides whether the split pays (it must come in well under 20k); the kernel's concrete sites are what the first cut turns into trait calls; the shared types are what core must hold.
- Time one change with `KACHE_DISABLED=1 cargo test -p game --no-run --timings` after touching a leaf module, and record whether `game/examples` makes cargo build the non-test lib as a second unit.
  Why: if the examples force a second full unit, that is a cheaper win than any cut and the plan reorders.
- Run it and paste the condensed graph (components over 1k lines, and every component with five or fewer inbound edges) under a new `## Measured` section of this plan, with the kernel's proposed module list and size, the closed lists to invert, and the three cheapest system cuts after it named by inbound edges and lines moved.

Done when: `scripts/modgraph.sh` runs from the repo root and prints the components; `## Measured` holds its output, the timing, the kernel proposal, the closed lists and the three candidate system cuts; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 2. Guard the size and the layers — open (development)

Needs: 1

Scout: `rg -n '^STEPS=|\[lint\]=|steps\+=\(fmt clippy|^run boundary' scripts/check.sh`, `rg -n 'Writes: ' scripts/plans.sh`, `rg -n '^Summary:|^Read first:' docs/plans/README.md`, `rg -n '^## ' game/CLAUDE.md`

Writes: `scripts/units.sh`, `scripts/units.tsv`, `scripts/check.sh`, `scripts/plans.sh`, `docs/plans/README.md` (Format, the `Crate:` line), `docs/decisions/00NN-crates-have-a-size-budget.md`, `docs/decisions/README.md`, `scripts/map.sh`, `scripts/item.sh`, `CLAUDE.md` (Layout), `game/CLAUDE.md`, `docs/MAP.md`

- Write `scripts/units.sh`: for each workspace member, count Rust lines under `<crate>/src` (tests included, blank lines and comments too: the front end reads them) and compare with `scripts/units.tsv`; then read `cargo metadata --no-deps --format-version 1` and, for each member's workspace dependency of any kind (normal, build, dev), fail if it is not in the `deps` column or its layer is not strictly lower; also fail if a layer-10 crate names any workspace crate but `game` and other layer-10 tools listed. Print one line per failure; exit 1 on any.
- Write `scripts/units.tsv` with columns `crate`, `layer`, `max_lines`, `deps`, `why`: every current member at the 20k default (`game` layer 9, `front`, `gui`, `bench`, `rq`, `camplab` layer 10), except `game` at its current count rounded up to the next thousand, its `why` reading `over budget: cut by game-split`.
  Why: the check must pass the day it lands, and `game`'s row must not let it grow while the cuts are written.
- Add `units` to `STEPS` and `lint` in `check.sh`, and to `--changed`'s steps whenever a crate's Rust changed; add a self-test like the other steps' (fixture tsvs that must fail: a budget of 1; a dependency on an equal layer; an unlisted dependency).
- Add the `Crate:` line to `docs/plans/README.md`'s Format and Template, and make `scripts/plans.sh --lint` refuse an open plan that has a `## Connections` list (a game-system plan) and no `Crate:` line. Exempt plans are skipped.
  Why: open plans written before this slice get the line from the main session when it next touches them; `--lint` names them.
- Write the ADR: `game` is split into a core and crates on it; the closed lists stay closed in the assembly and dispatch statically to kernel traits; each system crate holds its types and their impls; no runtime registry; the strict-lower rule; systems talk through core first; each crate has a line budget in `units.tsv` (default 20k), raised only by the owner; new systems declare their crate; layering is listed and checked; `scripts/modgraph.sh` is the measurement before a cut. Link it from `docs/decisions/README.md`.
- Make `scripts/map.sh` read its crate list and section headings from `units.tsv` in layer order (the module index and `--sigs`' default alike), and do the same for `scripts/item.sh`'s default crate list; regenerate `docs/MAP.md`.
  Why: every later cut then adds its crate to MAP, item lookups and the check by adding one tsv row, instead of editing three scripts.
- Add a line to CLAUDE.md's Layout and `game/CLAUDE.md`'s Module rules naming `units.tsv` and the `Crate:` line.

Done when: `scripts/check.sh units` passes on main and fails on each fixture; `scripts/plans.sh --lint` names every open game-system plan lacking `Crate:`; the ADR exists and `scripts/check.sh --changed` is green; the slice is marked done and committed.

Slices 3 on (shared test support, the first cut, the tooling it needs, further cuts until `game` is under its budget) are written by an Opus design session from `## Measured`; none is dispatched before they exist. Each cut lowers `game`'s row in `units.tsv` to its new count, so the budget only ratchets down.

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
