//! `Command` and `apply_commands`: the only place the world is mutated during play (ADR 0002).

use hecs::Entity;
use rand::RngExt;

use crate::action::{
    Action, Any, Asked, Attempt, Cause, Commit, Done, Exit, How, MAX_REACTIONS, On, Reach, Verb,
    Why,
};
use crate::ammo;
use crate::cache;
use crate::climb;
use crate::combat;
use crate::cost;
use crate::damage::Damage;
use crate::effect;
use crate::entity::{
    Appearance, BlocksMovement, DamageTypes, Dead, Energy, Found, Health, Hits, Item, Position,
    SpawnSeq, Strikes, Summoned, Weapon,
};
use crate::equipment;
use crate::event::{Ctx, Out, Side, settle};
use crate::fov;
use crate::fx;
use crate::grammar::Subject;
use crate::holding;
use crate::input::Dir;
use crate::map::Tile;
use crate::ranged::{self, Fire, Throw};
use crate::spell;
use crate::state::GameState;
use crate::strike::Strike;
use crate::technique::creature_at;
use crate::time;
use crate::verbs::{
    self, Ascend, Close, Craft, Descend, Die, Draw, Equip, Nock, PickUp, Quiver, Ride, Salvage,
    Sprint, Unequip, WaitForPhase,
};

/// Upper bound on commands applied per `apply_commands` call, so a handler
/// feedback loop degrades into an error message instead of a hang. Each
/// scheduler step (one action, one timer firing, one clock jump) drains the
/// queue in its own call, so the budget is per step: a crowd of actors
/// between two player turns never shares it.
pub const MAX_COMMANDS_PER_STEP: usize = 1000;

/// Where a hit came from. Only `Melee` hits trigger on-hit effects, so an
/// effect's own damage can never re-apply effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DamageCause {
    Melee {
        attacker: Entity,
        types: DamageTypes,
        /// A graze, not a full hit: `Done<Damage>`'s on-hit parts read it (ADR 0017).
        graze: bool,
        /// The blow spent an opening on its target: a heavy blow
        /// (`fx::Weight`).
        opened: bool,
    },
    /// Thrown or fired: armored against like a blow, but not an on-hit
    /// source, so a missile never triggers its thrower's on-hit parts.
    Ranged {
        attacker: Entity,
        types: DamageTypes,
    },
    /// A spell, resisted by armor of its kinds (none for raw force), and not
    /// an on-hit source.
    Spell {
        caster: Entity,
        types: DamageTypes,
    },
    Effect {
        effect: Entity,
    },
    /// Falling into a chasm: of no kind, so armor doesn't help.
    Fall,
}

impl DamageCause {
    /// What armor can resist. Effect damage is of no kind, so it passes.
    pub(crate) fn types(self) -> DamageTypes {
        match self {
            Self::Melee { types, .. } | Self::Ranged { types, .. } | Self::Spell { types, .. } => {
                types
            }
            Self::Effect { .. } | Self::Fall => DamageTypes::default(),
        }
    }

    /// Whether it is a graze, not a full hit.
    pub(crate) fn grazed(self) -> bool {
        matches!(self, Self::Melee { graze: true, .. })
    }
}

/// A verb's variant holds the verb (`verbs.rs`, `Move` and `Wait` here) and the
/// action that caused it (`None` for a root), and runs through `bracket`
/// (ADR 0037). The rest run as before until their verb moves:
/// `Cast` and `Perform` cost their actor energy (see `cost::of`) and the other
/// consequences of those, and bookkeeping, have no verb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    /// Step, or bump what is in the way.
    Move(Move, Option<Cause>),
    /// Do nothing for a standard action.
    Wait(Wait, Option<Cause>),
    PickUp(verbs::PickUp, Option<Cause>),
    Drop(verbs::Drop, Option<Cause>),
    Equip(verbs::Equip, Option<Cause>),
    Unequip(verbs::Unequip, Option<Cause>),
    /// Hurl `item`, carried or equipped, at the tile `at`. It flies to the
    /// first creature or wall on the line (ADR 0013) and comes to rest there.
    Throw(ranged::Throw, Option<Cause>),
    /// Shoot the launcher `actor` wields at the tile `at`, with the nocked
    /// arrow or else the next one in an equipped quiver.
    Fire(ranged::Fire, Option<Cause>),
    /// A missile comes to rest, or breaks, after its flight (`Fire`'s or
    /// `Throw`'s consequence, with its `Strike`).
    Land(ranged::Land, Option<Cause>),
    Draw(verbs::Draw, Option<Cause>),
    Nock(verbs::Nock, Option<Cause>),
    Quiver(verbs::Quiver, Option<Cause>),
    /// Cast `spell`, which `actor` knows, at the tile `at` (ADR 0014).
    Cast(spell::Cast, Option<Cause>),
    /// A cast's price, taken (`Cast`'s first consequence).
    Pay(spell::Pay, Option<Cause>),
    /// Perform `technique`, which `actor` knows, at the tile `at` (ADR 0024).
    Perform(crate::technique::Perform, Option<Cause>),
    /// An opportunist's free blow at a mover, its answer to the mover's
    /// Commit (`opportunity.rs`).
    FreeBlow(crate::opportunity::FreeBlow, Option<Cause>),
    /// Test verbs (`testkit`, the proof that a new verb is contained): a
    /// creature eats; a creature resists another.
    #[cfg(test)]
    Eat(crate::testkit::Eat, Option<Cause>),
    #[cfg(test)]
    Resist(crate::testkit::Resist, Option<Cause>),
    Ride(verbs::Ride, Option<Cause>),
    Recharge(verbs::Recharge, Option<Cause>),
    Study(verbs::Study, Option<Cause>),
    Practice(verbs::Practice, Option<Cause>),
    Salvage(verbs::Salvage, Option<Cause>),
    Craft(verbs::Craft, Option<Cause>),
    Close(verbs::Close, Option<Cause>),
    Fall(verbs::Fall, Option<Cause>),
    Sink(verbs::Sink, Option<Cause>),
    Sprint(verbs::Sprint, Option<Cause>),
    Descend(verbs::Descend, Option<Cause>),
    /// Use a knotted rope beside a chasm: climb down to the next floor.
    ClimbDown(climb::ClimbDown, Option<Cause>),
    Forfeit(cache::Forfeit, Option<Cause>),
    Ascend(verbs::Ascend, Option<Cause>),
    WaitForPhase(verbs::WaitForPhase, Option<Cause>),
    FollowStyle(verbs::FollowStyle, Option<Cause>),
    SpendMana(verbs::SpendMana, Option<Cause>),
    AddHeat(verbs::AddHeat, Option<Cause>),
    Attack(Attack, Option<Cause>),
    Strike(Strike, Option<Cause>),
    Damage(Damage, Option<Cause>),
    Die(verbs::Die, Option<Cause>),
    UseUp(verbs::UseUp, Option<Cause>),
    Dismiss(verbs::Dismiss, Option<Cause>),
    ApplyEffect(verbs::ApplyEffect, Option<Cause>),
    ModifyDuration(verbs::ModifyDuration, Option<Cause>),
    ExpireEffect(verbs::ExpireEffect, Option<Cause>),
    BleedTick(verbs::BleedTick, Option<Cause>),
    Regenerate(verbs::Regenerate, Option<Cause>),
    LastOut(verbs::LastOut, Option<Cause>),
    Wake(verbs::Wake, Option<Cause>),
    /// Scheduler only: `actor` remembers where it last saw an enemy, or
    /// forgets (`None`). Queued before it decides (`ai::notice`).
    Notice {
        actor: Entity,
        at: Option<(i32, i32)>,
    },
    /// Scheduler only: a shaken `actor` breaks and flees (`ai::morale`).
    Break(Entity),
    /// Scheduler only: a fleer with no step farther from the enemy at its
    /// elbow turns on it (`ai::morale`).
    Stand(Entity),
    /// Scheduler only: a fleer that ran for kin has reached them: it raises the
    /// alarm, hands them its quarry and steadies (`ai::morale`).
    Rally(Entity),
    /// Scheduler only: a fleeing `actor` perceives an enemy now, so it is
    /// still being chased (`ai::morale`).
    Chased(Entity),
    /// Scheduler only: a fleer unchased for `Morale.calm` steadies
    /// (`ai::morale`).
    Steady(Entity),
    /// Scheduler only: a roamer sets off for `to` (`ai::route`).
    SetRoute {
        actor: Entity,
        to: (i32, i32),
    },
    /// The player arrived on a tile: the floor items there become `Found`.
    FindItems(Entity),
    /// Scheduler only: move the clock forward and grant actors energy.
    AdvanceClock {
        ticks: u64,
    },
    /// Scheduler only: recompute the player's field of view and remember
    /// what it shows. Queued once per player turn (ADR 0007).
    UpdateFov,
    /// Scheduler only: the player's `Ledger` notes the turn just taken
    /// (`telling::ledger::keep`). Queued once per player turn.
    KeepLedger(Entity),
}

