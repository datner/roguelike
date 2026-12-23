//! `Resolve`: the mutation capability (docs/plans/game-split.md, Cutting the giant and Part
//! access). An applier (a command's Do) takes `&mut Resolve` and changes the world only through
//! its primitives; a handler keeps `&GameState`, reads, and pushes commands. No command's Do is a
//! method here: an applier that wants damage pushes `Damage`, so its Consider and Attempt run.
//!
//! Slice 5 builds it beside `state.world` (expand, migrate, contract); slice 7 makes the
//! bracket's Do its only constructor.

use hecs::{Component, DynamicBundle, Entity, Query};

use crate::base::action::ActionId;
use crate::base::blueprint::BlueprintError;
use crate::base::command::Command;
use crate::base::entity::Position;
use crate::base::fx::Fx;
use crate::base::skill_book::SkillBook;
use crate::base::spawn::Spawn;
use crate::base::stands::Stands;
use crate::base::state::{GameState, Kept, Memory, MessageLog, Reads};
use crate::base::time::{Tick, Timer};
use crate::base::view;
use crate::map::Map;
use crate::rng::Rngs;

/// The primitives of the mutation capability, one trait for what holds it: `Resolve` (an
/// applier's), `Building` (a world under construction) and `GameState` itself, which code that
/// already holds the whole state (generation, load, tests) uses: no `Resolve` holder can reach a
/// `GameState`.
/// An owner verb serving both appliers and building (`health::refresh`) takes `&mut impl Mutate`;
/// one that pushes commands takes `&mut Resolve`. Static dispatch only.
pub trait Mutate {
    fn reads(&self) -> Reads<'_>;
    /// The skill book, which an owner verb reads (`health::refresh`'s Toughness).
    fn skills(&self) -> &SkillBook;
    /// The fields an applier writes besides parts, as one split borrow.
    fn beside(&mut self) -> Beside<'_>;
    /// `entity`'s parts as the shape `Q` names (`&mut Health`, or a `#[derive(hecs::Query)]`
    /// struct when a rule touches more than one), `None` when it is gone or lacks a required
    /// one. Plain references: no guard, no run-time borrow check. Only a part's owner module
    /// names `&mut Part` (scripts/owners.tsv).
    fn parts<Q: Query>(&mut self, entity: Entity) -> Option<Q::Item<'_>>;
    fn give<C: Component>(&mut self, entity: Entity, component: C);
    fn give_all(&mut self, entity: Entity, bundle: impl DynamicBundle);
    /// Replaces `entity`'s `Old` with `new` in one archetype move (a state swap).
    fn exchange<Old: Component, New: Component>(&mut self, entity: Entity, new: New);
    fn take<T: Component>(&mut self, entity: Entity) -> Option<T>;
    fn forget<T: Component>(&mut self, entity: Entity);
    fn drop_entity(&mut self, entity: Entity);
    fn attach(&mut self, owner: Entity, thing: Entity);
    fn detach(&mut self, owner: Entity, thing: Entity);
    fn stow(&mut self, owner: Entity, item: Entity);
    fn unstow(&mut self, owner: Entity, item: Entity);
    fn put_on(&mut self, owner: Entity, item: Entity, part: u32);
    fn take_off(&mut self, owner: Entity, item: Entity);
    /// Puts `entity` on tile `to`, whether or not it stood anywhere: the arrival half of the
    /// `Position` owner (`relocate` is the move). `Stands` is told in the same breath.
    fn place(&mut self, entity: Entity, to: (i32, i32))
    where
        Self: Sized,
    {
        self.give(entity, Position { x: to.0, y: to.1 });
        self.beside().stands.put(entity, to);
    }
    /// Takes `entity` off the ground (picked up, spent, stashed): it stands nowhere after.
    fn lift(&mut self, entity: Entity)
    where
        Self: Sized,
    {
        self.forget::<Position>(entity);
        self.beside().stands.leave(entity);
    }
    /// Despawns `entity` with everything it holds, attached and carried, all the way down.
    fn drop_with_holdings(&mut self, entity: Entity)
    where
        Self: Sized,
    {
        crate::holding::drop_with_holdings(self, entity);
    }
}

