//! Game time (ADR 0006): the global `Tick` clock and the timer queue.

use std::collections::BTreeMap;

use hecs::Entity;
use serde::{Deserialize, Serialize};

use crate::base::command::Command;
use crate::base::entity::{Energy, SpawnSeq, Speed};
use crate::base::state::GameState;
use crate::cost::TICKS_PER_TURN;

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Tick(pub u64);

impl Tick {
    pub fn after(self, ticks: u64) -> Tick {
        Tick(self.0.saturating_add(ticks))
    }

    /// Ticks from `earlier` to `self`; 0 if `earlier` is later.
    pub fn since(self, earlier: Tick) -> u64 {
        self.0.saturating_sub(earlier.0)
    }

    /// The turn number shown to the player.
    pub fn turn(self) -> u64 {
        self.0 / TICKS_PER_TURN
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TimerKind {
    BleedTick,
    ExpireEffect,
    Regenerate,
    LastOut,
}

/// Something to do at a tick. Timers are idempotent checks against the
/// current state, never trusted as the source of truth: firing one for an
/// entity that is gone, or whose deadline moved, does nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Timer {
    ExpireEffect(Entity),
    BleedTick(Entity),
    Regenerate(Entity),
    /// A laid thing's `Lasts` may have run out (`laid::last_out`).
    LastOut(Entity),
}

impl Timer {
    pub(crate) fn entity(self) -> Entity {
        match self {
            Timer::ExpireEffect(entity)
            | Timer::BleedTick(entity)
            | Timer::Regenerate(entity)
            | Timer::LastOut(entity) => entity,
        }
    }

    pub(crate) fn kind(self) -> TimerKind {
        match self {
            Timer::ExpireEffect(_) => TimerKind::ExpireEffect,
            Timer::BleedTick(_) => TimerKind::BleedTick,
            Timer::Regenerate(_) => TimerKind::Regenerate,
            Timer::LastOut(_) => TimerKind::LastOut,
        }
    }

    pub(crate) fn command(self) -> Command {
        match self {
            Timer::ExpireEffect(effect) => Command::from(crate::base::verbs::ExpireEffect(effect)),
            Timer::BleedTick(effect) => crate::base::verbs::BleedTick(effect).into(),
            Timer::Regenerate(holder) => crate::base::verbs::Regenerate(holder).into(),
            Timer::LastOut(thing) => crate::base::verbs::LastOut(thing).into(),
        }
    }
}

/// A timer's place in time. `order` belongs to the entity, so rescheduling an
/// expiry cannot move it behind or ahead of other effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TimerKey {
    pub at: Tick,
    pub order: SpawnSeq,
    pub kind: TimerKind,
}

/// Timers keyed by due tick and stable entity order. Repeated scheduling of
/// the same logical timer at the same tick replaces it rather than creating
/// another apparent event.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Timers {
    pub(crate) queue: BTreeMap<TimerKey, Timer>,
    pub(crate) next_seq: u64,
}

impl Timers {
    pub(crate) fn schedule(&mut self, at: Tick, timer: Timer, order: Option<SpawnSeq>) {
        let order = order.unwrap_or(SpawnSeq(self.next_seq));
        self.queue.insert(
            TimerKey {
                at,
                order,
                kind: timer.kind(),
            },
            timer,
        );
        self.next_seq += 1;
    }

    pub fn next_due(&self) -> Option<Tick> {
        self.queue.first_key_value().map(|(key, _)| key.at)
    }

    pub(crate) fn next_for(&self, timer: Timer) -> Option<Tick> {
        self.queue
            .iter()
            .find(|(_, queued)| **queued == timer)
            .map(|(key, _)| key.at)
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub(crate) fn pop_due(&mut self, now: Tick) -> Option<Timer> {
        if self.next_due()? > now {
            return None;
        }
        self.queue.pop_first().map(|(_, timer)| timer)
    }
}

/// Schedules through the entity's stable spawn order. Entities without one
/// (only dangling test timers) keep a unique fallback order.
pub(crate) fn schedule(state: &mut GameState, at: Tick, timer: Timer) {
    let order = state.part::<SpawnSeq>(timer.entity()).map(|seq| *seq);
    state.timers.schedule(at, timer, order);
}

/// Spends `cost` of `actor`'s energy. Actors without `Energy` (not
/// scheduled, e.g. in tests) act for free. This module is the one writer of
/// `Energy` (the `energy-owner` rule, ADR 0043): what is spent here and what
/// the clock grants below are the whole of who acts when.
pub(crate) fn spend_energy(
    state: &mut impl crate::base::resolve::Mutate,
    actor: Entity,
    cost: i64,
) {
    if let Some(energy) = state.parts::<&mut Energy>(actor) {
        energy.0 = energy.0.saturating_sub(cost);
    }
}

/// `AdvanceClock` applier: moves the clock and grants every actor
/// `speed × ticks` energy.
pub(crate) fn advance_clock(state: &mut GameState, ticks: u64) {
    state.now = state.now.after(ticks);
    let ticks = i64::try_from(ticks).unwrap_or(i64::MAX);
    for (speed, energy) in state.world.query_mut::<(&Speed, &mut Energy)>() {
        energy.0 = energy
            .0
            .saturating_add(i64::from(speed.0).saturating_mul(ticks));
    }
}
