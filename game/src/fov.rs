//! The player's field of view: Albert Ford's symmetric shadowcasting
//! (ADR 0007). Symmetry — A sees B iff B sees A, between floor tiles — is
//! what lets one line-of-sight set from the player (`Memory::los`) answer
//! for every creature, which adds its own eyes and the light (ADR 0041).

use std::ops::RangeInclusive;

use hecs::Entity;

use crate::entity::{Appearance, Eyes, Item, Light, Position, SpawnSeq};
use crate::equipment;
use crate::map::{Grid, Map, Tile};
use crate::state::{GameState, Reads};

/// Sight radius in tiles. A tile is in range when its squared distance from
/// the viewer is at most `RADIUS²`, so the view is a circle, not a square.
pub const RADIUS: i32 = 8;

/// How far the line of sight is followed from the player: no creature's eyes
/// reach farther (`Eyes.far`, checked at load). [Claude] draft.
pub use crate::base::fov::FAR;

/// `who`'s eyes, or the plain creature's for one built without them.
pub(crate) fn eyes(reads: Reads<'_>, who: Entity) -> Eyes {
    reads
        .part::<Eyes>(who)
        .map(|eyes| *eyes)
        .unwrap_or_default()
}

/// Whether `to` is within `radius` of `from` on the FOV's circle.
pub(crate) fn within(from: Position, to: Position, radius: i32) -> bool {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    dx * dx + dy * dy <= radius * radius
}

pub(crate) use crate::base::fov::Sight;

/// The brightest light `holder` has equipped, if any.
pub(crate) fn held_light(reads: Reads<'_>, holder: Entity) -> Option<Light> {
    held(reads, holder).map(|(light, _)| light)
}

/// The brightest light `holder` has equipped, doused or not: the one
/// `verbs::Douse` puts out or lights.
pub(crate) fn light_item(reads: Reads<'_>, holder: Entity) -> Option<Entity> {
    equipment::equipped(reads, holder)
        .into_iter()
        .filter_map(|(item, _)| Some((item, reads.part::<Light>(item)?.radius)))
        .max_by_key(|&(_, radius)| radius)
        .map(|(item, _)| item)
}

