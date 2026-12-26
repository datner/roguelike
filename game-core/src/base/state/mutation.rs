//! Changing the world: `Spawn` creates, the checked helpers change.

use hecs::Entity;

use crate::base::blueprint::BlueprintError;
use crate::base::spawn::{Held, Source, Spawn};
use crate::base::state::GameState;
use crate::holding;

impl GameState {
    /// Queues `command` and applies it with everything it triggers. A
    /// method, so arguments may read `self` (`state.run(Wait(state.player))`).
    pub fn run(&mut self, command: crate::base::command::Command) {
        self.commands.push_back(command);
        let routing = self.routing;
        crate::base::command::bracket::apply_commands(self, routing);
    }

    /// Queues `command` behind the ones already waiting, without applying it:
    /// the caller is inside the bracket, which drains the queue itself.
    pub fn queue(&mut self, command: crate::base::command::Command) {
        self.commands.push_back(command);
    }

    /// Runs one timer as its own scheduler step.
    pub fn run_timer(&mut self, timer: crate::base::time::Timer) {
        let routing = self.routing;
        crate::base::command::bracket::apply_timer(self, routing, timer);
    }

    /// Runs a clock step without consuming the timers it makes due: `step`
    /// reports those timers on the following iterations.
    pub fn run_step_command(&mut self, command: crate::base::command::Command) {
        let routing = self.routing;
        crate::base::command::bracket::apply_step_command(self, routing, command);
    }

    /// Creates what `spawn` describes and registers it and its equipment with
    /// the scheduler: a `SpawnSeq` each, for tie-breaking and save order,
    /// and, for anything with a `Speed`, `Energy(0)` so it can act on the
    /// tick it appears. The only way to create entities (ADR 0008); clippy
    /// rejects `World::spawn` elsewhere in `game`.
    ///
    /// Everything code adds goes into the builder before the entity exists, so it lands in its
    /// final archetype at once: the blueprint's parts, the extras, registration, and the bundles
    /// the parts' owners build from them (`health`, `rest`, `laid`, `skill`). Only what needs the
    /// entity's id (its held things, its timers) comes after.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one place entities are created; registration is in the builder"
    )]
    pub fn spawn(&mut self, mut spawn: Spawn) -> Result<Entity, BlueprintError> {
        let blueprint = match spawn.source {
            Source::Blueprint(name) => Some(
                self.blueprints
                    .id(&name)
                    .ok_or(BlueprintError::UnknownBlueprint(name))?,
            ),
            Source::Id(id) => Some(id),
            #[cfg(any(test, feature = "testing"))]
            Source::Blank => None,
        };
        let mut builder = match blueprint {
            Some(id) => self.blueprints.builder(id)?,
            None => hecs::EntityBuilder::new(),
        };
        // Extras go in before registration, so a `Speed` among them counts.
        builder.add_bundle(spawn.components.build());
        let mut registration = self.registration(&builder);
        builder.add_bundle(registration.build());
        #[cfg(any(test, feature = "testing"))]
        builder.add_bundle(spawn.overrides.build());
        let book = self.blueprints.skills();
        let lasts_out = (self.routing.starts)(&mut builder, book, self.now);
        if let Some(spark) = crate::base::skill_book::start(&builder) {
            builder.add(spark);
        }
        let entity = self.world.spawn(builder.build());
        if let Some(at) = self
            .part::<crate::base::entity::Position>(entity)
            .map(|at| (at.x, at.y))
            && let Some(seq) = self
                .part::<crate::base::entity::SpawnSeq>(entity)
                .map(|s| *s)
        {
            self.stands.put(entity, seq, at);
        }

        if let Some(id) = blueprint {
            self.blueprints.spawn_held(&mut self.world, id, entity)?;
            for item in holding::attached(self.reads(), entity)
                .into_iter()
                .take(crate::MAX_ITERATIONS)
            {
                self.register(item);
            }
        }
        (self.routing.started)(self, entity);
        if let Some(end) = lasts_out {
            crate::base::time::schedule(self, end, crate::base::time::Timer::LastOut(entity));
        }

        let world = &mut self.world;
        match spawn.held {
            Some(Held::Attached(owner)) => holding::attach(world, owner, entity),
            #[cfg(any(test, feature = "testing"))]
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
    pub fn give<C: hecs::Component>(&mut self, entity: Entity, component: C) {
        debug_assert!(self.world.contains(entity), "give to a gone entity");
        let _ = self.world.insert_one(entity, component);
    }

    /// `give` for several components at once (a tuple, or `EntityBuilder::build`).
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked bundle write: existence is asserted here"
    )]
    pub fn give_all(&mut self, entity: Entity, bundle: impl hecs::DynamicBundle) {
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
    pub fn take<T: hecs::Component>(&mut self, entity: Entity) -> Option<T> {
        self.world.remove_one::<T>(entity).ok()
    }

    /// Drops `entity`'s `T` if it has one: `take` for when the value is not
    /// wanted and absence is expected.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked forget: absence is expected"
    )]
    pub fn forget<T: hecs::Component>(&mut self, entity: Entity) {
        let _ = self.world.remove_one::<T>(entity);
    }

    /// Replaces `entity`'s `Old` with `new` in one archetype move: a state swap (`forget` then
    /// `give`) without the archetype in between. Without an `Old` it is a plain `give`.
    pub fn exchange<Old: hecs::Component, New: hecs::Component>(
        &mut self,
        entity: Entity,
        new: New,
    ) {
        debug_assert!(self.world.contains(entity), "exchange on a gone entity");
        if self.world.satisfies::<&Old>(entity) {
            let _ = self.world.exchange_one::<Old, New>(entity, new);
        } else {
            self.give(entity, new);
        }
    }

    /// Despawns `entity` if it still exists: for what may already be gone.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked despawn: absence is expected"
    )]
    pub fn drop_entity(&mut self, entity: Entity) {
        self.stands.leave(entity);
        if self.world.contains(entity) {
            let _ = self.world.despawn(entity);
        }
    }
}
