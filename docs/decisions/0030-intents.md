---
permalink: roguelike/decisions/0030-intents
title: 0030-intents
type: adr
status: accepted
---

# 0030 — An intent is a forecast read from `decide`'s branches, never stored

Date: 2026-11-16

## Context

A player learned what a hostile does by being hit by it; only the brute's wind-up was shown. The
intents plan puts every hostile's next action on screen (docs/plans/intents.md).
## Decision

- [decision] **A forecast, not a promise.** An intent is what the hostile would do if it acted now, with the world as it stands: `ai::decide`'s answer, read early. The player's move may change it. The telegraph stays the one promised blow, its tiles fixed.
- [decision] **One list of branches.** `ai::plan` picks the branch (a private `Plan`: step with a `Gait`, bump, cast, perform, wind-up, asleep, unaware, wait); `decide` turns it into a `Command`, `intent` into the `Intent` view. Nothing is copied. `decide` returns what it always did.
- [why] Two copies of the branches could drift, and a displayed action that drifts from what the hostile really does would lie to the player.
- [decision] **Computed, never stored.** No component, no command, no saved field, no rng draw: a spell's placement reads a clone of its stream, as `decide` does. `intents(state)` lists the hostiles the player sees (in view, not hidden in grass), nearest first, ties by `SpawnSeq`; summons and allies show none.
- [decision] **Facts, not sentences.** `Intent` is a kind (`IntentKind`), the target (`Subject`: "you" or the creature's name), the technique's or spell's name, and the tiles a shot, spell or technique would strike (`technique::marked`, `spell::footprint`, `ranged::flight`: what the action itself uses). `front` words them.
- [decision] **Truth is tested as properties** (`properties.rs`): showing intents leaves the saved state and every rng stream unchanged; a lone hostile with the player waiting does what its intent said (`time::next_command`, the scheduler's own prefix plus `decide`). The second is scoped to a hostile whose turn starts with nothing for `stir`, `notice` or `route` to do: those run before `decide` and can change what it perceives (a roamer about to set off on a route is "has not seen you" until it does).

## Consequences

- A hostile's forecast can differ from its act when `stir`, `notice` or `route` changes its state
  first, or another creature acts in between: that is the forecast's honesty, not a bug.
- A new `decide` branch is a new `Plan` variant and must be given an `IntentKind`, or the match in
  `intent` does not compile.

## Relations
- part_of [[Decisions]]
- relates_to [[0024-techniques]]
- relates_to [[0014-spells-and-disciplines]]
- relates_to [[intents]]
