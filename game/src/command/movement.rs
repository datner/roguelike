use hecs::Entity;
use rand::RngExt;

use crate::action::{Action, Asked, How, On, Reach, Verb};
use crate::ammo;
use crate::cost;
use crate::damage::Damage;
use crate::effect;
use crate::entity::{BlocksMovement, Dead, Found, Health, Item, Position, SpawnSeq, Summoned};
use crate::fx;
use crate::grammar::Subject;
use crate::holding;
use crate::input::Dir;
use crate::map::Tile;
use crate::state::GameState;
use crate::technique::creature_at;
use crate::verbs::Die;

use super::apply::spend_energy;
use super::attack::Attack;
use super::{Command, DamageCause};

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

pub(super) fn destination(state: &GameState, entity: Entity, dir: Dir) -> Option<(i32, i32)> {
    let (dx, dy) = dir.delta();
    let current = state.world.get::<&Position>(entity).ok()?;
    Some((current.x + dx, current.y + dy))
}

/// Off-map counts as wall; a closed door is not one (walking in opens it).
pub(super) fn is_wall(state: &GameState, (x, y): (i32, i32)) -> bool {
    !Tile::is_way(state.map.get(x, y))
}

/// Walking into a closed door opens it, and that is the move.
fn open_door(state: &mut GameState, entity: Entity, (x, y): (i32, i32)) {
    // Whoever stands beside the door and was hidden by it is the ambush: the
    // opener ends off balance for them to spend.
    let caught = !ambushers(state, entity, (x, y)).is_empty();
    state.map.set(x, y, Tile::DoorOpen);
    if crate::ai::in_view(&state.sight(), entity) || entity == state.player {
        let opener = Subject::of(&state.world, entity);
        state.log.push(opener.sentence("open", "the door"));
    }
    if caught {
        if crate::ai::in_view(&state.sight(), entity) || entity == state.player {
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

pub(super) fn log_wall_bump(state: &mut GameState, entity: Entity, (x, y): (i32, i32)) {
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
    let Some(from) = set_tile(state, entity, to) else {
        return;
    };
    fx::moved(state, entity, from, to, how);
}

/// Puts `entity` on tile `to` with no move to show: arriving on a new floor,
/// where there is no tile it came from.
pub(crate) fn place(state: &mut GameState, entity: Entity, to: (i32, i32)) {
    set_tile(state, entity, to);
}

/// The one writer of `Position` (the `position-owner` rule), so whatever
/// comes to index where things are has a single place to keep up to date.
/// Returns the tile it was on.
fn set_tile(state: &mut GameState, entity: Entity, to: (i32, i32)) -> Option<(i32, i32)> {
    let mut pos = state.world.get::<&mut Position>(entity).ok()?;
    let from = (pos.x, pos.y);
    (pos.x, pos.y) = to;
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
        if crate::ai::in_view(&state.sight(), entity) {
            let line = Subject::of(&state.world, entity).sentence("stumble", "");
            state.log.push(line);
        }
        effect::unbalance(state, entity);
        return;
    }

    relocate(state, entity, target, fx::Moved::Step);
    // When it last stepped: a shot drawn on the move is a snap shot.
    state.give(entity, crate::entity::Strode { at: state.now });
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
pub(super) fn find_items(state: &mut GameState, finder: Entity) {
    let new: Vec<Entity> = floor_items_under(state, finder)
        .into_iter()
        .filter(|&item| !state.world.satisfies::<&Found>(item))
        .collect();
    for item in new {
        let what = Subject::of(&state.world, item);
        let message = Subject::of(&state.world, finder).sentence("find", what.noun());
        state.log.push(message);
        state.give(item, Found);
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
        state.forget::<Position>(item);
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
    state.give_all(item, (at, Found));
    if actor == state.player {
        state.give(item, crate::entity::Left);
    }
    let what = Subject::of(&state.world, item);
    let message = Subject::of(&state.world, actor).sentence("drop", what.noun());
    state.log.push(message);
}
