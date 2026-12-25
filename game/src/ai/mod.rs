//! Non-player decisions. AI only chooses a `Command`; the scheduler queues
//! it like any other action, so moving and bump-attacking reuse `Move`.

mod glimpse;
mod intent;
mod morale;
mod path;
mod sight;

use crate::base::action::Rules;
use crate::base::resolve::{Mutate, Resolve};
pub use intent::{Intent, IntentKind, Sighted, intents};
pub(crate) use intent::{intent, sighted};

pub(crate) use morale::{break_off, chased, morale, rally, stand, steady};
use morale::{fleeing, rally_target, threat_of};
use path::reach;
pub(crate) use path::{opens_a_door, opens_doors, passable, path_step, step_toward};
#[cfg(test)]
pub(crate) use sight::can_see_player;
use sight::nearest_enemy;
pub(crate) use sight::{in_view, perceives};

use hecs::Entity;

use crate::command::Command;
use crate::command::{Move, Wait};
use crate::entity::{
    Dead, Desperate, Dozing, Fleeing, Health, Holds, Home, Hostile, Position, Quarry, Reaction,
    Rider, Roams, Route, Spell, SpellAi, Summoned, TechniqueAi, Telegraph, Unwatched,
};
use crate::holding;
use crate::input::Dir;
use crate::map::Tile;
use crate::prio;
use crate::ranged;
use crate::side;
use crate::spell;
use crate::state::GameState;
use crate::technique;

#[cfg(test)]
use crate::entity::{Morale, Rallies, Steadied};
#[cfg(test)]
use crate::grammar::Subject;
#[cfg(test)]
use crate::map::Grid;

/// How far a summon with nothing to fight lets its owner get ahead.
const FOLLOW_DISTANCE: i32 = 2;

/// Why a step is taken: what `intent` reports and `decide` ignores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gait {
    /// Hurt past its morale.
    Flee,
    /// Hurt past its morale and running for kin.
    Rally,
    /// A skirmisher with a foe at its elbow.
    Back,
    /// A shooter stepping to where a boulder covers it.
    Cover,
    /// Toward an enemy it perceives.
    Close,
    /// Toward where it last saw an enemy.
    Search,
    /// Back to its `Home`, a foe being beyond its ground.
    Home,
    /// Along its route.
    Round,
    /// A summon keeping near its owner.
    Follow,
    /// Toward a light it glimpses, to look.
    Look,
    /// Away from a light it glimpses.
    Shun,
}

/// What `actor` would do now, before it becomes a `Command`. `decide` turns
/// it into one and `intent` into a view, so the two read one list of
/// branches and cannot drift apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plan {
    /// Neither hostile nor a summon, or nowhere to act from.
    Inert,
    Asleep,
    /// Holding still until a telegraphed blow lands.
    Winding(Entity),
    Step(Gait, Dir),
    /// A step into a closed door: opening it is the move, and costs more.
    Open(Dir),
    /// A bump on the adjacent enemy `foe`.
    Bump(Dir, Entity),
    Cast {
        spell: Entity,
        at: (i32, i32),
        foe: Entity,
    },
    Perform {
        technique: Entity,
        at: (i32, i32),
        foe: Entity,
    },
    /// Drawing the launcher before the `technique` that looses: a forecast, the
    /// shot is re-aimed at its next turn (docs/plans/ranged.md).
    Draw {
        technique: Entity,
        at: (i32, i32),
        foe: Entity,
    },
    /// No enemy perceived, none remembered, no route.
    Unaware,
    /// An `Unwatched` creature in the player's view: it holds still.
    Watched,
    Wait,
}

/// A hostile or a summon goes for the nearest enemy it perceives (ties by
/// `SpawnSeq`): with `SpellAi` it casts at it if a spell fits (`spell_at`),
/// else it attacks when adjacent and otherwise steps closer. A summon
/// with no enemy in view keeps near its owner. Anything else waits.
pub(crate) fn decide(state: &GameState, actor: Entity) -> Command {
    match plan(state, actor) {
        Plan::Step(_, dir) | Plan::Open(dir) | Plan::Bump(dir, _) => {
            Command::from(Move { actor, dir })
        }
        Plan::Cast { spell, at, .. } => crate::spell::Cast { actor, spell, at }.into(),
        Plan::Perform { technique, at, .. } => crate::technique::Perform {
            actor,
            technique,
            at,
        }
        .into(),
        Plan::Draw { .. } => Command::from(crate::verbs::Draw(actor)),
        Plan::Inert
        | Plan::Asleep
        | Plan::Winding(_)
        | Plan::Unaware
        | Plan::Watched
        | Plan::Wait => Command::from(Wait { actor }),
    }
}

