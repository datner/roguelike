//! Changing the world: `Spawn` creates, the checked helpers change.

use hecs::Entity;

use crate::blueprint::BlueprintError;
use crate::holding;
use crate::spawn::{Held, Source, Spawn};
use crate::state::GameState;

impl GameState {
    /// Creates what `spawn` describes and registers it and its equipment with
    /// the scheduler: a `SpawnSeq` each, for tie-breaking and save order,
    /// and, for anything with a `Speed`, `Energy(0)` so it can act on the
    /// tick it appears. The only way to create entities (ADR 0008); clippy
    /// rejects `World::spawn` elsewhere in `game`.
    pub(crate) fn spawn(&mut self, mut spawn: Spawn) -> Result<Entity, BlueprintError> {
        let entity = match spawn.source {
            Source::Blueprint(name) => {
                let id = self
                    .blueprints
                    .id(&name)
                    .ok_or(BlueprintError::UnknownBlueprint(name))?;
                self.blueprints.spawn_id(&mut self.world, id)?
            }
            Source::Id(id) => self.blueprints.spawn_id(&mut self.world, id)?,
            #[cfg(any(test, feature = "testing"))]
            Source::Blank => self.spawn_blank(),
        };
        // Extras go in before registration, so a `Speed` among them counts.
        self.give_all(entity, spawn.components.build());
        self.register(entity);
        #[cfg(test)]
        self.give_all(entity, spawn.overrides.build());
        crate::health::start(self, entity);
        crate::rest::start(self, entity);
        crate::laid::start(self, entity);
        crate::skill::start(self, entity);

        let world = &mut self.world;
        match spawn.held {
            Some(Held::Attached(owner)) => holding::attach(world, owner, entity),
            #[cfg(test)]
            Some(Held::Equipped(owner, part)) => holding::put_on(world, owner, entity, part),
            Some(Held::Carried(owner)) => holding::stow(world, owner, entity),
            None => {}
        }
        Ok(entity)
    }

    /// Writes `component` onto `entity`, replacing one of its type: the
    /// checked way to change an entity outside `Spawn`. A gone entity is a
    /// bug (a stale id is a queued command's to skip before it gets here), so
    /// a test or debug build stops on it; a release build does nothing rather
    /// than panic. `give_all` is the same for a tuple or a built bundle.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked write: existence is asserted here"
    )]
    pub(crate) fn give<C: hecs::Component>(&mut self, entity: Entity, component: C) {
        debug_assert!(self.world.contains(entity), "give to a gone entity");
        let _ = self.world.insert_one(entity, component);
    }

    /// `give` for several components at once (a tuple, or `EntityBuilder::build`).
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked bundle write: existence is asserted here"
    )]
    pub(crate) fn give_all(&mut self, entity: Entity, bundle: impl hecs::DynamicBundle) {
        debug_assert!(self.world.contains(entity), "give to a gone entity");
        let _ = self.world.insert(entity, bundle);
    }

    /// `entity`'s component of type `T`, taken off it if it has one. `None`
    /// when the entity is gone or never had it: for a queued effect that may
    /// outlive its target. Where absence is not expected, a caller that needs
    /// the value says what it means with `expect`.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked take: absence is an Option, not a discard"
    )]
    pub(crate) fn take<T: hecs::Component>(&mut self, entity: Entity) -> Option<T> {
        self.world.remove_one::<T>(entity).ok()
    }

    /// Drops `entity`'s `T` if it has one: `take` for when the value is not
    /// wanted and absence is expected.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked forget: absence is expected"
    )]
    pub(crate) fn forget<T: hecs::Component>(&mut self, entity: Entity) {
        let _ = self.world.remove_one::<T>(entity);
    }

    /// Despawns `entity` if it still exists: for what may already be gone.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked despawn: absence is expected"
    )]
    pub(crate) fn drop_entity(&mut self, entity: Entity) {
        if self.world.contains(entity) {
            let _ = self.world.despawn(entity);
        }
    }

    #[cfg(any(test, feature = "testing"))]
    #[expect(
        clippy::disallowed_methods,
        reason = "the blank half of GameState::spawn, which registers it"
    )]
    fn spawn_blank(&mut self) -> Entity {
        self.world.spawn(())
    }
}
