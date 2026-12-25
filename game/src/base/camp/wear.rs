//! The wear field (docs/specs/camp-generation.md, Paths: a wear field): the ground people have
//! trodden. Every homecoming cycle each standing door walks to the inn and to its nearest entrance
//! by the cheapest way, where worn ground is cheaper, so new paths join old ones; every cell
//! walked gains wear, and every cell loses a little each cycle and more across a gap, so unused
//! paths grass over. Lanes are never drawn: they show only where a walk wears them.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::{Camp, CampLayout, CellSet};
use crate::map::{Terrain, Tile};

/// Wear from which ground reads as trodden.
pub const TRODDEN: u8 = 40;
/// Wear from which ground reads as a path.
pub const PATH: u8 = 120;
/// What one walk adds to a cell it crosses.
const STEP: u8 = 16;
/// What every cell loses each cycle.
const DECAY: u8 = 1;

/// How a cell is drawn, by its wear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Grass,
    Trodden,
    Path,
}

/// The ground `wear` reads as.
pub fn ground(wear: u8) -> Ground {
    if wear >= PATH {
        Ground::Path
    } else if wear >= TRODDEN {
        Ground::Trodden
    } else {
        Ground::Grass
    }
}

/// The wear of `(x, y)` on a site `width` wide; nothing off the field.
pub fn at(layout: &CampLayout, width: i32, (x, y): (i32, i32)) -> u8 {
    if x < 0 || y < 0 || x >= width {
        return 0;
    }
    usize::try_from(y * width + x)
        .ok()
        .and_then(|i| layout.wear.get(i))
        .copied()
        .unwrap_or(0)
}

/// What stepping onto `tile` costs before wear, `None` where nobody walks.
fn base(tile: Tile) -> Option<u32> {
    match tile {
        Tile::Grass => Some(12),
        Tile::Rubble => Some(20),
        Tile::Wall | Tile::Chasm | Tile::DeepWater | Tile::Boulder | Tile::Slit => None,
        _ => Some(10),
    }
}

/// The cells a walker on `from` steps to, with whether the step is a diagonal. A step may not cut
/// the corner of a wall.
pub(super) fn steps(terrain: &Terrain, (x, y): (i32, i32)) -> Vec<((i32, i32), bool)> {
    let way = |at: (i32, i32)| Tile::is_way(terrain.get(at.0, at.1));
    let mut out = Vec::new();
    for dy in -1..=1 {
        for dx in -1..=1 {
            if (dx, dy) == (0, 0) {
                continue;
            }
            let next = (x + dx, y + dy);
            let diagonal = dx != 0 && dy != 0;
            if !way(next) || (diagonal && !(way((x + dx, y)) && way((x, y + dy)))) {
                continue;
            }
            out.push((next, diagonal));
        }
    }
    out
}

/// The cheapest walk from `from` to the nearest cell of `goal` over `map`, both ends included.
/// A step costs its ground times `1 − wear/400` (and √2 across a diagonal), so people follow
/// trodden ground. Ties break on cell order.
pub fn route(
    terrain: &Terrain,
    layout: &CampLayout,
    from: (i32, i32),
    goal: &CellSet,
) -> Option<Vec<(i32, i32)>> {
    let width = terrain.width;
    let index = |(x, y): (i32, i32)| usize::try_from(y * width + x).ok();
    let cells = usize::try_from(width * terrain.height).ok()?;
    let mut cost = vec![u32::MAX; cells];
    let mut came: Vec<Option<(i32, i32)>> = vec![None; cells];
    let mut heap = BinaryHeap::new();
    *cost.get_mut(index(from)?)? = 0;
    heap.push(Reverse((0u32, from.1, from.0)));
    while let Some(Reverse((spent, y, x))) = heap.pop() {
        let here = (x, y);
        if spent > *cost.get(index(here)?)? {
            continue;
        }
        if goal.contains(here) {
            let mut path = vec![here];
            let mut at = here;
            while let Some(&Some(back)) = index(at).and_then(|i| came.get(i)) {
                path.push(back);
                at = back;
            }
            path.reverse();
            return Some(path);
        }
        for (next, diagonal) in steps(terrain, here) {
            let Some(ground) = terrain.get(next.0, next.1).copied().and_then(base) else {
                continue;
            };
            let worn = u32::from(at(layout, width, next));
            let step = ground * (400 - worn) * if diagonal { 14 } else { 10 };
            let total = spent.saturating_add(step);
            let i = index(next)?;
            if total < *cost.get(i)? {
                *cost.get_mut(i)? = total;
                *came.get_mut(i)? = Some(here);
                heap.push(Reverse((total, next.1, next.0)));
            }
        }
    }
    None
}

