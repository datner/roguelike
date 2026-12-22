//! Who fights whom (ADR 0015). Until there are factions there are two sides:
//! hostile creatures and the player's. A summon is on its owner's side, so
//! a goblin shaman's summons are hostile and the player's fight for them.

use hecs::Entity;

use crate::base::entity::{Hostile, Summoned};
use crate::base::state::Reads;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Player,
    Hostile,
}

/// Summons of summons are followed this far; deeper chains count as the
/// last owner reached.
const MAX_OWNERS: usize = 4;

pub(crate) fn side(reads: Reads<'_>, entity: Entity) -> Side {
    let mut who = entity;
    for _ in 0..MAX_OWNERS {
        match reads.part::<Summoned>(who) {
            Some(summoned) => who = summoned.owner,
            None => break,
        }
    }
    if reads.part::<Hostile>(who).is_some() {
        Side::Hostile
    } else {
        Side::Player
    }
}

pub(crate) fn enemies(reads: Reads<'_>, a: Entity, b: Entity) -> bool {
    side(reads, a) != side(reads, b)
}
