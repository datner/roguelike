//! What a strike reports, as a value. The blow's rules stay in `strike`, which
//! re-exports this.

use crate::base::combat::Outcome;

/// What a strike's Do reports: how it landed, and whether a hit was critical.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Struck {
    pub outcome: Outcome,
    pub crit: bool,
}
