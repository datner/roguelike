//! What auto-explore does, a player setting saved with the game.

use serde::{Deserialize, Serialize};

/// What auto-explore does when a step finds floor items.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExploreItems {
    /// Note them and keep going.
    #[default]
    Find,
    /// Stop on them, so the player decides.
    Stop,
    /// Pick them up (a turn) and keep going.
    PickUp,
}

impl ExploreItems {
    pub(crate) fn next(self) -> Self {
        match self {
            ExploreItems::Find => ExploreItems::Stop,
            ExploreItems::Stop => ExploreItems::PickUp,
            ExploreItems::PickUp => ExploreItems::Find,
        }
    }
}
