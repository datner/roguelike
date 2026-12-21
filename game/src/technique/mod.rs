//! Techniques' rules (ADR 0024): readying, aiming and performing one against
//! the fight's rules (`combat`, `ranged`, `spell`). The data, and the reads
//! that need only it, are in `base::technique`, re-exported here so every
//! caller names `crate::technique::…` (docs/plans/game-split.md, 11j).

mod aim;
mod perform;
mod ready;
mod view;

pub use crate::base::technique::*;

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
pub use view::techniques;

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

#[cfg(test)]
mod tests;
