//! Non-player decisions. AI only chooses a `Command`; the scheduler queues
//! it like any other action, so moving and bump-attacking reuse `Move`.

use hecs::Entity;

use crate::command::Command;
use crate::command::{Move, Wait};
use crate::entity::{
    BlocksMovement, Dead, Desperate, Dozing, EffectTarget, Fleeing, Health, Hostile, Morale,
    Position, Quarry, Rallies, Rider, Roams, Route, SpawnSeq, Spell, SpellAi, Steadied, Summoned,
    TechniqueAi, Telegraph, Timed,
};
use crate::fov;
use crate::grammar::Subject;
use crate::holding;
use crate::input::Dir;
use crate::map::Grid;
use crate::map::Tile;
use crate::prio;
use crate::ranged::{self, line};
use crate::side;
use crate::sleep::RALLY_RADIUS;
use crate::spell;
use crate::state::GameState;
use crate::technique;
use crate::verbs::ApplyEffect;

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
    /// Along its route.
    Round,
    /// A summon keeping near its owner.
    Follow,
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
        Plan::Inert | Plan::Asleep | Plan::Winding(_) | Plan::Unaware | Plan::Wait => {
            Command::from(Wait { actor })
        }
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
    use crate::action::Verb;
    let world = &state.world;
    let Ok(me) = world.get::<&Position>(actor).map(|p| *p) else {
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
                Action::of_verb(state, &step),
                crate::opportunity::Provoked::Step { to },
            )
        }
        Plan::Cast { spell, at, .. } => {
            let cast = crate::spell::Cast { actor, spell, at };
            if cast.provokes(state, &cast.ask(state)).is_none() {
                return plan;
            }
            (
                Action::of_verb(state, &cast),
                crate::opportunity::Provoked::Shot,
            )
        }
        Plan::Perform { technique, at, .. } => {
            let perform = technique::Perform {
                actor,
                technique,
                at,
            };
            if perform.provokes(state, &()).is_none() {
                return plan;
            }
            (
                Action::of_verb(state, &perform),
                crate::opportunity::Provoked::Shot,
            )
        }
        _ => return plan,
    };
    if world.satisfies::<&crate::entity::Skittish>(actor) || fleeing(state, actor) {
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
    let Ok(at) = world.get::<&Position>(foe).map(|p| *p) else {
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
    let world = &state.world;
    let owner = world
        .get::<&Summoned>(actor)
        .ok()
        .map(|summoned| summoned.owner);
    if !world.satisfies::<&Hostile>(actor) && owner.is_none() {
        return Plan::Inert;
    }
    if world.satisfies::<&Dozing>(actor) {
        return Plan::Asleep;
    }
    let Ok(me) = world.get::<&Position>(actor).map(|p| *p) else {
        return Plan::Inert;
    };
    // Winding up: it holds still until the blow lands.
    if let Some(telegraph) = technique::winding_up(world, actor) {
        return Plan::Winding(telegraph);
    }

    // In flight: it steps away from the nearest enemy it perceives, else from
    // where it last saw one, whatever it perceives this turn; the flight is
    // remembered, not re-decided from sight. Cornered, it fights on.
    if fleeing(state, actor) {
        let threat = threat_of(state, actor, me);
        // Running for kin: toward them, unless that step ends beside an enemy.
        let toward = world
            .get::<&Fleeing>(actor)
            .ok()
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

    if let Some((foe, enemy)) = nearest_enemy(state, actor, me) {
        // A skirmisher with a foe at its elbow backs off while it can.
        if world.satisfies::<&crate::entity::Skirmish>(actor)
            && chebyshev(me, enemy) == 1
            && let Some(away) = step_away(state, actor, me, enemy)
        {
            return Plan::Step(Gait::Back, away);
        }
        let at = (enemy.x, enemy.y);
        if world.satisfies::<&crate::entity::TakesCover>(actor)
            && !crate::ranged::in_cover(state, at, (me.x, me.y))
            && let Some(dir) = cover_step(state, actor, me, enemy)
        {
            return Plan::Step(Gait::Cover, dir);
        }
        if world.satisfies::<&SpellAi>(actor)
            && let Some(spell) = spell_at(state, actor, foe, enemy)
        {
            return Plan::Cast { spell, at, foe };
        }
        if world.satisfies::<&TechniqueAi>(actor)
            && let Some(technique) = technique_at(state, actor, foe, enemy)
        {
            // An archer draws before it looses, unless its draw already holds.
            if world.satisfies::<&crate::entity::Draws>(actor)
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
    let quarry = world.get::<&Quarry>(actor).map(|q| q.at).ok();
    if let Some(quarry) = quarry {
        let at = Position {
            x: quarry.0,
            y: quarry.1,
        };
        if let Some(dir) = step_toward(state, actor, me, at) {
            return Plan::Step(Gait::Search, dir);
        }
    }
    let route = world.get::<&Route>(actor).map(|route| route.to).ok();
    if let Some(to) = route
        && let Some(dir) = path_step(state, actor, me, to)
    {
        return Plan::Step(Gait::Round, dir);
    }
    let leader = owner.and_then(|owner| world.get::<&Position>(owner).ok().map(|p| *p));
    match leader {
        Some(leader) if chebyshev(me, leader) > FOLLOW_DISTANCE => {
            step_toward(state, actor, me, leader)
                .map_or(Plan::Wait, |dir| Plan::Step(Gait::Follow, dir))
        }
        _ if quarry.is_none() && route.is_none() => Plan::Unaware,
        _ => Plan::Wait,
    }
}

/// What a hostile would do next, as the facts a frontend words. A forecast
/// (ADR 0030): `decide`'s answer read early, never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntentKind {
    Asleep,
    /// No enemy perceived, none remembered, no route.
    Unaware,
    /// Walking its route.
    OnRound,
    /// Heading for where it last saw an enemy.
    Searching,
    Closing,
    /// Backing off because it is shaken.
    Fleeing,
    /// Running for its kin to rouse them.
    Rallying,
    /// Backing off to keep its range.
    BackingOff,
    /// Stepping to where a boulder covers it from its enemy.
    TakingCover,
    /// Stepping into a closed door: it opens it, which costs more than a step.
    OpensDoor,
    /// A bump on an adjacent enemy.
    Strikes,
    /// Performing a technique; `Intent::name` is its name.
    Technique,
    /// Casting a spell; `Intent::name` is its name.
    Spell,
    /// Drawing its launcher before it looses: the shot would fly `tiles` now,
    /// and is aimed again when it looses.
    Drawing,
    /// Holding still for a telegraphed technique (`name`).
    WindingUp,
    Waiting,
}

/// A hostile's forecast action. `target` is the enemy a strike, technique or
/// spell is aimed at ("you" for the player), `name` the technique's or
/// spell's, `tiles` the ground a shot, spell or technique would strike
/// (empty for a bump or a move).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intent {
    pub kind: IntentKind,
    pub target: Option<Subject>,
    pub name: Option<String>,
    /// For a technique, the phrase the log performs it with, conjugated for
    /// the hostile: "shoves", "lunges at" (its `Verb`).
    pub verb: Option<String>,
    pub tiles: Vec<(i32, i32)>,
    /// A step that leaves a foe's reach: it gives that foe a free blow
    /// (docs/plans/opportunity.md).
    pub provokes: bool,
}

/// A hostile in the player's view with its forecast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sighted {
    pub who: Subject,
    pub at: (i32, i32),
    pub intent: Intent,
}

/// What hostile `actor` would do if it acted now, with the world as it
/// stands: `decide`'s plan read early. `None` for anything not hostile
/// (summons and allies show none). Reads only; the spell stream is cloned for
/// placement as `spell_at` does.
pub(crate) fn intent(state: &GameState, actor: Entity) -> Option<Intent> {
    let world = &state.world;
    if !world.satisfies::<&Hostile>(actor) {
        return None;
    }
    let plain = |kind| Intent {
        kind,
        target: None,
        name: None,
        verb: None,
        tiles: Vec::new(),
        provokes: false,
    };
    Some(match plan(state, actor) {
        Plan::Inert => return None,
        Plan::Asleep => plain(IntentKind::Asleep),
        Plan::Open(_) => plain(IntentKind::OpensDoor),
        Plan::Unaware => plain(IntentKind::Unaware),
        Plan::Wait | Plan::Step(Gait::Follow, _) => plain(IntentKind::Waiting),
        Plan::Step(gait, dir) => Intent {
            provokes: world.get::<&Position>(actor).is_ok_and(|at| {
                let (dx, dy) = dir.delta();
                crate::command::walks_to(state, actor, (at.x + dx, at.y + dy))
                    && crate::opportunity::step_provokes(state, actor, dir)
            }),
            ..plain(match gait {
                Gait::Flee => IntentKind::Fleeing,
                Gait::Rally => IntentKind::Rallying,
                Gait::Back => IntentKind::BackingOff,
                Gait::Cover => IntentKind::TakingCover,
                Gait::Close => IntentKind::Closing,
                Gait::Search => IntentKind::Searching,
                Gait::Round => IntentKind::OnRound,
                Gait::Follow => IntentKind::Waiting,
            })
        },
        Plan::Winding(telegraph) => Intent {
            name: world
                .get::<&crate::entity::Telegraph>(telegraph)
                .ok()
                .map(|telegraph| technique::name(world, telegraph.technique)),
            ..plain(IntentKind::WindingUp)
        },
        Plan::Bump(_, foe) => Intent {
            target: Some(Subject::of(world, foe)),
            ..plain(IntentKind::Strikes)
        },
        Plan::Cast { spell, at, foe } => Intent {
            target: Some(Subject::of(world, foe)),
            name: Some(spell::name(world, spell)),
            tiles: spell_tiles(state, actor, spell, at),
            ..plain(IntentKind::Spell)
        },
        Plan::Perform { technique, at, foe } => Intent {
            target: Some(Subject::of(world, foe)),
            name: Some(technique::name(world, technique)),
            verb: technique_verb(world, actor, technique),
            tiles: technique_tiles(state, actor, technique, at),
            ..plain(IntentKind::Technique)
        },
        Plan::Draw { technique, at, foe } => Intent {
            target: Some(Subject::of(world, foe)),
            tiles: technique_tiles(state, actor, technique, at),
            ..plain(IntentKind::Drawing)
        },
    })
}

/// The ground `technique` performed at `at` would mark: a shot's line.
fn technique_tiles(
    state: &GameState,
    actor: Entity,
    technique: Entity,
    at: (i32, i32),
) -> Vec<(i32, i32)> {
    technique::ready(state, actor, technique)
        .ok()
        .and_then(|ready| {
            let footprint = technique::footprint(state, actor, &ready, at).ok()?;
            Some(technique::marked(state, actor, &ready, &footprint, at))
        })
        .unwrap_or_default()
}

/// How the log words `technique` performed by `actor`: its `Verb` conjugated.
fn technique_verb(world: &hecs::World, actor: Entity, technique: Entity) -> Option<String> {
    let verb = world.get::<&crate::entity::Verb>(technique).ok()?;
    let word = Subject::of(world, actor).verb(&verb.word);
    Some(if verb.at { format!("{word} at") } else { word })
}

/// The ground `spell` cast at `at` would cover: a bolt's flight, an area's
/// tiles, else where it lands.
fn spell_tiles(state: &GameState, actor: Entity, spell: Entity, at: (i32, i32)) -> Vec<(i32, i32)> {
    let Ok(ready) = spell::ready_cast(state, actor, spell) else {
        return Vec::new();
    };
    let mut rng = state.rngs.spell.clone();
    let Some(footprint) = spell::footprint(state, actor, &ready, at, &mut rng) else {
        return Vec::new();
    };
    let mut tiles = footprint.path;
    for tile in footprint.area {
        if !tiles.contains(&tile) {
            tiles.push(tile);
        }
    }
    if tiles.is_empty() {
        tiles.push(footprint.landing);
    }
    tiles
}

/// The intents of the hostiles the player sees (drawn as the render draws
/// them: in view, not hidden in grass), nearest first, ties by `SpawnSeq`.
/// Summons and allies show none.
pub fn intents(state: &GameState) -> Vec<Sighted> {
    sighted(state)
        .into_iter()
        .map(|(_, sighted)| sighted)
        .collect()
}

/// `intents` with the creature each belongs to.
pub(crate) fn sighted(state: &GameState) -> Vec<(Entity, Sighted)> {
    let world = &state.world;
    let Ok(player) = world.get::<&Position>(state.player).map(|p| *p) else {
        return Vec::new();
    };
    let mut seen: Vec<(i32, SpawnSeq, Entity, Position)> = world
        .query::<(Entity, &Position, &SpawnSeq)>()
        .with::<(&Hostile, &Health)>()
        .without::<&Dead>()
        .without::<&Summoned>()
        .iter()
        .filter(|&(_, pos, _)| {
            state.visible.get(pos.x, pos.y) == Some(&true)
                && !crate::fov::hidden_in_grass(state, *pos)
        })
        .map(|(entity, pos, seq)| (chebyshev(player, *pos), *seq, entity, *pos))
        .collect();
    seen.sort_by_key(|&(distance, seq, ..)| (distance, seq));
    seen.into_iter()
        .filter_map(|(_, _, entity, pos)| {
            let sighted = Sighted {
                who: Subject::of(world, entity),
                at: (pos.x, pos.y),
                intent: intent(state, entity)?,
            };
            Some((entity, sighted))
        })
        .collect()
}

/// What `actor` remembers before deciding: where it sees its nearest enemy
/// now, or nothing once it stands where it last saw one (or can get no
/// closer) with none in sight. `None` when the memory is already right.
pub(crate) fn notice(state: &GameState, actor: Entity) -> Option<Command> {
    let world = &state.world;
    if !world.satisfies::<&Hostile>(actor) && !world.satisfies::<&Summoned>(actor)
        || world.satisfies::<&Dozing>(actor)
    {
        return None;
    }
    let me = world.get::<&Position>(actor).ok().map(|p| *p)?;
    let known = world.get::<&Quarry>(actor).ok().map(|q| q.at);
    let at = match nearest_enemy(state, actor, me) {
        Some((_, enemy)) => Some((enemy.x, enemy.y)),
        // A fleer keeps what it runs from, in sight or not.
        None if world.satisfies::<&Fleeing>(actor) => known,
        None => known.filter(|&(x, y)| {
            let goal = Position { x, y };
            goal != me && step_toward(state, actor, me, goal).is_some()
        }),
    };
    (at != known).then_some(Command::Notice { actor, at })
}

/// A roamer with no quarry and no enemy in sight that has arrived, or has no
/// way on, sets off for the farthest open ground it can reach.
pub(crate) fn route(state: &GameState, actor: Entity) -> Option<Command> {
    let world = &state.world;
    if !world.satisfies::<&Roams>(actor)
        || world.satisfies::<&Quarry>(actor)
        || world.satisfies::<&Dozing>(actor)
    {
        return None;
    }
    let me = world.get::<&Position>(actor).ok().map(|p| *p)?;
    if nearest_enemy(state, actor, me).is_some() {
        return None;
    }
    // On its way unless it has arrived; a way blocked for now (a creature in
    // a corridor) is waited out, not re-planned.
    let going = world
        .get::<&Route>(actor)
        .ok()
        .is_some_and(|route| route.to != (me.x, me.y));
    if going {
        return None;
    }
    let to = reach(state, actor, me).order.last().copied()?;
    Some(Command::SetRoute { actor, to })
}

/// Open ground reachable from `from`, nearest first (ties in `Dir::ALL`
/// order), each with the first step toward it. Creatures don't block: a
/// patrol's way is the floor's, not today's crowd.
struct Reach {
    order: Vec<(i32, i32)>,
    first: Grid<Option<Dir>>,
    /// Steps to each tile, -1 where the way does not lead.
    dist: Grid<i32>,
}

fn reach(state: &GameState, actor: Entity, from: Position) -> Reach {
    let map = &state.map;
    let mut first = Grid::new(map.width, map.height, None);
    let mut seen = Grid::new(map.width, map.height, false);
    let mut dist = Grid::new(map.width, map.height, -1);
    dist.set(from.x, from.y, 0);
    seen.set(from.x, from.y, true);
    let mut order = vec![(from.x, from.y)];
    let mut next = 0;
    while let Some(&(x, y)) = order.get(next) {
        next += 1;
        let step = first.get(x, y).copied().flatten();
        for dir in Dir::ALL {
            let (dx, dy) = dir.delta();
            let to = (x + dx, y + dy);
            if seen.get(to.0, to.1) != Some(&false) || !way(state, actor, to) {
                continue;
            }
            seen.set(to.0, to.1, true);
            first.set(to.0, to.1, Some(step.unwrap_or(dir)));
            let steps = dist.get(x, y).copied().unwrap_or(0) + 1;
            dist.set(to.0, to.1, steps);
            order.push(to);
        }
    }
    Reach { order, first, dist }
}

/// A step toward `to`: straight when one gets closer (cheap, and right in
/// the open), else the first step on a shortest way, if it is free now.
pub(crate) fn path_step(
    state: &GameState,
    actor: Entity,
    from: Position,
    to: (i32, i32),
) -> Option<Dir> {
    if let Some(dir) = step_toward(state, actor, from, Position { x: to.0, y: to.1 }) {
        return Some(dir);
    }
    let dir = reach(state, actor, from)
        .first
        .get(to.0, to.1)
        .copied()
        .flatten()?;
    let (dx, dy) = dir.delta();
    passable(
        state,
        actor,
        Position {
            x: from.x + dx,
            y: from.y + dy,
        },
    )
    .then_some(dir)
}

/// `Command::Notice` applier.
pub(crate) fn remember(state: &mut GameState, actor: Entity, at: Option<(i32, i32)>) {
    match at {
        Some(at) => {
            let first = !state.world.satisfies::<&Quarry>(actor);
            let _ = state.world.insert_one(actor, Quarry { at });
            if first {
                crate::sleep::alarm(state, actor);
            }
        }
        None => {
            let _ = state.world.remove_one::<Quarry>(actor);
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
            .world
            .get::<&Position>(actor)
            .is_ok_and(|at| chebyshev(*at, to) <= 1)
}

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
fn threat_of(state: &GameState, actor: Entity, me: Position) -> Option<Position> {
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
fn rally_target(state: &GameState, actor: Entity, me: Position) -> Option<(i32, i32)> {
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
fn fleeing(state: &GameState, actor: Entity) -> bool {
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
    let world = &state.world;
    let shots: Vec<technique::Ready> = technique::known(world, actor)
        .into_iter()
        .filter_map(|known| technique::ready(state, actor, known).ok())
        .filter(|ready| ready.loose)
        .collect();
    if shots.is_empty() {
        return None;
    }
    let foes: Vec<Position> = world
        .query::<(Entity, &Position)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, _)| other != actor && side::enemies(world, actor, other))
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

/// Where the nearest living enemy `actor` perceives stands.
fn nearest_enemy(state: &GameState, actor: Entity, me: Position) -> Option<(Entity, Position)> {
    let world = &state.world;
    let candidates: Vec<(Entity, Position, SpawnSeq)> = world
        .query::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, _, _)| other != actor && side::enemies(world, actor, other))
        .map(|(other, pos, seq)| (other, *pos, *seq))
        .collect();
    candidates
        .into_iter()
        .filter(|&(other, at, _)| perceives(&state.sight(), actor, me, other, at))
        .min_by_key(|&(_, at, seq)| (chebyshev(me, at), seq))
        .map(|(other, at, _)| (other, at))
}

/// The first spell `actor` knows, in the order learned, that it could cast
/// at `enemy` now and that would hit it while sparing `actor`'s own side,
/// or a summoning with room to call: the same checks and footprint the
/// cast uses, placement on a clone of the spell stream.
fn spell_at(state: &GameState, actor: Entity, enemy: Entity, at: Position) -> Option<Entity> {
    let world = &state.world;
    let target = (at.x, at.y);
    holding::attached(world, actor)
        .into_iter()
        .filter(|&spell| world.satisfies::<&Spell>(spell))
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
                    .all(|&caught| side::enemies(world, actor, caught));
            hits || (ready.summon.is_some() && !footprint.placed.is_empty())
        })
}

