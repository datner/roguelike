//! The climb payload. The rules that refuse and resolve the climb stay in
//! `climb`, which re-exports this.

use hecs::Entity;

use crate::base::action::{On, Verb};
use crate::base::cost;
use crate::base::state::GameState;

/// `actor` climbs down a chasm beside them on `item`, a rope they carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClimbDown {
    pub actor: Entity,
    pub item: Entity,
}

impl Verb for ClimbDown {
    const NAME: &'static str = "ClimbDown";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.item)]
    }
}

impl ClimbDown {
    pub(crate) fn on(&self, _state: &GameState) -> On {
        On::Item(self.item)
    }

    pub(crate) fn cost(&self, _state: &GameState) -> Option<i64> {
        Some(cost::CLIMB)
    }

    pub(crate) fn ask(&self, _state: &GameState) {}
}