impl Command {
    /// A verb's command with `cause` as its cause, unless it names its own
    /// (a handler may push an action caused by another, ADR 0037's succubus).
    /// Other commands are no actions and have none.
    pub(crate) fn caused_by(self, cause: Option<Cause>) -> Self {
        match self {
            Command::Move(verb, None) => Command::Move(verb, cause),
            Command::Wait(verb, None) => Command::Wait(verb, cause),
            Command::Attack(verb, None) => Command::Attack(verb, cause),
            Command::PickUp(verb, None) => Command::PickUp(verb, cause),
            Command::Drop(verb, None) => Command::Drop(verb, cause),
            Command::Equip(verb, None) => Command::Equip(verb, cause),
            Command::Unequip(verb, None) => Command::Unequip(verb, cause),
            Command::Draw(verb, None) => Command::Draw(verb, cause),
            Command::Nock(verb, None) => Command::Nock(verb, cause),
            Command::Quiver(verb, None) => Command::Quiver(verb, cause),
            Command::Study(verb, None) => Command::Study(verb, cause),
            Command::Practice(verb, None) => Command::Practice(verb, cause),
            Command::Craft(verb, None) => Command::Craft(verb, cause),
            Command::Salvage(verb, None) => Command::Salvage(verb, cause),
            Command::Close(verb, None) => Command::Close(verb, cause),
            Command::Fall(verb, None) => Command::Fall(verb, cause),
            Command::Sink(verb, None) => Command::Sink(verb, cause),
            Command::Sprint(verb, None) => Command::Sprint(verb, cause),
            Command::Descend(verb, None) => Command::Descend(verb, cause),
            Command::ClimbDown(verb, None) => Command::ClimbDown(verb, cause),
            Command::Forfeit(verb, None) => Command::Forfeit(verb, cause),
            Command::Ascend(verb, None) => Command::Ascend(verb, cause),
            Command::WaitForPhase(verb, None) => Command::WaitForPhase(verb, cause),
            Command::FollowStyle(verb, None) => Command::FollowStyle(verb, cause),
            Command::Recharge(verb, None) => Command::Recharge(verb, cause),
            Command::UseUp(verb, None) => Command::UseUp(verb, cause),
            Command::Dismiss(verb, None) => Command::Dismiss(verb, cause),
            Command::ExpireEffect(verb, None) => Command::ExpireEffect(verb, cause),
            Command::ModifyDuration(verb, None) => Command::ModifyDuration(verb, cause),
            Command::Ride(verb, None) => Command::Ride(verb, cause),
            Command::SpendMana(verb, None) => Command::SpendMana(verb, cause),
            Command::AddHeat(verb, None) => Command::AddHeat(verb, cause),
            Command::Strike(verb, None) => Command::Strike(verb, cause),
            Command::Throw(verb, None) => Command::Throw(verb, cause),
            Command::Fire(verb, None) => Command::Fire(verb, cause),
            Command::Land(verb, None) => Command::Land(verb, cause),
            Command::Damage(verb, None) => Command::Damage(verb, cause),
            Command::Die(verb, None) => Command::Die(verb, cause),
            Command::ApplyEffect(verb, None) => Command::ApplyEffect(verb, cause),
            Command::BleedTick(verb, None) => Command::BleedTick(verb, cause),
            Command::Regenerate(verb, None) => Command::Regenerate(verb, cause),
            Command::LastOut(verb, None) => Command::LastOut(verb, cause),
            Command::Wake(verb, None) => Command::Wake(verb, cause),
            Command::Cast(verb, None) => Command::Cast(verb, cause),
            Command::Pay(verb, None) => Command::Pay(verb, cause),
            Command::Perform(verb, None) => Command::Perform(verb, cause),
            Command::FreeBlow(verb, None) => Command::FreeBlow(verb, cause),
            #[cfg(test)]
            Command::Eat(verb, None) => Command::Eat(verb, cause),
            #[cfg(test)]
            Command::Resist(verb, None) => Command::Resist(verb, cause),
            other => other,
        }
    }
}

impl GameState {
    /// Queues `command` and applies it with everything it triggers. A
    /// method, so arguments may read `self` (`state.run(Wait(state.player))`).
    pub(crate) fn run(&mut self, command: Command) {
        self.commands.push_back(command);
        apply_commands(self);
    }
}

/// Drains the command queue. This is the only code that mutates the world.
pub(crate) fn apply_commands(state: &mut GameState) {
    drain(state);
    // Both queues are empty: the turn's actions have all resolved.
    state.turn.clear();
    state.log.end_turn();
}

/// Applies `commands`, then what was `set_off`, until both are empty, or
/// drops the rest at `MAX_COMMANDS_PER_STEP`. A Commit's answers are drained
/// here too, nested, on queues of their own (`bracket`).
fn drain(state: &mut GameState) {
    let mut applied = 0;
    // What an action set off waits until the action has resolved whole.
    while let Some(command) = state
        .commands
        .pop_front()
        .or_else(|| state.set_off.pop_front())
    {
        if applied == MAX_COMMANDS_PER_STEP {
            let dropped = state.commands.len() + state.set_off.len() + 1;
            state.commands.clear();
            state.set_off.clear();
            state.log.push(format!(
                "Error: command limit ({MAX_COMMANDS_PER_STEP}) reached; dropped {dropped} queued commands."
            ));
            return;
        }
        applied += 1;
        match command {
            Command::Move(verb, cause) => bracket(state, verb, cause),
            Command::Wait(verb, cause) => bracket(state, verb, cause),
            Command::Attack(verb, cause) => bracket(state, verb, cause),
            Command::PickUp(verb, cause) => bracket(state, verb, cause),
            Command::Drop(verb, cause) => bracket(state, verb, cause),
            Command::Equip(verb, cause) => bracket(state, verb, cause),
            Command::Unequip(verb, cause) => bracket(state, verb, cause),
            Command::Draw(verb, cause) => bracket(state, verb, cause),
            Command::Nock(verb, cause) => bracket(state, verb, cause),
            Command::Quiver(verb, cause) => bracket(state, verb, cause),
            Command::Study(verb, cause) => bracket(state, verb, cause),
            Command::Practice(verb, cause) => bracket(state, verb, cause),
            Command::Craft(verb, cause) => bracket(state, verb, cause),
            Command::Salvage(verb, cause) => bracket(state, verb, cause),
            Command::Close(verb, cause) => bracket(state, verb, cause),
            Command::Fall(verb, cause) => bracket(state, verb, cause),
            Command::Sink(verb, cause) => bracket(state, verb, cause),
            Command::Sprint(verb, cause) => bracket(state, verb, cause),
            Command::Descend(verb, cause) => bracket(state, verb, cause),
            Command::ClimbDown(verb, cause) => bracket(state, verb, cause),
            Command::Forfeit(verb, cause) => bracket(state, verb, cause),
            Command::Ascend(verb, cause) => bracket(state, verb, cause),
            Command::WaitForPhase(verb, cause) => bracket(state, verb, cause),
            Command::FollowStyle(verb, cause) => bracket(state, verb, cause),
            Command::Recharge(verb, cause) => bracket(state, verb, cause),
            Command::UseUp(verb, cause) => bracket(state, verb, cause),
            Command::Dismiss(verb, cause) => bracket(state, verb, cause),
            Command::ExpireEffect(verb, cause) => bracket(state, verb, cause),
            Command::ModifyDuration(verb, cause) => bracket(state, verb, cause),
            Command::Ride(verb, cause) => bracket(state, verb, cause),
            Command::SpendMana(verb, cause) => bracket(state, verb, cause),
            Command::AddHeat(verb, cause) => bracket(state, verb, cause),
            Command::Strike(verb, cause) => bracket(state, verb, cause),
            Command::Throw(verb, cause) => bracket(state, verb, cause),
            Command::Fire(verb, cause) => bracket(state, verb, cause),
            Command::Land(verb, cause) => bracket(state, verb, cause),
            Command::Damage(verb, cause) => bracket(state, verb, cause),
            Command::Die(verb, cause) => bracket(state, verb, cause),
            Command::ApplyEffect(verb, cause) => bracket(state, verb, cause),
            Command::BleedTick(verb, cause) => bracket(state, verb, cause),
            Command::Regenerate(verb, cause) => bracket(state, verb, cause),
            Command::LastOut(verb, cause) => bracket(state, verb, cause),
            Command::Wake(verb, cause) => bracket(state, verb, cause),
            Command::Cast(verb, cause) => bracket(state, verb, cause),
            Command::Pay(verb, cause) => bracket(state, verb, cause),
            Command::Perform(verb, cause) => bracket(state, verb, cause),
            Command::FreeBlow(verb, cause) => bracket(state, verb, cause),
            #[cfg(test)]
            Command::Eat(verb, cause) => bracket(state, verb, cause),
            #[cfg(test)]
            Command::Resist(verb, cause) => bracket(state, verb, cause),
            _ => apply_unbracketed(state, command),
        }
    }
}

