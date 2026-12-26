//! Zones (ADR 0009): fixed-size areas larger than the screen, each seeded
//! from the world seed and its coordinates, and the cellular-automata cave
//! generator that fills them.

use std::collections::VecDeque;

use rand::RngExt;
use rand_pcg::Pcg64;
use serde::Deserialize;

use crate::base::curve::Amount;
use crate::input::Dir;
use crate::map::{Grid, Terrain, Tile, floor_candidates};
use crate::rng::stream;

pub const ZONE_WIDTH: i32 = 160;
pub const ZONE_HEIGHT: i32 = 60;

/// Serde's default for a generator's size (ADR 0009).
pub fn zone_width() -> i32 {
    ZONE_WIDTH
}

/// Serde's default for a generator's size (ADR 0009).
pub fn zone_height() -> i32 {
    ZONE_HEIGHT
}

/// Failed generation attempts before settling for the one with the most
/// floor. Bounded so a bad parameter file can't hang world creation.
pub const CAVE_ATTEMPTS: u64 = 10;

/// A zone's place in the world. Only `START` exists so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneCoord {
    pub x: i32,
    pub y: i32,
}

impl ZoneCoord {
    pub const START: ZoneCoord = ZoneCoord { x: 0, y: 0 };
}

/// SplitMix64's output function: a fixed bijection on `u64` that spreads
/// every input bit over the whole output. Written out rather than taken from
/// `std::hash`, whose algorithms may change between Rust releases.
fn splitmix64(value: u64) -> u64 {
    let mut z = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Derives a child seed: `splitmix64(seed ^ splitmix64(value))`. For a fixed
/// `seed`, distinct `value`s always give distinct results.
pub fn mix(seed: u64, value: u64) -> u64 {
    splitmix64(seed ^ splitmix64(value))
}

/// `mix(mix(world_seed, x), y)`, with each coordinate's bits taken as `u32`.
/// Nesting keeps (x, y) and (y, x) apart.
pub fn zone_seed(world_seed: u64, zone: ZoneCoord) -> u64 {
    let bits = |coord: i32| u64::from(coord.cast_unsigned());
    mix(mix(world_seed, bits(zone.x)), bits(zone.y))
}

/// Tuning for `generate_cave`, part of a dungeon's data (`data/dungeons/`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaveParams {
    /// Chance, in hundredths, that an interior tile starts as wall, by floor: the cave opens and
    /// narrows with depth (docs/plans/strata.md).
    pub wall_chance: Amount,
    /// How many cave regions besides the largest are kept and joined by tunnels, by floor
    /// (docs/plans/strata.md); none draws nothing, so the floor is the floor it was.
    #[serde(default)]
    pub warren: Amount,
    /// Chance, in hundredths, that a tile of the right half starts as its left-right mirror image,
    /// by floor (docs/plans/strata.md, the mirrored deep): at 100 the floor answers itself, so a
    /// player who reads it knows the half they have not seen. 0 draws nothing, so the floor is the
    /// floor it was.
    #[serde(default)]
    pub mirror: Amount,
    /// Smoothing passes.
    pub iterations: u32,
    /// A floor tile with at least this many wall neighbours (of 8; outside
    /// the zone counts as wall) becomes wall.
    pub wall_birth: u32,
    /// A wall tile with at least this many wall neighbours stays wall.
    pub wall_survival: u32,
    /// Share of the zone the kept cave must cover, or the attempt is retried.
    pub min_floor_fraction: f64,
    /// The floor's size in tiles (docs/plans/longer-floors.md); a zone's when absent (ADR 0009).
    #[serde(default = "crate::zone::zone_width")]
    pub width: i32,
    #[serde(default = "crate::zone::zone_height")]
    pub height: i32,
}

impl CaveParams {
    /// Whether these parameters can generate a cave, and why not.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.width < 20 || self.height < 10 {
            return Err("width must be at least 20 and height at least 10");
        }
        self.wall_chance.check()?;
        self.warren.check()?;
        self.mirror.check()?;
        let most = |amount: &Amount| match amount {
            Amount::Flat(value) => *value,
            Amount::Curve(points) => points.iter().map(|&(_, value)| value).max().unwrap_or(0),
        };
        if most(&self.wall_chance) > 100 {
            return Err("wall_chance is in hundredths, at most 100");
        }
        if most(&self.mirror) > 100 {
            return Err("mirror is in hundredths, at most 100");
        }
        if !(0.0..=1.0).contains(&self.min_floor_fraction) {
            return Err("min_floor_fraction must be between 0 and 1");
        }
        if self.wall_birth > 8 || self.wall_survival > 8 {
            return Err("wall_birth and wall_survival count neighbours, at most 8");
        }
        Ok(())
    }
}