/// The one list of branches behind `decide` and `intent`. A step into a closed
/// door is told apart as an opening, so the forecast says so.
fn plan(state: &GameState, actor: Entity) -> Plan {
    let plan = match branches(state, actor) {
        Plan::Step(gait, dir) if gait != Gait::Follow && opens_a_door(state, actor, dir) => {
            Plan::Open(dir)
        }
        plan => plan,
    };
    hold_ground(state, actor, plan)
}

/// A creature that is not in flight and not `Skittish` does not take a step or
/// a shot that gives a foe its free blow (ADR 0038, `opportunity::opportunists`,
/// the same answer the warning reads): it bumps the first opportunist, or waits
/// when none is beside it. A fleer and a `Skittish` creature go anyway.
fn hold_ground(state: &GameState, actor: Entity, plan: Plan) -> Plan {
    let Some(me) = state.part::<Position>(actor).map(|p| *p) else {
        return plan;
    };
    use crate::action::Action;
    let (action, provoked) = match plan {
        Plan::Step(Gait::Flee | Gait::Rally, _) => return plan,
        Plan::Step(_, dir) => {
            let (dx, dy) = dir.delta();
            let to = (me.x + dx, me.y + dy);
            if !crate::command::walks_to(state, actor, to) {
                return plan;
            }
            let step = crate::command::Move { actor, dir };
            (
                Action::of_verb::<_, crate::assembly::movement::MoveRules>(state, &step),
                crate::opportunity::Provoked::Step { to },
            )
        }
        Plan::Cast { spell, at, .. } => {
            let cast = crate::spell::Cast { actor, spell, at };
            if crate::spell::CastRules::provokes(
                &cast,
                state,
                &crate::spell::CastRules::ask(&cast, state),
            )
            .is_none()
            {
                return plan;
            }
            (
                Action::of_verb::<_, crate::spell::CastRules>(state, &cast),
                crate::opportunity::Provoked::Shot,
            )
        }
        Plan::Perform { technique, at, .. } => {
            let perform = technique::Perform {
                actor,
                technique,
                at,
            };
            if crate::technique::PerformRules::provokes(&perform, state, &()).is_none() {
                return plan;
            }
            (
                Action::of_verb::<_, crate::technique::PerformRules>(state, &perform),
                crate::opportunity::Provoked::Shot,
            )
        }
        _ => return plan,
    };
    if state.part::<crate::entity::Skittish>(actor).is_some() || fleeing(state, actor) {
        return plan;
    }
    let foes = crate::opportunity::opportunists(
        &state.sight(),
        &state.blueprints,
        state.now,
        &action,
        provoked,
    );
    let Some(&foe) = foes.first() else {
        return plan;
    };
    let Some(at) = state.part::<Position>(foe).map(|p| *p) else {
        return Plan::Wait;
    };
    if chebyshev(me, at) != 1 {
        return Plan::Wait;
    }
    let toward = ((at.x - me.x).signum(), (at.y - me.y).signum());
    Dir::ALL
        .into_iter()
        .find(|dir| dir.delta() == toward)
        .map_or(Plan::Wait, |dir| Plan::Bump(dir, foe))
}

