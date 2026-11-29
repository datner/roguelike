//! Actions and their bracket (ADR 0037): every action anything takes runs as
//! an **Consider** (`Consider<V>`, a question parts may refuse or rewrite), a
//! **Do** (`Verb::act`, the one mutation) and a **Done** (`Done<V>`, then
//! `Done<Any>`, a notification with the action's `Exit`). The bracket itself
//! is `command::bracket`; this module is what it is made of, and nothing here
//! mutates the world.

use std::fmt::Debug;
use std::ops::ControlFlow;

use hecs::{Entity, World};

use crate::blueprint::Blueprints;
use crate::entity::{Position, SpawnSeq};
use crate::event::{Ctx, Out, Side, settle};
use crate::means::Means;
use crate::reason::ReasonId;
use crate::skill::SkillId;
use crate::state::GameState;

/// How many reactions deep from its root an action may be. Past it, it ends
/// `Refused` (`reason::EXHAUSTED`): two fencers who never miss a perfect
/// dodge would otherwise riposte each other until the command cap.
pub(crate) const MAX_REACTIONS: usize = 3;

/// An action's place in `GameState.turn`. Only meaningful within the turn
/// that minted it: never stored on anything that outlives it, never saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ActionId(u32);

/// A kind of action: its verb's `Verb::NAME`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct VerbId(pub &'static str);

/// What an action acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum On {
    Creature(Entity),
    Tile(i32, i32),
    Item(Entity),
    Nothing,
}

impl On {
    /// The entity whose holders hear the action's `On` side, if any. A tile
    /// is no entity: a hazard on it would be.
    pub(crate) fn entity(self) -> Option<Entity> {
        match self {
            On::Creature(entity) | On::Item(entity) => Some(entity),
            On::Tile(..) | On::Nothing => None,
        }
    }
}

/// How an action finds what it acts on: a small, closed set, because each is
/// resolver code (ADR 0037). What an action *is* is its means, which is data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Reach {
    /// A creature beside the actor: a melee strike.
    Contact,
    /// A creature the wielded weapon's shape catches beside or behind a melee
    /// blow's target (`Strikes`): it lands where the shape says, so no reach refuses it.
    Shaped,
    /// A shot or throw, which finds its target along a line: a shot's odds
    /// are previewed as this, so the contact rule never refuses one.
    Flight,
    /// What a cast's or technique's footprint catches. Whether its strikes
    /// roll odds is its means', not its reach's.
    Footprint,
    /// A tile, its occupant or whoever enters it: a step.
    Place,
    /// The actor itself: a wait.
    #[default]
    Own,
}

/// What a verb says about how it acts, beyond its actor and what it acts on.
#[derive(Debug, Clone, Default)]
pub(crate) struct How {
    pub means: Means,
    pub reach: Reach,
    /// The skills it uses (`skill::melee`, `skill::cast`).
    pub skills: Vec<SkillId>,
    /// The weapon, technique, spell or missile.
    pub with: Option<Entity>,
}

/// One action: what anything does, a creature, an item, an effect or a
/// hazard (ADR 0037). Kept in `GameState.turn`; handlers read it as
/// `ctx.during`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Action {
    pub id: ActionId,
    pub verb: VerbId,
    pub actor: Entity,
    pub on: On,
    pub means: Means,
    pub reach: Reach,
    pub skills: Vec<SkillId>,
    /// The followed styles' skills, from `style::following`: computed once,
    /// so a principle asks the action, not the hand.
    pub follows: Vec<SkillId>,
    pub with: Option<Entity>,
    /// The action whose Do or handler pushed this one; `None` for a root.
    pub cause: Option<ActionId>,
}

impl Action {
    /// Builds an action, the same way for an applier, a handler building a
    /// reaction and a preview. Pure. Its id and cause are set when the turn
    /// mints it.
    pub(crate) fn of(
        world: &World,
        blueprints: &Blueprints,
        verb: VerbId,
        actor: Entity,
        on: On,
        how: How,
    ) -> Self {
        // A use of no skill follows no style.
        let follows = if how.skills.is_empty() {
            Vec::new()
        } else {
            crate::style::following(world, blueprints.skills(), actor, &how.skills)
        };
        Self {
            id: ActionId(0),
            verb,
            actor,
            on,
            means: how.means,
            reach: how.reach,
            skills: how.skills,
            follows,
            with: how.with,
            cause: None,
        }
    }

    /// `verb` as its actor would take it now.
    pub(crate) fn of_verb<V: Verb>(state: &GameState, verb: &V) -> Self {
        Self::of(
            &state.world,
            &state.blueprints,
            VerbId(V::NAME),
            verb.actor(),
            verb.on(state),
            verb.how(state),
        )
    }
}

/// Who refused an action, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Why {
    /// The holder whose part refused it; the actor, for the bracket's own
    /// refusals.
    pub by: Entity,
    pub reason: ReasonId,
}

