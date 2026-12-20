use hecs::Entity;
use rand::RngExt;

use crate::action::{Action, Asked, How, On, Reach, Rules, Verb, rules_with_act};
use crate::ammo;
use crate::base::resolve::{Mutate, Resolve};
use crate::cost;
use crate::damage::Damage;
use crate::effect;
use crate::entity::{BlocksMovement, Dead, Found, Health, Item, Position, Summoned};
use crate::fx;
use crate::grammar::Subject;
use crate::holding;
use crate::input::Dir;
use crate::map::Tile;
use crate::reason::ReasonId;
use crate::state::GameState;
use crate::technique::creature_at;
use crate::verbs::Die;

use super::attack::Attack;
use crate::command::{Command, DamageCause};
use crate::time::spend_energy;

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
    creature_at(state.reads(), to)
        .is_some_and(|other| other != entity && !own_summon(state, entity, other))
}

/// Whether a step to `to` would put `entity` there: open ground, or your own
/// summon to trade places with. A wall, a door (opening it is the move), a
/// creature to bump or a blocking thing keep it where it is (`try_move`).
pub(crate) fn walks_to(state: &GameState, entity: Entity, to: (i32, i32)) -> bool {
    if is_wall(state, to) || state.map.get(to.0, to.1) == Some(&Tile::Door) {
        return false;
    }
    match creature_at(state.reads(), to).filter(|&other| other != entity) {
        Some(other) => own_summon(state, entity, other),
        None => !state
            .select::<(&Position, &BlocksMovement)>()
            .iter()
            .any(|(pos, _)| (pos.x, pos.y) == to),
    }
}

/// Whether a blocking thing that is no creature (a fixture such as a campfire,
/// rubble) stands on `at`: a creature there is bumped, a thing is not.
pub(crate) fn thing_blocks(state: &GameState, at: (i32, i32)) -> bool {
    creature_at(state.reads(), at).is_none()
        && state
            .select::<(&Position, &BlocksMovement)>()
            .iter()
            .any(|(pos, _)| (pos.x, pos.y) == at)
}

/// Walking into your own summon trades places with it.
fn own_summon(state: &GameState, owner: Entity, other: Entity) -> bool {
    state
        .part::<Summoned>(other)
        .is_some_and(|summoned| summoned.owner == owner)
}

pub(super) fn destination(state: &GameState, entity: Entity, dir: Dir) -> Option<(i32, i32)> {
    let (dx, dy) = dir.delta();
    let current = state.part::<Position>(entity)?;
    Some((current.x + dx, current.y + dy))
}

/// Off-map counts as wall; a closed door is not one (walking in opens it).
pub(super) fn is_wall(state: &GameState, (x, y): (i32, i32)) -> bool {
    !Tile::is_way(state.map.get(x, y))
}

fn open_door_resolve(r: &mut Resolve<'_>, entity: Entity, (x, y): (i32, i32)) {
    let caught = !ambushers(r.state(), entity, (x, y)).is_empty();
    r.beside().map.set(x, y, Tile::DoorOpen);
    let seen = crate::ai::in_view(&r.state().sight(), entity) || entity == r.state().player;
    if seen {
        let opener = Subject::of(r.state().reads(), entity);
        r.beside().log.push(opener.sentence("open", "the door"));
    }
    if caught {
        if seen {
            let opener = Subject::of(r.state().reads(), entity);
            r.beside()
                .log
                .push(opener.sentence("be", "caught in the doorway"));
        }
        effect::unbalance_resolve(r, entity);
    }
}

