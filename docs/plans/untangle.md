---
title: untangle
permalink: roguelike/plans/untangle
type: plan
status: done
open_slices: 0
---

# Plan: untangle

Summary: the three cycles among `game`'s systems are broken, so the systems form strict layers by the types they name, and a check keeps them so.

Read first: `docs/briefs/system-hierarchy.md`, `docs/decisions/0046-game-crates-and-layers.md`, `docs/decisions/0047-part-access-and-mutation.md`, `scripts/systems.py`'s docstring.

## Goal

`scripts/systems.py` prints `every cycle: 0`. Today, with the closed lists, state and routing counted on top, three cycles join 13 systems:

- body: combat, damage, effect, fx, health, hint, skill_book, strike;
- magic: spell, technique, view;
- lineage: legacy, telling.

A cycle among systems is what stops any of them leaving `game` as a crate. This plan only breaks the type cycles. Function calls that cross layers (`systems.py --all`) and cutting crates are later plans.

## Decisions

- [decision] **Measure: `scripts/systems.py`, types only.** A system is a top module of `game/src` or `game/src/base`; an edge is a use rust-analyzer resolves to a type defined in `base`, outside `#[cfg(test)]` items. The kernel, the assembly, `balance` and `rating` count as on top.
- [why] It is the measure the brief rests on. A simulation of slices 2 to 6 on its graph leaves no cycle (2026-12-22).
- [decision] **A ratchet first.** `scripts/systems.py --cycles N` exits non-zero when more than N systems sit in cycles. `check.sh` runs it as step `cycles` on a change under `game/src/` or `scripts/`. N stays 13 until slice 7 sets it to 0.
- [why] Without it, the cycles can grow while they are being broken. Lowering N in every slice would make slices 2 to 6, which can run in parallel, all conflict in `check.sh`. The text ratchets of game-split read empty while 1,100 compile errors remained; this one reads the resolved graph.
- [decision] **Each edge gets one fix, from the brief's order:** a misfiled type moves down; a parameter narrows to the value used; a function moves to the system whose types it builds.
- [why] These are the fixes that change no behaviour. Commands, events and passed-in functions are for edges no move can fix; none is needed here.
- [decision] **A moved type keeps its old path as a re-export** where outside callers use it, and its uses are rewritten only inside the systems the edge names.
- [why] The measure resolves through re-exports to the definition, so the edge breaks either way, and a slice stays small.
- [decision] **Behaviour does not change.** No test changes what it asserts, and no number moves; `balance` is not run.
- [why] Every move here relocates code or narrows a parameter.

## Slices

### 1. The cycle ratchet — done (mechanical)

Needs: none
Scout: `rg -n "def main|== every cycle|--system|--history" scripts/systems.py`, `rg -n "^run units|STEPS=|\[lint\]=|hit '\^scripts/'|hit '\^game/'" scripts/check.sh`, `rg -n "units" .pi/extensions/project-check.ts`
Writes: `scripts/systems.py`, `scripts/check.sh`, `.pi/extensions/project-check.ts`

- In `scripts/systems.py`'s `main`, after `cycles` is computed: if `--cycles N` is given, print one line `cycles: <systems in cycles> systems (allowed N)` and `sys.exit(1)` when the count is above N, else `sys.exit(0)`; print nothing else in that mode. Add the flag to the docstring's usage.
- In `scripts/check.sh`, add the step `cycles` after `units`: `run cycles scripts/systems.py --cycles 13`. Add it to `STEPS`, to the `lint` group, and to the `--changed` steps for changes under `game/src/` and `scripts/`.
  Why: `--changed` must run it whenever a slice touches game code.
- Add `"cycles"` to the step enum in `.pi/extensions/project-check.ts` next to `"units"`.
- Run `scripts/systems.py --cycles 13` (exit 0) and `scripts/systems.py --cycles 12` (exit 1).

Done when: both runs exit as stated, `scripts/check.sh --changed` is green and runs `cycles`, the slice is marked done and committed.

### 2. Blow vocabulary out of combat — done (mechanical)

