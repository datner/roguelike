//! Kept path: this module lives in `base` now (docs/plans/game-split.md).

pub use crate::base::save::*;

/// Loads a save and rebuilds the event handlers a state cannot carry.
pub fn read(
    text: &str,
    blueprints: crate::blueprint::Blueprints,
) -> Result<crate::state::GameState, crate::base::save::LoadError> {
    let mut state = crate::base::save::read_raw(text, blueprints)?;
    if let crate::base::dive::Place::Floor { dungeon, .. } = &state.place
        && crate::base::dungeon::dungeon(&state.blueprints, dungeon).is_none()
    {
        return Err(crate::base::save::LoadError::UnknownDungeon(
            dungeon.clone(),
        ));
    }
    state.events = crate::assembly::event_registry();
    state.routing = crate::assembly::route::ROUTING;
    Ok(state)
}

/// Rebuilds a game from `to_ron` output, event handlers included.
pub fn from_ron(
    text: &str,
    blueprints: crate::blueprint::Blueprints,
) -> Result<crate::state::GameState, crate::base::save::LoadError> {
    let table = blueprints.damage_types().clone();
    crate::damage_type::scoped(&table, || read(text, blueprints))
}
