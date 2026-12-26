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
pub(super) fn steps(terrain: &Terrain, at: (i32, i32)) -> Vec<((i32, i32), bool)> {
    steps_over(terrain, at, false)
}

/// `steps`, with deep water a step too when `swim`: how a walker plans a bridge.
fn steps_over(terrain: &Terrain, (x, y): (i32, i32), swim: bool) -> Vec<((i32, i32), bool)> {
    let way = |at: (i32, i32)| {
        let tile = terrain.get(at.0, at.1);
        Tile::is_way(tile) || (swim && tile == Some(&Tile::DeepWater))
    };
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
    route_with(terrain, layout, from, goal, false)
}

/// What stepping onto deep water costs when a walk may bridge it: dear enough that a way round
/// of a few dozen tiles is still the cheaper, so bridges go only where there is no way round.
const WATER: u32 = 60;
/// The most water a walk may bridge: past it the walk keeps to the shore.
const SPAN: usize = 3;

/// `route`, bridging deep water when `bridging`.
fn route_with(
    terrain: &Terrain,
    layout: &CampLayout,
    from: (i32, i32),
    goal: &CellSet,
    bridging: bool,
) -> Option<Vec<(i32, i32)>> {
    let width = terrain.width;
    let index = |(x, y): (i32, i32)| usize::try_from(y * width + x).ok();
    let cells = usize::try_from(width * terrain.height).ok()?;
    let mut cost = vec![u32::MAX; cells];
    let mut came: Vec<Option<(i32, i32)>> = vec![None; cells];
    let mut heap = BinaryHeap::new();
    *cost.get_mut(index(from)?)? = 0;
    heap.push(Reverse((0u32, from.1, from.0)));
    let mut steps = 0usize;
    while let Some(Reverse((spent, y, x))) = heap.pop() {
        steps += 1;
        if steps > crate::MAX_ITERATIONS {
            return None;
        }
        let here = (x, y);
        if spent > *cost.get(index(here)?)? {
            continue;
        }
        if goal.contains(here) {
            let mut path = vec![here];
            let mut at = here;
            let mut back_steps = 0usize;
            while let Some(&Some(back)) = index(at).and_then(|i| came.get(i)) {
                back_steps += 1;
                if back_steps > crate::MAX_ITERATIONS {
                    return None;
                }
                path.push(back);
                at = back;
            }
            path.reverse();
            return Some(path);
        }
        for (next, diagonal) in steps_over(terrain, here, bridging) {
            let tile = terrain.get(next.0, next.1).copied();
            let Some(ground) = (match tile {
                Some(Tile::DeepWater) if bridging => Some(WATER),
                _ => tile.and_then(base),
            }) else {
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

/// The way a door walks: bridging at most `SPAN` tiles of water if that is the cheapest, else
/// keeping to the shore.
fn way(
    terrain: &Terrain,
    layout: &CampLayout,
    from: (i32, i32),
    goal: &CellSet,
) -> Option<Vec<(i32, i32)>> {
    if let Some(path) = route_with(terrain, layout, from, goal, true) {
        let wet = path
            .iter()
            .filter(|&&(x, y)| terrain.get(x, y) == Some(&Tile::DeepWater))
            .count();
        if wet <= SPAN {
            return Some(path);
        }
    }
    route_with(terrain, layout, from, goal, false)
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
    let mut terrain = layout.lay(&camp.map);
    if layout.bridges.width() != terrain.width || layout.bridges.height() != terrain.height {
        layout.bridges = CellSet::new(terrain.width, terrain.height);
    }
    let mut entrances = CellSet::new(terrain.width, terrain.height);
    for &(at, _) in &camp.entrances {
        entrances.insert(at);
    }
    let mut worn = Vec::new();
    for &door in doors {
        for goal in [&camp.inn, &entrances] {
            if let Some(path) = way(&terrain, layout, door, goal) {
                // A walk over water lays its bridge: rubble, and walked on from now on.
                for &(x, y) in &path {
                    if terrain.get(x, y) == Some(&Tile::DeepWater) {
                        terrain.set(x, y, Tile::Rubble);
                        layout.bridges.insert((x, y));
                    }
                }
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
        super::super::lots::first_cut(&camp, &mut layout, (0, 0), &mut rng);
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

    /// A strip of water of `wet` tiles across a corridor with no way round: a walk bridges it up
    /// to `SPAN` tiles, laying rubble, and leaves a wider lake unbridged.
    fn across(wet: i32) -> (Terrain, CampLayout, CellSet) {
        let width = wet + 4;
        let mut map = Terrain::new(width, 3, Tile::Wall);
        for x in 1..width - 1 {
            map.set(
                x,
                1,
                if (2..2 + wet).contains(&x) {
                    Tile::DeepWater
                } else {
                    Tile::Floor
                },
            );
        }
        let mut goal = CellSet::new(width, 3);
        goal.insert((width - 2, 1));
        (map, CampLayout::empty(width, 3), goal)
    }

    #[test]
    fn a_walk_bridges_a_narrow_water_and_not_a_wide_one() {
        let (map, layout, goal) = across(3);
        let path = way(&map, &layout, (1, 1), &goal).unwrap();
        assert_eq!(path.last(), Some(&(5, 1)));
        let (map, layout, goal) = across(4);
        assert!(way(&map, &layout, (1, 1), &goal).is_none());
    }

    #[test]
    fn a_bridge_is_kept_as_rubble() {
        let (map, mut layout, goal) = across(2);
        let mut camp = settled_camp().0;
        camp.map = map;
        camp.inn = goal;
        camp.entrances.clear();
        layout.households = settled_camp().1.households;
        layout.households[0].buildings[0].door_out = (1, 1);
        walk_from(&camp, &mut layout, &[(1, 1)]);
        assert_eq!(layout.bridges.len(), 2);
        assert_eq!(layout.lay(&camp.map).get(2, 1), Some(&Tile::Rubble));
    }

    #[test]
    fn wear_reads_as_grass_trodden_or_path() {
        assert_eq!(ground(0), Ground::Grass);
        assert_eq!(ground(TRODDEN), Ground::Trodden);
        assert_eq!(ground(PATH), Ground::Path);
    }
}
