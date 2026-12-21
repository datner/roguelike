//! How a blow resolved, as a value. The odds and the blow's rules stay in `combat`,
//! which re-exports this.

use hecs::Entity;

/// How a blow resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Hit,
    /// Half damage, and only on-hit effects meant for grazes.
    Graze,
    /// A graze turned aside by this worn item: nothing gets through.
    Deflected(Entity),
    /// A hit turned aside whole by this worn shield: no damage, no graze.
    Blocked(Entity),
    Miss,
    /// No graze is even rolled.
    PerfectDodge,
}