/// Runs `verb` as one action (ADR 0037, 0038): mint it into `state.turn`; if
/// a participant is dead or gone it ends `Interrupted`, if it is too many
/// reactions deep `Refused` (`exhausted`); otherwise Consider, Commit,
/// Attempt and Do (`resolve`). Then tell its `Done<V>` and `Done<Any>`,
/// whatever the exit. What the Do pushes is queued before what the Done's
/// handlers push.
pub(crate) fn bracket<V: Verb>(state: &mut GameState, verb: V, cause: Option<Cause>) {
    let id = state.turn.mint(Action::of_verb(state, &verb), cause);
    let Some(action) = state.turn.action(id).cloned() else {
        return;
    };
    // The log marks what it pushes with this action until the Done; a nested
    // bracket hands the stamp back.
    let stamp = log_stamp(state, &action);
    let outer = state.log.stamp(Some(stamp));
    let exit = if gone(state, &verb) {
        Exit::Interrupted
    } else if state.turn.depth(id) > MAX_REACTIONS {
        Exit::Refused(Why {
            by: action.actor,
            reason: state.blueprints.reasons().exhausted(),
        })
    } else {
        resolve(state, &action, verb)
    };
    state.turn.end(id, exit);
    tell(
        state,
        &action,
        Done {
            action: id,
            verb,
            exit,
        },
    );
    tell(
        state,
        &action,
        Done {
            action: id,
            verb: Any,
            exit: exit.erased(),
        },
    );
    state.log.stamp(outer);
}

/// What the log needs to know of `action` (docs/plans/log-colour.md).
fn log_stamp(state: &GameState, action: &Action) -> crate::state::Stamp {
    let glyph = |entity: Entity| {
        state
            .world
            .get::<&Appearance>(entity)
            .ok()
            .map(|look| (look.glyph, look.fg))
    };
    let root = state.turn.root(action.id);
    let root_actor = state
        .turn
        .action(root)
        .map_or(action.actor, |root| root.actor);
    // An effect's own action (a bleed's damage, its expiry) is its thread's.
    let lasting = if state
        .world
        .satisfies::<&crate::entity::EffectTarget>(action.actor)
    {
        state
            .world
            .get::<&SpawnSeq>(action.actor)
            .ok()
            .map(|seq| seq.0)
    } else {
        None
    };
    let ancestors = state.turn.ancestors(action.id);
    let reaction_root = std::iter::once(action.id)
        .chain(ancestors.iter().copied())
        .find(|&link| state.turn.reacts(link));
    let reactor = reaction_root
        .and_then(|link| state.turn.action(link))
        .map(|link| link.actor);
    crate::state::Stamp {
        id: action.id,
        ancestors,
        verb: action.verb,
        to_player: action.on == On::Creature(state.player),
        reaction_root,
        root_glyph: glyph(root_actor),
        reactor_glyph: reactor.and_then(glyph),
        lasting,
    }
}

/// Whether one of `verb`'s participants is dead or gone.
fn gone<V: Verb>(state: &GameState, verb: &V) -> bool {
    verb.participants()
        .into_iter()
        .flatten()
        .any(|entity| !state.world.contains(entity) || state.world.satisfies::<&Dead>(entity))
}

/// Consider, Commit, Attempt, Do (ADR 0038). A refusal at the Consider costs
/// nothing; past it the actor has resolved to act and paid.
fn resolve<V: Verb>(state: &mut GameState, action: &Action, verb: V) -> Exit<V::Result> {
    let id = action.id;
    let asked = crate::action::consider(state, action, verb);
    if let Some(why) = asked.refused {
        return Exit::Refused(why);
    }
    // Commit. Only the turn's own actor pays: a step taken on someone else's
    // turn costs nothing, as a riposte does.
    let root = state
        .turn
        .action(state.turn.root(id))
        .map(|root| root.actor);
    if let Some(cost) = verb.cost(state)
        && root == Some(action.actor)
    {
        charge(state, action.actor, cost);
    }
    let provokes = verb.provokes(state, &asked.ask);
    let answered = commit(state, action, verb, provokes);
    // Attempt: the last chance, against the world the Commit left.
    if gone(state, &verb) {
        return Exit::Interrupted;
    }
    let asked = if answered {
        let again = crate::action::consider(state, action, verb);
        if let Some(why) = again.refused {
            return Exit::Refused(why);
        }
        again
    } else {
        asked
    };
    if let Some(why) = attempt(state, action, verb, provokes) {
        return Exit::Refused(why);
    }
    // Do.
    let (pushed, set_off) = (state.commands.len(), state.set_off.len());
    let result = verb.act(state, action, asked);
    // What the Do pushed is caused by it: a consequence, or a reaction if it
    // went to `set_off` (an unbracketed riposte).
    for command in state.commands.iter_mut().skip(pushed) {
        *command = command.caused_by(Some(Cause::Consequence(id)));
    }
    for command in state.set_off.iter_mut().skip(set_off) {
        *command = command.caused_by(Some(Cause::Reaction(id)));
    }
    Exit::Did(result)
}

/// Tells `Commit<V>`, then `Commit<Any>`, to the actor, what it acts on and
/// what stands `Near`, and resolves their answers whole, consequences
/// included, on queues of their own: nothing queued earlier runs among them,
/// and their `Damage` and `Die` land before the Attempt. Whether any part
/// answered.
fn commit<V: Verb>(
    state: &mut GameState,
    action: &Action,
    verb: V,
    provokes: Option<crate::opportunity::Provoked>,
) -> bool {
    let commands = std::mem::take(&mut state.commands);
    let set_off = std::mem::take(&mut state.set_off);
    let id = action.id;
    tell_near(
        state,
        action,
        Commit {
            action: id,
            verb,
            provokes,
        },
    );
    tell_near(
        state,
        action,
        Commit {
            action: id,
            verb: Any,
            provokes,
        },
    );
    let answered = !state.commands.is_empty() || !state.set_off.is_empty();
    drain(state);
    state.commands = commands;
    state.set_off = set_off;
    answered
}