/// The fields of the state an applier or a generator writes besides parts, as one split borrow
/// (so `log` and `rngs` can be held at once). Not here: `world`, `now`, the queues, `timers`,
/// `player`, `blueprints`, `next_spawn_seq`, `seed`, `events`, `turn` and `reaping`: the kernel's.
pub struct Beside<'a> {
    pub map: &'a mut Map,
    pub stands: &'a mut Stands,
    pub log: &'a mut MessageLog,
    pub fx: &'a mut Vec<Fx>,
    pub rngs: &'a mut Rngs,
    pub memory: &'a mut Memory,
    pub place: &'a mut crate::base::dive::Place,
    pub dives: &'a mut u32,
    pub phase: &'a mut String,
    pub kept: &'a mut Kept,
    pub vaults: &'a mut Vec<crate::base::floor::Placed>,
    pub halls: &'a mut Vec<Vec<(i32, i32)>>,
    pub explore_slivers: &'a mut bool,
    pub last_hurt: &'a mut Option<(String, i32, bool, bool)>,
    pub game_over: &'a mut bool,
    pub death: &'a mut Option<view::DeathView>,
    pub resting: &'a mut bool,
    pub last_rest: &'a mut Option<u64>,
    pub lit_everywhere: &'a mut bool,
    pub given: &'a mut crate::base::content::Content,
}

impl GameState {
    fn beside(&mut self) -> Beside<'_> {
        Beside {
            map: &mut self.map,
            stands: &mut self.stands,
            log: &mut self.log,
            fx: &mut self.fx,
            rngs: &mut self.rngs,
            memory: &mut self.memory,
            place: &mut self.place,
            dives: &mut self.dives,
            phase: &mut self.phase,
            kept: &mut self.kept,
            vaults: &mut self.vaults,
            halls: &mut self.halls,
            explore_slivers: &mut self.explore_slivers,
            last_hurt: &mut self.last_hurt,
            game_over: &mut self.game_over,
            death: &mut self.death,
            resting: &mut self.resting,
            last_rest: &mut self.last_rest,
            lit_everywhere: &mut self.lit_everywhere,
            given: &mut self.given,
        }
    }
}

/// Transitional: slice 12 deletes it with `state_mut`, so a caller still passing a `GameState`
/// to an owner verb stops compiling.
impl Mutate for GameState {
    fn reads(&self) -> Reads<'_> {
        GameState::reads(self)
    }
    fn skills(&self) -> &SkillBook {
        self.blueprints.skills()
    }
    fn beside(&mut self) -> Beside<'_> {
        self.beside()
    }
    fn parts<Q: Query>(&mut self, entity: Entity) -> Option<Q::Item<'_>> {
        self.world.query_one_mut::<Q>(entity).ok()
    }
    fn give<C: Component>(&mut self, entity: Entity, component: C) {
        GameState::give(self, entity, component);
    }
    fn give_all(&mut self, entity: Entity, bundle: impl DynamicBundle) {
        GameState::give_all(self, entity, bundle);
    }
    fn exchange<Old: Component, New: Component>(&mut self, entity: Entity, new: New) {
        GameState::exchange::<Old, New>(self, entity, new);
    }
    fn take<T: Component>(&mut self, entity: Entity) -> Option<T> {
        GameState::take::<T>(self, entity)
    }
    fn forget<T: Component>(&mut self, entity: Entity) {
        GameState::forget::<T>(self, entity);
    }
    fn drop_entity(&mut self, entity: Entity) {
        GameState::drop_entity(self, entity);
    }
    fn attach(&mut self, owner: Entity, thing: Entity) {
        GameState::attach(self, owner, thing);
    }
    fn detach(&mut self, owner: Entity, thing: Entity) {
        GameState::detach(self, owner, thing);
    }
    fn stow(&mut self, owner: Entity, item: Entity) {
        GameState::stow(self, owner, item);
    }
    fn unstow(&mut self, owner: Entity, item: Entity) {
        GameState::unstow(self, owner, item);
    }
    fn put_on(&mut self, owner: Entity, item: Entity, part: u32) {
        GameState::put_on(self, owner, item, part);
    }
    fn take_off(&mut self, owner: Entity, item: Entity) {
        GameState::take_off(self, owner, item);
    }
}

