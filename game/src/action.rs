//! Actions and their bracket (ADR 0037): every action anything takes runs as
//! an **Consider** (`Consider<V>`, a question parts may refuse or rewrite), a
//! **Do** (`Verb::act`, the one mutation) and a **Done** (`Done<V>`, then
//! `Done<Any>`, a notification with the action's `Exit`). The bracket itself
//! is `command::bracket`; this module is what it is made of, and nothing here
//! mutates the world.

use std::any::Any as Erased;
use std::fmt::Debug;
use std::ops::ControlFlow;

use hecs::Entity;

use crate::base::resolve::Resolve;
use crate::blueprint::Blueprints;
use crate::entity::{Position, SpawnSeq};
use crate::event::{Ctx, Out, Side, settle};
use crate::means::Means;
use crate::reason::ReasonId;
use crate::skill::SkillId;
use crate::state::{GameState, Reads};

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
        reads: Reads<'_>,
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
            crate::style::following(reads, blueprints.skills(), actor, &how.skills)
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
        Self::of_rules::<V, ViaVerb>(state, verb)
    }

    /// `of_verb`, by the rules the routing names for `V` (the bracket's).
    pub(crate) fn of_rules<V: Verb, R: Rules<V>>(state: &GameState, verb: &V) -> Self {
        Self::of(
            state.reads(),
            &state.blueprints,
            VerbId(V::NAME),
            verb.actor(),
            R::on(verb, state),
            R::how(verb, state),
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
    exit: Option<Exit<Box<dyn Erased>>>,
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
    #[cfg(test)]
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

    /// The verbs from the root to the newest action, newest last, at most
    /// `most` of them: an elided head starts with "…". For an error line that
    /// must name the loop that ran away.
    pub(crate) fn recent_chain(&self, most: usize) -> Vec<&'static str> {
        let Some(last) = self.next_id().0.checked_sub(1) else {
            return Vec::new();
        };
        let mut chain: Vec<&'static str> = std::iter::once(ActionId(last))
            .chain(self.causes(ActionId(last)))
            .filter_map(|id| self.action(id))
            .map(|action| action.verb.0)
            .collect();
        chain.reverse();
        if chain.len() > most {
            chain.drain(..chain.len() - most);
            chain.insert(0, "…");
        }
        chain
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    /// Ends `id` with `exit`. A no-op for an id the turn no longer holds.
    pub(crate) fn end<R: 'static>(&mut self, id: ActionId, exit: Exit<R>) {
        if let Some(entry) = self.entries.get_mut(id.0 as usize) {
            entry.exit = Some(exit.map(|result| Box::new(result) as Box<dyn Erased>));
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
    /// fires no event. A verb converted to its `Rules` has its Do there and never reaches this.
    fn act(
        self,
        _state: &mut GameState,
        _action: &Action,
        _asked: Asked<Self::Ask>,
    ) -> Self::Result {
        unreachable!("{} runs through its Rules", Self::NAME)
    }
}

/// A verb's rules apart from its data (game-split, Cutting the giant): what the bracket asks to
/// Consider, charge and Do it, on a unit type the routing names. `act` gets `Resolve`.
pub(crate) trait Rules<V: Verb> {
    fn on(verb: &V, state: &GameState) -> On;
    fn how(verb: &V, state: &GameState) -> How;
    fn cost(verb: &V, state: &GameState) -> Option<i64>;
    fn ask(verb: &V, state: &GameState) -> V::Ask;
    fn settle(verb: &V, state: &GameState, ask: V::Ask) -> V::Ask;
    fn unreachable(verb: &V, state: &GameState, action: &Action, ask: &V::Ask) -> Option<ReasonId>;
    fn provokes(verb: &V, state: &GameState, ask: &V::Ask) -> Option<crate::opportunity::Provoked>;
    fn act(verb: V, r: &mut Resolve<'_>, action: &Action, asked: Asked<V::Ask>) -> V::Result;
}

/// A `<Verb>Rules` type whose Consider, price and answers are the verb's own (`Verb`'s
/// defaults and its `on`/`how`/`cost`/`ask`/`settle`/`unreachable`/`provokes`) and whose Do is
/// the body given: the shape every piece's plain verb takes in game-split 8 to 10.
macro_rules! rules_with_act {
    ($(#[$attr:meta])* $rules:ident for $verb:ty, |$v:ident, $r:ident, $action:ident| $act:expr) => {
        pub(crate) struct $rules;

        impl $crate::action::Rules<$verb> for $rules {
            fn on(verb: &$verb, state: &$crate::state::GameState) -> $crate::action::On {
                $crate::action::Verb::on(verb, state)
            }
            fn how(verb: &$verb, state: &$crate::state::GameState) -> $crate::action::How {
                $crate::action::Verb::how(verb, state)
            }
            fn cost(verb: &$verb, state: &$crate::state::GameState) -> Option<i64> {
                $crate::action::Verb::cost(verb, state)
            }
            fn ask(verb: &$verb, state: &$crate::state::GameState) {
                $crate::action::Verb::ask(verb, state);
            }
            fn settle(_verb: &$verb, _state: &$crate::state::GameState, _ask: ()) {}
            fn unreachable(
                _verb: &$verb,
                _state: &$crate::state::GameState,
                _action: &$crate::action::Action,
                _ask: &(),
            ) -> Option<$crate::reason::ReasonId> {
                None
            }
            fn provokes(
                _verb: &$verb,
                _state: &$crate::state::GameState,
                _ask: &(),
            ) -> Option<$crate::opportunity::Provoked> {
                None
            }
            $(#[$attr])*
            #[allow(unused_variables, reason = "a verb's Do names what it uses")]
            fn act(
                $v: $verb,
                $r: &mut $crate::base::resolve::Resolve<'_>,
                $action: &$crate::action::Action,
                _asked: $crate::action::Asked<()>,
            ) {
                $act
            }
        }
    };
}
pub(crate) use rules_with_act;

/// Every verb's rules still on `Verb`: groups 8 to 11 move each to a `<Verb>Rules`; slice 12
/// deletes this.
pub(crate) struct ViaVerb;

impl<V: Verb> Rules<V> for ViaVerb {
    fn on(verb: &V, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &V, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &V, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &V, state: &GameState) -> V::Ask {
        verb.ask(state)
    }
    fn settle(verb: &V, state: &GameState, ask: V::Ask) -> V::Ask {
        verb.settle(state, ask)
    }
    fn unreachable(verb: &V, state: &GameState, action: &Action, ask: &V::Ask) -> Option<ReasonId> {
        verb.unreachable(state, action, ask)
    }
    fn provokes(verb: &V, state: &GameState, ask: &V::Ask) -> Option<crate::opportunity::Provoked> {
        verb.provokes(state, ask)
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "11e: ViaVerb remains until every legacy Verb::act converts to Resolve"
    )]
    fn act(verb: V, r: &mut Resolve<'_>, action: &Action, asked: Asked<V::Ask>) -> V::Result {
        verb.act(r.state_mut(), action, asked)
    }
}

/// The Consider: fired as a question at the actor, then at what it acts on.
/// Each handler gets the answer so far and returns it rewritten
/// (`Continue`) or final (`Break`, a veto). It never draws and never pushes.
#[derive(Debug, Clone)]
pub(crate) struct Consider<V: Verb> {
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
    #[expect(dead_code, reason = "the generic names the event; no part reads it")]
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
    #[expect(dead_code, reason = "the generic names the event; no part reads it")]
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
/// longest weapon reach (`Reaches`, a spear's 2), which is all the
/// `Opportunist` needs: it strikes a mover standing within its reach of the
/// actor's tile. Raise it with the first weapon that reaches further.
pub(crate) const NEAR: i32 = 2;

/// Who hears an action's Commit at `Side::Near`, in `SpawnSeq` order:
/// everything with a `Position` within `NEAR` of the actor's tile or of what
/// it acts on (a creature's tile, or the tile: a step's destination), that
/// `sides` does not already tell, and that `listens` (holds a part that
/// answers there).
pub(crate) fn near(
    reads: Reads<'_>,
    action: &Action,
    listens: impl Fn(Entity) -> bool,
) -> Vec<Entity> {
    let at = |entity: Entity| reads.part::<Position>(entity).map(|pos| (pos.x, pos.y));
    let mut centres: Vec<(i32, i32)> = at(action.actor).into_iter().collect();
    match action.on {
        On::Tile(x, y) => centres.push((x, y)),
        on => centres.extend(on.entity().and_then(at)),
    }
    let told = sides(reads, action);
    let mut found: Vec<(SpawnSeq, Entity)> = reads
        .select::<(Entity, &Position, &SpawnSeq)>()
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

/// Asks `verb`'s Consider for `action`: a question on cloned streams,
/// whatever its handlers push thrown away, then the verb's `settle`.
pub(crate) fn consider<V: Verb, R: Rules<V>>(
    state: &GameState,
    action: &Action,
    verb: V,
) -> Asked<V::Ask> {
    let mut ev = Consider {
        verb,
        ask: R::ask(&verb, state),
        refused: None,
    };
    let mut rngs = state.rngs.clone();
    let mut out = Out::default();
    let mut ctx = Ctx {
        reads: state.reads(),
        map: &state.map,
        visible: &state.memory.visible,
        los: &state.memory.los,
        lit: &state.memory.lit,
        player: state.player,
        blueprints: &state.blueprints,
        now: state.now,
        during: Some(action),
        turn: &state.turn,
        holder: Entity::DANGLING,
        rngs: &mut rngs,
        out: &mut out,
    };
    let mut trace = Vec::new();
    let mut by = None;
    for (target, at) in sides(state.reads(), action) {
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
            R::unreachable(&verb, state, action, &ev.ask).map(|reason| Why {
                by: action.actor,
                reason,
            })
        });
    Asked {
        ask: R::settle(&verb, state, ev.ask),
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
    consider::<_, ViaVerb>(state, &action, verb)
}

/// Where an action's Consider and Done are heard, in order: the actor, then
/// what it acts on. A tile's `On` side is everything standing on it but the
/// actor (a hazard, an item lying there), in `SpawnSeq` order, so a Done<Move>
/// a step has already made does not count the mover as its own occupant.
pub(crate) fn sides(reads: Reads<'_>, action: &Action) -> Vec<(Entity, Side)> {
    let mut heard = vec![(action.actor, Side::Actor)];
    match action.on {
        On::Tile(x, y) => {
            let mut there: Vec<(SpawnSeq, Entity)> = reads
                .select::<(Entity, &Position, &SpawnSeq)>()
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
mod tests;
