//! A reason's id. The table that names reasons from `data/reasons.ron` stays in `reason`, which
//! re-exports this.

/// Index into the reasons, in file order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ReasonId(pub(crate) u16);