/// A `width` × `height` cave (a zone's by default): solid border, one 8-connected floor
/// region. Attempt `n` draws only from `Pcg64::new(mix(zone_seed, n),
/// stream::MAP)`; the first attempt whose cave covers
/// `min_floor_fraction` wins, else the attempt with the most floor (the
/// first, on ties). Returns the winning attempt's stream, advanced past
/// generation, to become `Rngs::map`.
pub fn generate_cave(zone_seed: u64, params: &CaveParams, floor: u32) -> (Terrain, Pcg64) {
    // `45.0 / 100.0` is the same `f64` as `0.45`, so a flat 45 draws what 0.45 did.
    let wall_chance = f64::from(params.wall_chance.at(floor)) / 100.0;
    let warren = params.warren.at(floor);
    let mirror = params.mirror.at(floor);
    let wanted = params.min_floor_fraction * f64::from(params.width * params.height);
    let attempt = |n| {
        let mut rng = Pcg64::new(u128::from(mix(zone_seed, n)), stream::MAP);
        let (terrain, floor) = cave_attempt(&mut rng, params, wall_chance, warren, mirror);
        (floor, terrain, rng)
    };
    let mut best = attempt(0);
    for n in 1..CAVE_ATTEMPTS {
        if best.0 as f64 >= wanted {
            break;
        }
        let next = attempt(n);
        if next.0 > best.0 {
            best = next;
        }
    }
    (best.1, best.2)
}

/// One try: random fill, the right half mirrored with chance `mirror` in hundredths, smoothing,
/// then the largest region kept (and `warren` more, joined). Returns the map and its floor count
/// (at least 1).
fn cave_attempt(
    rng: &mut Pcg64,
    params: &CaveParams,
    wall_chance: f64,
    warren: u32,
    mirror: u32,
) -> (Terrain, usize) {
    let mut terrain = Grid::new(params.width, params.height, Tile::Wall);
    for y in 1..params.height - 1 {
        for x in 1..params.width - 1 {
            if rng.random_range(0.0..1.0) >= wall_chance {
                terrain.set(x, y, Tile::Floor);
            }
        }
    }
    // Before smoothing, which treats left and right alike, so an exact mirror stays one.
    if mirror > 0 {
        for y in 1..params.height - 1 {
            for x in params.width / 2..params.width - 1 {
                let twin = params.width - 1 - x;
                if rng.random_range(0..100) < mirror
                    && let Some(&tile) = terrain.get(twin, y)
                {
                    terrain.set(x, y, tile);
                }
            }
        }
    }
    for _ in 0..params.iterations {
        terrain = smooth(&terrain, params);
    }
    let floor = keep_regions(&mut terrain, rng, warren);
    (terrain, floor)
}

/// One cellular-automata pass over the interior; the border stays wall.
fn smooth(terrain: &Terrain, params: &CaveParams) -> Terrain {
    let mut next = Grid::new(terrain.width, terrain.height, Tile::Wall);
    for y in 1..terrain.height - 1 {
        for x in 1..terrain.width - 1 {
            let walls = Dir::ALL
                .into_iter()
                .filter(|dir| {
                    let (dx, dy) = dir.delta();
                    terrain.get(x + dx, y + dy) != Some(&Tile::Floor)
                })
                .count() as u32;
            let threshold = if terrain.get(x, y) == Some(&Tile::Wall) {
                params.wall_survival
            } else {
                params.wall_birth
            };
            if walls < threshold {
                next.set(x, y, Tile::Floor);
            }
        }
    }
    next
}

/// The smallest region a warren keeps besides the largest.
pub const WARREN_MIN: usize = 40;

