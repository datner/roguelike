//! Components: plain data stored in the hecs world. Behaviour lives in
//! event handlers (see `event`) and in the command applier, never here.
//!
//! They live in `base` now (docs/plans/game-split.md): `base::entity` is the
//! module, `base::components` the earlier pieces split out of it. This module
//! keeps the old paths while the two are merged.

pub use crate::base::components::*;
pub use crate::base::entity::*;
