//! The bracket (ADR 0037) and the drain. The match from `Command` to its verb's rules is the
//! assembly's and arrives as a `Routing` (game-split, Cutting the giant).

use hecs::Entity;

use super::{Command, MAX_COMMANDS_PER_STEP};
use crate::base::action::{Action, Cause, Exit, On, Rules, Verb, Why};
use crate::base::components::{Appearance, Dead};
use crate::base::resolve::Resolve;
use crate::base::state::{GameState, Reads};
use crate::base::time;
use crate::base::turn::{Any, Attempt, Commit, Done, MAX_REACTIONS};
use crate::event::{Ctx, Out, Side, settle};

/// What the assembly gives the drain: plain functions, no trait.
#[derive(Clone, Copy)]
pub struct Routing {
    pub route: fn(&mut GameState, Command),
    pub gathered: fn(&mut GameState, Entity),
    /// The bundles a spawned thing's parts' owners build, added to its
    /// builder; returns the tick the last one ends at.
    pub starts: fn(
        &mut hecs::EntityBuilder,
        &crate::base::skill_book::SkillBook,
        crate::base::time::Tick,
    ) -> Option<crate::base::time::Tick>,
    /// What runs once the entity has an id (a timer to schedule).
    pub started: fn(&mut GameState, Entity),
    /// The odds of the moment for a spark, as the assembly reads them.
    pub odds: fn(&GameState, Entity) -> u32,
    /// What the core calls out to (style, phase, discovery, hint), so it names none.
    pub hooks: Hooks,
}

/// The skills of followed styles a use follows, as `Hooks::following` and `Action::of` take it.
pub type Following = for<'a> fn(
    Reads<'a>,
    &crate::base::skill_book::SkillBook,
    Entity,
    &[crate::base::skill::SkillId],
) -> Vec<crate::base::skill::SkillId>;

