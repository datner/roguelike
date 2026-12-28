//! Lots (docs/specs/camp-generation.md, Lots): the land between the roads, cut Watabou-style. The
//! first cut splits the buildable land once, when a lineage's camp is fresh; a chosen lot splits
//! again only when a household comes, more finely near the inn. Every cut's alley is stored in
//! `CampLayout::lanes`, reserved access that shows only where a door's walk wears it.

use rand::RngExt;
use rand_pcg::Pcg64;

use super::wear;
use super::{Camp, CampLayout, CellSet, LotId};
use crate::base::ranged;
use crate::map::Tile;

/// A piece under this many cells goes back to the land.
pub const SMALLEST: usize = 12;

/// The land a lot may be cut from: site floor that is not the road in, the inn's ground, a ruin
/// spot or where you arrive.
pub fn buildable(camp: &Camp) -> CellSet {
    let (width, height) = (camp.map.width, camp.map.height);
    let mut land = CellSet::new(width, height);
    for y in 0..height {
        for x in 0..width {
            if matches!(camp.map.get(x, y), Some(Tile::Floor | Tile::Grass)) {
                land.insert((x, y));
            }
        }
    }
    land.difference_with(&camp.road);
    land.difference_with(&camp.inn);
    land.remove(camp.arrival);
    for &at in &camp.ruins {
        land.remove(at);
    }
    land
}

/// How far round a way down no lot is cut: the way into the dungeons stays an open square
/// rather than the first place buildings crowd to.
const ENTRANCE_CLEAR: i32 = 6;

/// `buildable` less a one-tile verge (the setback) along roads and a wider clearing round
/// entrances.
pub fn cuttable(camp: &Camp) -> CellSet {
    let mut land = buildable(camp);
    let mut verge = CellSet::new(camp.map.width, camp.map.height);
    let held = camp
        .road
        .iter()
        .map(|at| (at, 1))
        .chain(camp.entrances.iter().map(|&(at, _)| (at, ENTRANCE_CLEAR)));
    for ((x, y), reach) in held {
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                verge.insert((x + dx, y + dy));
            }
        }
    }
    land.difference_with(&verge);
    land
}

/// The connected parts of `set` (four ways), each in row-major order of its first cell.
pub fn parts(set: &CellSet) -> Vec<CellSet> {
    let mut left = set.clone();
    let mut out = Vec::new();
    loop {
        let first = left.iter().next();
        let Some(start) = first else {
            break;
        };
        let mut part = CellSet::new(set.width(), set.height());
        let mut open = vec![start];
        left.remove(start);
        while let Some((x, y)) = open.pop() {
            part.insert((x, y));
            for next in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if left.contains(next) {
                    left.remove(next);
                    open.push(next);
                }
            }
        }
        out.push(part);
    }
    out
}

/// A stop size, `160 × 2^(2u)` cells for `u` uniform: 160 to 640. Done in fixed arithmetic of
/// `+` and `×` only, which is exact everywhere, so a saved camp reads the same on any machine.
fn stop_size(rng: &mut Pcg64) -> usize {
    let two_u = f64::from(rng.random_range(0..2048u32)) / 1024.0;
    let whole = two_u.floor();
    let f = two_u - whole;
    let frac =
        1.0 + f * (std::f64::consts::LN_2 + f * (0.240_226 + f * (0.055_504 + f * 0.009_618)));
    let scale = if whole >= 1.0 { 2.0 } else { 1.0 };
    (160.0 * scale * frac) as usize
}

