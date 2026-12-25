//! Figures (docs/plans/strata.md): pieces of the deep Caves laid out to a
//! rule, each framing something. A **hall** is a round chamber cut into solid
//! rock, holding a ring of pillars, a round pool or nothing but the beast that
//! takes it (`Spot::Hall`); an **approach** is a straight way, 2 or 3 wide,
//! from the cave to a hall's mouth or to the stairs down, never alone. They are
//! dug in the ordinary floor, wall and water tiles, so the shape alone is the
//! sign that the rock was made, and nothing remarks on it (bible: the wrong
//! detail is never remarked on).
//!
//! Every figure keeps the cave one 8-connected region: halls and approaches only
//! turn wall into floor joined to the cave, a pillar has floor on all eight
//! sides, and a pool keeps a ring of floor round it. A figure never comes within
//! `CLEAR` tiles of the arrival or the stairs (the stairs' own approach excepted),
//! and one that fits nowhere is skipped.

use rand::RngExt;
use rand_pcg::Pcg64;

use crate::map::{Terrain, Tile};

/// How near the arrival or the stairs a figure may come, in tiles.
const CLEAR: i32 = 4;
/// A hall's radius.
const HALL_RADIUS: std::ops::RangeInclusive<i32> = 4..=7;
/// How long a hall's approach may run through rock before it meets the cave.
const HALL_REACH: i32 = 14;
/// An approach's width.
const APPROACH_WIDTH: std::ops::RangeInclusive<i32> = 2..=3;
/// How far the stairs' approach runs blind into rock: it needs solid rock one
/// way only, so it may be shorter than a hall's reach is long.
const STAIRS_REACH: std::ops::RangeInclusive<i32> = 8..=16;

const DIRS4: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// What a hall holds besides its floor, drawn with equal weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Furnish {
    /// Single pillars at the eight points of a ring two in from the rim.
    Pillars,
    /// A round pool of deep water at the centre, a third of the hall's radius.
    Pool,
    /// Bare floor: what it holds is the beast that takes it.
    Bare,
}

/// Where an approach leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// The mouth of `Laid::halls[i]`.
    Hall(usize),
    /// The stairs down, at its far end.
    Stairs,
}

/// A straight way the figures cut: its tiles and what it leads to.
#[derive(Debug, Clone)]
pub(crate) struct Approach {
    /// Only `lay` (a frontend's shot) and the tests read it today.
    #[cfg_attr(not(any(test, feature = "testing")), expect(dead_code))]
    pub tiles: Tiles,
    /// Only the tests read it today: they hold that none is laid alone.
    #[cfg_attr(not(test), expect(dead_code))]
    pub to: End,
}

/// The tiles a figure cut.
type Tiles = Vec<(i32, i32)>;

/// What `dig` laid: each hall's disc (pillars and pool included), every
/// approach, and where the stairs down stand now.
#[derive(Debug, Clone, Default)]
pub(crate) struct Laid {
    pub halls: Vec<Vec<(i32, i32)>>,
    pub approaches: Vec<Approach>,
    pub stairs: Option<(i32, i32)>,
}

/// One hall as found: the tiles it changes, its disc, its approach.
struct Hall {
    tiles: Vec<(Tile, (i32, i32))>,
    disc: Vec<(i32, i32)>,
    approach: Vec<(i32, i32)>,
}

