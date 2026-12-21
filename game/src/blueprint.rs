//! Blueprints: the RON content, resolved into the set every table hangs on.
//!
//! They live in `base` now (docs/plans/game-split.md): `base::blueprint` holds
//! the id and the error, `base::blueprints` the loader and the set. This module
//! keeps the old paths while the two are merged.

pub use crate::base::blueprint::*;
pub use crate::base::blueprints::*;
