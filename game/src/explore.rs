//! Auto-explore: the player's next step toward an unfound floor item, then
//! unexplored ground, then the stairs down, judged only from what the player knows.

use hecs::Entity;
use serde::{Deserialize, Serialize};

use crate::entity::{BlocksMovement, Dead, Dozing, Found, Item, Left, Noted, Position};
use crate::grammar::Subject;
use crate::input::{Dir, PlayerAction};
use crate::map::{Grid, Tile};
use crate::side;
use crate::state::GameState;
use crate::time::take_turn;

/// What auto-explore does when a step finds floor items.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExploreItems {
    /// Note them and keep going.
    #[default]
    Find,
    /// Stop on them, so the player decides.
    Stop,
    /// Pick them up (a turn) and keep going.
    PickUp,
}

impl ExploreItems {
    fn next(self) -> Self {
        match self {
            ExploreItems::Find => ExploreItems::Stop,
            ExploreItems::Stop => ExploreItems::PickUp,
            ExploreItems::PickUp => ExploreItems::Find,
        }
    }
}

/// Switches `state.explore_items` to the next setting and says so. Takes no
/// time.
pub fn cycle_explore_items(state: &mut GameState) {
    state.explore_items = state.explore_items.next();
    state.log.push(match state.explore_items {
        ExploreItems::Find => "Auto-explore will note items and walk on.",
        ExploreItems::Stop => "Auto-explore will stop at items.",
        ExploreItems::PickUp => "Auto-explore will pick items up.",
    });
}

/// Takes one auto-explore step as the player's turn and returns whether to
/// keep going. It stops without spending time when there is nowhere to go
/// (the log says why), after a step that didn't move, and, per
/// `state.explore_items`, after a step that found items.
pub fn explore_step(state: &mut GameState) -> bool {
    explore_step_past(state, &[])
}

/// `explore_step`, not stopping for the enemies in `ignored`: the balance
/// bench's bot, giving up on a foe it can't reach (across a chasm), explores
/// on as a person would by walking.
pub(crate) fn explore_step_past(state: &mut GameState, ignored: &[Entity]) -> bool {
    if state.game_over {
        return false;
    }
    let Some(before) = player_position(state) else {
        return false;
    };
    // Something lying under the player (a yield that fell here, a thing the
    // player stands on after a fight) is dealt with before walking on.
    if state.explore_items == ExploreItems::PickUp
        && visible_hostile_except(state, ignored).is_none()
        && take_what_lies_here(state, before)
    {
        return !state.game_over;
    }
    match next_step(state, before, ignored) {
        Ok(dir) => {
            let unfound = unfound_items(state);
            let noted = state.world.query::<&Noted>().iter().count();
            // A step that got nowhere (something unseen in the way) already
            // logged why; stopping keeps it from repeating forever.
            let progressed = step(state, before, dir);
            // A sleeper first seen on this step stops the run, once, so the
            // player reads that it is asleep before it walks round.
            if progressed && state.world.query::<&Noted>().iter().count() > noted {
                return false;
            }
            if state.explore_items == ExploreItems::PickUp {
                if progressed && let Some(here) = player_position(state) {
                    take_what_lies_here(state, here);
                }
                return progressed && !state.game_over;
            }
            if !progressed || unfound_items(state) == unfound {
                return progressed;
            }
            state.explore_items == ExploreItems::Find
        }
        Err(reason) => {
            state.log.push(reason);
            false
        }
    }
}

