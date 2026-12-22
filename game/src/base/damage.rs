//! The damage payload: what a `Damage` command carries and what its Consider asks.
//! The rules over it (the `Verb` impl, handlers, armor sums) stay in `damage`, which
//! re-exports these.

use hecs::Entity;

use crate::base::action::Verb;
use crate::base::command::DamageCause;
use crate::base::damage_type::{Armor, DamageTypes};

/// `amount` of `cause` at `target`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Damage {
    pub target: Entity,
    pub amount: i32,
    pub cause: DamageCause,
}

/// What `Consider<Damage>` asks: the amount, leaned by the phase first
/// (docs/plans/phases.md), and the resistance parts add, which `dealt` sums
/// against this blow's kinds. The one place that sum is made, so a real hit and
/// a preview agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Taken {
    pub amount: i32,
    pub armor: Armor,
    pub types: DamageTypes,
}

impl Verb for Damage {
    const NAME: &'static str = "Damage";
    type Ask = Taken;
    /// The damage dealt, after armor.
    type Result = i32;

    /// Whoever did it. A fall has none, so the victim: it is its own.
    fn actor(&self) -> Entity {
        match self.cause {
            DamageCause::Melee { attacker, .. } | DamageCause::Ranged { attacker, .. } => attacker,
            DamageCause::Spell { caster, .. } => caster,
            DamageCause::Effect { effect } => effect,
            DamageCause::Fall => self.target,
        }
    }

    /// Only the victim: a blow lands whether or not its giver still lives, and
    /// an effect's own entity may be gone.
    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.target), None]
    }
}

impl Taken {
    /// What gets through: `amount` less the gathered armor against this blow's
    /// kinds, never negative.
    pub fn dealt(&self) -> i32 {
        (self.amount - self.armor.against(self.types)).max(0)
    }
}