/// Fires `Attempt<V>` for real at the actor, then at what it acts on; who
/// refused it and why, if a part did.
fn attempt<V: Verb>(
    state: &mut GameState,
    action: &Action,
    verb: V,
    provokes: Option<crate::opportunity::Provoked>,
) -> Option<Why> {
    attempt_as(state, action, verb, provokes).or_else(|| attempt_as(state, action, Any, provokes))
}

/// `attempt` for one event type: `Attempt<V>` or `Attempt<Any>`.
fn attempt_as<V: crate::action::Reports>(
    state: &mut GameState,
    action: &Action,
    verb: V,
    provokes: Option<crate::opportunity::Provoked>,
) -> Option<Why> {
    let mut out = Out::of(Some(action.id));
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
        rng: &mut state.rngs.combat,
        out: &mut out,
    };
    let mut ev = Attempt {
        action: action.id,
        verb,
        provokes,
        refused: None,
    };
    let mut by = None;
    for (target, at) in crate::action::sides(&state.world, action) {
        let flow =
            state
                .events
                .fire_traced(&mut ctx, target, at, ev, &mut |holder, before, after| {
                    if before.refused.is_none() && after.refused.is_some() {
                        by = Some(holder);
                    }
                });
        let stopped = flow.is_break();
        ev = settle(flow);
        if stopped {
            break;
        }
    }
    let (pushed, reacted) = out.into_parts();
    state.commands.extend(pushed);
    state.set_off.extend(reacted);
    ev.refused.map(|reason| Why {
        by: by.unwrap_or(action.actor),
        reason,
    })
}

/// Fires a Done at `action`'s actor, then at what it acted on, for real:
/// handlers draw from the combat stream, their consequences go to
/// `commands` and their reactions to `set_off`.
fn tell<E: Clone + 'static>(state: &mut GameState, action: &Action, ev: E) {
    let heard = crate::action::sides(&state.world, action);
    tell_to(state, action, &heard, ev);
}

/// `tell`, and then at each bystander `Side::Near` that holds a part
/// answering `E` there (gathered only if some handler of `E` hears it).
fn tell_near<E: Clone + 'static>(state: &mut GameState, action: &Action, ev: E) {
    let mut heard = crate::action::sides(&state.world, action);
    if state.events.heard_at::<E>(Side::Near) {
        let near = crate::action::near(&state.world, action, |entity| {
            state.events.hears::<E>(&state.world, entity, Side::Near)
        });
        heard.extend(near.into_iter().map(|entity| (entity, Side::Near)));
    }
    tell_to(state, action, &heard, ev);
}

/// Fires `ev` for real at each of `heard`, in order, until a handler stops
/// it.
fn tell_to<E: Clone + 'static>(
    state: &mut GameState,
    action: &Action,
    heard: &[(Entity, Side)],
    ev: E,
) {
    let mut out = Out::of(Some(action.id));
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
        rng: &mut state.rngs.combat,
        out: &mut out,
    };
    let mut ev = ev;
    for &(target, at) in heard {
        let flow = state.events.fire(&mut ctx, target, at, ev);
        let stopped = flow.is_break();
        ev = settle(flow);
        if stopped {
            break;
        }
    }
    let (pushed, reacted) = out.into_parts();
    state.commands.extend(pushed);
    state.set_off.extend(reacted);
}

/// Spends `cost` of `actor`'s energy, and lets it gather what it does as it
/// acts (`ammo::gather`).
fn charge(state: &mut GameState, actor: Entity, cost: i64) {
    spend_energy(state, actor, cost);
    ammo::gather(state, actor);
}

/// A command whose verb has not moved onto `bracket` yet, or bookkeeping.
fn apply_unbracketed(state: &mut GameState, command: Command) {
    match command {
        // Bracketed, by `apply_commands`.
        Command::Move(..)
        | Command::Wait(..)
        | Command::Attack(..)
        | Command::PickUp(..)
        | Command::Drop(..)
        | Command::Equip(..)
        | Command::Unequip(..)
        | Command::Draw(..)
        | Command::Nock(..)
        | Command::Quiver(..)
        | Command::Study(..)
        | Command::Practice(..)
        | Command::Craft(..)
        | Command::Salvage(..)
        | Command::Close(..)
        | Command::Fall(..)
        | Command::Sink(..)
        | Command::Sprint(..)
        | Command::Descend(..)
        | Command::ClimbDown(..)
        | Command::Forfeit(..)
        | Command::Ascend(..)
        | Command::WaitForPhase(..)
        | Command::FollowStyle(..)
        | Command::Recharge(..)
        | Command::UseUp(..)
        | Command::Dismiss(..)
        | Command::ExpireEffect(..)
        | Command::ModifyDuration(..)
        | Command::Ride(..)
        | Command::SpendMana(..)
        | Command::AddHeat(..)
        | Command::Strike(..)
        | Command::Throw(..)
        | Command::Fire(..)
        | Command::Land(..)
        | Command::Damage(..)
        | Command::Die(..)
        | Command::ApplyEffect(..)
        | Command::BleedTick(..)
        | Command::Regenerate(..)
        | Command::LastOut(..)
        | Command::Wake(..)
        | Command::Cast(..)
        | Command::Pay(..)
        | Command::Perform(..)
        | Command::FreeBlow(..) => {}
        #[cfg(test)]
        Command::Eat(..) | Command::Resist(..) => {}
        Command::Notice { actor, at } => crate::ai::remember(state, actor, at),
        Command::Break(actor) => crate::ai::break_off(state, actor),
        Command::Stand(actor) => crate::ai::stand(state, actor),
        Command::Rally(actor) => crate::ai::rally(state, actor),
        Command::Chased(actor) => crate::ai::chased(state, actor),
        Command::Steady(actor) => crate::ai::steady(state, actor),
        Command::SetRoute { actor, to } => {
            let _ = state.world.insert_one(actor, crate::entity::Route { to });
        }
        Command::AdvanceClock { ticks } => time::advance_clock(state, ticks),
        Command::UpdateFov => {
            fov::update(state);
            crate::lore::sight(state);
            crate::sleep::note(state);
            crate::hint::sight(state);
        }
        Command::FindItems(finder) => find_items(state, finder),
        Command::KeepLedger(_) => crate::telling::ledger::keep(state),
    }
}

/// Fires `ev` at `target` on side `at`, outside any bracket, and queues what
/// the handlers push (`react` to `set_off`): for tests that tell a part one
/// Done by hand. Every action is bracketed, so play never fires outside one.
#[cfg(test)]
pub(crate) fn dispatch<E: 'static>(
    state: &mut GameState,
    target: Entity,
    at: crate::event::Side,
    ev: E,
) -> std::ops::ControlFlow<E, E> {
    let mut out = Out::default();
    let mut ctx = Ctx {
        world: &state.world,
        map: &state.map,
        visible: &state.visible,
        player: state.player,
        blueprints: &state.blueprints,
        now: state.now,
        during: None,
        turn: &state.turn,
        holder: Entity::DANGLING,
        rng: &mut state.rngs.combat,
        out: &mut out,
    };
    let flow = state.events.fire(&mut ctx, target, at, ev);
    let (pushed, reacted) = out.into_parts();
    state.commands.extend(pushed);
    state.set_off.extend(reacted);
    flow
}

/// Actors without `Energy` (not scheduled, e.g. in tests) act for free.
fn spend_energy(state: &mut GameState, actor: Entity, cost: i64) {
    if let Ok(mut energy) = state.world.get::<&mut Energy>(actor) {
        energy.0 = energy.0.saturating_sub(cost);
    }
}

