---
title: entity lifetime
permalink: roguelike/plans/entity-lifetime
type: plan
status: done
open_slices: 0
---

# Plan: entity lifetime

Summary: A creature's despawn waits for the command queue to drain, so every queued command names a live id and reads a tombstone instead of a dangling one; bookkeeping commands check their actor before they act; and every mutation outside `Spawn` goes through the checked helpers that already landed.

Read first: ADR 0002 (command queue), ADR 0006 (time model, the scheduler), ADR 0008 (save games), `docs/events.md` (Commands), `game/CLAUDE.md` (the `command/` rule), `game/src/command/{mod,apply,death}.rs`, `game/clippy.toml`.

## Goal

A queued command can outlive what it names: an effect, a rider or a second blow queued in the same drain can find its target despawned. Today each applier guesses, and the guesses are `let _ = world.insert_one(..)` discards: a silent no-op in release, a panic-free shrug in tests. The checked helpers (`give`, `give_all`, `take`, `forget`, `drop_entity`) and the clippy ban on the raw hecs methods landed already; they make each guess explicit but cannot tell a legitimate absence from a bug.

This plan closes the remaining half. A creature that dies is marked `Dead` and kept until the queue is drained, exactly as the player already is for the death screen, so `bracket::gone` and the 30-odd queries that exclude `Dead` see it as out of play while its id stays valid. Bookkeeping commands, which run outside the bracket, get the same answer from one guard. After it, "the entity may be gone" is a state the code names on purpose, never a dangling id discovered by a failed insert.

## Decisions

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

## Slices

### 1. The reap: a creature's despawn waits for the drain — done (development)

Needs: none

Sites: `game/src/state.rs` `GameState` (the field list beside `turn`) and `GameState::new`; `game/src/save.rs` `from_ron` (where `commands`, `set_off` and `turn` are initialised); `game/src/command/mod.rs` `apply_commands`; `game/src/command/death.rs` `die`, `dismiss`, `despawn_with_holdings`; `game/src/spell/footprint.rs` `occupied`; `game/src/command/tests.rs`.

- Add to `GameState` beside `turn`: `reaping: Vec<Entity>`, documented as the entities marked `Dead` whose despawn waits for the queue to drain; empty between turns, never saved. Initialise it empty in `GameState::new` and in `save::from_ron`, where `turn` is.
- In `die`, return at once when `state.world.satisfies::<&Dead>(entity)`.
- In `die`'s path for anything but the player, after `crate::craft::leave_yields`: `state.give(entity, Dead)` then `state.reaping.push(entity)`, in place of `despawn_with_holdings`.
  Why: the player's path already marks `Dead` and returns; the corpse now follows it and is reaped later.
- In `dismiss`, replace the `despawn_with_holdings` with the same two calls.
  Why: a dismissed summon is out of play from its dismissal, and a command queued after it must read that. A second `Dismiss` of the same entity queues it twice; the flush is idempotent (`drop_entity` checks existence), so no dedupe is needed. `dismiss` also returns at once for an entity already `Dead`, as `die` does, so a corpse gets no "fades away" line.
- In `apply_commands`, after `drain(state)`: take `state.reaping` and call `despawn_with_holdings` for each in order.
  Why: `drain` runs nested inside `commit`, so only the entry point knows the whole turn is resolved.
- In `spell::occupied` (`spell/footprint.rs`), add `.without::<&Dead>()` to the query.
  Why: without it a corpse still on its tile would block summon placement and a technique's line for the rest of the drain, where today it is despawned at once. It is the one production query of a creature that does not already exclude `Dead` (`view.rs`'s player sheet aside).
- Add these tests to `game/src/command/tests.rs`:
  - `a_second_death_in_one_drain_logs_once`: push `Die` twice for a goblin, apply, assert one "dies" line and that it is gone.
  - `holdings_are_reaped_with_their_corpse`: the existing `a_dying_creature_takes_its_inventory_with_it` must still pass; keep it.
  - `a_blow_queued_after_a_death_finds_it_dead`: queue `Die` then `Damage` for the same goblin; assert its health is unchanged and no damage line was logged.
  - `the_player_is_never_reaped`: after the player dies, `state.reaping` is empty and the world still holds the player.