Needs: 1
Scout: `scripts/item.sh --range Dice Odds BlowMods Outcome CERTAIN game/src/base/combat.rs`, `rg -n "base::combat::" game/src`, `rg -n "mod combat;|pub mod combat" game/src/base/mod.rs`
Writes: `game/src/base/blow.rs` (new), `game/src/base/combat.rs`, `game/src/base/mod.rs`, `game/src/base/skill_book.rs`, `game/src/base/strike.rs`, `game/src/base/equipment.rs`, `game/src/base/technique/ready.rs`, `game/src/base/telling/ledger.rs`, `docs/MAP.md`

- Create `game/src/base/blow.rs` and move into it from `game/src/base/combat.rs` the whole of `base/combat.rs`: `Dice`, both `impl Dice` blocks, `Outcome`, `CERTAIN`, `Odds` with its impl, `BlowMods` with its impl, its constants (`AIMED_PCT`) and its imports. Keep the module doc, reworded to "How a blow resolved, as a value: its dice, odds, mods and outcome".
- Replace `game/src/base/combat.rs` with `pub use super::blow::*;` under a one-line doc saying the path is kept for callers.
- Add `pub mod blow;` to `game/src/base/mod.rs`.
- In `base/skill_book.rs`, `base/strike.rs`, `base/equipment.rs`, `base/technique/ready.rs` and `base/telling/ledger.rs`, rewrite `crate::base::combat::` to `crate::base::blow::`.
  Why: `systems.py` homes a type by the file defining it, so this alone moves the edges `skill_book → combat` and `strike → combat` to `blow`, which names nothing in the cycle.

Done when: `scripts/systems.py` lists no edge `-> combat` from skill_book or strike, `cargo test -p game` passes, the check is green, the slice is marked done and committed.

### 3. Health takes the toughness skill, not the book — done (mechanical)

Needs: 1
Scout: `scripts/item.sh --range start from_toughness refresh game/src/health.rs`, `rg -n "health::start|health::refresh|from_toughness" game/src`
Writes: `game/src/health.rs`, `game/src/assembly/route.rs`, `game/src/effect.rs`, `game/src/balance.rs`

- Change `health::start(builder, book: &SkillBook)` to `start(builder, toughness: Option<SkillId>)`, and `from_toughness(reads, book, entity)` to `from_toughness(reads, toughness: Option<SkillId>, entity)`. In both, replace `book.core().map(|core| core.toughness)` with `toughness`.
- In `health::refresh`, pass `on.skills().core().map(|core| core.toughness)`.
  Why: `refresh` gets the book from `Mutate`, a kernel trait, which names no system type; only the parameter types made `health` name `SkillBook`.
- At each caller of `start` and `from_toughness` (Scout's second query: `assembly/route.rs`'s `starts`, the tests in `health.rs`), pass `book.core().map(|core| core.toughness)`.

Done when: `scripts/systems.py --system health` lists no `out skill_book`, `cargo test -p game` passes, the check is green, the slice is marked done and committed.

### 4. A blow's weight reads max health, not Health — done (mechanical)

Needs: 1
Scout: `scripts/item.sh --range weigh game/src/fx.rs`, `rg -n "weigh\(" game/src`, `rg -n "Health" game/src/fx.rs`
Writes: `game/src/fx.rs`, `game/src/damage.rs`

- Change `fx::weigh(dealt, health: Health, graze, opened)` to `weigh(dealt, max: i32, graze, opened)`; its first line becomes `let max = max.max(1);`.
- At each caller (`damage.rs:95`, `damage.rs:110`, and the tests in `fx.rs`), pass `health.max`.
- If `fx.rs` still names `Health` outside tests after this, remove that use the same way (pass the field it reads) or report it in the hand-back.
  Why: the Scout's third query shows every use; a test-only use doesn't count.

Done when: `scripts/systems.py --system fx` lists no `out health`, `cargo test -p game` passes, the check is green, the slice is marked done and committed.

### 5. ItemRef moves into input — done (mechanical)

Needs: 1
Scout: `scripts/item.sh --range ItemRef game/src/base/view.rs`, `rg -n "view::ItemRef|view::\{[^}]*ItemRef" game/src front/src`
Writes: `game/src/base/input.rs`, `game/src/base/view.rs`, `game/src/base/technique/view.rs`, `game/src/technique/view.rs`, `game/src/technique/mod.rs`