fn branches(state: &GameState, actor: Entity) -> Plan {
    let owner = state.part::<Summoned>(actor).map(|summoned| summoned.owner);
    if !state.part::<Hostile>(actor).is_some() && owner.is_none() {
        return Plan::Inert;
    }
    if state.part::<Dozing>(actor).is_some() {
        return Plan::Asleep;
    }
    let Some(me) = state.part::<Position>(actor).map(|p| *p) else {
        return Plan::Inert;
    };
    // Winding up: it holds still until the blow lands.
    if let Some(telegraph) = technique::winding_up(state.reads(), actor) {
        return Plan::Winding(telegraph);
    }
    // The mourner's rule, ahead of perception: unseen, a creature perceives
    // nothing (ADR 0007), so its sense of the player is its own.
    if let Some(unwatched) = state.part::<Unwatched>(actor).map(|u| *u) {
        return unwatched_plan(state, actor, me, unwatched);
    }

    // In flight: it steps away from the nearest enemy it perceives, else from
    // where it last saw one, whatever it perceives this turn; the flight is
    // remembered, not re-decided from sight. Cornered, it fights on.
    if fleeing(state, actor) {
        let threat = threat_of(state, actor, me);
        // Running for kin: toward them, unless that step ends beside an enemy.
        let toward = state
            .part::<Fleeing>(actor)
            .and_then(|fleeing| fleeing.toward)
            .or_else(|| {
                matches!(morale(state, actor), Some(Command::Break(_)))
                    .then(|| rally_target(state, actor, me))
                    .flatten()
            });
        if let Some(to) = toward
            && let Some(dir) = path_step(state, actor, me, to)
        {
            let (dx, dy) = dir.delta();
            let next = Position {
                x: me.x + dx,
                y: me.y + dy,
            };
            let beside = nearest_enemy(state, actor, me)
                .is_some_and(|(_, enemy)| chebyshev(next, enemy) <= 1);
            if !beside {
                return Plan::Step(Gait::Rally, dir);
            }
        }
        if let Some(threat) = threat
            && let Some(away) = step_away(state, actor, me, threat)
        {
            return Plan::Step(Gait::Flee, away);
        }
        // Nowhere farther to go and nothing at its elbow: it holds still.
        if threat.is_some() {
            return Plan::Wait;
        }
    }

    if let Some((foe, enemy)) = foe_in_reach(state, actor, me) {
        // A skirmisher with a foe at its elbow backs off while it can.
        if state.part::<crate::entity::Skirmish>(actor).is_some()
            && chebyshev(me, enemy) == 1
            && let Some(away) = step_away(state, actor, me, enemy)
        {
            return Plan::Step(Gait::Back, away);
        }
        let at = (enemy.x, enemy.y);
        if state.part::<crate::entity::TakesCover>(actor).is_some()
            && !crate::ranged::in_cover(state, at, (me.x, me.y))
            && let Some(dir) = cover_step(state, actor, me, enemy)
        {
            return Plan::Step(Gait::Cover, dir);
        }
        if state.part::<SpellAi>(actor).is_some()
            && let Some(spell) = spell_at(state, actor, foe, enemy)
        {
            return Plan::Cast { spell, at, foe };
        }
        if state.part::<TechniqueAi>(actor).is_some()
            && let Some(technique) = technique_at(state, actor, foe, enemy)
        {
            // An archer draws before it looses, unless its draw already holds.
            if state.part::<crate::entity::Draws>(actor).is_some()
                && !crate::ranged::drawn(state, actor)
                && technique::ready(state, actor, technique).is_ok_and(|ready| ready.loose)
            {
                return Plan::Draw { technique, at, foe };
            }
            return Plan::Perform { technique, at, foe };
        }
        if chebyshev(me, enemy) == 1 {
            let toward = ((enemy.x - me.x).signum(), (enemy.y - me.y).signum());
            return match Dir::ALL.into_iter().find(|dir| dir.delta() == toward) {
                Some(dir) => Plan::Bump(dir, foe),
                None => Plan::Wait,
            };
        }
        return step_toward(state, actor, me, enemy)
            .map_or(Plan::Wait, |dir| Plan::Step(Gait::Close, dir));
    }
    let quarry = state
        .part::<Quarry>(actor)
        .map(|q| q.at)
        .filter(|&at| in_ground(state, actor, at));
    if let Some(quarry) = quarry {
        let at = Position {
            x: quarry.0,
            y: quarry.1,
        };
        if let Some(dir) = step_toward(state, actor, me, at) {
            return Plan::Step(Gait::Search, dir);
        }
    }
    // A light it sees but cannot make out: it goes to look, or keeps from it.
    // No alarm, no shout, no wake: it keeps no quarry.
    if let Some((react, light)) = glimpse::glimpsed(state, actor, me) {
        match react {
            Reaction::Approach if glimpse::goes(state, actor) => {
                if let Some(dir) = step_toward(state, actor, me, light) {
                    return Plan::Step(Gait::Look, dir);
                }
            }
            Reaction::Avoid => {
                if let Some(dir) = step_away(state, actor, me, light) {
                    return Plan::Step(Gait::Shun, dir);
                }
            }
            _ => {}
        }
    }
    // A holder with nothing in reach goes back to its ground, and stays.
    if let Some(home) = state.part::<Home>(actor).map(|h| *h)
        && state.part::<Holds>(actor).is_some()
    {
        let home = Position {
            x: home.x,
            y: home.y,
        };
        if home != me {
            return path_step(state, actor, me, (home.x, home.y))
                .map_or(Plan::Wait, |dir| Plan::Step(Gait::Home, dir));
        }
        return Plan::Wait;
    }
    let route = state.part::<Route>(actor).map(|route| route.to);
    if let Some(to) = route
        && let Some(dir) = path_step(state, actor, me, to)
    {
        return Plan::Step(Gait::Round, dir);
    }
    let leader = owner.and_then(|owner| state.part::<Position>(owner).map(|p| *p));
    match leader {
        Some(leader) if chebyshev(me, leader) > FOLLOW_DISTANCE => {
            step_toward(state, actor, me, leader)
                .map_or(Plan::Wait, |dir| Plan::Step(Gait::Follow, dir))
        }
        _ if quarry.is_none() && route.is_none() => Plan::Unaware,
        _ => Plan::Wait,
    }
}