/// The brightest lit light `holder` has equipped and whether it burns
/// `Steady`. A doused light is skipped: it lights nothing.
pub(crate) fn held(reads: Reads<'_>, holder: Entity) -> Option<(Light, bool)> {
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
pub(crate) fn sight_radius(state: &GameState) -> i32 {
    let dark = eyes(state.reads(), state.player()).dark;
    held_light(state.reads(), state.player()).map_or(dark, |light| light.radius.max(dark))
}

/// Recomputes the player's line (`los`), the lit tiles (`lit`) and from them
/// `visible`: in line and within the player's dark sight, or lit and within
/// their `far` (ADR 0041). Adds `visible` to `seen` and re-remembers the items
/// on every visible tile. A player without a position sees nothing.
/// What one sight of the player's view found, before it is kept (fov::keep).
pub(crate) struct View {
    los: Grid<bool>,
    lit: Grid<bool>,
    visible: Grid<bool>,
    seen: Vec<(i32, i32)>,
    remembered: Vec<(i32, i32, Appearance)>,
}

/// Recomputes the player's line (`los`), the lit tiles (`lit`) and from them
/// `visible`: in line and within the player's dark sight, or lit and within
/// their `far` (ADR 0041). A player without a position sees nothing.
pub(crate) fn look(state: &GameState) -> View {
    let (width, height) = (state.map.width, state.map.height);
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
        &state.map,
        crate::laid::obscured(state).as_ref(),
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
pub(crate) fn keep(memory: &mut crate::state::Memory, view: View) {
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
pub(crate) fn update(state: &mut GameState) {
    let view = look(state);
    keep(&mut state.memory, view);
}

/// Which tiles of `map` are visible from `origin` within `radius`. Anything
/// but floor is opaque (off-map included); opaque tiles bounding the view
/// are themselves visible.
pub fn compute(map: &Map, origin: (i32, i32), radius: i32) -> Grid<bool> {
    scan(map, None, origin, radius)
}

/// `compute`, with the tiles of `cover` opaque as well (and seen, as a wall).
fn scan(map: &Map, cover: Option<&Grid<bool>>, origin: (i32, i32), radius: i32) -> Grid<bool> {
    let mut visible = Grid::new(map.width, map.height, false);
    visible.set(origin.0, origin.1, true);
    for quadrant in Quadrant::ALL {
        let mut scan = Scan {
            map,
            cover,
            origin,
            radius,
            quadrant,
            visible: &mut visible,
        };
        scan.row(Row {
            depth: 1,
            start: Slope { num: -1, den: 1 },
            end: Slope { num: 1, den: 1 },
        });
    }
    visible
}

/// A rational slope `num / den` (col over depth), `den > 0`. Kept exact so
/// visibility never depends on float rounding.
#[derive(Debug, Clone, Copy)]
struct Slope {
    num: i32,
    den: i32,
}

impl Slope {
    /// Through the near corner of the tile at (`depth`, `col`) on the
    /// low-column side.
    fn at_tile_edge(depth: i32, col: i32) -> Self {
        Self {
            num: 2 * col - 1,
            den: 2 * depth,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Row {
    depth: i32,
    start: Slope,
    end: Slope,
}

impl Row {
    /// `round_ties_up(depth × start) ..= round_ties_down(depth × end)`.
    fn cols(&self) -> RangeInclusive<i32> {
        let (d, s, e) = (self.depth, self.start, self.end);
        let min = (2 * d * s.num + s.den).div_euclid(2 * s.den);
        let max = -((e.den - 2 * d * e.num).div_euclid(2 * e.den));
        min..=max
    }

    /// Whether the tile's centre lies inside the row's sector. Floor tiles
    /// are revealed only then; that rule is what makes the result symmetric.
    fn is_symmetric(&self, col: i32) -> bool {
        col * self.start.den >= self.depth * self.start.num
            && col * self.end.den <= self.depth * self.end.num
    }

    fn next(self) -> Self {
        Self {
            depth: self.depth + 1,
            ..self
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Quadrant {
    North,
    East,
    South,
    West,
}

impl Quadrant {
    const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    fn to_map(self, (ox, oy): (i32, i32), depth: i32, col: i32) -> (i32, i32) {
        match self {
            Self::North => (ox + col, oy - depth),
            Self::South => (ox + col, oy + depth),
            Self::East => (ox + depth, oy + col),
            Self::West => (ox - depth, oy + col),
        }
    }
}

struct Scan<'a> {
    map: &'a Map,
    cover: Option<&'a Grid<bool>>,
    origin: (i32, i32),
    radius: i32,
    quadrant: Quadrant,
    visible: &'a mut Grid<bool>,
}

impl Scan<'_> {
    /// Recursion depth is bounded by `radius`: rows past it are never
    /// scanned, and every tile in them would be out of range anyway.
    fn row(&mut self, mut row: Row) {
        if row.depth > self.radius {
            return;
        }
        let mut prev_wall = None;
        for col in row.cols() {
            let (x, y) = self.quadrant.to_map(self.origin, row.depth, col);
            let wall = !Tile::is_transparent(self.map.get(x, y))
                || self
                    .cover
                    .is_some_and(|cover| cover.get(x, y) == Some(&true));
            let in_range = row.depth * row.depth + col * col <= self.radius * self.radius;
            if in_range && (wall || row.is_symmetric(col)) {
                self.visible.set(x, y, true);
            }
            if prev_wall == Some(true) && !wall {
                row.start = Slope::at_tile_edge(row.depth, col);
            }
            if prev_wall == Some(false) && wall {
                let mut next = row.next();
                next.end = Slope::at_tile_edge(row.depth, col);
                self.row(next);
            }
            prev_wall = Some(wall);
        }
        if prev_wall == Some(false) {
            self.row(row.next());
        }
    }
}

/// Whether whatever stands at `at` is hidden from the player in tall grass:
/// seen only from the next tile (docs/plans/fights.md).
pub(crate) fn hidden_in_grass(state: &GameState, at: Position) -> bool {
    in_grass_beyond(
        &state.map,
        at,
        state.part::<Position>(state.player()).map(|p| *p),
    )
}

/// Whether `at` is grass and `from` (if any) more than a tile away.
pub(crate) fn in_grass_beyond(map: &Map, at: Position, from: Option<Position>) -> bool {
    map.get(at.x, at.y) == Some(&Tile::Grass)
        && from.is_some_and(|from| (from.x - at.x).abs().max((from.y - at.y).abs()) > 1)
}

#[cfg(test)]
mod tests {
    use rand::RngExt;

    use super::*;
    use crate::map::floor_candidates;
    use crate::assembly::tests::map::room;
    use crate::rng::Rngs;

    fn sees(view: &Grid<bool>, (x, y): (i32, i32)) -> bool {
        view.get(x, y) == Some(&true)
    }

    /// The test room with interior walls scattered from the seed's map
    /// stream, so each seed gives different shadows.
    fn scattered_map(seed: u64) -> Map {
        let mut rng = Rngs::new(seed, seed).map;
        let mut map = room();
        for _ in 0..80 {
            let x = rng.random_range(1..map.width - 1);
            let y = rng.random_range(1..map.height - 1);
            map.set(x, y, Tile::Wall);
        }
        map
    }

    #[test]
    fn tall_grass_is_seen_but_hides_what_is_past_it() {
        let mut state = crate::testkit::bare_state();
        state.map.set(3, 1, Tile::Grass);
        state.run(crate::command::Command::UpdateFov);
        assert_eq!(state.memory.visible.get(3, 1), Some(&true));
        assert_eq!(state.memory.visible.get(5, 1), Some(&false));
    }

    #[test]
    fn visibility_between_floor_tiles_is_symmetric() {
        for seed in 0..6 {
            let map = scattered_map(seed);
            let floors = floor_candidates(&map, &[]);
            let views: Vec<_> = floors.iter().map(|&at| compute(&map, at, RADIUS)).collect();
            let mut hidden_pairs = 0;
            for (i, &a) in floors.iter().enumerate() {
                for (j, &b) in floors.iter().enumerate().skip(i + 1) {
                    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
                    if dx * dx + dy * dy > RADIUS * RADIUS {
                        continue;
                    }
                    let (a_sees_b, b_sees_a) = (sees(&views[i], b), sees(&views[j], a));
                    assert_eq!(a_sees_b, b_sees_a, "seed {seed}: {a:?} <-> {b:?}");
                    hidden_pairs += usize::from(!a_sees_b);
                }
            }
            assert!(hidden_pairs > 0, "seed {seed}: the walls shadow something");
        }
    }

    /// An 11×11 walled room, viewer in the middle, one pillar two tiles
    /// north of it.
    fn pillar_room() -> (Map, (i32, i32)) {
        let mut map = Grid::new(11, 11, Tile::Floor);
        for i in 0..11 {
            for (x, y) in [(i, 0), (i, 10), (0, i), (10, i)] {
                map.set(x, y, Tile::Wall);
            }
        }
        map.set(5, 3, Tile::Wall);
        (map, (5, 5))
    }

    #[test]
    fn a_pillar_shadows_the_tiles_behind_it() {
        let (map, origin) = pillar_room();
        let view = compute(&map, origin, RADIUS);
        assert!(sees(&view, (5, 4)));
        assert!(sees(&view, (5, 3)), "the pillar itself");
        for behind in [(5, 2), (5, 1), (5, 0)] {
            assert!(!sees(&view, behind), "{behind:?}");
        }
        assert!(sees(&view, (4, 1)), "beside the shadow");
    }

    #[test]
    fn walls_bounding_the_view_are_visible() {
        let (map, origin) = pillar_room();
        let view = compute(&map, origin, RADIUS);
        for wall in [(0, 5), (10, 5), (5, 10), (0, 0), (10, 10), (2, 0)] {
            assert!(sees(&view, wall), "{wall:?}");
        }
        assert!(!sees(&view, (-1, 5)), "nothing off the map");
    }

    #[test]
    fn the_sight_radius_is_circular() {
        let map = Grid::new(30, 30, Tile::Floor);
        let view = compute(&map, (10, 10), RADIUS);
        assert!(sees(&view, (10 + RADIUS, 10)));
        assert!(!sees(&view, (11 + RADIUS, 10)));
        // Chebyshev 6, but 6² + 6² > 8².
        assert!(!sees(&view, (16, 16)));
        assert!(sees(&view, (15, 15)));
    }
}
