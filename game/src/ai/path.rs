use hecs::Entity;

use super::chebyshev;
use crate::entity::{BlocksMovement, Health, Position};
use crate::input::Dir;
use crate::map::Grid;
use crate::map::Tile;
use crate::state::GameState;

/// Open ground reachable from `from`, nearest first (ties in `Dir::ALL`
/// order), each with the first step toward it. Creatures don't block: a
/// patrol's way is the floor's, not today's crowd.
pub(super) struct Reach {
    pub(super) order: Vec<(i32, i32)>,
    first: Grid<Option<Dir>>,
    /// Steps to each tile, -1 where the way does not lead.
    pub(super) dist: Grid<i32>,
}

pub(super) fn reach(state: &GameState, actor: Entity, from: Position) -> Reach {
    let terrain = &state.board.terrain;
    let mut first = Grid::new(terrain.width, terrain.height, None);
    let mut seen = Grid::new(terrain.width, terrain.height, false);
    let mut dist = Grid::new(terrain.width, terrain.height, -1);
    dist.set(from.x, from.y, 0);
    seen.set(from.x, from.y, true);
    let mut order = vec![(from.x, from.y)];
    let mut next = 0;
    while let Some(&(x, y)) = order.get(next) {
        next += 1;
        if next > crate::MAX_ITERATIONS {
            break;
        }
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

impl Reach {
    /// The first step of a shortest way to `(x, y)`, if one leads there.
    pub(super) fn first_step(&self, x: i32, y: i32) -> Option<Dir> {
        self.first.get(x, y).copied().flatten()
    }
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

/// Whether `actor` can have its hands on doors: its `Body` has a `Hand`.
/// Anatomy is data, so who opens doors needs no part of its own.
pub(crate) fn opens_doors(reads: crate::state::Reads<'_>, actor: Entity) -> bool {
    reads
        .part::<crate::entity::Body>(actor)
        .is_some_and(|body| {
            body.0
                .iter()
                .any(|part| part.kind == crate::entity::PartKind::Hand)
        })
}

/// Whether a step by `actor` in `dir` opens a closed door it has hands for.
pub(crate) fn opens_a_door(state: &GameState, actor: Entity, dir: Dir) -> bool {
    let Some(at) = state.part::<Position>(actor).map(|p| *p) else {
        return false;
    };
    let (dx, dy) = dir.delta();
    state.board.terrain.get(at.x + dx, at.y + dy) == Some(&Tile::Door)
        && opens_doors(state.reads(), actor)
}

/// Ground `actor` can walk through: open, or a closed door it can open.
fn way(state: &GameState, actor: Entity, (x, y): (i32, i32)) -> bool {
    let tile = state.board.terrain.get(x, y);
    Tile::is_open(tile) || tile == Some(&Tile::Door) && opens_doors(state.reads(), actor)
}

/// Open ground with nothing blocking or fightable on it.
pub(crate) fn passable(state: &GameState, actor: Entity, at: Position) -> bool {
    if !way(state, actor, (at.x, at.y)) {
        return false;
    }
    let occupied = |pos: &Position| *pos == at;
    !state
        .select::<&Position>()
        .with::<&BlocksMovement>()
        .iter()
        .any(occupied)
        && !state
            .select::<&Position>()
            .with::<&Health>()
            .iter()
            .any(occupied)
}
