//! The checks of docs/specs/camp-generation.md (The checks), each a function returning
//! `Result<(), Fault>`: run on every generated household before it is kept and by the tests over
//! many seeds. A failure rejects a placement, never ships one. Checks 1, 2, 4, 5 and 6 judge one
//! building as it is generated (a `Shell`, which still knows its core, pieces and gate); 3, 7, 8
//! and 9 judge what stands.

use super::furnish::{self, Clearance};
use super::layout::{Settled, ShellTile, Standing};
use super::shell::{Cell, Ground, Item, Shell, chebyshev, n4, sub};
use super::{Camp, CampLayout, CellSet, lots, wear};
use crate::map::Tile;

/// A check that failed: its number in the spec and what it found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub check: u8,
    pub why: String,
}

fn fault(check: u8, why: String) -> Fault {
    Fault { check, why }
}

/// Check 1: every floor tile of a building is reached from its door; every furniture tile touches
/// a reached floor.
pub fn reached_inside(shell: &Shell) -> Result<(), Fault> {
    furnish::reach_holds(shell).map_err(|why| fault(1, format!("{}: {why}", shell.kind)))
}

/// Check 2: no land is shut inside a building's bounds. Everything in its bounding box that is
/// not the building must be reached from outside the box, round its walls, its yard's fence and
/// the furniture it set outside.
pub fn nothing_shut_in(shell: &Shell) -> Result<(), Fault> {
    let building: Vec<Cell> = shell.cells().filter(|&at| shell.is_building(at)).collect();
    let (Some(x0), Some(x1), Some(y0), Some(y1)) = (
        building.iter().map(|c| c.0).min(),
        building.iter().map(|c| c.0).max(),
        building.iter().map(|c| c.1).min(),
        building.iter().map(|c| c.1).max(),
    ) else {
        return Ok(());
    };
    let inside_box = |at: Cell| at.0 >= x0 && at.0 <= x1 && at.1 >= y0 && at.1 <= y1;
    let blocks = |at: Cell| {
        shell.is_building(at)
            || shell.tile(at) == Some(ShellTile::Fence)
            || shell.item(at).is_some()
    };
    // A flat grid over the shell's local cells: this runs once per outside piece tried, so the
    // flood must stay O(cells).
    let ((ox, oy), width, height) = shell.bounds();
    let slot = |(x, y): Cell| {
        let (lx, ly) = (x - ox, y - oy);
        (lx >= 0 && ly >= 0 && lx < width && ly < height)
            .then(|| usize::try_from(ly * width + lx).ok())
            .flatten()
    };
    let mut reached = vec![false; usize::try_from(width * height).unwrap_or(0)];
    let mut open: Vec<Cell> = Vec::new();
    for at in shell.cells() {
        if !inside_box(at)
            && !blocks(at)
            && let Some(seen) = slot(at).and_then(|i| reached.get_mut(i))
        {
            *seen = true;
            open.push(at);
        }
    }
    while let Some(here) = open.pop() {
        for next in n4(here) {
            if blocks(next) {
                continue;
            }
            if let Some(seen) = slot(next).and_then(|i| reached.get_mut(i))
                && !*seen
            {
                *seen = true;
                open.push(next);
            }
        }
    }
    for at in shell.cells() {
        let seen = slot(at)
            .and_then(|i| reached.get(i))
            .copied()
            .unwrap_or(false);
        if inside_box(at) && !blocks(at) && !seen {
            return Err(fault(
                2,
                format!("{}: the land at {at:?} is shut in", shell.kind),
            ));
        }
    }
    Ok(())
}

/// Check 4: a core touches a real wall: a wall, not the open side or a door.
pub fn core_on_wall(shell: &Shell) -> Result<(), Fault> {
    let touches = shell
        .core
        .iter()
        .filter(|&&at| shell.item(at).is_some())
        .any(|&at| {
            n4(at)
                .iter()
                .any(|&n| shell.tile(n) == Some(ShellTile::Wall))
        });
    if touches {
        Ok(())
    } else {
        Err(fault(
            4,
            format!("{}: the core touches no wall", shell.kind),
        ))
    }
}

