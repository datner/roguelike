//! An action: what anything does, and the turn that holds it (ADR 0037).
//!
//! It lives in `base` now (docs/plans/game-split.md): `base::action` holds the
//! vocabulary (the record's types, `Verb` and `Rules`), `base::turn` the turn
//! log and the rules left on `Verb` until slice 12. This module keeps the old
//! paths while the two are merged.

pub(crate) use crate::base::action::*;
pub(crate) use crate::base::turn::*;
