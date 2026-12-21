//! How a blow resolved, as a value. The odds and the blow's rules stay in `combat`,
//! which re-exports this.

use hecs::Entity;

use crate::base::damage_type::DamageTypes;

/// How `attacker` hits in melee: the dice and the stat bonus added to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Dice {
    pub min: i32,
    pub max: i32,
    pub bonus: i32,
    pub types: DamageTypes,
    /// The equipped weapon used (not for natural `Melee`), or the missile.
    pub weapon: Option<Entity>,
    /// The attacker's effective skill level at it (ADR 0017).
    pub level: u32,
    /// What its hit chance is reckoned from: `level` plus the stat modifier.
    pub accuracy: i32,
    /// A shot's launcher holds steady this many tiles; each tile beyond takes
    /// `FALLOFF_BP` off the hit chance. `None` for blows, throws and spells.
    pub steady: Option<i32>,
    /// Shot with an enemy beside the shooter: a bow wants room to draw.
    pub point_blank: bool,
    /// Drawn on the move: shot soon after another, with a step between.
    pub snap: bool,
    /// Loosed while the shooter's draw holds (docs/plans/ranged.md).
    pub aimed: bool,
    /// Percent more damage into an opening (`Spends`), from the blow's mods; 0 for
    /// what spends nothing, and for every missile.
    pub spends: u32,
}

impl Dice {
    /// The dice of one blow or missile, before skills: every field a strike's
    /// own (level, accuracy, draw state) starts at nothing.
    pub(crate) fn new(
        (min, max): (i32, i32),
        bonus: i32,
        types: DamageTypes,
        weapon: Option<Entity>,
    ) -> Self {
        Self {
            min,
            max,
            bonus,
            types,
            weapon,
            level: 0,
            accuracy: 0,
            steady: None,
            point_blank: false,
            snap: false,
            aimed: false,
            spends: 0,
        }
    }
}

/// How a blow resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Hit,
    /// Half damage, and only on-hit effects meant for grazes.
    Graze,
    /// A graze turned aside by this worn item: nothing gets through.
    Deflected(Entity),
    /// A hit turned aside whole by this worn shield: no damage, no graze.
    Blocked(Entity),
    Miss,
    /// No graze is even rolled.
    PerfectDodge,
}