/// An `Unwatched` creature: still while its tile is in the player's view;
/// unseen, it bumps the player beside it, else takes the first step of a
/// shortest way to them if they are within `range` path steps (a closed door
/// on it is opened by `plan`), else waits. The way is read whole, not by
/// `step_toward`'s straight step, so a wall between does not trap it in a
/// nook it would step into and back out of.
fn unwatched_plan(state: &GameState, actor: Entity, me: Position, unwatched: Unwatched) -> Plan {
    let sight = state.sight();
    if in_view(&sight, actor) {
        return Plan::Watched;
    }
    let Some(player) = state.part::<Position>(state.player()).map(|p| *p) else {
        return Plan::Wait;
    };
    if state
        .entity(state.player())
        .is_some_and(|e| e.has::<Dead>())
    {
        return Plan::Wait;
    }
    if chebyshev(me, player) == 1 {
        let toward = ((player.x - me.x).signum(), (player.y - me.y).signum());
        return Dir::ALL
            .into_iter()
            .find(|dir| dir.delta() == toward)
            .map_or(Plan::Wait, |dir| Plan::Bump(dir, state.player()));
    }
    let way = reach(state, actor, me);
    let steps = way.dist.get(player.x, player.y).copied().unwrap_or(-1);
    if steps < 0 || steps > unwatched.range {
        return Plan::Wait;
    }
    way.first_step(player.x, player.y)
        .filter(|dir| {
            let (dx, dy) = dir.delta();
            passable(
                state,
                actor,
                Position {
                    x: me.x + dx,
                    y: me.y + dy,
                },
            )
        })
        .map_or(Plan::Wait, |dir| Plan::Step(Gait::Close, dir))
}

/// What `actor` remembers before deciding: where it sees its nearest enemy
/// now, or nothing once it stands where it last saw one (or can get no
/// closer) with none in sight. `None` when the memory is already right.
pub(crate) fn notice(state: &GameState, actor: Entity) -> Option<Command> {
    if !state.part::<Hostile>(actor).is_some() && !state.part::<Summoned>(actor).is_some()
        || state.part::<Dozing>(actor).is_some()
    {
        return None;
    }
    let me = state.part::<Position>(actor).map(|p| *p)?;
    let known = state.part::<Quarry>(actor).map(|q| q.at);
    let at = match foe_in_reach(state, actor, me) {
        Some((_, enemy)) => Some((enemy.x, enemy.y)),
        // A fleer keeps what it runs from, in sight or not.
        None if state.part::<Fleeing>(actor).is_some() => known,
        None => known.filter(|&(x, y)| {
            let goal = Position { x, y };
            in_ground(state, actor, (x, y))
                && goal != me
                && step_toward(state, actor, me, goal).is_some()
        }),
    };
    (at != known).then_some(Command::Notice { actor, at })
}

