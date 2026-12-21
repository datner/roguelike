//! The climb payload. The rules that refuse and resolve the climb stay in
//! `climb`, which re-exports this.

use hecs::Entity;

/// `actor` climbs down a chasm beside them on `item`, a rope they carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClimbDown {
    pub actor: Entity,
    pub item: Entity,
}