/// How an action ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Exit<R> {
    /// Its Do ran, and reported this.
    Did(R),
    Refused(Why),
    /// A participant was dead or gone before the Do: it never ran.
    Interrupted,
}

impl<R> Exit<R> {
    pub(crate) fn map<S>(self, f: impl FnOnce(R) -> S) -> Exit<S> {
        match self {
            Exit::Did(result) => Exit::Did(f(result)),
            Exit::Refused(why) => Exit::Refused(why),
            Exit::Interrupted => Exit::Interrupted,
        }
    }

    /// How it ended, without what it reported.
    pub(crate) fn erased(&self) -> Exit<()> {
        match self {
            Exit::Did(_) => Exit::Did(()),
            Exit::Refused(why) => Exit::Refused(*why),
            Exit::Interrupted => Exit::Interrupted,
        }
    }
}

/// The actions one turn causes, in the order they were minted: each one's
/// cause, exit and result. Cleared when both queues drain; never saved. A
/// cause that must outlive the turn (who poisoned you) is data on what lasts.
#[derive(Debug, Default)]
pub(crate) struct Turn {
    entries: Vec<Entry>,
}

#[derive(Debug)]
struct Entry {
    action: Action,
    /// Whether it was set off as a reaction, so only reactions count toward
    /// `MAX_REACTIONS`: a riposte's own damage and death are no deeper a
    /// reaction than the riposte.
    reacts: bool,
    /// `None` until its Done; the result is its verb's `Result`.
    exit: Option<Exit<Box<dyn std::any::Any>>>,
}

/// What pushed an action, and how (ADR 0037, Pushing says what it is).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cause {
    /// Part of what is resolving: a Do's push, or a handler's `out.push`.
    Consequence(ActionId),
    /// Set off once the cause has resolved whole: `out.react` (a riposte).
    Reaction(ActionId),
}

impl Cause {
    pub(crate) fn id(self) -> ActionId {
        match self {
            Cause::Consequence(id) | Cause::Reaction(id) => id,
        }
    }
}

impl Turn {
    /// The id the next minted action gets.
    pub(crate) fn next_id(&self) -> ActionId {
        ActionId(u32::try_from(self.entries.len()).unwrap_or(u32::MAX))
    }

    /// Records `action`, caused by `cause`, and gives it its id.
    pub(crate) fn mint(&mut self, action: Action, cause: Option<Cause>) -> ActionId {
        let id = self.next_id();
        self.entries.push(Entry {
            action: Action {
                id,
                cause: cause.map(Cause::id),
                ..action
            },
            reacts: matches!(cause, Some(Cause::Reaction(_))),
            exit: None,
        });
        id
    }

    pub(crate) fn action(&self, id: ActionId) -> Option<&Action> {
        self.entry(id).map(|entry| &entry.action)
    }

    /// How `id` ended and what it reported, if it has ended and is a `V`.
    pub(crate) fn exit<V: Verb>(&self, id: ActionId) -> Option<Exit<V::Result>> {
        let entry = self.entry(id)?;
        if entry.action.verb != VerbId(V::NAME) {
            return None;
        }
        match entry.exit.as_ref()? {
            Exit::Did(result) => result.downcast_ref::<V::Result>().copied().map(Exit::Did),
            Exit::Refused(why) => Some(Exit::Refused(*why)),
            Exit::Interrupted => Some(Exit::Interrupted),
        }
    }

    /// How the latest `V` caused by `cause` that `matching` accepts ended. A
    /// follow-up (a missile's `Land`) finds its sibling this way: an action
    /// pushed alongside it has no id yet when it is pushed.
    pub(crate) fn latest_exit<V: Verb>(
        &self,
        cause: Option<ActionId>,
        matching: impl Fn(&Action) -> bool,
    ) -> Option<Exit<V::Result>> {
        let entry = self.entries.iter().rev().find(|entry| {
            entry.action.verb == VerbId(V::NAME)
                && entry.action.cause == cause
                && matching(&entry.action)
        })?;
        self.exit::<V>(entry.action.id)
    }