/// Takes one step toward the known tile `to` as the player's turn, along
/// the same known ground auto-explore walks, and returns whether to keep
/// going. It stops on arrival, after a step that didn't move, and without
/// spending time when an enemy is in view or there is no known way (the
/// log says why).
pub fn travel_step(state: &mut GameState, to: (i32, i32)) -> bool {
    if state.game_over {
        return false;
    }
    let Some(before) = player_position(state) else {
        return false;
    };
    if (before.x, before.y) == to {
        return false;
    }
    if let Some(hostile) = visible_hostile(state) {
        let reason = Subject::of(&state.world, hostile).sentence("be", "in view");
        state.log.push(reason);
        return false;
    }
    let Some(dir) = paths_from(state, before, true)
        .first
        .get(to.0, to.1)
        .copied()
        .flatten()
    else {
        let hearing = paths_from(state, before, false)
            .first
            .get(to.0, to.1)
            .copied()
            .flatten()
            .and_then(|_| sleeper_in_the_way(state, before));
        state.log.push(match hearing {
            Some(message) => message,
            None => "You know no way there.".to_string(),
        });
        return false;
    };
    step(state, before, dir) && player_position(state).is_some_and(|after| (after.x, after.y) != to)
}

/// Moves the player one step as their turn: whether it got anywhere, by
/// moving or by opening the door in the way (opening one is the move).
fn step(state: &mut GameState, before: Position, dir: Dir) -> bool {
    let (dx, dy) = dir.delta();
    let ahead = (before.x + dx, before.y + dy);
    let door = state.map.get(ahead.0, ahead.1) == Some(&Tile::Door);
    take_turn(state, PlayerAction::Move(dir));
    let opened = door && state.map.get(ahead.0, ahead.1) == Some(&Tile::DoorOpen);
    opened || player_position(state).is_some_and(|after| after != before)
}

/// Picks up what lies on `at` that the player has not left there (a turn),
/// then marks `Left` whatever is still there, so a thing that cannot be taken
/// is never walked back to. Whether it took a turn.
fn take_what_lies_here(state: &mut GameState, at: Position) -> bool {
    let lying = |state: &GameState| -> Vec<Entity> {
        state
            .world
            .query::<(Entity, &Position, &Item)>()
            .without::<&Left>()
            .iter()
            .filter(|&(_, pos, _)| *pos == at)
            .map(|(entity, ..)| entity)
            .collect()
    };
    if lying(state).is_empty() {
        return false;
    }
    take_turn(state, PlayerAction::PickUp);
    for item in lying(state) {
        let _ = state.world.insert_one(item, Left);
    }
    true
}

/// Floor items the player has not found yet.
fn unfound_items(state: &GameState) -> usize {
    state
        .world
        .query::<(&Position, &Item, Option<&Found>)>()
        .iter()
        .filter(|(_, _, found)| found.is_none())
        .count()
}

fn player_position(state: &GameState) -> Option<Position> {
    state
        .world
        .get::<&Position>(state.player)
        .ok()
        .map(|pos| *pos)
}

/// The first step of a shortest known path to the best target, or why
/// there is none.
fn next_step(state: &GameState, from: Position, ignored: &[Entity]) -> Result<Dir, String> {
    if let Some(hostile) = visible_hostile_except(state, ignored) {
        return Err(Subject::of(&state.world, hostile).sentence("be", "in view"));
    }
    // With `PickUp`, every remembered floor item not left is a target, found
    // or not (a yield seen falling and a landed missile are marked found).
    let pick_up = state.explore_items == ExploreItems::PickUp;
    let unfound: Vec<(i32, i32)> = state
        .world
        .query::<(&Position, &Item, Option<&Found>, Option<&Left>)>()
        .iter()
        .filter(|(pos, _, found, left)| {
            (if pick_up {
                left.is_none()
            } else {
                found.is_none()
            }) && state
                .remembered_items
                .get(pos.x, pos.y)
                .is_some_and(Option::is_some)
        })
        .map(|(pos, ..)| (pos.x, pos.y))
        .collect();
    let targets: [&dyn Fn((i32, i32)) -> bool; 3] = [
        &|at| unfound.contains(&at),
        &|at| is_frontier(state, at),
        &|(x, y)| state.map.get(x, y) == Some(&Tile::StairsDown),
    ];
    let find = |paths: &Paths| {
        targets.iter().find_map(|is_target| {
            paths
                .order
                .iter()
                .copied()
                .find(|&at| is_target(at))
                .and_then(|(x, y)| paths.first.get(x, y).copied().flatten())
        })
    };
    if let Some(dir) = find(&paths_from(state, from, true)) {
        return Ok(dir);
    }
    // Ground a sleeper hears across is walked round, never through: if that
    // is all that stands between here and somewhere to go, say so.
    if find(&paths_from(state, from, false)).is_some()
        && let Some(message) = sleeper_in_the_way(state, from)
    {
        return Err(message);
    }
    Err(
        if state.map.get(from.x, from.y) == Some(&Tile::StairsDown) {
            "Nothing left to find here; > goes deeper.".to_string()
        } else {
            "There is nowhere left to explore.".to_string()
        },
    )
}

