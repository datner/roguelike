//! The base systems: body, space and words over `game-core` (docs/plans/base-lift.md).

pub mod area;
pub mod damage;
pub mod dungeon;
pub mod effect;
pub mod fov;
pub mod health;
pub mod hint;
pub mod light;
pub mod phase;
pub mod sleep;
pub mod surface;
pub mod telling;
pub mod vitals;

pub use game_core::*;

/// Core's `base` set plus this crate's modules, so a moved file keeps its `crate::base::` paths.
pub mod base {
    pub use crate::{dungeon, health, hint, phase, telling};
    pub use game_core::base::*;
}
