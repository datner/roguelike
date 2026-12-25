//! Kept path: this module lives in `base` now (docs/plans/game-split.md).

pub use crate::base::save::*;

/// Loads a save and rebuilds the event handlers a state cannot carry.
pub fn read(
    text: &str,
    blueprints: crate::blueprint::Blueprints,
) -> Result<crate::state::GameState, crate::base::save::LoadError> {
    let mut state = crate::base::save::read_raw(
        text,
        blueprints,
        crate::start::event_registry(),
        crate::assembly::route::ROUTING,
    )?;
    if let crate::base::dive::Place::Floor { dungeon, .. } = &state.place
        && crate::base::dungeon::dungeon(&state.blueprints, dungeon).is_none()
    {
        return Err(crate::base::save::LoadError::UnknownDungeon(
            dungeon.clone(),
        ));
    }
    // The view is not saved: it is what the player sees from where they stand.
    crate::fov::update(&mut state);
    Ok(state)
}

/// The camp sidecar's format; bumped on any change to it. A sidecar of another version reads as
/// no camp, as a missing one does (ADR 0008: no migrations).
pub const CAMP_VERSION: u32 = 1;

/// The camp a life stands on, as the file beside its save keeps it (docs/specs/camp-generation.md,
/// The stored camp). The core save never carries it: the layout is this crate's type and shares no
/// data with the core save, so it is its own document and `to_ron` stays byte-stable. Compact, not
/// pretty: the cell sets and wear are already run-packed.
pub fn camp_to_ron(state: &crate::state::GameState) -> Result<String, ron::Error> {
    ron::ser::to_string(&(CAMP_VERSION, crate::camp::layout(state)))
}

/// The layout `camp_to_ron` wrote, or `None` for text of another version or no sense.
pub fn camp_from_ron(text: &str) -> Option<crate::camp::CampLayout> {
    let (version, layout): (u32, crate::camp::CampLayout) = ron::from_str(text).ok()?;
    (version == CAMP_VERSION).then_some(layout)
}

/// Rebuilds a game from `to_ron` output, event handlers included.
pub fn from_ron(
    text: &str,
    blueprints: crate::blueprint::Blueprints,
) -> Result<crate::state::GameState, crate::base::save::LoadError> {
    let table = blueprints.damage_types().clone();
    crate::damage_type::scoped(&table, || read(text, blueprints))
}