/// Whether `at` is on `actor`'s ground: always, unless it `Holds` a `Home`,
/// when it is within `radius` of it (king moves).
fn in_ground(state: &GameState, actor: Entity, at: (i32, i32)) -> bool {
    match (state.part::<Holds>(actor), state.part::<Home>(actor)) {
        (Some(holds), Some(home)) => {
            (at.0 - home.x).abs().max((at.1 - home.y).abs()) <= holds.radius
        }
        _ => true,
    }
}

/// The nearest enemy `actor` perceives that is on its ground: a holder treats
/// one beyond its `radius` as absent.
fn foe_in_reach(state: &GameState, actor: Entity, me: Position) -> Option<(Entity, Position)> {
    nearest_enemy(state, actor, me).filter(|(_, enemy)| in_ground(state, actor, (enemy.x, enemy.y)))
}

/// A roamer with no quarry and no enemy in sight that has arrived, or has no
/// way on, sets off for the farthest open ground it can reach.
pub(crate) fn route(state: &GameState, actor: Entity) -> Option<Command> {
    if !state.part::<Roams>(actor).is_some()
        || state.part::<Quarry>(actor).is_some()
        || state.part::<Dozing>(actor).is_some()
    {
        return None;
    }
    let me = state.part::<Position>(actor).map(|p| *p)?;
    if nearest_enemy(state, actor, me).is_some() {
        return None;
    }
    // On its way unless it has arrived; a way blocked for now (a creature in
    // a corridor) is waited out, not re-planned.
    let going = state
        .part::<Route>(actor)
        .is_some_and(|route| route.to != (me.x, me.y));
    if going {
        return None;
    }
    let to = reach(state, actor, me).order.last().copied()?;
    Some(Command::SetRoute { actor, to })
}

/// `Command::Notice` applier.
pub(crate) fn remember(r: &mut Resolve<'_>, actor: Entity, at: Option<(i32, i32)>) {
    match at {
        Some(at) => {
            let first = r.state().part::<Quarry>(actor).is_none();
            r.give(actor, Quarry { at });
            if first {
                crate::sleep::alarm(r, actor);
            }
        }
        None => {
            r.forget::<Quarry>(actor);
        }
    }
}

/// Whether `actor` is a threat to whoever stands at `to`: anything but a
/// creature fleeing from further off. Auto-runs stop for threats only, so a
/// goblin backing off at the edge of sight never blocks exploring; walking
/// up to one (explore paths through it) makes it a threat again.
pub(crate) fn threatens(state: &GameState, actor: Entity, to: Position) -> bool {
    !fleeing(state, actor)
        || state
            .part::<Position>(actor)
            .is_some_and(|at| chebyshev(*at, to) <= 1)
}

/// The passable step that ends farthest from `threat` (ties to the earlier
/// entry in `Dir::ALL`); `None` if no step gets farther: cornered.
fn step_away(state: &GameState, actor: Entity, from: Position, threat: Position) -> Option<Dir> {
    let current = chebyshev(from, threat);
    Dir::ALL
        .into_iter()
        .enumerate()
        .filter_map(|(order, dir)| {
            let (dx, dy) = dir.delta();
            let next = Position {
                x: from.x + dx,
                y: from.y + dy,
            };
            passable(state, actor, next).then(|| {
                let (ex, ey) = (threat.x - next.x, threat.y - next.y);
                (
                    (
                        chebyshev(next, threat),
                        ex * ex + ey * ey,
                        std::cmp::Reverse(order),
                    ),
                    dir,
                )
            })
        })
        .max_by_key(|&(key, _)| key)
        .filter(|&((distance, _, _), _)| distance > current)
        .map(|(_, dir)| dir)
}