/// Screens the player's input before it becomes an action. A move into a
/// wall (any wall, seen or not, for now), a pick-up with nothing to take,
/// or an equip or unequip that can't happen is refused with a message: nothing is queued, no energy is spent and no
/// time passes. Returns whether the input was refused.
pub(crate) fn reject_input(state: &mut GameState, command: &Command) -> bool {
    match *command {
        Command::Move(Move { actor: entity, dir }, _) => {
            let Some(to) = destination(state, entity, dir) else {
                return false;
            };
            if is_wall(state, to) {
                log_wall_bump(state, entity, to);
            } else if thing_blocks(state, to) {
                // A fixture or other blocking thing: refused like a wall, for free.
                let mover = Subject::of(&state.world, entity);
                state
                    .log
                    .push(format!("Something blocks {} way.", mover.possessive()));
            } else if crate::sprint::is_sprinting(state, entity) && fightable_at(state, entity, to)
            {
                state.log.push("You can't attack while sprinting.");
            } else {
                return false;
            }
        }
        Command::Sprint(Sprint(entity), _) => {
            let Some(why) = crate::sprint::refusal(state, entity) else {
                return false;
            };
            state.log.push(why);
        }
        Command::Close(Close(entity), _) => {
            if closable(state, entity).is_some() {
                return false;
            }
            state.log.push("There is no open door beside you to close.");
        }
        Command::PickUp(PickUp(entity), _) => {
            if !floor_items_under(state, entity).is_empty() {
                return false;
            }
            state.log.push("There is nothing here to pick up.");
        }
        Command::Salvage(Salvage { actor, item }, _) => {
            match crate::craft::salvageable(state, actor, item) {
                Ok(()) => return false,
                Err(why) => state.log.push(why),
            }
        }
        Command::Craft(
            Craft {
                actor,
                recipe,
                inputs,
            },
            _,
        ) => match crate::craft::ready(state, actor, recipe, inputs) {
            Ok(_) => return false,
            Err(why) => state.log.push(why),
        },
        Command::WaitForPhase(WaitForPhase { phase, .. }, _) => {
            match crate::phase::refusal(state, phase) {
                None => return false,
                Some(why) => state.log.push(why),
            }
        }
        Command::Descend(Descend(entity), _) | Command::Ascend(Ascend(entity), _) => {
            let (stairs, refusal) = match *command {
                Command::Descend(..) => (Tile::StairsDown, "There are no stairs down here."),
                _ => (Tile::StairsUp, "There are no stairs up here."),
            };
            let on_stairs = state.world.get::<&Position>(entity).is_ok_and(|at| {
                let here = state.map.get(at.x, at.y);
                here == Some(&stairs) || (stairs == Tile::StairsUp && here == Some(&Tile::Rope))
            });
            if on_stairs {
                if matches!(*command, Command::Descend(..))
                    && let Some(why) = crate::dive::fixed_entrance_refusal(state, entity)
                {
                    state.log.push(why);
                    return true;
                }
                return false;
            }
            state.log.push(refusal);
        }
        Command::ClimbDown(verb, _) => {
            let Some(why) = crate::action::preview(state, verb).refused else {
                return false;
            };
            let words = state.blueprints.reasons().words(why.reason, "", "");
            state.log.push(words);
        }
        Command::Equip(Equip { actor, item, part }, _) => {
            let Err(message) = equipment::plan_equip(state, actor, item, part) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Unequip(Unequip { actor, item }, _) => {
            let Err(message) = equipment::check_unequip(state, actor, item) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Throw(Throw { actor, item, at }, _) => {
            let Err(message) = ranged::check_throw(state, actor, item, at) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Cast(spell::Cast { actor, spell, at }, _) => {
            let Err(message) = spell::check_cast(state, actor, spell, at) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Perform(
            crate::technique::Perform {
                actor,
                technique,
                at,
            },
            _,
        ) => {
            let verb = crate::technique::Perform {
                actor,
                technique,
                at,
            };
            let Some(why) = crate::action::preview(state, verb).refused else {
                return false;
            };
            // The same world the Consider read, so `refusal` finds what it did;
            // a part's own refusal has no `Refusal`, only its reason.
            let message = match crate::technique::refusal(state, actor, technique, at) {
                Some(refusal) => refusal.words(state, technique),
                None => {
                    let with = crate::technique::name(&state.world, technique);
                    state.blueprints.reasons().words(why.reason, &with, "")
                }
            };
            state.log.push(message);
        }
        Command::Fire(Fire { actor, at }, _) => {
            let Err(message) = ranged::check_fire(state, actor, at) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Draw(Draw(actor), _) => {
            let Err(message) = ranged::ready_fire(state, actor).map(|_| ()) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Nock(Nock { actor, arrow }, _) => {
            let Err(message) = ammo::check_nock(state, actor, arrow) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Quiver(Quiver { actor, arrow }, _) => {
            let Err(message) = ammo::check_quiver(state, actor, arrow) else {
                return false;
            };
            state.log.push(message);
        }
        _ => return false,
    }
    true
}

/// `actor`'s step in `dir` ends on rubble: a bump at a creature standing in it
/// is no step, so it costs a plain move.
fn onto_rubble(state: &GameState, actor: Entity, dir: Dir) -> bool {
    destination(state, actor, dir).is_some_and(|to| {
        state.map.get(to.0, to.1) == Some(&Tile::Rubble) && !fightable_at(state, actor, to)
    })
}

/// A creature other than one's own summon stands at `to`: walking there is
/// an attack.
pub(crate) fn fightable_at(state: &GameState, entity: Entity, to: (i32, i32)) -> bool {
    creature_at(&state.world, to)
        .is_some_and(|other| other != entity && !own_summon(state, entity, other))
}

/// Whether a step to `to` would put `entity` there: open ground, or your own
/// summon to trade places with. A wall, a door (opening it is the move), a
/// creature to bump or a blocking thing keep it where it is (`try_move`).
pub(crate) fn walks_to(state: &GameState, entity: Entity, to: (i32, i32)) -> bool {
    if is_wall(state, to) || state.map.get(to.0, to.1) == Some(&Tile::Door) {
        return false;
    }
    match creature_at(&state.world, to).filter(|&other| other != entity) {
        Some(other) => own_summon(state, entity, other),
        None => !state
            .world
            .query::<(&Position, &BlocksMovement)>()
            .iter()
            .any(|(pos, _)| (pos.x, pos.y) == to),
    }
}

/// Whether a blocking thing that is no creature (a fixture such as a campfire,
/// rubble) stands on `at`: a creature there is bumped, a thing is not.
pub(crate) fn thing_blocks(state: &GameState, at: (i32, i32)) -> bool {
    creature_at(&state.world, at).is_none()
        && state
            .world
            .query::<(&Position, &BlocksMovement)>()
            .iter()
            .any(|(pos, _)| (pos.x, pos.y) == at)
}

/// Walking into your own summon trades places with it.
fn own_summon(state: &GameState, owner: Entity, other: Entity) -> bool {
    state
        .world
        .get::<&Summoned>(other)
        .is_ok_and(|summoned| summoned.owner == owner)
}

fn destination(state: &GameState, entity: Entity, dir: Dir) -> Option<(i32, i32)> {
    let (dx, dy) = dir.delta();
    let current = state.world.get::<&Position>(entity).ok()?;
    Some((current.x + dx, current.y + dy))
}

/// Off-map counts as wall; a closed door is not one (walking in opens it).
fn is_wall(state: &GameState, (x, y): (i32, i32)) -> bool {
    !Tile::is_way(state.map.get(x, y))
}

/// Walking into a closed door opens it, and that is the move.
fn open_door(state: &mut GameState, entity: Entity, (x, y): (i32, i32)) {
    // Whoever stands beside the door and was hidden by it is the ambush: the
    // opener ends off balance for them to spend.
    let caught = !ambushers(state, entity, (x, y)).is_empty();
    state.map.set(x, y, Tile::DoorOpen);
    if crate::ai::can_see_player(&state.sight(), entity) || entity == state.player {
        let opener = Subject::of(&state.world, entity);
        state.log.push(opener.sentence("open", "the door"));
    }
    if caught {
        if crate::ai::can_see_player(&state.sight(), entity) || entity == state.player {
            let opener = Subject::of(&state.world, entity);
            state
                .log
                .push(opener.sentence("be", "caught in the doorway"));
        }
        effect::unbalance(state, entity);
    }
}

/// The awake enemies of `opener` standing beside the closed door at `door`
/// that it does not perceive: the player, not in view; a creature, not
/// perceived by it. Dozers don't count, so a castle's sleepers by a door stay
/// an ambush for the player.
fn ambushers(state: &GameState, opener: Entity, door: (i32, i32)) -> Vec<Entity> {
    let world = &state.world;
    let Some(me) = world.get::<&Position>(opener).ok().map(|p| *p) else {
        return Vec::new();
    };
    world
        .query::<(Entity, &Position)>()
        .with::<&Health>()
        .without::<&Dead>()
        .without::<&crate::entity::Dozing>()
        .iter()
        .filter(|&(other, at)| {
            other != opener
                && (at.x - door.0).abs().max((at.y - door.1).abs()) <= 1
                && crate::side::enemies(world, opener, other)
                && if opener == state.player {
                    state.visible.get(at.x, at.y) != Some(&true)
                } else {
                    !crate::ai::perceives(&state.sight(), opener, me, other, *at)
                }
        })
        .map(|(other, _)| other)
        .collect()
}

/// `Command::Close`: the first open door beside `actor` (in `Dir::ALL`
/// order) with nothing standing in it; `reject_input` has checked there is
/// one.
pub(crate) fn close_door(state: &mut GameState, actor: Entity) {
    let Some((x, y)) = closable(state, actor) else {
        return;
    };
    state.map.set(x, y, Tile::Door);
    let closer = Subject::of(&state.world, actor);
    state.log.push(closer.sentence("close", "the door"));
}

/// An open door beside `actor` that nothing stands in.
pub(crate) fn closable(state: &GameState, actor: Entity) -> Option<(i32, i32)> {
    let at = *state.world.get::<&Position>(actor).ok()?;
    Dir::ALL
        .into_iter()
        .map(|dir| {
            let (dx, dy) = dir.delta();
            (at.x + dx, at.y + dy)
        })
        .find(|&(x, y)| {
            state.map.get(x, y) == Some(&Tile::DoorOpen)
                && !state
                    .world
                    .query::<&Position>()
                    .iter()
                    .any(|pos| (pos.x, pos.y) == (x, y))
        })
}

fn log_wall_bump(state: &mut GameState, entity: Entity, (x, y): (i32, i32)) {
    let mover = Subject::of(&state.world, entity);
    state.log.push(match state.map.get(x, y) {
        Some(Tile::Chasm) => mover.sentence("stop", "at the edge of the chasm"),
        Some(Tile::DeepWater) => mover.sentence("stop", "at the water's edge"),
        Some(Tile::Boulder) => mover.sentence("bump", "into a boulder"),
        _ => mover.sentence("bump", "into a wall"),
    });
}

/// How much a fall into a chasm hurts the player, who lands a floor down.
const FALL_DAMAGE: i32 = 4;

/// `Command::Fall`: a creature forced into a chasm. The player drops to the
/// next floor, hurt; anything else is gone.
pub(crate) fn fall(state: &mut GameState, entity: Entity) {
    let faller = Subject::of(&state.world, entity);
    state.log.push(faller.sentence("fall", "into the chasm"));
    if entity == state.player {
        crate::dive::descend(state, entity);
        // Shoved in on someone else's turn: look around now, not after the
        // player's next action.
        state.commands.push_back(Command::UpdateFov);
        state.commands.push_back(
            Damage {
                target: entity,
                amount: FALL_DAMAGE,
                cause: DamageCause::Fall,
            }
            .into(),
        );
    } else {
        state.commands.push_back(Die { entity }.into());
    }
}

/// `Command::Sink`: a creature forced into deep water (docs/plans/fights-2.md).
/// Anything else drowns; the player hauls out where they went in and loses a
/// turn floundering, so water costs tempo where a chasm costs a floor.
pub(crate) fn sink(state: &mut GameState, entity: Entity) {
    if entity == state.player {
        state
            .log
            .push("You plunge into the deep water and haul yourself out.");
        spend_energy(state, entity, cost::FLOUNDER);
    } else {
        let sinker = Subject::of(&state.world, entity);
        state
            .log
            .push(sinker.sentence("sink", "into the deep water"));
        state.commands.push_back(Die { entity }.into());
    }
}

/// `a` and `b` trade tiles.
fn swap_places(state: &mut GameState, a: Entity, b: Entity) {
    let (Ok(at_a), Ok(at_b)) = (
        state.world.get::<&Position>(a).map(|p| *p),
        state.world.get::<&Position>(b).map(|p| *p),
    ) else {
        return;
    };
    relocate(state, a, (at_b.x, at_b.y), fx::Moved::Step);
    relocate(state, b, (at_a.x, at_a.y), fx::Moved::Step);
}

/// Puts `entity` on tile `to`. The one place a creature's tile is written
/// during play (a step, a swap, a shove, a leap), so that the effects stream
/// says every move (ADR 0022, 0033).
pub(crate) fn relocate(state: &mut GameState, entity: Entity, to: (i32, i32), how: fx::Moved) {
    let Ok(from) = state.world.get::<&mut Position>(entity).map(|mut pos| {
        let from = (pos.x, pos.y);
        (pos.x, pos.y) = to;
        from
    }) else {
        return;
    };
    fx::moved(state, entity, from, to, how);
}

/// What a step asks its parts: where it goes (they may send it elsewhere;
/// `None` for an actor with no tile) and the chance it stumbles, in basis
/// points (`None`: it cannot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Step {
    pub to: Option<(i32, i32)>,
    pub stumble_bp: Option<u32>,
}

/// A step one tile `dir`ward, or a bump at what is there: a door opens, a
/// creature is attacked, your own summon trades places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Move {
    pub actor: Entity,
    pub dir: Dir,
}

impl Verb for Move {
    const NAME: &'static str = "Move";
    type Ask = Step;
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn on(&self, state: &GameState) -> On {
        destination(state, self.actor, self.dir).map_or(On::Nothing, |(x, y)| On::Tile(x, y))
    }

    fn how(&self, _state: &GameState) -> How {
        How {
            reach: Reach::Place,
            ..How::default()
        }
    }

    /// A step onto rubble or into a closed door costs more, the phase may
    /// slow every step, and a sprinter's step that its stamina pays for
    /// costs half.
    fn cost(&self, state: &GameState) -> Option<i64> {
        let (actor, dir) = (self.actor, self.dir);
        let cost = if onto_rubble(state, actor, dir) {
            cost::RUBBLE_STEP
        } else if crate::ai::opens_a_door(state, actor, dir) {
            cost::OPEN_DOOR
        } else {
            cost::MOVE
        };
        // The phase's MoveCost, the one place it is read.
        let cost = crate::phase::grown(
            cost,
            crate::phase::rule(state, actor, |rule| match rule {
                crate::phase::Rule::MoveCost(pct) => Some(pct),
                _ => None,
            }),
        );
        Some(if crate::sprint::can_step(state, actor) {
            cost / 2
        } else {
            cost
        })
    }

    fn ask(&self, state: &GameState) -> Self::Ask {
        Step {
            to: destination(state, self.actor, self.dir),
            stumble_bp: None,
        }
    }

    /// A step that goes somewhere; a bump, a door or a wall never does.
    fn provokes(&self, state: &GameState, ask: &Step) -> Option<crate::opportunity::Provoked> {
        ask.to
            .filter(|&to| walks_to(state, self.actor, to))
            .map(|to| crate::opportunity::Provoked::Step { to })
    }

    fn act(self, state: &mut GameState, _action: &Action, asked: Asked<Self::Ask>) {
        // Paid for every step, whoever's turn it is; `cost` halved it.
        crate::sprint::pay_step(state, self.actor);
        if let Some(to) = asked.ask.to {
            try_move(state, self.actor, to, asked.ask.stumble_bp);
        }
    }
}

/// Doing nothing for a standard action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wait {
    pub actor: Entity,
}

impl Verb for Wait {
    const NAME: &'static str = "Wait";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn on(&self, _state: &GameState) -> On {
        On::Nothing
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        Some(cost::WAIT)
    }

    fn ask(&self, _state: &GameState) {}

    fn act(self, _state: &mut GameState, _action: &Action, _asked: Asked<()>) {}
}

impl From<Move> for Command {
    fn from(verb: Move) -> Self {
        Command::Move(verb, None)
    }
}

impl From<Wait> for Command {
    fn from(verb: Wait) -> Self {
        Command::Wait(verb, None)
    }
}

/// A bump at `target`: the weapon's blow at it, then its shape's (a shove, a
/// sweep, a thrust). Its Do runs each blow as a `Strike` it causes
/// (`combat::blow`). It costs nothing itself: the `Move` that bumped has paid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Attack {
    pub attacker: Entity,
    pub target: Entity,
}

impl Verb for Attack {
    const NAME: &'static str = "Attack";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.attacker
    }

    fn on(&self, _state: &GameState) -> On {
        On::Creature(self.target)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.attacker), Some(self.target)]
    }

    fn how(&self, _state: &GameState) -> How {
        How {
            means: crate::means::Means::of(crate::means::MeansId::MELEE),
            reach: Reach::Contact,
            ..How::default()
        }
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) {}

    fn act(self, state: &mut GameState, action: &Action, _asked: Asked<()>) {
        attack(state, action, self.attacker, self.target);
    }
}

