//! `Spawn`: what to create and where it goes (ADR 0008). The rules that
//! register and place it stay in `spawn`, which re-exports these.

use hecs::{Component, Entity, EntityBuilder};

use crate::base::blueprint::BlueprintId;
use crate::base::entity::Position;

pub enum Source {
    Blueprint(String),
    Id(BlueprintId),
    /// Nothing but what registration adds; tests build these up by hand.
    #[cfg(any(test, feature = "testing"))]
    Blank,
}

/// Where the entity goes once spawned.
#[derive(Clone, Copy)]
pub enum Held {
    /// In the owner's `Attachments`, not on a body part (an effect, say).
    Attached(Entity),
    #[cfg(any(test, feature = "testing"))]
    Equipped(Entity, u32),
    /// In the owner's `Inventory`, or a quiver's or launcher's.
    Carried(Entity),
}

pub struct Spawn {
    pub source: Source,
    /// Added on top of the blueprint's, before registration.
    pub components: EntityBuilder,
    pub held: Option<Held>,
    /// Applied after registration, so they override what it assigns.
    #[cfg(any(test, feature = "testing"))]
    pub overrides: EntityBuilder,
}

impl Spawn {
    fn of(source: Source) -> Self {
        Self {
            source,
            components: EntityBuilder::new(),
            held: None,
            #[cfg(any(test, feature = "testing"))]
            overrides: EntityBuilder::new(),
        }
    }

    /// The blueprint named `name`, e.g. `"Goblin"`.
    pub fn blueprint(name: &str) -> Self {
        Self::of(Source::Blueprint(name.to_string()))
    }

    pub fn id(id: BlueprintId) -> Self {
        Self::of(Source::Id(id))
    }

    #[cfg(any(test, feature = "testing"))]
    pub fn blank() -> Self {
        Self::of(Source::Blank)
    }

    /// Adds `component`, replacing the blueprint's of the same type.
    pub fn with(mut self, component: impl Component) -> Self {
        self.components.add(component);
        self
    }

    pub fn at(self, x: i32, y: i32) -> Self {
        self.with(Position { x, y })
    }

    pub fn attached_to(mut self, owner: Entity) -> Self {
        self.held = Some(Held::Attached(owner));
        self
    }

    /// Carried by `owner` (inert), or in the quiver or launcher `owner` is.
    pub fn carried_by(mut self, owner: Entity) -> Self {
        self.held = Some(Held::Carried(owner));
        self
    }
}
