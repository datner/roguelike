//! The checks of docs/specs/camp-generation.md (The checks), each a function returning
//! `Result<(), Fault>`: run on every generated household before it is kept and by the tests over
//! many seeds. A failure rejects a placement, never ships one. Checks 3 and 9 are here.

use super::layout::{ShellTile, Standing};
use super::{Camp, CampLayout, CellSet, lots, wear};
use crate::map::Tile;

/// A check that failed: its number in the spec and what it found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub check: u8,
    pub why: String,
}

/// Check 3: every dungeon entrance and every standing door is reached from the road, walking.
pub fn reached_from_road(camp: &Camp, layout: &CampLayout) -> Result<(), Fault> {
    let map = layout.lay(&camp.map);
    let mut reached = CellSet::new(map.width, map.height);
    let mut open: Vec<(i32, i32)> = camp.road.iter().collect();
    for &at in &open {
        reached.insert(at);
    }
    while let Some(here) = open.pop() {
        for (next, _) in wear::steps(&map, here) {
            if !reached.contains(next) {
                reached.insert(next);
                open.push(next);
            }
        }
    }
    let doors = layout
        .households
        .iter()
        .flat_map(|settled| &settled.buildings)
        .flat_map(|building| &building.tiles)
        .filter(|&&(_, tile)| tile == ShellTile::Door)
        .map(|&(at, _)| at);
    let stairs = camp.entrances.iter().map(|&(at, _)| at);
    for at in stairs.chain(doors) {
        if !reached.contains(at) {
            return Err(Fault {
                check: 3,
                why: format!("{at:?} is not reached from the road"),
            });
        }
    }
    Ok(())
}

/// Check 9: a standing building's cells are on buildable site land, or on site rock it reuses as
/// wall.
pub fn on_land(camp: &Camp, building: &Standing) -> Result<(), Fault> {
    let land = lots::buildable(camp);
    for &(at, tile) in &building.tiles {
        let rock = camp.map.get(at.0, at.1) == Some(&Tile::Wall);
        if !(land.contains(at) || rock && tile == ShellTile::Wall) {
            return Err(Fault {
                check: 9,
                why: format!("{at:?} of {} is not on buildable land", building.kind),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::layout::{Settled, Stage};
    use super::*;

    fn camp() -> Camp {
        crate::testkit::blueprints()
            .camp()
            .expect("a camp ships")
            .clone()
    }

    fn standing(tiles: Vec<((i32, i32), ShellTile)>) -> Standing {
        Standing {
            kind: "hut".into(),
            tiles,
            pieces: Vec::new(),
            door_out: (0, 0),
            stage: Stage::Thriving,
        }
    }

    #[test]
    fn a_fresh_camp_reaches_every_entrance_from_the_road() {
        let camp = camp();
        let layout = CampLayout::empty(camp.map.width, camp.map.height);
        assert_eq!(reached_from_road(&camp, &layout), Ok(()));
    }

    #[test]
    fn a_door_shut_off_from_the_road_is_a_fault() {
        let camp = camp();
        let mut layout = CampLayout::empty(camp.map.width, camp.map.height);
        // Site rock is never walked: a door in the middle of it cannot be reached.
        let rock = (0, 0);
        assert_eq!(camp.map.get(0, 0), Some(&Tile::Wall));
        layout.households.push(Settled {
            id: 0,
            kind: "x".into(),
            lot: 0,
            buildings: vec![standing(vec![(rock, ShellTile::Door)])],
            back: Vec::new(),
        });
        assert_eq!(reached_from_road(&camp, &layout).unwrap_err().check, 3);
    }

    #[test]
    fn a_building_stands_on_land_or_on_rock_as_wall() {
        let camp = camp();
        let land = lots::buildable(&camp).iter().next().unwrap();
        let rock = (0, 0);
        assert_eq!(
            on_land(
                &camp,
                &standing(vec![(land, ShellTile::Floor), (rock, ShellTile::Wall)])
            ),
            Ok(())
        );
        assert_eq!(
            on_land(&camp, &standing(vec![(rock, ShellTile::Floor)]))
                .unwrap_err()
                .check,
            9
        );
        let road = camp.road.iter().next().unwrap();
        assert!(on_land(&camp, &standing(vec![(road, ShellTile::Wall)])).is_err());
    }
}
