//! What an action is (ADR 0037): the `Means` value and the table that names it.
//!
//! They live in `base` now (docs/plans/game-split.md): `base::means` holds the
//! value, `base::means_table` the table. This module keeps the old paths while
//! the two are merged.

pub(crate) use crate::base::means::*;
pub(crate) use crate::base::means_table::*;
