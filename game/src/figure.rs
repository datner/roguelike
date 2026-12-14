//! Figures (docs/plans/strata.md): pieces of the deep Caves laid out to a
//! rule. A round chamber, a colonnade or a straight way, dug in the ordinary
//! floor and wall tiles, so the shape alone is the sign that the rock was
//! made, and nothing remarks on it (bible: the wrong detail is never remarked on).
//!
//! Every figure keeps the cave one 8-connected region: chambers and ways only
//! turn wall into floor joined to the cave, and a pillar stands only where all
//! eight tiles round it are floor. A figure never comes within `CLEAR` tiles of
//! the arrival or the stairs, and one that fits nowhere is skipped.

use rand::RngExt;
use rand_pcg::Pcg64;

use crate::map::{Map, Tile};

/// How near the arrival or the stairs a figure may come, in tiles.
const CLEAR: i32 = 4;
/// A round chamber's radius.
const CHAMBER_RADIUS: std::ops::RangeInclusive<i32> = 4..=7;
/// How long the way into a chamber may run through rock before it meets the cave.
const CHAMBER_REACH: i32 = 14;
/// A straight way's length, end to end, and its widths.
const WAY_LENGTH: std::ops::RangeInclusive<i32> = 12..=30;
const WAY_WIDTH: std::ops::RangeInclusive<i32> = 2..=3;
/// A colonnade's pillars stand every this many tiles; its open stretch is at
/// least `HALL` wide and tall, and grows to at most `HALL_MAX`.
const PILLAR_STEP: i32 = 3;
const HALL: (i32, i32) = (9, 7);
const HALL_MAX: (i32, i32) = (19, 13);

const DIRS4: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// The three kinds, drawn with equal weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Chamber,
    Colonnade,
    Way,
}

/// Lays `count` figures on a cave floor, each kind drawn from `rng` (the map
/// stream) with equal weight. A figure that fits nowhere is skipped and the next
/// drawn: the candidates are listed in full, so there is no unbounded retry.
/// Draws nothing when `count` is 0, so a floor with no figure is the floor it was.
pub(crate) fn dig(
    map: &mut Map,
    rng: &mut Pcg64,
    count: u32,
    arrival: (i32, i32),
    stairs: Option<(i32, i32)>,
) {
    let keep: Vec<(i32, i32)> = std::iter::once(arrival).chain(stairs).collect();
    for _ in 0..count {
        let kind = [Kind::Chamber, Kind::Colonnade, Kind::Way][rng.random_range(0..3)];
        let tiles = match kind {
            Kind::Chamber => chamber(map, rng, &keep),
            Kind::Colonnade => colonnade(map, rng, &keep),
            Kind::Way => way(map, rng, &keep),
        };
        for (tile, at) in tiles {
            map.set(at.0, at.1, tile);
        }
    }
}

/// One figure of the `kind`th kind (chamber, colonnade, way), laid on `map`:
/// a frontend's shot of each. Returns the tiles it changed, empty if it fit nowhere.
#[cfg(feature = "testing")]
pub(crate) fn lay(
    map: &mut Map,
    rng: &mut Pcg64,
    kind: usize,
    keep: &[(i32, i32)],
) -> Vec<(i32, i32)> {
    let tiles = match kind {
        0 => chamber(map, rng, keep),
        1 => colonnade(map, rng, keep),
        _ => way(map, rng, keep),
    };
    for &(tile, at) in &tiles {
        map.set(at.0, at.1, tile);
    }
    tiles.into_iter().map(|(_, at)| at).collect()
}

fn is(map: &Map, (x, y): (i32, i32), tile: Tile) -> bool {
    map.get(x, y) == Some(&tile)
}

/// Inside the map's outer ring of wall, which a figure never cuts.
fn inside(map: &Map, (x, y): (i32, i32)) -> bool {
    x >= 1 && y >= 1 && x < map.width - 1 && y < map.height - 1
}

fn clear_of(keep: &[(i32, i32)], (x, y): (i32, i32)) -> bool {
    keep.iter()
        .all(|&(kx, ky)| (kx - x).abs().max((ky - y).abs()) > CLEAR)
}

/// The wall tiles a band `width` wide cuts, running `length` steps from
/// `start` along `dir` (its lanes to the right of it), each a floor tile.
fn band(
    map: &Map,
    start: (i32, i32),
    dir: (i32, i32),
    length: i32,
    width: i32,
) -> Vec<(Tile, (i32, i32))> {
    let side = (-dir.1, dir.0);
    (0..length)
        .flat_map(|step| {
            (0..width).map(move |lane| {
                (
                    start.0 + dir.0 * step + side.0 * lane,
                    start.1 + dir.1 * step + side.1 * lane,
                )
            })
        })
        .filter(|&at| inside(map, at) && is(map, at, Tile::Wall))
        .map(|at| (Tile::Floor, at))
        .collect()
}

