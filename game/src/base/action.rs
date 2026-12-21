//! The action vocabulary core names: what a verb acts on, how it finds it, and who
//! refused it. The action record and the rules over these stay in `action`, which
//! re-exports them.

use hecs::Entity;

use crate::base::reason::ReasonId;

/// What an action acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum On {
    Creature(Entity),
    Tile(i32, i32),
    Item(Entity),
    Nothing,
}

impl On {
    /// The entity whose holders hear the action's `On` side, if any. A tile
    /// is no entity: a hazard on it would be.
    pub(crate) fn entity(self) -> Option<Entity> {
        match self {
            On::Creature(entity) | On::Item(entity) => Some(entity),
            On::Tile(..) | On::Nothing => None,
        }
    }
}

/// How an action finds what it acts on: a small, closed set, because each is
/// resolver code (ADR 0037). What an action *is* is its means, which is data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Reach {
    /// A creature beside the actor: a melee strike.
    Contact,
    /// A creature the wielded weapon's shape catches beside or behind a melee
    /// blow's target (`Strikes`): it lands where the shape says, so no reach refuses it.
    Shaped,
    /// A shot or throw, which finds its target along a line: a shot's odds
    /// are previewed as this, so the contact rule never refuses one.
    Flight,
    /// What a cast's or technique's footprint catches. Whether its strikes
    /// roll odds is its means', not its reach's.
    Footprint,
    /// A tile, its occupant or whoever enters it: a step.
    Place,
    /// The actor itself: a wait.
    #[default]
    Own,
}

/// Who refused an action, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Why {
    /// The holder whose part refused it; the actor, for the bracket's own
    /// refusals.
    pub by: Entity,
    pub reason: ReasonId,
}