/// The calls the base makes into the systems above it, one plain `fn` each with the called
/// function's signature. They run at the same point the direct calls did.
#[derive(Clone, Copy)]
pub struct Hooks {
    /// The skills of followed styles a use of `used` skills follows.
    pub following: Following,
    /// The percent more XP a style's own skill gains in the dive's phase.
    pub thriving: fn(&GameState, Entity, crate::base::skill::SkillId) -> u32,
    /// Each followed style's inventions the learner has reached.
    pub invent: fn(&mut Resolve<'_>, Entity),
    /// A moment of inspiration: the discoveries newly met.
    pub inspire: fn(&mut Resolve<'_>, Entity),
    /// The attunement a use with stakes trains now.
    pub attuning: fn(&GameState) -> Option<crate::base::skill::SkillId>,
    /// The followed styles the grip in hand does not meet now.
    pub unmet: fn(&GameState, Entity) -> Vec<Entity>,
    /// Tells the player, once, when a change of grip left a followed style unmet
    /// that `before` (from `unmet`) had met.
    pub style_unmet: fn(&mut Resolve<'_>, Entity, &[Entity]),
    /// A wind-up's end: the telegraphed technique lands, inside the `ExpireEffect` that ended it.
    /// Interim: `area-sweep` replaces it.
    pub land: fn(
        &mut Resolve<'_>,
        Entity,
        &crate::base::entity::Telegraph,
        Option<crate::base::action::Cause>,
    ),
    /// A rune's end: its blast goes off where it lay. Interim: `area-sweep` replaces it.
    pub detonate: fn(&mut Resolve<'_>, Entity, (i32, i32), crate::base::entity::Blast),
}

impl Default for Routing {
    /// The inert table, for a state deserialized before its assembly sets the
    /// real one (`save::read` overwrites it at once).
    fn default() -> Self {
        Self {
            route: |_, _| {},
            gathered: |_, _| {},
            starts: |_, _, _| None,
            started: |_, _| {},
            odds: |_, _| 0,
            hooks: Hooks {
                following: |_, _, _, _| Vec::new(),
                thriving: |_, _, _| 0,
                invent: |_, _| {},
                inspire: |_, _| {},
                attuning: |_| None,
                unmet: |_, _| Vec::new(),
                style_unmet: |_, _, _| {},
                land: |_, _, _, _| {},
                detonate: |_, _, _, _| {},
            },
        }
    }
}

/// Runs a bookkeeping command (no verb, no bracket), skipping a stale actor, on the `Resolve`
/// built for it: the only other place one is made.
pub fn bookkeeping(state: &mut GameState, command: Command, apply: fn(&mut Resolve<'_>, Command)) {
    if command
        .bookkeeping_actor()
        .is_some_and(|actor| !live(state, actor))
    {
        return;
    }
    apply(&mut Resolve::new(state), command);
}

impl Command {
    /// The actor a bookkeeping command works for, if it has one.
    pub fn bookkeeping_actor(&self) -> Option<Entity> {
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

/// Drains the command queue. This is the only code that mutates the world.
pub fn apply_commands(state: &mut GameState, routing: Routing) {
    drain(state, routing);
    finish(state);
}

/// Runs one scheduler timer and its consequences without firing the next
/// due timer: `step` reports each timer separately.
pub fn apply_timer(state: &mut GameState, routing: Routing, timer: time::Timer) {
    state.commands.push_back(timer.command());
    drain_commands(state, routing);
    finish(state);
}

/// Runs one scheduler command without consuming newly due timers.
pub fn apply_step_command(state: &mut GameState, routing: Routing, command: Command) {
    state.commands.push_back(command);
    drain_commands(state, routing);
    finish(state);
}

fn finish(state: &mut GameState) {
    // Every command that could name a corpse has run: reap, in queue order.
    for entity in std::mem::take(&mut state.reaping)
        .into_iter()
        .take(crate::MAX_ITERATIONS)
    {
        crate::holding::drop_with_holdings(state, entity);
    }
    // Both queues are empty: the turn's actions have all resolved.
    state.turn.clear();
    state.log.end_turn();
    // Drift is caught where it starts: every test that plays a turn runs this.
    #[cfg(debug_assertions)]
    if let Err(drift) = state.stands.agrees(state.reads()) {
        panic!("{drift}");
    }
}

/// Applies due timers between commands, then `commands` and what was
/// `set_off`, until all are empty, or drops the rest at
/// `MAX_COMMANDS_PER_STEP`. A Commit's answers are drained here too, nested,
/// on queues of their own (`bracket`).
pub fn drain(state: &mut GameState, routing: Routing) {
    drain_impl(state, routing, true);
}

/// Drains only commands and reactions, for one reported scheduler step.
pub fn drain_commands(state: &mut GameState, routing: Routing) {
    drain_impl(state, routing, false);
}

fn drain_impl(state: &mut GameState, routing: Routing, due_timers: bool) {
    let mut applied = 0;
    // What an action set off waits until the action has resolved whole.
    while let Some(command) = due_timers
        .then(|| state.timers.pop_due(state.now))
        .flatten()
        .map(time::Timer::command)
        .or_else(|| state.commands.pop_front())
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
        // The clock and the reaping list are the kernel's own fields (ADR 0006, 0048):
        // the drain moves them here, never through a `Resolve`.
        match command {
            Command::AdvanceClock { ticks } => time::advance_clock(state, ticks),
            Command::Reap(entity) => state.reaping.push(entity),
            other => (routing.route)(state, other),
        }
    }
}

/// Runs `verb` as one action (ADR 0037, 0038): mint it into `state.turn`; if
/// a participant is dead or gone it ends `Interrupted`, if it is too many
/// reactions deep `Refused` (`exhausted`); otherwise Consider, Commit,
/// Attempt and Do (`resolve`). Then tell its `Done<V>` and `Done<Any>`,
/// whatever the exit. What the Do pushes is queued before what the Done's
/// handlers push.
pub fn bracket<V: Verb, R: Rules<V>>(
    state: &mut GameState,
    verb: V,
    cause: Option<Cause>,
    routing: Routing,
) {
    let id = state
        .turn
        .mint(Action::of_rules::<V, R>(state, &verb), cause);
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
        resolve::<V, R>(state, &action, verb, routing)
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

/// `bracket_with` for a Do that already holds the mutation capability. The
/// kernel crosses into whole-state resolution here; appliers never do.
pub fn bracket_with_resolve<V: Verb, R: Rules<V>>(
    r: &mut Resolve<'_>,
    verb: V,
    cause: Option<Cause>,
) {
    let routing = r.state.routing;
    bracket::<V, R>(&mut *r.state, verb, cause, routing);
}

/// What the log needs to know of `action` (docs/plans/log-colour.md).
fn log_stamp(state: &GameState, action: &Action) -> crate::base::state::Stamp {
    let glyph = |entity: Entity| {
        state
            .part::<Appearance>(entity)
            .map(|look| (look.glyph, look.fg))
    };
    let root = state.turn.root(action.id);
    let root_actor = state
        .turn
        .action(root)
        .map_or(action.actor, |root| root.actor);
    // An effect's own action (a bleed's damage, its expiry) is a lasting one.
    let lasting = state
        .world
        .satisfies::<&crate::base::entity::EffectTarget>(action.actor);
    let ancestors = state.turn.ancestors(action.id);
    let root_verb = state
        .turn
        .action(root)
        .map_or(action.verb, |root| root.verb);
    let missile = std::iter::once(action.id)
        .chain(ancestors.iter().copied())
        .filter_map(|link| state.turn.action(link))
        .any(|link| matches!(link.verb.0, "Fire" | "Throw"));
    crate::base::state::Stamp {
        root_verb,
        missile,
        id: action.id,
        ancestors,
        verb: action.verb,
        to_player: action.on == On::Creature(state.player),
        root_glyph: glyph(root_actor),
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
fn resolve<V: Verb, R: Rules<V>>(
    state: &mut GameState,
    action: &Action,
    verb: V,
    routing: Routing,
) -> Exit<V::Result> {
    let id = action.id;
    let asked = crate::base::turn::consider::<V, R>(state, action, verb);
    if let Some(why) = asked.refused {
        return Exit::Refused(why);
    }
    // Commit. Only the turn's own actor pays: a step taken on someone else's
    // turn costs nothing, as a riposte does.
    let root = state
        .turn
        .action(state.turn.root(id))
        .map(|root| root.actor);
    if let Some(cost) = R::cost(&verb, state)
        && root == Some(action.actor)
    {
        charge(state, action.actor, cost, routing);
    }
    let provokes = R::provokes(&verb, state, &asked.ask);
    let answered = commit(state, action, verb, provokes, routing);
    // Attempt: the last chance, against the world the Commit left.
    if gone(state, &verb) {
        return Exit::Interrupted;
    }
    let asked = if answered {
        let again = crate::base::turn::consider::<V, R>(state, action, verb);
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
    let result = R::act(verb, &mut Resolve::new(state), action, asked);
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
    provokes: Option<crate::base::provoked::Provoked>,
    routing: Routing,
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
    drain_commands(state, routing);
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
    provokes: Option<crate::base::provoked::Provoked>,
) -> Option<Why> {
    attempt_as(state, action, verb, provokes).or_else(|| attempt_as(state, action, Any, provokes))
}

/// `attempt` for one event type: `Attempt<V>` or `Attempt<Any>`.
fn attempt_as<V: crate::base::turn::Reports>(
    state: &mut GameState,
    action: &Action,
    verb: V,
    provokes: Option<crate::base::provoked::Provoked>,
) -> Option<Why> {
    let mut out = Out::of(Some(action.id));
    let mut ctx = Ctx {
        reads: Reads::of(&state.world),
        map: &state.board.terrain,
        visible: &state.board.memory.visible,
        los: &state.board.memory.los,
        lit: &state.board.memory.lit,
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
    for (target, at) in crate::base::turn::sides(Reads::of(&state.world), action) {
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
    let heard = crate::base::turn::sides(state.reads(), action);
    tell_to(state, action, &heard, ev);
}

/// `tell`, and then at each bystander `Side::Near` that holds a part
/// answering `E` there (gathered only if some handler of `E` hears it).
fn tell_near<E: Clone + 'static>(state: &mut GameState, action: &Action, ev: E) {
    let mut heard = crate::base::turn::sides(state.reads(), action);
    if state.events.heard_at::<E>(Side::Near) {
        let near = crate::base::turn::near(state.reads(), action, &|entity| {
            state.events.hears::<E>(state.reads(), entity, Side::Near)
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
    let mut left = Some(ev);
    in_ctx(state, action, &mut |events, ctx| {
        for &(target, at) in heard {
            let Some(ev) = left.take() else { return };
            left = events.fire(ctx, target, at, ev).continue_value();
        }
    });
}

/// Runs `tell` over the world as `action` finds it, then queues what it asked for. Apart from
/// `tell_to` so it compiles once, not once per event type.
fn in_ctx(
    state: &mut GameState,
    action: &Action,
    tell: &mut dyn FnMut(&crate::base::event::EventRegistry, &mut Ctx<'_>),
) {
    let mut out = Out::of(Some(action.id));
    let mut ctx = Ctx {
        reads: Reads::of(&state.world),
        map: &state.board.terrain,
        visible: &state.board.memory.visible,
        los: &state.board.memory.los,
        lit: &state.board.memory.lit,
        player: state.player,
        blueprints: &state.blueprints,
        now: state.now,
        during: Some(action),
        turn: &state.turn,
        holder: Entity::DANGLING,
        rngs: &mut state.rngs,
        out: &mut out,
    };
    tell(&state.events, &mut ctx);
    let (pushed, reacted) = out.into_parts();
    state.commands.extend(pushed);
    state.set_off.extend(reacted);
}

/// Spends `cost` of `actor`'s energy, and lets it gather what it does as it
/// acts (`ammo::gather`).
fn charge(state: &mut GameState, actor: Entity, cost: i64, routing: Routing) {
    time::spend_energy(state, actor, cost);
    (routing.gathered)(state, actor);
}

/// Fires `ev` at `target` on side `at`, outside any bracket, and queues what
/// the handlers push (`react` to `set_off`): for tests that tell a part one
/// Done by hand. Every action is bracketed, so play never fires outside one.
#[cfg(any(test, feature = "testing"))]
pub fn dispatch<E: 'static>(
    state: &mut GameState,
    target: Entity,
    at: Side,
    ev: E,
) -> std::ops::ControlFlow<E, E> {
    let mut out = Out::default();
    let mut ctx = Ctx {
        reads: Reads::of(&state.world),
        map: &state.board.terrain,
        visible: &state.board.memory.visible,
        los: &state.board.memory.los,
        lit: &state.board.memory.lit,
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

/// Whether `entity` is still in the world and not out of play.
pub fn live(state: &GameState, entity: Entity) -> bool {
    state.world.contains(entity) && !state.world.satisfies::<&Dead>(entity)
}