/// The technique `actor` knows that is worth more than a bump and the most
/// worth, ties in the order learned (`worth`), among those it could perform
/// at `enemy` now and that would strike it and none of `actor`'s own side:
/// the same checks and footprint the performance uses. None: `plan` bumps.
fn technique_at(state: &GameState, actor: Entity, enemy: Entity, at: Position) -> Option<Entity> {
    let world = &state.world;
    let target = (at.x, at.y);
    let open = crate::effect::is_open(world, enemy, state.now);
    let mut best: Option<(i32, Entity)> = None;
    for known in technique::known(world, actor) {
        let Ok(ready) = technique::ready(state, actor, known) else {
            continue;
        };
        let fits = technique::footprint(state, actor, &ready, target).is_ok_and(|footprint| {
            footprint.targets.contains(&enemy)
                && footprint
                    .targets
                    .iter()
                    .all(|&struck| side::enemies(world, actor, struck))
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

/// Whether `foe` can strike from beyond reach 1 now: it could fire what it
/// wields, or cast a spell it holds. A shove opens range for it, and a
/// shove never opens range for nothing (the `ranged` plan reuses this).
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
            let fleeing = ctx
                .during
                .is_some_and(|action| ctx.world.satisfies::<&crate::entity::Fleeing>(action.actor));
            if fleeing {
                ev.ask.stumble_bp = Some(stumbles.chance_bp);
            }
            std::ops::ControlFlow::Continue(ev)
        },
    );
}

pub(crate) fn ranged_foe(state: &GameState, foe: Entity) -> bool {
    let world = &state.world;
    crate::ranged::ready_fire(state, foe).is_ok()
        || holding::attached(world, foe)
            .into_iter()
            .filter(|&spell| world.satisfies::<&Spell>(spell))
            .any(|spell| spell::ready_cast(state, foe, spell).is_ok())
}

/// The living creatures on `actor`'s side, `actor` aside, with where they stand.
fn fellows(state: &GameState, actor: Entity) -> Vec<(Entity, Position)> {
    let world = &state.world;
    world
        .query::<(Entity, &Position)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, _)| other != actor && !side::enemies(world, actor, other))
        .map(|(other, at)| (other, *at))
        .collect()
}

