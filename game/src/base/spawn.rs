//! `Spawn`: what to create and where it goes (ADR 0008). The rules that
//! register and place it stay in `spawn`, which re-exports these.

use hecs::{Entity, EntityBuilder};

use crate::base::blueprint::BlueprintId;

pub(crate) enum Source {
    Blueprint(String),
    Id(BlueprintId),
    /// Nothing but what registration adds; tests build these up by hand.
    #[cfg(any(test, feature = "testing"))]
    Blank,
}

/// Where the entity goes once spawned.
#[derive(Clone, Copy)]
pub(crate) enum Held {
    /// In the owner's `Attachments`, not on a body part (an effect, say).
    Attached(Entity),
    #[cfg(test)]
    Equipped(Entity, u32),
    /// In the owner's `Inventory`, or a quiver's or launcher's.
    Carried(Entity),
}

pub(crate) struct Spawn {
    pub(crate) source: Source,
    /// Added on top of the blueprint's, before registration.
    pub(crate) components: EntityBuilder,
    pub(crate) held: Option<Held>,
    /// Applied after registration, so they override what it assigns.
    #[cfg(test)]
    pub(crate) overrides: EntityBuilder,
}
