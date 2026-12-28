//! Synchronous, typed event dispatch.
//!
//! Handlers are registered per (event type, component type). Firing an event
//! at an entity runs every handler whose component is present on that entity
//! or on one of its `Attachments`, if the handler listens on the side it is
//! fired at. Handlers only get a shared `&World`: they may rewrite the event,
//! stop propagation, and emit commands into `ctx.out`, but they never mutate
//! the world — the command applier does that.

use std::any::{Any, TypeId};
use std::collections::BTreeMap;
use std::ops::ControlFlow;

use hecs::{Component, Entity};

use crate::base::state::Reads;
use rand_pcg::Pcg64;

use crate::base::action::{Action, ActionId, Cause};
use crate::base::blueprints::Blueprints;
use crate::base::command::Command;
use crate::base::entity::Attachments;
use crate::base::fov::Sight;
use crate::base::time::Tick;
use crate::base::turn::Turn;
use crate::map::{Grid, Terrain};
use crate::rng::{Rngs, Stream};

/// What a handler can see and do. The fields are disjoint borrows so a
/// handler can read the world while drawing from the RNG and emitting commands.
/// Fixed and typed, grown only by an ADR (0037): no container.
pub struct Ctx<'a> {
    pub reads: Reads<'a>,
    pub map: &'a Terrain,
    /// The player's view and who the player is: what perception reads
    /// (`sight`), so a handler perceives from a `Ctx` alone (ADR 0038).
    pub visible: &'a Grid<bool>,
    /// In line of the player and lit (`Memory`), for the same (ADR 0041).
    pub los: &'a Grid<bool>,
    pub lit: &'a Grid<bool>,
    pub player: Entity,
    /// Content, so a handler can name a skill or part without the state.
    pub blueprints: &'a Blueprints,
    /// The time the event fires at, so events carry no `now` of their own.
    pub now: Tick,
    /// The action whose Consider or Done this is; `None` for an event fired
    /// outside a bracket.
    pub during: Option<&'a Action>,
    /// The actions this turn has caused so far, with their exits: how a part
    /// tells whether it already answered, or what set this action off.
    pub turn: &'a Turn,
    /// The entity whose part the running handler belongs to: the target or
    /// one of its attachments. The wrapper `on` registers sets it before the
    /// handler runs; code that builds a `Ctx` outside `fire` leaves
    /// `Entity::DANGLING`.
    pub holder: Entity,
    /// The streams a handler may draw from, by subsystem: it names its own
    /// (`rng`), never another's (ADR 0005).
    pub rngs: &'a mut Rngs,
    pub out: &'a mut Out,
}

impl<'a> Ctx<'a> {
    /// The player's view, for perception (ADR 0038).
    pub fn sight(&self) -> Sight<'a> {
        Sight {
            reads: self.reads,
            map: self.map,
            visible: self.visible,
            los: self.los,
            lit: self.lit,
            player: self.player,
        }
    }

    /// The stream `stream` names, for a draw: the subsystem the drawing part
    /// belongs to chooses it, so adding a draw to one leaves the others' rolls
    /// as they were.
    pub fn rng(&mut self, stream: Stream) -> &mut Pcg64 {
        self.rngs.of(stream)
    }
}

/// Which end of an action a handler hears (ADR 0037): a Consider and a Done
/// are fired at the actor, then at what it acts on, and a handler names the
/// side it listens on, so armor softens the blows its wearer takes, never
/// the ones it gives. A fire names `Actor`, `On` or `Near`; `Both` is for
/// handlers, and hears `Actor` and `On`, never `Near`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Actor,
    On,
    Both,
    /// A bystander: what stands within `action::NEAR` of the actor or of what
    /// it acts on, and is neither (ADR 0038). Only a Commit is told here.
    Near,
}

impl Side {
    /// Whether a handler registered on `self` hears a fire at `at`.
    fn hears(self, at: Side) -> bool {
        self == at || (self == Side::Both && at != Side::Near)
    }
}

/// What handlers push, kept apart by how it runs (ADR 0037, Pushing). A
/// bracketed command pushed without a cause is given the action being
/// resolved as its cause.
#[derive(Debug, Default)]
pub struct Out {
    cause: Option<ActionId>,
    pushed: Vec<Command>,
    reacted: Vec<Command>,
}