/// A disc of floor cut whole into solid rock, with rock all round it, and a
/// straight way two wide from its rim to the nearest cave floor.
fn chamber(map: &Map, rng: &mut Pcg64, keep: &[(i32, i32)]) -> Vec<(Tile, (i32, i32))> {
    let r = rng.random_range(CHAMBER_RADIUS);
    // dx² + dy² ≤ r² + r rounds the disc off where r² alone leaves a nub.
    let disc = |r: i32| {
        (-r..=r).flat_map(move |dy| {
            (-r..=r)
                .filter(move |dx| dx * dx + dy * dy <= r * r + r)
                .map(move |dx| (dx, dy))
        })
    };
    let solid = |(cx, cy): (i32, i32)| {
        disc(r + 1).all(|(dx, dy)| {
            let at = (cx + dx, cy + dy);
            inside(map, at) && is(map, at, Tile::Wall) && clear_of(keep, at)
        })
    };
    // From the rim straight out until the cave: the run of rock between.
    let join = |(cx, cy): (i32, i32)| {
        DIRS4
            .iter()
            .filter_map(|&dir| {
                let rim = (cx + dir.0 * (r + 1), cy + dir.1 * (r + 1));
                (0..=CHAMBER_REACH)
                    .map(|step| (rim.0 + dir.0 * step, rim.1 + dir.1 * step))
                    .take_while(|&at| inside(map, at) && clear_of(keep, at))
                    .position(|at| is(map, at, Tile::Floor))
                    .and_then(|run| i32::try_from(run).ok())
                    .filter(|&run| run > 0)
                    .map(|run| (run, dir, rim))
            })
            .min_by_key(|&(run, _, _)| run)
    };
    let spots: Vec<_> = (0..map.height)
        .flat_map(|y| (0..map.width).map(move |x| (x, y)))
        .filter(|&at| solid(at))
        .filter_map(|at| join(at).map(|joined| (at, joined)))
        .collect();
    if spots.is_empty() {
        return Vec::new();
    }
    let ((cx, cy), (run, dir, rim)) = spots[rng.random_range(0..spots.len())];
    let mut tiles: Vec<_> = disc(r)
        .map(|(dx, dy)| (Tile::Floor, (cx + dx, cy + dy)))
        .collect();
    // Two wide, centred on the line from the chamber's middle: back one lane
    // so the way's lanes straddle it, and from inside the rim so it opens into
    // the disc.
    let start = (rim.0 - dir.0, rim.1 - dir.1);
    tiles.extend(band(map, start, dir, run + 1, 2));
    // The line was checked clear; its second lane may come one tile nearer.
    tiles.retain(|&(_, at)| clear_of(keep, at));
    tiles
}

/// Single pillars every third tile, centred on an open stretch of floor at
/// least `HALL`: each stands with floor on all eight sides, so none can cut
/// the cave.
fn colonnade(map: &Map, rng: &mut Pcg64, keep: &[(i32, i32)]) -> Vec<(Tile, (i32, i32))> {
    let open = |(x0, y0): (i32, i32), (rx, ry): (i32, i32)| {
        (y0 - ry..=y0 + ry).all(|y| {
            (x0 - rx..=x0 + rx).all(|x| {
                is(map, (x, y), Tile::Floor) && inside(map, (x, y)) && clear_of(keep, (x, y))
            })
        })
    };
    // Grows the stretch round `centre` a ring at a time, wider first, while it
    // stays open: the largest hall it stands in.
    let hall = |centre: (i32, i32)| {
        let mut half = (0, 0);
        loop {
            let wider = (half.0 + 1, half.1);
            let taller = (half.0, half.1 + 1);
            if half.0 < HALL_MAX.0 / 2 && open(centre, wider) {
                half = wider;
            } else if half.1 < HALL_MAX.1 / 2 && open(centre, taller) {
                half = taller;
            } else {
                break;
            }
        }
        (half.0 * 2 + 1 >= HALL.0 && half.1 * 2 + 1 >= HALL.1).then_some(half)
    };
    let spots: Vec<_> = (0..map.height)
        .flat_map(|y| (0..map.width).map(move |x| (x, y)))
        .filter_map(|at| hall(at).map(|half| (at, half)))
        .collect();
    if spots.is_empty() {
        return Vec::new();
    }
    let ((cx, cy), (hx, hy)) = spots[rng.random_range(0..spots.len())];
    // Across, one tile of floor between the outer pillars and the stretch's
    // edge; along the edge rows a pillar keeps floor on both sides, so the
    // cave beyond still steps round it, and the least hall holds three rows.
    let (nx, ny) = ((hx - 1) / PILLAR_STEP, hy / PILLAR_STEP);
    (-ny..=ny)
        .flat_map(|j| {
            (-nx..=nx).map(move |i| (Tile::Wall, (cx + i * PILLAR_STEP, cy + j * PILLAR_STEP)))
        })
        .collect()
}

