---
title: core-free
permalink: roguelike/plans/core-free
type: plan
status: done
open_slices: 0
---

# Plan: core-free
Summary: The files that will make `game-core` (the kernel, the closed lists with `Command`, the verbs' payloads, and the body, space and words vocabulary, listed in `scripts/core.txt`) name nothing outside that set, checked by `scripts/systems.py --core`, so the next plan can move them into a crate without one compile error from a missing system.
Read first: `docs/briefs/system-hierarchy.md` (Kernel, measured per file; Tiers by what each system is), `docs/decisions/0046-game-crates-and-layers.md`, `docs/decisions/0047-part-access-and-mutation.md`, `docs/decisions/0042-content-loads-in-one-phase.md`, `scripts/systems.py`'s docstring.

## Goal

`game/src/base` was meant to be the core, but it names auxiliary systems everywhere. Measured 2026-12-22 (`scripts/systems.py --uses`, every resolved non-test use), the 64 files of `scripts/core.txt` make 158 distinct uses (a core file and the outside symbol it names) of 22 outside files. They fall into five groups:

- **The loaders**, the bulk: `blueprints.rs` and `content.rs` hold and check every auxiliary table (crafting, discoveries, sparks, thoughts, explanations, dungeons, camp, settlement, phases, origins, legacy, telling words, hints, vaults, finds).
- **Component and save vocabulary filed outside core.** `entity.rs` and `save.rs` name telling's `Ledger`, `Bar`, `Deepest` and `Epitaph`, spark's `SparkEntry`, technique's `RiderDef`, `TechniqueDef`, `Names` and `Missing`, and style's `StyleDef`.
- **Growth and equipping call rules above them.** `skill_book.rs` calls `style::{following, thriving, invent_resolve}`, `phase::attuning` and `discovery::inspire_resolve`; `turn.rs` calls `style::following`; `equipment.rs` calls `style::unmet_followed` and `hint`.
- **The state holds auxiliary data:** `CampLayout` (camp), and vault's `Placed`, through `state/mod.rs` and `resolve.rs`.
- **Small misfiled items:** `dungeon::Amount` (from `zone.rs`), `craft::MAX_SLOTS` (from `input.rs`, `verbs.rs`), `vault::Vault` in `dive::Stamp`.

After this plan `scripts/systems.py --core` prints 0 uses, and `check.sh` keeps it there. Moving the files into a crate is the next plan.

## Decisions

**The core set**

- [decision] **The core is the files listed in `scripts/core.txt`.** They are the kernel (state, queue, bracket, clock, rngs, map, entities, spawning, holding, content loading, save), the closed lists (`Command`, the component list, `Blueprints`), every verb's payload, and the body, space and words vocabulary: skill growth, damage types, health, damage, effects, blow, means, reasons, tiles, walls, sight, flight, the player's place, grammar and fx.
- [why] It is the brief's tiers (Kernel; Core, body, space, words) cut at the file level `systems.py` measures. A slice that adds a file to the core adds it to `core.txt` in the same commit.
- [decision] **`Command` and the component list stay closed and stay in the core** (owner, 2026-12-22). A component's or a verb's type is vocabulary and goes in the core with what its fields name; its rules go elsewhere.
- [why] Qud's scale suggests at most about 160 commands, and once a verb or a part exists, later edits are to rules in other crates. This keeps memory's "Closed lists stay closed" with no exception.
- [decision] **Measure: `scripts/systems.py --core`.** It lists every distinct (core file, outside symbol) pair from `--uses`: a non-test use in a `core.txt` file of a symbol defined in a `game/src` file not in `core.txt`. `--core-max N` prints `core: <n> uses (allowed N)` and exits 1 above N. `check.sh` runs it as step `core`, with N at 158 when the plan was written, and 0 since slice 8.
- [why] It counts what a crate cut sees: functions, consts and variants, not only types. `--all` showed the type-only count missing 201 edges. The bound stays put while slices 2 to 7 run in parallel, so they don't all conflict in `check.sh` (untangle's ratchet, the same reason).
- [decision] **No re-export inside a core file keeps an old path.** A moved item's old home outside the core may re-export it (`pub use`) for callers outside the core.
- [why] The measure resolves a use to the item's definition, so a `pub use` in a core file is still a use of the outside module.