/// The first step (in `Dir::ALL` order) to ground where a boulder covers
/// `actor` from `enemy`, no enemy stands beside it, and a shot it holds still
/// reaches `enemy`. Why the shot check: cover it cannot shoot from is a hiding
/// place, and hiding is the `hostiles` plan's.
fn cover_step(state: &GameState, actor: Entity, me: Position, enemy: Position) -> Option<Dir> {
    let shots: Vec<technique::Ready> = technique::known(state.reads(), actor)
        .into_iter()
        .filter_map(|known| technique::ready(state, actor, known).ok())
        .filter(|ready| ready.loose)
        .collect();
    if shots.is_empty() {
        return None;
    }
    let foes: Vec<Position> = state
        .select::<(Entity, &Position)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, _)| other != actor && side::enemies(state.reads(), actor, other))
        .map(|(_, pos)| *pos)
        .collect();
    Dir::ALL.into_iter().find(|dir| {
        let (dx, dy) = dir.delta();
        let next = Position {
            x: me.x + dx,
            y: me.y + dy,
        };
        passable(state, actor, next)
            && crate::ranged::in_cover(state, (enemy.x, enemy.y), (next.x, next.y))
            && foes.iter().all(|&foe| chebyshev(next, foe) > 1)
            && shots.iter().any(|ready| {
                technique::loosed(state, actor, ready, (next.x, next.y), (enemy.x, enemy.y)).is_ok()
            })
    })
}

/// The first spell `actor` knows, in the order learned, that it could cast
/// at `enemy` now and that would hit it while sparing `actor`'s own side,
/// or a summoning with room to call: the same checks and footprint the
/// cast uses, placement on a clone of the spell stream.
fn spell_at(state: &GameState, actor: Entity, enemy: Entity, at: Position) -> Option<Entity> {
    let target = (at.x, at.y);
    holding::attached(state.reads(), actor)
        .into_iter()
        .filter(|&spell| state.part::<Spell>(spell).is_some())
        .find(|&spell| {
            let Ok(ready) = spell::ready_cast(state, actor, spell) else {
                return false;
            };
            if spell::check_target(state, actor, &ready, target).is_err() {
                return false;
            }
            let mut rng = state.rngs.spell.clone();
            let Some(footprint) = spell::footprint(state, actor, &ready, target, &mut rng) else {
                return false;
            };
            let hits = footprint.caught.contains(&enemy)
                && footprint
                    .caught
                    .iter()
                    .all(|&caught| side::enemies(state.reads(), actor, caught));
            hits || (ready.summon.is_some() && !footprint.placed.is_empty())
        })
}

/// The technique `actor` knows that is worth more than a bump and the most
/// worth, ties in the order learned (`worth`), among those it could perform
/// at `enemy` now and that would strike it and none of `actor`'s own side:
/// the same checks and footprint the performance uses. None: `plan` bumps.
fn technique_at(state: &GameState, actor: Entity, enemy: Entity, at: Position) -> Option<Entity> {
    let target = (at.x, at.y);
    let open = crate::effect::is_open(state.reads(), enemy, state.now);
    let mut best: Option<(i32, Entity)> = None;
    for known in technique::known(state.reads(), actor) {
        let Ok(ready) = technique::ready(state, actor, known) else {
            continue;
        };
        let fits = technique::footprint(state, actor, &ready, target).is_ok_and(|footprint| {
            footprint.targets.contains(&enemy)
                && footprint
                    .targets
                    .iter()
                    .all(|&struck| side::enemies(state.reads(), actor, struck))
        });
        if !fits {
            continue;
        }
        let worth = worth(state, actor, enemy, &ready, open);
        if worth > 0 && best.is_none_or(|(most, _)| worth > most) {
            best = Some((worth, known));
        }
    }
    best.map(|(_, technique)| technique)
}

/// What performing a technique at `foe` is worth against a bump (0): a
/// spender into an opening goes first (2), a technique with no `Shove` rider
/// is as it was (1), and one with a shove is worth where the foe would land.
fn worth(
    state: &GameState,
    actor: Entity,
    foe: Entity,
    ready: &technique::Ready,
    open: bool,
) -> i32 {
    if open && ready.mods.spends > 0 {
        return 2;
    }
    let shove = ready.riders.iter().find_map(|rider| match rider {
        Rider::Shove { tiles } => Some(*tiles),
        Rider::Effect(_) => None,
    });
    match shove {
        None => 1,
        Some(tiles) => shove_worth(state, actor, foe, tiles),
    }
}