    /// How `id` ended, whatever its verb, if it has.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "a part reads the turn from slice 5 on")
    )]
    pub(crate) fn ended(&self, id: ActionId) -> Option<Exit<()>> {
        self.entry(id)?.exit.as_ref().map(Exit::erased)
    }

    /// The first action in `id`'s chain of causes: the one the turn's actor
    /// took. "Once per action" rules (ADR 0036's opening) read it.
    pub(crate) fn root(&self, id: ActionId) -> ActionId {
        self.causes(id).last().unwrap_or(id)
    }

    /// How many reactions deep `id` is from its root.
    pub(crate) fn depth(&self, id: ActionId) -> usize {
        std::iter::once(id)
            .chain(self.causes(id))
            .filter(|&link| self.entry(link).is_some_and(|entry| entry.reacts))
            .count()
    }

    /// `id`'s cause, its cause's cause, … up to the root. A cause is always
    /// minted before what it causes, so this ends.
    fn causes(&self, id: ActionId) -> impl Iterator<Item = ActionId> + '_ {
        std::iter::successors(self.action(id).and_then(|a| a.cause), |&cause| {
            self.action(cause).and_then(|a| a.cause)
        })
    }

    /// `id`'s causes, nearest first: where the log looks for the line a new
    /// one follows from.
    pub(crate) fn ancestors(&self, id: ActionId) -> Vec<ActionId> {
        self.causes(id).collect()
    }

    /// Whether `id` was set off as a reaction (a riposte).
    pub(crate) fn reacts(&self, id: ActionId) -> bool {
        self.entry(id).is_some_and(|entry| entry.reacts)
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "tests check the turn drains"))]
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    /// Ends `id` with `exit`. A no-op for an id the turn no longer holds.
    pub(crate) fn end<R: 'static>(&mut self, id: ActionId, exit: Exit<R>) {
        if let Some(entry) = self.entries.get_mut(id.0 as usize) {
            entry.exit = Some(exit.map(|result| Box::new(result) as Box<dyn std::any::Any>));
        }
    }

    fn entry(&self, id: ActionId) -> Option<&Entry> {
        self.entries.get(id.0 as usize)
    }
}

/// A kind of action (ADR 0037). A command that is a verb runs through
/// `command::bracket`; its Do is `act`, and nothing else about it is special.
pub(crate) trait Verb: Copy + Debug + 'static {
    /// Its `VerbId`.
    const NAME: &'static str;
    /// What the Consider asks parts about (a strike's odds, a step's
    /// destination); `()` if nothing.
    type Ask: Clone + PartialEq + Debug + 'static;
    /// What the Do reports, carried on `Exit::Did` and kept in the turn.
    type Result: Copy + Debug + 'static;

    fn actor(&self) -> Entity;

    fn on(&self, state: &GameState) -> On;

    /// The entities whose death or despawning interrupts it.
    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor()), None]
    }

    /// Its means, reach, skills and what it is done with.
    fn how(&self, _state: &GameState) -> How {
        How::default()
    }

    /// The energy it costs its actor; `None` for a consequence, paid for by
    /// what caused it. Charged only when the actor is its root's.
    fn cost(&self, state: &GameState) -> Option<i64>;

    /// The answer before any part has its say.
    fn ask(&self, state: &GameState) -> Self::Ask;

    /// The verb's own rules, after every part (ADR 0036's sure opening).
    fn settle(&self, _state: &GameState, ask: Self::Ask) -> Self::Ask {
        ask
    }

    /// The verb's own refusal, if no part refused it: what its reach cannot
    /// cross (a contact strike at a creature beyond its weapon), or what no
    /// part answered (a cast no discipline claimed, read from `ask` before
    /// `settle`). It reads the world only, so it is no draw and no log.
    fn unreachable(
        &self,
        _state: &GameState,
        _action: &Action,
        _ask: &Self::Ask,
    ) -> Option<ReasonId> {
        None
    }

    /// What it does that may give a foe a free blow (docs/plans/opportunity.md):
    /// a step, or a shot or bolt loosed. Read once by the bracket from the
    /// settled answer, and carried on `Commit<Any>`, so a part at `Side::Near`
    /// that answers every provoking verb registers once (ADR 0038). `None`,
    /// the default, for everything that never provokes.
    fn provokes(
        &self,
        _state: &GameState,
        _ask: &Self::Ask,
    ) -> Option<crate::opportunity::Provoked> {
        None
    }

    /// The Do: the one mutation. Reads what parts decided only from `asked`;
    /// fires no event.
    fn act(self, state: &mut GameState, action: &Action, asked: Asked<Self::Ask>) -> Self::Result;
}

/// The Consider: fired as a question at the actor, then at what it acts on.
/// Each handler gets the answer so far and returns it rewritten
/// (`Continue`) or final (`Break`, a veto). It never draws and never pushes.
#[derive(Debug, Clone)]
pub(crate) struct Consider<V: Verb> {
    #[expect(dead_code, reason = "a part reads its own action from slice 5 on")]
    pub action: ActionId,
    pub verb: V,
    pub ask: V::Ask,
    /// Set by `refuse`. The bracket names who from the trace: a handler
    /// doesn't know which holder it runs for.
    pub refused: Option<ReasonId>,
}

impl<V: Verb> Consider<V> {
    /// Refuses the action for `reason`, and stops every later part.
    pub(crate) fn refuse(mut self, reason: ReasonId) -> ControlFlow<Self, Self> {
        self.refused = Some(reason);
        ControlFlow::Break(self)
    }
}

/// What a `Done` reports a result of: every verb, and `Any`, which reports
/// none.
pub(crate) trait Reports: Copy + Debug + 'static {
    type Result: Copy + Debug + 'static;
}

