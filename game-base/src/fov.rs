//! The player's field of view: Albert Ford's symmetric shadowcasting
//! (ADR 0007). Symmetry — A sees B iff B sees A, between floor tiles — is
//! what lets one line-of-sight set from the player (`Memory::los`) answer
//! for every creature, which adds its own eyes and the light (ADR 0041).

use hecs::Entity;

use crate::entity::{Appearance, Eyes, Item, Light, Position, SpawnSeq};
use crate::entity::{Lasts, Obscures};
use crate::equipment;
use crate::map::{Grid, Terrain, Tile};
use crate::state::{GameState, Reads};
use game_core::base::fov::scan;

/// Sight radius in tiles. A tile is in range when its squared distance from
/// the viewer is at most `RADIUS²`, so the view is a circle, not a square.
pub const RADIUS: i32 = 8;

/// How far the line of sight is followed from the player: no creature's eyes
/// reach farther (`Eyes.far`, checked at load). [Claude] draft.
pub use game_core::base::fov::FAR;

/// `who`'s eyes, or the plain creature's for one built without them.
pub fn eyes(reads: Reads<'_>, who: Entity) -> Eyes {
    reads
        .part::<Eyes>(who)
        .map(|eyes| *eyes)
        .unwrap_or_default()
}

/// Whether `to` is within `radius` of `from` on the FOV's circle.
pub fn within(from: Position, to: Position, radius: i32) -> bool {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    dx * dx + dy * dy <= radius * radius
}

pub use game_core::base::fov::Sight;

/// The brightest light `holder` has equipped, if any.
pub fn held_light(reads: Reads<'_>, holder: Entity) -> Option<Light> {
    held(reads, holder).map(|(light, _)| light)
}

/// The brightest light `holder` has equipped, doused or not: the one
/// `verbs::Douse` puts out or lights.
pub fn light_item(reads: Reads<'_>, holder: Entity) -> Option<Entity> {
    equipment::equipped(reads, holder)
        .into_iter()
        .filter_map(|(item, _)| Some((item, reads.part::<Light>(item)?.radius)))
        .max_by_key(|&(_, radius)| radius)
        .map(|(item, _)| item)
}

/// The brightest lit light `holder` has equipped and whether it burns
/// `Steady`. A doused light is skipped: it lights nothing.
pub fn held(reads: Reads<'_>, holder: Entity) -> Option<(Light, bool)> {
    equipment::equipped(reads, holder)
        .into_iter()
        .filter(|&(item, _)| !reads.part::<crate::entity::Doused>(item).is_some())
        .filter_map(|(item, _)| {
            let light = *reads.part::<Light>(item)?;
            Some((light, reads.part::<crate::entity::Steady>(item).is_some()))
        })
        .max_by_key(|(light, _)| light.radius)
}

/// How far round them the player sees the ground: the reach of the light
/// they hold, else their dark sight. What explore guesses a step will show.
pub fn sight_radius(state: &GameState) -> i32 {
    let dark = eyes(state.reads(), state.player()).dark;
    held_light(state.reads(), state.player()).map_or(dark, |light| light.radius.max(dark))
}

/// What one sight of the player's view found, before it is kept (fov::keep).
pub struct View {
    los: Grid<bool>,
    lit: Grid<bool>,
    visible: Grid<bool>,
    seen: Vec<(i32, i32)>,
    remembered: Vec<(i32, i32, Appearance)>,
}