/// `Mutate` for a wrapper of a `&mut GameState` named `state`: one implementation, so `Resolve`
/// and `Building` cannot differ.
macro_rules! mutate_via_state {
    ($ty:ident) => {
        impl Mutate for $ty<'_> {
            fn reads(&self) -> Reads<'_> {
                self.state.reads()
            }
            fn skills(&self) -> &SkillBook {
                self.state.blueprints.skills()
            }
            fn beside(&mut self) -> Beside<'_> {
                self.state.beside()
            }
            fn parts<Q: Query>(&mut self, entity: Entity) -> Option<Q::Item<'_>> {
                Mutate::parts::<Q>(&mut *self.state, entity)
            }
            fn give<C: Component>(&mut self, entity: Entity, component: C) {
                self.state.give(entity, component);
            }
            fn give_all(&mut self, entity: Entity, bundle: impl DynamicBundle) {
                self.state.give_all(entity, bundle);
            }
            fn exchange<Old: Component, New: Component>(&mut self, entity: Entity, new: New) {
                self.state.exchange::<Old, New>(entity, new);
            }
            fn take<T: Component>(&mut self, entity: Entity) -> Option<T> {
                self.state.take::<T>(entity)
            }
            fn forget<T: Component>(&mut self, entity: Entity) {
                self.state.forget::<T>(entity);
            }
            fn drop_entity(&mut self, entity: Entity) {
                self.state.drop_entity(entity);
            }
            fn attach(&mut self, owner: Entity, thing: Entity) {
                self.state.attach(owner, thing);
            }
            fn detach(&mut self, owner: Entity, thing: Entity) {
                self.state.detach(owner, thing);
            }
            fn stow(&mut self, owner: Entity, item: Entity) {
                self.state.stow(owner, item);
            }
            fn unstow(&mut self, owner: Entity, item: Entity) {
                self.state.unstow(owner, item);
            }
            fn put_on(&mut self, owner: Entity, item: Entity, part: u32) {
                self.state.put_on(owner, item, part);
            }
            fn take_off(&mut self, owner: Entity, item: Entity) {
                self.state.take_off(owner, item);
            }
        }
    };
}

/// A world under construction (generation, populate, load); constructor private to `base`.
pub struct Building<'a> {
    state: &'a mut GameState,
}

impl<'a> Building<'a> {
    pub fn new(state: &'a mut GameState) -> Self {
        Self { state }
    }

    /// The fields a generator writes besides parts (`Beside`).
    pub fn beside(&mut self) -> Beside<'_> {
        self.state.beside()
    }
}

mutate_via_state!(Building);

/// `pub` while `Spawn` is; the lift (slice 13) makes it `pub` with its constructor still
/// private to core.
pub struct Resolve<'a> {
    /// The state itself: only `base` code may hold it (`bracket_with_resolve`).
    pub(in crate::base) state: &'a mut GameState,
}

impl<'a> Resolve<'a> {
    /// Visible only inside `base`: the bracket's Do, the bookkeeping resolver and `health`.
    pub fn new(state: &'a mut GameState) -> Self {
        Self { state }
    }

    /// The world as it stands, for the applier's reads.
    pub fn state(&self) -> &GameState {
        self.state
    }

    /// The fields an applier writes besides parts, as one split borrow (`Beside`).
    pub fn beside(&mut self) -> Beside<'_> {
        self.state.beside()
    }

    /// Schedules `timer` at `at`: add only, ADR 0006's timestamps stay the kernel's.
    pub fn schedule(&mut self, at: Tick, timer: Timer) {
        crate::base::time::schedule(self.state, at, timer);
    }

    /// The id the next minted action gets.
    pub fn next_action_id(&self) -> ActionId {
        self.state.turn.next_id()
    }

    pub fn spawn(&mut self, spawn: Spawn) -> Result<Entity, BlueprintError> {
        self.state.spawn(spawn)
    }

    /// Queues `command` behind the running one; the queue stamps its cause.
    pub fn push(&mut self, command: Command) {
        self.state.commands.push_back(command);
    }
}

mutate_via_state!(Resolve);