impl Out {
    /// An `Out` for handlers of `cause`'s Consider or Done.
    pub fn of(cause: Option<ActionId>) -> Self {
        Self {
            cause,
            ..Self::default()
        }
    }

    /// A consequence: queued on `commands`, part of what is resolving.
    pub fn push(&mut self, command: Command) {
        self.pushed
            .push(command.caused_by(self.cause.map(Cause::Consequence)));
    }

    /// A reaction: queued on `set_off`, run once the action has resolved
    /// whole (a riposte).
    pub fn react(&mut self, command: Command) {
        self.reacted
            .push(command.caused_by(self.cause.map(Cause::Reaction)));
    }

    /// The consequences, then the reactions.
    pub fn into_parts(self) -> (Vec<Command>, Vec<Command>) {
        (self.pushed, self.reacted)
    }
}

type ErasedHandler<E> = Box<dyn Fn(&mut Ctx<'_>, Entity, E) -> ControlFlow<E, E>>;

///
/// Not generic over the event: who answers is worked out once for all event types, so only the
/// call itself is compiled per event. Generic, it was a tenth of `game`'s build.
struct Entry {
    priority: i32,
    side: Side,
    /// Whether `entity` carries this handler's component.
    applies_to: fn(Reads<'_>, Entity) -> bool,
}

/// One event type's handlers.
struct Handlers {
    /// Sorted by priority.
    entries: Vec<Entry>,
    /// `Vec<ErasedHandler<E>>`, index for index with `entries`.
    calls: Box<dyn Any>,
}

fn has_component<C: Component>(reads: Reads<'_>, entity: Entity) -> bool {
    reads.entity(entity).is_some_and(|e| e.has::<C>())
}

/// Handlers keyed by event type.
///
/// Dispatch order is a function of priorities and the target's attachments
/// alone: each event type's handlers have distinct priorities (enforced at
/// registration) and are kept sorted by priority. The `TypeId` map is only
/// ever used for lookup, never iterated, and registration order never matters.
#[derive(Default)]
pub struct EventRegistry {
    /// Keyed by `TypeId::of::<E>()`.
    handlers: BTreeMap<TypeId, Handlers>,
}

impl EventRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `handler` for event `E`, run for entities that carry `C`
    /// when `E` is fired at `side`.
    ///
    /// # Panics
    /// If `E` already has a handler at `priority`. Two handlers at one
    /// priority would have no order that doesn't depend on registration
    /// order; give each its own constant in `prio`.
    pub fn on<E: 'static, C: Component>(
        &mut self,
        priority: i32,
        side: Side,
        handler: impl Fn(&mut Ctx<'_>, &C, E) -> ControlFlow<E, E> + 'static,
    ) -> &mut Self {
        let call: ErasedHandler<E> = Box::new(move |ctx: &mut Ctx<'_>, holder: Entity, ev: E| {
            ctx.holder = holder;
            let reads = ctx.reads;
            match reads.part::<C>(holder) {
                Some(component) => handler(ctx, &component, ev),
                None => ControlFlow::Continue(ev),
            }
        });
        let handlers = self
            .handlers
            .entry(TypeId::of::<E>())
            .or_insert_with(|| Handlers {
                entries: Vec::new(),
                calls: Box::new(Vec::<ErasedHandler<E>>::new()),
            });
        let entry = Entry {
            priority,
            side,
            applies_to: has_component::<C>,
        };
        let at = handlers.insert(entry, std::any::type_name::<E>());
        handlers
            .calls
            .downcast_mut::<Vec<ErasedHandler<E>>>()
            .expect("handler list is keyed by its event's TypeId")
            .insert(at, call);
        self
    }

    /// Dispatches `ev` to `target`, on side `at`. Matching handlers run in
    /// ascending priority; a handler matching several holders runs for the
    /// target first, then attachments in `Vec` order. `Break` stops the rest.
    pub fn fire<E: 'static>(
        &self,
        ctx: &mut Ctx<'_>,
        target: Entity,
        at: Side,
        ev: E,
    ) -> ControlFlow<E, E> {
        let Some(handlers) = self.handlers_of::<E>() else {
            return ControlFlow::Continue(ev);
        };
        let mut ev = ev;
        for (index, holder) in self.calls(TypeId::of::<E>(), ctx.reads, target, at) {
            ev = handlers[index](ctx, holder, ev)?;
        }
        ControlFlow::Continue(ev)
    }

    fn handlers_of<E: 'static>(&self) -> Option<&Vec<ErasedHandler<E>>> {
        self.handlers.get(&TypeId::of::<E>())?.calls.downcast_ref()
    }

    /// Whether any handler of `E` hears side `at`: one lookup, so an event
    /// nobody answers there costs no search for who might.
    pub fn heard_at<E: 'static>(&self, at: Side) -> bool {
        self.any_at(TypeId::of::<E>(), at)
    }

    fn any_at(&self, event: TypeId, at: Side) -> bool {
        self.handlers
            .get(&event)
            .is_some_and(|list| list.entries.iter().any(|entry| entry.side.hears(at)))
    }

    /// Whether `E` fired at `target` on side `at` runs any handler: `target`
    /// or one of its attachments holds a part that answers it there.
    pub fn hears<E: 'static>(&self, reads: Reads<'_>, target: Entity, at: Side) -> bool {
        !self.calls(TypeId::of::<E>(), reads, target, at).is_empty()
    }

    /// The handlers (by index) `event` fired at `target` on side `at` runs, in
    /// order: its entries are sorted by (unique) priority and the holders are
    /// in slot order, so this nesting already yields (priority, slot) order.
    fn calls(
        &self,
        event: TypeId,
        reads: Reads<'_>,
        target: Entity,
        at: Side,
    ) -> Vec<(usize, Entity)> {
        let Some(Handlers { entries, .. }) = self.handlers.get(&event) else {
            return Vec::new();
        };
        let mut holders = vec![target];
        if let Some(attachments) = reads.part::<Attachments>(target) {
            holders.extend(attachments.0.iter().copied());
        }
        entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.side.hears(at))
            .flat_map(|(index, entry)| {
                holders
                    .iter()
                    .filter(move |&&holder| (entry.applies_to)(reads, holder))
                    .map(move |&holder| (index, holder))
            })
            .collect()
    }
}