/// Check 5: nothing stands within another piece's keep-clear distance; a piece's own tiles (the
/// core's among themselves) are excepted.
pub fn kept_clear(shell: &Shell, clearance: &Clearance) -> Result<(), Fault> {
    let items: Vec<(Cell, &Item)> = shell
        .cells()
        .filter_map(|at| shell.item(at).map(|item| (at, item)))
        .collect();
    for (i, &(at, item)) in items.iter().enumerate() {
        for &(other, theirs) in items.iter().skip(i + 1) {
            let distance = clearance.get(&item.id).max(clearance.get(&theirs.id));
            if item.piece != theirs.piece && chebyshev(at, other) <= distance {
                return Err(fault(
                    5,
                    format!(
                        "{}: {} at {other:?} is within {distance} of {} at {at:?}",
                        shell.kind, theirs.id, item.id
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Check 6: a yard is behind its building's open side and has a gate to walkable ground.
pub fn yard_behind_open_side(shell: &Shell, ground: &Ground) -> Result<(), Fault> {
    let yard: Vec<Cell> = shell
        .cells()
        .filter(|&at| shell.tile(at) == Some(ShellTile::Yard))
        .collect();
    if yard.is_empty() {
        return Ok(());
    }
    let kind = &shell.kind;
    let Some(side) = shell.open else {
        return Err(fault(6, format!("{kind}: a yard with no open side")));
    };
    let Some((gate, beyond)) = shell.gate else {
        return Err(fault(6, format!("{kind}: a yard with no gate")));
    };
    for &at in yard.iter().filter(|&&at| at != gate) {
        let mut back = at;
        let behind = (0..=4).any(|_| {
            back = sub(back, side.step());
            shell.tile(back) == Some(ShellTile::OpenSide)
        });
        if !behind {
            return Err(fault(
                6,
                format!("{kind}: the yard at {at:?} is not behind the open side"),
            ));
        }
    }
    let opens = n4(gate).contains(&beyond)
        && n4(gate).iter().any(|n| yard.contains(n) && *n != gate)
        && shell.tile(beyond).is_none()
        && ground.walkable(beyond);
    if !opens {
        return Err(fault(
            6,
            format!("{kind}: the yard's gate at {gate:?} opens on nothing"),
        ));
    }
    Ok(())
}

/// Checks 1, 2, 4, 5 and 6 on one generated building, first fault first.
pub fn building(shell: &Shell, clearance: &Clearance, ground: &Ground) -> Result<(), Fault> {
    reached_inside(shell)?;
    nothing_shut_in(shell)?;
    core_on_wall(shell)?;
    kept_clear(shell, clearance)?;
    yard_behind_open_side(shell, ground)
}

/// Check 3: every dungeon entrance and every standing door is reached from the road, walking, and
/// not by a detour: its walk is at most `max(straight * 5 / 2, straight + 6)` steps, `straight`
/// being its Chebyshev distance to the nearest road cell. A way round a lake that is no way at all
/// fails here, and a door that faces away from the road is moved or the lot given up.
pub fn reached_from_road(camp: &Camp, layout: &CampLayout) -> Result<(), Fault> {
    let terrain = layout.lay(&camp.map);
    let roads: Vec<Cell> = camp.road.iter().collect();
    let field = walked(&terrain, &roads);
    // A building's doorstep: an inner door's walk is through the building, no detour of the camp's.
    let doors = layout
        .households
        .iter()
        .flat_map(|settled| &settled.buildings)
        .map(|building| building.door_out);
    // The way into the dungeons is the site's, not the household's: it must be reached, but a
    // winding one never refuses a household.
    for &(at, _) in &camp.entrances {
        if field.get(at).is_none() {
            return Err(fault(3, format!("{at:?} is not reached from the road")));
        }
    }
    for at in doors {
        let Some(steps) = field.get(at) else {
            return Err(fault(3, format!("{at:?} is not reached from the road")));
        };
        let straight = roads
            .iter()
            .map(|&road| chebyshev(at, road))
            .min()
            .unwrap_or(0);
        let cap = (straight * 5 / 2).max(straight + 6);
        if steps > cap {
            return Err(fault(
                3,
                format!("{at:?} is {steps} steps from the road, {straight} as the crow walks"),
            ));
        }
    }
    Ok(())
}

/// Check 10: a household's other buildings' doors are not a walk round the block from its first
/// building's: within `max(straight * 2, straight + 8)` steps of it, the house to its shop.
pub fn commute(camp: &Camp, layout: &CampLayout, settled: &Settled) -> Result<(), Fault> {
    let Some((shop, others)) = settled.buildings.split_first() else {
        return Ok(());
    };
    let terrain = layout.lay(&camp.map);
    let field = walked(&terrain, &[shop.door_out]);
    for other in others {
        let straight = chebyshev(shop.door_out, other.door_out);
        let cap = (straight * 2).max(straight + 8);
        match field.get(other.door_out) {
            Some(steps) if steps <= cap => {}
            found => {
                return Err(fault(
                    10,
                    format!(
                        "{}: the {} door is {} from the {} door (at most {cap})",
                        settled.kind,
                        other.kind,
                        found.map_or("out of reach".to_string(), |s| format!("{s} steps")),
                        shop.kind
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Steps walked from the nearest of `from` to each cell, by `wear::steps`.
struct Walked {
    width: i32,
    steps: Vec<Option<i32>>,
}

impl Walked {
    fn get(&self, (x, y): Cell) -> Option<i32> {
        if x < 0 || y < 0 || x >= self.width {
            return None;
        }
        let i = usize::try_from(y * self.width + x).ok()?;
        self.steps.get(i).copied().flatten()
    }
}

fn walked(terrain: &crate::map::Terrain, from: &[Cell]) -> Walked {
    let mut field = Walked {
        width: terrain.width,
        steps: vec![None; usize::try_from(terrain.width * terrain.height).unwrap_or(0)],
    };
    let mut open = std::collections::VecDeque::new();
    for &at in from {
        if let Some(i) = usize::try_from(at.1 * terrain.width + at.0).ok()
            && let Some(slot) = field.steps.get_mut(i)
        {
            *slot = Some(0);
            open.push_back(at);
        }
    }
    while let Some(here) = open.pop_front() {
        let next = field.get(here).unwrap_or(0) + 1;
        for (to, _) in wear::steps(terrain, here) {
            let Ok(i) = usize::try_from(to.1 * terrain.width + to.0) else {
                continue;
            };
            if let Some(slot) = field.steps.get_mut(i)
                && slot.is_none()
            {
                *slot = Some(next);
                open.push_back(to);
            }
        }
    }
    field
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

/// Check 7: every building of a household lies inside its lot, every back tile too; a wall may
/// stand on site rock it reuses.
pub fn in_lot(camp: &Camp, lot: &CellSet, settled: &Settled) -> Result<(), Fault> {
    let rock = |at: Cell| camp.map.get(at.0, at.1) == Some(&Tile::Wall);
    for building in &settled.buildings {
        for &(at, tile) in &building.tiles {
            if !(lot.contains(at) || tile == ShellTile::Wall && rock(at)) {
                return Err(fault(
                    7,
                    format!("{at:?} of {} is outside its lot", building.kind),
                ));
            }
        }
        for (at, id) in &building.pieces {
            if !lot.contains(*at) && !building.tiles.iter().any(|(t, _)| t == at) {
                return Err(fault(7, format!("the {id} at {at:?} is outside its lot")));
            }
        }
    }
    for &(at, _) in &settled.back {
        if !lot.contains(at) {
            return Err(fault(
                7,
                format!("{}'s back at {at:?} is outside its lot", settled.kind),
            ));
        }
    }
    Ok(())
}

/// Check 8: buildings of different households keep a one-tile gap. No household shares a party
/// wall yet: the dense heart's exception waits for the placer to offer one.
pub fn apart(layout: &CampLayout) -> Result<(), Fault> {
    let (width, height) = (layout.lanes.width(), layout.lanes.height());
    let mut owner: Vec<Option<usize>> = vec![None; usize::try_from(width * height).unwrap_or(0)];
    let slot = |(x, y): Cell| {
        (x >= 0 && y >= 0 && x < width && y < height)
            .then(|| usize::try_from(y * width + x).ok())
            .flatten()
    };
    let cells = |settled: &'_ Settled| -> Vec<Cell> {
        settled
            .buildings
            .iter()
            .flat_map(|b| {
                b.tiles
                    .iter()
                    .map(|&(at, _)| at)
                    .chain(b.pieces.iter().map(|(at, _)| *at))
            })
            .collect()
    };
    for (i, settled) in layout.households.iter().enumerate() {
        for at in cells(settled) {
            if let Some(slot) = slot(at).and_then(|s| owner.get_mut(s)) {
                *slot = Some(i);
            }
        }
    }
    for (i, settled) in layout.households.iter().enumerate() {
        for at in cells(settled) {
            let near = std::iter::once(at).chain(super::shell::n8(at));
            for n in near {
                if let Some(Some(other)) = slot(n).and_then(|s| owner.get(s))
                    && *other != i
                {
                    return Err(fault(
                        8,
                        format!(
                            "{} at {at:?} touches {}",
                            settled.kind, layout.households[*other].kind
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::layout::Stage;
    use super::*;

    fn camp() -> Camp {
        crate::base::camp::camp(&crate::testkit::blueprints())
            .expect("a camp ships")
            .clone()
    }

    use super::super::furnish::furnish;
    use super::super::shell::{Footprint, Item, Side, raise};
    use crate::map::Terrain;

    /// A fixed plot: open ground with rock to the west that the shell's west wall reuses, and
    /// water to the east for a trough.
    struct Plot {
        map: Terrain,
        plot: CellSet,
        road: CellSet,
    }

    const AT: Cell = (14, 14);

    fn plot() -> Plot {
        let (w, h) = (48, 40);
        let mut map = Terrain::new(w, h, Tile::Grass);
        let mut plot = CellSet::new(w, h);
        let mut road = CellSet::new(w, h);
        for y in 0..h {
            for x in 0..w {
                if x <= AT.0 {
                    map.set(x, y, Tile::Wall);
                } else if (30..33).contains(&x) && (20..24).contains(&y) {
                    map.set(x, y, Tile::DeepWater);
                } else if y == h - 2 {
                    road.insert((x, y));
                } else if x > 0 && y > 0 && x < w - 1 && y < h - 3 {
                    plot.insert((x, y));
                }
            }
        }
        Plot { map, plot, road }
    }

    impl Plot {
        fn ground(&self) -> Ground<'_> {
            Ground {
                map: &self.map,
                plot: &self.plot,
                road: &self.road,
            }
        }
    }

    /// Raises and furnishes `kind` on the fixed plot, `None` when the shell or its core failed.
    fn built(
        blueprints: &crate::blueprint::Blueprints,
        kind: &str,
        seed: u64,
        plot: &Plot,
    ) -> Option<(Shell, Clearance)> {
        let building = crate::base::camp::settlement(blueprints)
            .buildings
            .get(kind)?;
        let clearance = Clearance::of(building, blueprints);
        let ground = plot.ground();
        let mut rng = super::super::seed(seed, 0, 0);
        let footprint = Footprint::roll(building, AT, Side::South, &mut rng);
        let mut shell = raise(building, &footprint, &ground, None, &mut rng).ok()?;
        furnish(&mut shell, building, &clearance, &ground, &mut rng).ok()?;
        Some((shell, clearance))
    }

    /// Every check of a building over 200 seeds of each shipped building on the fixed plot: no
    /// kept building breaks one, and most are kept.
    #[test]
    fn every_shipped_building_passes_its_checks_over_many_seeds() {
        let plot = plot();
        let blueprints = crate::testkit::blueprints();
        let kinds: Vec<String> = crate::base::camp::settlement(&blueprints)
            .buildings
            .keys()
            .cloned()
            .collect();
        assert!(!kinds.is_empty());
        for kind in &kinds {
            let mut kept = 0;
            for seed in 0..200 {
                let Some((shell, clearance)) = built(&blueprints, kind, seed, &plot) else {
                    continue;
                };
                kept += 1;
                if let Err(fault) = building(&shell, &clearance, &plot.ground()) {
                    panic!(
                        "{kind}, seed {seed}: check {} failed: {}",
                        fault.check, fault.why
                    );
                }
                // Rock to the west is reused as wall, never shell floor.
                assert!(
                    shell
                        .standing()
                        .tiles
                        .iter()
                        .all(|&(at, tile)| { plot.plot.contains(at) || tile == ShellTile::Wall })
                );
            }
            assert!(kept * 10 >= 200 * 9, "{kind}: only {kept} of 200 built");
        }
    }

    #[test]
    fn the_alehouse_mostly_gets_an_oven() {
        let plot = plot();
        let blueprints = crate::testkit::blueprints();
        let ovens = (0..200)
            .filter_map(|seed| built(&blueprints, "alehouse", seed, &plot))
            .filter(|(shell, _)| shell.standing().pieces.iter().any(|(_, id)| id == "Oven"))
            .count();
        assert!(
            ovens * 2 > 200,
            "only {ovens} of 200 alehouses have an oven"
        );
    }

    /// Every shipped building with rooms, raised new over 200 seeds: its rooms are sound
    /// (`rooms::fault`) and each piece that names a room kind stands only in a room of it.
    #[test]
    fn a_room_kinds_pieces_stand_only_in_its_rooms() {
        let plot = plot();
        let blueprints = crate::testkit::blueprints();
        let catalogue = crate::base::camp::settlement(&blueprints);
        let mut divided = 0;
        for (kind, building) in catalogue
            .buildings
            .iter()
            .filter(|(_, b)| !b.rooms.is_empty())
        {
            for seed in 0..200 {
                let Some((shell, _)) = built(&blueprints, kind, seed, &plot) else {
                    continue;
                };
                let standing = shell.standing();
                divided += 1;
                assert_eq!(
                    super::super::rooms::fault(&standing, building),
                    None,
                    "{kind}, seed {seed}"
                );
                assert_eq!(standing.rooms.len(), building.rooms.len(), "{kind}");
                assert_rooms_hold_their_pieces(&standing, building);
            }
        }
        assert!(divided > 0);
    }

    /// Each piece of `building` that names a room kind stands only in that kind's rooms.
    pub(in crate::base::camp) fn assert_rooms_hold_their_pieces(
        standing: &Standing,
        building: &crate::base::camp::Building,
    ) {
        for piece in building.pieces.iter().filter(|p| p.inside) {
            let Some(room) = &piece.room else { continue };
            let ids: Vec<&String> = piece
                .stamp
                .iter()
                .flat_map(|row| row.chars())
                .filter_map(|glyph| building.legend.get(&glyph))
                .collect();
            // Only ids no other room's piece or the core uses tell their room.
            let shared = |id: &String| {
                building
                    .core
                    .iter()
                    .flat_map(|r| r.chars())
                    .any(|g| building.legend.get(&g) == Some(id))
                    || building.pieces.iter().any(|p| {
                        p.room.as_ref() != Some(room)
                            && p.stamp
                                .iter()
                                .flat_map(|r| r.chars())
                                .any(|g| building.legend.get(&g) == Some(id))
                    })
            };
            for (at, id) in &standing.pieces {
                if !ids.contains(&id) || shared(id) {
                    continue;
                }
                let inside = standing
                    .rooms
                    .iter()
                    .any(|(kind, cells)| kind == room && cells.contains(at));
                assert!(
                    inside,
                    "{}: the {id} at {at:?} is not in a {room}",
                    standing.kind
                );
            }
        }
    }

    #[test]
    fn a_yard_opens_behind_its_side_with_a_gate() {
        let plot = plot();
        let blueprints = crate::testkit::blueprints();
        let yarded = (0..200)
            .filter_map(|seed| built(&blueprints, "smithy", seed, &plot))
            .find(|(shell, _)| shell.gate.is_some());
        let (mut shell, _) = yarded.expect("some smithy keeps its yard");
        assert_eq!(yard_behind_open_side(&shell, &plot.ground()), Ok(()));
        shell.gate = None;
        assert_eq!(
            yard_behind_open_side(&shell, &plot.ground())
                .unwrap_err()
                .check,
            6
        );
    }

    #[test]
    fn each_building_check_finds_its_fault() {
        let plot = plot();
        let blueprints = crate::testkit::blueprints();
        let (shell, clearance) = (0..200)
            .find_map(|seed| built(&blueprints, "alehouse", seed, &plot))
            .expect("an alehouse is built");
        let piece = |id: &str| {
            Some(Item {
                piece: 99,
                id: id.into(),
            })
        };

        // Check 1: furniture over the door's inside shuts the floor off from the door.
        let mut shut = shell.clone();
        for at in n4(shut.door_in) {
            if shut.tile(at) == Some(ShellTile::Floor) {
                shut.set_item(at, piece("Barrel"));
            }
        }
        shut.set_item(shut.door_in, piece("Barrel"));
        assert_eq!(reached_inside(&shut).unwrap_err().check, 1);

        // Check 2: a hole in the floor is land shut inside the walls.
        let mut holed = shell.clone();
        let floor = holed
            .cells()
            .find(|&at| holed.free_floor(at) && at != holed.door_in)
            .expect("free floor");
        holed.set_tile(floor, None);
        assert_eq!(nothing_shut_in(&holed).unwrap_err().check, 2);
        assert_eq!(nothing_shut_in(&shell), Ok(()));

        // Check 4: a core with nothing left on it touches no wall.
        let mut bare = shell.clone();
        for at in bare.core.clone() {
            bare.set_item(at, None);
        }
        assert_eq!(core_on_wall(&bare).unwrap_err().check, 4);

        // Check 5: another piece beside the hearth.
        let mut crowded = shell.clone();
        let hearth = crowded
            .cells()
            .find(|&at| crowded.item(at).is_some_and(|i| i.id == "Hearth"))
            .expect("the core holds a hearth");
        let beside = n4(hearth)
            .into_iter()
            .find(|&at| crowded.item(at).is_none())
            .expect("room beside the hearth");
        crowded.set_item(beside, piece("Barrel"));
        assert_eq!(kept_clear(&crowded, &clearance).unwrap_err().check, 5);

        // An undo restores what was there.
        let was = crowded.set_item(beside, None);
        assert_eq!(was, piece("Barrel"));
        assert_eq!(kept_clear(&crowded, &clearance), Ok(()));
    }

    fn standing(tiles: Vec<((i32, i32), ShellTile)>) -> Standing {
        Standing {
            kind: "hut".into(),
            tiles,
            pieces: Vec::new(),
            door_out: (0, 0),
            stage: Stage::Thriving,
            rooms: Vec::new(),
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
            lot: Some(0),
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
