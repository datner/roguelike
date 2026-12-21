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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::state::tests::bare_state;
    use crate::testkit::thing;

    #[test]
    fn a_summon_takes_its_owners_side() {
        let mut state = bare_state();
        let player = state.player;
        let shaman = thing("shaman").health(5).hostile().make(&mut state);
        let wolf = thing("wolf").health(5).summoned_by(player).make(&mut state);
        let imp = thing("imp").health(5).summoned_by(shaman).make(&mut state);
        let world = &state.world;
        assert_eq!(side(Reads::of(world), wolf), Side::Player);
        assert_eq!(side(Reads::of(world), imp), Side::Hostile);
        assert!(enemies(Reads::of(world), wolf, imp));
        assert!(!enemies(Reads::of(world), player, wolf));
        assert!(enemies(Reads::of(world), player, shaman));
    }
}
