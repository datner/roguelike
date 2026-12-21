//! Techniques (ADR 0024): special actions done with the body and what it
//! wields, such as a lunge. They share the spell's effect half (shapes,
//! aiming) but not its payment: a technique costs a turn, a recharge and
//! stamina, and its blow is an ordinary blow (`combat::blow`), so it lands,
//! grazes and trains like a bump.
//!
//! Here are the data and the reads that need only it; readying, aiming and
//! performing against the fight's rules are in the top-level `technique`,
//! which re-exports this (docs/plans/game-split.md, 11j).

mod defs;
mod perform;
mod ready;
mod shove;
mod view;

use hecs::Entity;

use crate::base::components::Name;
use crate::base::entity::{Position, Technique};
use crate::base::state::{GameState, Reads};
use crate::{explore, holding};

pub use defs::{ComboDef, NeedDef, RiderDef, StyleBonusDef, TechniqueDef};
pub(crate) use defs::{Missing, Names};

#[cfg(test)]
pub(crate) use perform::stagger;
pub(crate) use perform::{Perform, stagger_resolve, telegraphed, winding_up};
#[expect(
    unused_imports,
    reason = "kept at its old path; no caller outside technique"
)]
pub(crate) use ready::need_words;
pub(crate) use ready::{
    Ready, Refusal, bonus_applies, close_chain_resolve, continues, end_chain, following, scaled,
    stamina, steps_of,
};
#[expect(
    unused_imports,
    reason = "kept at its old path; no caller outside technique"
)]
pub(crate) use shove::Landing;
#[cfg(test)]
pub(crate) use shove::shove_now;
pub(crate) use shove::{Ends, ride, shove_landing};
pub use view::{StyleChange, TechniqueView};

/// The techniques `creature` knows, in the order it learned them.
pub(crate) fn known(reads: Reads<'_>, creature: Entity) -> Vec<Entity> {
    holding::attached(reads, creature)
        .into_iter()
        .filter(|&thing| reads.part::<Technique>(thing).is_some())
        .collect()
}

/// Whether `creature` knows a technique called `name` (its bare noun).
pub(crate) fn knows(reads: Reads<'_>, creature: Entity, name: &str) -> bool {
    known(reads, creature).into_iter().any(|technique| {
        reads
            .part::<Name>(technique)
            .is_some_and(|known| known.0 == name)
    })
}

pub(crate) fn name(reads: Reads<'_>, technique: Entity) -> String {
    reads
        .part::<Name>(technique)
        .map_or_else(|| "technique".to_string(), |name| name.0.clone())
}

/// Why the player's step in `dir` deserves a second thought: it ends on a
/// tile a wind-up in view will strike (docs/plans/fights-2.md). A bump at a
/// creature is no step, so it is never warned; a swap with your own summon
/// is. The frontend's flow decides what a warning does.
pub fn step_warning(state: &GameState, dir: crate::input::Dir) -> Option<&'static str> {
    let at = *state.part::<Position>(state.player)?;
    let (dx, dy) = dir.delta();
    let to = (at.x + dx, at.y + dy);
    if crate::command::fightable_at(state, state.player, to) {
        return None;
    }
    if telegraphed(state).contains(&to) {
        return Some("A blow is about to land there. Step again to go anyway.");
    }
    // A hazard seen on the tile (caltrops) hurts whoever steps onto it.
    explore::known_hazards(state)
        .contains(&to)
        .then_some("Something sharp lies there. Step again to go anyway.")
}
