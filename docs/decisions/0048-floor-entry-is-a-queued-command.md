---
permalink: roguelike/decisions/0048-floor-entry-is-a-queued-command
title: 0048-floor-entry-is-a-queued-command
type: adr
status: accepted
---

# 0048 — Floor entry is a queued kernel command, not a `Resolve` capability

Date: 2026-12-21

## Context

Game-split 11e converted every applier off `Resolve::state_mut` except those that change floors: `ClimbDown`, `Descend`, `Start`, `Ascend`, and `Fall` (a shove or a chasm step). Entering a floor builds a generated `Floor` from the seed and the dungeon, replaces the map, memory, vaults and halls, drops everything that does not travel, places the travellers, and populates the new floor. That reads `blueprints`, `seed` and `kept`, and writes `world` and the rng streams: the whole world. ADR 0047 says a missing capability is a core edit or a block.

## Decision

- [decision] **An applier asks for a floor; it never builds one.** `Command::EnterFloor(FloorEntry)` is a bookkeeping command with three requests: `Next(actor)`, `Start { actor, floor }` and `Camp(actor)`. `Descend`, `Start`, `Ascend`, `ClimbDown` and `Fall` push it with `Resolve::push`, as `Damage` and `Die` are pushed. The drain applies it in its bookkeeping arm, `dive::apply`, which builds the floor, installs and enters it, and populates it.
- [why] No `Resolve` method hides generation, and `scripts/core-api.txt` does not widen. The seam stays what ADR 0002 says: appliers push commands, and the kernel's drain is the one place that holds the whole state.
- [decision] **The floor changes after the verb's Do and its Done, in queue order.** A `Fall` pushes `EnterFloor`, `UpdateFov`, then `Damage`, so the player takes the fall damage on the new floor, as before. `Done<Descend>` is told before the floor changes.
- [decision] **`Resolve::state_mut` stays while the kernel needs it.** `bracket_with_resolve` (a nested action's way back into a bracket) and the drain's bookkeeping resolver (`assembly/route.rs`) are kernel code and are listed in `scripts/state-mut.tsv` with the testkit's setup uses. Slice 12 deletes the accessor; `Mutate for GameState` stays as the generation/load/test path, since no `Resolve` holder can reach a `GameState`.
- [why] Deleting the accessor now would make the kernel's own two callers hold a `GameState` they cannot reach; they are not appliers, and the ratchet pins their number.
- [decision] **`ViaVerb` has no Do.** It answers the Consider-side questions (`Action::of_verb`, `preview`) for verbs still on `Verb`; no route names it, and its `act` is unreachable. `Verb::act` is deleted; every Do is a `<Verb>Rules::act` on `Resolve`.

## Consequences

- `Command` gains `EnterFloor` and `Reap(Entity)` (a dying entity joins the reaping list in the drain; its Do no longer touches `state.reaping`).
- `FloorEntry` lives in `base::command`, so the command layer does not depend on `dive`.
- Tests that called `descend`, `shove`, `recharge` and the like on a `GameState` run the verb through `state.run`, or keep a `#[cfg(test)]` helper.

## Relations

- amends [[0047-part-access-and-mutation]]
- relates_to [[0002-command-queue]]