/// Walls in every floor region but the largest (the first found in
/// row-major order, on ties) and the next `warren` of at least `WARREN_MIN` tiles, largest
/// first; each kept one is joined to the nearest already joined by a tunnel. Returns the
/// floor count. With `warren` 0 it draws nothing. With no floor at all it opens the centre
/// tile, so a zone always has somewhere to stand.
fn keep_regions(terrain: &mut Terrain, rng: &mut Pcg64, warren: u32) -> usize {
    let mut seen = Grid::new(terrain.width, terrain.height, false);
    let mut regions: Vec<Vec<(i32, i32)>> = Vec::new();
    for start in floor_candidates(terrain, &[]) {
        if seen.get(start.0, start.1) == Some(&true) {
            continue;
        }
        regions.push(region(terrain, start, &mut seen));
    }
    // Stable, so the first found wins a tie.
    regions.sort_by_key(|region| std::cmp::Reverse(region.len()));
    if regions.is_empty() {
        terrain.set(terrain.width / 2, terrain.height / 2, Tile::Floor);
        return 1;
    }
    let kept: Vec<Vec<(i32, i32)>> = regions
        .into_iter()
        .enumerate()
        .filter(|(i, region)| *i == 0 || (*i <= warren as usize && region.len() >= WARREN_MIN))
        .map(|(_, region)| region)
        .collect();
    let mut keep = Grid::new(terrain.width, terrain.height, false);
    for &(x, y) in kept.iter().flatten() {
        keep.set(x, y, true);
    }
    for (x, y) in floor_candidates(terrain, &[]) {
        if keep.get(x, y) != Some(&true) {
            terrain.set(x, y, Tile::Wall);
        }
    }
    if kept.len() == 1 {
        return kept[0].len();
    }
    let mut joined = kept[0].clone();
    for next in &kept[1..] {
        type Pair = (i32, (i32, i32), (i32, i32));
        let mut best: Option<Pair> = None;
        for &a in &joined {
            for &b in next {
                let gap = (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2);
                if best.is_none_or(|(least, ..)| gap < least) {
                    best = Some((gap, a, b));
                }
            }
        }
        if let Some((_, from, to)) = best {
            tunnel(terrain, rng, from, to);
        }
        joined.extend(next.iter().copied());
    }
    floor_candidates(terrain, &[]).len()
}

/// Cuts a tunnel from `from` to `to`: each step goes toward the goal two times in three and
/// sideways one in three (a step along the shorter axis, when there is distance on it), 1
/// wide and 2 wide where the walk turns.
fn tunnel(terrain: &mut Terrain, rng: &mut Pcg64, from: (i32, i32), to: (i32, i32)) {
    let mut pos = from;
    let mut last: Option<bool> = None;
    while pos != to {
        let (dx, dy) = (to.0 - pos.0, to.1 - pos.1);
        let along_x = dx.abs() >= dy.abs();
        let sideways = rng.random_range(0..3) == 2;
        let perpendicular = if along_x { dy } else { dx };
        let horizontal = if sideways && perpendicular != 0 {
            !along_x
        } else {
            along_x
        };
        if horizontal {
            pos.0 += dx.signum();
        } else {
            pos.1 += dy.signum();
        }
        terrain.set(pos.0, pos.1, Tile::Floor);
        if last.is_some_and(|before| before != horizontal) {
            for (ox, oy) in [(1, 0), (0, 1), (1, 1)] {
                let (x, y) = (pos.0 + ox, pos.1 + oy);
                if x < terrain.width - 1 && y < terrain.height - 1 {
                    terrain.set(x, y, Tile::Floor);
                }
            }
        }
        last = Some(horizontal);
    }
}

/// Open tiles among the eight round `(x, y)`.
pub fn open_around(terrain: &Terrain, x: i32, y: i32) -> usize {
    Dir::ALL
        .into_iter()
        .filter(|dir| {
            let (dx, dy) = dir.delta();
            Tile::is_open(terrain.get(x + dx, y + dy))
        })
        .count()
}