/// Lays the stairs' approach when `approach_stairs` (moving the stairs down to
/// its far end), then `count` halls, each with its approach and what it holds
/// drawn from `rng` (the map stream). A figure that fits nowhere is skipped and
/// the next drawn: the candidates are listed in full, so there is no unbounded
/// retry. Draws nothing when `count` is 0 and `approach_stairs` is false, so a
/// floor with no figure is the floor it was.
///
/// With `mirror` (a floor mirrored exactly, docs/plans/strata.md) halls are laid
/// in pairs: each with its left-right twin, or neither when the twin does not
/// fit, and a pair counts two toward `count`. The twin draws nothing, so the
/// stream moves as it would for one hall.
pub(crate) fn dig(
    terrain: &mut Terrain,
    rng: &mut Pcg64,
    count: u32,
    arrival: (i32, i32),
    stairs: Option<(i32, i32)>,
    approach_stairs: bool,
    mirror: bool,
) -> Laid {
    let mut laid = Laid {
        stairs,
        ..Laid::default()
    };
    if let Some(old) = stairs.filter(|_| approach_stairs)
        && let Some((tiles, at)) = stairs_approach(terrain, rng, arrival)
    {
        terrain.set(old.0, old.1, Tile::Floor);
        for &(x, y) in &tiles {
            terrain.set(x, y, Tile::Floor);
        }
        terrain.set(at.0, at.1, Tile::StairsDown);
        laid.stairs = Some(at);
        laid.approaches.push(Approach {
            tiles,
            to: End::Stairs,
        });
    }
    let mut keep: Vec<(i32, i32)> = std::iter::once(arrival).chain(laid.stairs).collect();
    // A pair's halls are each other's image, so each keeps clear of the other's
    // keep too: the arrival and stairs are placed as on any floor, not mirrored.
    if mirror {
        let flipped: Vec<_> = keep
            .iter()
            .map(|&(x, y)| (terrain.width - 1 - x, y))
            .collect();
        keep.extend(flipped);
    }
    let draws = if mirror { count.div_ceil(2) } else { count };
    for _ in 0..draws {
        let furnish = [Furnish::Pillars, Furnish::Pool, Furnish::Bare][rng.random_range(0..3)];
        let Some(hall) = hall(terrain, rng, &keep, furnish, mirror) else {
            continue;
        };
        let mut halls = vec![hall];
        if mirror {
            let Some(twin) = twin(terrain, &keep, &halls[0]) else {
                continue;
            };
            halls.push(twin);
        }
        for hall in halls {
            for &(tile, at) in &hall.tiles {
                terrain.set(at.0, at.1, tile);
            }
            laid.approaches.push(Approach {
                tiles: hall.approach,
                to: End::Hall(laid.halls.len()),
            });
            laid.halls.push(hall.disc);
        }
    }
    laid
}

/// `hall`'s left-right mirror image on `map` (not yet dug), if it fits as the
/// hall did: its disc and the rock round it solid and clear of `keep`, apart
/// from `hall` itself, and its approach cut through rock to cave floor. On an
/// exactly mirrored floor it fits unless the arrival, the stairs or the other
/// hall is in its way.
fn twin(terrain: &Terrain, keep: &[(i32, i32)], hall: &Hall) -> Option<Hall> {
    let flip = |(x, y): (i32, i32)| (terrain.width - 1 - x, y);
    let disc: Vec<(i32, i32)> = hall.disc.iter().map(|&at| flip(at)).collect();
    let approach: Vec<(i32, i32)> = hall.approach.iter().map(|&at| flip(at)).collect();
    let near_original = |(x, y): (i32, i32)| {
        hall.tiles
            .iter()
            .any(|&(_, (hx, hy))| (hx - x).abs().max((hy - y).abs()) <= 1)
    };
    let rock = |at: (i32, i32)| {
        inside(terrain, at)
            && is(terrain, at, Tile::Wall)
            && clear_of(keep, at)
            && !near_original(at)
    };
    // The rock round the disc, one tile out, as `hall` asked of the original.
    let ring_out = disc.iter().flat_map(|&(x, y)| {
        DIRS4
            .iter()
            .map(move |&(dx, dy)| (x + dx, y + dy))
            .filter(|at| !approach.contains(at))
    });
    let solid = disc.iter().copied().chain(ring_out).all(rock);
    let cut = approach.iter().all(|&at| rock(at));
    let joined = approach.iter().any(|&(x, y)| {
        DIRS4.iter().any(|&(dx, dy)| {
            let at = (x + dx, y + dy);
            is(terrain, at, Tile::Floor) && !disc.contains(&at) && !approach.contains(&at)
        })
    });
    (solid && cut && joined).then(|| Hall {
        tiles: hall
            .tiles
            .iter()
            .map(|&(tile, at)| (tile, flip(at)))
            .collect(),
        disc,
        approach,
    })
}

