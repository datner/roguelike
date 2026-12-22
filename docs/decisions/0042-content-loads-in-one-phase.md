---
permalink: roguelike/decisions/0042-content-loads-in-one-phase
title: 0042-content-loads-in-one-phase
type: adr
status: accepted
---

# 0042 — Content loads in one phase, from one source

Date: 2026-12-13

## Context
`Blueprints::load(&Path)` calls some twenty readers by hand, in an order that encodes their dependencies, and each one builds its own paths and touches the disk itself (22 sites in `game`). Every caller pays for all of the content: about 118 call sites, most of them tests, each load 7.7 ms today (2 ms reading, the rest parsing and building). That cost grows with content times callers, a new kind of content is another reader and another link in the chain, and a test cannot say which files it depends on. The owner (2026-12-13): load each file once, in a startup phase that collects what is asked for and runs it as a batch; support loading part of the content now, so it never has to be hacked in later; for now everything loads at startup.

## Decision
- [decision] **A content table per kind.** Each kind of content (skills, damage types, entities, dungeons, crafting, the telling's words…) is a type implementing `content::Table`: its name, the tables it needs, and how it builds itself from a `Source` and the tables it needs. A module owns its table; `Blueprints` no longer knows file names.
- [decision] **One load phase.** A `content::Loader` collects requests for tables, adds what they need, orders them (dependencies first, ties by registration order) and builds each exactly once. A cycle or a request for a table nobody registered fails before anything is read.
- [why] The order `load_content` keeps by hand becomes data that is checked, and a table is built once however many others need it.
- [decision] **One source touches the disk.** `content::Source` reads a file and lists a folder, relative to the content root, saying "absent" without an error. `Dir` backs it with a directory (the game, the bench, `rq`, the nudge's copy); `Files` with an in-memory map of path to text (tests). No other code in `game` calls `std::fs` on content; an ast-grep rule enforces it.
- [decision] **Partial loads are built in, full loads are what runs.** A load names the tables it wants and gets a `Content` holding only those and what they need; `Content::get::<T>()` is `Option<&T>`. `Blueprints` is built from a full load only, so no `Blueprints` is ever half-initialized and every ADR 0004 cross-check still runs at startup. The game, `front`, `gui`, the bench and `rq` load everything at startup.
- [why] Loading on first use during play would move a content error from launch to three floors in, and `BlueprintId`s are numbered over all blueprints (ADR 0004), so a blueprint loaded later would renumber them.
- [decision] **Tests share one full load per binary.** `testkit` builds the full `Content` from `testkit::data()` once (`OnceLock`) and clones it; a loader test builds a `Files` source of the few files it is about.

## Consequences
- A new kind of content is one `Table` impl in its module, registered once; nothing else changes.
- Loader errors (a missing required file, a bad entry, an unknown name) are tested on a few inline files, not on the shipped `data/` or temporary directories.
- `Blueprints::load(&Path)` keeps its signature as `Dir` plus a full load, so callers outside `game` don't change. (Superseded: it is `assembly::content::load(&Path)` now, below.)
- Parsing independent tables on threads is possible (the order is fixed by the loader, not by which finishes first) and left until content is big enough to need it.
- Revisit loading during play only alongside an id scheme that survives it (ADR 0004's `BlueprintId`).

## Superseding note (2026-12-22, docs/plans/core-free.md slice 6)
- [decision] **The auxiliary tables live in `Content` inside `Blueprints`.** `Blueprints` keeps the resolved entities and the core tables as fields, and holds the rest in `tables: Content`, read by `Blueprints::table::<T>()`. Each auxiliary module reads its own through a free function over `&Blueprints` (`craft::recipe_defs`, `discovery::discoveries`, `spark::sparks`, `thought::thoughts`, `explain::explanations`), returning its own empty value when the table is absent.
- [decision] **The assembly holds the list.** The full loader (`assembly::content::loader()`, once `Loader::all()`) and the ordered list of auxiliary checks live in `game/src/assembly/content.rs`. `Blueprints::from_content` resolves the core only; `assembly::content::load(&Path)` (once `Blueprints::load`) runs it, then each module's `check`, `install` or `install_*` step (`CHECKS`) in the listed order, under the damage-type table. Both are free functions, not inherent impls, so the assembly adds no orphan impl to a core type. A test that builds a `Blueprints` from `Content` goes through `assembly::content::from_content` (as `testkit::blueprints()` does).
- [why] The core names no auxiliary module, so it can be lifted into its own crate; the list of tables stays one closed, explicit list, now in the top layer that names every system.

## Relations
- part_of [[Decisions]]
- relates_to [[0004-data-driven-blueprints]]
- relates_to [[0005-rng-streams]]
- builds_on [[content-load]]
