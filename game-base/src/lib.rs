//! The base systems: body, space and words over `game-core` (docs/plans/base-lift.md).

pub mod area;
pub mod dungeon;
pub mod health;
pub mod phase;
pub mod surface;

pub use game_core::*;

/// Core's `base` set plus this crate's modules, so a moved file keeps its `crate::base::` paths.
pub mod base {
    pub use crate::{dungeon, health, phase};
    pub use game_core::base::*;
}