/// One figure laid on `map` whatever the dungeon says: 0 a hall with pillars,
/// 1 a hall with a pool, 2 the stairs at an approach's end (`keep[0]` the
/// arrival): a frontend's shot of each. Returns the tiles it changed, empty if
/// it fit nowhere.
#[cfg(feature = "testing")]
pub(crate) fn lay(
    terrain: &mut Terrain,
    rng: &mut Pcg64,
    kind: usize,
    keep: &[(i32, i32)],
) -> Vec<(i32, i32)> {
    if kind == 2 {
        let stairs = (0..terrain.height)
            .flat_map(|y| (0..terrain.width).map(move |x| (x, y)))
            .find(|&(x, y)| terrain.get(x, y) == Some(&Tile::StairsDown));
        let arrival = keep.first().copied().unwrap_or((0, 0));
        let laid = dig(terrain, rng, 0, arrival, stairs, true, false);
        return laid
            .approaches
            .into_iter()
            .flat_map(|approach| approach.tiles)
            .collect();
    }
    let furnish = if kind == 0 {
        Furnish::Pillars
    } else {
        Furnish::Pool
    };
    let Some(hall) = hall(terrain, rng, keep, furnish, false) else {
        return Vec::new();
    };
    for &(tile, at) in &hall.tiles {
        terrain.set(at.0, at.1, tile);
    }
    hall.tiles.into_iter().map(|(_, at)| at).collect()
}

fn is(terrain: &Terrain, (x, y): (i32, i32), tile: Tile) -> bool {
    terrain.get(x, y) == Some(&tile)
}

/// Inside the map's outer ring of wall, which a figure never cuts.
fn inside(terrain: &Terrain, (x, y): (i32, i32)) -> bool {
    x >= 1 && y >= 1 && x < terrain.width - 1 && y < terrain.height - 1
}

fn clear_of(keep: &[(i32, i32)], (x, y): (i32, i32)) -> bool {
    keep.iter()
        .all(|&(kx, ky)| (kx - x).abs().max((ky - y).abs()) > CLEAR)
}

/// The offsets of a disc of radius `r`: dx² + dy² ≤ r² + r rounds it off
/// where r² alone leaves a nub.
fn disc(r: i32) -> impl Iterator<Item = (i32, i32)> {
    (-r..=r).flat_map(move |dy| {
        (-r..=r)
            .filter(move |dx| dx * dx + dy * dy <= r * r + r)
            .map(move |dx| (dx, dy))
    })
}

/// The wall tiles a band `width` wide cuts, running `length` steps from
/// `start` along `dir` (its lanes to the right of it), each a floor tile.
fn band(
    terrain: &Terrain,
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
        .filter(|&at| inside(terrain, at) && is(terrain, at, Tile::Wall))
        .map(|at| (Tile::Floor, at))
        .collect()
}

/// The pillars of a ring of radius `p` round the origin: the four straight
/// points and the four diagonal ones on the disc's edge (the largest `d` with
/// 2d² ≤ p² + p, integer so no float decides a tile), the diagonals left out
/// where they would touch a straight one. Eight points, even both ways, read
/// as set out by a rule where a step round the outline (tried first) read as
/// scatter; apart, each keeps floor on all eight sides.
fn ring(p: i32) -> Vec<(i32, i32)> {
    let straight = [(p, 0), (0, p), (-p, 0), (0, -p)];
    let d = (0..=p).rfind(|d| 2 * d * d <= p * p + p).unwrap_or(0);
    let diagonal = [(d, d), (-d, d), (-d, -d), (d, -d)];
    let apart = d >= 1 && (p - d).max(d) >= 2;
    straight
        .into_iter()
        .chain(diagonal.into_iter().filter(|_| apart))
        .collect()
}

