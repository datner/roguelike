---
permalink: roguelike/decisions/0006-time-model
title: 0006-time-model
type: adr
status: accepted
---

# 0006 — Time model: energy scheduling, timer queue, relative durations

Date: 2026-09-27

## Context
The game needs time before creatures can fight back or effects can wear off: actors of different speeds taking turns, and effects that last a while, tick periodically, and have durations that other things can later scale or extend. Two common approaches break easily (the `[why]` lines below).

## Decision
- [decision] **Clock.** The `Tick(u64)` on `GameState` is the only notion of time. The frontend shows it divided by the ticks per turn (`game/src/cost.rs`) as the turn.
- [decision] **Energy scheduling.** Actors carry `Speed(u32)` (blueprint data, 100 = normal) and `Energy(i64)` (runtime, starts at 0). Each tick grants `speed` energy. An actor may act while energy ≥ 0, and acting subtracts the action's cost. A standard action costs `100 × 100`, so a speed-100 actor acts every 100 ticks. Costs live only in `game/src/cost.rs`, which charges actions (`TryMove`, `Wait`, ...) as the command applier runs them, so a bump-attack costs one move.
- [decision] **Scheduler** (`game/src/time.rs`). It never iterates tick by tick. Each step does one thing: fire the next due timer; else let the ready actor with the lowest `SpawnSeq` act; else jump the clock (via `Command::AdvanceClock`) to the next tick where a timer is due or an actor becomes ready. So at any tick, timers fire before actors. Ties go to `SpawnSeq` (assigned at spawn, `game/src/state.rs`), never to hecs `Entity` order. It stops and returns to the frontend when the player is ready or the game is over. Each step drains the command queue on its own, so the command cap (`game/src/command.rs`) is per step: many actors between two player turns never share one budget, while a feedback loop inside one step still trips it. Within an ordinary drain, each command completes before due timers fire in timestamp and stable entity order, and those timers complete before the next ordinary command; future timers never block the queues. Actors marked `Dead` are never scheduled; the player dies that way (kept in the world, with the game-over flag set) instead of being despawned.
- [decision] **Timer queue.** `Timers` is a `BTreeMap<(Tick, SpawnSeq, TimerKind), Timer>`, so timers due at the same tick fire in the order their target entities were spawned. Rescheduling an expiry changes its due tick, never its order among effects. Scheduling the same logical timer for the same tick replaces the old entry instead of creating another apparent event. A timer is an idempotent *check*: it becomes a command whose applier re-reads current state and does nothing if its entity is gone or its deadline has moved. Timers are never cancelled or rescheduled to correct their own timing; stale timers for an old end remain queued and fire as no-ops.
- [why] Timers treated as the source of truth ("the effect is active because its expiry hasn't fired") break once a duration changes: the old timer is wrong and has to be found and cancelled.
- [decision] **Relative durations.** Timed state stores `Timed { start, duration }`. The end is always derived (`start + duration`), never stored, and nothing counts down. "Is this effect active?" is always `now < end`, answered from timestamps, never from whether a timer has run.
- [why] Countdowns decremented every turn drift, are awkward to rescale, and a change to one can double-apply.
- [decision] **Effects** are entities attached to their target (`Attachments` + `EffectTarget`). `ApplyEffect` spawns one from a blueprint whose `Duration` becomes `Timed { start: now, .. }`.
- [decision] **Schedule on change.** Every duration change goes through `ModifyDuration { effect, change }` (`ScaleTotal`/`ScaleRemaining` in basis points, `AddTicks`; integer math, rounding down). Its applier always schedules an `ExpireEffect` at the new end, or at `now` when that end is ≤ now; the drain fires it before the next ordinary command. Stale timers for the old end remain queued and fire as no-ops.

## Consequences
- Changing a duration never requires finding the old timer; extending, shortening and rescaling all follow one path, and correctness never depends on timer bookkeeping.
- Timers target a specific `Entity` (index + generation), so a stale timer can't touch a newer effect of the same kind on the same target.
- Periodic effects (bleeding) reschedule themselves only while active. They keep rescheduling even when the next tick falls past the current end, because the effect may be extended before then.
- The queue can accumulate no-op timers after many changes. That's cheap today; revisit if profiling says otherwise.
- Speed 0 actors never become ready again after acting. An actor with no `Speed` isn't scheduled at all.
- The player's action is applied by the turn entry point (`game/src/time.rs`), which then runs the world. Input that `game/src/command.rs` refuses up front (moving into a known wall) is neither applied nor followed by world time: it costs nothing and only logs a message. Anything that should happen "between turns" must be a timer or an actor, never frontend code.
- Out of scope for now: activities/interruption, a reality bubble (every actor everywhere is scheduled), and duration-modifier events (resistances).

## Relations
- part_of [[Decisions]]
