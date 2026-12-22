//! What rest reads as a value. The rules that spend and schedule rest stay
//! in `rest`, which re-exports this.

use crate::base::entity::{Regeneration, RestBudget};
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
