---
permalink: roguelike/plans/content-load
title: content-load
type: plan
status: done
open_slices: 0
---

# Plan: content loads in one phase

Summary: Each kind of content is a `content::Table` its module owns; one `content::Loader` collects the tables asked for, adds what they need and builds each once from one `content::Source` (a directory, or files in memory), so only the source touches the disk, a partial load is possible, and tests share one full load per binary.
As built (2026-12-22, core-free slices 6 and 7): `Loader::all` and `Blueprints::load` are the free functions `assembly::content::{loader, load}`, `Blueprints::from_content` resolves the core only, and each auxiliary module's check runs from the assembly's `CHECKS` list (ADR 0042's superseding note). Paths below, `game/src/blueprint.rs` and `game/src/content.rs`, are now `game/src/base/blueprints.rs` and `game/src/base/content.rs`.
Read first: ADR 0042 (this plan's decisions), ADR 0004 (load-time checks, `BlueprintId`), `game/src/blueprint.rs` (`Blueprints::load`, `load_content`).

## Goal

Content loading today is a hand-ordered chain of about twenty readers in `Blueprints::load_content`, each building its own paths and reading the disk itself (22 sites), and every one of about 118 callers loads all of it. Once this is built, a kind of content is one `Table` impl in its module, the loader orders and builds tables once, `std::fs` on content lives only in `content::Dir`, a test can load a handful of inline files, and the test binaries build the full content once each.

## Decisions

- [decision] **The module is `game::content`** (`game/src/content.rs`, `game/src/content/` if it grows): `Source`, `Dir`, `Files`, `Table`, `Loader`, `Content`.
- [decision] **`Source` is a trait of two methods,** `fn read(&self, path: &str) -> Result<Option<String>, BlueprintError>` (`None`: absent) and `fn list(&self, dir: &str) -> Result<Option<Vec<String>>, BlueprintError>` (the `*.ron` file stems in `dir`, sorted; `None`: no such folder). Paths are relative to the content root, `/`-separated (`"entities"`, `"telling/angles.ron"`).
- [why] Every reader is one of three shapes: a required file, an optional file with a default, a folder of files by stem; these two calls serve all three, and `Files` stays a `BTreeMap<String, String>` (no `HashMap` in `game`, ADR 0005).
- [decision] **Helpers carry the three shapes:** `content::required::<T>(src, path)`, `content::optional::<T>(src, path) -> Option<T>`, `content::folder::<T>(src, dir) -> BTreeMap<String, T>` (empty when the folder is absent), each parsing with `blueprint::ron_options()` and naming the path in `BlueprintError::Io`/`Parse`.
- [decision] **Readers that parse with plain `ron::from_str` today (`discovery`, `spark`, `skill`) move to `ron_options()`;** if a shipped file then fails to parse, keep `ron::from_str` for that one and say so in the report.
- [decision] **`Table` is a trait:** `const NAME: &'static str`, `fn needs() -> &'static [TypeId]` (built with `TypeId::of::<OtherTable>()`), `fn build(src: &dyn Source, got: &Content) -> Result<Self, BlueprintError>`, with `Self: Clone + Send + Sync + 'static`. A table reads what it needs from `got.get::<T>()`.
- [decision] **`Content` is a `BTreeMap<TypeId, Arc<dyn Any + Send + Sync>>`,** cloned cheaply; `get::<T>() -> Option<&T>`; `require::<T>() -> Result<&T, BlueprintError>` (a new `BlueprintError::Missing(&'static str)` naming the table).
- [why] `TypeId` keys need no central enum, so a module adds its table without touching `content`; a `BTreeMap` keeps iteration deterministic.
- [decision] **`Loader`** holds the registered tables in registration order (`register::<T>()`), `want::<T>()` collects requests, `load(src) -> Result<Content, BlueprintError>` adds needs transitively, orders them topologically (ties by registration order), fails on a cycle or an unregistered need before reading anything, and builds each once. `Loader::all()` (slice 2) registers every game table, in today's `load_content` order, and wants them all. `Table::needs()` returns a `Vec<TypeId>` (a `TypeId::of` call is not const); a cycle or an unregistered need is `BlueprintError::Missing`; `Content::get` takes any `Any + Send + Sync` so the loader can read `DamageTypeTable` before it is a `Table`.
- [decision] **Damage types stay a scope, set by the loader:** a table whose `needs()` includes `DamageTypeTable` is built inside `damage_type::scoped` with the loaded table, as `Blueprints::load` does today.
- [decision] **`Blueprints` is built from a full `Content`** by `Blueprints::from_content(&Content)`, which runs today's `with_*` chain and its cross-checks in today's order; `Blueprints::load(&Path)` becomes `Blueprints::from_content(&Loader::all().load(&Dir::new(path))?)`. Its callers don't change.
- [decision] **`telling::Words` and `Traces` read through the source:** `Words`'s optional files and `fragments/<Key>.ron` use `optional`; `Traces` uses `folder` on `telling/traces`; the `data.join("telling").is_dir()` test becomes "`telling/angles.ron` is absent".
- [decision] **Camp is a table that needs dungeons:** `camp::load(data, &Blueprints)` checks entrances against `Blueprints`; it becomes a table reading `camp.ron` (no check), and the check moves into `Blueprints::from_content`, where it runs after `with_dungeons` as now.
- [decision] **An ast-grep rule `content-reads-through-source`** forbids `std::fs::read_to_string`, `fs::read_to_string`, `std::fs::read_dir`, `fs::read_dir`, `.exists()` and `.is_dir()` in `game/src` outside `game/src/content.rs`, `game/src/save.rs` and test modules.
- [decision] **Tests:** `testkit::content()` returns the full `Content` of `testkit::data()`, built once (`OnceLock`) and cloned; `testkit::blueprints()` returns `Blueprints::from_content` of it, also once. `properties.rs`'s own `OnceLock` moves onto it.

## Slices

### 1. The loader and the source — done (development)

Needs: none
Scout: `scripts/item.sh --range load load_content read_dir ron_options BlueprintError game/src/blueprint.rs`; `scripts/item.sh --range scoped game/src/damage_type.rs`
Writes: `game/src/content.rs` (new), `game/src/lib.rs`, `game/src/blueprint.rs` (`BlueprintError::Missing`), `docs/MAP.md`

- Write `game/src/content.rs`: `Source`, `Dir` (`Dir::new(impl Into<PathBuf>)`), `Files` (`Files::new(impl IntoIterator<Item = (&str, &str)>)`), the helpers `required`, `optional`, `folder`, `Table`, `Content`, `Loader` (without `Loader::all()`), as `## Decisions` says.
- Add `BlueprintError::Missing(&'static str)` and its `Display` line.
- Test in `content.rs`, on `Files` only: a table built once when two others need it (a counter in the test table); needs built before the table that needs them; a cycle refused before any `read` (a `Source` that panics on read); an unregistered need refused; `optional` of an absent file is `None`, `required` of one is `Io` naming the path; `folder` returns stems in order and skips non-`.ron` names; a partial load holds only what was wanted and its needs.
- `Dir`: one test reading a file and listing a folder of a temp directory under `std::env::temp_dir()` named by the test.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. Every reader becomes a table — done (development)

Needs: 1
Scout: `ast-grep run -l rust -p 'std::fs::read_to_string($P)' game/src`; `ast-grep run -l rust -p 'fs::read_to_string($P)' game/src`; `ast-grep run -l rust -p 'std::fs::read_dir($P)' game/src`; `ast-grep run -l rust -p 'fs::read_dir($P)' game/src`; `ast-grep run -l rust -p '$X.exists()' game/src`; `ast-grep run -l rust -p '$X.is_dir()' game/src`; `scripts/item.sh --range load_content game/src/blueprint.rs`
Writes: `game/src/{skill,damage_type,discovery,spark,thought,explain,tiles,origin,phase,dungeon,rarity,vault,legacy,reason,hint,means,craft,find,camp,blueprint}.rs`, `game/src/telling/{words,traces}.rs`, `game/src/content.rs`, `ast-grep/rules/content-reads-through-source.yml`, `ast-grep/tests/content-reads-through-source-test.yml`, `docs/MAP.md`

- In each module the Scout lists, replace its `read`/`load`/`read_dir` with a `Table` impl over the helpers, keeping its checks (`check(&…)`, `Rarities::new`, `Hints::new`, craft's "listed twice") inside `build`. The scout's 20 `read_to_string` sites, 3 `read_dir` sites and 8 `exists`/`is_dir` sites are the whole list; `craft.rs:2373` and `tiles.rs:124` are tests, leave them.
- Entities (`Blueprints::read_dir`) become a table of raw blueprints (`folder` on `entities`); `resolve_with` stays in `from_content`.
- Write `Loader::all()` and `Blueprints::from_content`, following `load_content`'s order; make `Blueprints::load` call them. Delete `load_content`.
- Add the ast-grep rule from `## Decisions`.
  Why: a reader that goes back to `std::fs` silently breaks `Files`-backed tests and partial loads.
- If a module's existing tests call its old `read(path)`, point them at `Dir` + the table, or at `Files` if they wrote a temp file.

Done when: `ast-grep run` of each Scout pattern finds nothing in `game/src` outside `content.rs`, `save.rs` and tests; every existing test passes unchanged in meaning; `scripts/check.sh --changed` and `scripts/check.sh full` (the nudge) are green; the slice is marked done and committed.

### 3. Tests share one load — done (mechanical)

Needs: 2
Scout: `scripts/item.sh --range data blueprints game/src/testkit.rs game/src/properties.rs`; `ast-grep run -l rust -p 'Blueprints::load(&crate::testkit::data())' game/src`; `ast-grep run -l rust -p 'Blueprints::load(&testkit::data())' game/src`; `ast-grep run -l rust -p 'Blueprints::load($P)' game/src`
Writes: `game/src/testkit.rs`, `game/src/properties.rs`, every file the second and third Scout queries list, `docs/MAP.md`

- Add `testkit::content()` and `testkit::blueprints()` as `## Decisions` says.
- Rewrite every `Blueprints::load(&crate::testkit::data()).unwrap()` (and the `testkit::data()` spelling) in `game/src` tests to `crate::testkit::blueprints()` with one ast-grep rewrite per spelling.
- Replace `properties.rs`'s `blueprints()` body with `crate::testkit::blueprints().with_camp(None)`.
- Leave `Blueprints::load` calls on other paths (fixtures, temp dirs) as they are.

Done when: the second and third Scout queries find no `Blueprints::load` of `testkit::data()` in `game/src`; `cargo test -p game` passes; `scripts/check.sh --changed` and `scripts/check.sh full` are green; the slice is marked done and committed.

## Out of scope

- Loading during play (ADR 0042: revisit with an id scheme that survives it).
- Parsing tables on threads.
- `front`, `gui`, `bench` and `rq` loading (they keep `Blueprints::load`; sharing a load in `front`/`gui` tests is a follow-up).
- Changing what any file holds or its format.

## Connections

Exempt: infrastructure under every system's content; changes how content is read, not what any system does with it.

## Relations

- part_of [[Plans]]
- builds_on [[0042-content-loads-in-one-phase]]
- builds_on [[0004-data-driven-blueprints]]
- relates_to [[content-free-tests]]
