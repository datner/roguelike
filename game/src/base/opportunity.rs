//! The free blow's payload and what its verb says about itself. The rules that
//! decide it stay in `opportunity`, which re-exports this.

use hecs::Entity;

use crate::base::action::{On, Verb};
use crate::base::provoked::Provoked;
use crate::base::state::GameState;
use crate::base::strike::Struck;

/// An opportunist's free blow at `mover`, for what it `provoked`: a reaction
/// to the mover's Commit, so it counts toward `MAX_REACTIONS`, costs the
/// opportunist no time and ends no chain of a form. It reports how a strike
/// landed (`None` for a shot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FreeBlow {
    pub opportunist: Entity,
    pub mover: Entity,
    pub provoked: Provoked,
}

impl Verb for FreeBlow {
    const NAME: &'static str = "FreeBlow";
    type Ask = ();
    type Result = Option<Struck>;

    fn actor(&self) -> Entity {
        self.opportunist
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.opportunist), Some(self.mover)]
    }
}

impl FreeBlow {
    pub(crate) fn on(&self, _state: &GameState) -> On {
        On::Creature(self.mover)
    }

    pub(crate) fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    pub(crate) fn ask(&self, _state: &GameState) {}
}
