//! Auto-explore: the player's next step toward an unfound floor item, then
//! unexplored ground, then the stairs down, judged only from what the player knows.

use hecs::Entity;

use crate::entity::{BlocksMovement, Dead, Dozing, Found, Item, Left, Noted, Position};
use crate::grammar::Subject;
use crate::input::{Dir, PlayerAction};
use crate::map::{Grid, Terrain, Tile};
use crate::side;
use crate::state::GameState;
use crate::time::take_turn;

pub use crate::base::explore::ExploreItems;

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
    if state.fate.over {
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
        return !state.fate.over;
    }
    match next_step(state, before, ignored) {
        Ok((_, dir)) => {
            let unfound = unfound_items(state);
            let noted = state.select::<&Noted>().iter().count();
            // A step that got nowhere (something unseen in the way) already
            // logged why; stopping keeps it from repeating forever.
            let progressed = step(state, before, dir);
            // A sleeper first seen on this step stops the run, once, so the
            // player reads that it is asleep before it walks round.
            if progressed && state.select::<&Noted>().iter().count() > noted {
                return false;
            }
            if state.explore_items == ExploreItems::PickUp {
                if progressed && let Some(here) = player_position(state) {
                    take_what_lies_here(state, here);
                }
                return progressed && !state.fate.over;
            }
            if !progressed || unfound_items(state) == unfound {
                return progressed;
            }
            state.explore_items == ExploreItems::Find
        }
        Err(reason) => {
            if reason == NOOKS {
                state.board.explore_slivers = true;
            }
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
    if state.fate.over {
        return false;
    }
    let Some(before) = player_position(state) else {
        return false;
    };
    if (before.x, before.y) == to {
        return false;
    }
    if let Some(hostile) = visible_hostile(state) {
        let reason = Subject::of(state.reads(), hostile).sentence("be", "in view");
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
    let door = state.board.terrain.get(ahead.0, ahead.1) == Some(&Tile::Door);
    take_turn(state, PlayerAction::Move(dir));
    let opened = door && state.board.terrain.get(ahead.0, ahead.1) == Some(&Tile::DoorOpen);
    opened || player_position(state).is_some_and(|after| after != before)
}

/// Picks up what lies on `at` that the player has not left there (a turn),
/// then marks `Left` whatever is still there, so a thing that cannot be taken
/// is never walked back to. Whether it took a turn.
fn take_what_lies_here(state: &mut GameState, at: Position) -> bool {
    let lying = |state: &GameState| -> Vec<Entity> {
        state
            .select::<(Entity, &Position, &Item)>()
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
        state.give(item, Left);
    }
    true
}

/// Floor items the player has not found yet.
fn unfound_items(state: &GameState) -> usize {
    state
        .select::<(&Position, &Item, Option<&Found>)>()
        .iter()
        .filter(|(_, _, found)| found.is_none())
        .count()
}

fn player_position(state: &GameState) -> Option<Position> {
    state.part::<Position>(state.player()).map(|pos| *pos)
}

/// What an auto-explore step heads for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// A remembered floor item (`ExploreItems` says which).
    Item,
    /// A frontier cluster (`frontier_target`).
    Ground,
    /// The stairs down, once nothing else is left.
    Stairs,
}

/// What the first pass says on stopping with only slivers left; exploring
/// again (`GameState::explore_slivers`) searches them.
const NOOKS: &str = "Only nooks and crannies are left; explore again to search them.";

/// What the first step of a shortest known path to the best target heads
/// for, and the step, or why there is none.
fn next_step(
    state: &GameState,
    from: Position,
    ignored: &[Entity],
) -> Result<(Target, Dir), String> {
    if let Some(hostile) = visible_hostile_except(state, ignored) {
        return Err(Subject::of(state.reads(), hostile).sentence("be", "in view"));
    }
    // With `PickUp`, every remembered floor item not left is a target, found
    // or not (a yield seen falling and a landed missile are marked found).
    let pick_up = state.explore_items == ExploreItems::PickUp;
    let unfound: Vec<(i32, i32)> = state
        .select::<(&Position, &Item, Option<&Found>, Option<&Left>)>()
        .iter()
        .filter(|(pos, _, found, left)| {
            (if pick_up {
                left.is_none()
            } else {
                found.is_none()
            }) && state
                .board
                .memory
                .remembered_items
                .get(pos.x, pos.y)
                .is_some_and(Option::is_some)
        })
        .map(|(pos, ..)| (pos.x, pos.y))
        .collect();
    let skipped = std::cell::Cell::new(false);
    let find = |paths: &Paths| {
        let item = paths.order.iter().copied().find(|at| unfound.contains(at));
        let (target, (x, y)) = item
            .map(|at| (Target::Item, at))
            .or_else(|| {
                let (at, skips) = frontier_target(state, paths);
                skipped.set(skipped.get() || skips);
                at.map(|at| (Target::Ground, at))
            })
            .or_else(|| {
                paths
                    .order
                    .iter()
                    .copied()
                    .find(|&(x, y)| state.board.terrain.get(x, y) == Some(&Tile::StairsDown))
                    .map(|at| (Target::Stairs, at))
            })?;
        paths
            .first
            .get(x, y)
            .copied()
            .flatten()
            .map(|dir| (target, dir))
    };
    if let Some(step) = find(&paths_from(state, from, true)) {
        return Ok(step);
    }
    // Ground a sleeper hears across is walked round, never through: if that
    // is all that stands between here and somewhere to go, say so.
    if find(&paths_from(state, from, false)).is_some()
        && let Some(message) = sleeper_in_the_way(state, from)
    {
        return Err(message);
    }
    Err(if skipped.get() {
        NOOKS.to_string()
    } else if state.board.terrain.get(from.x, from.y) == Some(&Tile::StairsDown) {
        "Nothing left to find here; > goes deeper.".to_string()
    } else {
        "There is nowhere left to explore.".to_string()
    })
}

/// "The goblin sleeps in the way.", of the sleeper in view nearest `from`.
fn sleeper_in_the_way(state: &GameState, from: Position) -> Option<String> {
    let (sleeper, ..) = crate::sleep::seen_sleepers(state, true)
        .into_iter()
        .min_by_key(|&(_, pos, _)| (pos.x - from.x).abs().max((pos.y - from.y).abs()))?;
    Some(Subject::of(state.reads(), sleeper).sentence("sleep", "in the way"))
}

/// An enemy of the player in view that threatens them (`ai::threatens`):
/// hostiles and their summons, never the player's own, not one fleeing
/// from further off, and not one asleep (paths go round its hearing).
pub(crate) fn visible_hostile(state: &GameState) -> Option<Entity> {
    visible_hostile_except(state, &[])
}

fn visible_hostile_except(state: &GameState, ignored: &[Entity]) -> Option<Entity> {
    state
        .select::<(Entity, &Position)>()
        .without::<&Dead>()
        .iter()
        .find(|&(entity, pos)| {
            !ignored.contains(&entity)
                && !state
                    .entity(entity)
                    .is_some_and(|view| view.satisfies::<&Dozing>())
                && flag(&state.board.memory.visible, pos.x, pos.y)
                && !crate::fov::hidden_in_grass(state, *pos)
                && side::enemies(state.reads(), state.player(), entity)
                && player_position(state).is_some_and(|me| crate::ai::threatens(state, entity, me))
        })
        .map(|(entity, _)| entity)
}

/// Known open ground next to ground never seen.
fn is_frontier(state: &GameState, (x, y): (i32, i32)) -> bool {
    Dir::ALL.into_iter().any(|dir| {
        let (dx, dy) = dir.delta();
        state.board.memory.seen.get(x + dx, y + dy) == Some(&false)
    })
}

/// Weighs travel against what a visit shows: a cluster scores
/// `value / (distance + K)`. The smaller it is, the more a near cluster wins
/// (at 0 a neighbouring pocket beats anything); the larger, the more a big
/// opening further off beats a small one close by.
const K: i32 = 4;

/// How many clusters, nearest by path first, are weighed for a step: each
/// costs a field of view per tile, so this bounds the cost, and a far big
/// opening is reached in time by the walk toward the nearer ones anyway.
const N: usize = 8;

/// A cluster that would show fewer unseen tiles than this is a sliver: a
/// nook a shadowcast never quite showed, not ground worth a walk. Once the
/// stairs down are known the first pass leaves slivers (`NOOKS`); until
/// then they are explored, since one may hide the way down.
const SLIVER: i32 = 12;

/// The frontier tile to head for: among the `N` nearest clusters of frontier
/// tiles (8-adjacent to each other) that can be reached, the one with the
/// highest value per step of travel, ties to the nearer. Its nearest tile is
/// the target. On the first pass, slivers are passed over once the stairs
/// down are known; the second says whether any was.
fn frontier_target(state: &GameState, paths: &Paths) -> (Option<(i32, i32)>, bool) {
    let leave_slivers = !state.board.explore_slivers
        && state
            .board
            .terrain
            .cells()
            .iter()
            .zip(state.board.memory.seen.cells())
            .any(|(&tile, &seen)| seen && tile == Tile::StairsDown);
    let mut guess = None;
    let mut clustered = Grid::new(state.board.terrain.width, state.board.terrain.height, false);
    let mut weighed = 0;
    let mut skipped = false;
    // (the cluster's nearest tile, its distance, its value)
    let mut best: Option<((i32, i32), i32, i32)> = None;
    for &at in &paths.order {
        if weighed == N {
            break;
        }
        if flag(&clustered, at.0, at.1) || !is_frontier(state, at) {
            continue;
        }
        let guess = guess.get_or_insert_with(|| known_map(state));
        let value = cluster(state, paths, at, &mut clustered)
            .into_iter()
            .map(|tile| value(state, guess, tile))
            .max()
            .unwrap_or(0);
        if leave_slivers && value < SLIVER {
            skipped = true;
            continue;
        }
        weighed += 1;
        let distance = paths.distance.get(at.0, at.1).copied().unwrap_or(0);
        if best.is_none_or(|(_, d, v)| value * (d + K) > v * (distance + K)) {
            best = Some((at, distance, value));
        }
    }
    (best.map(|(at, ..)| at), skipped)
}

/// The reachable frontier tiles 8-adjacent to `start`, and to each other,
/// marked in `clustered`.
fn cluster(
    state: &GameState,
    paths: &Paths,
    start: (i32, i32),
    clustered: &mut Grid<bool>,
) -> Vec<(i32, i32)> {
    clustered.set(start.0, start.1, true);
    let mut tiles = vec![start];
    let mut next = 0;
    while let Some(&(x, y)) = tiles.get(next) {
        next += 1;
        for dir in Dir::ALL {
            let (dx, dy) = dir.delta();
            let to = (x + dx, y + dy);
            if clustered.get(to.0, to.1) == Some(&false)
                && paths.first.get(to.0, to.1).is_some_and(Option::is_some)
                && is_frontier(state, to)
            {
                clustered.set(to.0, to.1, true);
                tiles.push(to);
            }
        }
    }
    tiles
}

/// The map as the player knows it, ground never seen taken as wall: what a
/// visit would show of the edge of the unknown is judged on it. Taken as
/// open, the rock behind every corner would count as ground to see, and a
/// nook would weigh as much as an opening.
fn known_map(state: &GameState) -> Terrain {
    let mut terrain = state.board.terrain.clone();
    for y in 0..terrain.height {
        for x in 0..terrain.width {
            if !flag(&state.board.memory.seen, x, y) {
                terrain.set(x, y, Tile::Wall);
            }
        }
    }
    terrain
}

/// How many unseen tiles standing on `at` would likely show.
fn value(state: &GameState, guess: &Terrain, at: (i32, i32)) -> i32 {
    let radius = crate::fov::sight_radius(state);
    let sees = crate::fov::compute(guess, at, radius);
    let count = crate::map::rect(
        (at.0 - radius, at.1 - radius),
        (at.0 + radius, at.1 + radius),
    )
    .filter(|&(x, y)| flag(&sees, x, y) && state.board.memory.seen.get(x, y) == Some(&false))
    .count();
    i32::try_from(count).unwrap_or(i32::MAX)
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
    /// For each reachable tile, its distance in steps from the start.
    distance: Grid<i32>,
}

/// Tiles holding a `Hazard` the player has seen (`seen` is what it knows).
pub(crate) fn known_hazards(state: &GameState) -> Vec<(i32, i32)> {
    state
        .select::<(&Position, &crate::entity::Hazard)>()
        .iter()
        .filter(|&(pos, _)| flag(&state.board.memory.seen, pos.x, pos.y))
        .map(|(pos, _)| (pos.x, pos.y))
        .collect()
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
        .select::<(Entity, &Position, &BlocksMovement)>()
        .iter()
        // A foe running away is no wall: routing around it while it slips in
        // and out of view would turn the path back and forth.
        .filter(|&(entity, pos, _)| {
            entity != state.player()
                && flag(&state.board.memory.visible, pos.x, pos.y)
                && !(side::enemies(state.reads(), state.player(), entity)
                    && !crate::ai::threatens(state, entity, from))
        })
        .map(|(_, pos, _)| (pos.x, pos.y))
        // A seen hazard (caltrops) is closed too: a run never steps onto one.
        .chain(known_hazards(state))
        .collect();
    let mut first = Grid::new(state.board.terrain.width, state.board.terrain.height, None);
    let mut distance = Grid::new(state.board.terrain.width, state.board.terrain.height, 0);
    let mut reached = Grid::new(state.board.terrain.width, state.board.terrain.height, false);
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
                || !flag(&state.board.memory.seen, to.0, to.1)
                || !Tile::is_way(state.board.terrain.get(to.0, to.1))
                || blocked.contains(&to)
                || heard(to)
            {
                continue;
            }
            reached.set(to.0, to.1, true);
            first.set(to.0, to.1, Some(step.unwrap_or(dir)));
            let far = distance.get(x, y).copied().unwrap_or(0) + 1;
            distance.set(to.0, to.1, far);
            order.push(to);
            frontier.push(to);
        }
    }
    Paths {
        order,
        first,
        distance,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::Rgb;
    use crate::testkit::Kit;
    use crate::testkit::bare_state;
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
        state.board.terrain.set(30, 15, Tile::StairsDown);
        let near = item(&mut state, (5, 2));
        let far = item(&mut state, (35, 17));

        explore_until_stopped(&mut state);
        assert!(
            state
                .entity(near)
                .is_some_and(|view| view.satisfies::<&Found>())
        );
        assert!(
            state
                .entity(far)
                .is_some_and(|view| view.satisfies::<&Found>())
        );
        assert_eq!(at(&state), (30, 15));
        // Whatever nooks the first pass left, the second takes.
        explore_until_stopped(&mut state);

        assert_eq!(at(&state), (30, 15));
        assert!(
            state
                .board
                .memory
                .seen
                .cells()
                .iter()
                .filter(|&&s| s)
                .count()
                > 0
        );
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
        assert!(
            state
                .entity(knife)
                .is_some_and(|view| view.satisfies::<&Found>())
        );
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
        assert!(state.part::<Position>(knife).is_none());
        assert_eq!(crate::view::inventory_view(&state).len(), 1);
        assert_eq!(last_log(&state), "You pick up the knife.");
    }

    #[test]
    fn items_come_before_unexplored_ground() {
        let mut state = bare_state();
        let knife = item(&mut state, (1, 4));
        // Everything in view at the start, the knife among it.
        assert!(flag(&state.board.memory.seen, 1, 4));
        for _ in 0..3 {
            assert!(explore_step(&mut state));
        }
        assert_eq!(at(&state), (1, 4));
        assert!(
            state
                .entity(knife)
                .is_some_and(|view| view.satisfies::<&Found>())
        );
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
            (0..state.board.terrain.height)
                .flat_map(|y| (0..state.board.terrain.width).map(move |x| (x, y)))
                .filter(|&(x, y)| Tile::is_open(state.board.terrain.get(x, y)))
                .all(|(x, y)| flag(&state.board.memory.seen, x, y))
        );
        assert_eq!(last_log(&state), "There is nowhere left to explore.");
    }

    #[test]
    fn opening_a_door_on_the_way_keeps_going() {
        let mut state = bare_state();
        for y in 0..state.board.terrain.height {
            state.board.terrain.set(3, y, Tile::Wall);
        }
        state.board.terrain.set(3, 1, Tile::Door);
        let mut steps = 0;
        while travel_step(&mut state, (5, 1)) {
            steps += 1;
            assert!(steps < 100, "travel did not stop");
        }
        assert_eq!(at(&state), (5, 1));
        assert_eq!(state.board.terrain.get(3, 1), Some(&Tile::DoorOpen));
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
        for y in 0..state.board.terrain.height {
            if y != 5 {
                state.board.terrain.set(10, y, Tile::Wall);
            }
        }
        for y in 0..state.board.terrain.height {
            for x in 0..state.board.terrain.width {
                let near = x <= 10;
                state.board.memory.seen.set(x, y, near);
                state.board.memory.visible.set(x, y, near);
            }
        }
    }

    #[test]
    fn a_sleeper_in_view_is_no_threat_and_exploring_keeps_out_of_its_hearing() {
        let mut state = bare_state();
        let goblin = sleeper(&mut state, 10, 5, 3);
        // Already noted, so the run is not stopped by first sight of it.
        state.give(goblin, Noted);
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
        assert!(
            state
                .entity(goblin)
                .is_some_and(|view| view.satisfies::<&Dozing>())
        );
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
        state.run(
            crate::verbs::Wake {
                actor: goblin,
                harmed: false,
            }
            .into(),
        );
        assert!(!explore_step(&mut state));
        assert_eq!(last_log(&state), "The goblin is in view.");
    }

    #[test]
    fn a_run_stops_on_the_step_that_sees_a_sleeper_and_the_next_goes_on_round_it() {
        let mut state = bare_state();
        let goblin = sleeper(&mut state, 8, 3, 3);
        assert!(!explore_step(&mut state), "first sight stops it");
        assert_eq!(last_log(&state), "The goblin is asleep.");
        assert!(
            state
                .entity(goblin)
                .is_some_and(|view| view.satisfies::<&Noted>())
        );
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
        state.give(knife, Found);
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
            assert!(state.part::<Position>(what).is_none(), "taken");
        }
        assert_eq!(crate::view::inventory_view(&state).len(), 3);
    }

    #[test]
    fn with_pick_up_it_takes_what_lies_under_it() {
        let mut state = bare_state();
        state.explore_items = ExploreItems::PickUp;
        let knife = found_item(&mut state, (1, 1));
        assert!(explore_step(&mut state));
        assert!(state.part::<Position>(knife).is_none());
    }

    #[test]
    fn with_pick_up_it_never_takes_back_what_the_player_dropped() {
        let mut state = bare_state();
        state.explore_items = ExploreItems::PickUp;
        let knife = item(&mut state, (1, 1));
        state.run(crate::command::Command::from(crate::verbs::PickUp(
            state.player(),
        )));
        state.run(crate::command::Command::from(crate::verbs::Drop {
            actor: state.player(),
            item: knife,
        }));
        assert!(
            state
                .entity(knife)
                .is_some_and(|view| view.satisfies::<&Left>())
        );
        explore_until_stopped(&mut state);
        assert!(
            state.part::<Position>(knife).is_some(),
            "still on the floor"
        );
    }

    #[test]
    fn with_find_it_still_walks_past_found_items() {
        let mut state = bare_state();
        let knife = found_item(&mut state, (4, 3));
        explore_until_stopped(&mut state);
        assert!(state.part::<Position>(knife).is_some());
    }

    /// The hand-built room, everything seen but where `unseen` says, nothing
    /// in view.
    fn known_but(unseen: impl Fn(i32, i32) -> bool) -> GameState {
        let mut state = bare_state();
        for y in 0..state.board.terrain.height {
            for x in 0..state.board.terrain.width {
                state.board.memory.seen.set(x, y, !unseen(x, y));
                state.board.memory.visible.set(x, y, false);
            }
        }
        state
    }

    /// A lone unseen corner far from the start: a sliver.
    fn a_sliver_far_off(x: i32, y: i32) -> bool {
        (x, y) == (38, 18)
    }

    #[test]
    fn a_big_opening_is_chosen_over_a_nearer_pocket() {
        let state = known_but(|x, y| (x, y) == (3, 3) || x >= 15);
        let from = player_position(&state).unwrap();
        let (target, _) = frontier_target(&state, &paths_from(&state, from, true));
        assert_eq!(target.map(|(x, _)| x), Some(14));
    }

    #[test]
    fn with_the_stairs_known_the_first_pass_leaves_a_sliver_and_the_second_explores_it() {
        let mut state = known_but(a_sliver_far_off);
        state.board.terrain.set(5, 1, Tile::StairsDown);
        explore_until_stopped(&mut state);
        assert_eq!(at(&state), (5, 1));
        assert_eq!(last_log(&state), NOOKS);
        assert!(!flag(&state.board.memory.seen, 38, 18));
        assert!(state.board.explore_slivers);

        explore_until_stopped(&mut state);
        assert!(flag(&state.board.memory.seen, 38, 18));
        assert_eq!(at(&state), (5, 1));
        assert_eq!(
            last_log(&state),
            "Nothing left to find here; > goes deeper."
        );
    }

    #[test]
    fn travel_routes_round_a_seen_hazard() {
        let mut state = known_but(|_, _| false);
        let start = at(&state);
        let (x, y) = (start.0 + 2, start.1);
        crate::testkit::thing("caltrops")
            .with(crate::entity::Hazard {
                min: 1,
                max: 1,
                types: crate::damage_type::DamageTypes::default(),
                opens: false,
            })
            .at(start.0 + 1, y)
            .make(&mut state);
        for _ in 0..10 {
            if !travel_step(&mut state, (x, y)) {
                break;
            }
            assert_ne!(at(&state), (start.0 + 1, y), "never onto the caltrops");
        }
        assert_eq!(at(&state), (x, y), "it got there round them");
    }

    #[test]
    fn with_the_stairs_unknown_a_sliver_is_explored() {
        let mut state = known_but(a_sliver_far_off);
        explore_until_stopped(&mut state);
        assert!(flag(&state.board.memory.seen, 38, 18));
        assert!(!state.board.explore_slivers);
        assert_eq!(last_log(&state), "There is nowhere left to explore.");
    }

    #[test]
    fn the_same_state_makes_the_same_choice() {
        let unseen = |x: i32, y: i32| (x, y) == (3, 3) || (x, y) == (20, 10) || x >= 30;
        let (one, two) = (known_but(unseen), known_but(unseen));
        let from = player_position(&one).unwrap();
        let choice = next_step(&one, from, &[]);
        assert_eq!(choice, next_step(&two, from, &[]));
        assert_eq!(choice, next_step(&one, from, &[]));
    }

    /// The measure (docs/plans/play-fixes.md, "The measure"): what exploring the
    /// first floor of the dungeon the bench dives costs, with every creature
    /// gone, in the first pass and then a second. The tail leaves out the
    /// walk to the stairs that ends the first pass. Asserts only that it
    /// ends. `cargo test -p game explore_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, run by hand"]
    fn explore_cost() {
        let blueprints = crate::assembly::content::load(&crate::testkit::data()).unwrap();
        let mut sums = [0usize; 9];
        println!("seed steps tail walk seen unfound stairs | again: steps seen unfound");
        for seed in 1..=10u64 {
            let mut state =
                crate::start::new_as(seed, blueprints.clone(), Some("PitFighter")).unwrap();
            state.explore_items = ExploreItems::Find;
            crate::balance::floors::enter(&mut state, "Caves").unwrap();
            let creatures: Vec<Entity> = state
                .select::<(Entity, &Position)>()
                .iter()
                .map(|(entity, _)| entity)
                .filter(|&entity| {
                    entity != state.player()
                        && !state
                            .entity(entity)
                            .is_some_and(|view| view.satisfies::<&Item>())
                })
                .collect();
            for creature in creatures {
                crate::holding::drop_with_holdings(&mut state, creature);
            }
            let open_seen = |state: &GameState| {
                (0..state.board.terrain.height)
                    .flat_map(|y| (0..state.board.terrain.width).map(move |x| (x, y)))
                    .filter(|&(x, y)| {
                        Tile::is_open(state.board.terrain.get(x, y))
                            && flag(&state.board.memory.seen, x, y)
                    })
                    .count()
            };
            let mut seen_by_step = vec![open_seen(&state)];
            let mut targets = vec![];
            loop {
                let target = player_position(&state)
                    .and_then(|from| next_step(&state, from, &[]).ok())
                    .map(|(target, _)| target);
                if !explore_step(&mut state) {
                    break;
                }
                targets.push(target);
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
            let walk = targets
                .iter()
                .rev()
                .take_while(|&&target| target == Some(Target::Stairs))
                .count();
            let tail = (steps - walk).saturating_sub(reached);
            let unfound = unfound_items(&state);
            let stairs = (0..state.board.terrain.height)
                .flat_map(|y| (0..state.board.terrain.width).map(move |x| (x, y)))
                .any(|(x, y)| {
                    state.board.terrain.get(x, y) == Some(&Tile::StairsDown)
                        && flag(&state.board.memory.seen, x, y)
                });
            let mut again = 0;
            while explore_step(&mut state) {
                again += 1;
                assert!(again < 20_000, "seed {seed}: explore again did not end");
            }
            let seen_again = open_seen(&state);
            let unfound_again = unfound_items(&state);
            println!(
                "{seed} {steps} {tail} {walk} {seen} {unfound} {stairs} | {again} {seen_again} {unfound_again}"
            );
            let row = [
                steps,
                tail,
                walk,
                seen,
                unfound,
                usize::from(stairs),
                again,
                seen_again,
                unfound_again,
            ];
            for (sum, n) in sums.iter_mut().zip(row) {
                *sum += n;
            }
        }
        println!("sum {sums:?}");
    }
}
