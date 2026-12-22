//! What a strike carries and reports, as a value. The blow's rules stay in
//! `strike`, which re-exports this.

use hecs::Entity;

use crate::base::action::{Reach, Verb};
use crate::base::combat::{Dice, Odds, Outcome};
use crate::base::means::MeansId;
use crate::base::skill::Launch;

impl Verb for Strike {
    const NAME: &'static str = "Strike";
    type Ask = Odds;
    type Result = Struck;

    fn actor(&self) -> Entity {
        self.attacker
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.attacker), Some(self.target)]
    }
}

impl Strike {
    /// A plain strike: no technique, nothing added, at arm's length.
    pub(crate) fn of(attacker: Entity, target: Entity, dice: Dice) -> Self {
        Self {
            attacker,
            target,
            dice,
            via: None,
            damage_pct: 0,
            xp_pct: 0,
            reach: Reach::Contact,
            launch: None,
            means: MeansId::MELEE,
        }
    }

    /// A shot's or throw's strike: it finds its target by flight, and trains
    /// what the missile trains.
    pub(crate) fn flown(attacker: Entity, target: Entity, dice: Dice, launch: Launch) -> Self {
        Self {
            reach: Reach::Flight,
            launch: Some(launch),
            means: MeansId::MISSILE,
            ..Self::of(attacker, target, dice)
        }
    }

    /// A cast's or a rune's strike at a creature its footprint caught: it
    /// always lands, so only its damage is drawn (`via` the spell, whose
    /// skills it names; a cast trains them once, in its own Do).
    pub(crate) fn caught(caster: Entity, target: Entity, dice: Dice, via: Option<Entity>) -> Self {
        Self {
            via,
            reach: Reach::Footprint,
            means: MeansId::SPELL,
            ..Self::of(caster, target, dice)
        }
    }
}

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