/// Whether `(x, y)` is a tunnel's mouth: a 1-wide way (walls on both sides, open along it)
/// with a chamber (floor with at least six open neighbours) at one end.
pub fn is_mouth(terrain: &Terrain, x: i32, y: i32) -> bool {
    if !matches!(terrain.get(x, y), Some(Tile::Floor | Tile::Rubble)) {
        return false;
    }
    let wall = |dx: i32, dy: i32| terrain.get(x + dx, y + dy) == Some(&Tile::Wall);
    let chamber = |dx: i32, dy: i32| {
        terrain.get(x + dx, y + dy) == Some(&Tile::Floor)
            && open_around(terrain, x + dx, y + dy) >= 6
    };
    (wall(0, -1) && wall(0, 1) && (chamber(-1, 0) || chamber(1, 0)))
        || (wall(-1, 0) && wall(1, 0) && (chamber(0, -1) || chamber(0, 1)))
}

/// Every floor tile reachable from `start` in 8-way steps (how things
/// move), marking each in `seen`. Closed doors and rubble are walked through
/// but never listed, so nothing is placed on one.
pub fn region(terrain: &Terrain, start: (i32, i32), seen: &mut Grid<bool>) -> Vec<(i32, i32)> {
    let mut found = Vec::new();
    if terrain.get(start.0, start.1) != Some(&Tile::Floor) {
        return found;
    }
    seen.set(start.0, start.1, true);
    let mut queue = VecDeque::from([start]);
    let mut steps = 0usize;
    while let Some((x, y)) = queue.pop_front() {
        steps += 1;
        if steps > crate::MAX_ITERATIONS {
            break;
        }
        if terrain.get(x, y) == Some(&Tile::Floor) {
            found.push((x, y));
        }
        for dir in Dir::ALL {
            let (dx, dy) = dir.delta();
            let next = (x + dx, y + dy);
            if matches!(
                terrain.get(next.0, next.1),
                Some(Tile::Floor | Tile::Door | Tile::Rubble)
            ) && seen.get(next.0, next.1) == Some(&false)
            {
                seen.set(next.0, next.1, true);
                queue.push_back(next);
            }
        }
    }
    found
}

/// The floor tile nearest the map's centre by straight-line distance; ties
/// go to the first in row-major order.
pub fn start_position(terrain: &Terrain) -> Option<(i32, i32)> {
    let (cx, cy) = (terrain.width / 2, terrain.height / 2);
    floor_candidates(terrain, &[])
        .into_iter()
        .min_by_key(|&(x, y)| (x - cx).pow(2) + (y - cy).pow(2))
}

/// Turns the floor tile farthest from `start` (in steps; BFS order breaks
/// ties) into the stairs down, so reaching them means crossing the floor. Draws no
/// randomness, so placing it changes no stream. Returns where it went;
/// `None` if `start` has no other floor to reach.
pub fn place_stairs_down(terrain: &mut Terrain, start: (i32, i32)) -> Option<(i32, i32)> {
    let mut seen = Grid::new(terrain.width, terrain.height, false);
    let exit = region(terrain, start, &mut seen)
        .last()
        .copied()
        .filter(|&at| at != start)?;
    terrain.set(exit.0, exit.1, Tile::StairsDown);
    Some(exit)
}

/// Turns a floor tile into the stairs up of a way-landing: beside the stairs
/// `down` (2..=4 tiles, Chebyshev) at the far side of the walk from `arrival`,
/// so the floor is paid either way and banking or pushing on is one choice made
/// in one place. Without a `down` (the bottom) the farthest tile. Never on
/// `keep_off` (a vault's footprint); falls back to any tile but `down`, then to
/// the arrival. Draws no randomness. Returns where it went.
pub fn place_stairs_up(
    terrain: &mut Terrain,
    arrival: (i32, i32),
    down: Option<(i32, i32)>,
    keep_off: &[(i32, i32)],
) -> (i32, i32) {
    let mut seen = Grid::new(terrain.width, terrain.height, false);
    let open: Vec<_> = region(terrain, arrival, &mut seen)
        .into_iter()
        .filter(|at| !keep_off.contains(at))
        .collect();
    let beside = |at: &&(i32, i32)| {
        down.is_some_and(|d| {
            let gap = (at.0 - d.0).abs().max((at.1 - d.1).abs());
            (2..=4).contains(&gap)
        })
    };
    let at = match down {
        Some(d) => open
            .iter()
            .rfind(beside)
            .or_else(|| open.iter().rfind(|&&at| at != d)),
        None => open.last(),
    }
    .copied()
    .unwrap_or(arrival);
    terrain.set(at.0, at.1, Tile::StairsUp);
    at
}
