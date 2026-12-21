//! `Spawn`: what to create and where it goes, handed to `GameState::spawn`,
//! the only way entities are made (ADR 0008). Placement and holding are
//! described here once instead of patched on after each spawn.

use hecs::{Component, Entity, EntityBuilder};

use crate::blueprint::BlueprintId;
use crate::entity::Position;

pub(crate) use crate::base::spawn::{Held, Source, Spawn};

impl Spawn {
    fn of(source: Source) -> Self {
        Self {
            source,
            components: EntityBuilder::new(),
            held: None,
            #[cfg(test)]
            overrides: EntityBuilder::new(),
        }
    }

    /// The blueprint named `name`, e.g. `"Goblin"`.
    pub(crate) fn blueprint(name: &str) -> Self {
        Self::of(Source::Blueprint(name.to_string()))
    }

    pub(crate) fn id(id: BlueprintId) -> Self {
        Self::of(Source::Id(id))
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn blank() -> Self {
        Self::of(Source::Blank)
    }

    /// Adds `component`, replacing the blueprint's of the same type.
    pub(crate) fn with(mut self, component: impl Component) -> Self {
        self.components.add(component);
        self
    }

    pub(crate) fn at(self, x: i32, y: i32) -> Self {
        self.with(Position { x, y })
    }

    pub(crate) fn attached_to(mut self, owner: Entity) -> Self {
        self.held = Some(Held::Attached(owner));
        self
    }

    /// Carried by `owner` (inert), or in the quiver or launcher `owner` is.
    pub(crate) fn carried_by(mut self, owner: Entity) -> Self {
        self.held = Some(Held::Carried(owner));
        self
    }
}