/// The awake enemies of `opener` standing beside the closed door at `door`
/// that it does not perceive: the player, not in view; a creature, not
/// perceived by it. Dozers don't count, so a castle's sleepers by a door stay
/// an ambush for the player.
fn ambushers(state: &GameState, opener: Entity, door: (i32, i32)) -> Vec<Entity> {
    let Some(me) = state.part::<Position>(opener).map(|p| *p) else {
        return Vec::new();
    };
    state
        .select::<(Entity, &Position)>()
        .with::<&Health>()
        .without::<&Dead>()
        .without::<&crate::entity::Dozing>()
        .iter()
        .filter(|&(other, at)| {
            other != opener
                && (at.x - door.0).abs().max((at.y - door.1).abs()) <= 1
                && crate::side::enemies(state.reads(), opener, other)
                && if opener == state.player {
                    state.memory.visible.get(at.x, at.y) != Some(&true)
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
pub(crate) fn close_door(r: &mut Resolve<'_>, actor: Entity) {
    let Some((x, y)) = closable(r.state(), actor) else {
        return;
    };
    r.beside().map.set(x, y, Tile::Door);
    let closer = Subject::of(r.state().reads(), actor);
    r.beside().log.push(closer.sentence("close", "the door"));
}

/// An open door beside `actor` that nothing stands in.
pub(crate) fn closable(state: &GameState, actor: Entity) -> Option<(i32, i32)> {
    let at = *state.part::<Position>(actor)?;
    Dir::ALL
        .into_iter()
        .map(|dir| {
            let (dx, dy) = dir.delta();
            (at.x + dx, at.y + dy)
        })
        .find(|&(x, y)| {
            state.map.get(x, y) == Some(&Tile::DoorOpen)
                && !state
                    .select::<&Position>()
                    .iter()
                    .any(|pos| (pos.x, pos.y) == (x, y))
        })
}

pub(super) fn log_wall_bump(state: &mut GameState, entity: Entity, (x, y): (i32, i32)) {
    let mover = Subject::of(state.reads(), entity);
    state.log.push(match state.map.get(x, y) {
        Some(Tile::Chasm) => mover.sentence("stop", "at the edge of the chasm"),
        Some(Tile::DeepWater) => mover.sentence("stop", "at the water's edge"),
        Some(Tile::Boulder) => mover.sentence("bump", "into a boulder"),
        _ => mover.sentence("bump", "into a wall"),
    });
}

fn log_wall_bump_resolve(r: &mut Resolve<'_>, entity: Entity, (x, y): (i32, i32)) {
    let mover = Subject::of(r.state().reads(), entity);
    let line = match r.state().map.get(x, y) {
        Some(Tile::Chasm) => mover.sentence("stop", "at the edge of the chasm"),
        Some(Tile::DeepWater) => mover.sentence("stop", "at the water's edge"),
        Some(Tile::Boulder) => mover.sentence("bump", "into a boulder"),
        _ => mover.sentence("bump", "into a wall"),
    };
    r.beside().log.push(line);
}

/// How much a fall into a chasm hurts the player, who lands a floor down.
const FALL_DAMAGE: i32 = 4;

/// `Command::Fall`: a creature forced into a chasm. The player drops to the
/// next floor, hurt; anything else is gone.
pub(crate) fn fall(r: &mut Resolve<'_>, entity: Entity) {
    let faller = Subject::of(r.state().reads(), entity);
    r.beside()
        .log
        .push(faller.sentence("fall", "into the chasm"));
    if entity == r.state().player {
        r.push(Command::EnterFloor(crate::dive::FloorEntry::Next(entity)));
        // Shoved in on someone else's turn: look around now, not after the
        // player's next action.
        r.push(Command::UpdateFov);
        r.push(
            Damage {
                target: entity,
                amount: FALL_DAMAGE,
                cause: DamageCause::Fall,
            }
            .into(),
        );
    } else {
        r.push(Die { entity }.into());
    }
}

/// `Command::Sink`: a creature forced into deep water (docs/plans/fights-2.md).
/// Anything else drowns; the player hauls out where they went in and loses a
/// turn floundering, so water costs tempo where a chasm costs a floor.
pub(crate) fn sink(r: &mut Resolve<'_>, entity: Entity) {
    if entity == r.state().player {
        r.beside()
            .log
            .push("You plunge into the deep water and haul yourself out.".to_string());
        spend_energy(r, entity, cost::FLOUNDER);
    } else {
        let sinker = Subject::of(r.state().reads(), entity);
        r.beside()
            .log
            .push(sinker.sentence("sink", "into the deep water"));
        r.push(Die { entity }.into());
    }
}

fn swap_places_resolve(r: &mut Resolve<'_>, a: Entity, b: Entity) {
    let (Some(at_a), Some(at_b)) = (
        r.state().part::<Position>(a).map(|p| *p),
        r.state().part::<Position>(b).map(|p| *p),
    ) else {
        return;
    };
    relocate(r, a, (at_b.x, at_b.y), fx::Moved::Step);
    relocate(r, b, (at_a.x, at_a.y), fx::Moved::Step);
}

/// Puts `entity` on tile `to`. The one place a creature's tile is written
/// during play (a step, a swap, a shove, a leap), so that the effects stream
/// says every move (ADR 0022, 0033).
pub(crate) fn relocate(
    state: &mut impl crate::base::resolve::Mutate,
    entity: Entity,
    to: (i32, i32),
    how: fx::Moved,
) {
    let Some(from) = set_tile(state, entity, to) else {
        return;
    };
    fx::moved(state, entity, from, to, how);
}

/// Puts `entity` on tile `to` with no move to show: arriving on a new floor,
/// where there is no tile it came from.
pub(crate) fn place(state: &mut impl crate::base::resolve::Mutate, entity: Entity, to: (i32, i32)) {
    set_tile(state, entity, to);
}

/// The one writer of `Position` (the `position-owner` rule), so whatever
/// comes to index where things are has a single place to keep up to date.
/// Returns the tile it was on.
fn set_tile(
    state: &mut impl crate::base::resolve::Mutate,
    entity: Entity,
    to: (i32, i32),
) -> Option<(i32, i32)> {
    let from = state
        .reads()
        .part::<Position>(entity)
        .map(|pos| (pos.x, pos.y))?;
    state.give(entity, Position { x: to.0, y: to.1 });
    Some(from)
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
}

/// `Move`'s rules: everything but the Do is the verb's own.
pub(crate) struct MoveRules;

impl Rules<Move> for MoveRules {
    fn on(verb: &Move, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &Move, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &Move, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &Move, state: &GameState) -> Step {
        verb.ask(state)
    }
    fn settle(_verb: &Move, _state: &GameState, ask: Step) -> Step {
        ask
    }
    fn unreachable(
        _verb: &Move,
        _state: &GameState,
        _action: &Action,
        _ask: &Step,
    ) -> Option<ReasonId> {
        None
    }
    fn provokes(
        verb: &Move,
        state: &GameState,
        ask: &Step,
    ) -> Option<crate::opportunity::Provoked> {
        verb.provokes(state, ask)
    }

    fn act(verb: Move, r: &mut Resolve<'_>, _action: &Action, asked: Asked<Step>) {
        // Paid for every step, whoever's turn it is; `cost` halved it.
        crate::sprint::pay_step(r, verb.actor);
        if let Some(to) = asked.ask.to {
            try_move_resolve(r, verb.actor, to, asked.ask.stumble_bp);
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
}

rules_with_act!(WaitRules for Wait, |_v, _r, _action| {});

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

/// `try_move` through the applier's capability.
fn try_move_resolve(
    r: &mut Resolve<'_>,
    entity: Entity,
    target: (i32, i32),
    stumble_bp: Option<u32>,
) {
    let shut = r.state().map.get(target.0, target.1) == Some(&Tile::Door)
        && !crate::ai::opens_doors(r.state().reads(), entity);
    if shut || is_wall(r.state(), target) {
        log_wall_bump_resolve(r, entity, target);
        return;
    }
    if r.state().map.get(target.0, target.1) == Some(&Tile::Door) {
        open_door_resolve(r, entity, target);
        return;
    }
    if let Some(victim) = creature_at(r.state().reads(), target).filter(|&other| other != entity) {
        if own_summon(r.state(), entity, victim) {
            swap_places_resolve(r, entity, victim);
            return;
        }
        if !crate::sprint::is_sprinting(r.state(), entity) {
            r.push(
                Attack {
                    attacker: entity,
                    target: victim,
                }
                .into(),
            );
        }
        return;
    }
    let blocked = r
        .state()
        .select::<(&Position, &BlocksMovement)>()
        .iter()
        .any(|(pos, _)| (pos.x, pos.y) == target);
    if blocked {
        let mover = Subject::of(r.state().reads(), entity);
        r.beside()
            .log
            .push(format!("Something blocks {} way.", mover.possessive()));
        return;
    }
    if stumbles_resolve(r, stumble_bp) {
        if crate::ai::in_view(&r.state().sight(), entity) {
            let line = Subject::of(r.state().reads(), entity).sentence("stumble", "");
            r.beside().log.push(line);
        }
        effect::unbalance_resolve(r, entity);
        return;
    }
    relocate(r, entity, target, fx::Moved::Step);
    r.give(entity, crate::entity::Strode { at: r.state().now });
    if r.state().map.get(target.0, target.1) == Some(&Tile::Rubble) {
        effect::unbalance_resolve(r, entity);
    }
    if entity == r.state().player {
        r.push(Command::FindItems(entity));
    }
}

/// Whether a step stumbles: the one roll, on the combat stream, only for a
/// step a part (`Stumbles`, on a fleer) gave a chance, so every other seeded
/// world is unchanged.
fn stumbles_resolve(r: &mut Resolve<'_>, chance_bp: Option<u32>) -> bool {
    let Some(chance) = chance_bp else {
        return false;
    };
    r.beside().rngs.combat.random_range(0..effect::BASIS_POINTS) < u64::from(chance)
}

/// Announces each floor item under `finder` the first time they stand on it.
pub(super) fn find_items(state: &mut GameState, finder: Entity) {
    let new: Vec<Entity> = floor_items_under(state, finder)
        .into_iter()
        .filter(|&item| {
            !state
                .entity(item)
                .is_some_and(|view| view.satisfies::<&Found>())
        })
        .collect();
    for item in new {
        let what = Subject::of(state.reads(), item);
        let message = Subject::of(state.reads(), finder).sentence("find", what.noun());
        state.log.push(message);
        state.give(item, Found);
    }
}

/// The floor items on `entity`'s tile, in spawn order.
pub(crate) fn floor_items_under(state: &GameState, entity: Entity) -> Vec<Entity> {
    let Some(at) = state.part::<Position>(entity).map(|pos| *pos) else {
        return Vec::new();
    };
    // `select` yields in `SpawnSeq` order.
    state
        .select::<(Entity, &Position, &Item)>()
        .iter()
        .filter(|&(item, pos, _)| *pos == at && item != entity)
        .map(|(item, ..)| item)
        .collect()
}

pub(crate) fn pick_up(r: &mut Resolve<'_>, actor: Entity) {
    for item in floor_items_under(r.state(), actor) {
        r.forget::<Position>(item);
        if ammo::stow_found(r, actor, item) {
            continue;
        }
        let what = Subject::of(r.state().reads(), item);
        let message =
            Subject::of(r.state().reads(), actor).sentence("pick", &format!("up {}", what.noun()));
        r.beside().log.push(message);
        // What camp keeps and the bench works: a material, the first thing worth the walk home.
        if actor == r.state().player
            && r.state()
                .entity(item)
                .is_some_and(|view| view.satisfies::<&crate::entity::Material>())
        {
            let fresh = crate::hint::fresh(r.state(), crate::hint::Trigger::ItemToBank);
            let beside = r.beside();
            crate::hint::keep(beside.log, beside.kept, fresh);
        }
        r.stow(actor, item);
        // Carried things are inert, so the cache's part cannot hear this: the Do pushes
        // the follow-up itself (one verb, its own Attempt and Done).
        if r.state()
            .entity(item)
            .is_some_and(|view| view.satisfies::<&crate::entity::Offered>())
        {
            r.push(crate::cache::Forfeit { actor, item }.into());
        }
    }
}

pub(crate) fn drop_item(r: &mut Resolve<'_>, actor: Entity, item: Entity) {
    let carried = holding::carried(r.state().reads(), actor).contains(&item);
    let at = r.state().part::<Position>(actor).map(|pos| *pos);
    let (true, Some(at)) = (carried, at) else {
        let message = Subject::of(r.state().reads(), actor).sentence("do", "not carry that");
        r.beside().log.push(message);
        return;
    };
    r.unstow(actor, item);
    // It lands where its dropper stands, so it counts as found; the player's
    // own drop is also left, so auto-explore never takes it back.
    r.give_all(item, (at, Found));
    if actor == r.state().player {
        r.give(item, crate::entity::Left);
    }
    let what = Subject::of(r.state().reads(), item);
    let message = Subject::of(r.state().reads(), actor).sentence("drop", what.noun());
    r.beside().log.push(message);
}