/// Open ground around `at`.
fn open_around(state: &GameState, at: (i32, i32)) -> usize {
    Dir::ALL
        .into_iter()
        .filter(|dir| {
            let (dx, dy) = dir.delta();
            Tile::is_open(state.map.get(at.0 + dx, at.1 + dy))
        })
        .count()
}

/// Higher wins, the bump is 0: a drop 3; onto a tile its side's telegraph
/// will strike 2; stopped with its side beside the landing 1; a hold broken
/// in view of its side 1 (not against a ranged foe); else -1, since across
/// open floor a shove only opens range.
fn shove_worth(state: &GameState, actor: Entity, foe: Entity, tiles: i32) -> i32 {
    let world = &state.world;
    let Some(landing) = technique::shove_landing(state, actor, foe, tiles) else {
        return -1;
    };
    if matches!(landing.ends, technique::Ends::Drop(_)) {
        return 3;
    }
    let side = fellows(state, actor);
    let struck = side.iter().map(|&(who, _)| who).chain([actor]).any(|who| {
        technique::winding_up(world, who)
            .and_then(|telegraph| world.get::<&Telegraph>(telegraph).ok())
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

/// Whether `actor`, standing at `me`, perceives `other` at `at`. The player
/// is perceived through the player's view (`can_see_player`). Anyone else
/// only when both are in the player's view, within sight radius of each
/// other, with open ground on the line between: an approximation that needs
/// no view per actor, so creatures out of the player's sight never fight
/// each other (ADR 0015).
pub(crate) fn perceives(
    sight: &crate::fov::Sight<'_>,
    actor: Entity,
    me: Position,
    other: Entity,
    at: Position,
) -> bool {
    if crate::fov::in_grass_beyond(sight.map, at, Some(me)) {
        return false;
    }
    if other == sight.player {
        return can_see_player(sight, actor);
    }
    let shown = |pos: Position| sight.visible.get(pos.x, pos.y) == Some(&true);
    let (dx, dy) = (at.x - me.x, at.y - me.y);
    shown(me)
        && shown(at)
        && dx * dx + dy * dy <= fov::RADIUS * fov::RADIUS
        && line((me.x, me.y), (at.x, at.y))
            .into_iter()
            .all(|(x, y)| Tile::is_transparent(sight.map.get(x, y)))
}

/// Whether `actor` perceives the player.
///
/// Assumption: an actor sees the player iff the actor's tile is in the
/// player's visible set (`GameState::visible`). That is only sound while
/// all three hold:
/// - FOV is symmetric (`fov` — Ford's shadowcasting), so "the player sees
///   me" equals "I see the player";
/// - lighting is uniform (no darkness makes one side unseen);
/// - every actor's sight radius equals the player's (`fov::RADIUS`). A
///   held light stretches the player's view past it; the player is then
///   lit, so being seen from as far as they see is the point, not a bug.
///
/// Break any of them and this needs the actor's own view. ADR 0007.
pub(crate) fn can_see_player(sight: &crate::fov::Sight<'_>, actor: Entity) -> bool {
    sight
        .world
        .get::<&Position>(actor)
        .is_ok_and(|pos| sight.visible.get(pos.x, pos.y) == Some(&true))
}

/// The passable direction that ends closest to `goal` (Chebyshev, then
/// squared Euclidean so it prefers lining up), ties going to the earlier
/// entry in `Dir::ALL`. `None` if no step gets closer.
pub(crate) fn step_toward(
    state: &GameState,
    actor: Entity,
    from: Position,
    goal: Position,
) -> Option<Dir> {
    let current = chebyshev(from, goal);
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
                let (ex, ey) = (goal.x - next.x, goal.y - next.y);
                ((chebyshev(next, goal), ex * ex + ey * ey, order), dir)
            })
        })
        .min_by_key(|&(key, _)| key)
        .filter(|&((distance, _, _), _)| distance < current)
        .map(|(_, dir)| dir)
}

fn chebyshev(a: Position, b: Position) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

/// Whether `actor` can have its hands on doors: its `Body` has a `Hand`.
/// Anatomy is data, so who opens doors needs no part of its own.
pub(crate) fn opens_doors(world: &hecs::World, actor: Entity) -> bool {
    world.get::<&crate::entity::Body>(actor).is_ok_and(|body| {
        body.0
            .iter()
            .any(|part| part.kind == crate::entity::PartKind::Hand)
    })
}

/// Whether a step by `actor` in `dir` opens a closed door it has hands for.
pub(crate) fn opens_a_door(state: &GameState, actor: Entity, dir: Dir) -> bool {
    let Ok(at) = state.world.get::<&Position>(actor).map(|p| *p) else {
        return false;
    };
    let (dx, dy) = dir.delta();
    state.map.get(at.x + dx, at.y + dy) == Some(&Tile::Door) && opens_doors(&state.world, actor)
}

/// Ground `actor` can walk through: open, or a closed door it can open.
fn way(state: &GameState, actor: Entity, (x, y): (i32, i32)) -> bool {
    let tile = state.map.get(x, y);
    Tile::is_open(tile) || tile == Some(&Tile::Door) && opens_doors(&state.world, actor)
}

