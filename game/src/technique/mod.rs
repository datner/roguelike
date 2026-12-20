//! Techniques (ADR 0024): special actions done with the body and what it
//! wields, such as a lunge. They share the spell's effect half (shapes,
//! aiming) but not its payment: a technique costs a turn, a recharge and
//! stamina, and its blow is an ordinary blow (`combat::blow`), so it lands,
//! grazes and trains like a bump.

mod aim;
mod defs;
mod perform;
mod ready;
mod shove;
mod view;

use hecs::Entity;

use crate::entity::{Name, Position, Technique};
use crate::holding;
use crate::state::{GameState, Reads};

pub use defs::{ComboDef, NeedDef, RiderDef, StyleBonusDef, TechniqueDef};
pub(crate) use defs::{Missing, Names};

#[expect(
    unused_imports,
    reason = "kept at its old path; no caller outside technique"
)]
pub(crate) use aim::Footprint;
pub(crate) use aim::{creature_at, fired, footprint, loosed, marked, refusal, shaped};
#[cfg(test)]
pub(crate) use perform::land;
pub(crate) use perform::{
    Perform, PerformRules, land_resolve, stagger, stagger_resolve, telegraphed, winding_up,
};
#[cfg_attr(
    not(test),
    expect(
        unused_imports,
        reason = "kept at its old path; no caller outside technique"
    )
)]
pub(crate) use ready::inspect;
pub(crate) use ready::{Ready, end_chain, ready, stamina};
#[expect(
    unused_imports,
    reason = "kept at its old path; no caller outside technique"
)]
pub(crate) use ready::{Refusal, need_words};
#[expect(
    unused_imports,
    reason = "kept at its old path; no caller outside technique"
)]
pub(crate) use shove::Landing;
#[cfg_attr(
    not(test),
    expect(
        unused_imports,
        reason = "kept at its old path; no caller outside technique"
    )
)]
pub(crate) use shove::shove;
pub(crate) use shove::{Ends, ride, shove_landing};
pub use view::{StyleChange, TechniqueView, techniques};

#[cfg(test)]
use crate::{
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
    view::ItemRef,
};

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
    crate::explore::known_hazards(state)
        .contains(&to)
        .then_some("Something sharp lies there. Step again to go anyway.")
}

#[cfg(test)]
mod tests;
