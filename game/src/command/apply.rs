use hecs::Entity;

use crate::action::{
    Action, Any, Attempt, Cause, Commit, Done, Exit, MAX_REACTIONS, On, Verb, Why,
};
use crate::ammo;
use crate::entity::{Appearance, Dead, Energy, SpawnSeq};
use crate::event::{Ctx, Out, Side, settle};
use crate::fov;
use crate::state::GameState;
use crate::time;

use super::movement::find_items;
use super::{Command, MAX_COMMANDS_PER_STEP};

/// Applies `commands`, then what was `set_off`, until both are empty, or
/// drops the rest at `MAX_COMMANDS_PER_STEP`. A Commit's answers are drained
/// here too, nested, on queues of their own (`bracket`).
pub(super) fn drain(state: &mut GameState) {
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
            // The tail of the cause chain names the loop that ran away; the
            // verbs are engine words, so it is no player-facing reason.
            let chain = state.turn.recent_chain(12);
            let chain = match chain.is_empty() {
                true => String::new(),
                false => format!(" ({})", chain.join(" > ")),
            };
            state.log.push(format!(
                "Error: command limit ({MAX_COMMANDS_PER_STEP}) reached; dropped {dropped} queued commands{chain}."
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
    tell_near(state, action, Commit { verb, provokes });
    tell_near(
        state,
        action,
        Commit {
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
        visible: &state.memory.visible,
        los: &state.memory.los,
        lit: &state.memory.lit,
        player: state.player,
        blueprints: &state.blueprints,
        now: state.now,
        during: Some(action),
        turn: &state.turn,
        holder: Entity::DANGLING,
        rngs: &mut state.rngs,
        out: &mut out,
    };
    let mut ev = Attempt {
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
        visible: &state.memory.visible,
        los: &state.memory.los,
        lit: &state.memory.lit,
        player: state.player,
        blueprints: &state.blueprints,
        now: state.now,
        during: Some(action),
        turn: &state.turn,
        holder: Entity::DANGLING,
        rngs: &mut state.rngs,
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

/// Whether `entity` is still in the world and not out of play.
fn live(state: &GameState, entity: Entity) -> bool {
    state.world.contains(entity) && !state.world.satisfies::<&Dead>(entity)
}

impl Command {
    /// The actor a bookkeeping command works for, if it has one.
    fn bookkeeping_actor(&self) -> Option<Entity> {
        match *self {
            Command::Notice { actor, .. }
            | Command::Break(actor)
            | Command::Stand(actor)
            | Command::Rally(actor)
            | Command::Chased(actor)
            | Command::Steady(actor)
            | Command::SetRoute { actor, .. }
            | Command::FindItems(actor)
            | Command::KeepLedger(actor) => Some(actor),
            _ => None,
        }
    }
}

/// A command whose verb has not moved onto `bracket` yet, or bookkeeping.
fn apply_unbracketed(state: &mut GameState, command: Command) {
    // Bookkeeping runs outside `bracket`, which is what checks a participant
    // for `gone`; a stale actor here would hit `give`'s assert or no-op.
    if command
        .bookkeeping_actor()
        .is_some_and(|actor| !live(state, actor))
    {
        return;
    }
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
        // Slice 4 of docs/plans/sparks.md says what a spark brings.
        Command::Spark { learner, domain } => crate::spark::bring(state, learner, domain),
        Command::Notice { actor, at } => crate::ai::remember(state, actor, at),
        Command::Break(actor) => crate::ai::break_off(state, actor),
        Command::Stand(actor) => crate::ai::stand(state, actor),
        Command::Rally(actor) => crate::ai::rally(state, actor),
        Command::Chased(actor) => crate::ai::chased(state, actor),
        Command::Steady(actor) => crate::ai::steady(state, actor),
        Command::SetRoute { actor, to } => {
            state.give(actor, crate::entity::Route { to });
        }
        Command::AdvanceClock { ticks } => time::advance_clock(state, ticks),
        Command::UpdateFov => {
            fov::update(state);
            crate::lore::sight(state);
            crate::bottom::meet(state);
            crate::sleep::note(state);
            crate::hint::sight(state);
        }
        Command::FindItems(finder) => find_items(state, finder),
        Command::KeepLedger(_) => crate::telling::ledger::keep(state),
    }
}

#[cfg(test)]
mod tests;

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
        visible: &state.memory.visible,
        los: &state.memory.los,
        lit: &state.memory.lit,
        player: state.player,
        blueprints: &state.blueprints,
        now: state.now,
        during: None,
        turn: &state.turn,
        holder: Entity::DANGLING,
        rngs: &mut state.rngs,
        out: &mut out,
    };
    let flow = state.events.fire(&mut ctx, target, at, ev);
    let (pushed, reacted) = out.into_parts();
    state.commands.extend(pushed);
    state.set_off.extend(reacted);
    flow
}

/// Actors without `Energy` (not scheduled, e.g. in tests) act for free.
pub(super) fn spend_energy(state: &mut GameState, actor: Entity, cost: i64) {
    if let Ok(mut energy) = state.world.get::<&mut Energy>(actor) {
        energy.0 = energy.0.saturating_sub(cost);
    }
}
