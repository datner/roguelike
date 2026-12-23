---
permalink: roguelike/decisions/0005-rng-streams
title: 0005-rng-streams
type: adr
status: accepted
supersedes: "0003"
---

# 0005 — Per-subsystem RNG streams

Date: 2026-09-27

## Context
ADR 0003 routed all randomness through a single `GameState.rng`.
## Decision
- [decision] `Rngs` on `GameState` holds one `rand_pcg::Pcg64` per subsystem: map (generation), spawn (placement), combat (attack rolls and the RNG event handlers get).
- [why] With one shared stream, any extra draw anywhere (a new spawn roll, a reroll, a handler that consults the RNG) shifts every later draw in every other subsystem. Adding a goblin would change combat rolls; tweaking combat would move spawns. Seeded worlds and recorded bug repros break for unrelated reasons, and tests pinned to exact values churn.
- [decision] Each stream is a PCG stream seeded with the same seed and a different stream id per subsystem. Stream ids are named constants in `game/src/rng.rs`, the only place they're defined.
- [decision] A subsystem draws only from its own stream. A new subsystem that needs randomness gets a new stream id and a new `Rngs` field. It doesn't borrow another subsystem's stream.
- [decision] Everything else from 0003 stands: `game/clippy.toml` disallows `rand::rng`, `rand::random`, clock reads, and `HashMap`/`HashSet` in `game`; the fresh-seed function in `game/src/map.rs` is the single annotated exception.
- [decision] A second, narrower exception: `Stands` (`game-core/src/base/stands.rs`) keeps `HashMap`s, because the ban is about iteration order and `Stands` never iterates one. Both tables are private and no method returns an iterator over them; a tile's things come out of a `Vec`. The exception is an `#[expect(clippy::disallowed_types)]` with that reason, at the one type alias.

## Guarantees
- Same seed + same inputs ⇒ same state (map, spawns, combat rolls, log).
- Changing how many draws one subsystem makes, or their order, changes only that subsystem's results. Tests pin this: an extra draw on the spawn stream leaves the map and combat streams, and the rolls they produce, unchanged.
- The damage preview (`game/src/combat.rs`) clones only the combat stream, so a dry run's result equals the next real attack's.

## Consequences
- Changes to one subsystem's draw order still change seeded worlds for that subsystem. Call them out in the commit, as before.
- Stream ids are part of the save/seed format: never renumber or reuse one. Changing one reshuffles that subsystem for every seed.
- Streams share the seed as initial state and differ only by increment. PCG streams built this way are distinct but not guaranteed statistically independent. That's fine for a game; revisit if we ever need stronger independence (e.g. hash the seed per stream).
- The event context (`game/src/event.rs`) exposes a single RNG, currently the combat stream, because every handler today is combat. When a non-combat subsystem starts firing events, dispatch (`game/src/command.rs`) should pass that subsystem's stream instead.

## Addendum (2026-12-06): a handler names its stream

Answers the last consequence above: the event context now holds the `Rngs`, not one stream.

- [decision] **A handler draws by naming its subsystem's stream.** `Ctx` carries the `Rngs`, and `ctx.rng(Stream::Combat)` returns the one named (`Rngs::of`).
- [why] While `Ctx.rng` was always the combat stream, any part added to another subsystem (a trap's roll, a chance for a find on a hit) would have shifted every combat roll, the cross-subsystem coupling this ADR forbids. Naming the stream at the draw site makes the choice visible; a preview clones all streams, so its draws are discarded alike.
- [decision] **Streams are per subsystem, not per effect.** Several parts may share one stream (a bleed and a burn are both combat's); what is never shared is one stream across subsystems, so adding a draw to one leaves the others' rolls as they were.
- [why] The guarantee is about independence between subsystems, not statelessness: a changed game may change a stream's draws for the same seed, and that is fine; what must not change is another subsystem's sequence.

## Relations
- part_of [[Decisions]]
- supersedes [[0003-determinism]]