impl<V: Verb> Reports for V {
    type Result = <V as Verb>::Result;
}

/// `Done<Any>`: heard after every verb's own `Done`, for parts that answer
/// any action ("any action wakes a sleeper"). The verb is `ctx.during`'s.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Any;

impl Reports for Any {
    type Result = ();
}

/// The Done: fired for real at the actor, then at what it acted on, however
/// the action ended. Its handlers may draw (the combat stream) and push.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Done<V: Reports> {
    pub action: ActionId,
    pub verb: V,
    pub exit: Exit<V::Result>,
}

/// The Commit (ADR 0038): told for real, once the actor has resolved to act
/// and paid, to the actor, what it acts on and what stands `Near`, as
/// `Commit<V>` and then `Commit<Any>`. Its handlers may draw and push; their
/// answers resolve whole before the Attempt.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Commit<V: Reports> {
    #[expect(dead_code, reason = "a part reads its own action from slice 5 on")]
    pub action: ActionId,
    #[expect(dead_code, reason = "no part hears a verb's own Commit yet")]
    pub verb: V,
    /// What the action provokes (`Verb::provokes`, read once by the bracket).
    pub provokes: Option<crate::opportunity::Provoked>,
}

/// The Attempt (ADR 0038): the last chance, fired for real at the actor, then
/// at what it acts on, against the world the Commit left. A part may refuse
/// (`refuse`), and may draw from its subsystem's stream: it is never a
/// preview. A refusal here is `Refused`, its cost already spent.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Attempt<V: Reports> {
    #[expect(dead_code, reason = "a part reads its own action from slice 5 on")]
    pub action: ActionId,
    #[expect(dead_code, reason = "no part reads the verb itself yet")]
    pub verb: V,
    /// What the action provokes (`Verb::provokes`, as the Commit had it).
    pub provokes: Option<crate::opportunity::Provoked>,
    /// Set by `refuse`; the bracket names who from the trace.
    pub refused: Option<ReasonId>,
}

impl<V: Reports> Attempt<V> {
    /// Refuses the action for `reason`, and stops every later part.
    pub(crate) fn refuse(mut self, reason: ReasonId) -> ControlFlow<Self, Self> {
        self.refused = Some(reason);
        ControlFlow::Break(self)
    }
}

/// How far from an action a bystander hears its Commit (`Side::Near`): the
/// longest melee reach (`strike::weapon_reach`, arm's length for every weapon),
/// which is all the `Opportunist` needs: it strikes a mover standing within its
/// reach of the actor's tile. Raise it with the first weapon that reaches further.
pub(crate) const NEAR: i32 = 1;

/// Who hears an action's Commit at `Side::Near`, in `SpawnSeq` order:
/// everything with a `Position` within `NEAR` of the actor's tile or of what
/// it acts on (a creature's tile, or the tile: a step's destination), that
/// `sides` does not already tell, and that `listens` (holds a part that
/// answers there).
pub(crate) fn near(
    world: &World,
    action: &Action,
    listens: impl Fn(Entity) -> bool,
) -> Vec<Entity> {
    let at = |entity: Entity| {
        world
            .get::<&Position>(entity)
            .ok()
            .map(|pos| (pos.x, pos.y))
    };
    let mut centres: Vec<(i32, i32)> = at(action.actor).into_iter().collect();
    match action.on {
        On::Tile(x, y) => centres.push((x, y)),
        on => centres.extend(on.entity().and_then(at)),
    }
    let told = sides(world, action);
    let mut found: Vec<(SpawnSeq, Entity)> = world
        .query::<(Entity, &Position, &SpawnSeq)>()
        .iter()
        .filter(|(entity, pos, _)| {
            centres
                .iter()
                .any(|&(x, y)| (pos.x - x).abs().max((pos.y - y).abs()) <= NEAR)
                && !told.iter().any(|&(heard, _)| heard == *entity)
        })
        .map(|(entity, _, seq)| (*seq, entity))
        .collect();
    found.sort_by_key(|&(seq, _)| seq);
    found
        .into_iter()
        .map(|(_, entity)| entity)
        .filter(|&entity| listens(entity))
        .collect()
}

/// What the Consider yields: the settled answer, who refused it, and which
/// part changed what. The Do and a preview get it the same way.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Asked<A> {
    pub ask: A,
    pub refused: Option<Why>,
    pub trace: Vec<Changed<A>>,
}

/// One part's change to a Consider's answer: the reasons a why-line names.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Changed<A> {
    pub by: Entity,
    pub before: A,
    pub after: A,
}

