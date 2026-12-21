//! What a strike carries and reports, as a value. The blow's rules stay in
//! `strike`, which re-exports this.

use hecs::Entity;

use crate::base::action::Reach;
use crate::base::combat::{Dice, Outcome};
use crate::base::means::MeansId;
use crate::base::skill::Launch;

/// What a strike's Do reports: how it landed, and whether a hit was critical.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Struck {
    pub outcome: Outcome,
    pub crit: bool,
}

/// `attacker` strikes `target` with `dice`. Its own module, as `Damage` is:
/// it asks (the odds) and reports (the outcome), with handlers on both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Strike {
    pub attacker: Entity,
    pub target: Entity,
    pub dice: Dice,
    /// The technique that struck it; its `uses` are the skills the strike
    /// trains, instead of the weapon's.
    pub via: Option<Entity>,
    /// Percent added to the damage rolled (a technique's `BlowMods`).
    pub damage_pct: i32,
    /// Percent more the attacker learns from it.
    pub xp_pct: u32,
    /// How it finds its target: `Contact` for a blow, `Flight` for a shot or
    /// throw (and the preview of its odds).
    pub reach: Reach,
    /// How a missile left its shooter, for a shot or throw's strike: its
    /// skills are the missile's, not the weapon's.
    pub launch: Option<Launch>,
    /// What its kind of strike is unless a part it is done with names other
    /// means (`Delivers`): the action's means is read from the world
    /// (`how_in`).
    pub means: MeansId,
}
