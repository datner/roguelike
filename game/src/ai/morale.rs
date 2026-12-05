use hecs::Entity;

use super::path::reach;
use super::sight::{can_see_player, nearest_enemy};
use super::{chebyshev, step_away};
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
    let world = &state.world;
    let (Ok(morale), Ok(health)) = (world.get::<&Morale>(actor), world.get::<&Health>(actor))
    else {
        return false;
    };
    let below = if world.satisfies::<&Steadied>(actor) {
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
            let quarry = state.world.get::<&Quarry>(actor).ok()?;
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
    let world = &state.world;
    if !world.satisfies::<&Rallies>(actor) {
        return None;
    }
    let gap = chebyshev(me, threat_of(state, actor, me)?);
    let reach = reach(state, actor, me);
    let side = side::side(world, actor);
    world
        .query::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .without::<&Fleeing>()
        .iter()
        .filter(|&(other, _, _)| other != actor && side::side(world, other) == side)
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
        _ => state.world.satisfies::<&Fleeing>(actor),
    }
}

/// Whether an enemy `actor` perceives stands at its elbow and no step gets it
/// farther away: it cannot run.
fn cornered(state: &GameState, actor: Entity) -> bool {
    let Some(me) = state.world.get::<&Position>(actor).ok().map(|p| *p) else {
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
    let world = &state.world;
    if !world.satisfies::<&Hostile>(actor) && !world.satisfies::<&Summoned>(actor)
        || world.satisfies::<&Dozing>(actor)
    {
        return None;
    }
    let calm = world.get::<&Morale>(actor).ok().map(|morale| morale.calm)?;
    let me = world.get::<&Position>(actor).ok().map(|p| *p)?;
    let enemy = nearest_enemy(state, actor, me);
    let perceived = enemy.is_some();
    match world.get::<&Fleeing>(actor).ok().map(|fleeing| *fleeing) {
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
        None => (shaken(state, actor) && (perceived || world.satisfies::<&Quarry>(actor)))
            .then_some(Command::Break(actor)),
    }
}

/// `Command::Break` applier: `actor` runs.
pub(crate) fn break_off(state: &mut GameState, actor: Entity) {
    let toward = state
        .world
        .get::<&Position>(actor)
        .ok()
        .map(|p| *p)
        .and_then(|me| rally_target(state, actor, me));
    let _ = state.world.insert_one(
        actor,
        Fleeing {
            chased: state.now,
            toward,
        },
    );
    if can_see_player(&state.sight(), actor) {
        let line = Subject::of(&state.world, actor).sentence("run", "");
        state.log.push(line);
    }
}

/// `Command::Stand` applier: `actor` has nowhere left to run and turns on the
/// enemy at its elbow. Its flight ends; it has steadied, and fights desperately
/// for a while (`LastStand`, once, however often it stands).
pub(crate) fn stand(state: &mut GameState, actor: Entity) {
    if state.world.remove_one::<Fleeing>(actor).is_err() {
        return;
    }
    let _ = state.world.insert_one(actor, Steadied);
    let now = state.now;
    let standing = state
        .world
        .query::<(&EffectTarget, &Timed)>()
        .with::<&Desperate>()
        .iter()
        .any(|(target, timed)| target.0 == actor && timed.is_active(now));
    if !standing && let Some(blueprint) = state.blueprints.id("LastStand") {
        state.commands.push_back(
            ApplyEffect {
                target: actor,
                blueprint,
                giver: None,
            }
            .into(),
        );
    }
    let me = state.world.get::<&Position>(actor).ok().map(|p| *p);
    let foe = me.and_then(|me| nearest_enemy(state, actor, me));
    if let Some((foe, _)) = foe
        && can_see_player(&state.sight(), actor)
    {
        let whom = Subject::of(&state.world, foe);
        let line =
            Subject::of(&state.world, actor).sentence("turn", &format!("on {}", whom.noun()));
        state.log.push(line);
    }
}

/// `Command::Rally` applier: `actor` has reached the kin it ran for. It
/// raises the alarm (dozers within `ALARM_RADIUS` wake), hands its quarry to
/// every awake ally within that radius that has none, and steadies.
pub(crate) fn rally(state: &mut GameState, actor: Entity) {
    if state.world.remove_one::<Fleeing>(actor).is_err() {
        return;
    }
    let _ = state.world.insert_one(actor, Steadied);
    let Some(me) = state.world.get::<&Position>(actor).ok().map(|p| *p) else {
        return;
    };
    let quarry = nearest_enemy(state, actor, me)
        .map(|(_, enemy)| (enemy.x, enemy.y))
        .or_else(|| state.world.get::<&Quarry>(actor).ok().map(|q| q.at));
    crate::sleep::alarm(state, actor);
    let Some(at) = quarry else {
        return;
    };
    let world = &state.world;
    let side = side::side(world, actor);
    let mut allies: Vec<(SpawnSeq, Entity)> = world
        .query::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .without::<&Fleeing>()
        .without::<&Quarry>()
        .iter()
        .filter(|&(other, pos, _)| {
            other != actor
                && chebyshev(me, *pos) <= crate::sleep::ALARM_RADIUS
                && side::side(world, other) == side
        })
        .map(|(other, _, seq)| (*seq, other))
        .collect();
    allies.sort_unstable();
    for (_, ally) in allies {
        state.commands.push_back(Command::Notice {
            actor: ally,
            at: Some(at),
        });
    }
}

/// `Command::Chased` applier: `actor` saw an enemy just now.
pub(crate) fn chased(state: &mut GameState, actor: Entity) {
    let now = state.now;
    if let Ok(mut fleeing) = state.world.get::<&mut Fleeing>(actor) {
        fleeing.chased = now;
    }
}

/// `Command::Steady` applier: `actor` has calmed and goes back to its quarry.
pub(crate) fn steady(state: &mut GameState, actor: Entity) {
    if state.world.remove_one::<Fleeing>(actor).is_err() {
        return;
    }
    let _ = state.world.insert_one(actor, Steadied);
    if can_see_player(&state.sight(), actor) {
        let line = Subject::of(&state.world, actor).sentence("steady", "");
        state.log.push(line);
    }
}