/// Recomputes the player's line (`los`), the lit tiles (`lit`) and from them
/// `visible`: in line and within the player's dark sight, or lit and within
/// their `far` (ADR 0041). A player without a position sees nothing.
pub fn look(state: &GameState) -> View {
    let (width, height) = (state.board.terrain.width, state.board.terrain.height);
    let origin = state.part::<Position>(state.player()).map(|p| *p);
    let Some(origin) = origin else {
        return View {
            los: Grid::new(width, height, false),
            lit: Grid::new(width, height, false),
            visible: Grid::new(width, height, false),
            seen: Vec::new(),
            remembered: Vec::new(),
        };
    };
    // A laid thing that obscures (smoke) blocks the line as a wall does and
    // is itself in line; every creature's sight reads this same line.
    let los = scan(
        &state.board.terrain,
        obscured(state).as_ref(),
        (origin.x, origin.y),
        FAR,
    );
    let daylight = state.daylit();
    let mut lit = Grid::new(width, height, daylight);
    for source in crate::light::sources(state) {
        // A light too far to reach any tile in line is skipped unread.
        if !within(origin, source.at, FAR + source.light.radius) {
            continue;
        }
        for ((x, y), _) in crate::light::lit_tiles(state, &source) {
            lit.set(x, y, true);
        }
    }
    let eyes = eyes(state.reads(), state.player());
    let mut visible = Grid::new(width, height, false);
    for y in 0..height {
        for x in 0..width {
            let at = Position { x, y };
            let seen = los.get(x, y) == Some(&true)
                && (within(origin, at, eyes.dark)
                    || lit.get(x, y) == Some(&true) && within(origin, at, eyes.far));
            if seen {
                visible.set(x, y, true);
            }
        }
    }
    let mut seen = Vec::new();
    for y in 0..height {
        for x in 0..width {
            if visible.get(x, y) == Some(&true) {
                seen.push((x, y));
            }
        }
    }
    // Highest `SpawnSeq` wins a shared tile, like the newest item on top.
    let mut in_view: Vec<(SpawnSeq, Position, Appearance)> = state
        .select::<(&Position, &Appearance, &SpawnSeq, &Item)>()
        .iter()
        .filter(|(pos, ..)| visible.get(pos.x, pos.y) == Some(&true))
        .map(|(pos, look, seq, _)| (*seq, *pos, look.clone()))
        .collect();
    in_view.sort_by_key(|(seq, ..)| *seq);
    let remembered = in_view
        .into_iter()
        .map(|(_, pos, look)| (pos.x, pos.y, look))
        .collect();
    View {
        los,
        lit,
        visible,
        seen,
        remembered,
    }
}

/// Keeps what `look` found: adds `visible` to `seen` and re-remembers the
/// items on every visible tile.
pub fn keep(memory: &mut crate::state::Memory, view: View) {
    memory.los = view.los;
    memory.lit = view.lit;
    memory.visible = view.visible;
    for (x, y) in view.seen {
        memory.seen.set(x, y, true);
        memory.remembered_items.set(x, y, None);
    }
    for (x, y, look) in view.remembered {
        memory.remembered_items.set(x, y, Some(look));
    }
}

/// `look` then `keep`, for a caller that holds the whole state (generation,
/// load, tests). Inside the bracket, call the two halves from `Resolve`.
pub fn update(state: &mut GameState) {
    let view = look(state);
    keep(&mut state.board.memory, view);
}

pub use game_core::base::fov::compute;

/// Whether whatever stands at `at` is hidden from the player in tall grass:
/// seen only from the next tile (docs/plans/fights.md).
pub fn hidden_in_grass(state: &GameState, at: Position) -> bool {
    in_grass_beyond(
        &state.board.terrain,
        at,
        state.part::<Position>(state.player()).map(|p| *p),
    )
}

/// Whether `at` is grass and `from` (if any) more than a tile away.
pub fn in_grass_beyond(terrain: &Terrain, at: Position, from: Option<Position>) -> bool {
    terrain.get(at.x, at.y) == Some(&Tile::Grass)
        && from.is_some_and(|from| (from.x - at.x).abs().max((from.y - at.y).abs()) > 1)
}

/// The tiles that block sight for now (an active `Obscures` thing on them);
/// `None` when there are none, so a floor without smoke costs no grid. It is
/// perception, so it lives with sight; `laid` re-exports it.
pub fn obscured(state: &GameState) -> Option<Grid<bool>> {
    let mut grid: Option<Grid<bool>> = None;
    for (pos, _, lasts) in state
        .reads()
        .select::<(&Position, &Obscures, Option<&Lasts>)>()
        .iter()
    {
        if lasts.is_some_and(|lasts| !lasts.is_active(state.now)) {
            continue;
        }
        grid.get_or_insert_with(|| {
            Grid::new(state.board.terrain.width, state.board.terrain.height, false)
        })
        .set(pos.x, pos.y, true);
    }
    grid
}