/// Asks `verb`'s Consider for `action`: a question on a cloned combat stream,
/// whatever its handlers push thrown away, then the verb's `settle`.
pub(crate) fn consider<V: Verb>(state: &GameState, action: &Action, verb: V) -> Asked<V::Ask> {
    let mut ev = Consider {
        action: action.id,
        verb,
        ask: verb.ask(state),
        refused: None,
    };
    let mut rng = state.rngs.combat.clone();
    let mut out = Out::default();
    let mut ctx = Ctx {
        world: &state.world,
        map: &state.map,
        visible: &state.visible,
        player: state.player,
        blueprints: &state.blueprints,
        now: state.now,
        during: Some(action),
        turn: &state.turn,
        holder: Entity::DANGLING,
        rng: &mut rng,
        out: &mut out,
    };
    let mut trace = Vec::new();
    let mut by = None;
    for (target, at) in sides(&state.world, action) {
        let flow =
            state
                .events
                .fire_traced(&mut ctx, target, at, ev, &mut |holder, before, after| {
                    if before.ask != after.ask {
                        trace.push(Changed {
                            by: holder,
                            before: before.ask.clone(),
                            after: after.ask.clone(),
                        });
                    }
                    if before.refused.is_none() && after.refused.is_some() {
                        by = Some(holder);
                    }
                });
        let vetoed = flow.is_break();
        ev = settle(flow);
        if vetoed {
            break;
        }
    }
    let refused = ev
        .refused
        .map(|reason| Why {
            by: by.unwrap_or(action.actor),
            reason,
        })
        .or_else(|| {
            verb.unreachable(state, action, &ev.ask).map(|reason| Why {
                by: action.actor,
                reason,
            })
        });
    Asked {
        ask: verb.settle(state, ev.ask),
        refused,
        trace,
    }
}

/// What `verb`'s Do would get if its actor took it now: its Consider and
/// nothing more, so a preview and the action agree.
pub(crate) fn preview<V: Verb>(state: &GameState, verb: V) -> Asked<V::Ask> {
    let action = Action {
        id: state.turn.next_id(),
        ..Action::of_verb(state, &verb)
    };
    consider(state, &action, verb)
}