impl From<Attack> for Command {
    fn from(verb: Attack) -> Self {
        Command::Attack(verb, None)
    }
}

/// A step to `target`, or a bump at what is there.
fn try_move(state: &mut GameState, entity: Entity, target: (i32, i32), stumble_bp: Option<u32>) {
    // AI moves still pay for a bump; the player's are screened out by
    // `reject_input` before they get here.
    // A closed door is a wall to what has no hands.
    let shut = state.map.get(target.0, target.1) == Some(&Tile::Door)
        && !crate::ai::opens_doors(&state.world, entity);
    if shut || is_wall(state, target) {
        log_wall_bump(state, entity, target);
        return;
    }
    if state.map.get(target.0, target.1) == Some(&Tile::Door) {
        open_door(state, entity, target);
        return;
    }

    if let Some(victim) = creature_at(&state.world, target).filter(|&other| other != entity) {
        if own_summon(state, entity, victim) {
            swap_places(state, entity, victim);
            return;
        }
        // No attacking at a sprint: the step goes nowhere.
        if !crate::sprint::is_sprinting(state, entity) {
            state.commands.push_back(
                Attack {
                    attacker: entity,
                    target: victim,
                }
                .into(),
            );
        }
        return;
    }

    let blocked = state
        .world
        .query::<(&Position, &BlocksMovement)>()
        .iter()
        .any(|(pos, _)| (pos.x, pos.y) == target);
    if blocked {
        let mover = Subject::of(&state.world, entity);
        state
            .log
            .push(format!("Something blocks {} way.", mover.possessive()));
        return;
    }

    // A fleeing creature that stumbles keeps its place, off balance. Only a
    // fleer with the part draws, so every other seeded world is unchanged.
    if stumbles(state, stumble_bp) {
        if crate::ai::can_see_player(&state.sight(), entity) {
            let line = Subject::of(&state.world, entity).sentence("stumble", "");
            state.log.push(line);
        }
        effect::unbalance(state, entity);
        return;
    }

    relocate(state, entity, target, fx::Moved::Step);
    // When it last stepped: a shot drawn on the move is a snap shot.
    let _ = state
        .world
        .insert_one(entity, crate::entity::Strode { at: state.now });
    // Footing is poor in rubble, for every creature alike.
    if state.map.get(target.0, target.1) == Some(&Tile::Rubble) {
        crate::effect::unbalance(state, entity);
    }
    if entity == state.player {
        state.commands.push_back(Command::FindItems(entity));
    }
}