/// "The goblin sleeps in the way.", of the sleeper in view nearest `from`.
fn sleeper_in_the_way(state: &GameState, from: Position) -> Option<String> {
    let (sleeper, ..) = crate::sleep::seen_sleepers(state, true)
        .into_iter()
        .min_by_key(|&(_, pos, _)| (pos.x - from.x).abs().max((pos.y - from.y).abs()))?;
    Some(Subject::of(&state.world, sleeper).sentence("sleep", "in the way"))
}

/// An enemy of the player in view that threatens them (`ai::threatens`):
/// hostiles and their summons, never the player's own, not one fleeing
/// from further off, and not one asleep (paths go round its hearing).
pub(crate) fn visible_hostile(state: &GameState) -> Option<Entity> {
    visible_hostile_except(state, &[])
}

fn visible_hostile_except(state: &GameState, ignored: &[Entity]) -> Option<Entity> {
    state
        .world
        .query::<(Entity, &Position)>()
        .without::<&Dead>()
        .iter()
        .find(|&(entity, pos)| {
            !ignored.contains(&entity)
                && !state.world.satisfies::<&Dozing>(entity)
                && flag(&state.visible, pos.x, pos.y)
                && !crate::fov::hidden_in_grass(state, *pos)
                && side::enemies(&state.world, state.player, entity)
                && player_position(state).is_some_and(|me| crate::ai::threatens(state, entity, me))
        })
        .map(|(entity, _)| entity)
}

/// Known open ground next to ground never seen.
fn is_frontier(state: &GameState, (x, y): (i32, i32)) -> bool {
    Dir::ALL.into_iter().any(|dir| {
        let (dx, dy) = dir.delta();
        state.seen.get(x + dx, y + dy) == Some(&false)
    })
}

fn flag(flags: &Grid<bool>, x: i32, y: i32) -> bool {
    flags.get(x, y) == Some(&true)
}

struct Paths {
    /// Reachable tiles in order of distance, the start excluded; ties go
    /// to `Dir::ALL` order, so the choice is deterministic.
    order: Vec<(i32, i32)>,
    /// For each reachable tile, the first step from the start toward it.
    first: Grid<Option<Dir>>,
}