impl Handlers {
    /// Puts `entry` in its place by priority, and says where that is.
    fn insert(&mut self, entry: Entry, event: &str) -> usize {
        let priority = entry.priority;
        match self
            .entries
            .binary_search_by_key(&priority, |entry| entry.priority)
        {
            Ok(_) => panic!("event {event} already has a handler at priority {priority}"),
            Err(at) => {
                self.entries.insert(at, entry);
                at
            }
        }
    }
}

impl EventRegistry {
    /// `fire`, telling `trace` after each handler which holder's part ran and
    /// the event before and after it, so a caller can name what changed
    /// (legibility: odds that carry their reasons; who refused a Consider).
    /// Same order, same result.
    pub fn fire_traced<E: 'static + Clone>(
        &self,
        ctx: &mut Ctx<'_>,
        target: Entity,
        at: Side,
        ev: E,
        trace: &mut dyn FnMut(Entity, &E, &E),
    ) -> ControlFlow<E, E> {
        let Some(handlers) = self.handlers_of::<E>() else {
            return ControlFlow::Continue(ev);
        };
        let mut ev = ev;
        for (index, holder) in self.calls(TypeId::of::<E>(), ctx.reads, target, at) {
            let before = ev.clone();
            match handlers[index](ctx, holder, ev) {
                ControlFlow::Continue(after) => {
                    trace(holder, &before, &after);
                    ev = after;
                }
                ControlFlow::Break(after) => {
                    trace(holder, &before, &after);
                    return ControlFlow::Break(after);
                }
            }
        }
        ControlFlow::Continue(ev)
    }
}

/// The event as it stands, whether or not propagation was stopped.
pub fn settle<E>(flow: ControlFlow<E, E>) -> E {
    match flow {
        ControlFlow::Continue(ev) | ControlFlow::Break(ev) => ev,
    }
}

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "dispatch tests on a bare World with test-only components; never a GameState, never saved"
)]
mod tests {
    use super::*;
    use crate::map::{Grid, Tile};
    use hecs::World;