**How each group is fixed**

- [decision] **Misfiled data moves into the core, with what its fields name, transitively.** Inherent methods move with a type only when they name nothing outside the core; otherwise they become free functions in the old module.
- [decision] **Calls from core rules into higher rules become hooks.** `Routing` (`base/command/bracket.rs`), which the assembly already hands to the state as `ROUTING`, gains a `Hooks` struct of plain `fn` pointers. The core calls `(state.routing.hooks.x)(…)` exactly where it calls the rule today, and the assembly fills `Hooks` with the existing functions.
- [why] A hook keeps the call at the same point in the resolution, so no order and no number changes. Two other fixes were weighed. A Consider would make growth an event, which changes who is asked and in what order. Pushing a command would move style invention and inspiration after the action. Both change behaviour, and this plan changes none. (The brief's "becomes a Consider" for growth's modifiers is overruled here for that reason.)
- [decision] **Auxiliary tables leave `Blueprints`' fields for its `Content`.** `Blueprints` keeps the resolved entity blueprints and the core tables: skills, damage types, means, reasons, tiles and rarities. It gains `tables: Content`, the type-keyed table store `content.rs` already has (ADR 0042), with `pub fn table<T: Table>(&self) -> Option<&T>`. Each auxiliary module offers its readers as free functions over `&Blueprints` (`craft::recipe_defs(&blueprints)`), returning its own empty value when the table is absent, as `Blueprints::default()` does today.
- [decision] **`Loader::all()` moves to the assembly (`game/src/assembly/content.rs`, as the free `loader()`, with `Blueprints::load` as the free `load`: an inherent impl there would be an orphan), and so does the list of cross-table checks.** Each auxiliary module owns its `check(&mut Blueprints, &Content) -> Result<(), BlueprintError>`, moved out of `Blueprints::from_content`, `resolve_with` and `with_crafting`. The assembly runs them in one listed order after the core resolves.
- [why] The list of every table is a closed list, and it stays closed: one explicit list in one file, now in the top crate. Lookup by type was already how `Content` works, and a table missing from the list is still a load error (`BlueprintError::Missing`) that every test loading `data/` hits. The `inventory` crate could replace the hand-written list (Follow-ups); this plan doesn't adopt it.
- [decision] **Auxiliary state a game is given leaves the state's fields for a type-keyed slot.** `GameState` gains `given: Content` ("what the lineage gives a game, by type; never saved"), and `Content` gains `pub fn insert<T: Any + Send + Sync>(&mut self, value: T)`. `CampLayout` goes there: `camp::set_layout(state, layout)` replaces `GameState::set_camp_layout`, and dive reads `state.given.get::<CampLayout>()`.
- [why] The camp layout is camp's, and camp is auxiliary; camp-growth is reshaping it now. Without a slot, the core would have to name camp's types or change whenever camp does. It is set once and read once and never saved, which is exactly what `Content` already models.
- [decision] **Behaviour doesn't change.** No test changes what it asserts, no number moves, saves load byte for byte, and `balance` is not run.
- [why] Every slice moves code, moves storage, or routes an existing call through a pointer.

## Slices

### 1. The core ratchet — done (mechanical)

Needs: none
Task: T137
Scout: `rg -n "def main|def raw_uses|--uses|--types|--cycles" scripts/systems.py`, `rg -n "^run cycles|STEPS=|\[lint\]=|hit '\^scripts/'|hit '\^game/'" scripts/check.sh`, `rg -n "\"cycles\"" .pi/extensions/project-check.ts`
Writes: `scripts/systems.py`, `scripts/check.sh`, `.pi/extensions/project-check.ts`

- In `scripts/systems.py`, add `--core` and `--core-max N`, run before `load()` like `--uses`.
  - Read `scripts/core.txt`, skipping `#` lines and blank lines: paths relative to `game/src`.
  - Walk the same rows `raw_uses` prints (refactor it to yield rows, printing them only for `--uses`). Keep the rows whose user file is in the set and whose defining file is not, and whose defining file is under `game/src` (no `../`).
  - Print each distinct `(user file, symbol)` as `user<TAB>symbol<TAB>defining file`, sorted, then `core: <n> uses`.
  - With `--core-max N`, print only `core: <n> uses (allowed N)` and exit 1 when n > N.
  - Add both flags to the docstring.