Done when: the four tests pass, `cargo test -q -p game` reports 1147 plus the new ones with no failures, and `scripts/check.sh --changed` is green.

### 2. Bookkeeping commands check their actor — done (mechanical)

Needs: none

Sites: `game/src/command/apply.rs` `apply_unbracketed` and its match arms; a new `game/src/command/apply/tests.rs` (add `#[cfg(test)] mod tests;` at the end of `apply.rs`).

- In `apply.rs`, add this helper and method:

  ```rust
  /// Whether `entity` is still in the world and not out of play.
  fn live(state: &GameState, entity: Entity) -> bool {
      state.world.contains(entity) && !state.world.satisfies::<&Dead>(entity)
  }

  impl Command {
      /// The actor a bookkeeping command works for, if it has one.
      fn bookkeeping_actor(&self) -> Option<Entity> {
          match *self {
              Command::Notice { actor, .. }
              | Command::Break(actor)
              | Command::Stand(actor)
              | Command::Rally(actor)
              | Command::Chased(actor)
              | Command::Steady(actor)
              | Command::SetRoute { actor, .. }
              | Command::FindItems(actor)
              | Command::KeepLedger(actor) => Some(actor),
              _ => None,
          }
      }
  }
  ```

- At the top of `apply_unbracketed`, before its match:

  ```rust
  if command
      .bookkeeping_actor()
      .is_some_and(|actor| !live(state, actor))
  {
      return;
  }
  ```

- Import `Dead` in `apply.rs` if it is not already.
- Write `game/src/command/apply/tests.rs` with one test, `bookkeeping_on_a_dead_actor_changes_nothing`: build a `bare_state`, spawn a goblin, `give` it `Dead`, then queue each bookkeeping command on it (`SetRoute { to: (3, 3) }`, `Notice { at: Some((3, 3)) }`, `Break`, `Stand`, `Rally`, `Chased`, `Steady`, `FindItems`, `KeepLedger`) with `apply_commands`, asserting after each that the goblin has no `Route`, `Quarry`, `Fleeing` or `Found` item and that the log did not grow.
  Why: `give`'s debug assert would fire on any arm that skipped the guard.

Done when: the test passes, `cargo clippy -q -p game --all-targets -- -D warnings` is clean, and `scripts/check.sh --changed` is green.

### 3. The lifetime rule in the docs and an ADR — done (mechanical)

Needs: 1, 2

Sites: `docs/decisions/0040-a-despawn-waits-for-the-drain.md` (new), the table in `docs/decisions/README.md`, `game/CLAUDE.md` (the `command/` bullet), `docs/events.md` (the Commands section).

- Write ADR 0040 with one `[decision]` line and a `[why]` under it for each of this plan's Decisions, in their words; follow `docs/decisions/README.md`'s format.
- Add its row to the README table, in number order.
- Add one sentence to `game/CLAUDE.md`'s `command/` bullet: a creature's despawn is deferred to the end of the drain (`GameState.reaping`), so `Dead` is a tombstone until then; bookkeeping is skipped for an actor that is gone or `Dead`.
- In `docs/events.md`'s Commands section, say the same in one line.

Done when: `scripts/check.sh docs` is green, including `decisions` and `links`.

## Out of scope

- A `Doomed` marker for items, or deferring an item's despawn: each item despawn is already preceded by its unstow.
- A general transaction or rollback model over the command queue.
- Wrapping `hecs::World` in a newtype, or changing hecs.
- Deferred despawns across a save: `reaping` is empty between turns and is never saved.
- Kept corpses or a corpse-dropping feature: the flush is the one seam such a feature would hook, and this plan only makes it exist.

## Connections

**Reads**
- health: `Dead` is the tombstone the reap keeps until the drain ends, and its queries already exclude it.
- ai: the bookkeeping commands (`Notice`, `SetRoute`, `Break` and the rest) whose actor the guard checks.

**Read by**
- combat: a blow queued after its target's death finds it `Dead`, so `bracket::gone` ends it `Interrupted`.
- spells: a cast's queued strikes and riders read the same tombstone instead of a dangling id.

## Relations

- part_of [[Plans]]