- Move `ItemRef` and its `impl` from `game/src/base/view.rs` into `game/src/base/input.rs`, above `PlayerAction`, with its doc comment. Bring the imports it needs (`SpawnSeq`, `Reads`, `Entity`).
- In `base/view.rs`, replace the definition with `pub use crate::base::input::ItemRef;`.
  Why: about 120 uses across `game` and `front` keep their path; only the definition moves.
- In `base/input.rs`, drop `use crate::base::view::ItemRef;`.
- In `base/technique/view.rs`, `technique/view.rs` and `technique/mod.rs`, import `ItemRef` from `crate::base::input`.
  Why: `input` is kernel, so technique stops naming view.

Done when: `scripts/systems.py` lists no `technique -> view` edge, `cargo test --workspace` passes, the check is green, the slice is marked done and committed.

### 6. A ruin's epitaph is rolled by legacy — done (development)

Needs: 1
Scout: `scripts/item.sh --range Epitaph::roll of_life kind_of game/src/base/telling`, `rg -n "Epitaph::roll|of_life\(|legacy::Record" game/src/base/telling game/src/base/legacy.rs`, `rg -n "pub use|pub\(crate\) use" game/src/base/telling/mod.rs`
Writes: `game/src/base/legacy.rs`, `game/src/base/telling/epitaph.rs`, `game/src/base/telling/facts.rs`, `game/src/base/telling/mod.rs`

- Move `Epitaph::roll` out of `impl Epitaph` into `game/src/base/legacy.rs` as `pub fn epitaph(blueprints, record: &Record, world, gap, ago) -> Option<Epitaph>`, same body. Move `facts::of_life` beside it as a private fn.
  Why: both build telling's types from a `Record`; the record is legacy's, and legacy already names telling, so the edge then points one way.
- If `of_life` calls private items of `facts.rs` (`kind_of`, `CAMP_KNOWS`, `SkillKind` helpers), make them `pub(crate)` and import them; move none of them.
- Update `legacy.rs:521` and the tests in `epitaph.rs` that call `Epitaph::roll` to call `legacy::epitaph`. Move the tests that roll an epitaph from `epitaph.rs`'s `mod tests` to `legacy.rs`'s, unchanged in what they assert, if they no longer compile where they are.
- If anything else in `telling` still names `Record` outside tests (`systems.py --system telling`), report it in the hand-back rather than widen the slice.

Done when: `scripts/systems.py --system telling` lists no `out legacy`, `cargo test -p game` passes, the check is green, the slice is marked done and committed.

### 7. Layers recorded — done (development)

Needs: 2, 3, 4, 5, 6
Scout: `rg -n "cycles" scripts/check.sh`, `rg -n "three cycles|Measured hierarchy" docs/briefs/system-hierarchy.md`
Writes: `scripts/check.sh`, `docs/briefs/system-hierarchy.md`, `docs/plans/untangle.md`

- Run `scripts/systems.py`. If a cycle remains, list its edges in the hand-back and stop: the plan missed it.
- Set `--cycles 0` in `scripts/check.sh`.
- In `docs/briefs/system-hierarchy.md`, replace the cycles paragraph under Measured hierarchy with the layers `systems.py` now prints, dated.
- Mark the plan done.

Done when: `scripts/systems.py` prints `every cycle: 0`, the check is green with `--cycles 0`, the slice is marked done and committed.

## Out of scope

- Function edges across layers (`systems.py --all`: one cycle of 44 systems on 2026-12-22), including `time::next_command`'s pipeline and `dungeon` calling `explore`, `fov` and `time`.
- Cutting any crate, the `game-core` lift, and `docs/plans/game-crates.md`.
- Making `Command` generic or moving it up (option A).

## Follow-ups

- A plan for the function edges, starting with the orchestration filed low (`time`, `dungeon`, `phase`).
- Lift the leaf systems as crates once `game-core` exists.

Exempt: a structure plan; no game system's behaviour or mechanism changes.

## Relations

- part_of [[Plans]]
- builds_on [[0046-game-crates-and-layers]]
- builds_on [[0047-part-access-and-mutation]]
- relates_to [[game-split]]
