//! The still look of floor, wall and chasm lives in `game-base`
//! (docs/plans/base-lift.md); `of_place` reads camp's walls for where the
//! player is, so it stays here beside the re-export.

pub use game_base::surface::*;

/// The salt and walls of where the player is. The place is the salt, so two
/// floors don't share a pattern.
pub(crate) fn of_place(state: &crate::state::GameState) -> (u64, Walls) {
    use crate::dive::Place;
    match &state.place {
        Place::Camp => (
            0,
            crate::camp::camp(&state.blueprints)
                .map(|camp| camp.walls)
                .unwrap_or_default(),
        ),
        Place::Floor {
            dungeon,
            dive,
            floor,
            ..
        } => (
            u64::from(*dive) * 1000 + u64::from(*floor),
            crate::dungeon::dungeon(&state.blueprints, dungeon)
                .and_then(|d| d.walls.at(*floor).copied())
                .unwrap_or_default(),
        ),
    }
}