- In `scripts/check.sh`, add step `core` after `cycles`: `run core scripts/systems.py --core-max 158`. Add it wherever `cycles` appears (`STEPS`, the `lint` group, the `--changed` triggers for `game/src/` and `scripts/`).
- Add `"core"` to the step enum in `.pi/extensions/project-check.ts`, next to `"cycles"`.
- Run `scripts/systems.py --core-max 158` (exit 0) and `scripts/systems.py --core-max 157` (exit 1). If the count is not 158, use the count printed in both places and say so in the hand-back.

Done when: both runs exit as stated, `scripts/check.sh --changed` is green and runs `core`, the slice is marked done and committed.

### 2. Small misfiled items move down — done (mechanical)

Needs: 1
Task: T138
Scout: `scripts/item.sh --range Amount MAX_SLOTS Stamp Placed Thing FindRoll`, `rg -n "Amount\b" game/src --glob '!**/tests*'`, `rg -n "MAX_SLOTS|dive::Stamp|Stamp \{|vault::Placed|vault::Thing|FindRoll" game/src`
Writes: `game/src/base/curve.rs` (new), `game/src/base/floor.rs` (new), `game/src/base/mod.rs`, `game/src/base/dungeon.rs`, `game/src/base/zone.rs`, `game/src/base/craft.rs`, `game/src/base/input.rs`, `game/src/base/verbs.rs`, `game/src/base/dive.rs`, `game/src/base/vault.rs`, `game/src/base/find.rs`, `game/src/base/state/mod.rs`, `game/src/base/resolve.rs`, the files the Scout lists for `Stamp`, `scripts/core.txt`, `docs/MAP.md`

- Move `Amount` with its `Default`, inherent and `From<u32>` impls from `base/dungeon.rs` to the new `base/curve.rs`, under the doc "A number by floor". `dungeon.rs` gets `pub use crate::base::curve::Amount;`, and `zone.rs` imports it from `curve`.
- Move `MAX_SLOTS` from `base/craft.rs` to `base/input.rs`. `craft.rs` re-exports it, and `verbs.rs` imports it from `input`.
- Move `Stamp` from `base/dive.rs` to `base/vault.rs`, and rewrite its users to `vault::Stamp`. Leave no re-export in `dive.rs`.
- Move vault's `Placed` and `Thing`, and find's `FindRoll`, to the new `base/floor.rs` ("what is laid on this floor, as saved"), each with its derives and serde attributes unchanged. `vault.rs` and `find.rs` re-export them. `state/mod.rs` and `resolve.rs` name them from `floor`.
- Add `base/curve.rs` and `base/floor.rs` to `scripts/core.txt`, and `pub mod curve; pub mod floor;` to `base/mod.rs`.
  Why: each is data with no rule above it, so moving it removes the use with no other change.

Done when: `scripts/systems.py --core` lists no use from `base/zone.rs`, `base/input.rs`, `base/verbs.rs` or `base/dive.rs`, and none of `Placed`, `Thing` or `FindRoll` from `base/state/mod.rs` or `base/resolve.rs`; `cargo test -p game` passes; the check is green; the slice is marked done and committed.

### 3. Component and save vocabulary into the core — done (development)

Needs: 1
Task: T139
Scout: `scripts/systems.py --core`, `scripts/item.sh --range Ledger Bar Deepest Epitaph SparkEntry SparkGrant Requirement RiderDef StyleDef TechniqueDef Names Missing DeathView`, `rg -n "^pub (struct|enum)|^pub\(crate\) (struct|enum)" game/src/base/telling/facts.rs game/src/base/telling/tell.rs game/src/base/telling/ledger.rs game/src/base/technique/defs.rs`
Writes: `game/src/base/telling/record.rs` (new), `game/src/base/telling/mod.rs`, `game/src/base/telling/ledger.rs`, `game/src/base/telling/epitaph.rs`, `game/src/base/telling/facts.rs`, `game/src/base/telling/tell.rs`, `game/src/base/spark.rs`, `game/src/base/discovery.rs`, `game/src/base/style.rs`, `game/src/base/style_def.rs` (new), `game/src/base/technique/defs.rs`, `game/src/base/mod.rs`, `game/src/base/entity.rs`, `game/src/base/save.rs`, `game/src/base/blueprints.rs` (imports only), `scripts/core.txt`, `docs/MAP.md`