/// Open ground with nothing blocking or fightable on it.
pub(crate) fn passable(state: &GameState, actor: Entity, at: Position) -> bool {
    if !way(state, actor, (at.x, at.y)) {
        return false;
    }
    let occupied = |pos: &Position| *pos == at;
    !state
        .world
        .query::<(&Position, &BlocksMovement)>()
        .iter()
        .any(|(pos, _)| occupied(pos))
        && !state
            .world
            .query::<(&Position, &Health)>()
            .iter()
            .any(|(pos, _)| occupied(pos))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Move, Wait};
    use crate::entity::{Dead, Melee};
    use crate::fov::{self, RADIUS};
    use crate::input::PlayerAction;
    use crate::spawn::Spawn;
    use crate::state::tests::bare_state;
    use crate::testkit::{last_log, see_everything, sure_hits, thing};
    use crate::time::{Tick, take_turn};

    /// Player at (1, 1) plus a scheduled goblin at `at`.
    fn with_goblin(at: Position) -> (GameState, Entity) {
        let mut state = bare_state();
        let goblin = state.spawn(Spawn::blueprint("Goblin").with(at)).unwrap();
        (state, goblin)
    }

    fn position(state: &GameState, entity: Entity) -> Position {
        *state.world.get::<&Position>(entity).unwrap()
    }

    fn player_health(state: &GameState) -> i32 {
        state.world.get::<&Health>(state.player).unwrap().current
    }

    fn wait(state: &mut GameState) {
        take_turn(state, PlayerAction::Wait);
    }

    #[test]
    fn a_goblin_that_loses_sight_goes_where_it_last_saw_you_then_forgets() {
        let (mut state, goblin) = with_goblin(Position { x: 6, y: 1 });
        see_everything(&mut state);
        state.run(notice(&state, goblin).unwrap());
        let quarry = state.world.get::<&Quarry>(goblin).unwrap().at;
        assert_eq!(quarry, (1, 1));
        // The player is gone from its sight: it walks to the spot.
        state.visible = crate::map::Grid::new(state.map.width, state.map.height, false);
        assert_eq!(notice(&state, goblin), None, "still worth chasing");
        assert_eq!(
            decide(&state, goblin),
            Command::from(Move {
                actor: goblin,
                dir: Dir::W
            })
        );
        *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 1, y: 1 };
        assert_eq!(
            notice(&state, goblin),
            Some(Command::Notice {
                actor: goblin,
                at: None
            })
        );
    }

    #[test]
    fn a_hurt_goblin_backs_off_unless_cornered() {
        let (mut state, goblin) = with_goblin(Position { x: 2, y: 1 });
        see_everything(&mut state);
        state
            .world
            .insert_one(
                goblin,
                Morale {
                    flee_below: 25,
                    again_below: 13,
                    calm: 1000,
                },
            )
            .unwrap();
        assert_ne!(
            decide(&state, goblin),
            Command::from(Move {
                actor: goblin,
                dir: Dir::E
            }),
            "unhurt, it fights"
        );
        state.world.get::<&mut Health>(goblin).unwrap().current = 1;
        let Command::Move(Move { dir, .. }, _) = decide(&state, goblin) else {
            panic!("it moves");
        };
        let (dx, _) = dir.delta();
        assert_eq!(dx, 1, "away from the player at (1, 1)");
        // Walls on every side but the player's: cornered, it fights.
        for (x, y) in [(3, 0), (3, 1), (3, 2), (2, 0), (2, 2), (1, 0), (1, 2)] {
            state.map.set(x, y, Tile::Wall);
        }
        assert_eq!(
            decide(&state, goblin),
            Command::from(Move {
                actor: goblin,
                dir: Dir::W
            })
        );
    }

    #[test]
    fn a_fleeing_goblin_far_off_does_not_stop_a_run_but_an_adjacent_one_does() {
        let (mut state, goblin) = with_goblin(Position { x: 5, y: 1 });
        see_everything(&mut state);
        state
            .world
            .insert_one(
                goblin,
                Morale {
                    flee_below: 25,
                    again_below: 13,
                    calm: 1000,
                },
            )
            .unwrap();
        state.world.get::<&mut Health>(goblin).unwrap().current = 1;
        let me = Position { x: 1, y: 1 };
        assert!(!threatens(&state, goblin, me));
        assert_eq!(crate::explore::visible_hostile(&state), None);
        assert!(
            threatens(&state, goblin, Position { x: 4, y: 1 }),
            "beside it"
        );
    }

    #[test]
    fn a_roamer_patrols_to_the_far_end_and_back() {
        let (mut state, scout) = with_goblin(Position { x: 5, y: 5 });
        state.world.insert_one(scout, Roams).unwrap();
        // Out of the player's sight, so it has no one to hunt.
        state.visible = Grid::new(state.map.width, state.map.height, false);
        let Some(Command::SetRoute { to, .. }) = route(&state, scout) else {
            panic!("it sets off");
        };
        let far = chebyshev(Position { x: 5, y: 5 }, Position { x: to.0, y: to.1 });
        assert!(far > 20, "the far end of the room, not {to:?}");
        assert_eq!(
            route(&state, scout),
            route(&state, scout),
            "the same from the same state"
        );
        state.run(Command::SetRoute { actor: scout, to });
        assert_eq!(route(&state, scout), None, "on its way");
        assert!(matches!(decide(&state, scout), Command::Move(..)));
        *state.world.get::<&mut Position>(scout).unwrap() = Position { x: to.0, y: to.1 };
        let Some(Command::SetRoute { to: back, .. }) = route(&state, scout) else {
            panic!("it turns around");
        };
        assert_ne!(back, to);
    }

    #[test]
    fn a_roamer_that_sees_you_hunts_you() {
        let (mut state, scout) = with_goblin(Position { x: 5, y: 1 });
        state.world.insert_one(scout, Roams).unwrap();
        see_everything(&mut state);
        assert_eq!(route(&state, scout), None);
        assert_eq!(
            decide(&state, scout),
            Command::from(Move {
                actor: scout,
                dir: Dir::W
            })
        );
    }

    #[test]
    fn in_tall_grass_you_are_seen_only_from_the_next_tile() {
        let (mut state, goblin) = with_goblin(Position { x: 3, y: 1 });
        see_everything(&mut state);
        state.map.set(1, 1, Tile::Grass);
        assert_eq!(nearest_enemy(&state, goblin, Position { x: 3, y: 1 }), None);
        *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 2, y: 1 };
        assert!(nearest_enemy(&state, goblin, Position { x: 2, y: 1 }).is_some());
    }

    #[test]
    fn a_goblin_in_grass_is_not_drawn_beyond_the_next_tile() {
        let (mut state, _) = with_goblin(Position { x: 4, y: 1 });
        state.map.set(4, 1, Tile::Grass);
        state.run(Command::UpdateFov);
        let glyph_at = |state: &GameState, x| {
            let view = crate::state::render_view(state, state.map.width, state.map.height);
            let me = *state.world.get::<&Position>(state.player).unwrap();
            let camera = crate::camera::Camera::follow(
                (me.x, me.y),
                (state.map.width, state.map.height),
                (state.map.width, state.map.height),
            );
            let (sx, sy) = camera.world_to_screen((x, 1));
            view.get(sx, sy).map(|cell| cell.glyph)
        };
        assert_eq!(glyph_at(&state, 4), Some('"'));
        thing_moves(&mut state, (3, 1));
        assert_eq!(glyph_at(&state, 4), Some('g'));
    }

    fn thing_moves(state: &mut GameState, to: (i32, i32)) {
        let player = state.player;
        *state.world.get::<&mut Position>(player).unwrap() = Position { x: to.0, y: to.1 };
        state.run(Command::UpdateFov);
    }

    fn archer_at(at: Position) -> (GameState, Entity) {
        let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::tests::bare_state_with(data);
        let archer = state
            .spawn(Spawn::blueprint("GoblinArcher").with(at))
            .unwrap();
        let quiver = crate::equipment::equipped(&state.world, archer)
            .into_iter()
            .map(|(item, _)| item)
            .find(|&item| state.world.satisfies::<&crate::entity::Quiver>(item))
            .unwrap();
        for _ in 0..4 {
            state
                .spawn(Spawn::blueprint("Arrow").carried_by(quiver))
                .unwrap();
        }
        see_everything(&mut state);
        (state, archer)
    }

    #[test]
    fn an_archer_steps_away_from_your_elbow_and_shoots_from_afar() {
        let (state, archer) = archer_at(Position { x: 2, y: 1 });
        let Command::Move(Move { dir, .. }, _) = decide(&state, archer) else {
            panic!("it moves");
        };
        assert_eq!(dir.delta().0, 1, "away from the player at (1, 1)");
        let (state, archer) = archer_at(Position { x: 6, y: 1 });
        assert_eq!(
            decide(&state, archer),
            Command::from(crate::verbs::Draw(archer)),
            "it draws first"
        );
    }

    /// Smoke from the content between the player and the archer: it does not
    /// draw while the smoke lasts, and draws again once it has lasted out.
    #[test]
    fn an_archer_does_not_shoot_through_smoke_until_it_lasts_out() {
        let (mut state, archer) = archer_at(Position { x: 6, y: 1 });
        crate::fov::update(&mut state);
        assert_eq!(
            decide(&state, archer),
            Command::from(crate::verbs::Draw(archer)),
            "in the clear it draws"
        );
        let puff = state
            .spawn(Spawn::blueprint("Smoke").with(Position { x: 3, y: 1 }))
            .unwrap();
        crate::fov::update(&mut state);
        assert_ne!(
            decide(&state, archer),
            Command::from(crate::verbs::Draw(archer)),
            "behind smoke it does not"
        );
        let lasts = *state.world.get::<&crate::entity::Lasts>(puff).unwrap();
        state.now = lasts.end();
        state.run(crate::verbs::LastOut(puff).into());
        assert!(!state.world.contains(puff));
        crate::fov::update(&mut state);
        assert_eq!(
            decide(&state, archer),
            Command::from(crate::verbs::Draw(archer)),
            "once it lasts out it draws"
        );
    }

    /// Where an archer's `decide` steps to, if it steps.
    fn step_of(state: &GameState, archer: Entity) -> Option<(i32, i32)> {
        let Command::Move(Move { dir, .. }, _) = decide(state, archer) else {
            return None;
        };
        let at = *state.world.get::<&Position>(archer).unwrap();
        Some((at.x + dir.delta().0, at.y + dir.delta().1))
    }

    #[test]
    fn an_archer_in_the_open_steps_behind_a_boulder_then_draws() {
        let (mut state, archer) = archer_at(Position { x: 6, y: 2 });
        state.map.set(5, 1, Tile::Boulder);
        let player = (1, 1);
        assert!(!crate::ranged::in_cover(&state, player, (6, 2)));
        assert_eq!(kind_of(&state, archer), IntentKind::TakingCover);
        let to = step_of(&state, archer).expect("it steps");
        assert!(crate::ranged::in_cover(&state, player, to));
        *state.world.get::<&mut Position>(archer).unwrap() = Position { x: to.0, y: to.1 };
        assert_eq!(
            decide(&state, archer),
            Command::from(crate::verbs::Draw(archer))
        );
    }

    #[test]
    fn an_archer_with_no_cover_beside_it_draws_where_it_stands_and_one_in_cover_stays() {
        let (state, archer) = archer_at(Position { x: 6, y: 2 });
        assert_eq!(
            decide(&state, archer),
            Command::from(crate::verbs::Draw(archer))
        );
        let (mut state, archer) = archer_at(Position { x: 6, y: 1 });
        state.map.set(5, 1, Tile::Boulder);
        assert_eq!(
            decide(&state, archer),
            Command::from(crate::verbs::Draw(archer))
        );
    }

    #[test]
    fn an_archer_never_takes_cover_beside_an_enemy() {
        let (mut state, archer) = archer_at(Position { x: 3, y: 2 });
        state.map.set(2, 1, Tile::Boulder);
        if let Some(to) = step_of(&state, archer) {
            assert!(chebyshev(Position { x: to.0, y: to.1 }, Position { x: 1, y: 1 }) > 1);
        }
        state.map.set(2, 1, Tile::Floor);
        state.map.set(1, 2, Tile::Boulder);
        if let Some(to) = step_of(&state, archer) {
            assert!(chebyshev(Position { x: to.0, y: to.1 }, Position { x: 1, y: 1 }) > 1);
        }
    }

    #[test]
    fn a_kiting_archer_draws_its_arrows_on_the_move() {
        let (mut state, archer) = archer_at(Position { x: 6, y: 1 });
        let snap = |state: &GameState| {
            crate::ranged::ready_fire(state, archer)
                .unwrap()
                .strike
                .snap
        };
        assert!(!snap(&state), "the first shot: it came in ready");
        state.run(Command::from(crate::verbs::Draw(archer)));
        let shot = decide(&state, archer);
        assert!(matches!(shot, Command::Perform(..)), "then it looses");
        state.run(shot);
        assert!(!snap(&state), "it stood to shoot again");
        state.now = state.now.after(100);
        state.run(Command::from(Move {
            actor: archer,
            dir: Dir::E,
        }));
        assert!(snap(&state), "a step after a shot: drawn on the move");
        state.now = state.now.after(crate::ranged::SETTLE + 1);
        assert!(!snap(&state), "settled again");
    }

    #[test]
    fn an_archer_draws_then_looses_aimed_and_a_step_costs_it_the_draw() {
        let (mut state, archer) = archer_at(Position { x: 6, y: 1 });
        let aimed = |state: &GameState| {
            crate::ranged::ready_fire(state, archer)
                .unwrap()
                .strike
                .aimed
        };
        assert_eq!(
            decide(&state, archer),
            Command::from(crate::verbs::Draw(archer))
        );
        state.run(Command::from(crate::verbs::Draw(archer)));
        state.now = state.now.after(1);
        assert!(aimed(&state), "the draw holds");
        let shot = decide(&state, archer);
        assert!(matches!(shot, Command::Perform(..)), "it looses");
        state.run(shot);
        state.now = state.now.after(1);
        assert!(!aimed(&state), "the loose spent it");
        assert_eq!(
            decide(&state, archer),
            Command::from(crate::verbs::Draw(archer)),
            "so it draws again"
        );

        state.run(Command::from(crate::verbs::Draw(archer)));
        state.now = state.now.after(1);
        state.run(Command::from(Move {
            actor: archer,
            dir: Dir::E,
        }));
        state.now = state.now.after(1);
        assert!(!aimed(&state), "a step loses it");
        assert_eq!(
            decide(&state, archer),
            Command::from(crate::verbs::Draw(archer)),
            "it must draw again"
        );
    }

    #[test]
    fn a_cornered_archer_fights() {
        let (mut state, archer) = archer_at(Position { x: 2, y: 1 });
        for (x, y) in [(3, 0), (3, 1), (3, 2), (2, 0), (2, 2), (1, 0), (1, 2)] {
            state.map.set(x, y, Tile::Wall);
        }
        assert!(
            !matches!(decide(&state, archer), Command::Move(Move { dir, .. }, _) if dir.delta().0 > 0)
        );
    }

    #[test]
    fn a_placed_archer_has_arrows() {
        let data = crate::blueprint::Blueprints::load(&crate::testkit::data())
            .unwrap()
            .with_camp(None);
        let state = GameState::new(3, data).unwrap();
        let archer = state
            .world
            .query::<(Entity, &crate::entity::Name)>()
            .iter()
            .find(|(_, name)| name.0 == "goblin archer")
            .map(|(entity, _)| entity)
            .expect("an archer on the first floor");
        let arrows = crate::equipment::equipped(&state.world, archer)
            .into_iter()
            .filter_map(|(item, _)| {
                state
                    .world
                    .get::<&crate::entity::Inventory>(item)
                    .ok()
                    .map(|inv| inv.0.len())
            })
            .sum::<usize>();
        assert!((3..=8).contains(&arrows), "{arrows}");
    }

    #[test]
    fn an_adjacent_goblin_attacks() {
        let (mut state, goblin) = with_goblin(Position { x: 2, y: 2 });
        let player = state.player;
        sure_hits(&mut state, player);
        assert_eq!(
            decide(&state, goblin),
            Command::from(Move {
                actor: goblin,
                dir: Dir::NW
            })
        );
        wait(&mut state);
        assert_eq!(position(&state, goblin), Position { x: 2, y: 2 });
        assert!(player_health(&state) < 20);
    }

    #[test]
    fn a_goblin_in_range_steps_closer() {
        let (mut state, goblin) = with_goblin(Position { x: 5, y: 1 });
        wait(&mut state);
        assert_eq!(position(&state, goblin), Position { x: 4, y: 1 });
        assert_eq!(player_health(&state), 20);
    }

    #[test]
    fn a_goblin_at_the_edge_of_sight_steps_closer() {
        let (mut state, goblin) = with_goblin(Position {
            x: 1 + RADIUS,
            y: 1,
        });
        wait(&mut state);
        assert_eq!(position(&state, goblin), Position { x: RADIUS, y: 1 });
    }

    #[test]
    fn a_goblin_out_of_range_waits() {
        let (mut state, goblin) = with_goblin(Position {
            x: 2 + RADIUS,
            y: 1,
        });
        assert_eq!(
            decide(&state, goblin),
            Command::from(Wait { actor: goblin })
        );
        wait(&mut state);
        assert_eq!(
            position(&state, goblin),
            Position {
                x: 2 + RADIUS,
                y: 1
            }
        );
        assert_eq!(state.now, Tick(100));
    }

    #[test]
    fn a_goblin_behind_a_wall_waits_until_it_is_in_view() {
        let (mut state, goblin) = with_goblin(Position { x: 5, y: 1 });
        state.map.set(3, 1, Tile::Wall);
        fov::update(&mut state);
        assert!(!can_see_player(&state.sight(), goblin));
        assert_eq!(
            decide(&state, goblin),
            Command::from(Wait { actor: goblin })
        );
        wait(&mut state);
        assert_eq!(position(&state, goblin), Position { x: 5, y: 1 });

        // Stepping out from behind the pillar brings the goblin into view
        // before it acts.
        take_turn(&mut state, PlayerAction::Move(Dir::SE));
        assert!(can_see_player(&state.sight(), goblin));
        assert_eq!(position(&state, goblin), Position { x: 4, y: 2 });
    }

    #[test]
    fn a_blocked_goblin_steps_around_in_fixed_order() {
        let (mut state, goblin) = with_goblin(Position { x: 5, y: 1 });
        state.spawn(Spawn::blueprint("Rubble").at(4, 1)).unwrap();
        // W is blocked and N/NW are wall; SW is the only step that gets closer.
        assert_eq!(
            decide(&state, goblin),
            Command::from(Move {
                actor: goblin,
                dir: Dir::SW
            })
        );

        // From (5, 3) to (1, 1), W and NW both end 3 away; NW lines up
        // better (squared distance 10 vs 13)…
        let (mut state, goblin) = with_goblin(Position { x: 5, y: 3 });
        assert_eq!(
            decide(&state, goblin),
            Command::from(Move {
                actor: goblin,
                dir: Dir::NW
            })
        );
        // …and with NW blocked, W wins.
        state.spawn(Spawn::blueprint("Rubble").at(4, 2)).unwrap();
        assert_eq!(
            decide(&state, goblin),
            Command::from(Move {
                actor: goblin,
                dir: Dir::W
            })
        );
    }

    #[test]
    fn non_hostile_actors_wait() {
        let (mut state, goblin) = with_goblin(Position { x: 2, y: 1 });
        state.world.remove_one::<Hostile>(goblin).unwrap();
        assert_eq!(
            decide(&state, goblin),
            Command::from(Wait { actor: goblin })
        );
    }

    #[test]
    fn the_player_dying_ends_the_game() {
        let (mut state, goblin) = with_goblin(Position { x: 2, y: 1 });
        let player = state.player;
        sure_hits(&mut state, player);
        state
            .world
            .insert_one(goblin, Melee { min: 50, max: 50 })
            .unwrap();
        wait(&mut state);
        assert!(state.game_over);
        assert!(state.world.satisfies::<&Dead>(state.player));
        assert_eq!(last_log(&state), "You die.");

        let now = state.now;
        wait(&mut state);
        assert_eq!(state.now, now, "turns are ignored after game over");
    }

    fn wolf(state: &mut GameState, at: (i32, i32)) -> Entity {
        let player = state.player;
        thing("wolf")
            .at(at.0, at.1)
            .health(8)
            .summoned_by(player)
            .make(state)
    }

    fn goblin_at(state: &mut GameState, at: (i32, i32)) -> Entity {
        thing("goblin")
            .at(at.0, at.1)
            .health(8)
            .hostile()
            .make(state)
    }

    #[test]
    fn a_hostile_never_bumps_into_its_own_side() {
        let mut state = bare_state();
        goblin_at(&mut state, (2, 1));
        let behind = goblin_at(&mut state, (3, 1));
        see_everything(&mut state);
        assert_ne!(
            decide(&state, behind),
            Command::from(Move {
                actor: behind,
                dir: Dir::W
            })
        );
    }

    #[test]
    fn a_summon_goes_for_the_nearest_enemy() {
        let mut state = bare_state();
        let wolf = wolf(&mut state, (4, 1));
        goblin_at(&mut state, (5, 1));
        goblin_at(&mut state, (4, 6));
        see_everything(&mut state);
        assert_eq!(
            decide(&state, wolf),
            Command::from(Move {
                actor: wolf,
                dir: Dir::E
            })
        );
    }

    #[test]
    fn a_hostile_goes_for_a_summon_nearer_than_the_player() {
        let mut state = bare_state();
        wolf(&mut state, (5, 1));
        let goblin = goblin_at(&mut state, (6, 1));
        see_everything(&mut state);
        assert_eq!(
            decide(&state, goblin),
            Command::from(Move {
                actor: goblin,
                dir: Dir::W
            })
        );
    }

    #[test]
    fn out_of_the_players_sight_creatures_do_not_fight_and_summons_follow() {
        let mut state = bare_state();
        let wolf = wolf(&mut state, (4, 1));
        goblin_at(&mut state, (5, 1));
        see_everything(&mut state);
        state.visible.set(5, 1, false);
        assert_eq!(
            decide(&state, wolf),
            Command::from(Move {
                actor: wolf,
                dir: Dir::W
            }),
            "back toward its owner"
        );
        let close = self::wolf(&mut state, (2, 2));
        assert_eq!(decide(&state, close), Command::from(Wait { actor: close }));
    }

    #[test]
    fn the_player_trades_places_with_their_own_summon() {
        let mut state = bare_state();
        let wolf = wolf(&mut state, (2, 1));
        state.run(Command::from(Move {
            actor: state.player,
            dir: Dir::E,
        }));
        assert_eq!(position(&state, state.player), Position { x: 2, y: 1 });
        assert_eq!(position(&state, wolf), Position { x: 1, y: 1 });
        assert_eq!(state.world.get::<&Health>(wolf).unwrap().current, 8);
    }

    fn kind_of(state: &GameState, actor: Entity) -> IntentKind {
        intent(state, actor).expect("hostile").kind
    }

    fn data_state() -> GameState {
        let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        crate::state::tests::bare_state_with(data)
    }

    fn at_data(state: &mut GameState, name: &str, at: (i32, i32)) -> Entity {
        let creature = state
            .spawn(Spawn::blueprint(name).with(Position { x: at.0, y: at.1 }))
            .unwrap();
        see_everything(state);
        creature
    }

    #[test]
    fn a_sleeper_intends_to_be_asleep() {
        let (mut state, goblin) = with_goblin(Position { x: 6, y: 1 });
        state.world.insert_one(goblin, Dozing).unwrap();
        see_everything(&mut state);
        assert_eq!(kind_of(&state, goblin), IntentKind::Asleep);
    }

    #[test]
    fn one_that_has_not_seen_you_says_so_and_a_searcher_and_a_roamer_do_not() {
        let (mut state, goblin) = with_goblin(Position { x: 6, y: 1 });
        state.visible = Grid::new(state.map.width, state.map.height, false);
        assert_eq!(kind_of(&state, goblin), IntentKind::Unaware);
        state
            .world
            .insert_one(goblin, Quarry { at: (1, 1) })
            .unwrap();
        assert_eq!(kind_of(&state, goblin), IntentKind::Searching);
        state.world.remove_one::<Quarry>(goblin).unwrap();
        state
            .world
            .insert_one(goblin, Route { to: (30, 1) })
            .unwrap();
        assert_eq!(kind_of(&state, goblin), IntentKind::OnRound);
    }

    #[test]
    fn one_that_sees_you_closes_in_or_strikes_when_adjacent() {
        let (mut state, goblin) = with_goblin(Position { x: 6, y: 1 });
        see_everything(&mut state);
        let closing = intent(&state, goblin).unwrap();
        assert_eq!(closing.kind, IntentKind::Closing);
        assert!(closing.tiles.is_empty(), "a move marks nothing");
        *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 2, y: 1 };
        let bump = intent(&state, goblin).unwrap();
        assert_eq!(bump.kind, IntentKind::Strikes);
        assert_eq!(bump.target, Some(Subject::you()));
        assert!(bump.tiles.is_empty(), "a bump marks nothing");
    }

    #[test]
    fn a_shaken_one_is_fleeing_and_a_skirmisher_at_your_elbow_is_backing_off() {
        let (mut state, goblin) = with_goblin(Position { x: 2, y: 1 });
        see_everything(&mut state);
        state
            .world
            .insert_one(
                goblin,
                Morale {
                    flee_below: 25,
                    again_below: 13,
                    calm: 1000,
                },
            )
            .unwrap();
        state.world.get::<&mut Health>(goblin).unwrap().current = 1;
        assert_eq!(kind_of(&state, goblin), IntentKind::Fleeing);
        let (state, archer) = archer_at(Position { x: 2, y: 1 });
        assert_eq!(kind_of(&state, archer), IntentKind::BackingOff);
    }

    fn bump_west(actor: Entity) -> Command {
        Command::from(Move { actor, dir: Dir::W })
    }

    #[test]
    fn a_non_skittish_archer_at_your_elbow_bumps_instead_of_backing_off() {
        let (mut state, archer) = archer_at(Position { x: 2, y: 1 });
        state
            .world
            .remove_one::<crate::entity::Skittish>(archer)
            .unwrap();
        assert_eq!(kind_of(&state, archer), IntentKind::Strikes);
        assert_eq!(decide(&state, archer), bump_west(archer));
    }

    #[test]
    fn a_skittish_archer_steps_away_and_gives_the_free_blow() {
        let (state, archer) = archer_at(Position { x: 2, y: 1 });
        let intent = intent(&state, archer).unwrap();
        assert_eq!(intent.kind, IntentKind::BackingOff);
        assert!(intent.provokes);
    }

    #[test]
    fn a_fleeing_goblin_steps_away_though_not_skittish() {
        let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::tests::bare_state_with(data);
        let goblin = state
            .spawn(Spawn::blueprint("Goblin").with(Position { x: 2, y: 1 }))
            .unwrap();
        see_everything(&mut state);
        state
            .world
            .insert_one(
                goblin,
                Morale {
                    flee_below: 25,
                    again_below: 13,
                    calm: 1000,
                },
            )
            .unwrap();
        state.world.get::<&mut Health>(goblin).unwrap().current = 1;
        assert!(!state.world.satisfies::<&crate::entity::Skittish>(goblin));
        let intent = intent(&state, goblin).unwrap();
        assert_eq!(intent.kind, IntentKind::Fleeing);
        assert!(intent.provokes);
    }

    #[test]
    fn a_non_skittish_archer_beside_an_off_balance_foe_steps_away() {
        let (mut state, archer) = archer_at(Position { x: 2, y: 1 });
        state
            .world
            .remove_one::<crate::entity::Skittish>(archer)
            .unwrap();
        let player = state.player;
        crate::effect::unbalance(&mut state, player);
        crate::command::apply_commands(&mut state);
        assert_eq!(kind_of(&state, archer), IntentKind::BackingOff);
    }

    #[test]
    fn a_goblin_at_your_elbow_shoves_you() {
        let mut state = data_state();
        let goblin = at_data(&mut state, "Goblin", (2, 1));
        let shove = intent(&state, goblin).unwrap();
        assert_eq!(shove.kind, IntentKind::Technique);
        assert_eq!(shove.target, Some(Subject::you()));
        assert!(shove.name.is_some());
        assert_eq!(shove.tiles, vec![(1, 1)], "your tile");
    }

    #[test]
    fn an_archers_forecast_marks_its_line_of_fire() {
        let (mut state, archer) = archer_at(Position { x: 6, y: 1 });
        let draw = intent(&state, archer).unwrap();
        assert_eq!(draw.kind, IntentKind::Drawing, "undrawn: it draws on you");
        assert_eq!(draw.target, Some(Subject::you()));
        state.run(Command::from(crate::verbs::Draw(archer)));
        state.now = state.now.after(1);
        let shot = intent(&state, archer).unwrap();
        assert_eq!(shot.kind, IntentKind::Technique);
        assert_eq!(
            shot.tiles, draw.tiles,
            "the draw marks the line the shot flies"
        );
        assert_eq!(shot.target, Some(Subject::you()));
        assert_eq!(shot.tiles.last(), Some(&(1, 1)), "ends on you");
        assert!(
            shot.tiles
                .iter()
                .all(|&(x, y)| y == 1 && (1..6).contains(&x))
        );
        assert_eq!(shot.tiles.len(), 5);
    }

    #[test]
    fn a_shamans_forecast_marks_its_bolt() {
        let mut state = data_state();
        let shaman = at_data(&mut state, "GoblinShaman", (6, 1));
        let cast = intent(&state, shaman).unwrap();
        assert_eq!(cast.kind, IntentKind::Spell);
        assert_eq!(cast.target, Some(Subject::you()));
        assert!(cast.name.is_some());
        assert!(cast.tiles.contains(&(1, 1)), "{:?}", cast.tiles);
    }

    #[test]
    fn a_brute_winds_up_and_then_says_so() {
        let mut state = data_state();
        let brute = at_data(&mut state, "GoblinBrute", (2, 1));
        assert_eq!(kind_of(&state, brute), IntentKind::Technique);
        let command = decide(&state, brute);
        state.run(command);
        let winding = intent(&state, brute).unwrap();
        assert_eq!(winding.kind, IntentKind::WindingUp);
        assert!(winding.name.is_some());
    }

    #[test]
    fn what_a_forecast_reads_leaves_the_state_alone() {
        let mut state = data_state();
        at_data(&mut state, "GoblinShaman", (6, 1));
        at_data(&mut state, "GoblinArcher", (5, 3));
        let rngs = state.rngs.clone();
        let saved = crate::save::to_ron(&state).unwrap();
        assert_eq!(intents(&state).len(), 2);
        assert_eq!(state.rngs, rngs);
        assert_eq!(crate::save::to_ron(&state).unwrap(), saved);
    }

    #[test]
    fn intents_list_the_hostiles_in_view_nearest_first_and_no_summons() {
        let mut state = bare_state();
        let far = goblin_at(&mut state, (9, 1));
        let near = goblin_at(&mut state, (4, 1));
        let hidden = goblin_at(&mut state, (6, 6));
        wolf(&mut state, (2, 2));
        see_everything(&mut state);
        state.visible.set(6, 6, false);
        let listed = intents(&state);
        let at: Vec<_> = listed.iter().map(|sighted| sighted.at).collect();
        assert_eq!(at, vec![(4, 1), (9, 1)]);
        assert!(sighted(&state).iter().all(|&(entity, _)| entity != hidden));
        assert_eq!(sighted(&state)[0].0, near);
        assert_eq!(sighted(&state)[1].0, far);
    }

    fn put_player(state: &mut GameState, at: (i32, i32)) {
        let player = state.player;
        *state.world.get::<&mut Position>(player).unwrap() = Position { x: at.0, y: at.1 };
        see_everything(state);
    }

    /// A corridor along row 10 from x = 9 to 13.
    fn corridor(state: &mut GameState) {
        for x in 9..=13 {
            state.map.set(x, 9, Tile::Wall);
            state.map.set(x, 11, Tile::Wall);
        }
    }

    #[test]
    fn on_open_floor_a_goblin_bumps_and_beside_a_chasm_it_shoves() {
        let mut state = data_state();
        put_player(&mut state, (10, 10));
        let goblin = at_data(&mut state, "Goblin", (11, 10));
        assert_eq!(kind_of(&state, goblin), IntentKind::Strikes);
        assert_eq!(intent(&state, goblin).unwrap().verb, None);
        state.map.set(8, 10, Tile::Chasm);
        let shove = intent(&state, goblin).unwrap();
        assert_eq!(shove.kind, IntentKind::Technique);
        assert_eq!(shove.verb.as_deref(), Some("shoves"));
    }

    #[test]
    fn with_your_back_to_a_wall_it_shoves_only_where_that_pays() {
        let mut state = data_state();
        put_player(&mut state, (2, 10));
        let goblin = at_data(&mut state, "Goblin", (3, 10));
        // Stopped two tiles off, alone: nothing spends the opening.
        assert_eq!(kind_of(&state, goblin), IntentKind::Strikes);
        // An ally beside the landing spends it.
        at_data(&mut state, "Goblin", (1, 9));
        assert_eq!(kind_of(&state, goblin), IntentKind::Technique);
        // Stopped where it stands, still beside you: a shove stuns.
        let mut state = data_state();
        put_player(&mut state, (1, 10));
        let goblin = at_data(&mut state, "Goblin", (2, 10));
        assert_eq!(kind_of(&state, goblin), IntentKind::Technique);
    }

    #[test]
    fn a_player_in_a_corridor_is_shoved_out_unless_they_hold_a_ready_bow() {
        let mut state = data_state();
        corridor(&mut state);
        put_player(&mut state, (10, 10));
        let goblin = at_data(&mut state, "Goblin", (11, 10));
        assert_eq!(
            kind_of(&state, goblin),
            IntentKind::Strikes,
            "no one behind"
        );
        at_data(&mut state, "Goblin", (12, 10));
        let player = state.player;
        // The origin's kit may hold a bow: this foe has none.
        while let Some((launcher, _)) = crate::ammo::wielded_launcher(&state.world, player) {
            state.world.despawn(launcher).unwrap();
        }
        assert!(!ranged_foe(&state, player));
        assert_eq!(kind_of(&state, goblin), IntentKind::Technique);
        thing("bow")
            .item()
            .launcher(
                8,
                crate::entity::AmmoKind::Arrow,
                crate::entity::Stat::Agility,
            )
            .equipped_on(player, 3)
            .make(&mut state);
        let quiver = thing("quiver")
            .item()
            .quiver(crate::entity::AmmoKind::Arrow, 10)
            .equipped_on(player, 2)
            .make(&mut state);
        let arrow = thing("arrow")
            .item()
            .ammo(crate::entity::AmmoKind::Arrow)
            .make(&mut state);
        holding::stow(&mut state.world, quiver, arrow);
        assert!(ranged_foe(&state, player));
        assert_eq!(kind_of(&state, goblin), IntentKind::Strikes);
    }

    #[test]
    fn a_shove_onto_a_tile_its_brutes_telegraph_covers_is_taken() {
        let mut state = data_state();
        put_player(&mut state, (10, 10));
        let goblin = at_data(&mut state, "Goblin", (11, 10));
        let brute = at_data(&mut state, "GoblinBrute", (13, 9));
        assert_eq!(kind_of(&state, goblin), IntentKind::Strikes);
        let technique = technique::known(&state.world, goblin)[0];
        let timed = crate::entity::Timed {
            start: state.now,
            duration: 1000,
        };
        state
            .spawn(
                Spawn::blueprint("Telegraph")
                    .with(timed)
                    .with(crate::entity::EffectTarget(brute))
                    .with(Telegraph {
                        technique,
                        tiles: vec![(8, 10)],
                    })
                    .attached_to(brute),
            )
            .unwrap();
        assert_eq!(kind_of(&state, goblin), IntentKind::Technique);
    }

    /// One turn of `actor` as the scheduler plays it.
    fn act(state: &mut GameState, actor: Entity) {
        let command = crate::time::next_command(state, actor);
        state.run(command);
    }

    /// A goblin with a nerve of the test's own, east of the player, hurt past
    /// breaking.
    fn shaken_goblin(state: &mut GameState) -> Entity {
        put_player(state, (6, 10));
        let goblin = at_data(state, "Goblin", (9, 10));
        let nerve = Morale {
            flee_below: 50,
            again_below: 20,
            calm: 300,
        };
        state.world.insert_one(goblin, nerve).unwrap();
        state.world.get::<&mut Health>(goblin).unwrap().max = 10;
        state.world.get::<&mut Health>(goblin).unwrap().current = 4;
        goblin
    }

    fn gap(state: &GameState, goblin: Entity, to: (i32, i32)) -> i32 {
        chebyshev(position(state, goblin), Position { x: to.0, y: to.1 })
    }

    #[test]
    fn a_fleer_that_loses_sight_keeps_running_and_says_so() {
        let mut state = data_state();
        let goblin = shaken_goblin(&mut state);
        act(&mut state, goblin);
        assert!(state.world.satisfies::<&Fleeing>(goblin));
        assert_eq!(state.log.recent(1).next().unwrap(), "The goblin runs.");
        // A door shuts, grass closes in: it perceives no one now.
        state.visible = Grid::new(state.map.width, state.map.height, false);
        let mut last = gap(&state, goblin, (6, 10));
        for _ in 0..3 {
            assert_eq!(kind_of(&state, goblin), IntentKind::Fleeing);
            act(&mut state, goblin);
            let now = gap(&state, goblin, (6, 10));
            assert!(now > last, "it never steps back toward where it saw you");
            last = now;
        }
    }

    #[test]
    fn a_fleer_steadies_unseen_and_walks_back_to_its_quarry() {
        let mut state = data_state();
        let goblin = shaken_goblin(&mut state);
        act(&mut state, goblin);
        state.visible = Grid::new(state.map.width, state.map.height, false);
        let calm = state.world.get::<&Morale>(goblin).unwrap().calm;
        state.now = state.now.after(calm - 1);
        act(&mut state, goblin);
        assert!(state.world.satisfies::<&Fleeing>(goblin), "not yet");
        state.now = state.now.after(1);
        act(&mut state, goblin);
        assert!(!state.world.satisfies::<&Fleeing>(goblin));
        assert!(state.world.satisfies::<&Steadied>(goblin));
        assert_eq!(kind_of(&state, goblin), IntentKind::Searching);
        // Hurt only to 40%, past `flee_below` but not past `again_below`.
        act(&mut state, goblin);
        assert!(!state.world.satisfies::<&Fleeing>(goblin));
    }

    #[test]
    fn a_steadying_in_view_is_logged() {
        let mut state = data_state();
        let goblin = shaken_goblin(&mut state);
        act(&mut state, goblin);
        state.run(Command::Steady(goblin));
        assert_eq!(state.log.recent(1).next().unwrap(), "The goblin steadies.");
    }

    #[test]
    fn being_seen_restamps_the_chase() {
        let mut state = data_state();
        let goblin = shaken_goblin(&mut state);
        act(&mut state, goblin);
        state.now = state.now.after(100);
        see_everything(&mut state);
        act(&mut state, goblin);
        assert_eq!(
            state.world.get::<&Fleeing>(goblin).unwrap().chased,
            state.now
        );
    }

    #[test]
    fn a_steadied_goblin_breaks_again_only_below_again_below() {
        let mut state = data_state();
        let goblin = shaken_goblin(&mut state);
        act(&mut state, goblin);
        state.visible = Grid::new(state.map.width, state.map.height, false);
        state.now = state.now.after(300);
        act(&mut state, goblin);
        assert!(state.world.satisfies::<&Steadied>(goblin));
        see_everything(&mut state);
        act(&mut state, goblin);
        assert!(
            !state.world.satisfies::<&Fleeing>(goblin),
            "4 of 10 is not below 20%"
        );
        state.world.get::<&mut Health>(goblin).unwrap().current = 1;
        act(&mut state, goblin);
        assert!(state.world.satisfies::<&Fleeing>(goblin));
    }

    /// A shaken goblin in the west edge of the open floor, the player `gap`
    /// tiles from it.
    fn cornered_goblin(state: &mut GameState, gap: i32) -> Entity {
        put_player(state, (1 + gap, 10));
        let goblin = at_data(state, "Goblin", (1, 10));
        state.world.get::<&mut Health>(goblin).unwrap().current = 1;
        goblin
    }

    fn desperate_in_the_odds(state: &GameState, goblin: Entity) -> bool {
        let strike =
            crate::combat::strike(&state.world, state.blueprints.skills(), goblin).unwrap();
        let (_, reasons) = crate::combat::odds_explained(state, &strike, goblin, state.player);
        reasons.iter().any(|r| r.what == "desperate" && r.bp > 0)
    }

    #[test]
    fn a_cornered_fleer_turns_on_the_enemy_at_its_elbow() {
        let mut state = data_state();
        let goblin = cornered_goblin(&mut state, 1);
        assert!(!desperate_in_the_odds(&state, goblin));
        // Forecast before it acts: it fights, it does not flee.
        assert_ne!(kind_of(&state, goblin), IntentKind::Fleeing);
        act(&mut state, goblin);
        assert!(!state.world.satisfies::<&Fleeing>(goblin));
        assert!(state.world.satisfies::<&Steadied>(goblin));
        assert!(desperate_in_the_odds(&state, goblin));
        assert!(
            state
                .log
                .recent(8)
                .any(|line| line == "The goblin turns on you."),
            "{:?}",
            state.log.recent(8).collect::<Vec<_>>()
        );
    }

    /// The shaken goblin of `shaken_goblin`, with the player moved far off to
    /// the west so there is room for kin between them.
    fn far_shaken_goblin(state: &mut GameState) -> Entity {
        let goblin = shaken_goblin(state);
        put_player(state, (2, 10));
        goblin
    }

    fn toward(state: &GameState, goblin: Entity) -> Option<(i32, i32)> {
        state.world.get::<&Fleeing>(goblin).unwrap().toward
    }

    #[test]
    fn a_fleer_runs_to_its_kin_and_on_arrival_the_kin_hunt_the_quarry() {
        let mut state = data_state();
        let goblin = far_shaken_goblin(&mut state);
        let ally = at_data(&mut state, "Goblin", (14, 10));
        state.world.insert_one(ally, Roams).unwrap();
        state
            .world
            .insert_one(ally, Route { to: (30, 10) })
            .unwrap();
        assert_eq!(kind_of(&state, goblin), IntentKind::Rallying);
        act(&mut state, goblin);
        assert_eq!(toward(&state, goblin), Some((14, 10)));
        for _ in 0..8 {
            if !state.world.satisfies::<&Fleeing>(goblin) {
                break;
            }
            if gap(&state, goblin, (14, 10)) > 2 {
                assert_eq!(kind_of(&state, goblin), IntentKind::Rallying);
            }
            act(&mut state, goblin);
        }
        assert!(!state.world.satisfies::<&Fleeing>(goblin), "it arrived");
        assert!(state.world.satisfies::<&Steadied>(goblin));
        // Within 2 when it rallied; steadied, it set off back for its quarry in the same act.
        assert!(gap(&state, goblin, (14, 10)) <= 3);
        let quarry = state.world.get::<&Quarry>(ally).map(|q| q.at);
        assert_eq!(quarry, Ok((2, 10)), "the ally is handed the quarry");
        assert_ne!(
            kind_of(&state, ally),
            IntentKind::OnRound,
            "it leaves its route"
        );
    }

    #[test]
    fn a_dozer_the_alarm_wakes_is_handed_the_quarry() {
        let mut state = data_state();
        let goblin = far_shaken_goblin(&mut state);
        *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 12, y: 10 };
        let sleeper = at_data(&mut state, "Goblin", (14, 10));
        state.world.insert_one(sleeper, Dozing).unwrap();
        state
            .world
            .insert_one(
                goblin,
                Fleeing {
                    chased: state.now,
                    toward: None,
                },
            )
            .unwrap();
        state.run(Command::Rally(goblin));
        assert!(!state.world.satisfies::<&Dozing>(sleeper), "it woke");
        assert_eq!(
            state.world.get::<&Quarry>(sleeper).map(|q| q.at),
            Ok((2, 10))
        );
    }

    #[test]
    fn a_dead_a_fleeing_and_a_hunting_ally_are_not_handed_the_quarry() {
        let mut state = data_state();
        let goblin = far_shaken_goblin(&mut state);
        *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 12, y: 10 };
        let dead = at_data(&mut state, "Goblin", (13, 10));
        state.world.insert_one(dead, Dead).unwrap();
        let fleer = at_data(&mut state, "Goblin", (14, 10));
        let flight = Fleeing {
            chased: state.now,
            toward: None,
        };
        state.world.insert_one(fleer, flight).unwrap();
        let hunter = at_data(&mut state, "Goblin", (15, 10));
        state
            .world
            .insert_one(hunter, Quarry { at: (30, 10) })
            .unwrap();
        let flight = Fleeing {
            chased: state.now,
            toward: None,
        };
        state.world.insert_one(goblin, flight).unwrap();
        state.run(Command::Rally(goblin));
        assert!(!state.world.satisfies::<&Quarry>(dead));
        assert!(!state.world.satisfies::<&Quarry>(fleer));
        assert_eq!(
            state.world.get::<&Quarry>(hunter).map(|q| q.at),
            Ok((30, 10)),
            "its own quarry stands"
        );
    }

    #[test]
    fn kin_beyond_the_threat_are_not_run_to_and_with_none_it_flees_plainly() {
        let mut state = data_state();
        let goblin = shaken_goblin(&mut state);
        // The player stands 3 tiles off; this one is 7 from the fleer.
        at_data(&mut state, "Goblin", (16, 10));
        act(&mut state, goblin);
        assert_eq!(toward(&state, goblin), None);
        assert_eq!(kind_of(&state, goblin), IntentKind::Fleeing);
        // One that does not rally never picks, kin near or not.
        let mut state = data_state();
        let goblin = shaken_goblin(&mut state);
        at_data(&mut state, "Goblin", (11, 10));
        state.world.remove_one::<Rallies>(goblin).unwrap();
        act(&mut state, goblin);
        assert_eq!(toward(&state, goblin), None);
    }

    #[test]
    fn a_fleer_never_rallies_by_a_step_that_ends_beside_an_enemy() {
        let mut state = data_state();
        let goblin = far_shaken_goblin(&mut state);
        at_data(&mut state, "Goblin", (14, 10));
        let now = state.now;
        let flight = Fleeing {
            chased: now,
            toward: Some((14, 10)),
        };
        state.world.insert_one(goblin, flight).unwrap();
        assert_eq!(kind_of(&state, goblin), IntentKind::Rallying);
        // The player stands by the way: the step toward the kin would end beside them.
        put_player(&mut state, (10, 11));
        assert_eq!(kind_of(&state, goblin), IntentKind::Fleeing);
    }

    #[test]
    fn the_same_state_picks_the_same_kin() {
        let pick = || {
            let mut state = data_state();
            let goblin = far_shaken_goblin(&mut state);
            at_data(&mut state, "Goblin", (14, 12));
            at_data(&mut state, "Goblin", (14, 8));
            act(&mut state, goblin);
            toward(&state, goblin)
        };
        assert!(pick().is_some());
        assert_eq!(pick(), pick());
    }

    #[test]
    fn a_dozer_wakes_for_a_fleeing_ally_within_its_hearing() {
        let mut state = data_state();
        let goblin = far_shaken_goblin(&mut state);
        let sleeper = at_data(&mut state, "Goblin", (12, 10));
        act(&mut state, goblin);
        // It dozes off after the first sighting's alarm, so only the flight can stir it.
        state.world.insert_one(sleeper, Dozing).unwrap();
        assert!(state.world.satisfies::<&Fleeing>(goblin));
        let hears = state
            .world
            .get::<&crate::entity::Sleeps>(sleeper)
            .unwrap()
            .hears;
        assert!(gap(&state, goblin, (12, 10)) <= hears);
        assert!(crate::sleep::stir(&state, sleeper).is_some());
    }

    #[test]
    fn a_fleer_with_a_way_out_keeps_running_and_one_cornered_with_no_one_at_its_elbow_waits() {
        let mut state = data_state();
        let goblin = shaken_goblin(&mut state);
        act(&mut state, goblin);
        assert!(state.world.satisfies::<&Fleeing>(goblin));
        assert!(!desperate_in_the_odds(&state, goblin));

        let mut state = data_state();
        let goblin = cornered_goblin(&mut state, 2);
        let there = position(&state, goblin);
        act(&mut state, goblin);
        assert!(state.world.satisfies::<&Fleeing>(goblin));
        assert_eq!(position(&state, goblin), there);
        assert_eq!(kind_of(&state, goblin), IntentKind::Waiting);
    }

    /// A wall down x = 10 with one closed door at (10, 5).
    fn wall_with_a_door(state: &mut GameState) {
        for y in 1..19 {
            state.map.set(10, y, Tile::Wall);
        }
        state.map.set(10, 5, Tile::Door);
    }

    fn handless(state: &mut GameState, at: (i32, i32)) -> Entity {
        thing("rat").at(at.0, at.1).health(5).hostile().make(state)
    }

    fn handed(state: &mut GameState, at: (i32, i32)) -> Entity {
        thing("goblin")
            .at(at.0, at.1)
            .health(5)
            .hostile()
            .hands()
            .make(state)
    }

    #[test]
    fn a_handless_hunter_forgets_a_quarry_behind_a_closed_door_and_a_handed_one_opens_it() {
        let mut state = bare_state();
        wall_with_a_door(&mut state);
        let rat = handless(&mut state, (11, 5));
        let goblin = handed(&mut state, (11, 6));
        state.visible = Grid::new(state.map.width, state.map.height, false);
        for creature in [rat, goblin] {
            state
                .world
                .insert_one(creature, Quarry { at: (3, 5) })
                .unwrap();
        }
        assert_eq!(
            notice(&state, rat),
            Some(Command::Notice {
                actor: rat,
                at: None
            }),
            "no way on: it forgets"
        );
        assert_eq!(notice(&state, goblin), None);
        assert_eq!(
            decide(&state, goblin),
            Command::from(Move {
                actor: goblin,
                dir: Dir::NW
            })
        );
    }

    #[test]
    fn a_roamers_route_never_crosses_a_closed_door_unless_it_has_hands() {
        let mut state = bare_state();
        wall_with_a_door(&mut state);
        let rat = handless(&mut state, (12, 5));
        let goblin = handed(&mut state, (12, 5));
        state.world.insert_one(rat, Roams).unwrap();
        let Some(Command::SetRoute { to, .. }) = route(&state, rat) else {
            panic!("it sets off");
        };
        assert!(to.0 > 10, "stays on its side");
        assert!(path_step(&state, rat, Position { x: 11, y: 5 }, (3, 5)).is_none());
        assert!(path_step(&state, goblin, Position { x: 11, y: 5 }, (3, 5)).is_some());
    }

    #[test]
    fn a_fleer_runs_through_an_open_door_but_not_a_closed_one_without_hands() {
        let mut state = bare_state();
        wall_with_a_door(&mut state);
        let rat = handless(&mut state, (11, 5));
        let from = Position { x: 11, y: 5 };
        let threat = Position { x: 12, y: 5 };
        assert_eq!(step_away(&state, rat, from, threat), None);
        state.map.set(10, 5, Tile::DoorOpen);
        assert_eq!(step_away(&state, rat, from, threat), Some(Dir::W));
    }

    #[test]
    fn a_goblin_about_to_open_a_door_says_so() {
        let mut state = bare_state();
        wall_with_a_door(&mut state);
        *state.world.get::<&mut Position>(state.player).unwrap() = Position { x: 9, y: 5 };
        let goblin = handed(&mut state, (11, 5));
        see_everything(&mut state);
        assert_eq!(kind_of(&state, goblin), IntentKind::OpensDoor);
        state.map.set(10, 5, Tile::DoorOpen);
        assert_eq!(kind_of(&state, goblin), IntentKind::Closing);
    }

    /// The door at (10, 5), the player at (9, 5) beside it, a data goblin at
    /// (11, 5) beside it on the other side; the door hides each from the other.
    fn doorway() -> (GameState, Entity) {
        let mut state = data_state();
        wall_with_a_door(&mut state);
        *state.world.get::<&mut Position>(state.player).unwrap() = Position { x: 9, y: 5 };
        let goblin = at_data(&mut state, "Goblin", (11, 5));
        state.visible.set(11, 5, false);
        (state, goblin)
    }

    fn reeling(state: &GameState, who: Entity) -> bool {
        !crate::effect::openings(&state.world, who, state.now).is_empty()
    }

    #[test]
    fn a_goblin_opening_onto_the_player_waiting_beside_the_door_is_caught() {
        let (mut state, goblin) = doorway();
        state.run(Command::from(Move {
            actor: goblin,
            dir: Dir::W,
        }));
        assert_eq!(state.map.get(10, 5), Some(&Tile::DoorOpen));
        assert!(reeling(&state, goblin));
        assert!(!reeling(&state, state.player));
    }

    #[test]
    fn the_player_opening_onto_an_awake_goblin_is_caught_and_a_lunge_spends_it() {
        let (mut state, goblin) = doorway();
        let player = state.player;
        state.run(Command::from(Move {
            actor: player,
            dir: Dir::E,
        }));
        assert!(reeling(&state, player));
        assert!(
            state
                .log
                .recent(10)
                .any(|line| line == "You are caught in the doorway.")
        );
        assert!(!reeling(&state, goblin));
        // It is the opening every other one is: a spender ends it.
        let spent = crate::effect::openings(&state.world, player, state.now);
        assert_eq!(spent.len(), 1);
    }

    #[test]
    fn a_dozer_beside_the_door_or_an_enemy_already_seen_is_no_ambush() {
        let (mut state, goblin) = doorway();
        state.world.insert_one(goblin, Dozing).unwrap();
        let player = state.player;
        state.run(Command::from(Move {
            actor: player,
            dir: Dir::E,
        }));
        assert!(!reeling(&state, player), "a dozer does not count");

        let (mut state, goblin) = doorway();
        state.visible.set(11, 5, true);
        let player = state.player;
        state.run(Command::from(Move {
            actor: player,
            dir: Dir::E,
        }));
        assert!(!reeling(&state, player), "seen already");
        state.map.set(10, 5, Tile::Door);
        state.run(Command::from(Move {
            actor: goblin,
            dir: Dir::W,
        }));
        assert!(
            !reeling(&state, goblin),
            "it sees you through the open side"
        );
    }

    #[test]
    fn the_player_still_opens_doors() {
        let state = bare_state();
        assert!(opens_doors(&state.world, state.player));
    }
}