pub(crate) fn register(registry: &mut crate::event::EventRegistry) {
    // A cornered fleer's blows land more often. Named by its effect, "desperate".
    registry.on::<crate::action::Consider<crate::strike::Strike>, Desperate>(
        prio::DESPERATE,
        crate::event::Side::Actor,
        |_, desperate, mut ev| {
            ev.ask.hit_bp = ev.ask.hit_bp.saturating_add(desperate.hit_bp);
            std::ops::ControlFlow::Continue(ev)
        },
    );
    // A fleer's step may stumble: the Do rolls the chance this gives it.
    registry.on::<crate::action::Consider<crate::command::Move>, crate::entity::Stumbles>(
        prio::STUMBLES,
        crate::event::Side::Actor,
        |ctx, stumbles, mut ev| {
            let fleeing = ctx.during.is_some_and(|action| {
                ctx.reads
                    .part::<crate::entity::Fleeing>(action.actor)
                    .is_some()
            });
            if fleeing {
                ev.ask.stumble_bp = Some(stumbles.chance_bp);
            }
            std::ops::ControlFlow::Continue(ev)
        },
    );
}

/// Whether `foe` can strike from beyond reach 1 now: it could fire what it
/// wields, or cast a spell it holds. A shove opens range for it, and a
/// shove never opens range for nothing (the `ranged` plan reuses this).
pub(crate) fn ranged_foe(state: &GameState, foe: Entity) -> bool {
    crate::ranged::ready_fire(state, foe).is_ok()
        || holding::attached(state.reads(), foe)
            .into_iter()
            .filter(|&spell| state.part::<Spell>(spell).is_some())
            .any(|spell| spell::ready_cast(state, foe, spell).is_ok())
}

/// The living creatures on `actor`'s side, `actor` aside, with where they stand.
fn fellows(state: &GameState, actor: Entity) -> Vec<(Entity, Position)> {
    state
        .select::<(Entity, &Position)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, _)| other != actor && !side::enemies(state.reads(), actor, other))
        .map(|(other, at)| (other, *at))
        .collect()
}

/// Open ground around `at`.
fn open_around(state: &GameState, at: (i32, i32)) -> usize {
    Dir::ALL
        .into_iter()
        .filter(|dir| {
            let (dx, dy) = dir.delta();
            Tile::is_open(state.board.terrain.get(at.0 + dx, at.1 + dy))
        })
        .count()
}

/// Higher wins, the bump is 0: a drop 3; onto a tile its side's telegraph
/// will strike 2; stopped with its side beside the landing 1; a hold broken
/// in view of its side 1 (not against a ranged foe); else -1, since across
/// open floor a shove only opens range.
fn shove_worth(state: &GameState, actor: Entity, foe: Entity, tiles: i32) -> i32 {
    let Some(landing) = technique::shove_landing(state, actor, foe, tiles) else {
        return -1;
    };
    if matches!(landing.ends, technique::Ends::Drop(_)) {
        return 3;
    }
    let side = fellows(state, actor);
    let struck = side.iter().map(|&(who, _)| who).chain([actor]).any(|who| {
        technique::winding_up(state.reads(), who)
            .and_then(|telegraph| state.part::<Telegraph>(telegraph))
            .is_some_and(|telegraph| telegraph.tiles.contains(&landing.at))
    });
    if struck {
        return 2;
    }
    let beside = |who: Position| {
        chebyshev(
            who,
            Position {
                x: landing.at.0,
                y: landing.at.1,
            },
        ) <= 1
    };
    let stands_by = ranged::position(state, actor)
        .is_some_and(|me| beside(Position { x: me.0, y: me.1 }))
        || side.iter().any(|&(_, at)| beside(at));
    if landing.ends == technique::Ends::Stopped && stands_by {
        return 1;
    }
    let shooter = ranged_foe(state, foe);
    let Some(start) = ranged::position(state, foe) else {
        return -1;
    };
    if !shooter
        && open_around(state, start) <= 2
        && open_around(state, landing.at) > 2
        && side.iter().any(|&(ally, at)| {
            perceives(
                &state.sight(),
                ally,
                at,
                foe,
                Position {
                    x: start.0,
                    y: start.1,
                },
            )
        })
    {
        return 1;
    }
    -1
}

fn chebyshev(a: Position, b: Position) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

#[cfg(test)]
mod tests;
