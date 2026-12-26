//! The back of a lot (docs/specs/camp-generation.md, The back of a lot): what a household keeps
//! behind its buildings. The pen and the coop go to the far end from the street; a garden of rows
//! along the lot's long axis takes the rest, capped at three times the house's footprint so an
//! edge cottage never gets a field; the rest stays grass, the household's common ground. A
//! one-tile verge round every building and along every way keeps rows out of lanes and doors.

use rand_pcg::Pcg64;

use super::building::Back;
use super::layout::{BackTile, ShellTile, Standing};
use super::shell::{Cell, Side, n4, n8, shuffle};
use super::{Camp, CampLayout, CellSet, lots};

/// A garden is at most this many times the house's footprint.
const CAP: usize = 3;

/// The pen's fenced rectangle, before it is turned.
const PEN: (i32, i32) = (4, 3);

/// The land of `lot` a back may take: not a building, a piece or a door's step, and a verge
/// away from each of them and from every way in (the road, a lane, a worn path).
fn free(camp: &Camp, layout: &CampLayout, lot: &CellSet, buildings: &[Standing]) -> CellSet {
    let mut held = CellSet::new(lot.width(), lot.height());
    let cells = buildings.iter().flat_map(|building| {
        building
            .tiles
            .iter()
            .map(|&(at, _)| at)
            .chain(building.pieces.iter().map(|(at, _)| *at))
            .chain(std::iter::once(building.door_out))
    });
    for at in cells {
        held.insert(at);
        for near in n8(at) {
            held.insert(near);
        }
    }
    let mut free = lot.clone();
    free.difference_with(&held);
    let ways: Vec<Cell> = free
        .iter()
        .filter(|&at| n8(at).any(|near| lots::is_way(camp, layout, near)))
        .collect();
    for at in ways {
        free.remove(at);
    }
    free
}

/// `free` without its necks and slivers: a cell stays only if some 3×3 block of free ground
/// holds it. A plot behind a one-wide neck is another place, not the house's back, so a row
/// never runs off down a gap to a far arm of the lot.
fn opened(free: &CellSet) -> CellSet {
    let mut out = CellSet::new(free.width(), free.height());
    for at in free
        .iter()
        .filter(|&at| n8(at).all(|near| free.contains(near)))
    {
        out.insert(at);
        for near in n8(at) {
            out.insert(near);
        }
    }
    out
}

/// How far from its house a garden reaches, in steps over free ground: a long lot would
/// otherwise send the rows to its far end, hanging off nothing.
const REACH: u32 = 7;

/// The part of `free` within `REACH` steps of the buildings. Seeds are the free cells just past
/// the verge.
fn joined(free: &CellSet, buildings: &[Standing]) -> CellSet {
    let mut seen = CellSet::new(free.width(), free.height());
    let mut open: Vec<Cell> = Vec::new();
    for building in buildings {
        for &((x, y), _) in &building.tiles {
            for dy in -2..=2 {
                for dx in -2..=2 {
                    let at = (x + dx, y + dy);
                    if free.contains(at) && !seen.contains(at) {
                        seen.insert(at);
                        open.push(at);
                    }
                }
            }
        }
    }
    for _ in 0..REACH {
        let mut next = Vec::new();
        for at in open {
            for near in n8(at) {
                if free.contains(near) && !seen.contains(near) {
                    seen.insert(near);
                    next.push(near);
                }
            }
        }
        open = next;
    }
    seen
}

/// How far from the street `at` lies: larger is deeper into the lot.
fn depth(street: Side, at: Cell) -> i32 {
    let (dx, dy) = street.step();
    -(at.0 * dx + at.1 * dy)
}

/// `free`'s cells, the far end from the street first, then in cell order.
fn far_first(free: &CellSet, street: Side) -> Vec<Cell> {
    let mut cells: Vec<Cell> = free.iter().collect();
    cells.sort_by_key(|&at| (-depth(street, at), at.1, at.0));
    cells
}

/// Takes `cells` and a verge round them out of `free`.
fn take(free: &mut CellSet, cells: &[Cell]) {
    for &at in cells {
        free.remove(at);
        for near in n8(at) {
            free.remove(near);
        }
    }
}

