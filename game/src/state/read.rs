//! Reading parts (docs/plans/game-split.md, Part access): one entity asked for typed parts.
//!
//! Every read is generic over `T: Component`, never over hecs's `ComponentRef`, so a reader
//! cannot ask for `&mut T`: a `Ref` only derefs to `&T`. That makes `&GameState` read-only
//! once `world` is private (game-split slice 12); until then `state.world` still hands out
//! `&mut` through `&self`, which the `world-uses` ratchet retires. Iteration goes through `ids`,
//! in `SpawnSeq` order, so no rule depends on hecs's archetype order (ADR 0006, 0008).
//!
//! Writing through a read does not compile:
//!
//! ```compile_fail
//! fn heal(state: &game::state::GameState, e: hecs::Entity) {
//!     state.part::<&mut game::entity::Health>(e).unwrap().current = 0;
//! }
//! ```
//!
//! ```compile_fail
//! fn heal(state: &game::state::GameState, e: hecs::Entity) {
//!     let view = state.entity(e).unwrap();
//!     view.get::<&mut game::entity::Health>().unwrap().current = 0;
//! }
//! ```

use hecs::{Component, Entity, EntityRef, Query, QueryBorrow, QueryShared, Ref, World};

use crate::entity::SpawnSeq;
use crate::state::GameState;

#[derive(Clone, Copy)]
pub struct Reads<'a>(&'a World);

impl<'a> Reads<'a> {
    pub(crate) fn of(world: &'a World) -> Self {
        Reads(world)
    }
    /// `entity`'s `T`, `None` when it is gone or lacks one. The `Ref` is a borrow guard: keep it
    /// a local, never store or return it.
    pub fn part<T: Component>(&self, entity: Entity) -> Option<Ref<'a, T>> {
        self.0.get::<&T>(entity).ok()
    }

    /// One entity asked several questions (a view building an item's facts): cheaper and
    /// clearer than a `part` call per question. `None` when it is gone.
    pub fn entity(&self, entity: Entity) -> Option<EntityView<'a>> {
        self.0.entity(entity).ok().map(|inner| EntityView { inner })
    }

    pub fn select<Q: Query + QueryShared>(&self) -> QueryBorrow<'a, Q> {
        self.0.query::<Q>()
    }
}

impl GameState {
    pub fn reads(&self) -> Reads<'_> {
        Reads::of(&self.world)
    }

    /// `entity`'s `T`, `None` when it is gone or lacks one. The `Ref` is a borrow guard: keep it
    /// a local, never store or return it.
    pub fn part<T: Component>(&self, entity: Entity) -> Option<Ref<'_, T>> {
        self.reads().part(entity)
    }

    /// One entity asked several questions (a view building an item's facts): cheaper and
    /// clearer than a `part` call per question. `None` when it is gone.
    pub fn entity(&self, entity: Entity) -> Option<EntityView<'_>> {
        self.reads().entity(entity)
    }

    /// Every entity matching `F` (a component, a tuple, `With`/`Without`/`Or`), in `SpawnSeq`
    /// order. The caller reads each through `part` or `entity`. Only what `GameState::spawn`
    /// made carries a `SpawnSeq`, which is everything in a running game.
    pub fn ids<F: Query>(&self) -> Vec<Entity> {
        let mut found: Vec<(SpawnSeq, Entity)> = self
            .world
            .query::<(Entity, &SpawnSeq)>()
            .with::<F>()
            .iter()
            .map(|(entity, &seq)| (seq, entity))
            .collect();
        found.sort_unstable();
        found.into_iter().map(|(_, entity)| entity).collect()
    }

    pub fn select<Q: Query + QueryShared>(&self) -> QueryBorrow<'_, Q> {
        self.reads().select()
    }
}

/// One entity's parts, read-only (`GameState::entity`).
pub struct EntityView<'a> {
    inner: EntityRef<'a>,
}

impl<'a> EntityView<'a> {
    pub fn id(&self) -> Entity {
        self.inner.entity()
    }

    /// Its `T`, if it has one. Several guards of different parts may be alive at once.
    pub fn get<T: Component>(&self) -> Option<Ref<'a, T>> {
        self.inner.get::<&T>()
    }

    pub fn has<T: Component>(&self) -> bool {
        self.inner.has::<T>()
    }

    pub fn satisfies<Q: Query>(&self) -> bool {
        self.inner.satisfies::<Q>()
    }
}
