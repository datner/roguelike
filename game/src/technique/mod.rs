//! Techniques' rules (ADR 0024): readying, aiming and performing one against
//! the fight's rules (`combat`, `ranged`, `spell`). The data, and the reads
//! that need only it, are in `base::technique`, re-exported here so every
//! caller names `crate::technique::…` (docs/plans/game-split.md, 11j).

mod aim;
// This `perform` (the fight's rules) is meant to hide the data one the glob below re-exports.
#[allow(hidden_glob_reexports)]
mod perform;
mod ready;
mod shove;
mod view;

pub use crate::base::technique::*;

/// Why the player's step in `dir` deserves a second thought: it ends on a
/// tile a wind-up in view will strike (docs/plans/fights-2.md). A bump at a
/// creature is no step, so it is never warned; a swap with your own summon
/// is. The frontend's flow decides what a warning does.
pub fn step_warning(
    state: &crate::state::GameState,
    dir: crate::input::Dir,
) -> Option<&'static str> {
    let at = *state.part::<crate::base::entity::Position>(state.player())?;
    let (dx, dy) = dir.delta();
    let to = (at.x + dx, at.y + dy);
    if crate::command::fightable_at(state, state.player(), to) {
        return None;
    }
    if telegraphed(state).contains(&to) {
        return Some("A blow is about to land there. Step again to go anyway.");
    }
    // A hazard seen on the tile (caltrops) hurts whoever steps onto it.
    crate::explore::known_hazards(state)
        .contains(&to)
        .then_some("Something sharp lies there. Step again to go anyway.")
}

#[expect(
    unused_imports,
    reason = "kept at its old path; no caller outside technique"
)]
pub(crate) use aim::Footprint;
pub(crate) use aim::{creature_at, fired, footprint, loosed, marked, refusal, shaped};
#[cfg(test)]
pub(crate) use perform::land;
pub(crate) use perform::{PerformRules, land_resolve};
#[cfg_attr(
    not(test),
    expect(
        unused_imports,
        reason = "kept at its old path; no caller outside technique"
    )
)]
pub(crate) use ready::inspect;
pub(crate) use ready::ready;
pub(crate) use shove::ride;
#[cfg(test)]
pub(crate) use shove::shove_now;
pub use view::techniques;

#[cfg(test)]
use crate::{
    base::input::ItemRef,
    combat::{self, BlowMods},
    command::Command,
    cost::TICKS_PER_TURN,
    entity::{
        Area, Blow, Combo, Dash, Need, Performed, Pool, Recharging, Rider, Shape, Stamina,
        StyleBonus,
    },
    map::Tile,
    ranged,
    skill::{self, Domain, SkillId},
    spell,
};

#[cfg(test)]
mod tests;