    struct Trace(Vec<&'static str>);

    struct A;
    struct B;
    struct Absent;

    fn record(
        label: &'static str,
    ) -> impl Fn(&mut Ctx<'_>, &A, Trace) -> ControlFlow<Trace, Trace> {
        move |_, _, mut t| {
            t.0.push(label);
            ControlFlow::Continue(t)
        }
    }

    fn record_b(
        label: &'static str,
    ) -> impl Fn(&mut Ctx<'_>, &B, Trace) -> ControlFlow<Trace, Trace> {
        move |_, _, mut t| {
            t.0.push(label);
            ControlFlow::Continue(t)
        }
    }

    fn run(
        registry: &EventRegistry,
        world: &World,
        target: Entity,
    ) -> (ControlFlow<Trace, Trace>, Vec<Command>) {
        run_at(registry, world, target, Side::Actor)
    }

    fn run_at(
        registry: &EventRegistry,
        world: &World,
        target: Entity,
        at: Side,
    ) -> (ControlFlow<Trace, Trace>, Vec<Command>) {
        let map = Grid::new(1, 1, Tile::Floor);
        let mut rngs = Rngs::new(0, 0);
        let mut out = Out::default();
        let mut ctx = Ctx {
            reads: Reads::of(world),
            map: &map,
            visible: &Grid::new(1, 1, false),
            los: &Grid::new(1, 1, false),
            lit: &Grid::new(1, 1, false),
            player: Entity::DANGLING,
            blueprints: &Blueprints::default(),
            now: Tick::default(),
            during: None,
            turn: &Turn::default(),
            holder: Entity::DANGLING,
            rngs: &mut rngs,
            out: &mut out,
        };
        let flow = registry.fire(&mut ctx, target, at, Trace(Vec::new()));
        (flow, out.into_parts().0)
    }

    #[test]
    fn a_handler_hears_only_its_own_side() {
        let mut world = World::new();
        let target = world.spawn((A,));
        let mut registry = EventRegistry::new();
        registry.on(1, Side::Actor, record("actor"));
        registry.on(2, Side::On, record("on"));
        registry.on(3, Side::Both, record("both"));

        let heard = |at| trace(run_at(&registry, &world, target, at).0);
        assert_eq!(heard(Side::Actor), ["actor", "both"]);
        assert_eq!(heard(Side::On), ["on", "both"]);
    }

    fn trace(flow: ControlFlow<Trace, Trace>) -> Vec<&'static str> {
        settle(flow).0
    }

    #[test]
    fn handlers_run_in_priority_order_across_target_and_attachments() {
        let mut world = World::new();
        let gear = world.spawn((B,));
        let target = world.spawn((A, Attachments(vec![gear])));

        let mut registry = EventRegistry::new();
        registry.on(20, Side::Actor, record("target A @20"));
        registry.on(10, Side::Actor, record_b("gear B @10"));
        registry.on(30, Side::Actor, record_b("gear B @30"));

        let (flow, _) = run(&registry, &world, target);
        assert_eq!(trace(flow), ["gear B @10", "target A @20", "gear B @30"]);
    }