/// Breadth-first search over seen open tiles, avoiding anything visibly in
/// the way, in 8-way steps (how things move). With `quiet`, also keeping out
/// of earshot of every sleeper in view, so a run never wakes one.
fn paths_from(state: &GameState, from: Position, quiet: bool) -> Paths {
    let ears = if quiet {
        crate::sleep::seen_sleepers(state, true)
    } else {
        Vec::new()
    };
    let heard = |(x, y): (i32, i32)| {
        ears.iter()
            .any(|&(_, at, hears)| (at.x - x).abs().max((at.y - y).abs()) <= hears)
    };
    let blocked: Vec<(i32, i32)> = state
        .world
        .query::<(Entity, &Position, &BlocksMovement)>()
        .iter()
        // A foe running away is no wall: routing around it while it slips in
        // and out of view would turn the path back and forth.
        .filter(|&(entity, pos, _)| {
            entity != state.player
                && flag(&state.visible, pos.x, pos.y)
                && !(side::enemies(&state.world, state.player, entity)
                    && !crate::ai::threatens(state, entity, from))
        })
        .map(|(_, pos, _)| (pos.x, pos.y))
        .collect();
    let mut first = Grid::new(state.map.width, state.map.height, None);
    let mut reached = Grid::new(state.map.width, state.map.height, false);
    reached.set(from.x, from.y, true);
    let mut order = Vec::new();
    let mut next = 0;
    let mut frontier = vec![(from.x, from.y)];
    while let Some(&(x, y)) = frontier.get(next) {
        next += 1;
        let step: Option<Dir> = first.get(x, y).copied().flatten();
        for dir in Dir::ALL {
            let (dx, dy) = dir.delta();
            let to = (x + dx, y + dy);
            if reached.get(to.0, to.1) != Some(&false)
                || !flag(&state.seen, to.0, to.1)
                || !Tile::is_way(state.map.get(to.0, to.1))
                || blocked.contains(&to)
                || heard(to)
            {
                continue;
            }
            reached.set(to.0, to.1, true);
            first.set(to.0, to.1, Some(step.unwrap_or(dir)));
            order.push(to);
            frontier.push(to);
        }
    }
    Paths { order, first }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::Rgb;
    use crate::state::tests::bare_state;
    use crate::testkit::{last_log, thing};

    /// Spawned after the starting view, so the view is refreshed to let the
    /// player remember it.
    fn item(state: &mut GameState, at: (i32, i32)) -> Entity {
        let knife = thing("knife")
            .look('/', Rgb(200, 200, 200))
            .item()
            .at(at.0, at.1)
            .make(state);
        crate::fov::update(state);
        knife
    }

    fn at(state: &GameState) -> (i32, i32) {
        let pos = player_position(state).unwrap();
        (pos.x, pos.y)
    }

    fn explore_until_stopped(state: &mut GameState) -> usize {
        let mut steps = 0;
        while explore_step(state) {
            steps += 1;
            assert!(steps < 2_000, "auto-explore did not stop");
        }
        steps
    }

    #[test]
    fn it_finds_every_item_then_stops_at_the_exit() {
        let mut state = bare_state();
        state.map.set(30, 15, Tile::StairsDown);
        let near = item(&mut state, (5, 2));
        let far = item(&mut state, (35, 17));

        explore_until_stopped(&mut state);

        assert!(state.world.satisfies::<&Found>(near));
        assert!(state.world.satisfies::<&Found>(far));
        assert_eq!(at(&state), (30, 15));
        assert!(state.seen.cells().iter().filter(|&&s| s).count() > 0);
        let log: Vec<&String> = state.log.recent(10).collect();
        assert_eq!(log[0], "Nothing left to find here; > goes deeper.");
        assert!(log.iter().any(|m| *m == "You find the knife."));
    }

    #[test]
    fn cycling_the_item_setting_wraps_and_says_so() {
        let mut state = bare_state();
        assert_eq!(state.explore_items, ExploreItems::Find);
        let mut seen = Vec::new();
        for _ in 0..3 {
            cycle_explore_items(&mut state);
            seen.push(state.explore_items);
        }
        assert_eq!(
            seen,
            [ExploreItems::Stop, ExploreItems::PickUp, ExploreItems::Find]
        );
        assert_eq!(
            last_log(&state),
            "Auto-explore will note items and walk on."
        );
    }

    #[test]
    fn with_stop_it_halts_on_the_step_that_finds_an_item() {
        let mut state = bare_state();
        state.explore_items = ExploreItems::Stop;
        let knife = item(&mut state, (3, 1));
        assert!(explore_step(&mut state));
        assert!(!explore_step(&mut state), "the arriving step stops");
        assert_eq!(at(&state), (3, 1));
        assert!(state.world.satisfies::<&Found>(knife));
        // Found now, so the next run walks past it.
        assert!(explore_step(&mut state));
    }

    #[test]
    fn with_pick_up_it_takes_what_it_finds_and_walks_on() {
        let mut state = bare_state();
        state.explore_items = ExploreItems::PickUp;
        let knife = item(&mut state, (3, 1));
        assert!(explore_step(&mut state));
        assert!(explore_step(&mut state));
        assert!(state.world.get::<&Position>(knife).is_err());
        assert_eq!(crate::view::inventory_view(&state).len(), 1);
        assert_eq!(last_log(&state), "You pick up the knife.");
    }

    #[test]
    fn items_come_before_unexplored_ground() {
        let mut state = bare_state();
        let knife = item(&mut state, (1, 4));
        // Everything in view at the start, the knife among it.
        assert!(flag(&state.seen, 1, 4));
        for _ in 0..3 {
            assert!(explore_step(&mut state));
        }
        assert_eq!(at(&state), (1, 4));
        assert!(state.world.satisfies::<&Found>(knife));
    }

    #[test]
    fn a_hostile_in_view_stops_it_before_any_time_passes() {
        let mut state = bare_state();
        thing("goblin").hostile().at(3, 1).make(&mut state);
        let now = state.now;

        assert!(!explore_step(&mut state));
        assert_eq!(at(&state), (1, 1));
        assert_eq!(state.now, now);
        assert_eq!(last_log(&state), "The goblin is in view.");
    }

    #[test]
    fn with_no_exit_it_stops_when_everything_is_seen() {
        let mut state = bare_state();
        explore_until_stopped(&mut state);
        assert!(
            (0..state.map.height)
                .flat_map(|y| (0..state.map.width).map(move |x| (x, y)))
                .filter(|&(x, y)| Tile::is_open(state.map.get(x, y)))
                .all(|(x, y)| flag(&state.seen, x, y))
        );
        assert_eq!(last_log(&state), "There is nowhere left to explore.");
    }

    #[test]
    fn opening_a_door_on_the_way_keeps_going() {
        let mut state = bare_state();
        for y in 0..state.map.height {
            state.map.set(3, y, Tile::Wall);
        }
        state.map.set(3, 1, Tile::Door);
        let mut steps = 0;
        while travel_step(&mut state, (5, 1)) {
            steps += 1;
            assert!(steps < 100, "travel did not stop");
        }
        assert_eq!(at(&state), (5, 1));
        assert_eq!(state.map.get(3, 1), Some(&Tile::DoorOpen));
    }

    #[test]
    fn travel_walks_known_ground_to_the_tile_and_stops_there() {
        let mut state = bare_state();
        let mut steps = 0;
        while travel_step(&mut state, (6, 3)) {
            steps += 1;
            assert!(steps < 100, "travel did not stop");
        }
        assert_eq!(at(&state), (6, 3));
        // Diagonals first: five steps cover five columns and two rows.
        assert_eq!(steps + 1, 5);
        let now = state.now;
        assert!(!travel_step(&mut state, (6, 3)), "already there");
        assert_eq!(state.now, now);
    }

    #[test]
    fn travel_refuses_unknown_ground_and_stops_for_enemies() {
        let mut state = bare_state();
        let now = state.now;
        assert!(!travel_step(&mut state, (38, 18)));
        assert_eq!(last_log(&state), "You know no way there.");
        assert_eq!(state.now, now);

        thing("goblin").hostile().at(3, 1).make(&mut state);
        assert!(!travel_step(&mut state, (2, 2)));
        assert_eq!(last_log(&state), "The goblin is in view.");
        assert_eq!(state.now, now);
    }

    fn sleeper(state: &mut GameState, x: i32, y: i32, hears: i32) -> Entity {
        thing("goblin")
            .hostile()
            .with(crate::entity::Sleeps { hears, hit_bp: 0 })
            .with(Dozing)
            .at(x, y)
            .make(state)
    }

    /// A wall down column 10 with a gap at (10, 5), the east side unseen.
    fn behind_a_gap(state: &mut GameState) {
        for y in 0..state.map.height {
            if y != 5 {
                state.map.set(10, y, Tile::Wall);
            }
        }
        for y in 0..state.map.height {
            for x in 0..state.map.width {
                let near = x <= 10;
                state.seen.set(x, y, near);
                state.visible.set(x, y, near);
            }
        }
    }

    #[test]
    fn a_sleeper_in_view_is_no_threat_and_exploring_keeps_out_of_its_hearing() {
        let mut state = bare_state();
        let goblin = sleeper(&mut state, 10, 5, 3);
        // Already noted, so the run is not stopped by first sight of it.
        state.world.insert_one(goblin, Noted).unwrap();
        crate::testkit::see_everything(&mut state);
        assert_eq!(visible_hostile(&state), None);
        let mut steps = 0;
        while explore_step(&mut state) {
            let me = player_position(&state).unwrap();
            assert!((me.x - 10).abs().max((me.y - 5).abs()) > 3, "{me:?}");
            steps += 1;
            assert!(steps < 2_000, "auto-explore did not stop");
        }
        assert!(steps > 5, "it explored");
        assert!(state.world.satisfies::<&Dozing>(goblin));
    }

    #[test]
    fn when_a_sleeper_is_the_only_way_on_it_says_so_and_does_not_move() {
        let mut state = bare_state();
        sleeper(&mut state, 9, 3, 3);
        behind_a_gap(&mut state);
        let now = state.now;
        assert!(!explore_step(&mut state));
        assert_eq!(last_log(&state), "The goblin sleeps in the way.");
        assert_eq!(state.now, now);
        assert!(!travel_step(&mut state, (10, 5)));
        assert_eq!(last_log(&state), "The goblin sleeps in the way.");
        assert_eq!(state.now, now);
    }

    #[test]
    fn a_sleeper_that_wakes_is_an_ordinary_hostile_in_view() {
        let mut state = bare_state();
        let goblin = sleeper(&mut state, 9, 3, 3);
        crate::testkit::see_everything(&mut state);
        state.run(crate::command::Command::Wake {
            actor: goblin,
            harmed: false,
        });
        assert!(!explore_step(&mut state));
        assert_eq!(last_log(&state), "The goblin is in view.");
    }

    #[test]
    fn a_run_stops_on_the_step_that_sees_a_sleeper_and_the_next_goes_on_round_it() {
        let mut state = bare_state();
        let goblin = sleeper(&mut state, 8, 3, 3);
        assert!(!explore_step(&mut state), "first sight stops it");
        assert_eq!(last_log(&state), "The goblin is asleep.");
        assert!(state.world.satisfies::<&Noted>(goblin));
        let mut steps = 0;
        while explore_step(&mut state) {
            let me = player_position(&state).unwrap();
            assert!((me.x - 8).abs().max((me.y - 3).abs()) > 3, "{me:?}");
            steps += 1;
            assert!(steps < 2_000, "auto-explore did not stop");
        }
        assert!(steps > 5, "it went on");
    }

    /// A floor item already marked found, as a yield seen falling, an arrow
    /// that landed and a thrown knife are.
    fn found_item(state: &mut GameState, at: (i32, i32)) -> Entity {
        let knife = item(state, at);
        state.world.insert_one(knife, Found).unwrap();
        knife
    }

    #[test]
    fn with_pick_up_it_fetches_what_is_already_found() {
        let mut state = bare_state();
        state.explore_items = ExploreItems::PickUp;
        let yielded = found_item(&mut state, (4, 3));
        let arrow = found_item(&mut state, (8, 1));
        let thrown = found_item(&mut state, (2, 6));
        explore_until_stopped(&mut state);
        for what in [yielded, arrow, thrown] {
            assert!(state.world.get::<&Position>(what).is_err(), "taken");
        }
        assert_eq!(crate::view::inventory_view(&state).len(), 3);
    }

    #[test]
    fn with_pick_up_it_takes_what_lies_under_it() {
        let mut state = bare_state();
        state.explore_items = ExploreItems::PickUp;
        let knife = found_item(&mut state, (1, 1));
        assert!(explore_step(&mut state));
        assert!(state.world.get::<&Position>(knife).is_err());
    }

    #[test]
    fn with_pick_up_it_never_takes_back_what_the_player_dropped() {
        let mut state = bare_state();
        state.explore_items = ExploreItems::PickUp;
        let knife = item(&mut state, (1, 1));
        state.run(crate::command::Command::PickUp(state.player));
        state.run(crate::command::Command::Drop {
            actor: state.player,
            item: knife,
        });
        assert!(state.world.satisfies::<&Left>(knife));
        explore_until_stopped(&mut state);
        assert!(
            state.world.get::<&Position>(knife).is_ok(),
            "still on the floor"
        );
    }

    #[test]
    fn with_find_it_still_walks_past_found_items() {
        let mut state = bare_state();
        let knife = found_item(&mut state, (4, 3));
        explore_until_stopped(&mut state);
        assert!(state.world.get::<&Position>(knife).is_ok());
    }

    /// The measure (docs/plans/play-fixes.md, "The measure"): what exploring the
    /// first floor of the dungeon the bench dives costs, with every creature
    /// gone. Asserts only that it ends. `cargo test -p game explore_cost --
    /// --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, run by hand"]
    fn explore_cost() {
        let blueprints = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let (mut sum_steps, mut sum_tail, mut sum_seen, mut sum_left, mut stairs_known) =
            (0, 0, 0, 0, 0);
        println!("seed steps tail seen unfound stairs");
        for seed in 1..=10u64 {
            let mut state =
                GameState::new_as(seed, blueprints.clone(), Some("PitFighter")).unwrap();
            state.explore_items = ExploreItems::Find;
            crate::balance::floors::enter(&mut state, "Caves").unwrap();
            let creatures: Vec<Entity> = state
                .world
                .query::<(Entity, &Position)>()
                .iter()
                .map(|(entity, _)| entity)
                .filter(|&entity| entity != state.player && !state.world.satisfies::<&Item>(entity))
                .collect();
            for creature in creatures {
                crate::command::despawn_with_holdings(&mut state, creature);
            }
            let open_seen = |state: &GameState| {
                (0..state.map.height)
                    .flat_map(|y| (0..state.map.width).map(move |x| (x, y)))
                    .filter(|&(x, y)| Tile::is_open(state.map.get(x, y)) && flag(&state.seen, x, y))
                    .count()
            };
            let mut seen_by_step = vec![open_seen(&state)];
            while explore_step(&mut state) {
                seen_by_step.push(open_seen(&state));
                assert!(
                    seen_by_step.len() < 20_000,
                    "seed {seed}: explore did not end"
                );
            }
            let steps = seen_by_step.len() - 1;
            let seen = *seen_by_step.last().unwrap_or(&0);
            let ninety = seen * 9 / 10 + usize::from(seen * 9 % 10 != 0);
            let reached = seen_by_step.iter().position(|&n| n >= ninety).unwrap_or(0);
            let tail = steps - reached;
            let unfound = unfound_items(&state);
            let stairs = (0..state.map.height)
                .flat_map(|y| (0..state.map.width).map(move |x| (x, y)))
                .any(|(x, y)| {
                    state.map.get(x, y) == Some(&Tile::StairsDown) && flag(&state.seen, x, y)
                });
            println!("{seed} {steps} {tail} {seen} {unfound} {stairs}");
            sum_steps += steps;
            sum_tail += tail;
            sum_seen += seen;
            sum_left += unfound;
            stairs_known += usize::from(stairs);
        }
        println!("sum {sum_steps} {sum_tail} {sum_seen} {sum_left} {stairs_known}/10");
    }
}