/// Whether a step stumbles: the one roll, on the combat stream, only for a
/// step a part (`Stumbles`, on a fleer) gave a chance, so every other seeded
/// world is unchanged.
fn stumbles(state: &mut GameState, chance_bp: Option<u32>) -> bool {
    let Some(chance) = chance_bp else {
        return false;
    };
    state.rngs.combat.random_range(0..effect::BASIS_POINTS) < u64::from(chance)
}

/// Announces each floor item under `finder` the first time they stand on it.
fn find_items(state: &mut GameState, finder: Entity) {
    let new: Vec<Entity> = floor_items_under(state, finder)
        .into_iter()
        .filter(|&item| !state.world.satisfies::<&Found>(item))
        .collect();
    for item in new {
        let what = Subject::of(&state.world, item);
        let message = Subject::of(&state.world, finder).sentence("find", what.noun());
        state.log.push(message);
        let _ = state.world.insert_one(item, Found);
    }
}

/// The floor items on `entity`'s tile, in spawn order.
pub(crate) fn floor_items_under(state: &GameState, entity: Entity) -> Vec<Entity> {
    let Some(at) = state.world.get::<&Position>(entity).ok().map(|pos| *pos) else {
        return Vec::new();
    };
    let mut items: Vec<(Option<SpawnSeq>, Entity)> = state
        .world
        .query::<(Entity, &Position, &Item, Option<&SpawnSeq>)>()
        .iter()
        .filter(|&(item, pos, _, _)| *pos == at && item != entity)
        .map(|(item, _, _, seq)| (seq.copied(), item))
        .collect();
    items.sort();
    items.into_iter().map(|(_, item)| item).collect()
}

pub(crate) fn pick_up(state: &mut GameState, actor: Entity) {
    for item in floor_items_under(state, actor) {
        let _ = state.world.remove_one::<Position>(item);
        if ammo::stow_found(state, actor, item) {
            continue;
        }
        let what = Subject::of(&state.world, item);
        let message =
            Subject::of(&state.world, actor).sentence("pick", &format!("up {}", what.noun()));
        state.log.push(message);
        // What camp keeps and the bench works: a material, the first thing worth the walk home.
        if actor == state.player && state.world.satisfies::<&crate::entity::Material>(item) {
            crate::hint::fire(state, crate::hint::Trigger::ItemToBank);
        }
        holding::stow(&mut state.world, actor, item);
        // Carried things are inert, so the cache's part cannot hear this: the Do pushes
        // the follow-up itself (one verb, its own Attempt and Done).
        if state.world.satisfies::<&crate::entity::Offered>(item) {
            state
                .commands
                .push_back(crate::cache::Forfeit { actor, item }.into());
        }
    }
}

pub(crate) fn drop_item(state: &mut GameState, actor: Entity, item: Entity) {
    let carried = holding::carried(&state.world, actor).contains(&item);
    let at = state.world.get::<&Position>(actor).ok().map(|pos| *pos);
    let (true, Some(at)) = (carried, at) else {
        let message = Subject::of(&state.world, actor).sentence("do", "not carry that");
        state.log.push(message);
        return;
    };
    holding::unstow(&mut state.world, actor, item);
    // It lands where its dropper stands, so it counts as found; the player's
    // own drop is also left, so auto-explore never takes it back.
    let _ = state.world.insert(item, (at, Found));
    if actor == state.player {
        let _ = state.world.insert_one(item, crate::entity::Left);
    }
    let what = Subject::of(&state.world, item);
    let message = Subject::of(&state.world, actor).sentence("drop", what.noun());
    state.log.push(message);
}

