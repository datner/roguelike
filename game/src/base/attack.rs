//! The bump payload. The rules that run its blows stay in `assembly::attack`,
//! which re-exports this.

use hecs::Entity;

/// A bump at `target`: the weapon's blow at it, then its shape's (a shove, a
/// sweep, a thrust).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Attack {
    pub attacker: Entity,
    pub target: Entity,
}
