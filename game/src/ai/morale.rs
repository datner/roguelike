use hecs::Entity;

use super::path::reach;
use super::sight::{in_view, nearest_enemy};
use super::{chebyshev, step_away};
use crate::base::resolve::{Mutate, Resolve};
use crate::command::Command;
use crate::entity::{
    Dead, Desperate, Dozing, EffectTarget, Fleeing, Health, Hostile, Morale, Position, Quarry,
    Rallies, SpawnSeq, Steadied, Summoned, Timed,
};
use crate::grammar::Subject;
use crate::side;
use crate::sleep::RALLY_RADIUS;
use crate::state::GameState;
use crate::verbs::ApplyEffect;

/// Below its morale: hurt past the point where it would rather not fight. A
/// creature that has steadied is shaken only below `again_below`.
fn shaken(state: &GameState, actor: Entity) -> bool {
    let (Some(morale), Some(health)) = (state.part::<Morale>(actor), state.part::<Health>(actor))
    else {
        return false;
    };
    let below = if state.part::<Steadied>(actor).is_some() {
        morale.again_below
    } else {
        morale.flee_below
    };
    i64::from(health.current) * 100 < i64::from(health.max) * i64::from(below)
}

/// Where `actor` runs from: the nearest enemy it perceives, else where it
/// last saw one.
pub(super) fn threat_of(state: &GameState, actor: Entity, me: Position) -> Option<Position> {
    nearest_enemy(state, actor, me)
        .map(|(_, enemy)| enemy)
        .or_else(|| {
            let quarry = state.part::<Quarry>(actor)?;
            Some(Position {
                x: quarry.at.0,
                y: quarry.at.1,
            })
        })
}

/// The kin a creature with `Rallies` runs to when it breaks: the nearest of
/// its side not in flight by walking distance within `RALLY_RADIUS`, counted
/// only if it is nearer the fleer than the threat is, so it never runs past
/// the threat to reach them. Ties go to the earlier `SpawnSeq`.
pub(super) fn rally_target(state: &GameState, actor: Entity, me: Position) -> Option<(i32, i32)> {
    if !state.part::<Rallies>(actor).is_some() {
        return None;
    }
    let gap = chebyshev(me, threat_of(state, actor, me)?);
    let reach = reach(state, actor, me);
    let side = side::side(state.reads(), actor);
    state
        .select::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .without::<&Fleeing>()
        .iter()
        .filter(|&(other, _, _)| other != actor && side::side(state.reads(), other) == side)
        .filter_map(|(_, at, seq)| {
            let walk = *reach.dist.get(at.x, at.y)?;
            (walk > 0 && walk <= RALLY_RADIUS && chebyshev(me, *at) < gap)
                .then_some(((walk, *seq), (at.x, at.y)))
        })
        .min_by_key(|&(key, _)| key)
        .map(|(_, at)| at)
}

/// Whether `actor` flees on its turn: in flight, or about to break, and not
/// about to steady. What `decide` and `intent` read, so a forecast ahead of
/// `morale`'s command agrees with the turn that follows it.
pub(super) fn fleeing(state: &GameState, actor: Entity) -> bool {
    match morale(state, actor) {
        Some(Command::Break(_)) => !cornered(state, actor),
        Some(Command::Steady(_) | Command::Stand(_) | Command::Rally(_)) => false,
        _ => state.part::<Fleeing>(actor).is_some(),
    }
}

/// Whether an enemy `actor` perceives stands at its elbow and no step gets it
/// farther away: it cannot run.
fn cornered(state: &GameState, actor: Entity) -> bool {
    let Some(me) = state.part::<Position>(actor).map(|p| *p) else {
        return false;
    };
    nearest_enemy(state, actor, me)
        .is_some_and(|(_, at)| chebyshev(me, at) == 1 && step_away(state, actor, me, at).is_none())
}

/// What `actor`'s nerve does before it decides: a shaken creature that
/// perceives an enemy, or has a quarry, breaks (`Break`); a fleer that
/// perceives an enemy is still chased (`Chased`), and one unchased for its
/// `Morale.calm` steadies (`Steady`). Timestamps against `state.now`, never
/// a countdown (ADR 0006). `None` when nothing changes.
pub(crate) fn morale(state: &GameState, actor: Entity) -> Option<Command> {
    if !state.part::<Hostile>(actor).is_some() && !state.part::<Summoned>(actor).is_some()
        || state.part::<Dozing>(actor).is_some()
    {
        return None;
    }
    let calm = state.part::<Morale>(actor).map(|morale| morale.calm)?;
    let me = state.part::<Position>(actor).map(|p| *p)?;
    let enemy = nearest_enemy(state, actor, me);
    let perceived = enemy.is_some();
    match state.part::<Fleeing>(actor).map(|fleeing| *fleeing) {
        // No step gets farther from the enemy at its elbow: it turns on it.
        Some(_) if cornered(state, actor) => Some(Command::Stand(actor)),
        // It has reached the kin it ran for.
        Some(Fleeing {
            toward: Some(to), ..
        }) if chebyshev(me, Position { x: to.0, y: to.1 }) <= 2 => Some(Command::Rally(actor)),
        Some(fleeing) if perceived => {
            (fleeing.chased != state.now).then_some(Command::Chased(actor))
        }
        Some(fleeing) => {
            (state.now >= fleeing.chased.after(calm)).then_some(Command::Steady(actor))
        }
        None => (shaken(state, actor) && (perceived || state.part::<Quarry>(actor).is_some()))
            .then_some(Command::Break(actor)),
    }
}

