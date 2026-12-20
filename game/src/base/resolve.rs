//! `Resolve`: the mutation capability (docs/plans/game-split.md, Cutting the giant and Part
//! access). An applier (a command's Do) takes `&mut Resolve` and changes the world only through
//! its primitives; a handler keeps `&GameState`, reads, and pushes commands. No command's Do is a
//! method here: an applier that wants damage pushes `Damage`, so its Consider and Attempt run.
//!
//! Slice 5 builds it beside `state.world` (expand, migrate, contract); slice 7 makes the
//! bracket's Do its only constructor.

use hecs::{Component, DynamicBundle, Entity, Query};

use crate::blueprint::BlueprintError;
use crate::command::Command;
use crate::spawn::Spawn;
use crate::state::GameState;

/// A world under construction (generation, populate, load); constructor private to `base`.
pub(crate) struct Building<'a> {
    state: &'a mut GameState,
}

#[expect(dead_code, reason = "the generators convert onto it in slices 8 to 11")]
impl<'a> Building<'a> {
    pub(in crate::base) fn new(state: &'a mut GameState) -> Self {
        Self { state }
    }

    pub(crate) fn state_mut(&mut self) -> &mut GameState {
        self.state
    }

    pub(crate) fn attach(&mut self, owner: Entity, thing: Entity) {
        self.state.attach(owner, thing);
    }

    pub(crate) fn stow(&mut self, owner: Entity, item: Entity) {
        self.state.stow(owner, item);
    }

    pub(crate) fn put_on(&mut self, owner: Entity, item: Entity, part: u32) {
        self.state.put_on(owner, item, part);
    }
}

/// `pub(crate)` while `Spawn` is; the lift (slice 13) makes it `pub` with its constructor still
/// private to core.
pub(crate) struct Resolve<'a> {
    state: &'a mut GameState,
}

#[expect(
    dead_code,
    reason = "the primitives the group slices (game-split 8 to 11) convert appliers onto"
)]
impl<'a> Resolve<'a> {
    /// Visible only inside `base`: the bracket's Do, the bookkeeping resolver and `health`.
    pub(in crate::base) fn new(state: &'a mut GameState) -> Self {
        Self { state }
    }

    /// For appliers not yet on the primitives (`ViaVerb`); slice 12 deletes it.
    pub(crate) fn state_mut(&mut self) -> &mut GameState {
        self.state
    }

    /// The world as it stands, for the applier's reads.
    pub(crate) fn state(&self) -> &GameState {
        self.state
    }

    /// `entity`'s parts as the shape `Q` names (`&mut Health`, or a `#[derive(hecs::Query)]`
    /// struct when a rule touches more than one), `None` when it is gone or lacks a required
    /// one. Plain references: no guard, no run-time borrow check. Only a part's owner module
    /// names `&mut Part` (scripts/owners.tsv).
    pub(crate) fn parts<Q: Query>(&mut self, entity: Entity) -> Option<Q::Item<'_>> {
        self.state.world.query_one_mut::<Q>(entity).ok()
    }

    pub(crate) fn give<C: Component>(&mut self, entity: Entity, component: C) {
        self.state.give(entity, component);
    }

    pub(crate) fn give_all(&mut self, entity: Entity, bundle: impl DynamicBundle) {
        self.state.give_all(entity, bundle);
    }

    /// Replaces `entity`'s `Old` with `new` in one archetype move (a state swap).
    pub(crate) fn exchange<Old: Component, New: Component>(&mut self, entity: Entity, new: New) {
        self.state.exchange::<Old, New>(entity, new);
    }

    pub(crate) fn take<T: Component>(&mut self, entity: Entity) -> Option<T> {
        self.state.take::<T>(entity)
    }

    pub(crate) fn forget<T: Component>(&mut self, entity: Entity) {
        self.state.forget::<T>(entity);
    }

    pub(crate) fn spawn(&mut self, spawn: Spawn) -> Result<Entity, BlueprintError> {
        self.state.spawn(spawn)
    }

    pub(crate) fn drop_entity(&mut self, entity: Entity) {
        self.state.drop_entity(entity);
    }

    pub(crate) fn attach(&mut self, owner: Entity, thing: Entity) {
        self.state.attach(owner, thing);
    }

    pub(crate) fn detach(&mut self, owner: Entity, thing: Entity) {
        self.state.detach(owner, thing);
    }

    pub(crate) fn stow(&mut self, owner: Entity, item: Entity) {
        self.state.stow(owner, item);
    }

    pub(crate) fn unstow(&mut self, owner: Entity, item: Entity) {
        self.state.unstow(owner, item);
    }

    pub(crate) fn put_on(&mut self, owner: Entity, item: Entity, part: u32) {
        self.state.put_on(owner, item, part);
    }

    pub(crate) fn take_off(&mut self, owner: Entity, item: Entity) {
        self.state.take_off(owner, item);
    }

    /// Queues `command` behind the running one; the queue stamps its cause.
    pub(crate) fn push(&mut self, command: Command) {
        self.state.commands.push_back(command);
    }
}
