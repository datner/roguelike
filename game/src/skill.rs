//! Skills (ADR 0017): how well a creature does what it does, grown by doing it.
//!
//! They live in `base` now (docs/plans/game-split.md): `base::skill` holds the
//! ids and the domain, `base::skill_book` the book and the rules over it. This
//! module keeps the old paths while the two are merged.

pub use crate::base::skill::*;
pub use crate::base::skill_book::*;