/// A passage 2 or 3 wide cut dead straight through rock between two parts
/// of the cave, 12 to 30 tiles from floor to floor.
fn way(map: &Map, rng: &mut Pcg64, keep: &[(i32, i32)]) -> Vec<(Tile, (i32, i32))> {
    let width = rng.random_range(WAY_WIDTH);
    let side = |dir: (i32, i32)| (-dir.1, dir.0);
    // From floor at `from`, every lane runs through rock and comes out on
    // floor at the same step: the way's length.
    let through = |from: (i32, i32), dir: (i32, i32)| {
        let lanes: Vec<(i32, i32)> = (0..width)
            .map(|lane| (from.0 + side(dir).0 * lane, from.1 + side(dir).1 * lane))
            .collect();
        if !lanes.iter().all(|&at| is(map, at, Tile::Floor)) {
            return None;
        }
        let at = |step: i32, lane: (i32, i32)| (lane.0 + dir.0 * step, lane.1 + dir.1 * step);
        for step in 1..*WAY_LENGTH.end() {
            let row: Vec<_> = lanes.iter().map(|&lane| at(step, lane)).collect();
            if row
                .iter()
                .any(|&tile| !inside(map, tile) || !clear_of(keep, tile))
            {
                return None;
            }
            // Rock on both flanks too, so its sides are straight walls its
            // whole run and never open sideways into the cave.
            let flanks = [
                at(step, (from.0 - side(dir).0, from.1 - side(dir).1)),
                at(
                    step,
                    (from.0 + side(dir).0 * width, from.1 + side(dir).1 * width),
                ),
            ];
            if row.iter().all(|&tile| is(map, tile, Tile::Wall)) {
                if !flanks.iter().all(|&tile| is(map, tile, Tile::Wall)) {
                    return None;
                }
                continue;
            }
            // Out the far side: all of it floor, after a long enough run.
            let out = row.iter().all(|&tile| is(map, tile, Tile::Floor));
            return (out && WAY_LENGTH.contains(&(step + 1)) && step > 1).then_some(step);
        }
        None
    };
    let spots: Vec<_> = (0..map.height)
        .flat_map(|y| (0..map.width).map(move |x| (x, y)))
        .filter(|&at| clear_of(keep, at))
        .flat_map(|at| DIRS4.iter().map(move |&dir| (at, dir)))
        .filter_map(|(at, dir)| through(at, dir).map(|length| (at, dir, length)))
        .collect();
    if spots.is_empty() {
        return Vec::new();
    }
    let (from, dir, length) = spots[rng.random_range(0..spots.len())];
    band(map, from, dir, length, width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dive::{Floor, build};
    use crate::dungeon::{Amount, Dungeon};
    use crate::map::Grid;

    /// The test caves with `figures` on every floor and no way-landing above
    /// the bottom, so nothing but the figures moves between two builds.
    fn caves(figures: Amount) -> Dungeon {
        Dungeon {
            figures,
            landing_every: 9,
            ..crate::dungeon::tests::test_dungeon()
        }
    }

    fn floor(seed: u64, dungeon: &Dungeon) -> Floor {
        build(seed, dungeon, "Test", "Still", 1, 1, None)
    }

    fn stairs(floor: &Floor) -> (i32, i32) {
        let map = &floor.map;
        (0..map.height)
            .flat_map(|y| (0..map.width).map(move |x| (x, y)))
            .find(|&(x, y)| map.get(x, y) == Some(&Tile::StairsDown))
            .unwrap()
    }

    fn changed(a: &Map, b: &Map) -> Vec<(i32, i32)> {
        (0..a.height)
            .flat_map(|y| (0..a.width).map(move |x| (x, y)))
            .filter(|&(x, y)| a.get(x, y) != b.get(x, y))
            .collect()
    }

    #[test]
    fn a_floor_with_figures_is_one_region() {
        let mut dug = 0;
        for seed in 0..30 {
            let with = floor(seed, &caves(4.into()));
            let plain = floor(seed, &caves(0.into()));
            if !changed(&with.map, &plain.map).is_empty() {
                dug += 1;
            }
            let map = &with.map;
            let mut seen = Grid::new(map.width, map.height, false);
            let reached = crate::zone::region(map, with.arrival, &mut seen).len();
            let open = (0..map.height)
                .flat_map(|y| (0..map.width).map(move |x| (x, y)))
                .filter(|&(x, y)| map.get(x, y) == Some(&Tile::Floor))
                .count();
            assert_eq!(reached, open, "seed {seed}: every floor tile in one region");
            let (sx, sy) = stairs(&with);
            let beside =
                (-1..=1).any(|dy| (-1..=1).any(|dx| seen.get(sx + dx, sy + dy) == Some(&true)));
            assert!(beside, "seed {seed}: the stairs are reached");
        }
        assert!(dug >= 25, "most floors find room for a figure: {dug}/30");
    }

    #[test]
    fn no_figure_lies_near_the_arrival_or_the_stairs() {
        for seed in 0..30 {
            let with = floor(seed, &caves(6.into()));
            let plain = floor(seed, &caves(0.into()));
            let kept = [with.arrival, stairs(&with)];
            for at in changed(&with.map, &plain.map) {
                assert!(clear_of(&kept, at), "seed {seed}: {at:?} near {kept:?}");
            }
        }
    }

    #[test]
    fn a_floor_with_no_figure_is_the_floor_it_was() {
        let absent = crate::dungeon::tests::test_dungeon();
        // Floor 1 lies before the curve's first figure.
        let later = Dungeon {
            figures: Amount::Curve(vec![(4, 0), (5, 1)]),
            ..absent.clone()
        };
        for seed in 0..5 {
            let (a, b) = (floor(seed, &absent), floor(seed, &later));
            assert_eq!(a.map, b.map, "seed {seed}");
            assert_eq!(a.map_stream, b.map_stream, "seed {seed}: nothing drawn");
        }
    }

    #[test]
    fn figures_come_from_the_seed() {
        let dungeon = caves(3.into());
        assert_eq!(floor(7, &dungeon).map, floor(7, &dungeon).map);
        let plain = |seed| floor(seed, &caves(0.into())).map;
        let dug = |seed| changed(&floor(seed, &dungeon).map, &plain(seed));
        assert_ne!(dug(7), dug(8));
    }

    /// Each kind alone, on a floor with room for it, lays its own shape.
    #[test]
    fn each_kind_lays_its_shape() {
        let (mut chambers, mut halls, mut ways) = (0, 0, 0);
        for seed in 0..20 {
            let base = floor(seed, &caves(0.into()));
            let keep = [base.arrival, stairs(&base)];
            let mut rng = base.map_stream.clone();
            let dug = chamber(&base.map, &mut rng, &keep);
            if !dug.is_empty() {
                chambers += 1;
                assert!(dug.iter().all(|&(tile, _)| tile == Tile::Floor));
            }
            let pillars = colonnade(&base.map, &mut rng, &keep);
            if !pillars.is_empty() {
                halls += 1;
                assert!(pillars.len() >= 6, "seed {seed}: a colonnade, not a post");
                for &(_, (x, y)) in &pillars {
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            assert!(
                                (dx, dy) == (0, 0)
                                    || !pillars.iter().any(|&(_, p)| p == (x + dx, y + dy)),
                                "seed {seed}: pillars stand apart"
                            );
                        }
                    }
                }
            }
            let way = way(&base.map, &mut rng, &keep);
            if !way.is_empty() {
                ways += 1;
                let xs: Vec<_> = way.iter().map(|&(_, (x, _))| x).collect();
                let ys: Vec<_> = way.iter().map(|&(_, (_, y))| y).collect();
                let span = |v: &[i32]| v.iter().max().unwrap() - v.iter().min().unwrap() + 1;
                assert!(
                    span(&xs).min(span(&ys)) <= 3,
                    "seed {seed}: a way is straight"
                );
            }
        }
        // A chamber needs a disc of solid rock and a way a band of it, which
        // a cave seldom leaves; one that fits nowhere is skipped.
        assert!(
            chambers >= 6 && halls >= 10 && ways >= 6,
            "{chambers} {halls} {ways}"
        );
    }
}