/// A disc of floor cut whole into solid rock, with rock all round it, holding
/// what `furnish` says, and its approach, 2 or 3 wide from its rim straight to
/// the nearest cave floor. `None` when no spot has room. With `left`, the hall
/// and its approach stay in the map's left half, clear of the middle, so its
/// mirror image never meets it (`twin`).
fn hall(
    terrain: &Terrain,
    rng: &mut Pcg64,
    keep: &[(i32, i32)],
    furnish: Furnish,
    left: bool,
) -> Option<Hall> {
    let r = rng.random_range(HALL_RADIUS);
    let inside = |at: (i32, i32)| inside(terrain, at) && (!left || at.0 < terrain.width / 2 - 2);
    let solid = |(cx, cy): (i32, i32)| {
        disc(r + 1).all(|(dx, dy)| {
            let at = (cx + dx, cy + dy);
            inside(at) && is(terrain, at, Tile::Wall) && clear_of(keep, at)
        })
    };
    // From the rim straight out until the cave: the run of rock between.
    let join = |(cx, cy): (i32, i32)| {
        DIRS4
            .iter()
            .filter_map(|&dir| {
                let rim = (cx + dir.0 * (r + 1), cy + dir.1 * (r + 1));
                (0..=HALL_REACH)
                    .map(|step| (rim.0 + dir.0 * step, rim.1 + dir.1 * step))
                    .take_while(|&at| inside(at) && clear_of(keep, at))
                    .position(|at| is(terrain, at, Tile::Floor))
                    .and_then(|run| i32::try_from(run).ok())
                    .filter(|&run| run > 0)
                    .map(|run| (run, dir, rim))
            })
            .min_by_key(|&(run, _, _)| run)
    };
    let spots: Vec<_> = (0..terrain.height)
        .flat_map(|y| (0..terrain.width).map(move |x| (x, y)))
        .filter(|&at| solid(at))
        .filter_map(|at| join(at).map(|joined| (at, joined)))
        .collect();
    if spots.is_empty() {
        return None;
    }
    let ((cx, cy), (run, dir, rim)) = spots[rng.random_range(0..spots.len())];
    let width = rng.random_range(APPROACH_WIDTH);
    let disc_at: Vec<(i32, i32)> = disc(r).map(|(dx, dy)| (cx + dx, cy + dy)).collect();
    let mut tiles: Vec<_> = disc_at.iter().map(|&at| (Tile::Floor, at)).collect();
    // Centred on the line from the hall's middle: back one lane so the
    // approach's lanes straddle it, and from inside the rim so it opens into
    // the disc.
    let side = (-dir.1, dir.0);
    let start = (rim.0 - dir.0 - side.0, rim.1 - dir.1 - side.1);
    let mut approach = band(terrain, start, dir, run + 1, width);
    // The line was checked clear; its outer lanes may come one tile nearer.
    approach.retain(|&(_, at)| clear_of(keep, at) && inside(at));
    tiles.extend(approach.iter().copied());
    // Pillars and pool last, so they stand over the disc's floor.
    let at_centre = |(dx, dy): (i32, i32), tile| (tile, (cx + dx, cy + dy));
    match furnish {
        Furnish::Pillars => tiles.extend(ring(r - 2).into_iter().map(|d| at_centre(d, Tile::Wall))),
        Furnish::Pool => tiles.extend(disc(r / 3).map(|d| at_centre(d, Tile::DeepWater))),
        Furnish::Bare => {}
    }
    Some(Hall {
        tiles,
        disc: disc_at,
        approach: approach.into_iter().map(|(_, at)| at).collect(),
    })
}

