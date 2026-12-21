//! What a cast costs and the price-taking payload, as values. The rules that
//! price a cast and take it stay in `spell`, which re-exports these.

use hecs::Entity;

use crate::base::action::{On, Verb};
use crate::base::state::{GameState, Reads};
use crate::entity::{BlocksMovement, Dead, Health, Position};

/// Whether a living creature or a blocker stands on `tile`: what a shape's
/// tiles and a shove's landing both stop at, so it is base's one read.
pub(crate) fn occupied(reads: Reads<'_>, tile: (i32, i32)) -> bool {
    reads
        .select::<(&Position, Option<&Health>, Option<&BlocksMovement>)>()
        .without::<&Dead>()
        .iter()
        .any(|(pos, health, blocks)| {
            (pos.x, pos.y) == tile && (health.is_some() || blocks.is_some())
        })
}

/// What a cast costs, set in its Consider by the discipline that claimed it,
/// and taken by `Pay`'s Do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Price {
    /// The spell recharges for this many ticks.
    Recharge(u64),
    Mana(u32),
    /// Heat banked on the caster, which may vent.
    Heat(u32),
    /// The caster's own health.
    Blood(i32),
    /// The scroll is used up.
    UseUp,
}

/// `caster` pays for a cast what the discipline that claimed it priced in
/// `Consider<Cast>`: the cast's first consequence, its own action so a part
/// may answer it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pay {
    pub caster: Entity,
    pub spell: Entity,
    pub price: Price,
}

impl Verb for Pay {
    const NAME: &'static str = "Pay";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.caster
    }

    fn on(&self, _state: &GameState) -> On {
        On::Item(self.spell)
    }

    /// A consequence: the cast has paid its energy.
    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) {}
}
