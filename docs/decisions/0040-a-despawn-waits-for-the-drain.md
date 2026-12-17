---
permalink: roguelike/decisions/0040-a-despawn-waits-for-the-drain
title: 0040-a-despawn-waits-for-the-drain
type: adr
status: accepted
---

# 0040 — A despawn waits for the drain

Date: 2026-12-05

## Context
A command queued in one drain can name an entity that an earlier command in the same drain despawned. An effect, a rider or a second blow can then find its target gone, and each applier guessed: `let _ = world.insert_one(..)` discarded the failure, a silent no-op in release. The checked helpers (`give`, `take`, `drop_entity` and the rest) made each guess explicit but could not tell a legitimate absence from a bug. Bookkeeping commands run outside the bracket, so the bracket's `gone` check never reaches them.

## Decision
- [decision] **A creature's despawn waits for the end of the drain.** `die` and `dismiss` mark the entity `Dead` and push it on `GameState.reaping`; `apply_commands` flushes that list after `drain` returns, before `turn.clear`.
- [why] Every command still queued then names a live id: a verb whose participant is the corpse ends `Interrupted` through `bracket::gone`, and a query sees a tombstone it already knows how to exclude, where an immediate despawn leaves a dangling id each applier must guess about.
- [decision] **`Dead` is the tombstone; there is no second marker.** It is already the player's (kept for the death screen), it is a saved state marker (`game/src/entity.rs`), and 34 query sites already exclude it.
- [why] A parallel `Doomed` marker would need every one of those sites taught to exclude both, for the same meaning the existing marker already carries.
- [decision] **Items still despawn at once.** Every item despawn (`use_up`, crafting, the cache's forfeit, the rope, the floor teardown) unstows or detaches it first, so nothing in play can still name it.
- [why] The reap exists for creatures, the entities other commands target by id while they are alive.
- [decision] **`die` is idempotent.** It returns at once for an entity that already satisfies `&Dead`.
- [why] The corpse stays in the world for the rest of the drain, so a second `Die` queued after the first would otherwise log a second death, run `craft::leave_yields` again (a second set of yields), and for the player overwrite the death view with a later one.
- [decision] **Bookkeeping checks its actor.** A command with an actor (`Notice`, `Break`, `Stand`, `Rally`, `Chased`, `Steady`, `SetRoute`, `FindItems`, `KeepLedger`) is skipped by `apply_unbracketed` when the actor is gone or `Dead`.
- [why] They run outside `bracket`, so `gone` never checks them; without the guard a stale one hits `give`'s assert in tests and silently no-ops in release.
- [decision] **The reap order is queue order, not entity order.** `reaping` is flushed in push order, and `despawn_with_holdings` keeps walking holdings depth-first.
- [why] ADR 0005: nothing in the simulation may depend on hecs entity order.

## Consequences
- After it, "the entity may be gone" is a state the code names on purpose: a corpse marked `Dead`, or a bookkeeping actor that is gone, never a dangling id discovered by a failed insert.
- A corpse is out of play for the rest of its drain but still holds its id, so a feature that keeps corpses (dropped things, a remains entity) hooks the flush, which is the one seam this creates.
- `reaping` is empty between turns and is never saved, so a deferred despawn never crosses a save.
- The reap adds one `Dead` exclusion to `spell::occupied`, the one production creature query that did not already exclude `Dead`; a new creature query must exclude `Dead` too.
- We would revisit this if a deferred despawn needs to survive a save, or if an item needs the same tombstone.

## Relations
- part_of [[Decisions]]
- builds_on [[0002-command-queue]]
- builds_on [[0006-time-model]]
- relates_to [[entity lifetime]]
