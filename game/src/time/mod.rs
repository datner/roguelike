//! The turn loop: who acts next and how a command becomes a turn.
//!
//! The scheduler never walks tick by tick: it jumps the clock straight to
//! the next tick where a timer is due or an actor becomes ready. At one tick,
//! due timers fire first (in stable effect order), then ready actors act in
//! `SpawnSeq` order. It stops when the player is ready, so the frontend can
//! ask for input.

pub use crate::base::time::*;

use crate::ai;
use crate::command::Wait;
use crate::command::{Command, reject_input};
use crate::entity::{Dead, Energy, SpawnSeq, Speed};
use crate::input::PlayerAction;
use crate::state::GameState;
use hecs::Entity;

/// What one scheduler step did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Timer(Timer),
    Actor(Entity),
    /// The clock jumped to this tick.
    Clock(Tick),
    PlayerReady,
    GameOver,
    /// Nothing is scheduled and nobody can ever act.
    Idle,
}

/// Applies the player's action as a command for `state.player`, recomputes
/// their field of view once it has fully resolved, then runs the world until
/// the player is ready to act again (or the game ends). An action that names
/// what the player lacks (`resolve::command`), or input refused by
/// `command::reject_input`, does none of that.
pub fn take_turn(state: &mut GameState, action: PlayerAction) {
    if let Some(command) = crate::resolve::command(state, action) {
        submit(state, command);
    }
}

/// The player's `command`, as a turn: refused (`reject_input`, no time
/// spent), or applied and the world run until the player is ready again.
/// Whether it was taken.
pub(crate) fn submit(state: &mut GameState, command: Command) -> bool {
    if state.fate.over || reject_input(state, &command) {
        return false;
    }
    let turn = state.fx().len();
    let health_of = |state: &GameState| {
        state
            .part::<crate::entity::Health>(state.player())
            .map_or(0, |health| health.current)
    };
    let health = health_of(state);
    state.log.begin_turn(health);
    crate::technique::end_chain(state, state.player(), &command);
    crate::effect::end_brace(state, state.player());
    state.run(command);
    state.run(Command::UpdateFov);
    state.run(Command::KeepLedger(state.player()));
    advance(state);
    // The world moved on while the others acted (a carried light, smoke, a door): look again, so
    // the view the player is handed, and a save taken now, describe the world as it stands. Load
    // rebuilds the view from the world, so a stale one would flip tiles on reload.
    state.run(Command::UpdateFov);
    let after = health_of(state);
    state.log.settle(after);
    crate::fx::tell_heard(state, turn..);
    true
}

/// Runs timers and non-player actors until the player is ready, the game is
/// over, or nothing is left to happen.
pub fn advance(state: &mut GameState) {
    while !matches!(step(state), Step::PlayerReady | Step::GameOver | Step::Idle) {}
}

pub(crate) fn step(state: &mut GameState) -> Step {
    if state.fate.over {
        return Step::GameOver;
    }
    if let Some(timer) = state.timers.pop_due(state.now) {
        state.run_timer(timer);
        return Step::Timer(timer);
    }
    if let Some(actor) = next_ready(state) {
        if actor == state.player() {
            return Step::PlayerReady;
        }
        act(state, actor);
        return Step::Actor(actor);
    }
    match ticks_until_next(state) {
        Some(ticks) => {
            state.run_step_command(Command::AdvanceClock { ticks });
            Step::Clock(state.now)
        }
        None => Step::Idle,
    }
}

/// The ready actor (energy >= 0) that spawned first. `Dead` actors are
/// never scheduled.
fn next_ready(state: &GameState) -> Option<Entity> {
    state
        .select::<(Entity, &Energy, &SpawnSeq)>()
        .without::<&Dead>()
        .iter()
        .filter(|(_, energy, _)| energy.0 >= 0)
        .min_by_key(|&(_, _, seq)| *seq)
        .map(|(entity, _, _)| entity)
}

fn energy(state: &GameState, actor: Entity) -> Option<i64> {
    state.part::<Energy>(actor).map(|e| e.0)
}

fn act(state: &mut GameState, actor: Entity) {
    let before = energy(state, actor);
    let command = next_command(state, actor);
    crate::technique::end_chain(state, actor, &command);
    crate::effect::end_brace(state, actor);
    state.run(command);
    // Every AI decision costs energy; if a bug ever breaks that, waiting
    // keeps the scheduler from spinning on a forever-ready actor.
    if before.is_some() && energy(state, actor) >= before {
        state.run(Command::from(Wait { actor }));
    }
}

/// What a ready non-player actor does: what stirs, notices, routes and
/// sprints for it is applied first, then `ai::decide`'s command is returned.
/// Shared with the property that an intent matches it.
pub(crate) fn next_command(state: &mut GameState, actor: Entity) -> Command {
    if let Some(wake) = crate::sleep::stir(state, actor) {
        state.run(wake);
    }
    if let Some(notice) = ai::notice(state, actor) {
        state.run(notice);
    }
    if let Some(morale) = ai::morale(state, actor) {
        let broke = matches!(morale, Command::Break(_));
        state.run(morale);
        // A break with nowhere to run is followed at once by the stand.
        if broke && let Some(stand) = ai::morale(state, actor) {
            state.run(stand);
        }
    }
    if let Some(route) = ai::route(state, actor) {
        state.run(route);
    }
    if let Some(sprint) = crate::sprint::decide(state, actor) {
        state.run(sprint);
    }
    ai::decide(state, actor)
}

/// Ticks until the next timer is due or an actor becomes ready. Only called
/// when nothing is due and nobody is ready now, so the result is > 0.
fn ticks_until_next(state: &GameState) -> Option<u64> {
    let timer = state.timers.next_due().map(|at| at.since(state.now));
    let actor = state
        .select::<(&Speed, &Energy)>()
        .without::<&Dead>()
        .iter()
        .filter(|(speed, _)| speed.0 > 0)
        .map(|(speed, energy)| energy.0.unsigned_abs().div_ceil(u64::from(speed.0)))
        .min();
    timer.into_iter().chain(actor).min()
}

#[cfg(test)]
mod tests;
