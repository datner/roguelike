//! The cache verbs' payloads. The rules that offer and take finds stay in
//! `cache`, which re-exports these.

use hecs::Entity;

use crate::base::action::{On, Verb};
use crate::base::state::GameState;

/// `actor` took `item`, one of a cache's offered finds: the rest of its group are lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Forfeit {
    pub actor: Entity,
    pub item: Entity,
}

impl Verb for Forfeit {
    const NAME: &'static str = "Forfeit";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.item)]
    }
}

impl Forfeit {
    pub(crate) fn on(&self, _state: &GameState) -> On {
        On::Item(self.item)
    }

    /// A consequence of the pick-up, which paid.
    pub(crate) fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    pub(crate) fn ask(&self, _state: &GameState) {}
}
