//! The floor bot (docs/plans/floor-bot.md): a build played through real dungeon floors, from camp
//! down the stairs, exploring and fighting what it meets with its policy until it dies or reaches
//! the depth asked for. It is the naive player of the GDD's Fights: it never retreats or rests
//! on purpose, so what it reports is what bumping gets you.

use std::collections::BTreeMap;

use hecs::Entity;
use serde::{Deserialize, Serialize};

use super::{Act, Build, Level, Tactic, command, dress, health, max_health, named, position};
use crate::blueprint::Blueprints;
use crate::command::Command;
use crate::command::{Move, Wait};
use crate::dive::Place;
use crate::entity::{Dead, Learner, Name, Position, Skills};
use crate::explore::{ExploreItems, explore_step, explore_step_past, travel_step};
use crate::fx::{self, Fx};
use crate::input::{Dir, PlayerAction};
use crate::map::Tile;
use crate::rest::{rest_refusal, rest_step};
use crate::state::GameState;
use crate::time::{self, take_turn};
use crate::view::DeathView;

/// Player turns after which a floor is given up as stuck.
const TURNS_PER_FLOOR: u32 = 2000;
/// Turns spent on one foe without a blow given (an enemy across a chasm,
/// one kiting out of reach) after which the bot leaves it be and explores
/// on, as a person would.
const FRUITLESS: u32 = 30;
/// Steps the bot may take in camp to reach the dungeon's entrance.
pub(super) const CAMP_STEPS: u32 = 500;

/// A dive to play, as written in `bench/dives.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dive {
    pub name: String,
    /// The dungeon's key (`data/dungeons/<Key>.ron`).
    pub dungeon: String,
    /// The phase waited for at camp first; the starting one if absent.
    #[serde(default)]
    pub phase: Option<String>,
    /// How many floors to play before calling it done.
    #[serde(default = "default_floors")]
    pub floors: u32,
}

fn default_floors() -> u32 {
    6
}

/// One dive, floor by floor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiveRun {
    /// XP by skill name as the dive began, for the levels it reaches.
    pub start: BTreeMap<String, u32>,
    pub floors: Vec<FloorRun>,
    pub ended: End,
}

/// Why a dive stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// It played every floor asked for.
    Depth,
    /// The build died, on the last floor listed.
    Died,
    /// The last floor listed could not be finished.
    Stuck,
    /// It explored the dungeon's bottom, where no stairs lead down.
    Bottom,
}

/// One fight: its length in keypresses and the health it cost (0 if healed).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fight {
    pub keys: u32,
    pub hp_lost: u32,
}

/// What one floor cost and gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FloorRun {
    /// Every action the player took.
    pub turns: u32,
    /// What a person would press: a run of explore steps is one.
    pub keypresses: u32,
    pub ticks: u64,
    /// XP gained, by skill name.
    pub xp: BTreeMap<String, u32>,
    /// Health on arriving less health on leaving: what resting didn't make
    /// up for.
    pub hp_lost: u32,
    /// Health on leaving the floor (0 on a death).
    pub hp_left: u32,
    /// Maximum health on leaving the floor: what a fight's cost is a share of.
    pub max_hp: u32,
    /// What it died to: the nearest enemy in view at the end, or "unseen".
    pub died_to: Option<String>,
    /// Turns spent resting.
    pub rested: u32,
    /// Each fight's length in keypresses: from an enemy coming into view to
    /// none being in view.
    pub fights: Vec<Fight>,
    /// The lowest health seen on the floor (0 on a death).
    pub hp_low: u32,
    /// Of the fights that were won (ended with no enemy in view, the build
    /// alive and a foe dead in it), the turns spent on each action kind.
    /// A kind is `bump`, `step back`, `approach`, `wait`, `shot`, or a technique's or spell's
    /// name (docs/plans/turn-feel.md, Decisions).
    pub won: Vec<BTreeMap<String, u32>>,
    /// Materials carried on leaving: what the dive would bank so far.
    pub materials: u32,
    /// Times the bot began to flee on the floor (`Tactic::Flee`).
    pub flees: u32,
    /// Free blows the bot's own steps out of reach gave a foe: a flee step taken with an
    /// untripped foe beside it (docs/plans/opportunity.md).
    pub provoked: u32,
    /// Steps taken inside explore and travel runs (docs/plans/longer-floors.md, walk).
    pub walked: u32,
    /// Explore and travel runs begun: each one a stop when it ends.
    pub stops: u32,
    /// Sparks the player's meter fired on the floor (docs/plans/sparks.md).
    pub sparks: u32,
}

impl FloorRun {
    pub fn xp_total(&self) -> u32 {
        self.xp.values().sum()
    }
}

/// `build` played through `dive` on `seed`: a new game in camp, walked to the
/// dungeon's entrance, the phase waited for, then floor after floor.
///
/// `frozen` removes `Learner` after dressing, as the dolls run: the same build, level and seed
/// as a twin that never grows, so its floors' pressure is the world's rise alone
/// (docs/plans/balance-stats.md, Decisions).
pub fn dive(
    blueprints: &Blueprints,
    (build, level): (&Build, Level),
    dive: &Dive,
    seed: u64,
    frozen: bool,
) -> Result<DiveRun, String> {
    dive_death(blueprints, (build, level), dive, seed, frozen).map(|(run, _)| run)
}

/// `dive`, and how the build died if it did (what the telling's proof reads:
/// docs/plans/telling.md, Proof).
pub fn dive_death(
    blueprints: &Blueprints,
    (build, level): (&Build, Level),
    dive: &Dive,
    seed: u64,
    frozen: bool,
) -> Result<(DiveRun, Option<DeathView>), String> {
    let mut state = begin(blueprints, (build, level), dive, seed, frozen)?;
    let run = play(&mut state, build, dive.floors);
    Ok((run, state.death().clone()))
}

/// The game as a dive starts it: the build dressed and standing on the dungeon's first floor.
fn begin(
    blueprints: &Blueprints,
    (build, level): (&Build, Level),
    dive: &Dive,
    seed: u64,
    frozen: bool,
) -> Result<GameState, String> {
    let mut state = crate::start::new_as(seed, blueprints.clone(), build.origin.as_deref())
        .map_err(|err| format!("{}: {err}", build.name))?;
    dress(&mut state, build, level)?;
    if frozen {
        state.forget::<Learner>(state.player());
    }
    state.explore_items = ExploreItems::PickUp;
    if let Some(phase) = &dive.phase {
        wait_for(&mut state, phase).map_err(|err| format!("{}: {err}", dive.name))?;
    }
    enter(&mut state, &dive.dungeon).map_err(|err| format!("{}: {err}", dive.name))?;
    Ok(state)
}

fn wait_for(state: &mut GameState, phase: &str) -> Result<(), String> {
    state.lift_first_dive();
    // The bot sets the sky it measures; a person's phase turns on coming home.
    if !crate::phase::list(&state.blueprints)
        .iter()
        .any(|known| known.key == phase)
    {
        return Err(format!("unknown phase {phase:?}"));
    }
    state.phase = phase.to_string();
    Ok(())
}

/// Walks from wherever the player stands in camp to `dungeon`'s entrance and
/// takes it, exploring camp when the way is not yet known.
pub(crate) fn enter(state: &mut GameState, dungeon: &str) -> Result<(), String> {
    enter_at(state, dungeon, 1)
}