/// Where an action's Consider and Done are heard, in order: the actor, then
/// what it acts on. A tile's `On` side is everything standing on it but the
/// actor (a hazard, an item lying there), in `SpawnSeq` order, so a Done<Move>
/// a step has already made does not count the mover as its own occupant.
pub(crate) fn sides(world: &World, action: &Action) -> Vec<(Entity, Side)> {
    let mut heard = vec![(action.actor, Side::Actor)];
    match action.on {
        On::Tile(x, y) => {
            let mut there: Vec<(SpawnSeq, Entity)> = world
                .query::<(Entity, &Position, &SpawnSeq)>()
                .iter()
                .filter(|(entity, at, _)| *entity != action.actor && at.x == x && at.y == y)
                .map(|(entity, _, seq)| (*seq, entity))
                .collect();
            there.sort_by_key(|(seq, _)| *seq);
            heard.extend(there.into_iter().map(|(_, entity)| (entity, Side::On)));
        }
        on => heard.extend(on.entity().map(|on| (on, Side::On))),
    }
    heard
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::command::{Command, Move, Step, Wait, bracket};
    use crate::cost;
    use crate::entity::{Dead, Energy, Position};
    use crate::input::Dir;
    use crate::prio;
    use crate::reason::Reasons;
    use crate::state::tests::bare_state;
    use crate::testkit::thing;

    /// A step to `to` that no part has given a stumble.
    fn step_to(to: (i32, i32)) -> Step {
        Step {
            to: Some(to),
            stumble_bp: None,
        }
    }

    /// Test part: refuses every step its holder's wearer takes.
    struct Rooted;
    /// Test part: blows every step its holder's wearer takes one tile south.
    struct Drifts;
    /// Test part: when its holder waits, it moves `0` east.
    struct Shoves(Entity);
    /// Test part: after every step it takes, its holder steps east again.
    struct Restless;
    /// Test part: lets a test hear what its holder hears.
    struct Watched;

    fn at(state: &GameState, who: Entity) -> (i32, i32) {
        let pos = state.world.get::<&Position>(who).expect("has a tile");
        (pos.x, pos.y)
    }

    fn energy(state: &GameState, who: Entity) -> i64 {
        state.world.get::<&Energy>(who).map_or(0, |e| e.0)
    }

    fn step(actor: Entity) -> Move {
        Move { actor, dir: Dir::E }
    }

    /// Records `seen(ctx, ev)` each time `E` reaches a `Watched` holder on
    /// `side`.
    fn watch<E: 'static, T: 'static>(
        state: &mut GameState,
        side: Side,
        seen: impl Fn(&Ctx<'_>, &E) -> T + 'static,
    ) -> Rc<RefCell<Vec<T>>> {
        let heard = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&heard);
        state
            .events
            .on::<E, Watched>(prio::TEST_WATCH, side, move |ctx, _, ev| {
                log.borrow_mut().push(seen(ctx, &ev));
                ControlFlow::Continue(ev)
            });
        heard
    }

    fn goblin(state: &mut GameState, x: i32, y: i32) -> Entity {
        thing("goblin").at(x, y).health(5).energy(0).make(state)
    }

    #[test]
    fn a_refusing_part_stops_the_step_and_its_holder_is_named() {
        let mut state = bare_state();
        let player = state.player;
        state.blueprints = state
            .blueprints
            .clone()
            .with_reasons(Reasons::listing(&["rooted"]));
        let roots = thing("roots")
            .with(Rooted)
            .attached_to(player)
            .make(&mut state);
        state.world.insert_one(player, Watched).unwrap();
        state
            .events
            .on::<Consider<Move>, Rooted>(prio::TEST_PART, Side::Actor, |ctx, _, ev| {
                let reason = ctx.blueprints.reasons().id("rooted").unwrap();
                ev.refuse(reason)
            });
        let exits = watch(&mut state, Side::Actor, |_, ev: &Done<Move>| ev.exit);
        let before = at(&state, player);

        state.run(step(player).into());

        assert_eq!(at(&state, player), before);
        let rooted = state.blueprints.reasons().id("rooted").unwrap();
        assert_eq!(
            *exits.borrow(),
            [Exit::Refused(Why {
                by: roots,
                reason: rooted
            })]
        );
    }

    #[test]
    fn a_refusal_at_the_consider_costs_no_energy() {
        let mut state = bare_state();
        let player = state.player;
        state.blueprints = state
            .blueprints
            .clone()
            .with_reasons(Reasons::listing(&["rooted"]));
        state.world.insert_one(player, Rooted).unwrap();
        state.world.insert_one(player, Energy(cost::MOVE)).unwrap();
        state
            .events
            .on::<Consider<Move>, Rooted>(prio::TEST_PART, Side::Actor, |ctx, _, ev| {
                let reason = ctx.blueprints.reasons().id("rooted").unwrap();
                ev.refuse(reason)
            });

        state.run(step(player).into());

        assert_eq!(energy(&state, player), cost::MOVE);
    }

    #[test]
    fn an_action_nobody_answers_is_considered_once() {
        let mut state = bare_state();
        let player = state.player;
        state.world.insert_one(player, Watched).unwrap();
        let asked = watch(&mut state, Side::Actor, |_, ev: &Consider<Move>| ev.ask.to);

        state.run(step(player).into());

        assert_eq!(asked.borrow().len(), 1);
    }

    #[test]
    fn a_commit_is_heard_near_the_action_and_not_beyond() {
        let mut state = bare_state();
        let player = state.player;
        let (x, y) = at(&state, player);
        let near = goblin(&mut state, x + NEAR, y);
        let far = goblin(&mut state, x + NEAR + 1, y + NEAR + 1);
        for who in [near, far] {
            state.world.insert_one(who, Watched).unwrap();
        }
        let heard = watch(&mut state, Side::Near, |ctx, _: &Commit<Any>| ctx.holder);

        state.run(Wait { actor: player }.into());

        assert_eq!(*heard.borrow(), [near]);
    }

    #[test]
    fn a_done_reads_its_cause_and_root_from_the_turn() {
        let mut state = bare_state();
        let player = state.player;
        let goblin = goblin(&mut state, 5, 5);
        state.world.insert_one(player, Shoves(goblin)).unwrap();
        state.world.insert_one(goblin, Watched).unwrap();
        state
            .events
            .on::<Done<Wait>, Shoves>(prio::TEST_PART, Side::Actor, |ctx, shoves, ev| {
                ctx.out.push(step(shoves.0).into());
                ControlFlow::Continue(ev)
            });
        let read = watch(&mut state, Side::Actor, |ctx, ev: &Done<Move>| {
            let during = ctx.during.unwrap();
            let cause = during.cause.unwrap();
            let root = ctx.turn.action(ctx.turn.root(ev.action)).unwrap();
            (
                ctx.turn.action(cause).unwrap().verb,
                ctx.turn.exit::<Wait>(cause),
                ctx.turn.ended(cause),
                root.verb,
                root.actor,
            )
        });

        state.run(Wait { actor: player }.into());

        assert_eq!(at(&state, goblin), (6, 5));
        assert_eq!(
            *read.borrow(),
            [(
                VerbId("Wait"),
                Some(Exit::Did(())),
                Some(Exit::Did(())),
                VerbId("Wait"),
                player
            )]
        );
    }

    #[test]
    fn damage_reports_what_it_dealt_and_a_killing_blow_pushes_die() {
        use crate::command::tests::UNSOURCED;
        use crate::damage::Damage;
        let mut state = bare_state();
        let goblin = goblin(&mut state, 3, 1);
        state.world.insert_one(goblin, Watched).unwrap();
        let exits = watch(&mut state, Side::On, |_, ev: &Done<Damage>| ev.exit);

        state.run(
            Damage {
                target: goblin,
                amount: 2,
                cause: UNSOURCED,
            }
            .into(),
        );
        assert_eq!(*exits.borrow(), [Exit::Did(2)]);
        assert!(state.world.contains(goblin));

        state.run(
            Damage {
                target: goblin,
                amount: 9,
                cause: UNSOURCED,
            }
            .into(),
        );
        assert_eq!(*exits.borrow(), [Exit::Did(2), Exit::Did(9)]);
        // `Die` ran after the Do, before the turn drained.
        assert!(!state.world.contains(goblin));
    }

    #[test]
    fn damage_to_the_dead_ends_interrupted() {
        use crate::command::tests::UNSOURCED;
        use crate::damage::Damage;
        let mut state = bare_state();
        let goblin = goblin(&mut state, 3, 1);
        state.world.insert_one(goblin, Watched).unwrap();
        state.world.insert_one(goblin, Dead).unwrap();
        let exits = watch(&mut state, Side::On, |_, ev: &Done<Damage>| ev.exit);

        state.run(
            Damage {
                target: goblin,
                amount: 2,
                cause: UNSOURCED,
            }
            .into(),
        );

        assert_eq!(*exits.borrow(), [Exit::Interrupted]);
    }

    #[test]
    fn done_any_hears_every_verb() {
        let mut state = bare_state();
        let player = state.player;
        state.world.insert_one(player, Watched).unwrap();
        let verbs = watch(&mut state, Side::Actor, |ctx, _: &Done<Any>| {
            ctx.during.unwrap().verb
        });

        state.run(Wait { actor: player }.into());
        state.run(step(player).into());

        assert_eq!(*verbs.borrow(), [VerbId("Wait"), VerbId("Move")]);
    }

    #[test]
    fn a_move_of_the_dead_or_the_gone_is_interrupted() {
        let mut state = bare_state();
        let dead = goblin(&mut state, 5, 5);
        state.world.insert_one(dead, Dead).unwrap();
        let gone = goblin(&mut state, 8, 8);
        crate::command::despawn_with_holdings(&mut state, gone);

        for actor in [dead, gone] {
            let id = state.turn.next_id();
            bracket(&mut state, step(actor), None);
            assert_eq!(state.turn.ended(id), Some(Exit::Interrupted));
        }
        assert_eq!(at(&state, dead), (5, 5));
    }

    #[test]
    fn only_the_turns_own_actor_pays() {
        let mut state = bare_state();
        let player = state.player;
        state.world.insert_one(player, Energy(0)).unwrap();
        let goblin = goblin(&mut state, 5, 5);
        state.world.insert_one(player, Shoves(goblin)).unwrap();
        state
            .events
            .on::<Done<Wait>, Shoves>(prio::TEST_PART, Side::Actor, |ctx, shoves, ev| {
                ctx.out.push(step(shoves.0).into());
                ControlFlow::Continue(ev)
            });

        state.run(Wait { actor: player }.into());
        assert_eq!(at(&state, goblin), (6, 5), "the goblin was moved");
        assert_eq!(energy(&state, goblin), 0, "on the player's turn, for free");
        assert_eq!(energy(&state, player), -cost::WAIT);

        state.run(step(goblin).into());
        assert_eq!(energy(&state, goblin), -cost::MOVE, "its own step costs");
    }

    #[test]
    fn reactions_stop_at_the_cap_the_last_refused_exhausted() {
        let mut state = bare_state();
        let player = state.player;
        let goblin = goblin(&mut state, 5, 5);
        state.world.insert_one(player, Shoves(goblin)).unwrap();
        state.world.insert_one(goblin, Restless).unwrap();
        state.world.insert_one(goblin, Watched).unwrap();
        state
            .events
            .on::<Done<Wait>, Shoves>(prio::TEST_PART, Side::Actor, |ctx, shoves, ev| {
                ctx.out.react(step(shoves.0).into());
                ControlFlow::Continue(ev)
            })
            .on::<Done<Move>, Restless>(prio::TEST_PART, Side::Actor, |ctx, _, ev| {
                if let Exit::Did(()) = ev.exit {
                    ctx.out.react(step(ctx.during.unwrap().actor).into());
                }
                ControlFlow::Continue(ev)
            });
        let exits = watch(&mut state, Side::Actor, |ctx, ev: &Done<Move>| {
            (ctx.turn.depth(ev.action), ev.exit)
        });

        state.run(Wait { actor: player }.into());

        let exhausted = Why {
            by: goblin,
            reason: state.blueprints.reasons().exhausted(),
        };
        assert_eq!(
            *exits.borrow(),
            [
                (1, Exit::Did(())),
                (2, Exit::Did(())),
                (3, Exit::Did(())),
                (MAX_REACTIONS + 1, Exit::Refused(exhausted)),
            ]
        );
    }

    #[test]
    fn only_reactions_count_toward_the_depth() {
        let mut state = bare_state();
        let action = Action::of_verb(
            &state,
            &Wait {
                actor: state.player,
            },
        );
        let root = state.turn.mint(action.clone(), None);
        let riposte = state.turn.mint(action.clone(), Some(Cause::Reaction(root)));
        let damage = state
            .turn
            .mint(action.clone(), Some(Cause::Consequence(riposte)));
        let death = state.turn.mint(action, Some(Cause::Consequence(damage)));

        assert_eq!(state.turn.depth(riposte), 1);
        assert_eq!(
            state.turn.depth(death),
            1,
            "its damage and death are no deeper"
        );
        assert_eq!(state.turn.root(death), root);
    }

    #[test]
    fn a_tile_is_heard_by_what_stands_on_it_but_the_actor_in_spawn_order() {
        let mut state = bare_state();
        let player = state.player;
        let (first, second) = (goblin(&mut state, 3, 1), goblin(&mut state, 3, 1));
        let beside = goblin(&mut state, 4, 1);
        let mut action = Action::of_verb(&state, &Wait { actor: player });
        action.on = On::Tile(3, 1);

        assert_eq!(
            sides(&state.world, &action),
            [(player, Side::Actor), (first, Side::On), (second, Side::On)]
        );
        // The actor is no occupant of the tile it acts on, only its actor.
        let mut action = Action::of_verb(&state, &Wait { actor: first });
        action.on = On::Tile(3, 1);
        assert_eq!(
            sides(&state.world, &action),
            [(first, Side::Actor), (second, Side::On)]
        );
        assert!(
            !sides(&state.world, &action)
                .iter()
                .any(|(who, _)| *who == beside)
        );
    }

    #[test]
    fn what_a_do_pushes_is_caused_by_it() {
        let mut state = bare_state();
        let goblin = goblin(&mut state, 5, 5);
        let id = state.turn.next_id();

        bracket(&mut state, crate::verbs::Fall(goblin), None);

        let queued: Vec<Command> = state.commands.iter().copied().collect();
        assert_eq!(
            queued,
            [Command::Die(
                crate::verbs::Die { entity: goblin },
                Some(Cause::Consequence(id))
            )]
        );
    }

    #[test]
    fn what_a_do_pushes_runs_before_what_its_done_pushes() {
        let mut state = bare_state();
        let player = state.player;
        state.world.insert_one(player, Restless).unwrap();
        state
            .events
            .on::<Done<Move>, Restless>(prio::TEST_PART, Side::Actor, |ctx, _, ev| {
                ctx.out.push(
                    Wait {
                        actor: ctx.during.unwrap().actor,
                    }
                    .into(),
                );
                ControlFlow::Continue(ev)
            });
        let id = state.turn.next_id();

        bracket(&mut state, step(player), None);

        // The step's Do looks for items underfoot; its Done's part waits.
        let queued: Vec<Command> = state.commands.iter().copied().collect();
        assert_eq!(
            queued,
            [
                Command::FindItems(player),
                Command::Wait(Wait { actor: player }, Some(Cause::Consequence(id))),
            ]
        );
    }

    #[test]
    fn the_turn_is_empty_once_the_queues_drain() {
        let mut state = bare_state();
        state.run(step(state.player).into());
        assert!(state.turn.is_empty());
    }

    #[test]
    fn a_preview_pushes_nothing() {
        let mut state = bare_state();
        let player = state.player;
        state.world.insert_one(player, Drifts).unwrap();
        state
            .events
            .on::<Consider<Move>, Drifts>(prio::TEST_PART, Side::Actor, |ctx, _, ev| {
                ctx.out.push(
                    Wait {
                        actor: ev.verb.actor,
                    }
                    .into(),
                );
                ctx.out.react(
                    Wait {
                        actor: ev.verb.actor,
                    }
                    .into(),
                );
                ControlFlow::Continue(ev)
            });

        let _ = preview(&state, step(player));

        assert!(state.commands.is_empty() && state.set_off.is_empty());
        assert!(state.turn.is_empty());
    }

    #[test]
    fn a_rewritten_destination_is_where_the_step_goes_and_what_the_preview_says() {
        let mut state = bare_state();
        let player = state.player;
        let wind = thing("wind")
            .with(Drifts)
            .attached_to(player)
            .make(&mut state);
        state
            .events
            .on::<Consider<Move>, Drifts>(prio::TEST_PART, Side::Actor, |_, _, mut ev| {
                ev.ask.to = ev.ask.to.map(|(x, y)| (x, y + 1));
                ControlFlow::Continue(ev)
            });
        let (x, y) = at(&state, player);

        let asked = preview(&state, step(player));
        state.run(step(player).into());

        assert_eq!(
            asked,
            Asked {
                ask: step_to((x + 1, y + 1)),
                refused: None,
                trace: vec![Changed {
                    by: wind,
                    before: step_to((x + 1, y)),
                    after: step_to((x + 1, y + 1)),
                }],
            }
        );
        assert_eq!(at(&state, player), (x + 1, y + 1));
    }
}
