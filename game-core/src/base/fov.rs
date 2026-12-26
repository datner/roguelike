//! What perception reads. The rules that compute it stay in `fov`, which
//! re-exports this (ADR 0038).

use std::ops::RangeInclusive;

use hecs::Entity;

use crate::base::map::{Grid, Terrain, Tile};
use crate::base::state::Reads;

/// How far the line of sight is followed from the player: no creature's eyes
/// reach farther (`Eyes.far`, checked at load). [Claude] draft.
pub const FAR: i32 = 20;

/// What perception reads: the world, the map and the player's view. Built by
/// `GameState::sight` or `Ctx::sight`, so a handler perceives with a `Ctx`
/// alone (ADR 0038).
#[derive(Clone, Copy)]
pub struct Sight<'a> {
    pub reads: Reads<'a>,
    pub map: &'a Terrain,
    pub visible: &'a Grid<bool>,
    /// In line of the player (`Memory::los`).
    pub los: &'a Grid<bool>,
    /// Lit (`Memory::lit`).
    pub lit: &'a Grid<bool>,
    pub player: Entity,
}

/// Which tiles of `map` are visible from `origin` within `radius`. Anything
/// but floor is opaque (off-map included); opaque tiles bounding the view
/// are themselves visible.
pub fn compute(terrain: &Terrain, origin: (i32, i32), radius: i32) -> Grid<bool> {
    scan(terrain, None, origin, radius)
}

/// `compute`, with the tiles of `cover` opaque as well (and seen, as a wall).
pub fn scan(
    terrain: &Terrain,
    cover: Option<&Grid<bool>>,
    origin: (i32, i32),
    radius: i32,
) -> Grid<bool> {
    let mut visible = Grid::new(terrain.width, terrain.height, false);
    visible.set(origin.0, origin.1, true);
    for quadrant in Quadrant::ALL {
        let mut scan = Scan {
            map: terrain,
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
    map: &'a Terrain,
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
        if row.depth > self.radius || row.depth > crate::MAX_DEPTH as i32 {
            return;
        }
        let mut prev_wall = None;
        for col in row.cols().take(crate::MAX_ITERATIONS) {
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