/// `enter`, starting the dive on `start`: floor 1 or a landing the player holds there.
pub(super) fn enter_at(state: &mut GameState, dungeon: &str, start: u32) -> Result<(), String> {
    // The bot is no newcomer: the first dive's fix is for a person's first character.
    state.lift_first_dive();
    let Some(entrance) = crate::camp::camp(&state.blueprints).and_then(|camp| {
        camp.entrances
            .iter()
            .find(|(_, key)| key == dungeon)
            .map(|&(at, _)| at)
    }) else {
        return Err(format!("camp has no entrance to {dungeon:?}"));
    };
    for _ in 0..CAMP_STEPS {
        if position(state, state.player()) == Some(entrance) {
            take_turn(state, PlayerAction::Start(start));
            return match state.place {
                Place::Floor { .. } => Ok(()),
                Place::Camp => Err(format!("the entrance to {dungeon:?} did not lead down")),
            };
        }
        let before = state.now;
        // A first pass that stopped with only nooks left is pressed again,
        // since the entrance may lie in one.
        if !travel_step(state, entrance)
            && state.now == before
            && !explore_step(state)
            && !explore_step(state)
        {
            break;
        }
    }
    Err(format!("could not reach the entrance to {dungeon:?}"))
}

/// The bot's floors, from the one the player stands on.
pub(super) fn play(state: &mut GameState, build: &Build, floors: u32) -> DiveRun {
    let mut run = DiveRun {
        start: xp(state),
        floors: Vec::new(),
        ended: End::Depth,
    };
    for played in 1..=floors {
        let (floor, end) = floor(state, build);
        run.floors.push(floor);
        if let Some(end) = end {
            run.ended = end;
            break;
        }
        if played < floors {
            take_turn(state, PlayerAction::Descend);
        }
    }
    run
}

/// One floor, played until the bot stands on the stairs down with nowhere
/// left to explore (`None`), or dies or gets stuck.
pub(super) fn floor(state: &mut GameState, build: &Build) -> (FloorRun, Option<End>) {
    let player = state.player();
    let start = state.now;
    let xp_before = xp(state);
    let sparks_before = sparks(state);
    let hp_before = health(state, player);
    let mut run = FloorRun::default();
    let (mut exploring, mut resting, mut fight) = (false, false, None::<u32>);
    // Whether the open fight is being fled (`Tactic::Flee`); a flee counts once.
    let mut fleeing = false;
    // The kinds of the open fight's turns, and whether a foe has died in it.
    let (mut kinds, mut killed) = (BTreeMap::<String, u32>::new(), false);
    // Foes given up on, and turns on the current one without a blow given.
    let (mut ignored, mut fruitless): (Vec<Entity>, (Option<Entity>, u32)) =
        (Vec::new(), (None, 0));
    // Health when the open fight began, and the lowest seen on the floor.
    let mut fight_hp = hp_before;
    let mut low = hp_before;
    let end = loop {
        if state.fate.over {
            break Some(End::Died);
        }
        let hp = health(state, player);
        low = low.min(hp);
        if run.turns >= TURNS_PER_FLOOR {
            break Some(End::Stuck);
        }
        let before = state.now;
        if let Some(target) = nearest_enemy(state, &ignored) {
            (exploring, resting) = (false, false);
            run.keypresses += 1;
            if fight.is_none() {
                fight_hp = hp;
            }
            *fight.get_or_insert(0) += 1;
            let kind = if let Some(kind) = flee(state, build, &mut run, &mut fleeing, target) {
                kind
            } else if retreat(state, build) {
                "step back".to_string()
            } else if close(state, build, target) {
                "close".to_string()
            } else {
                act(state, build, target).unwrap_or_else(|| {
                    time::submit(state, Command::from(Wait { actor: player }));
                    "wait".to_string()
                })
            };
            let ran = kind == "flee";
            *kinds.entry(kind).or_insert(0) += 1;
            let effects = fx::take_fx(state);
            killed |= effects
                .iter()
                .any(|effect| matches!(effect, Fx::Death { .. }));
            let engaged = effects.iter().any(|effect| {
                matches!(
                    effect,
                    Fx::Damage {
                        to_player: false,
                        ..
                    } | Fx::Outcome { .. }
                )
            });
            fruitless = match fruitless {
                // Running is no blow given, and no reason to give up on the foe.
                _ if ran => (None, 0),
                _ if engaged => (Some(target), 0),
                (Some(on), turns) if on == target => (Some(target), turns + 1),
                _ => (Some(target), 1),
            };
            if fruitless.1 >= FRUITLESS {
                ignored.push(target);
                fruitless = (None, 0);
            }
        } else {
            fleeing = false;
            if let Some(length) = fight.take() {
                end_fight(
                    &mut run,
                    Fight {
                        keys: length,
                        hp_lost: fight_hp.saturating_sub(hp),
                    },
                    std::mem::take(&mut kinds),
                    std::mem::take(&mut killed),
                );
            }
            // Below half health, a careful player rests to full before
            // exploring on, while the floor's budget lasts.
            if (resting || below_half(state)) && rest_refusal(state).is_none() {
                if !resting {
                    run.keypresses += 1;
                    (exploring, resting) = (false, true);
                }
                rest_step(state);
                run.rested += 1;
                run.turns += 1;
                continue;
            }
            resting = false;
            if let Some(to) = stairs_after_flees(state, build, &run) {
                if on_stairs_down(state) {
                    run.keypresses += 1;
                    break None;
                }
                if !exploring {
                    run.keypresses += 1;
                    run.stops += 1;
                    exploring = true;
                }
                travel_step(state, to);
                fx::take_fx(state);
                if state.now != before {
                    run.walked += 1;
                    run.turns += 1;
                    continue;
                }
            }
            if gather_missiles(state, build) {
                (exploring, resting) = (false, false);
                run.keypresses += 1;
                run.turns += 1;
                continue;
            }
            if equip_better(state, build) {
                (exploring, resting) = (false, false);
                run.keypresses += 1;
                run.turns += 1;
                continue;
            }
            if craft(state, build) {
                (exploring, resting) = (false, false);
                run.keypresses += 1;
                run.turns += 1;
                continue;
            }
            if !exploring {
                run.keypresses += 1;
                run.stops += 1;
                exploring = true;
            }
            let going = explore_step_past(state, &ignored);
            fx::take_fx(state);
            if state.now != before {
                run.walked += 1;
            }
            if !going && state.now == before {
                if on_stairs_down(state) {
                    run.keypresses += 1;
                    break None;
                }
                break Some(if at_the_bottom(state) {
                    End::Bottom
                } else {
                    End::Stuck
                });
            }
        }
        if state.now != before {
            run.turns += 1;
        }
    };
    let hp_end = if state.fate.over {
        0
    } else {
        health(state, player)
    };
    low = low.min(hp_end);
    if let Some(length) = fight {
        run.fights.push(Fight {
            keys: length,
            hp_lost: fight_hp.saturating_sub(hp_end),
        });
    }
    run.hp_low = low;
    if end == Some(End::Died) {
        run.died_to = Some(
            nearest_enemy(state, &[])
                .and_then(|enemy| noun(state, enemy))
                .unwrap_or_else(|| "unseen".to_string()),
        );
    }
    run.ticks = state.now.since(start);
    run.xp = gained(state, &xp_before);
    run.sparks = sparks(state).saturating_sub(sparks_before);
    run.hp_left = if state.fate.over {
        0
    } else {
        health(state, player)
    };
    run.hp_lost = hp_before.saturating_sub(run.hp_left);
    run.max_hp = max_health(state, player);
    run.materials = materials(state);
    (run, end)
}