/// A blind approach for the stairs down: a band 2 or 3 wide cut straight from
/// cave floor into solid rock, with rock on its flanks and across its end, as
/// far along the walk from `arrival` as one fits (no draw decides that, so the
/// stairs stay across the floor). Returns its tiles and the stairs' tile, a
/// niche one tile deep in the middle of its far end, so the way ends at them;
/// `None` when none fits.
fn stairs_approach(
    terrain: &Terrain,
    rng: &mut Pcg64,
    arrival: (i32, i32),
) -> Option<(Tiles, (i32, i32))> {
    let width = rng.random_range(APPROACH_WIDTH);
    let length = rng.random_range(STAIRS_REACH);
    let keep = [arrival];
    let blind = |from: (i32, i32), dir: (i32, i32)| {
        let side = (-dir.1, dir.0);
        let at = |step: i32, lane: i32| {
            (
                from.0 + dir.0 * step + side.0 * lane,
                from.1 + dir.1 * step + side.1 * lane,
            )
        };
        (0..width).all(|lane| is(terrain, at(0, lane), Tile::Floor))
            && (1..=length + 2).all(|step| {
                (-1..=width).all(|lane| {
                    let tile = at(step, lane);
                    inside(terrain, tile) && is(terrain, tile, Tile::Wall) && clear_of(&keep, tile)
                })
            })
    };
    let mut seen = crate::map::Grid::new(terrain.width, terrain.height, false);
    let walk = crate::zone::region(terrain, arrival, &mut seen);
    let (from, dir) = walk
        .iter()
        .rev()
        .flat_map(|&from| DIRS4.iter().map(move |&dir| (from, dir)))
        .find(|&(from, dir)| blind(from, dir))?;
    let start = (from.0 + dir.0, from.1 + dir.1);
    let tiles: Vec<(i32, i32)> = band(terrain, start, dir, length, width)
        .into_iter()
        .map(|(_, at)| at)
        .collect();
    let side = (-dir.1, dir.0);
    let middle = (width - 1) / 2;
    let stairs = (
        start.0 + dir.0 * length + side.0 * middle,
        start.1 + dir.1 * length + side.1 * middle,
    );
    Some((tiles, stairs))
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
        stairs_of(&floor.map).unwrap()
    }

    fn stairs_of(map: &Terrain) -> Option<(i32, i32)> {
        (0..map.height)
            .flat_map(|y| (0..map.width).map(move |x| (x, y)))
            .find(|&(x, y)| map.get(x, y) == Some(&Tile::StairsDown))
    }

    fn changed(a: &Terrain, b: &Terrain) -> Vec<(i32, i32)> {
        (0..a.height)
            .flat_map(|y| (0..a.width).map(move |x| (x, y)))
            .filter(|&(x, y)| a.get(x, y) != b.get(x, y))
            .collect()
    }

    fn touches(a: (i32, i32), b: (i32, i32)) -> bool {
        (a.0 - b.0).abs().max((a.1 - b.1).abs()) <= 1
    }

    #[test]
    fn a_floor_with_figures_is_one_region() {
        let mut dug = 0;
        for seed in 0..30 {
            let dungeon = Dungeon {
                approach_stairs: 1,
                ..caves(4.into())
            };
            let with = floor(seed, &dungeon);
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
    fn every_approach_ends_at_a_hall_or_the_stairs() {
        let (mut halls, mut to_stairs) = (0, 0);
        for seed in 0..20 {
            let base = floor(seed, &caves(0.into()));
            let mut map = base.map.clone();
            let mut rng = base.map_stream.clone();
            let laid = dig(
                &mut map,
                &mut rng,
                4,
                base.arrival,
                Some(stairs(&base)),
                true,
                false,
            );
            assert!(laid.approaches.len() >= laid.halls.len(), "seed {seed}");
            for approach in &laid.approaches {
                assert!(
                    !approach.tiles.is_empty(),
                    "seed {seed}: an approach is cut"
                );
                // Floor beside it that is neither the approach nor its hall.
                let own = |at: &(i32, i32)| {
                    approach.tiles.contains(at)
                        || matches!(approach.to, End::Hall(i) if laid.halls[i].contains(at))
                };
                let opens = approach.tiles.iter().any(|&at| {
                    DIRS4.iter().any(|&(dx, dy)| {
                        let next = (at.0 + dx, at.1 + dy);
                        !own(&next) && Tile::is_open(map.get(next.0, next.1))
                    })
                });
                assert!(opens, "seed {seed}: an approach starts in the cave");
                let ends = match approach.to {
                    End::Hall(i) => {
                        halls += 1;
                        approach
                            .tiles
                            .iter()
                            .any(|&at| laid.halls[i].iter().any(|&d| touches(at, d)))
                    }
                    End::Stairs => {
                        to_stairs += 1;
                        let at = laid.stairs.unwrap();
                        assert_eq!(stairs_of(&map), Some(at), "seed {seed}: one stairs down");
                        approach.tiles.iter().any(|&t| touches(t, at))
                    }
                };
                assert!(ends, "seed {seed}: {:?} reached", approach.to);
            }
            assert_eq!(
                laid.approaches.len(),
                laid.halls.len() + usize::from(laid.stairs != Some(stairs(&base))),
                "seed {seed}: no approach alone"
            );
        }
        assert!(halls >= 10 && to_stairs >= 5, "{halls} {to_stairs}");
    }

    #[test]
    fn a_hall_pool_leaves_a_ring_of_floor_round_it() {
        let mut pools = 0;
        for seed in 0..20 {
            let base = floor(seed, &caves(0.into()));
            let keep = [base.arrival, stairs(&base)];
            let mut rng = base.map_stream.clone();
            let Some(hall) = hall(&base.map, &mut rng, &keep, Furnish::Pool, false) else {
                continue;
            };
            pools += 1;
            let mut map = base.map.clone();
            for &(tile, at) in &hall.tiles {
                map.set(at.0, at.1, tile);
            }
            let water: Vec<_> = hall
                .tiles
                .iter()
                .filter(|&&(tile, _)| tile == Tile::DeepWater)
                .map(|&(_, at)| at)
                .collect();
            assert!(!water.is_empty(), "seed {seed}");
            for &(x, y) in &water {
                assert!(hall.disc.contains(&(x, y)), "seed {seed}: in the hall");
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        let at = (x + dx, y + dy);
                        assert!(
                            water.contains(&at) || map.get(at.0, at.1) == Some(&Tile::Floor),
                            "seed {seed}: floor round the pool at {at:?}"
                        );
                    }
                }
            }
        }
        assert!(pools >= 6, "{pools}");
    }

    #[test]
    fn a_hall_ring_of_pillars_stands_apart_on_floor() {
        for r in HALL_RADIUS {
            let pillars = ring(r - 2);
            assert!(pillars.len() >= 4, "radius {r}: a ring, not a post");
            for &(x, y) in &pillars {
                assert!(
                    x * x + y * y < (r - 1) * (r - 1),
                    "radius {r}: inside the rim"
                );
                for &(ox, oy) in &pillars {
                    assert!(
                        (x, y) == (ox, oy) || !touches((x, y), (ox, oy)),
                        "radius {r}"
                    );
                }
            }
        }
    }

    #[test]
    fn from_approach_stairs_the_stairs_stand_at_an_approachs_end_when_one_fits() {
        let mut moved = 0;
        for seed in 0..20 {
            let from_two = Dungeon {
                approach_stairs: 2,
                ..caves(0.into())
            };
            let at = |floor: u32| build(seed, &from_two, "Test", "Still", 1, floor, None);
            let (above, below) = (at(1), at(2));
            let plain = floor(seed, &caves(0.into()));
            assert_eq!(above.map, plain.map, "seed {seed}: none before its floor");
            let base = build(seed, &caves(0.into()), "Test", "Still", 1, 2, None);
            let (old, new) = (stairs(&base), stairs(&below));
            if old == new {
                continue;
            }
            moved += 1;
            // A dead end: the stairs' tile has rock on every side but the way in.
            let (sx, sy) = new;
            let open = DIRS4
                .iter()
                .filter(|&&(dx, dy)| Tile::is_open(below.map.get(sx + dx, sy + dy)))
                .count();
            assert_eq!(open, 1, "seed {seed}: the stairs end the approach");
            assert!(clear_of(&[below.arrival], new), "seed {seed}");
        }
        assert!(moved >= 12, "an approach fits on most floors: {moved}/20");
    }

    #[test]
    fn a_floor_with_no_figure_is_the_floor_it_was() {
        let absent = crate::dungeon::tests::test_dungeon();
        // Floor 1 lies before the curve's first figure.
        let later = Dungeon {
            figures: Amount::Curve(vec![(4, 0), (5, 1)]),
            approach_stairs: 7,
            ..absent.clone()
        };
        for seed in 0..5 {
            let (a, b) = (floor(seed, &absent), floor(seed, &later));
            assert_eq!(a.map, b.map, "seed {seed}");
            assert_eq!(a.map_stream, b.map_stream, "seed {seed}: nothing drawn");
        }
    }

    #[test]
    fn at_mirror_100_every_figure_has_its_twin() {
        let mut pairs = 0;
        for seed in 0..20 {
            let mut dungeon = caves(4.into());
            if let crate::dungeon::Generator::Cave(params) = &mut dungeon.generator {
                params.mirror = 100.into();
            }
            let built = floor(seed, &dungeon);
            let width = built.map.width;
            let sorted = |tiles: &[(i32, i32)], flip: bool| {
                let mut tiles: Vec<_> = tiles
                    .iter()
                    .map(|&(x, y)| if flip { (width - 1 - x, y) } else { (x, y) })
                    .collect();
                tiles.sort_unstable();
                tiles
            };
            let halls: Vec<_> = built.halls.iter().map(|hall| sorted(hall, false)).collect();
            assert_eq!(halls.len() % 2, 0, "seed {seed}: halls in pairs");
            for hall in &built.halls {
                assert!(
                    halls.contains(&sorted(hall, true)),
                    "seed {seed}: a hall's mirror image is a hall"
                );
            }
            pairs += halls.len() / 2;
        }
        // The open test cave has little solid rock: unmirrored, two draws a floor
        // lay about 15 halls over these seeds.
        assert!(pairs >= 6, "mirrored halls fit: {pairs} pairs");
    }

    #[test]
    fn figures_come_from_the_seed() {
        let dungeon = caves(3.into());
        assert_eq!(floor(7, &dungeon).map, floor(7, &dungeon).map);
        let plain = |seed| floor(seed, &caves(0.into())).map;
        let dug = |seed| changed(&floor(seed, &dungeon).map, &plain(seed));
        assert_ne!(dug(7), dug(8));
    }
}
