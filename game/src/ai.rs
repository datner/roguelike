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
mod tests;
