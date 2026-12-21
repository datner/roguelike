---
title: "Game-split 11j: style's last two rows"
type: note
permalink: roguelike/briefs/game-split-11j-style
---

# Game-split 11j: style's last two rows

A work brief, not a plan and not a rule: it hands one slice's remainder to the next session. `docs/plans/game-split.md` and the ADRs win over it.

## Where it stands

Repo `roguelike`, branch `main`, at `1793055d` (2026-12-20, the session that did 11h, 11i and part of 11j). Read `CLAUDE.md` and `.pi/skills/slice/SKILL.md` first.

Slices 11f, 11g, 11h and 11i are marked done. 11j (T126) is the last of the group, and its Done-when is strict: `scripts/modgraph.sh game --leaving base` prints nothing and `scripts/cut-edges.tsv` has no `base` line.

This brief covers only `style`'s rows. Other rows are still open (see the plan's 11j and `scripts/cut-edges.tsv`).

## The two rows

`scripts/modgraph.sh game --leaving base` prints:

```
style combat 1
style view 1
```

`game/src/base/style.rs` names from `combat`: `combat::strike`, `combat::blow_strike`, `combat::blocks`, `combat::outnumbered`. From `view`: `view::ItemRef`, `view::inventory_view`, `view::equipment_view`, `view::skills`.

Every other thing `style` named is already in `base` and was retargeted: `SkillBook`, `skill::xp`/`level`/`xp_for` (they lived in `base/skill_book` all along), `Strike`, `Struck`, `Domain`, `SkillId`. Those edits are in `1793055d`, and the rows `style skill`, `style strike` and `command strike` are gone.

## What was already tried

Bulk-retargeting every `crate::X::` path inside `base` to `crate::base::X::` does not work. `modgraph` resolves through the re-export shims, so most references are not edges at all, and retargeting one whose item is not in `base` breaks the import. It was reverted. Retarget only a path whose item is already in `base`, and prove it with `cargo check`.

## The real question

These two rows hang on rules, not data:

- `combat::strike`, `combat::blow_strike`, `combat::blocks`, `combat::outnumbered` compute blows against the world.
- `view::inventory_view`, `equipment_view`, `skills` build frontend views; `ItemRef` is data (`SpawnSeq`) and could move alone, but that would not close `style view`.

So the options are:

1. **Move the named functions' data dependencies** into `base` until the references become base-internal. Expensive, and likely to pull more systems in than it closes.
2. **Split `base/style.rs`**: data and accessors stay, the rule code (the functions that call `combat`'s and `view`'s rules) moves out to `game/src/style.rs`. Every function there is already free and `Style`'s fields are crate-visible, so the move needs no accessors (an earlier draft of this brief said it did; it was wrong). The real obstacle is `following`: `base/turn.rs` (`Action::of`) and `base/skill_book.rs` call it, and it reaches `combat::blow_strike` through `bump` for the weapon in hand, so moving it out only turns `style combat` into `turn style` and `skill_book style`.
3. **Leave the rows**: record them in `scripts/cut-edges.tsv` with a why, and narrow 11j's Done-when in the plan to "every remaining row has a why and a closing slice". This is the only option that does not pretend.

Option 2 is the one the plan's Shape decision implies (data in `base`, rules outside). Option 3 is honest but finishes nothing.

## Done when

For option 2: `modgraph --leaving base` prints no `style` row, `cut-edges.tsv` has none, `cargo test -p game` passes with 1344 passed / 3 ignored, `scripts/check.sh --changed` is green, and the change is committed.

## Rules that cost time if broken

- Never run `gui` (`cargo run -p gui` hangs the shell).
- `scripts/item.sh` and `scripts/map.sh` go alone in their bash call.
- Read part of a file, never a whole one you are not editing: `read` with offset/limit, at most 150 lines of `.rs`.
- Run the check through `project_check` (mode `changed`, never `all` from a worktree).
- Commit conventional and scoped: `refactor(game): ... (11j)`.

## Decided (owner, 2026-12-21)

Option 2 with the hand read from base (2b): the weapon in hand (an equipped `Weapon`, else the creature's `Melee`/`Natural`) is data, and its skills come from `skill_book::melee`, already in base. One base function, `equipment::wielded`, names what is in hand; `combat::blow_strike` and `style::bump` both call it, so they cannot disagree. `riposte`, `shield_blow`, `holds`, `register`, `styles` and `StyleView` move to `game/src/style.rs` with their tests.

The owner finds how equipment, styles and sight are read today (raw storage each caller re-filters) wrong; that is two plans after game-split's lift (`docs/roadmap.md`, Next), not this slice. `wielded` is the seam the holding plan replaces.

## Relations

- relates_to [[game-split]]
- relates_to [[glossary]]
