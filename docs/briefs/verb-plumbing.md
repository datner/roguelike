---
title: Verb plumbing
type: note
permalink: roguelike/briefs/verb-plumbing
---

# Verb plumbing

A design brief, not a plan and not a rule: a proposal from the builder of `lineage-first` slice 2 (T66, 2026-12-18) for a design session to weigh. The GDD, bible and ADRs win over it.

## The question

Removing one player verb, `WaitForPhase`, and turning the phase on `Ascend` instead took edits in about 25 files across `game`, `front` and `gui`. Should a verb cost that much to add or remove? `docs/memory/` already says repeated multi-site edits mean the design is wrong.

## What the slice touched

One verb is spelled out once per layer, each a separate match or list:

- `game/src/verbs.rs`: the verb struct and its `plain!` entry.
- `game/src/cost.rs`: its cost constant.
- `game/src/command/mod.rs`: the `Command` variant, and the cause-stamping arm.
- `game/src/command/apply.rs`: the `bracket` arm, and the list of commands that are not a hit.
- `game/src/command/screen.rs`: the refusal arm and its import.
- `game/src/resolve.rs`: `PlayerAction` to `Command`.
- `game/src/input.rs`: `InputEvent` and `PlayerAction`.
- `game/src/time.rs`: the `InputEvent` arm that does nothing.
- `game/src/lib.rs`: re-exports.
- `front`: `Mode::ChoosePhase`, its start function, its list handler, the cursor and keys matches, the prompt line, `text::phase`, and about nine tests.
- `gui`: the key binding and its test, the list window, imports.
- `game/src/balance/floors.rs`, `camp.rs`, `dive.rs`, `phase.rs`: tests and the bot that waited for a phase.

Adding a verb walks the same list in reverse.

## What is odd

- **A refusal has three homes.** `phase::refusal` (what `PhaseView` shows), `screen.rs` (what the command checks) and `front` (what the list greys out) each decide "can't now". Slice 2 deleted all three, so it is not yet known which one should have owned it.
- **`InputEvent` and `PlayerAction` are near twins.** Several events (`Craft`, `Techniques`, `WaitForPhase`) are "frontend only" and appear as a `continue` arm in `time.rs` only to satisfy an exhaustive match.
- **Ascending is two things.** `Ascend` climbs stairs, and now also turns the phase (`dive::ascend`, `phase::turn`). The turn is a side effect of an applier, not its own event, so nothing downstream (hints, the telling, a future inn line) can listen for "the phase turned".
- **"Reached a way-landing" is a new flag.** `Kept.reached_landing` was added because no record existed; the only trace was the `WayLanding` hint having fired. Slice 1 (holds, fixed landings) will want the same fact per character, and should share it rather than add a second.

## For the design session

1. Is a verb one declaration that derives the `Command` variant, the dispatch arms and the "not a hit" list, or is the explicit list a deliberate seam (ADR 0002, 0037)?
2. Should `InputEvent` carry only what the frontend sends, with frontend-only events (`Craft`, `Techniques`) handled in `front` before they reach `game`?
3. Does "the phase turned" become an event on the bracket (`docs/events.md`), so the inn and the telling can read it?
4. Does `reached_landing` belong in `Kept` next to the holds of slice 1, as one "how deep this life has been" record?

## Status, 2026-12-24

Read again after the crate split (`game-split`, `core-lift`, `core-free`). The diagnosis holds and the cost grew. The paths above are the old ones; today's places are:

- `game-core/src/base/command/mod.rs`: the `Command` variant, and `caused_by`, whose `other => other` fallback lets a new verb compile without ever getting a `Cause`.
- `game-core/src/base/command/froms.rs`: a hand-written `From<Verb> for Command`.
- `game-core/src/base/command/bracket.rs`: `bookkeeping_actor`, a third list.
- `game/src/assembly/route.rs`: the `route` match, and `apply_bookkeeping`'s list of bracketed variants that are not a hit.
- `game/src/assembly/screen.rs` (`reject_input`), `game/src/resolve.rs` and `game-core/src/base/input.rs`: the refusal, `PlayerAction` to `Command`, and the input enums.
- `game/src/time/mod.rs`: per-verb turn hooks (`end_chain` matches `Command::Perform`).

`WaitForPhase` and `ChoosePhase` are gone. Questions 1 and 2 are still open; 3 and 4 belong to `lineage-first` and the holds slice. `area-sweep` adds a verb and will pay this cost itself, so settle question 1 in its design session.

## Not decided here

Whether to change any of it. Slice 2 built what it was asked to and left the plumbing as it found it.

## Relations

- relates_to [[lineage-first]]
- relates_to [[events]]