/// One cycle's walking: every standing door's way to the inn and to its nearest entrance, each
/// cell on it gaining wear. The ways are found against the wear the cycle began with.
pub fn walk(camp: &Camp, layout: &mut CampLayout) {
    let doors: Vec<(i32, i32)> = layout
        .households
        .iter()
        .flat_map(|settled| &settled.buildings)
        .map(|building| building.door_out)
        .collect();
    walk_from(camp, layout, &doors);
}

/// `doors`' ways to the inn and to their nearest entrance, each cell on them gaining wear: a
/// cycle's walk for every door, or a newly settled household wearing its own paths.
pub(super) fn walk_from(camp: &Camp, layout: &mut CampLayout, doors: &[(i32, i32)]) {
    let terrain = layout.lay(&camp.map);
    let mut entrances = CellSet::new(terrain.width, terrain.height);
    for &(at, _) in &camp.entrances {
        entrances.insert(at);
    }
    let mut worn = Vec::new();
    for &door in doors {
        for goal in [&camp.inn, &entrances] {
            if let Some(path) = route(&terrain, layout, door, goal) {
                worn.extend(path);
            }
        }
    }
    let cells = usize::try_from(terrain.width * terrain.height).unwrap_or(0);
    layout.wear.resize(cells, 0);
    for (x, y) in worn {
        if let Ok(i) = usize::try_from(y * terrain.width + x)
            && let Some(wear) = layout.wear.get_mut(i)
        {
            *wear = wear.saturating_add(STEP);
        }
    }
}

/// Every cell loses a little, and `gap` more (a gap's size in cycles: a long one grasses the
/// camp over).
pub fn decay(layout: &mut CampLayout, gap: u32) {
    let lost = DECAY.saturating_add(u8::try_from(gap).unwrap_or(u8::MAX));
    for wear in &mut layout.wear {
        *wear = wear.saturating_sub(lost);
    }
}

/// A homecoming cycle: the field fades, then the doors walk.
pub fn cycle(camp: &Camp, layout: &mut CampLayout, gap: u32) {
    decay(layout, gap);
    walk(camp, layout);
}

#[cfg(test)]
mod tests {
    use super::super::layout::{Settled, Standing};
    use super::*;

    /// A layout with one household whose door opens on the first cell of the first lot.
    fn settled_camp() -> (Camp, CampLayout) {
        let blueprints = crate::testkit::blueprints();
        let camp = crate::base::camp::camp(&blueprints)
            .expect("a camp ships")
            .clone();
        let mut layout = CampLayout::empty(camp.map.width, camp.map.height);
        let mut rng = super::super::seed(1, 0, 0);
        super::super::lots::first_cut(&camp, &mut layout, &mut rng);
        let door_out = layout.lots[0].cells.iter().next().unwrap();
        layout.households.push(Settled {
            id: 0,
            kind: "test".into(),
            lot: Some(0),
            buildings: vec![Standing {
                kind: "test".into(),
                tiles: Vec::new(),
                pieces: Vec::new(),
                door_out,
                stage: Default::default(),
                rooms: Vec::new(),
            }],
            back: Vec::new(),
        });
        (camp, layout)
    }

    #[test]
    fn a_door_wears_its_way_and_the_wear_fades_to_nothing() {
        let (camp, mut layout) = settled_camp();
        walk(&camp, &mut layout);
        assert!(layout.wear.iter().any(|&w| w > 0), "nobody walked");
        for _ in 0..300 {
            decay(&mut layout, 0);
        }
        assert!(layout.wear.iter().all(|&w| w == 0));
    }

    #[test]
    fn a_gap_grasses_the_camp_over_faster() {
        let (camp, mut layout) = settled_camp();
        for _ in 0..20 {
            walk(&camp, &mut layout);
        }
        assert!(layout.wear.iter().any(|&w| w >= PATH));
        decay(&mut layout, 255);
        assert!(layout.wear.iter().all(|&w| w == 0));
    }

    #[test]
    fn walking_follows_trodden_ground() {
        let (camp, mut layout) = settled_camp();
        let map = layout.lay(&camp.map);
        let door = layout.households[0].buildings[0].door_out;
        let first = route(&map, &layout, door, &camp.inn).unwrap();
        for &(x, y) in &first {
            layout.wear[usize::try_from(y * map.width + x).unwrap()] = 255;
        }
        assert_eq!(route(&map, &layout, door, &camp.inn).unwrap(), first);
    }

    #[test]
    fn wear_reads_as_grass_trodden_or_path() {
        assert_eq!(ground(0), Ground::Grass);
        assert_eq!(ground(TRODDEN), Ground::Trodden);
        assert_eq!(ground(PATH), Ground::Path);
    }
}