fn attack(state: &mut GameState, action: &Action, attacker: Entity, target: Entity) {
    let cause = Some(Cause::Consequence(action.id));
    let mods = combat::BlowMods::bump(&state.world, attacker);
    let outcome = shaped_blow(state, attacker, target, &mods, None, cause);
    // A hit knocks back through the shove rider, queued after the damage so
    // the dead are not shoved (`technique::ride` checks health too).
    if let (Some(combat::Outcome::Hit), Some(Strikes::Back(tiles))) =
        (outcome, wielded_shape(state, attacker))
    {
        state.commands.push_back(
            Ride {
                actor: attacker,
                target,
                rider: crate::entity::Rider::Shove { tiles },
            }
            .into(),
        );
    }
}

/// A melee blow at `target` and at whoever the wielded weapon's shape strikes
/// besides (`shaped_victims`, from where `attacker` stands now): the one path
/// of a bump and of a one-creature technique's blow (ADR 0028). The second
/// victims take the same blow (`mods`, `via`) after the target's, each
/// `Reach::Shaped`; riders are the caller's and land on `target` only. An
/// unarmed blow has no weapon, so no shape. Returns how the target's landed.
pub(crate) fn shaped_blow(
    state: &mut GameState,
    attacker: Entity,
    target: Entity,
    mods: &combat::BlowMods,
    via: Option<Entity>,
    cause: Option<Cause>,
) -> Option<combat::Outcome> {
    let victims = if mods.unarmed {
        Vec::new()
    } else {
        shaped_victims(state, attacker, target)
    };
    let outcome = combat::blow(state, attacker, target, mods, via, cause);
    for victim in victims {
        let _ = combat::blow_reaching(state, attacker, victim, mods, via, cause, Reach::Shaped);
    }
    outcome
}

/// The `Strikes` of the weapon `combat::blow_strike` picks: the first one worn.
pub(crate) fn wielded_shape(state: &GameState, attacker: Entity) -> Option<Strikes> {
    let world = &state.world;
    let mut worn = equipment::equipped(world, attacker);
    worn.sort_by_key(|&(_, part)| part);
    let (weapon, _) = worn
        .into_iter()
        .find(|&(item, _)| world.satisfies::<&Weapon>(item))?;
    world.get::<&Strikes>(weapon).ok().map(|shape| *shape)
}

/// Who a melee blow's weapon shape strikes besides `target`, `attacker`
/// standing where it is now (`shaped_victims_from`).
pub(crate) fn shaped_victims(state: &GameState, attacker: Entity, target: Entity) -> Vec<Entity> {
    ranged::position(state, attacker)
        .map(|from| shaped_victims_from(state, attacker, from, target))
        .unwrap_or_default()
}

/// Who the wielded weapon's shape strikes besides `target` when `attacker`
/// strikes it from `from` (a technique's preview reads where its dash ends):
/// enemies of `attacker` on the tiles its `Strikes` covers, in `SpawnSeq`
/// order. Nothing unless the target is adjacent to `from`.
pub(crate) fn shaped_victims_from(
    state: &GameState,
    attacker: Entity,
    from: (i32, i32),
    target: Entity,
) -> Vec<Entity> {
    let world = &state.world;
    let Some(at) = ranged::position(state, target) else {
        return Vec::new();
    };
    let (dx, dy) = (at.0 - from.0, at.1 - from.1);
    if dx.abs().max(dy.abs()) != 1 {
        return Vec::new();
    }
    let Some(shape) = wielded_shape(state, attacker) else {
        return Vec::new();
    };
    let tiles = match shape {
        // Knocks back instead of striking a second creature.
        Strikes::Back(_) => return Vec::new(),
        Strikes::Through => vec![(at.0 + dx, at.1 + dy)],
        // The tiles beside the target (not diagonal to it) that the attacker
        // also touches: two, a sweep across the front.
        Strikes::Arc => [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .map(|(x, y)| (at.0 + x, at.1 + y))
            .filter(|&tile| tile != from && ranged::distance(tile, from) == 1)
            .collect(),
    };
    // A wall or a shut door stops the blow.
    let tiles: Vec<(i32, i32)> = tiles
        .into_iter()
        .filter(|&(x, y)| Tile::is_open(state.map.get(x, y)))
        .collect();
    spell::caught(world, attacker, Hits::Enemies, &tiles)
        .into_iter()
        .filter(|&victim| victim != target)
        .collect()
}

/// The player is marked `Dead` and kept, so the frontend can still show
/// them; everything else is despawned with its attachments.
pub(crate) fn die(state: &mut GameState, entity: Entity) {
    if !state.world.contains(entity) {
        return;
    }
    if entity == state.player {
        let (killer, amount, ..) = state
            .last_hurt
            .clone()
            .unwrap_or_else(|| ("something unseen".to_string(), 0, false, false));
        let place = match crate::dive::place_view(state) {
            crate::dive::PlaceView::Camp { .. } => "camp".to_string(),
            crate::dive::PlaceView::Floor { dungeon, floor, .. } => {
                crate::grammar::capitalize(&format!("{dungeon}, floor {floor}"))
            }
        };
        let floor = match crate::dive::place_view(state) {
            crate::dive::PlaceView::Camp { .. } => None,
            crate::dive::PlaceView::Floor { dungeon, floor, .. } => Some((dungeon, floor)),
        };
        let just_woken = !state.resting
            && state.last_rest.is_some_and(|ended| {
                state.now.turn().saturating_sub(ended) <= crate::rest::JUST_WOKEN
            });
        state.death = Some(crate::view::DeathView {
            killer,
            amount,
            outnumbered: crate::combat::outnumbered(state, entity),
            rest_left: matches!(state.place, crate::dive::Place::Floor { .. })
                .then(|| crate::rest::budget(state))
                .flatten(),
            place,
            floor,
            resting: state.resting,
            just_woken,
            facts: crate::telling::Facts::default(),
        });
        let facts = crate::telling::facts::of_death(state);
        if let Some(death) = state.death.as_mut() {
            death.facts = facts;
        }
    }
    let dying = Subject::of(&state.world, entity);
    state.log.push(dying.sentence("die", ""));
    fx::died(state, entity);
    let summons: Vec<Entity> = state
        .world
        .query::<(Entity, &Summoned)>()
        .iter()
        .filter(|&(_, summoned)| summoned.owner == entity)
        .map(|(summon, _)| summon)
        .collect();
    for summon in summons {
        state
            .commands
            .push_back(Command::from(crate::verbs::Dismiss(summon)));
    }
    if entity == state.player {
        state.game_over = true;
        let _ = state.world.insert_one(entity, Dead);
        return;
    }
    crate::craft::leave_yields(state, entity);
    despawn_with_holdings(state, entity);
}

/// `Command::UseUp` applier.
pub(crate) fn use_up(state: &mut GameState, holder: Entity, item: Entity) {
    if !holding::carried(&state.world, holder).contains(&item) {
        return;
    }
    let used = Subject::of(&state.world, item);
    state.log.push(used.sentence("crumble", "to dust"));
    holding::unstow(&mut state.world, holder, item);
    despawn_with_holdings(state, item);
}

/// `Command::Dismiss` applier.
pub(crate) fn dismiss(state: &mut GameState, entity: Entity) {
    if !state.world.contains(entity) {
        return;
    }
    let leaving = Subject::of(&state.world, entity);
    state.log.push(leaving.sentence("fade", "away"));
    despawn_with_holdings(state, entity);
}

pub(crate) fn despawn_with_holdings(state: &mut GameState, entity: Entity) {
    let mut doomed = vec![entity];
    while let Some(next) = doomed.pop() {
        doomed.extend(holding::attached(&state.world, next));
        doomed.extend(holding::carried(&state.world, next));
        let _ = state.world.despawn(next);
    }
}

#[cfg(test)]
pub(crate) mod tests;