/// Cuts `piece` across its longest bounding-box side, 30-70% along: the cut line's cells are the
/// alley, the rest falls in the parts either side (each connected, so water and rock that a cut
/// meets part it further).
fn cut(piece: &CellSet, rng: &mut Pcg64) -> (CellSet, Vec<CellSet>) {
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for (x, y) in piece.iter() {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let across_x = x1 - x0 >= y1 - y0;
    let (lo, extent) = if across_x {
        (x0, x1 - x0 + 1)
    } else {
        (y0, y1 - y0 + 1)
    };
    let along = i32::try_from(rng.random_range(30..=70u32)).unwrap_or(50);
    let line = lo + extent * along / 100;
    let mut alley = CellSet::new(piece.width(), piece.height());
    let mut rest = piece.clone();
    for at in piece.iter() {
        if (if across_x { at.0 } else { at.1 }) == line {
            alley.insert(at);
            rest.remove(at);
        }
    }
    (alley, parts(&rest))
}

/// The footprint (width, depth) of the smallest building in the catalogue: a lot that cannot hold
/// even that, turned either way, is no lot.
pub fn least_footprint(catalogue: &super::Settlement) -> (i32, i32) {
    catalogue
        .buildings
        .values()
        .map(|b| (b.size.w.0, b.size.h.0))
        .min_by_key(|&(w, h)| w * h)
        .map_or((0, 0), |(w, h)| {
            (i32::try_from(w).unwrap_or(0), i32::try_from(h).unwrap_or(0))
        })
}

/// Whether `piece` holds a solid rectangle of `least` cells, either way round. A lot round a lake
/// can be big and still be arms too thin for any building.
pub fn holds(piece: &CellSet, least: (i32, i32)) -> bool {
    let rect = |w: i32, h: i32| {
        let mut up = vec![0i32; usize::try_from(piece.width()).unwrap_or(0)];
        for y in 0..piece.height() {
            for (x, run) in up.iter_mut().enumerate() {
                let at = (i32::try_from(x).unwrap_or(0), y);
                *run = if piece.contains(at) { *run + 1 } else { 0 };
            }
            let w = usize::try_from(w).unwrap_or(0);
            if w > 0 && up.windows(w).any(|span| span.iter().all(|&run| run >= h)) {
                return true;
            }
        }
        w <= 0 || h <= 0
    };
    rect(least.0, least.1) || rect(least.1, least.0)
}

/// The first cut of a fresh camp: the cuttable land split to stop sizes into lots, appended to
/// `layout` (their cut lines to its `lanes`). Returns the cells that went back to the land: parts
/// under `SMALLEST`, and lots too thin to hold the `least` footprint.
pub fn first_cut(
    camp: &Camp,
    layout: &mut CampLayout,
    least: (i32, i32),
    rng: &mut Pcg64,
) -> CellSet {
    let land = cuttable(camp);
    let mut back = CellSet::new(land.width(), land.height());
    let mut open = parts(&land);
    open.reverse();
    while let Some(piece) = open.pop() {
        if piece.len() < SMALLEST {
            back.union_with(&piece);
        } else if piece.len() > stop_size(rng) {
            let (alley, pieces) = cut(&piece, rng);
            layout.lanes.union_with(&alley);
            open.extend(pieces.into_iter().rev());
        } else if !holds(&piece, least) {
            back.union_with(&piece);
        } else {
            layout.lots.push(super::layout::Lot {
                cells: piece,
                taken: None,
            });
        }
    }
    back
}

/// How near `lot` is to the inn, in tiles from its middle; 0 with no inn.
fn distance_from_inn(camp: &Camp, lot: &CellSet) -> i32 {
    let (mut sx, mut sy, mut n) = (0i64, 0i64, 0i64);
    for (x, y) in lot.iter() {
        sx += i64::from(x);
        sy += i64::from(y);
        n += 1;
    }
    if n == 0 {
        return 0;
    }
    let middle = (
        i32::try_from(sx / n).unwrap_or(0),
        i32::try_from(sy / n).unwrap_or(0),
    );
    camp.inn
        .iter()
        .map(|at| ranged::distance(middle, at))
        .min()
        .unwrap_or(0)
}

/// Whether `at` is a way in: the road, a lane or a worn path.
pub(super) fn is_way(camp: &Camp, layout: &CampLayout, at: (i32, i32)) -> bool {
    camp.road.contains(at)
        || layout.lanes.contains(at)
        || wear::at(layout, camp.map.width, at) >= wear::TRODDEN
}

/// Whether `at` fronts a way in: within 2 tiles of the road, or 1 of a lane. A worn path is no
/// frontage: people cut across unclaimed ground, and a building claims it without regard to the
/// path, which then bends round it (docs/specs/camp-generation.md, Paths).
pub(super) fn fronts(camp: &Camp, layout: &CampLayout, (x, y): (i32, i32)) -> bool {
    let near = |reach: i32, held: &dyn Fn((i32, i32)) -> bool| {
        (-reach..=reach).any(|dy| (-reach..=reach).any(|dx| held((x + dx, y + dy))))
    };
    near(2, &|c| camp.road.contains(c)) || near(1, &|c| layout.lanes.contains(c))
}

/// Whether `at` is within a tile of worn ground: the frontage of a lot that has none of the
/// road's or a lane's, so a lot is never faced to a path while one faces the road.
pub(super) fn fronts_worn(camp: &Camp, layout: &CampLayout, (x, y): (i32, i32)) -> bool {
    let width = camp.map.width;
    (-1..=1).any(|dy| (-1..=1).any(|dx| wear::at(layout, width, (x + dx, y + dy)) >= wear::TRODDEN))
}

/// The cells of `lot` that front a way: by road or lane, or, if it has none anywhere, by worn
/// ground. Worked out once per lot, never per cell.
pub(super) fn fronting(camp: &Camp, layout: &CampLayout, lot: &CellSet) -> CellSet {
    let mut out = CellSet::new(lot.width(), lot.height());
    for at in lot.iter() {
        if fronts(camp, layout, at) {
            out.insert(at);
        }
    }
    if out.is_empty() {
        for at in lot.iter() {
            if fronts_worn(camp, layout, at) {
                out.insert(at);
            }
        }
    }
    out
}

/// How much a lot gains from the trodden ground across it: a path through a lot says it is
/// central, but only a little, and never as much as the road.
pub(super) fn crossing(camp: &Camp, layout: &CampLayout, cells: &CellSet) -> i64 {
    let worn = cells
        .iter()
        .filter(|&at| wear::at(layout, camp.map.width, at) >= wear::TRODDEN)
        .count();
    i64::try_from(worn.min(8) / 2).unwrap_or(0)
}

/// How well a piece fronts a way in: its cells that front one.
fn frontage(camp: &Camp, layout: &CampLayout, piece: &CellSet) -> usize {
    fronting(camp, layout, piece).len()
}

/// Splits lot `id` for a household that needs `need` cells: while it is bigger than `need` times
/// `1.3 + d/10` (d, tiles from the inn: dense near it, loose far off), it is cut again, the part
/// that fronts a way best (and holds `need`) staying under `id` and the rest becoming free lots.
/// Parts under `SMALLEST` go back to the land. A cut that would leave nothing holding `need` is
/// not made. Returns the lot that remains.
pub fn split(
    camp: &Camp,
    layout: &mut CampLayout,
    id: LotId,
    need: usize,
    least: (i32, i32),
    rng: &mut Pcg64,
) -> LotId {
    for _ in 0..16 {
        let Some(lot) = layout.lots.get(id) else {
            break;
        };
        let tenths = 13 + distance_from_inn(camp, &lot.cells).max(0);
        let limit = need * usize::try_from(tenths).unwrap_or(13) / 10;
        if lot.cells.len() <= limit {
            break;
        }
        let (alley, pieces) = cut(&lot.cells, rng);
        let mut best: Option<(usize, usize)> = None;
        for (i, piece) in pieces.iter().enumerate() {
            if piece.len() < need.max(SMALLEST) || !holds(piece, least) {
                continue;
            }
            let score = frontage(camp, layout, piece);
            if best.is_none_or(|(top, _)| score > top) {
                best = Some((score, i));
            }
        }
        let Some((_, keep)) = best else {
            break;
        };
        layout.lanes.union_with(&alley);
        for (i, piece) in pieces.into_iter().enumerate() {
            if i == keep {
                layout.lots[id].cells = piece;
            } else if piece.len() >= SMALLEST && holds(&piece, least) {
                layout.lots.push(super::layout::Lot {
                    cells: piece,
                    taken: None,
                });
            }
        }
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camp() -> Camp {
        crate::base::camp::camp(&crate::testkit::blueprints())
            .expect("a camp ships")
            .clone()
    }

    fn least() -> (i32, i32) {
        least_footprint(super::super::settlement(&crate::testkit::blueprints()))
    }

    /// A lot of two long thin arms holds no building, though it has the cells for one.
    #[test]
    fn a_horseshoe_of_thin_arms_holds_no_footprint() {
        let mut ring = CellSet::new(20, 12);
        for x in 0..20 {
            for y in 0..2 {
                ring.insert((x, y));
            }
        }
        for y in 2..10 {
            for x in [0, 1, 18, 19] {
                ring.insert((x, y));
            }
        }
        assert!(ring.len() > 60);
        assert!(!holds(&ring, (5, 5)));
        assert!(holds(&ring, (20, 2)));
        assert!(holds(&ring, (2, 20)));
    }

    /// Over seeds of the shipped site (200 under the nudge), the first cut's lots, lanes and returned land make
    /// exactly the cuttable land, lots never overlap and none is under 12 cells.
    #[test]
    fn the_first_cut_covers_the_land_less_the_verge_without_overlap() {
        let camp = camp();
        let land = cuttable(&camp);
        assert!(!land.is_empty());
        for seed in crate::testkit::seeds(40, 200) {
            let mut rng = super::super::seed(seed, 0, 0);
            let mut layout = CampLayout::empty(camp.map.width, camp.map.height);
            let back = first_cut(&camp, &mut layout, least(), &mut rng);
            let mut seen = CellSet::new(camp.map.width, camp.map.height);
            for lot in &layout.lots {
                assert!(lot.cells.len() >= SMALLEST, "seed {seed}: a small lot");
                assert!(!seen.intersects(&lot.cells), "seed {seed}: lots overlap");
                seen.union_with(&lot.cells);
            }
            assert!(
                !seen.intersects(&layout.lanes),
                "seed {seed}: a lane in a lot"
            );
            assert!(!seen.intersects(&back), "seed {seed}: land in a lot");
            seen.union_with(&layout.lanes);
            seen.union_with(&back);
            assert_eq!(seen, land, "seed {seed}: the cut lost or added land");
        }
    }

    /// A split keeps lots disjoint, inside the land and at least 12 cells, over 200 seeds
    /// under the nudge.
    #[test]
    fn a_split_keeps_lots_apart_and_big_enough() {
        let camp = camp();
        let land = cuttable(&camp);
        for seed in crate::testkit::seeds(40, 200) {
            let mut rng = super::super::seed(seed, 0, 0);
            let mut layout = CampLayout::empty(camp.map.width, camp.map.height);
            first_cut(&camp, &mut layout, least(), &mut rng);
            if layout.lots.is_empty() {
                continue;
            }
            let id = layout
                .lots
                .iter()
                .enumerate()
                .max_by_key(|(_, lot)| lot.cells.len())
                .map(|(i, _)| i)
                .unwrap();
            let mut rng = super::super::seed(seed, 1, 1);
            let kept = split(&camp, &mut layout, id, 30, least(), &mut rng);
            assert_eq!(kept, id);
            let mut seen = CellSet::new(camp.map.width, camp.map.height);
            for lot in &layout.lots {
                assert!(lot.cells.len() >= SMALLEST);
                assert!(!seen.intersects(&lot.cells), "seed {seed}: lots overlap");
                seen.union_with(&lot.cells);
            }
            let mut inside = seen.clone();
            inside.intersect_with(&land);
            assert_eq!(inside, seen, "seed {seed}: a lot left the land");
            assert!(!seen.intersects(&layout.lanes));
        }
    }
}
