//! Zones (ADR 0009): fixed-size areas larger than the screen, each seeded
//! from the world seed and its coordinates, and the cellular-automata cave
//! generator that fills them.

use std::collections::VecDeque;

use rand::RngExt;
use rand_pcg::Pcg64;
use serde::Deserialize;

use crate::base::dungeon::Amount;
use crate::input::Dir;
use crate::map::{Grid, Map, Tile, floor_candidates};
use crate::rng::stream;

pub const ZONE_WIDTH: i32 = 160;
pub const ZONE_HEIGHT: i32 = 60;

/// Serde's default for a generator's size (ADR 0009).
pub(crate) fn zone_width() -> i32 {
    ZONE_WIDTH
}

/// Serde's default for a generator's size (ADR 0009).
pub(crate) fn zone_height() -> i32 {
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
pub fn generate_cave(zone_seed: u64, params: &CaveParams, floor: u32) -> (Map, Pcg64) {
    // `45.0 / 100.0` is the same `f64` as `0.45`, so a flat 45 draws what 0.45 did.
    let wall_chance = f64::from(params.wall_chance.at(floor)) / 100.0;
    let warren = params.warren.at(floor);
    let mirror = params.mirror.at(floor);
    let wanted = params.min_floor_fraction * f64::from(params.width * params.height);
    let attempt = |n| {
        let mut rng = Pcg64::new(u128::from(mix(zone_seed, n)), stream::MAP);
        let (map, floor) = cave_attempt(&mut rng, params, wall_chance, warren, mirror);
        (floor, map, rng)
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
) -> (Map, usize) {
    let mut map = Grid::new(params.width, params.height, Tile::Wall);
    for y in 1..params.height - 1 {
        for x in 1..params.width - 1 {
            if rng.random_range(0.0..1.0) >= wall_chance {
                map.set(x, y, Tile::Floor);
            }
        }
    }
    // Before smoothing, which treats left and right alike, so an exact mirror stays one.
    if mirror > 0 {
        for y in 1..params.height - 1 {
            for x in params.width / 2..params.width - 1 {
                let twin = params.width - 1 - x;
                if rng.random_range(0..100) < mirror
                    && let Some(&tile) = map.get(twin, y)
                {
                    map.set(x, y, tile);
                }
            }
        }
    }
    for _ in 0..params.iterations {
        map = smooth(&map, params);
    }
    let floor = keep_regions(&mut map, rng, warren);
    (map, floor)
}

/// One cellular-automata pass over the interior; the border stays wall.
fn smooth(map: &Map, params: &CaveParams) -> Map {
    let mut next = Grid::new(map.width, map.height, Tile::Wall);
    for y in 1..map.height - 1 {
        for x in 1..map.width - 1 {
            let walls = Dir::ALL
                .into_iter()
                .filter(|dir| {
                    let (dx, dy) = dir.delta();
                    map.get(x + dx, y + dy) != Some(&Tile::Floor)
                })
                .count() as u32;
            let threshold = if map.get(x, y) == Some(&Tile::Wall) {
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
fn keep_regions(map: &mut Map, rng: &mut Pcg64, warren: u32) -> usize {
    let mut seen = Grid::new(map.width, map.height, false);
    let mut regions: Vec<Vec<(i32, i32)>> = Vec::new();
    for start in floor_candidates(map, &[]) {
        if seen.get(start.0, start.1) == Some(&true) {
            continue;
        }
        regions.push(region(map, start, &mut seen));
    }
    // Stable, so the first found wins a tie.
    regions.sort_by_key(|region| std::cmp::Reverse(region.len()));
    if regions.is_empty() {
        map.set(map.width / 2, map.height / 2, Tile::Floor);
        return 1;
    }
    let kept: Vec<Vec<(i32, i32)>> = regions
        .into_iter()
        .enumerate()
        .filter(|(i, region)| *i == 0 || (*i <= warren as usize && region.len() >= WARREN_MIN))
        .map(|(_, region)| region)
        .collect();
    let mut keep = Grid::new(map.width, map.height, false);
    for &(x, y) in kept.iter().flatten() {
        keep.set(x, y, true);
    }
    for (x, y) in floor_candidates(map, &[]) {
        if keep.get(x, y) != Some(&true) {
            map.set(x, y, Tile::Wall);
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
            tunnel(map, rng, from, to);
        }
        joined.extend(next.iter().copied());
    }
    floor_candidates(map, &[]).len()
}

/// Cuts a tunnel from `from` to `to`: each step goes toward the goal two times in three and
/// sideways one in three (a step along the shorter axis, when there is distance on it), 1
/// wide and 2 wide where the walk turns.
fn tunnel(map: &mut Map, rng: &mut Pcg64, from: (i32, i32), to: (i32, i32)) {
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
        map.set(pos.0, pos.1, Tile::Floor);
        if last.is_some_and(|before| before != horizontal) {
            for (ox, oy) in [(1, 0), (0, 1), (1, 1)] {
                let (x, y) = (pos.0 + ox, pos.1 + oy);
                if x < map.width - 1 && y < map.height - 1 {
                    map.set(x, y, Tile::Floor);
                }
            }
        }
        last = Some(horizontal);
    }
}

/// Open tiles among the eight round `(x, y)`.
pub(crate) fn open_around(map: &Map, x: i32, y: i32) -> usize {
    Dir::ALL
        .into_iter()
        .filter(|dir| {
            let (dx, dy) = dir.delta();
            Tile::is_open(map.get(x + dx, y + dy))
        })
        .count()
}

/// Whether `(x, y)` is a tunnel's mouth: a 1-wide way (walls on both sides, open along it)
/// with a chamber (floor with at least six open neighbours) at one end.
pub(crate) fn is_mouth(map: &Map, x: i32, y: i32) -> bool {
    if !matches!(map.get(x, y), Some(Tile::Floor | Tile::Rubble)) {
        return false;
    }
    let wall = |dx: i32, dy: i32| map.get(x + dx, y + dy) == Some(&Tile::Wall);
    let chamber = |dx: i32, dy: i32| {
        map.get(x + dx, y + dy) == Some(&Tile::Floor) && open_around(map, x + dx, y + dy) >= 6
    };
    (wall(0, -1) && wall(0, 1) && (chamber(-1, 0) || chamber(1, 0)))
        || (wall(-1, 0) && wall(1, 0) && (chamber(0, -1) || chamber(0, 1)))
}

/// Every floor tile reachable from `start` in 8-way steps (how things
/// move), marking each in `seen`. Closed doors and rubble are walked through
/// but never listed, so nothing is placed on one.
pub(crate) fn region(map: &Map, start: (i32, i32), seen: &mut Grid<bool>) -> Vec<(i32, i32)> {
    let mut found = Vec::new();
    if map.get(start.0, start.1) != Some(&Tile::Floor) {
        return found;
    }
    seen.set(start.0, start.1, true);
    let mut queue = VecDeque::from([start]);
    while let Some((x, y)) = queue.pop_front() {
        if map.get(x, y) == Some(&Tile::Floor) {
            found.push((x, y));
        }
        for dir in Dir::ALL {
            let (dx, dy) = dir.delta();
            let next = (x + dx, y + dy);
            if matches!(
                map.get(next.0, next.1),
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
pub fn start_position(map: &Map) -> Option<(i32, i32)> {
    let (cx, cy) = (map.width / 2, map.height / 2);
    floor_candidates(map, &[])
        .into_iter()
        .min_by_key(|&(x, y)| (x - cx).pow(2) + (y - cy).pow(2))
}

/// Turns the floor tile farthest from `start` (in steps; BFS order breaks
/// ties) into the stairs down, so reaching them means crossing the floor. Draws no
/// randomness, so placing it changes no stream. Returns where it went;
/// `None` if `start` has no other floor to reach.
pub fn place_stairs_down(map: &mut Map, start: (i32, i32)) -> Option<(i32, i32)> {
    let mut seen = Grid::new(map.width, map.height, false);
    let exit = region(map, start, &mut seen)
        .last()
        .copied()
        .filter(|&at| at != start)?;
    map.set(exit.0, exit.1, Tile::StairsDown);
    Some(exit)
}

/// Turns a floor tile into the stairs up of a way-landing: beside the stairs
/// `down` (2..=4 tiles, Chebyshev) at the far side of the walk from `arrival`,
/// so the floor is paid either way and banking or pushing on is one choice made
/// in one place. Without a `down` (the bottom) the farthest tile. Never on
/// `keep_off` (a vault's footprint); falls back to any tile but `down`, then to
/// the arrival. Draws no randomness. Returns where it went.
pub(crate) fn place_stairs_up(
    map: &mut Map,
    arrival: (i32, i32),
    down: Option<(i32, i32)>,
    keep_off: &[(i32, i32)],
) -> (i32, i32) {
    let mut seen = Grid::new(map.width, map.height, false);
    let open: Vec<_> = region(map, arrival, &mut seen)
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
    map.set(at.0, at.1, Tile::StairsUp);
    at
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn corridor() -> Map {
        let mut map = Grid::new(12, 3, Tile::Wall);
        for x in 1..11 {
            map.set(x, 1, Tile::Floor);
        }
        map
    }

    #[test]
    fn stairs_up_stand_beside_the_stairs_down() {
        let mut map = corridor();
        map.set(10, 1, Tile::StairsDown);
        assert_eq!(
            place_stairs_up(&mut map, (1, 1), Some((10, 1)), &[]),
            (8, 1)
        );
        assert_eq!(map.get(8, 1), Some(&Tile::StairsUp));
    }

    #[test]
    fn stairs_up_on_the_bottom_are_farthest() {
        let mut map = corridor();
        assert_eq!(place_stairs_up(&mut map, (1, 1), None, &[]), (10, 1));
    }

    #[test]
    fn stairs_up_keep_off_a_vault() {
        let mut map = corridor();
        map.set(10, 1, Tile::StairsDown);
        assert_eq!(
            place_stairs_up(&mut map, (1, 1), Some((10, 1)), &[(8, 1)]),
            (7, 1)
        );
    }

    #[test]
    fn stairs_up_fall_back_to_the_arrival() {
        let mut lone = Grid::new(3, 3, Tile::Wall);
        lone.set(1, 1, Tile::Floor);
        assert_eq!(place_stairs_up(&mut lone, (1, 1), None, &[]), (1, 1));
        assert_eq!(lone.get(1, 1), Some(&Tile::StairsUp));
    }

    #[test]
    fn the_stairs_down_are_the_farthest_floor_from_the_start() {
        let mut map = Grid::new(7, 3, Tile::Wall);
        for x in 1..6 {
            map.set(x, 1, Tile::Floor);
        }
        assert_eq!(place_stairs_down(&mut map, (2, 1)), Some((5, 1)));
        assert_eq!(map.get(5, 1), Some(&Tile::StairsDown));

        let mut lone = Grid::new(3, 3, Tile::Wall);
        lone.set(1, 1, Tile::Floor);
        assert_eq!(place_stairs_down(&mut lone, (1, 1)), None);
        assert_eq!(lone.get(1, 1), Some(&Tile::Floor));
    }

    fn warren_cave(warren: u32) -> CaveParams {
        CaveParams {
            wall_chance: Amount::Flat(52),
            warren: Amount::Flat(warren),
            ..test_cave()
        }
    }

    #[test]
    fn a_warren_is_one_region() {
        for warren in 1..=6 {
            for seed in 0..20 {
                let (map, _) = generate_cave(seed, &warren_cave(warren), 1);
                let arrival = start_position(&map).unwrap();
                let mut with_stairs = map.clone();
                let stairs = place_stairs_down(&mut with_stairs, arrival);
                let mut seen = Grid::new(map.width, map.height, false);
                let reached = region(&map, arrival, &mut seen);
                assert_eq!(
                    reached.len(),
                    floor_candidates(&map, &[]).len(),
                    "warren {warren} seed {seed}"
                );
                assert!(stairs.is_none_or(|at| reached.contains(&at)));
            }
        }
    }

    #[test]
    fn a_cave_with_no_warren_is_the_cave_it_was() {
        let absent = ron::from_str::<CaveParams>(
            "(wall_chance: 52, iterations: 5, wall_birth: 5, wall_survival: 4, min_floor_fraction: 0.35)",
        )
        .unwrap();
        let zero = CaveParams {
            warren: Amount::Flat(0),
            ..absent.clone()
        };
        for seed in 0..10 {
            let (a, rng_a) = generate_cave(seed, &absent, 1);
            let (b, rng_b) = generate_cave(seed, &zero, 1);
            assert_eq!(a.cells(), b.cells());
            assert_eq!(rng_a, rng_b);
        }
    }

    fn mirrored(mirror: u32) -> CaveParams {
        CaveParams {
            mirror: Amount::Flat(mirror),
            ..test_cave()
        }
    }

    #[test]
    fn at_mirror_100_a_cave_is_its_own_mirror_image() {
        for seed in 0..20 {
            let (map, _) = generate_cave(seed, &mirrored(100), 1);
            for y in 0..map.height {
                for x in 0..map.width {
                    assert_eq!(
                        map.get(x, y),
                        map.get(map.width - 1 - x, y),
                        "seed {seed} at ({x}, {y})"
                    );
                }
            }
        }
    }

    #[test]
    fn at_mirror_0_a_cave_is_the_cave_it_was() {
        let absent = ron::from_str::<CaveParams>(
            "(wall_chance: 45, iterations: 5, wall_birth: 5, wall_survival: 4, min_floor_fraction: 0.35)",
        )
        .unwrap();
        let by_curve = CaveParams {
            mirror: Amount::Curve(vec![(6, 0), (7, 90), (9, 100)]),
            ..absent.clone()
        };
        for seed in 0..10 {
            let (a, rng_a) = generate_cave(seed, &absent, 1);
            let (b, rng_b) = generate_cave(seed, &mirrored(0), 1);
            let (c, rng_c) = generate_cave(seed, &by_curve, 6);
            assert_eq!(a.cells(), b.cells());
            assert_eq!(a.cells(), c.cells());
            assert_eq!(rng_a, rng_b);
            assert_eq!(rng_a, rng_c);
        }
    }

    #[test]
    fn a_partial_mirror_is_between_none_and_whole() {
        let matching = |map: &Map| {
            (0..map.height)
                .flat_map(|y| (0..map.width).map(move |x| (x, y)))
                .filter(|&(x, y)| map.get(x, y) == map.get(map.width - 1 - x, y))
                .count()
        };
        let (none, half) = (0..10).fold((0, 0), |(none, half), seed| {
            (
                none + matching(&generate_cave(seed, &mirrored(0), 1).0),
                half + matching(&generate_cave(seed, &mirrored(90), 1).0),
            )
        });
        assert!(half > none, "{half} > {none}");
    }

    /// A warren floor with at least one tunnel mouth.
    fn a_warren_floor() -> Map {
        (0..40)
            .map(|seed| generate_cave(seed, &warren_cave(6), 1).0)
            .find(|map| (0..map.height).any(|y| (0..map.width).any(|x| is_mouth(map, x, y))))
            .expect("some warren has a tunnel mouth")
    }

    #[test]
    fn a_barricade_lies_across_a_tunnel_and_can_be_walked() {
        let mut map = a_warren_floor();
        let arrival = start_position(&map).unwrap();
        let floor = floor_candidates(&map, &[]).len();
        let mut rng = Pcg64::new(1, stream::MAP);
        crate::dive::barricade(&mut map, &mut rng, 1, arrival);
        let rubble: Vec<_> = (0..map.height)
            .flat_map(|y| (0..map.width).map(move |x| (x, y)))
            .filter(|&(x, y)| map.get(x, y) == Some(&Tile::Rubble))
            .collect();
        assert_eq!(rubble.len(), 1);
        let (x, y) = rubble[0];
        let walled = |dx: i32, dy: i32| map.get(x + dx, y + dy) == Some(&Tile::Wall);
        assert!((walled(0, -1) && walled(0, 1)) || (walled(-1, 0) && walled(1, 0)));
        // Rubble is walked through, so the floor is still one region.
        let mut seen = Grid::new(map.width, map.height, false);
        assert_eq!(region(&map, arrival, &mut seen).len(), floor - 1);
        assert!(Tile::is_open(map.get(x, y)));
    }

    #[test]
    fn a_mouth_is_inside_a_chamber_beside_a_tunnel() {
        let map = a_warren_floor();
        let spots = crate::base::dungeon::Spot::Mouth.candidates(&map);
        assert!(!spots.is_empty());
        for (x, y) in spots {
            assert_eq!(map.get(x, y), Some(&Tile::Floor));
            assert!(open_around(&map, x, y) >= 6);
            assert!((-2..=2).any(|dy| (-2..=2).any(|dx| is_mouth(&map, x + dx, y + dy))));
        }
    }

    /// Same values as the shipped caves, inline so retuning the data file
    /// can't break tests that only need some cave.
    pub(crate) fn test_cave() -> CaveParams {
        CaveParams {
            wall_chance: Amount::Flat(45),
            warren: Amount::Flat(0),
            mirror: Amount::Flat(0),
            iterations: 5,
            wall_birth: 5,
            wall_survival: 4,
            min_floor_fraction: 0.35,
            width: ZONE_WIDTH,
            height: ZONE_HEIGHT,
        }
    }

    #[test]
    fn generator_size_cave_follows_its_params() {
        let params = CaveParams {
            width: 90,
            height: 40,
            ..test_cave()
        };
        let map = generate_cave(7, &params, 1).0;
        assert_eq!((map.width, map.height), (90, 40));
        for x in 0..90 {
            assert_eq!(map.get(x, 0), Some(&Tile::Wall));
            assert_eq!(map.get(x, 39), Some(&Tile::Wall));
        }
        for y in 0..40 {
            assert_eq!(map.get(0, y), Some(&Tile::Wall));
            assert_eq!(map.get(89, y), Some(&Tile::Wall));
        }
    }

    #[test]
    fn generator_size_defaults_to_a_zone() {
        let params = ron::from_str::<CaveParams>(
            "(wall_chance: 45, iterations: 5, wall_birth: 5, wall_survival: 4, min_floor_fraction: 0.35)",
        )
        .unwrap();
        assert_eq!((params.width, params.height), (ZONE_WIDTH, ZONE_HEIGHT));
    }

    #[test]
    fn generator_size_too_small_is_refused() {
        let params = CaveParams {
            width: 10,
            ..test_cave()
        };
        assert!(params.check().is_err());
    }

    fn cave(world_seed: u64, zone: ZoneCoord) -> Map {
        generate_cave(zone_seed(world_seed, zone), &test_cave(), 1).0
    }

    #[test]
    fn the_same_seed_gives_the_same_cave_and_stream() {
        let seed = zone_seed(42, ZoneCoord::START);
        let (map_a, rng_a) = generate_cave(seed, &test_cave(), 1);
        let (map_b, rng_b) = generate_cave(seed, &test_cave(), 1);
        assert_eq!(map_a.cells(), map_b.cells());
        assert_eq!(rng_a, rng_b);
    }

    #[test]
    fn other_zone_coordinates_give_other_caves() {
        let start = cave(42, ZoneCoord::START);
        for zone in [
            ZoneCoord { x: 1, y: 0 },
            ZoneCoord { x: 0, y: 1 },
            ZoneCoord { x: -1, y: 0 },
        ] {
            assert_ne!(start, cave(42, zone), "{zone:?}");
        }
        assert_ne!(
            zone_seed(42, ZoneCoord { x: 1, y: 2 }),
            zone_seed(42, ZoneCoord { x: 2, y: 1 })
        );
        assert_ne!(start, cave(43, ZoneCoord::START));
    }

    #[test]
    fn caves_are_walled_connected_and_big_enough() {
        let params = test_cave();
        for world_seed in 0..8 {
            let map = cave(world_seed, ZoneCoord::START);
            assert_eq!((map.width, map.height), (ZONE_WIDTH, ZONE_HEIGHT));
            for x in 0..map.width {
                assert_eq!(map.get(x, 0), Some(&Tile::Wall));
                assert_eq!(map.get(x, map.height - 1), Some(&Tile::Wall));
            }
            for y in 0..map.height {
                assert_eq!(map.get(0, y), Some(&Tile::Wall));
                assert_eq!(map.get(map.width - 1, y), Some(&Tile::Wall));
            }

            let floor = floor_candidates(&map, &[]);
            let start = start_position(&map).unwrap();
            let mut seen = Grid::new(map.width, map.height, false);
            let reachable = region(&map, start, &mut seen);
            assert_eq!(reachable.len(), floor.len(), "seed {world_seed}");
            assert!(
                floor.len() as f64
                    >= params.min_floor_fraction * f64::from(ZONE_WIDTH * ZONE_HEIGHT),
                "seed {world_seed}: {} floor tiles",
                floor.len()
            );
        }
    }

    #[test]
    fn an_unreachable_minimum_still_yields_a_connected_cave() {
        let params = CaveParams {
            min_floor_fraction: 1.0,
            ..test_cave()
        };
        let (map, _) = generate_cave(7, &params, 1);
        let floor = floor_candidates(&map, &[]);
        let mut seen = Grid::new(map.width, map.height, false);
        assert!(!floor.is_empty());
        assert_eq!(region(&map, floor[0], &mut seen).len(), floor.len());
    }

    #[test]
    fn a_zone_that_fills_solid_still_has_a_floor_tile() {
        let params = CaveParams {
            wall_chance: Amount::Flat(100),
            ..test_cave()
        };
        let (map, _) = generate_cave(7, &params, 1);
        assert_eq!(
            floor_candidates(&map, &[]),
            [(ZONE_WIDTH / 2, ZONE_HEIGHT / 2)]
        );
    }

    #[test]
    fn start_ties_break_to_the_first_in_row_major_order() {
        let mut map = Grid::new(5, 5, Tile::Wall);
        for (x, y) in [(2, 1), (1, 2), (3, 2), (2, 3)] {
            map.set(x, y, Tile::Floor);
        }
        assert_eq!(start_position(&map), Some((2, 1)));
    }

    #[test]
    fn out_of_range_parameters_are_refused() {
        let mut params = test_cave();
        assert_eq!(params.check(), Ok(()));
        params.wall_chance = Amount::Flat(150);
        assert!(params.check().is_err());
        params = test_cave();
        params.wall_birth = 9;
        assert!(params.check().is_err());
    }
}
