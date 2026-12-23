//! What the body's pools read as a value: the rest left and the stamina pool. The rules that
//! spend and schedule them stay in `game`'s `rest` and `technique`, which re-export these.

use hecs::Entity;

use crate::base::components::Stats;
use crate::base::entity::{Pool, PoolRates, Regeneration, RestBudget, Stamina};
use crate::base::state::GameState;

/// Health still to regain on this floor, for the status line; `None` for a
/// creature that doesn't regenerate.
pub fn budget(state: &GameState) -> Option<u32> {
    let player = state.player();
    if !state
        .entity(player)
        .is_some_and(|view| view.has::<Regeneration>())
    {
        return None;
    }
    Some(
        state
            .part::<RestBudget>(player)
            .map_or(0, |budget| budget.left),
    )
}

/// `actor`'s stamina pool and its size and pace for their stats.
pub fn stamina(state: &GameState, actor: Entity) -> Option<(Pool, PoolRates)> {
    let pool = state.part::<Stamina>(actor)?.0.clone();
    let stats = state.part::<Stats>(actor).map(|stats| *stats);
    let mut rates = pool.rates(stats);
    // The phase's StaminaRecovery, the one place it is read. A pool spans a
    // change of phase only across stairs, so reading today's rate is enough.
    let slower = crate::base::phase::rule(state, actor, |rule| match rule {
        crate::base::phase::Rule::StaminaRecovery(pct) => Some(pct),
        _ => None,
    });
    let ticks = i64::try_from(rates.regen_ticks).unwrap_or(i64::MAX);
    rates.regen_ticks = u64::try_from(crate::base::phase::grown(ticks, slower)).unwrap_or(u64::MAX);
    Some((pool, rates))
}
