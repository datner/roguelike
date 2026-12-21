---
title: "Game-split 11j: technique's rules"
type: note
permalink: roguelike/briefs/game-split-11j-technique
---

# Game-split 11j: technique's rules

A work brief, not a plan and not a rule: it hands one slice's remainder to the next session. `docs/plans/game-split.md` and the ADRs win over it.

## Where it stands

Repo `roguelike`, branch `main`, at `25b4bd62` (the session that moved `Odds`, `CERTAIN`, `BlowMods`, `DurationChange`, `Walls`, `ItemRef` and `Step` into `base`). Read `CLAUDE.md` and `.pi/skills/slice/SKILL.md` first.

`scripts/modgraph.sh game --leaving base` still prints 17 rows. This brief covers only the five `technique` rows:

```
technique combat 2
technique ranged 4
technique reason 3
technique skill 1
technique spell 2
```

The other rows (`command spell`, `command verbs`, `verbs command`, `resolve fx`, `dungeon rooms`, `equipment ammo`, `find craft`, `discovery skill`, `time ai`, `time assembly`, `save assembly`) are separate; do not widen this job into them.

## The rows, by item

`cargo modules dependencies -p game --lib --features testing --no-externs --no-sysroot --layout dot`, filtered to `base`, gives:

```
base::technique::aim      -> ranged, reason, spell
base::technique::perform  -> combat, ranged, reason, verbs
base::technique::ready    -> combat, combat::BlowMods, ranged, reason, skill
base::technique::shove    -> ranged, spell
base::technique           -> combat, command, skill        (mod.rs)
```

`modgraph` counts `ranged` 4 (aim, perform, ready, shove), `reason` 3 (aim, perform, ready), `spell` 2 (aim, shove), `combat` 2 (perform, ready), `skill` 1 (ready or mod).

The public surface today (`scripts/map.sh --sigs game/src/base/technique`):

- `defs.rs` (data): `TechniqueDef`, `ComboDef`, `StyleBonusDef`, `NeedDef`, `RiderDef`, `Missing`, `Names`, and `TechniqueDef`'s `names`/`effects`/`resolve`/`of`.
- `view.rs` (data): `TechniqueView`, `StyleChange`, `techniques`.
- `ready.rs`: `Ready`, `Refusal` (with `of`/`words`), `need_words`, `stamina`, `inspect`, `ready`, `continues`, `steps_of`, `bonus_applies`, `close_chain`, `close_chain_resolve`, `end_chain`.
- `aim.rs`: `Footprint`, `footprint`, `shaped`, `marked`, `loosed`, `fired`, `creature_at`, `refusal`.
- `perform.rs`: `Perform`, `PerformRules`, `land`, `land_resolve`, `winding_up`, `stagger`, `stagger_resolve`, `telegraphed`.
- `shove.rs`: `ride`, `Ends`, `Landing`, `shove_landing`, `shove_now`.
- `mod.rs`: `known`, `knows`, `name`, `step_warning`.

## What was already tried

The same question was settled for `style` in `docs/briefs/game-split-11j-style.md` (Decided, owner 2026-12-21), and that is the precedent:

- Bulk-retargeting every `crate::X::` path inside `base` to `crate::base::X::` does not work: `modgraph` resolves through the re-export shims, so most references are not edges, and retargeting one whose item is not in `base` breaks the import.
- Moving the rule functions' data dependencies into `base` pulls more systems in than it closes.
- The split that worked: data and accessors stay in `base`, the rule code moves to the top-level module (`game/src/style.rs`), and the top-level path re-exports so no call site changes.

Also this session: moving `spell::Cast` into `base::spell` re-opened a `base::spell -> spell` edge through the top-level `impl`, and was reverted. A move is done only when `modgraph` shows the row gone, not when the import compiles.

## The real question

Which items in `base/technique/` are data (they belong in `base`) and which are rules (they compute against `combat`, `ranged`, `reason`, `spell`, `skill` and belong in a top-level `technique`) — and where the line falls for the ones that are both, like `Ready`, `Refusal`, `Footprint` and `PerformRules`.

Then: how the split lands without changing a call site. Every caller names `crate::technique::…` today; after the split that path must still resolve, through one re-export shim, not two.

## What the design job should produce

1. A per-item classification: `data` (stays in `base/technique/`), `rules` (moves to `game/src/technique/`), or `split` (the type is data, its methods are rules), with one line of why for each item that is not obvious.
2. The module layout after the split, and which file re-exports which path so call sites are untouched.
3. The order of moves, each ending in a `cargo check` / `project_check --changed`, smallest first.
4. Where the tests go: `base/technique/tests.rs` is one file today and must split with its items.
5. Updates to `docs/plans/game-split.md` (11j Progress) and `scripts/cut-edges.tsv` (the technique lines shrink as rows close).

If the classification is clear, do the split; if one item is genuinely both, stop at that one and ask.

## Done when

`scripts/modgraph.sh game --leaving base` prints no `technique` row, `scripts/cut-edges.tsv` has no `technique` line, `cargo test -p game` passes with the same count as before the split (record it first), `scripts/check.sh --changed` is green, and the change is committed as `refactor(game): ... (11j)`.

## Rules that cost time if broken

- Never run `gui` (`cargo run -p gui` hangs the shell).
- `scripts/item.sh` and `scripts/map.sh` go alone in their bash call.
- Read part of a file, never a whole one you are not editing: `read` with offset/limit, at most 150 lines of `.rs`.
- Use the LSP for a symbol (`rust_lsp_*` in codemode), `rq` for content, `rg` only for text.
- Run the check through `project_check` (mode `changed`, never `all` from a worktree).
- Commit conventional and scoped: `refactor(game): ... (11j)`.

## Decided (owner, 2026-12-21)

The `Perform` struct stays in base for `Command::Perform`; its `impl Verb` moves to the top-level `technique` with the rules. `modgraph` showed no edge from the impl, so the rows closed. `ranged::position` and `spell::occupied` moved into base so `shove` and `ride` stay under `verbs`' Ride.

## Relations

- relates_to [[game-split]]
- relates_to [[glossary]]