/// The first rectangle of `size` (either turn) wholly in `free`, farthest from the street.
fn stamp(free: &CellSet, street: Side, size: (i32, i32), rng: &mut Pcg64) -> Option<Vec<Cell>> {
    let mut turns = vec![size, (size.1, size.0)];
    shuffle(&mut turns, rng);
    far_first(free, street).into_iter().find_map(|(x, y)| {
        turns.iter().find_map(|&(w, h)| {
            let cells: Vec<Cell> = (0..h)
                .flat_map(|dy| (0..w).map(move |dx| (x + dx, y + dy)))
                .collect();
            cells.iter().all(|&at| free.contains(at)).then_some(cells)
        })
    })
}

/// The house's footprint: the household's last building, its shell without the yard.
fn footprint(buildings: &[Standing]) -> usize {
    buildings.last().map_or(0, |house| {
        house
            .tiles
            .iter()
            .filter(|(_, tile)| !matches!(tile, ShellTile::Yard | ShellTile::Fence))
            .count()
    })
}

/// The outline of what the back holds: the cells one step round its tiles (a garden's rows
/// and the grass between them count as one plot) that are free ground. It is only ever behind
/// the house, so the street side stays open, and it stops where a building, a way or the lot's
/// edge is: a gap there is where the household walks through, never a hole to mend.
fn fence(free: &CellSet, back: &[(Cell, BackTile)]) -> Vec<Cell> {
    let mut hull = CellSet::new(free.width(), free.height());
    let mut held = CellSet::new(free.width(), free.height());
    for &(at, _) in back {
        held.insert(at);
        hull.insert(at);
        for near in n8(at) {
            hull.insert(near);
        }
    }
    free.iter()
        .filter(|&at| {
            hull.contains(at)
                && !held.contains(at)
                && n4(at).iter().any(|&near| !hull.contains(near))
        })
        .collect()
}

/// Lays `wants` (in the household's order) on the back of `lot` behind `buildings`, whose front
/// faces `street`. Returns the tiles and a note for each part that found no room.
pub fn lay(
    camp: &Camp,
    layout: &CampLayout,
    lot: &CellSet,
    buildings: &[Standing],
    street: Side,
    wants: &[Back],
    rng: &mut Pcg64,
) -> (Vec<(Cell, BackTile)>, Vec<String>) {
    let mut free = free(camp, layout, lot, buildings);
    let ground = free.clone();
    let mut tiles = Vec::new();
    let mut notes = Vec::new();
    for want in wants {
        match want {
            Back::Pen | Back::Coop => {
                let (size, tile, word) = match want {
                    Back::Pen => (PEN, BackTile::Pen, "pen"),
                    _ => ((2, 1), BackTile::Coop, "coop"),
                };
                match stamp(&free, street, size, rng) {
                    Some(cells) => {
                        take(&mut free, &cells);
                        tiles.extend(cells.into_iter().map(|at| (at, tile)));
                    }
                    None => notes.push(format!("no room for the {word}")),
                }
            }
            Back::Garden => {
                let rows = garden(
                    &joined(&opened(&free), buildings),
                    lot,
                    street,
                    CAP * footprint(buildings),
                );
                if rows.is_empty() {
                    notes.push("no room for the garden".into());
                }
                for &at in &rows {
                    free.remove(at);
                }
                tiles.extend(rows.into_iter().map(|at| (at, BackTile::Garden)));
            }
        }
    }
    let fenced = fence(&ground, &tiles);
    tiles.extend(fenced.into_iter().map(|at| (at, BackTile::Fence)));
    (tiles, notes)
}

/// Rows along the lot's long axis, every other line, the far end first, up to `cap` cells.
fn garden(free: &CellSet, lot: &CellSet, street: Side, cap: usize) -> Vec<Cell> {
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for (x, y) in lot.iter() {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let along_x = x1 - x0 >= y1 - y0;
    far_first(free, street)
        .into_iter()
        .filter(|&(x, y)| {
            if along_x {
                (y - y0) % 2 == 0
            } else {
                (x - x0) % 2 == 0
            }
        })
        .take(cap)
        .collect()
}