/// `Command::Break` applier: `actor` runs.
pub(crate) fn break_off(r: &mut Resolve<'_>, actor: Entity) {
    let me = r.state().part::<Position>(actor).map(|p| *p);
    let toward = me.and_then(|me| rally_target(r.state(), actor, me));
    let chased = r.state().now;
    r.give(actor, Fleeing { chased, toward });
    if in_view(&r.state().sight(), actor) {
        let line = Subject::of(r.state().reads(), actor).sentence("run", "");
        r.beside().log.push(line);
    }
}

/// `Command::Stand` applier: `actor` has nowhere left to run and turns on the
/// enemy at its elbow. Its flight ends; it has steadied, and fights desperately
/// for a while (`LastStand`, once, however often it stands).
pub(crate) fn stand(r: &mut Resolve<'_>, actor: Entity) {
    if r.take::<Fleeing>(actor).is_none() {
        return;
    }
    r.give(actor, Steadied);
    let now = r.state().now;
    let standing = r
        .state()
        .select::<(&EffectTarget, &Timed)>()
        .with::<&Desperate>()
        .iter()
        .any(|(target, timed)| target.0 == actor && timed.is_active(now));
    let blueprint = (!standing)
        .then(|| r.state().blueprints.id("LastStand"))
        .flatten();
    if let Some(blueprint) = blueprint {
        r.push(
            ApplyEffect {
                target: actor,
                blueprint,
                giver: None,
            }
            .into(),
        );
    }
    let me = r.state().part::<Position>(actor).map(|p| *p);
    let foe = me.and_then(|me| nearest_enemy(r.state(), actor, me));
    if let Some((foe, _)) = foe
        && in_view(&r.state().sight(), actor)
    {
        let whom = Subject::of(r.state().reads(), foe);
        let line =
            Subject::of(r.state().reads(), actor).sentence("turn", &format!("on {}", whom.noun()));
        r.beside().log.push(line);
    }
}

/// `Command::Rally` applier: `actor` has reached the kin it ran for. It
/// raises the alarm (dozers within `ALARM_RADIUS` wake), hands its quarry to
/// every awake ally within that radius that has none, and steadies.
pub(crate) fn rally(r: &mut Resolve<'_>, actor: Entity) {
    if r.take::<Fleeing>(actor).is_none() {
        return;
    }
    r.give(actor, Steadied);
    let Some(me) = r.state().part::<Position>(actor).map(|p| *p) else {
        return;
    };
    let quarry = nearest_enemy(r.state(), actor, me)
        .map(|(_, enemy)| (enemy.x, enemy.y))
        .or_else(|| r.state().part::<Quarry>(actor).map(|q| q.at));
    crate::sleep::alarm(r, actor);
    let Some(at) = quarry else {
        return;
    };

    let side = side::side(r.state().reads(), actor);
    let mut allies: Vec<(SpawnSeq, Entity)> = r
        .state()
        .select::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .without::<&Fleeing>()
        .without::<&Quarry>()
        .iter()
        .filter(|&(other, pos, _)| {
            other != actor
                && chebyshev(me, *pos) <= crate::sleep::ALARM_RADIUS
                && side::side(r.state().reads(), other) == side
        })
        .map(|(other, _, seq)| (*seq, other))
        .collect();
    allies.sort_unstable();
    for (_, ally) in allies {
        r.push(Command::Notice {
            actor: ally,
            at: Some(at),
        });
    }
}

/// `Command::Chased` applier: `actor` saw an enemy just now.
pub(crate) fn chased(r: &mut Resolve<'_>, actor: Entity) {
    let now = r.state().now;
    if let Some(fleeing) = r.parts::<&mut Fleeing>(actor) {
        fleeing.chased = now;
    }
}

/// `Command::Steady` applier: `actor` has calmed and goes back to its quarry.
pub(crate) fn steady(r: &mut Resolve<'_>, actor: Entity) {
    if r.take::<Fleeing>(actor).is_none() {
        return;
    }
    r.give(actor, Steadied);
    if in_view(&r.state().sight(), actor) {
        let line = Subject::of(r.state().reads(), actor).sentence("steady", "");
        r.beside().log.push(line);
    }
}
