//! The reasons an action can be refused for: the `ReasonId` and the table.
//!
//! They live in `base` now (docs/plans/game-split.md): `base::reason` holds the
//! id, `base::reasons` the table and its words. This module keeps the old paths
//! while the two are merged.

pub(crate) use crate::base::reason::*;
pub(crate) use crate::base::reasons::*;
