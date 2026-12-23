//! `Damage` lives in `game-base` (docs/plans/base-lift.md); what only tests need stays here.

pub(crate) use game_base::damage::*;

/// `Damage` previewed: what would get through, with nothing drawn or changed.
/// Tests use it (through `combat::preview_damage`); no frontend previews damage yet.
#[cfg(test)]
pub(crate) fn preview_dealt(state: &crate::state::GameState, damage: Damage) -> i32 {
    crate::action::preview::<_, DamageRules>(state, damage)
        .ask
        .dealt()
}
