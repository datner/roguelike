//! Reading parts (docs/plans/game-split.md, Part access): one entity asked for typed parts.
//!
//! Every read is generic over `T: Component`, never over hecs's `ComponentRef`, so a reader
//! cannot ask for `&mut T`: a `Ref` only derefs to `&T`. That makes `&GameState` read-only
//! once `world` is private (game-split slice 12); until then `state.world` still hands out
//! `&mut` through `&self`, which the `world-uses` ratchet retires. Iteration goes through
//! `select`, in `SpawnSeq` order, so no rule depends on hecs's archetype order (ADR 0006, 0008).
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

use crate::base::entity::SpawnSeq;
use crate::base::state::GameState;

#[derive(Clone, Copy)]
pub struct Reads<'a>(&'a World);

impl<'a> Reads<'a> {
    pub fn of(world: &'a World) -> Self {
        Reads(world)
    }
    /// `entity`'s `T`, `None` when it is gone or lacks one. The `Ref` is a borrow guard: keep it
    /// a local, never store or return it.
    pub fn part<T: Component>(&self, entity: Entity) -> Option<Ref<'a, T>> {
        self.0.get::<&T>(entity).ok()
    }

    /// One entity asked several questions (a view building an item's facts): cheaper and
    /// clearer than a `part` call per question. `None` when it is gone.
    /// How many entities exist (a preview's `Scratch` is checked empty by it).
    pub fn len(&self) -> usize {
        self.0.len() as usize
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn entity(&self, entity: Entity) -> Option<EntityView<'a>> {
        self.0.entity(entity).ok().map(|inner| EntityView { inner })
    }

    /// Every entity matching `Q`, iterated in `SpawnSeq` order (see `Select`).
    pub fn select<Q: Query + QueryShared>(&self) -> Select<'a, Q> {
        Select(
            self.0.query::<(&'static SpawnSeq, Q)>(),
            std::marker::PhantomData,
        )
    }
}

/// A query over what `GameState::spawn` made (everything in a running game carries a
/// `SpawnSeq`). `with`/`without` keep the hecs chain; `iter` collects and sorts by `SpawnSeq`,
/// so no rule depends on hecs's archetype order (ADR 0006, 0008), which a save does not keep.
pub struct Select<'a, Q: Query, I: Query = (&'static SpawnSeq, Q)>(
    QueryBorrow<'a, I>,
    std::marker::PhantomData<Q>,
);

impl<'a, Q: Query, I: Query> Select<'a, Q, I> {
    pub fn with<R: Query>(self) -> Select<'a, Q, hecs::With<I, R>> {
        Select(self.0.with::<R>(), std::marker::PhantomData)
    }

    pub fn without<R: Query>(self) -> Select<'a, Q, hecs::Without<I, R>> {
        Select(self.0.without::<R>(), std::marker::PhantomData)
    }
}

impl<Q: Query, I: Query> Select<'_, Q, I>
where
    I: for<'q> Query<Item<'q> = (&'q SpawnSeq, Q::Item<'q>)>,
{
    /// The matches in `SpawnSeq` order.
    pub fn iter(&mut self) -> std::vec::IntoIter<Q::Item<'_>> {
        let mut seqs = Vec::new();
        let mut found = Vec::new();
        for (seq, item) in self.0.iter() {
            seqs.push((*seq, found.len()));
            found.push(Some(item));
        }
        sort(&mut seqs);
        let mut items = Vec::with_capacity(found.len());
        for (_, index) in seqs {
            items.extend(found[index].take());
        }
        items.into_iter()
    }
}

/// Sorts the keys apart from what they lead to, so the sort is compiled once and not again for
/// every query in the game.
fn sort(seqs: &mut [(SpawnSeq, usize)]) {
    seqs.sort_unstable();
}

impl GameState {
    /// Seats the player a start has spawned. Assembly only, before the first turn.
    pub fn seat_player(&mut self, player: Entity) {
        self.player = player;
    }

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

    /// Every entity matching `Q`, in `SpawnSeq` order (`Select`). Only what
    /// `GameState::spawn` made carries a `SpawnSeq`, which is everything in a running game.
    pub fn select<Q: Query + QueryShared>(&self) -> Select<'_, Q> {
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