/// Makes the first of the build's recipes the player can now; whether it did.
fn craft(state: &mut GameState, build: &Build) -> bool {
    let player = state.player();
    let recipes = crate::base::craft::recipe_defs(&state.blueprints);
    let wanted: Vec<u32> = (0..)
        .zip(recipes)
        .filter(|(_, recipe)| build.crafts.contains(&recipe.name))
        .map(|(index, _)| index)
        .collect();
    wanted.into_iter().any(|recipe| {
        let inputs = [None; crate::craft::MAX_SLOTS];
        crate::craft::ready(state, player, recipe, inputs).is_ok()
            && time::submit(
                state,
                Command::from(crate::verbs::Craft {
                    actor: player,
                    recipe,
                    inputs,
                }),
            )
    })
}

/// Materials the player carries.
fn materials(state: &GameState) -> u32 {
    let carried = crate::holding::carried(state.reads(), state.player());
    let count = carried
        .into_iter()
        .filter(|&thing| {
            state
                .entity(thing)
                .is_some_and(|view| view.has::<crate::entity::Material>())
        })
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Hostiles this close make a group worth backing into a corridor for.
const GROUP_RANGE: i32 = 4;
/// Moves the careful bot will spend reaching a chokepoint.
const CHOKE_MOVES: i32 = 6;

/// Walkable neighbours of a tile, 8-way, whoever stands on them: how many
/// foes could ever stand beside it.
fn open_neighbours(state: &GameState, at: (i32, i32)) -> usize {
    Dir::ALL
        .into_iter()
        .filter(|dir| {
            let (dx, dy) = dir.delta();
            Tile::is_way(state.board.terrain.get(at.0 + dx, at.1 + dy))
        })
        .count()
}

/// The careful bot's step back to a chokepoint, if the build has the tactic and
/// the moment calls for it.
fn retreat(state: &mut GameState, build: &Build) -> bool {
    build.tactics.contains(&Tactic::Chokepoint) && to_chokepoint(state)
}

/// `Tactic::Chokepoint`: with two or more threatening hostiles within
/// `GROUP_RANGE` and a stand where they could surround it (more than two open
/// neighbours), takes one step toward the nearest tile within `CHOKE_MOVES`
/// moves with at most two open neighbours, by a path that never passes next
/// to a hostile. Whether it moved; `false` means fight as the naive bot.
fn to_chokepoint(state: &mut GameState) -> bool {
    let player = state.player();
    let Some(from) = position(state, player) else {
        return false;
    };
    let here = Position {
        x: from.0,
        y: from.1,
    };
    let mut hostiles: Vec<(i32, i32)> = Vec::new();
    {
        let mut query = state.select::<(Entity, &Position)>().without::<&Dead>();
        for (entity, pos) in query.iter() {
            if state.board.memory.visible.get(pos.x, pos.y) == Some(&true)
                && crate::ranged::distance(from, (pos.x, pos.y)) <= GROUP_RANGE
                && crate::side::enemies(state.reads(), player, entity)
                && crate::ai::threatens(state, entity, here)
            {
                hostiles.push((pos.x, pos.y));
            }
        }
    }
    if hostiles.len() < 2 || open_neighbours(state, from) <= 2 {
        return false;
    }
    let next_to_hostile = |at: (i32, i32)| {
        hostiles
            .iter()
            .any(|&foe| crate::ranged::distance(at, foe) <= 1)
    };
    // Breadth-first over steps, remembering the first step of each path.
    let mut seen = vec![from];
    let mut frontier: Vec<((i32, i32), Dir)> = Vec::new();
    let mut layer: Vec<((i32, i32), Option<Dir>)> = vec![(from, None)];
    for _ in 0..CHOKE_MOVES {
        frontier.clear();
        for &(at, first) in &layer {
            for dir in Dir::ALL {
                let (dx, dy) = dir.delta();
                let to = (at.0 + dx, at.1 + dy);
                if seen.contains(&to)
                    || next_to_hostile(to)
                    || !crate::ai::passable(state, player, Position { x: to.0, y: to.1 })
                {
                    continue;
                }
                seen.push(to);
                let first = first.unwrap_or(dir);
                if open_neighbours(state, to) <= 2 {
                    return time::submit(
                        state,
                        Command::from(Move {
                            actor: player,
                            dir: first,
                        }),
                    );
                }
                frontier.push((to, first));
            }
        }
        layer = frontier
            .iter()
            .map(|&(at, first)| (at, Some(first)))
            .collect();
    }
    false
}

/// An armour piece's weight, if it is one.
fn armour_of(state: &GameState, item: Entity) -> Option<i32> {
    state
        .part::<crate::damage_type::Armor>(item)
        .map(|armor| armor.weight())
}

/// A weapon's average blow (doubled, to stay whole), if it is one: the blueprint's, as the
/// doll rows are not at hand inside one dive.
fn weapon_of(state: &GameState, item: Entity) -> Option<i32> {
    state
        .part::<crate::entity::Weapon>(item)
        .map(|weapon| weapon.min + weapon.max)
}

/// `Tactic::Equip`: wears one carried armour piece that beats what its slot holds, or wields a
/// carried weapon of skills the build already trains that hits harder than the held one (never
/// displacing something that is not a weapon). One keypress. Whether it did.
fn equip_better(state: &mut GameState, build: &Build) -> bool {
    if !build.tactics.contains(&Tactic::Equip) {
        return false;
    }
    let player = state.player();
    let pack = crate::holding::carried(state.reads(), player);
    let pick = pack.into_iter().find(|&item| {
        let Ok((_, displaced)) = crate::equipment::plan_equip(state, player, item, None) else {
            return false;
        };
        if let Some(new) = armour_of(state, item) {
            return new > displaced.and_then(|old| armour_of(state, old)).unwrap_or(0);
        }
        let Some(new) = weapon_of(state, item) else {
            return false;
        };
        let trained = state
            .part::<crate::entity::Trains>(item)
            .is_some_and(|trains| {
                !trains.0.is_empty()
                    && trains
                        .0
                        .iter()
                        .all(|&skill| crate::skill::xp(state.reads(), player, skill) > 0)
            });
        trained && displaced.is_none_or(|old| weapon_of(state, old).is_some_and(|held| new > held))
    });
    let Some(item) = pick else {
        return false;
    };
    time::submit(
        state,
        Command::from(crate::verbs::Equip {
            actor: player,
            item,
            part: None,
        }),
    );
    !crate::holding::carried(state.reads(), player).contains(&item)
}

/// `Tactic::Close`: against a ranged foe out of reach, sprints when stamina allows and takes one
/// step nearer, preferring a tile its line to the foe does not cross (a boulder or a wall on the
/// way). Walks on a sprint only while such a foe is out of reach. Whether it moved; `false`
/// means act as the naive bot.
fn close(state: &mut GameState, build: &Build, target: Entity) -> bool {
    if !build.tactics.contains(&Tactic::Close) {
        return false;
    }
    let player = state.player();
    let (Some(from), Some(foe)) = (position(state, player), position(state, target)) else {
        return false;
    };
    let here = crate::ranged::distance(from, foe);
    let sprinting = crate::sprint::is_sprinting(state, player);
    if here <= 1 || !crate::ai::ranged_foe(state, target) {
        if sprinting {
            take_turn(state, PlayerAction::Sprint);
        }
        return false;
    }
    if !sprinting && crate::sprint::refusal(state, player).is_none() {
        take_turn(state, PlayerAction::Sprint);
    }
    let mut best: Option<((bool, i32), Dir)> = None;
    for dir in Dir::ALL {
        let (dx, dy) = dir.delta();
        let to = (from.0 + dx, from.1 + dy);
        let nearer = crate::ranged::distance(to, foe);
        if nearer >= here || !crate::ai::passable(state, player, Position { x: to.0, y: to.1 }) {
            continue;
        }
        let covered = crate::ranged::in_cover(state, foe, to)
            || !crate::ranged::flight(state, target, foe, to, here + 1)
                .path
                .contains(&to);
        let key = (!covered, nearer);
        if best.is_none_or(|(held, _)| key < held) {
            best = Some((key, dir));
        }
    }
    let Some((_, dir)) = best else {
        return false;
    };
    time::submit(state, Command::from(Move { actor: player, dir }))
}

/// Health, as a percentage of the maximum, at or below which `Tactic::Flee` runs (tuned in
/// docs/plans/bot-bracket.md).
pub const FLEE_AT: u32 = 35;
/// Flees on a floor after which the bot walks to the stairs down, if known, and descends.
pub const FLEES_PER_FLOOR: u32 = 3;

/// `Tactic::Flee`: in a fight at or below `FLEE_AT` health, first makes the adjacent foe an
/// opening with an action of the policy that does (a trip, a push kick) when one is ready, then
/// steps along the shortest path to a seen tile no threatening hostile can see, preferring a first
/// step that leaves every foe's reach. A step that cannot is a free blow, counted in
/// `FloorRun.provoked`. The fight branch rests once nothing is in view. Returns the action kind
/// taken, `None` to fight as usual.
fn flee(
    state: &mut GameState,
    build: &Build,
    run: &mut FloorRun,
    fleeing: &mut bool,
    target: Entity,
) -> Option<String> {
    if !build.tactics.contains(&Tactic::Flee) {
        return None;
    }
    let player = state.player();
    let (hp, max) = (health(state, player), max_health(state, player));
    if !*fleeing && hp * 100 > FLEE_AT * max {
        return None;
    }
    let from = position(state, player)?;
    let here = Position {
        x: from.0,
        y: from.1,
    };
    let mut foes: Vec<(Entity, (i32, i32))> = Vec::new();
    {
        let mut query = state.select::<(Entity, &Position)>().without::<&Dead>();
        for (entity, pos) in query.iter() {
            if state.board.memory.visible.get(pos.x, pos.y) == Some(&true)
                && crate::side::enemies(state.reads(), player, entity)
                && crate::ai::threatens(state, entity, here)
            {
                foes.push((entity, (pos.x, pos.y)));
            }
        }
    }
    if foes.is_empty() {
        return None;
    }
    // Hurt and beside the foe: an opening first, the clean way out.
    let beside = |foes: &[(Entity, (i32, i32))]| {
        foes.iter()
            .any(|&(_, at)| crate::ranged::distance(from, at) <= 1)
    };
    let untripped = beside(&foes)
        && position(state, target).is_some_and(|at| crate::ranged::distance(from, at) <= 1)
        && !crate::effect::is_open(state.reads(), target, state.now);
    if untripped {
        for act in &build.policy {
            if !makes_an_opening(state, act) {
                continue;
            }
            let Some(command) = command(state, act, target) else {
                continue;
            };
            let kind = kind(state, act, target);
            if time::submit(state, command) {
                if !*fleeing {
                    *fleeing = true;
                    run.flees += 1;
                }
                return Some(kind);
            }
        }
    }
    let seen_by: Vec<_> = foes
        .iter()
        .map(|&(_, at)| crate::fov::compute(&state.board.terrain, at, crate::fov::RADIUS))
        .collect();
    let dir = flee_step(state, from, &foes, &seen_by, true)
        .or_else(|| flee_step(state, from, &foes, &seen_by, false))?;
    let provoking = foes.iter().any(|&(foe, at)| {
        crate::ranged::distance(from, at) <= 1
            && !crate::effect::is_open(state.reads(), foe, state.now)
    });
    if !*fleeing {
        *fleeing = true;
        run.flees += 1;
    }
    if time::submit(state, Command::from(Move { actor: player, dir })) {
        if provoking {
            run.provoked += 1;
        }
        return Some("flee".to_string());
    }
    None
}

/// Whether `act` is a technique whose blow leaves its target an opening: a shove (a trip's
/// effect, a push kick's wall).
fn makes_an_opening(state: &GameState, act: &Act) -> bool {
    let (Act::Perform(name) | Act::Spend(name)) = act else {
        return false;
    };
    let Some(technique) = named(
        state,
        crate::technique::known(state.reads(), state.player()),
        name,
    ) else {
        return false;
    };
    state
        .part::<crate::entity::Technique>(technique)
        .is_some_and(|technique| {
            technique.riders.iter().any(|rider| match rider {
                crate::entity::Rider::Shove { .. } => true,
                crate::entity::Rider::Effect(id) => state
                    .blueprints
                    .by_id(*id)
                    .is_some_and(|blueprint| blueprint.is_opening()),
            })
        })
}

/// The first step of the shortest path over seen open ground from `from` to the nearest tile
/// none of `seen_by` (each foe's field of view) covers. With `clear`, a path whose every tile
/// is out of every foe's reach, so the step gives no free blow.
fn flee_step(
    state: &GameState,
    from: (i32, i32),
    foes: &[(Entity, (i32, i32))],
    seen_by: &[crate::map::Grid<bool>],
    clear: bool,
) -> Option<Dir> {
    let player = state.player();
    let hidden = |at: (i32, i32)| {
        seen_by
            .iter()
            .all(|view| view.get(at.0, at.1) != Some(&true))
    };
    let reachable = |at: (i32, i32)| {
        state.board.memory.seen.get(at.0, at.1) == Some(&true)
            && crate::ai::passable(state, player, Position { x: at.0, y: at.1 })
            && !(clear
                && foes
                    .iter()
                    .any(|&(_, foe)| crate::ranged::distance(at, foe) <= 1))
    };
    let mut seen = vec![from];
    let mut layer: Vec<((i32, i32), Option<Dir>)> = vec![(from, None)];
    while !layer.is_empty() {
        let mut next = Vec::new();
        for &(at, first) in &layer {
            for dir in Dir::ALL {
                let (dx, dy) = dir.delta();
                let to = (at.0 + dx, at.1 + dy);
                if seen.contains(&to) || !reachable(to) {
                    continue;
                }
                seen.push(to);
                let first = first.unwrap_or(dir);
                if hidden(to) {
                    return Some(first);
                }
                next.push((to, Some(first)));
            }
        }
        layer = next;
    }
    None
}

/// The stairs down, if the bot has fled `FLEES_PER_FLOOR` times on this floor and has seen
/// them: where to walk instead of exploring on.
fn stairs_after_flees(state: &GameState, build: &Build, run: &FloorRun) -> Option<(i32, i32)> {
    if !build.tactics.contains(&Tactic::Flee) || run.flees < FLEES_PER_FLOOR {
        return None;
    }
    (0..state.board.terrain.height).find_map(|y| {
        (0..state.board.terrain.width).find_map(|x| {
            (state.board.memory.seen.get(x, y) == Some(&true)
                && state.board.terrain.get(x, y) == Some(&Tile::StairsDown))
            .then_some((x, y))
        })
    })
}

/// The first entry of the policy the game takes, at `target`.
/// Records a fight that ended with no enemy in view and the build alive: a won
/// fight only if a foe died in it.
fn end_fight(run: &mut FloorRun, fight: Fight, kinds: BTreeMap<String, u32>, killed: bool) {
    run.fights.push(fight);
    if killed {
        run.won.push(kinds);
    }
}

/// Missiles at or above which `Tactic::Ammo` shoots at any foe; below, only at ranged ones
/// (docs/plans/bot-bracket.md).
pub const KEEP_AMMO: usize = 6;

/// Missiles the player can still shoot: the nocked one, loose ones, and each quiver's.
fn missiles(state: &GameState) -> usize {
    let reads = state.reads();
    let player = state.player();
    let nocked = crate::ammo::wielded_launcher(reads, player)
        .and_then(|(launcher, _)| crate::ammo::nocked(reads, launcher))
        .is_some();
    let held = crate::holding::carried(reads, player)
        .into_iter()
        .chain(crate::holding::attached(reads, player))
        .map(|item| {
            if state.part::<crate::entity::Quiver>(item).is_some() {
                crate::ammo::stored(reads, item)
            } else {
                usize::from(state.part::<crate::entity::Ammo>(item).is_some())
            }
        })
        .sum::<usize>();
    usize::from(nocked) + held
}

/// `Tactic::Ammo`: whether a shot at `target` is held back. Inside a foe's reach it provokes, so
/// the bot bumps; with few missiles left it keeps them for ranged foes.
fn keeps_the_shot(state: &GameState, build: &Build, act: &Act, target: Entity) -> bool {
    if !build.tactics.contains(&Tactic::Ammo) || *act != Act::Fire {
        return false;
    }
    let (Some(from), Some(at)) = (position(state, state.player()), position(state, target)) else {
        return false;
    };
    crate::ranged::distance(from, at) <= 1
        || (missiles(state) < KEEP_AMMO && !crate::ai::ranged_foe(state, target))
}

/// `Tactic::Ammo`: after a fight, walks to a missile that landed in view and picks it up.
/// Whether it took a turn.
fn gather_missiles(state: &mut GameState, build: &Build) -> bool {
    if !build.tactics.contains(&Tactic::Ammo) {
        return false;
    }
    let Some(from) = position(state, state.player()) else {
        return false;
    };
    let lying: Vec<(Entity, (i32, i32))> = state
        .select::<(Entity, &Position, &crate::entity::Ammo)>()
        .without::<&crate::entity::Left>()
        .iter()
        .filter(|&(_, pos, _)| state.board.memory.visible.get(pos.x, pos.y) == Some(&true))
        .map(|(entity, pos, _)| (entity, (pos.x, pos.y)))
        .collect();
    let Some(&(_, to)) = lying
        .iter()
        .min_by_key(|(_, at)| crate::ranged::distance(from, *at))
    else {
        return false;
    };
    let before = state.now;
    if to == from {
        take_turn(state, PlayerAction::PickUp);
        // What could not be taken is never walked back to.
        for (item, at) in lying {
            if at == from {
                state.give(item, crate::entity::Left);
            }
        }
    } else {
        travel_step(state, to);
    }
    fx::take_fx(state);
    state.now != before
}

/// The action kind of the entry that fired, `None` if none did.
fn act(state: &mut GameState, build: &Build, target: Entity) -> Option<String> {
    for act in &build.policy {
        if keeps_the_shot(state, build, act, target) {
            continue;
        }
        let Some(command) = command(state, act, target) else {
            continue;
        };
        // Adjacency is read before the command moves the player.
        let mut kind = kind(state, act, target);
        let knocks_back = kind == "bump"
            && matches!(
                crate::command::wielded_shape(state, state.player()),
                Some(crate::entity::Strikes::Back(_))
            );
        let before = position(state, target);
        if time::submit(state, command) {
            // A knock-back has no second victim to read beforehand: it is
            // counted when the target ended up elsewhere.
            if knocks_back && before != position(state, target) {
                kind = "shaped bump".to_string();
            }
            return Some(kind);
        }
    }
    None
}

/// What `act` is as an action kind: a bump is an attack only on an adjacent
/// foe, otherwise an approach.
fn kind(state: &GameState, act: &Act, target: Entity) -> String {
    match act {
        Act::Bump => {
            let adjacent = position(state, state.player())
                .zip(position(state, target))
                .is_some_and(|(from, at)| crate::ranged::distance(from, at) == 1);
            // Read from the weapon and who stands on its tiles, before the
            // bump: no counter in play.
            let shaped = adjacent
                && !crate::command::shaped_victims(state, state.player(), target).is_empty();
            match (adjacent, shaped) {
                (false, _) => "approach",
                (true, false) => "bump",
                (true, true) => "shaped bump",
            }
            .to_string()
        }
        Act::Perform(name) | Act::Spend(name) | Act::Cast(name) => name.clone(),
        Act::Fire => "shot".to_string(),
        Act::Draw { .. } => "draw".to_string(),
    }
}

/// The nearest living enemy in the player's view, but those `ignored`; the
/// first spawned on a tie.
fn nearest_enemy(state: &GameState, ignored: &[Entity]) -> Option<Entity> {
    let from = position(state, state.player())?;
    let mut query = state.select::<(Entity, &Position)>().without::<&Dead>();
    let mut enemies: Vec<(i32, crate::entity::SpawnSeq, Entity)> = query
        .iter()
        .filter(|&(entity, pos)| {
            !ignored.contains(&entity)
                && state.board.memory.visible.get(pos.x, pos.y) == Some(&true)
                && !crate::fov::hidden_in_grass(state, *pos)
                && crate::side::enemies(state.reads(), state.player(), entity)
                && crate::ai::threatens(
                    state,
                    entity,
                    Position {
                        x: from.0,
                        y: from.1,
                    },
                )
        })
        .filter_map(|(entity, pos)| {
            let seq = *state.part::<crate::entity::SpawnSeq>(entity)?;
            Some((crate::ranged::distance(from, (pos.x, pos.y)), seq, entity))
        })
        .collect();
    enemies.sort_by_key(|&(distance, seq, _)| (distance, seq));
    enemies.first().map(|&(_, _, entity)| entity)
}

fn below_half(state: &GameState) -> bool {
    state
        .part::<crate::entity::Health>(state.player())
        .is_some_and(|health| health.current * 2 < health.max)
}

fn at_the_bottom(state: &GameState) -> bool {
    match &state.place {
        Place::Floor { dungeon, floor, .. } => crate::dungeon::dungeon(&state.blueprints, dungeon)
            .is_some_and(|found| found.is_bottom(*floor)),
        Place::Camp => false,
    }
}

fn on_stairs_down(state: &GameState) -> bool {
    position(state, state.player())
        .is_some_and(|(x, y)| state.board.terrain.get(x, y) == Some(&Tile::StairsDown))
}

fn noun(state: &GameState, entity: Entity) -> Option<String> {
    state.part::<Name>(entity).map(|name| name.0.clone())
}

/// Sparks the player's meter has fired so far.
fn sparks(state: &GameState) -> u32 {
    state
        .part::<crate::entity::Spark>(state.player())
        .map_or(0, |spark| spark.fired)
}

fn xp(state: &GameState) -> BTreeMap<String, u32> {
    let Some(skills) = state.part::<Skills>(state.player()) else {
        return BTreeMap::new();
    };
    let book = state.blueprints.skills();
    skills
        .0
        .iter()
        .filter_map(|&(id, xp)| Some((book.get(id)?.name.clone(), xp)))
        .collect()
}

/// XP gained since `before`, by skill, leaving out skills that gained none.
fn gained(state: &GameState, before: &BTreeMap<String, u32>) -> BTreeMap<String, u32> {
    xp(state)
        .into_iter()
        .filter_map(|(name, now)| {
            let gain = now.saturating_sub(before.get(&name).copied().unwrap_or(0));
            (gain > 0).then_some((name, gain))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::testkit::Kit;

    use super::*;
    use crate::balance::Tier;
    use crate::entity::Health;

    fn data() -> Blueprints {
        crate::testkit::blueprints()
    }

    fn bumper() -> Build {
        Build {
            name: "bumper".into(),
            note: String::new(),
            extends: None,
            origin: Some("PitFighter".into()),
            skills: BTreeMap::new(),
            stats: None,
            equipment: None,
            techniques: vec![],
            spells: vec![],
            style: None,
            policy: vec![Act::Bump],
            crafts: Vec::new(),
            tactics: Vec::new(),
            after: None,
            tier: crate::balance::Tier::Naive,
        }
    }

    fn caves(floors: u32) -> Dive {
        Dive {
            name: "caves".into(),
            dungeon: "Caves".into(),
            phase: None,
            floors,
        }
    }

    /// The game as `dive` leaves it on the first floor, before playing.
    fn on_the_first_floor(build: &Build, seed: u64) -> GameState {
        begin(&data(), (build, Level::Start), &caves(1), seed, false).unwrap()
    }

    fn despawn_enemies(state: &mut GameState) {
        let player = state.player();
        let enemies: Vec<Entity> = state
            .select::<(Entity, &Position)>()
            .iter()
            .map(|(entity, _)| entity)
            .filter(|&entity| crate::side::enemies(state.reads(), player, entity))
            .collect();
        for enemy in enemies {
            crate::holding::drop_with_holdings(state, enemy);
        }
    }

    /// A walled room (x 1..=8, y 1..=8) with a corridor leaving it east along y = 4,
    /// the player at (6, 4) and goblins at the given places.
    fn room_and_corridor(foes: &[(i32, i32)]) -> GameState {
        let mut state = on_the_first_floor(&bumper(), 1);
        lay_room(&mut state, foes);
        state
    }

    /// `room_and_corridor` with nothing else in it and the stairs down at the corridor's end: a
    /// whole floor in a dozen steps. What the bot does on a floor is asked here; a generated one
    /// takes hundreds of steps to give the same answer.
    fn small_floor(foes: &[(i32, i32)]) -> GameState {
        let mut state = on_the_first_floor(&bumper(), 1);
        clear(&mut state);
        lay_room(&mut state, foes);
        state.board.terrain.set(14, 4, Tile::StairsDown);
        state
    }

    /// Everything on the floor but the player, gone.
    fn clear(state: &mut GameState) {
        let player = state.player();
        let others: Vec<Entity> = state
            .select::<(Entity, &Position)>()
            .iter()
            .map(|(entity, _)| entity)
            .filter(|&entity| entity != player)
            .collect();
        for other in others {
            crate::holding::drop_with_holdings(state, other);
        }
    }

    fn lay_room(state: &mut GameState, foes: &[(i32, i32)]) {
        despawn_enemies(state);
        for y in 0..state.board.terrain.height {
            for x in 0..state.board.terrain.width {
                state.board.terrain.set(x, y, Tile::Wall);
            }
        }
        for y in 1..=8 {
            for x in 1..=8 {
                state.board.terrain.set(x, y, Tile::Floor);
            }
        }
        for x in 9..=14 {
            state.board.terrain.set(x, 4, Tile::Floor);
        }
        let player = state.player();
        state.stand(player, (6, 4));
        for &(x, y) in foes {
            state
                .spawn(crate::spawn::Spawn::blueprint("Goblin").at(x, y))
                .unwrap();
        }
        crate::fov::update(state);
    }

    fn careful() -> Build {
        Build {
            tactics: vec![Tactic::Chokepoint],
            tier: crate::balance::Tier::Careful,
            ..bumper()
        }
    }

    #[test]
    fn a_careful_bot_backs_into_the_corridor_from_a_group() {
        let mut state = room_and_corridor(&[(3, 2), (3, 6)]);
        let build = careful();
        for _ in 0..4 {
            assert!(retreat(&mut state, &build));
        }
        assert_eq!(position(&state, state.player()), Some((10, 4)));
        assert!(!retreat(&mut state, &build), "it holds the corridor");
    }

    #[test]
    fn a_naive_bot_stays_where_it_is() {
        let mut state = room_and_corridor(&[(3, 2), (3, 6)]);
        assert!(!retreat(&mut state, &bumper()));
        assert_eq!(position(&state, state.player()), Some((6, 4)));
    }

    #[test]
    fn a_careful_bot_does_not_retreat_from_one_foe() {
        let mut state = room_and_corridor(&[(3, 2)]);
        assert!(!retreat(&mut state, &careful()));
        assert_eq!(position(&state, state.player()), Some((6, 4)));
    }

    fn competent() -> Build {
        Build {
            tactics: Tier::Competent.tactics(),
            tier: Tier::Competent,
            ..bumper()
        }
    }

    /// The room and corridor with every floor tile seen and the bot at a third of its health,
    /// goblin at the given place.
    fn hurt_beside_a_goblin(goblin: (i32, i32)) -> GameState {
        let mut state = room_and_corridor(&[goblin]);
        for y in 0..state.board.terrain.height {
            for x in 0..state.board.terrain.width {
                if state.board.terrain.get(x, y) == Some(&Tile::Floor) {
                    state.board.memory.seen.set(x, y, true);
                }
            }
        }
        let player = state.player();
        let max = state.part::<crate::entity::Health>(player).unwrap().max;
        state.give(
            player,
            crate::entity::Health {
                current: max * 30 / 100,
                max,
            },
        );
        state
    }

    #[test]
    fn a_hurt_competent_bot_leaves_its_foes_sight_and_counts_the_free_blow() {
        let mut state = hurt_beside_a_goblin((5, 4));
        let goblin = nearest_enemy(&state, &[]).unwrap();
        let mut run = FloorRun::default();
        let mut fleeing = false;
        let kind = flee(&mut state, &competent(), &mut run, &mut fleeing, goblin);
        assert_eq!(kind.as_deref(), Some("flee"));
        assert!(fleeing);
        assert_eq!((run.flees, run.provoked), (1, 1));
        let (x, _) = position(&state, state.player()).unwrap();
        assert_eq!(x, 7, "a step east, toward the corridor out of sight");
    }

    #[test]
    fn a_healthy_or_naive_bot_does_not_flee() {
        let mut state = hurt_beside_a_goblin((5, 4));
        let goblin = nearest_enemy(&state, &[]).unwrap();
        let mut run = FloorRun::default();
        assert_eq!(
            flee(&mut state, &careful(), &mut run, &mut false, goblin),
            None
        );
        let player = state.player();
        let max = state.part::<crate::entity::Health>(player).unwrap().max;
        state.give(player, crate::entity::Health { current: max, max });
        assert_eq!(
            flee(&mut state, &competent(), &mut run, &mut false, goblin),
            None
        );
    }

    #[test]
    fn a_hurt_bot_beside_a_goblin_trips_it_first_when_it_can() {
        let mut state = hurt_beside_a_goblin((5, 4));
        let player = state.player();
        state
            .spawn(crate::spawn::Spawn::blueprint("Trip").attached_to(player))
            .unwrap();
        let build = Build {
            policy: vec![Act::Perform("Trip".into()), Act::Bump],
            ..competent()
        };
        let goblin = nearest_enemy(&state, &[]).unwrap();
        let mut run = FloorRun::default();
        let kind = flee(&mut state, &build, &mut run, &mut false, goblin);
        assert_eq!(kind.as_deref(), Some("Trip"));
        assert_eq!(run.flees, 1);
        assert_eq!(run.provoked, 0, "the trip is no step");
        assert_eq!(position(&state, state.player()), Some((6, 4)));
    }

    #[test]
    fn after_three_flees_a_competent_bot_heads_for_known_stairs() {
        let mut state = hurt_beside_a_goblin((5, 4));
        despawn_enemies(&mut state);
        state.board.terrain.set(2, 2, Tile::StairsDown);
        state.board.memory.seen.set(2, 2, true);
        let mut run = FloorRun {
            flees: FLEES_PER_FLOOR - 1,
            ..FloorRun::default()
        };
        assert_eq!(stairs_after_flees(&state, &competent(), &run), None);
        run.flees = FLEES_PER_FLOOR;
        assert_eq!(stairs_after_flees(&state, &competent(), &run), Some((2, 2)));
        assert_eq!(stairs_after_flees(&state, &careful(), &run), None);
    }

    /// A carried piece for the feet slot, of the given armour.
    fn carry_boots(state: &mut GameState, armour: i32) -> Entity {
        let player = state.player();
        crate::testkit::thing("boots")
            .item()
            .fits(crate::entity::PartKind::Feet)
            .armor(armour)
            .carried_by(player)
            .make(state)
    }

    #[test]
    fn a_competent_bot_wears_the_better_armour_it_picked_up() {
        let mut state = room_and_corridor(&[]);
        let boots = carry_boots(&mut state, 50);
        assert!(
            !equip_better(&mut state, &bumper()),
            "a naive bot never does"
        );
        assert!(equip_better(&mut state, &competent()));
        let worn = crate::equipment::equipped(state.reads(), state.player());
        assert!(worn.iter().any(|&(item, _)| item == boots));
        assert!(
            !equip_better(&mut state, &competent()),
            "nothing left to wear"
        );
    }

    #[test]
    fn a_competent_bot_leaves_worse_armour_in_the_pack() {
        let mut state = room_and_corridor(&[]);
        let player = state.player();
        let good = carry_boots(&mut state, 50);
        assert!(equip_better(&mut state, &competent()));
        let poor = carry_boots(&mut state, 1);
        assert!(!equip_better(&mut state, &competent()));
        assert!(crate::holding::carried(state.reads(), player).contains(&poor));
        let worn = crate::equipment::equipped(state.reads(), player);
        assert!(worn.iter().any(|&(item, _)| item == good));
    }

    /// An archer at the west end of the row, a boulder two tiles before the bot.
    fn archer_across_a_boulder() -> (GameState, Entity) {
        let mut state = room_and_corridor(&[]);
        state.board.terrain.set(3, 4, Tile::Boulder);
        let player = state.player();
        state.stand(player, (5, 4));
        let archer = state
            .spawn(crate::spawn::Spawn::blueprint("GoblinArcher").at(1, 4))
            .unwrap();
        let quiver = crate::equipment::equipped(state.reads(), archer)
            .into_iter()
            .map(|(item, _)| item)
            .find(|&item| {
                state
                    .entity(item)
                    .is_some_and(|view| view.has::<crate::entity::Quiver>())
            })
            .unwrap();
        state
            .spawn(crate::spawn::Spawn::blueprint("Arrow").carried_by(quiver))
            .unwrap();
        crate::fov::update(&mut state);
        (state, archer)
    }

    /// The competent bot with a bow policy and `arrows` loose arrows in its pack, one goblin at
    /// the given place in the room.
    fn archer_with(arrows: usize, goblin: (i32, i32)) -> (GameState, Build, Entity) {
        let mut state = room_and_corridor(&[goblin]);
        let player = state.player();
        for _ in 0..arrows {
            state
                .spawn(crate::spawn::Spawn::blueprint("Arrow").carried_by(player))
                .unwrap();
        }
        let foe = nearest_enemy(&state, &[]).unwrap();
        let build = Build {
            policy: vec![Act::Fire, Act::Bump],
            ..competent()
        };
        (state, build, foe)
    }

    #[test]
    fn a_ranged_bot_inside_a_foes_reach_bumps_instead_of_shooting() {
        let (state, build, foe) = archer_with(20, (7, 4));
        assert!(keeps_the_shot(&state, &build, &Act::Fire, foe));
        assert!(!keeps_the_shot(&state, &build, &Act::Bump, foe));
    }

    #[test]
    fn a_ranged_bot_shoots_a_foe_at_range_while_it_has_arrows_to_spare() {
        let (state, build, foe) = archer_with(KEEP_AMMO, (2, 4));
        assert_eq!(missiles(&state), KEEP_AMMO);
        assert!(!keeps_the_shot(&state, &build, &Act::Fire, foe));
    }

    #[test]
    fn a_ranged_bot_with_few_arrows_does_not_shoot_a_melee_goblin() {
        let (state, build, foe) = archer_with(KEEP_AMMO - 1, (2, 4));
        assert!(keeps_the_shot(&state, &build, &Act::Fire, foe));
        let naive = Build {
            tactics: Vec::new(),
            tier: Tier::Naive,
            ..build
        };
        assert!(!keeps_the_shot(&state, &naive, &Act::Fire, foe));
    }

    #[test]
    fn after_a_fight_a_competent_bot_walks_to_a_landed_arrow_in_view() {
        let (mut state, build, _) = archer_with(0, (1, 1));
        despawn_enemies(&mut state);
        state
            .spawn(crate::spawn::Spawn::blueprint("Arrow").at(8, 4))
            .unwrap();
        crate::fov::update(&mut state);
        for _ in 0..6 {
            gather_missiles(&mut state, &build);
        }
        assert_eq!(position(&state, state.player()), Some((8, 4)));
        assert_eq!(missiles(&state), 1);
        assert!(!gather_missiles(&mut state, &build));
    }

    #[test]
    fn a_naive_bot_leaves_a_landed_arrow() {
        let (mut state, _, _) = archer_with(0, (1, 1));
        despawn_enemies(&mut state);
        state
            .spawn(crate::spawn::Spawn::blueprint("Arrow").at(8, 4))
            .unwrap();
        crate::fov::update(&mut state);
        assert!(!gather_missiles(&mut state, &bumper()));
    }

    #[test]
    fn a_competent_bot_closes_on_an_archer_from_behind_the_boulder() {
        let (mut state, archer) = archer_across_a_boulder();
        assert!(
            crate::ai::ranged_foe(&state, archer),
            "{:?}",
            crate::ranged::ready_fire(&state, archer).err()
        );
        assert!(close(&mut state, &competent(), archer));
        assert_eq!(position(&state, state.player()), Some((4, 4)));
    }

    #[test]
    fn a_naive_bot_does_not_close() {
        let (mut state, archer) = archer_across_a_boulder();
        assert!(!close(&mut state, &bumper(), archer));
        assert_eq!(position(&state, state.player()), Some((5, 4)));
    }

    /// Pairing builds by seed (balance-stats) holds only if the floors are the seed's.
    #[test]
    fn builds_of_different_origins_share_the_first_floor_of_a_seed() {
        let duelist = Build {
            origin: Some("Duelist".into()),
            ..bumper()
        };
        for seed in [3, 4] {
            let (a, b) = (
                on_the_first_floor(&bumper(), seed),
                on_the_first_floor(&duelist, seed),
            );
            assert_eq!(a.board.terrain, b.board.terrain, "seed {seed}");
        }
    }

    #[test]
    fn a_floor_is_played_the_same_from_the_same_state() {
        let played = || play(&mut small_floor(&[(2, 4), (3, 6)]), &bumper(), 1);
        assert_eq!(played(), played());
    }

    /// The frozen twin is compared with its build seed by seed (docs/plans/balance-stats.md): that
    /// holds only if the floors do not depend on who walks them, or on what they did there.
    #[test]
    fn a_build_and_its_frozen_twin_see_the_same_floors_of_a_seed() {
        let [grows, frozen] = [false, true].map(|frozen| {
            let dive = caves(2);
            let mut state = begin(&data(), (&bumper(), Level::Start), &dive, 5, frozen).unwrap();
            let first = state.board.terrain.clone();
            if frozen {
                // Turns the other never took: the streams of play move on.
                for _ in 0..5 {
                    take_turn(&mut state, PlayerAction::Wait);
                }
            }
            let stairs = (0..first.height)
                .flat_map(|y| (0..first.width).map(move |x| (x, y)))
                .find(|&(x, y)| first.get(x, y) == Some(&Tile::StairsDown))
                .unwrap();
            let player = state.player();
            state.stand(player, stairs);
            state.run(Command::from(crate::verbs::Descend(player)));
            assert!(matches!(state.place, Place::Floor { floor: 2, .. }));
            (first, state.board.terrain.clone())
        });
        assert_eq!(grows, frozen);
    }

    #[test]
    fn a_frozen_dive_gains_no_xp() {
        let mut state = begin(&data(), (&bumper(), Level::Start), &caves(1), 1, true).unwrap();
        clear(&mut state);
        lay_room(&mut state, &[(3, 4)]);
        let run = play(&mut state, &bumper(), 1);
        assert!(!run.floors[0].fights.is_empty(), "{run:?}");
        assert_eq!(run.floors[0].xp_total(), 0, "{run:?}");
    }

    #[test]
    fn the_bot_walks_from_camp_into_the_dungeon() {
        let state = on_the_first_floor(&bumper(), 1);
        assert!(
            matches!(&state.place, Place::Floor { dungeon, floor: 1, .. } if dungeon == "Caves")
        );
    }

    #[test]
    fn camp_is_explored_to_every_entrance() {
        let entrances: Vec<String> = crate::camp::camp(&data())
            .map(|camp| camp.entrances.iter().map(|(_, key)| key.clone()).collect())
            .unwrap_or_default();
        for seed in 1..=5 {
            for dungeon in &entrances {
                let mut state = crate::start::new_as(seed, data(), None).unwrap();
                assert_eq!(enter(&mut state, dungeon), Ok(()), "seed {seed}, {dungeon}");
            }
        }
    }

    #[test]
    fn with_no_enemies_the_bot_reaches_the_floor_asked_for() {
        let build = bumper();
        let mut state = small_floor(&[]);
        let run = play(&mut state, &build, 1);
        assert_eq!(run.ended, End::Depth);
        assert_eq!(run.floors.len(), 1);
        assert!(run.floors[0].fights.is_empty());
        assert!(run.floors[0].turns > 0 && run.floors[0].keypresses < run.floors[0].turns);
        state.run(Command::from(crate::verbs::Descend(state.player())));
        assert!(matches!(state.place, Place::Floor { floor: 2, .. }));
    }

    #[test]
    fn the_bot_fights_and_learns() {
        let run = play(&mut small_floor(&[(3, 4)]), &bumper(), 1);
        let fights: usize = run.floors.iter().map(|floor| floor.fights.len()).sum();
        assert!(fights > 0, "a goblin stands in the room: {run:?}");
        assert!(run.floors.iter().any(|floor| floor.xp_total() > 0));
        assert!(run.floors.iter().all(|floor| floor.max_hp > 0));
        for floor in &run.floors {
            // Not the sum against the floor's loss: walking on heals what a fight cost.
            let began = floor.hp_left + floor.hp_lost;
            assert!(
                floor
                    .fights
                    .iter()
                    .all(|fight| fight.hp_lost <= began - floor.hp_low),
                "a fight cost more than the lowest health shows: {floor:?}"
            );
            assert!(floor.hp_low <= floor.hp_left, "{floor:?}");
        }
    }

    #[test]
    fn a_bot_that_dies_ends_the_dive_there() {
        let build = bumper();
        let mut state = small_floor(&[(3, 3), (3, 4), (3, 5), (2, 4)]);
        let player = state.player();
        state.give(player, Health { current: 1, max: 1 });
        let run = play(&mut state, &build, 3);
        assert_eq!(run.ended, End::Died);
        assert_eq!(run.floors.len(), 1);
        assert_eq!(run.floors[0].hp_left, 0);
        assert!(run.floors[0].died_to.is_some());
        assert!(
            run.floors[0].won.len() < run.floors[0].fights.len(),
            "the fight the bot died in is not won: {run:?}"
        );
    }

    #[test]
    fn a_won_fight_counts_its_turns_by_action_kind() {
        let build = bumper();
        let mut state = room_and_corridor(&[(3, 4)]);
        let goblin = nearest_enemy(&state, &[]).unwrap();
        // One blow from dead, so it does not flee.
        state.give(goblin, Health { current: 1, max: 1 });
        let (run, _) = floor(&mut state, &build);
        // A goblin may flee out of view instead of dying: then it is not won.
        let killed = state.entity(goblin).is_none_or(|view| view.has::<Dead>());
        assert_eq!(run.won.len(), usize::from(killed), "{run:?}");
        let kinds = run
            .won
            .first()
            .unwrap_or_else(|| panic!("no goblin died: {run:?}"));
        assert_eq!(kinds.values().sum::<u32>(), run.fights[0].keys);
        assert!(kinds["approach"] >= 1 && kinds["bump"] >= 1, "{kinds:?}");
    }

    #[test]
    fn a_fight_with_no_death_is_not_won() {
        let mut run = FloorRun::default();
        let kinds = BTreeMap::from([("approach".to_string(), 2), ("bump".to_string(), 1)]);
        let fight = Fight {
            keys: 3,
            hp_lost: 0,
        };
        end_fight(&mut run, fight, kinds.clone(), false);
        assert_eq!(run.fights.iter().map(|f| f.keys).collect::<Vec<_>>(), [3]);
        assert!(run.won.is_empty(), "a foe fled or was given up on");
        end_fight(&mut run, fight, kinds.clone(), true);
        assert_eq!(run.won, [kinds]);
    }

    #[test]
    fn a_hurt_bot_rests_before_exploring_on() {
        let build = bumper();
        let mut state = small_floor(&[]);
        let player = state.player();
        let max = state.part::<Health>(player).unwrap().max;
        state.give(player, Health { current: 5, max });
        let run = play(&mut state, &build, 1);
        assert!(run.floors[0].rested > 0);
        let max = state.part::<Health>(state.player()).unwrap().max;
        assert_eq!(
            run.floors[0].hp_left,
            u32::try_from(max).unwrap(),
            "rested to full"
        );
    }

    #[test]
    fn a_bot_with_no_budget_left_explores_on() {
        let build = bumper();
        let mut state = small_floor(&[]);
        let player = state.player();
        let max = state.part::<Health>(player).unwrap().max;
        state.give(player, Health { current: 5, max });
        state.give(player, crate::entity::RestBudget { left: 0 });
        let run = play(&mut state, &build, 1);
        assert_eq!(run.floors[0].rested, 0);
        assert_eq!(run.floors[0].hp_left, 5);
    }

    #[test]
    fn a_bot_that_explores_the_bottom_ends_there() {
        let build = bumper();
        let mut state = small_floor(&[]);
        state.board.terrain.set(14, 4, Tile::Floor);
        let Place::Floor { dungeon, phase, .. } = state.place.clone() else {
            panic!("on a floor");
        };
        let bottom = crate::dungeon::dungeon(&state.blueprints, &dungeon)
            .unwrap()
            .floors;
        state.place = Place::Floor {
            dungeon,
            phase,
            dive: 1,
            floor: bottom,
        };
        let run = play(&mut state, &build, 3);
        assert_eq!(run.ended, End::Bottom);
        assert_eq!(run.floors.len(), 1);
    }

    #[test]
    fn a_floor_without_stairs_down_is_stuck() {
        let build = bumper();
        let mut state = small_floor(&[]);
        state.board.terrain.set(14, 4, Tile::Floor);
        let run = play(&mut state, &build, 2);
        assert_eq!(run.ended, End::Stuck);
        assert_eq!(run.floors.len(), 1);
    }
}
