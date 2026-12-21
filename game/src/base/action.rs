//! The action vocabulary core names: what a verb acts on, how it finds it, and who
//! refused it. The action record and the rules over these stay in `action`, which
//! re-exports them.

use hecs::Entity;

use std::fmt::Debug;

use crate::base::means::Means;
use crate::base::provoked::Provoked;
use crate::base::reason::ReasonId;
use crate::base::resolve::Resolve;
use crate::base::skill::SkillId;
use crate::base::state::GameState;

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

/// An action's place in `GameState.turn`. Only meaningful within the turn
/// that minted it: never stored on anything that outlives it, never saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ActionId(pub(crate) u32);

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
    fn provokes(&self, _state: &GameState, _ask: &Self::Ask) -> Option<Provoked> {
        None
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
    fn provokes(verb: &V, state: &GameState, ask: &V::Ask) -> Option<Provoked>;
    fn act(verb: V, r: &mut Resolve<'_>, action: &Action, asked: Asked<V::Ask>) -> V::Result;
}

/// A kind of action: its verb's `Verb::NAME`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct VerbId(pub &'static str);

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

/// One part's change to a Consider's answer: the reasons a why-line names.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Changed<A> {
    pub by: Entity,
    pub before: A,
    pub after: A,
}

/// What the Consider yields: the settled answer, who refused it, and which
/// part changed what. The Do and a preview get it the same way.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Asked<A> {
    pub ask: A,
    pub refused: Option<Why>,
    pub trace: Vec<Changed<A>>,
}
