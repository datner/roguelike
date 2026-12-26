//! The back of a lot (docs/specs/camp-generation.md, The back of a lot): what a household keeps
//! behind its buildings. The pen and the coop go to the far end from the street; a garden of rows
//! along the lot's long axis takes the rest, capped at three times the house's footprint so an
//! edge cottage never gets a field; the rest stays grass, the household's common ground. A
//! one-tile verge round every building and along every way keeps rows out of lanes and doors.

use rand_pcg::Pcg64;

use super::building::Back;
use super::layout::{BackTile, ShellTile, Standing};
use super::shell::{Cell, Side, chebyshev, n8, shuffle};
use super::{Camp, CampLayout, CellSet, lots};
use crate::map::Tile;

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

/// The outline of the homestead (the caller claims it into the lot): the border of the rectangle round its buildings and back, so
/// where it starts and ends reads at a glance. It leaves a gate at each door and stops at a
/// way, rock or another household's land: a gap there is where people walk.
fn fence(
    camp: &Camp,
    layout: &CampLayout,
    back: &[(Cell, BackTile)],
    buildings: &[Standing],
) -> Vec<Cell> {
    // A yard is already a fenced ground with its own gate onto the way: a second fence would
    // only wall the business off.
    let yarded = buildings.iter().any(|b| {
        b.tiles
            .iter()
            .any(|(_, t)| matches!(t, ShellTile::Yard | ShellTile::Fence))
    });
    // A bare cottage keeps nothing to fence off: no back, no fence.
    if yarded || back.is_empty() {
        return Vec::new();
    }
    // The homestead is a rectangle: the box round everything the household holds, a step out.
    // A defined shape reads as a plot; a shrink-wrap of the placed things reads as litter.
    let held: Vec<Cell> = back
        .iter()
        .map(|&(at, _)| at)
        .chain(
            buildings
                .iter()
                .flat_map(|b| b.tiles.iter().map(|&(at, _)| at)),
        )
        .collect();
    let (Some(x0), Some(x1), Some(y0), Some(y1)) = (
        held.iter().map(|c| c.0).min(),
        held.iter().map(|c| c.0).max(),
        held.iter().map(|c| c.1).min(),
        held.iter().map(|c| c.1).max(),
    ) else {
        return Vec::new();
    };
    let (x0, x1, y0, y1) = (x0 - 1, x1 + 1, y0 - 1, y1 + 1);
    // Open floor only: not rock, water or another household's walls.
    let terrain = layout.lay(&camp.map);
    let mut border = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            let edge = x == x0 || x == x1 || y == y0 || y == y1;
            let at = (x, y);
            // The cell outside each door is its gate, left open.
            if edge
                && terrain.get(x, y) == Some(&Tile::Floor)
                && !held.contains(&at)
                // Never along a way: the frontage stays open to the street.
                && !n8(at).any(|near| lots::is_way(camp, layout, near))
                && !lots::is_way(camp, layout, at)
                && buildings.iter().all(|b| chebyshev(at, b.door_out) > 1)
            {
                border.push(at);
            }
        }
    }
    border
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
    let fenced = fence(camp, layout, &tiles, buildings);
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