- Move every type `base/entity.rs` and `base/save.rs` name outside the core (the Scout's `--core` rows from those two files) into core files, by the data rule in Decisions: the type, then every type its fields name outside the core, transitively, each with its derives and serde attributes.
  - Telling's types (`Ledger`, `Bar`, `Deepest`, `Epitaph`, and what they hold: `Exchange`, `FightStart`, `Wear`, `About`, `Facts`, `Weighed`, `Fact`, `Speaker`, `Know`, `State`, `Key`, and so on) go to the new `base/telling/record.rs`. `telling/mod.rs` re-exports them from there, so telling's own paths stay.
  - `SparkEntry`, `SparkGrant` and discovery's `Requirement` go to `base/spark.rs`'s core half; if `spark.rs` must stay auxiliary, put them in `base/skill.rs`.
  - `technique/defs.rs` joins the core whole if, after the move, it names nothing outside the core. Otherwise, move its data types and leave its resolving functions where they are, as free functions.
  - `StyleDef` and its `of` and `resolve` go to the new `base/style_def.rs`; `style.rs` re-exports it.
- Inherent methods that need telling's or style's rules (`Epitaph::tell`, `Facts::add` if it reads a telling const) stay behind as free functions in the old module. Rewrite their callers (`epitaph.tell(words)` becomes `epitaph::tell(&epitaph, words)`).
- Add `base/view.rs` (`DeathView`, whose `facts` is now core) and each new core file to `scripts/core.txt`.
- No test changes its assertions; a test that moves only to compile says so in the hand-back.

Done when: `scripts/systems.py --core` lists no use from `base/entity.rs`, `base/save.rs` or `base/view.rs`, a save written before the slice loads after it (`cargo test -p game save` passes), `cargo test -p game` passes, the check is green, the slice is marked done and committed.

### 4. Growth and equipping call through hooks — done (development)

Needs: 3
Task: T140
Scout: `scripts/item.sh --range Routing ROUTING following thriving invent_resolve attuning inspire_resolve unmet_followed`, `rg -n "style::|phase::|discovery::|hint::" game/src/base/skill_book.rs game/src/base/turn.rs game/src/base/equipment.rs`, `rg -n "Routing \{|ROUTING" game/src`
Writes: `game/src/base/command/bracket.rs`, `game/src/base/skill_book.rs`, `game/src/base/turn.rs`, `game/src/base/equipment.rs`, `game/src/assembly/route.rs`, `game/src/style.rs` (if a wrapper is needed), `docs/MAP.md`

- Add to `base/command/bracket.rs`, beside `Routing`, a `pub struct Hooks`: one `pub` field per call the Scout's `rg` finds in `skill_book.rs`, `turn.rs` and `equipment.rs` into style, phase, discovery and hint. Each field is a plain `fn` with the called function's exact signature, named after it (`following`, `thriving`, `invent`, `attuning`, `inspire`, `style_unmet`). Give `Routing` a `pub hooks: Hooks` field.
- `equipment.rs`'s hint call and its `style::unmet_followed` call are one reaction: make them one hook, `style_unmet`, whose function lives in `style.rs` and does both, unchanged.
- Replace each call site with the hook through what the site already holds: `state.routing.hooks`, or `r.state().routing.hooks` inside an applier. If a site holds neither (`Reads` only), take the function as a parameter from its caller, and list that in the hand-back: `Action::of` gains a `following` parameter of the hook's type, which `turn.rs`'s own callers fill from `state.routing.hooks.following` and callers outside the core (`style.rs`, `opportunity.rs`) fill with `crate::style::following`. `Ctx` gains nothing.
- Fill `Hooks` in the assembly's `ROUTING` (`assembly/route.rs`) with the existing functions, and in any test constructor of `Routing` the Scout finds.
  Why: Decisions, hooks. The call happens at the same point, so the order of resolution doesn't change.

Done when: `scripts/systems.py --core` lists no use from `base/skill_book.rs`, `base/turn.rs` or `base/equipment.rs`, `cargo test -p game` passes with no assertion changed, the check is green, the slice is marked done and committed.

### 5. The camp layout leaves the state — done (development)

Needs: 2
Task: T141
Scout: `scripts/item.sh --range Content set_camp_layout camp_floor`, `rg -n "camp_layout|set_camp_layout" game/src front/src gui/src bench`
Writes: `game/src/base/content.rs`, `game/src/base/state/mod.rs`, `game/src/base/camp/mod.rs`, `game/src/dive.rs`, `game/src/assembly/new.rs`, `front/src/saves.rs`, `docs/MAP.md`

- Add `pub fn insert<T: Any + Send + Sync>(&mut self, value: T)` to `Content`: `Arc::new`, keyed by `TypeId::of::<T>()`, replacing any earlier value.
- Replace `GameState.camp_layout` with `#[serde(skip)] pub(crate) given: Content`, documented "what the lineage gives a game, by type (`CampLayout`); never saved". `empty` sets it to `Content::default()`.
- Delete `GameState::set_camp_layout`. Add `pub fn set_layout(state: &mut GameState, layout: CampLayout)` to `base/camp/mod.rs`, inserting into `state.given`, and `pub fn layout(state: &GameState) -> CampLayout`, which returns the stored layout cloned, or `CampLayout::default()`.
- Rewrite the three users (`dive.rs`'s `camp_floor` call, `assembly/new.rs`, `front/src/saves.rs`) to these two functions.
  Why: Decisions, auxiliary state a game is given.

Done when: `scripts/systems.py --core` lists no use of `CampLayout` from `base/state/mod.rs`, `cargo test -p game` and `cargo test -p front` pass, the check is green, the slice is marked done and committed.

### 6. Tables: the seam, crafting and growth's tables — done (design)

Needs: 3, 5
Task: T142
Scout: `scripts/systems.py --core`, `scripts/item.sh --range Blueprints Loader::all Blueprints::from_content Blueprints::resolve_with Blueprints::with_crafting`, `rg -n "blueprints(\(\))?\.(recipes|properties|stocks|crafting|discoveries|sparks|thoughts|explanations|explanation_of)\(" game/src front/src gui/src bench`
Writes: `game/src/base/blueprints.rs`, `game/src/base/content.rs`, `game/src/assembly/content.rs` (new), `game/src/assembly/mod.rs`, `game/src/base/craft.rs`, `game/src/base/discovery.rs`, `game/src/base/spark.rs`, `game/src/base/thought.rs`, `game/src/base/explain.rs`, the call sites the Scout's `rg` lists, `docs/decisions/0042-content-loads-in-one-phase.md` (a superseding note), `docs/MAP.md`

- Build the seam from Decisions, tables:
  - `Blueprints.tables: Content` and `Blueprints::table::<T>()`;
  - `Loader::all()` moves to `assembly/content.rs`, unchanged in order, as the free `assembly::content::loader()` (and `Blueprints::load` as `assembly::content::load`), since an inherent impl outside the core is an orphan (`check.sh units`);
  - the assembly's load runs `Blueprints::from_content` for the core, then each auxiliary module's `check` in one listed order.
- Move these tables off `Blueprints`' fields into `tables`, each with its accessors as free functions in its module, its validation out of `from_content` or `with_crafting` into the module's `check`, and every call site rewritten (the Scout's `rg`):
  - crafting (properties, stocks, recipes, `Fitting`, `Give`, `Shaping`);
  - discoveries; sparks; thoughts; explanations.
- Test helpers that build `Blueprints` with one of these tables (`with_crafting_unchecked`, `with_discoveries`, `with_sparks` and the like) become free functions in the owning module that insert into `tables`.
- Write the decision into ADR 0042 as a superseding note: the auxiliary tables live in `Content` inside `Blueprints`, and the assembly holds the list.
- If `with_crafting` also checks entity blueprints against recipes in a way that needs the core's private resolution state, move the minimum to `pub` on `Blueprints`, and list each item in the hand-back.

Done when: `scripts/systems.py --core` lists no use from `base/blueprints.rs` or `base/content.rs` of craft, discovery, spark, thought or explain, every test loading `data/` passes (`cargo test -p game`, `cargo test -p front`), the check is green, the slice is marked done and committed.

### 7. Tables: the world's tables — done (development)

Needs: 6
Task: T143
Scout: `scripts/systems.py --core`, `rg -n "blueprints(\(\))?\.(dungeon|dungeons|first_dungeon|camp|settlement|phases|origins|origin|legacy|telling|hints|vaults|finds)\(" game/src front/src gui/src bench`
Writes: `game/src/base/blueprints.rs`, `game/src/assembly/content.rs`, `game/src/base/dungeon.rs`, `game/src/base/camp/site.rs`, `game/src/base/camp/building.rs`, `game/src/base/phase.rs`, `game/src/base/origin.rs`, `game/src/base/legacy.rs`, `game/src/base/telling/words.rs`, `game/src/base/telling/traces.rs`, `game/src/base/hint.rs`, `game/src/base/vault.rs`, `game/src/base/find.rs`, the call sites the Scout's `rg` lists, `docs/MAP.md`

- Do for these tables what slice 6 did, through the seam it built:
  - dungeons and `first_dungeon`;
  - camp (`Camp`, `CampFile`) and settlement;
  - phases; origins; legacy;
  - telling's words and traces' `check_names`;
  - hints; vaults; finds.
- `GameState::spawn_player` (`base/origin.rs`, an inherent method on a core type that reads origins) becomes `origin::spawn_player(state, origin, at)` with its callers rewritten.

Done when: `scripts/systems.py --core` lists no use from `base/blueprints.rs`, `base/content.rs` or `base/origin.rs`, every test loading `data/` passes, the check is green, the slice is marked done and committed.

### 8. Core free — done (mechanical)

Needs: 2, 3, 4, 5, 6, 7
Task: T144
Scout: `scripts/systems.py --core`, `rg -n "core-max" scripts/check.sh`
Writes: `game/src/base/save.rs`, `game/src/save.rs`, `scripts/check.sh`, `docs/plans/core-free.md`, `docs/briefs/system-hierarchy.md`, `docs/roadmap.md`

- Move the unknown-dungeon check out of `base::save::read_raw` (it names `dungeon::dungeon`, the one use slice 7 left) into `save::read`, run on the returned state's `place` and `blueprints` before `events` and `routing` are set. The error stays `LoadError::UnknownDungeon`; behaviour is unchanged.
- Run `scripts/systems.py --core`. If it lists any use, stop and paste the list in a `blocked` report: each row is a gap in this plan, not work for this slice.
- Set the `core` step to `--core-max 0`.
- In `docs/briefs/system-hierarchy.md`, add one line under "Where it stands": the core is free (date), with `core.txt`'s file count and line count (`wc -l` over its files).
- In `docs/roadmap.md`, replace game-split's open tail in `## Next` with: the core lift is the next plan, written from a compile probe of `core.txt`'s files.

Done when: `scripts/systems.py --core-max 0` exits 0, the check is green, the slice is marked done and committed.

## Out of scope

- Moving any file into a crate, the compile probe, visibility and the `testing` feature (`docs/plans/game-crates.md` on `wip/game-crates-draft`). That is the next plan.
- Uses among systems above the core (`systems.py --all`: primary and auxiliary systems calling each other, `game/src/time` calling ai, sleep and sprint).
- Changing `Command`, the component list or `Rngs`.
- `game-split`'s open slices 13e to 16. This plan replaces them; the main session marks them superseded when it lands slice 1.

## Follow-ups

- **`inventory` for tables and components** (owner, 2026-12-22: "remember that inventory blueprint optimization"). Each `Table` and each component registers itself beside its definition, and `Loader::all()` and the `with_components!` list are walked from the registrations. Each would be sorted by a stable name, never by `TypeId` or link order (ADR 0005). Before it is adopted, a probe must show that saves and RON stay byte for byte, the same seed gives the same game, and an unreferenced crate registering nothing is caught by a test. Adopting it overturns memory's "Closed lists stay closed" for those two lists, so it needs the owner's ruling and an ADR.
- The core lift plan, from a compile probe of `core.txt`.

Exempt: a structure plan; no game system's behaviour or mechanism changes.

## Relations

- part_of [[Plans]]
- builds_on [[0046-game-crates-and-layers]]
- builds_on [[0047-part-access-and-mutation]]
- builds_on [[0042-content-loads-in-one-phase]]
- relates_to [[game-split]]
- relates_to [[untangle]]