    /// Labels its holder, so traces show which entity a handler ran for.
    struct Tag(&'static str);

    fn record_tag(t: &Tag, mut trace: Trace) -> ControlFlow<Trace, Trace> {
        trace.0.push(t.0);
        ControlFlow::Continue(trace)
    }

    #[test]
    fn one_handler_runs_for_the_target_then_attachments_in_vec_order() {
        let mut world = World::new();
        let first = world.spawn((Tag("first"),));
        let second = world.spawn((Tag("second"),));
        let target = world.spawn((Tag("target"), Attachments(vec![second, first])));

        let mut registry = EventRegistry::new();
        registry.on::<Trace, Tag>(0, Side::Actor, |_, tag, t| record_tag(tag, t));

        let (flow, _) = run(&registry, &world, target);
        assert_eq!(trace(flow), ["target", "second", "first"]);
    }

    #[test]
    fn a_handler_hears_the_holder_of_its_part() {
        let mut world = World::new();
        let gear = world.spawn((Tag("gear"),));
        let target = world.spawn((Tag("target"), Attachments(vec![gear])));

        let mut registry = EventRegistry::new();
        // The handler is given the part, not its holder: it names the holder
        // it ran for through `ctx.holder`.
        registry.on::<Trace, Tag>(0, Side::Actor, |ctx, _, mut t| {
            let held = ctx.reads.part::<Tag>(ctx.holder).expect("holds the part");
            t.0.push(held.0);
            ControlFlow::Continue(t)
        });

        let (flow, _) = run(&registry, &world, target);
        assert_eq!(trace(flow), ["target", "gear"]);
    }

    #[test]
    fn registration_order_does_not_change_dispatch_order() {
        let mut world = World::new();
        let gear = world.spawn((A, B));
        let target = world.spawn((A, B, Attachments(vec![gear])));

        let forward = {
            let mut registry = EventRegistry::new();
            registry.on(10, Side::Actor, record("A @10"));
            registry.on(20, Side::Actor, record_b("B @20"));
            registry.on(5, Side::Actor, record_b("B @5"));
            registry
        };
        let backward = {
            let mut registry = EventRegistry::new();
            registry.on(5, Side::Actor, record_b("B @5"));
            registry.on(20, Side::Actor, record_b("B @20"));
            registry.on(10, Side::Actor, record("A @10"));
            registry
        };

        let expected = ["B @5", "B @5", "A @10", "A @10", "B @20", "B @20"];
        assert_eq!(trace(run(&forward, &world, target).0), expected);
        assert_eq!(trace(run(&backward, &world, target).0), expected);
    }

    #[test]
    #[should_panic(expected = "already has a handler at priority 7")]
    fn duplicate_priority_for_one_event_is_rejected() {
        let mut registry = EventRegistry::new();
        registry.on(7, Side::Actor, record("A"));
        registry.on(7, Side::Actor, record_b("B"));
    }

    #[test]

    fn the_same_priority_may_be_reused_across_events() {
        struct Other;
        let mut registry = EventRegistry::new();
        registry.on(7, Side::Actor, record("A"));
        registry.on::<Other, A>(7, Side::Actor, |_, _, ev| ControlFlow::Continue(ev));
    }

    #[test]
    fn break_stops_later_handlers() {
        let mut world = World::new();
        let target = world.spawn((A,));

        let mut registry = EventRegistry::new();
        registry.on(1, Side::Actor, record("first"));
        registry.on::<Trace, A>(2, Side::Actor, |_, _, mut t| {
            t.0.push("stop");
            ControlFlow::Break(t)
        });
        registry.on(3, Side::Actor, record("never"));

        let (flow, _) = run(&registry, &world, target);
        assert!(flow.is_break());
        assert_eq!(trace(flow), ["first", "stop"]);
    }

    #[test]
    fn handlers_only_run_when_their_component_is_present() {
        let mut world = World::new();
        let target = world.spawn((A,));

        let mut registry = EventRegistry::new();
        registry.on(1, Side::Actor, record("A"));
        registry.on(2, Side::Actor, record_b("B"));
        registry.on::<Trace, Absent>(3, Side::Actor, |_, _, mut t| {
            t.0.push("absent");
            ControlFlow::Continue(t)
        });

        let (flow, _) = run(&registry, &world, target);
        assert_eq!(trace(flow), ["A"]);
    }

    #[test]
    fn handlers_emit_commands_through_ctx_out() {
        let mut world = World::new();
        let target = world.spawn((A,));

        let mut registry = EventRegistry::new();
        registry.on::<Trace, A>(0, Side::Actor, move |ctx, _, t| {
            ctx.out
                .push(crate::base::health::Die { entity: target }.into());
            ControlFlow::Continue(t)
        });

        let (_, out) = run(&registry, &world, target);
        assert!(
            matches!(out.as_slice(), [Command::Die(crate::base::health::Die { entity }, _)] if *entity == target)
        );
    }

    #[test]
    fn unregistered_events_pass_through() {
        let mut world = World::new();
        let target = world.spawn((A,));
        let (flow, _) = run(&EventRegistry::new(), &world, target);
        assert!(flow.is_continue());
    }
}
