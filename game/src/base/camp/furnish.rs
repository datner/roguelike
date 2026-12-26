//! Furnishing (docs/specs/camp-generation.md, Furnishing): the core against a real wall, then
//! wall pieces, free pieces and outside pieces, each tried at every candidate cell and turn in a
//! seeded order until one fits. A piece that fits nowhere is dropped with a note, never forced;
//! only a core that fits nowhere rejects the building.
//!
//! Reach is kept without re-flooding per try: the floor is a graph whose articulation points are
//! computed once per placed piece, and a stamp may not cover one. A stamp of several tiles may
//! still part the floor between two of them, so a candidate that passes the cheap rule is
//! confirmed by one flood before it is kept.

use std::collections::BTreeMap;

use rand_pcg::Pcg64;

use super::building::{Building, Feature, Piece};
use super::layout::ShellTile;
use super::shell::{Cell, Ground, Item, Shell, add, chebyshev, n4, n8, roll, shuffle};
use crate::base::blueprints::{Blueprints, ComponentDef};
use crate::map::Tile;

/// How far an outside piece stands from its building.
const OUTSIDE: i32 = 2;

/// How far from its door the front of a building reaches: with the yard, the only ground an
/// outside piece may stand on, so crates and barrels sit where the household works and never
/// scatter to wherever they fit.
const FRONT: i32 = 4;

/// How close an outside piece stands to the feature it is `near`.
const NEAR: i32 = 3;

/// Each blueprint's keep-clear distance, by id; furniture without `KeepsClear` keeps none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clearance(BTreeMap<String, u8>, Vec<String>);

impl Clearance {
    /// The distances of every blueprint `building`'s legend names.
    pub fn of(building: &Building, blueprints: &Blueprints) -> Self {
        let distances = building
            .legend
            .values()
            .map(|id| {
                let keeps = blueprints
                    .get(id)
                    .and_then(|b| {
                        b.components.iter().find_map(|c| match c {
                            ComponentDef::KeepsClear(k) => Some(k.0),
                            _ => None,
                        })
                    })
                    .unwrap_or(0);
                (id.clone(), keeps)
            })
            .collect();
        // Furniture with the `Shy` part: no door opens beside it.
        let shy = building
            .legend
            .values()
            .filter(|id| {
                blueprints
                    .get(id)
                    .is_some_and(|b| b.components.iter().any(|c| matches!(c, ComponentDef::Shy)))
            })
            .cloned()
            .collect();
        Self(distances, shy)
    }

    /// Whether `id` is furniture no door opens beside.
    pub fn shy(&self, id: &str) -> bool {
        self.1.iter().any(|shy| shy == id)
    }

    pub fn get(&self, id: &str) -> i32 {
        i32::from(self.0.get(id).copied().unwrap_or(0))
    }

    fn widest(&self) -> i32 {
        self.0.values().copied().max().map_or(0, i32::from)
    }
}

/// A stamp's tiles relative to its anchor, turned `turn` quarter turns: `(offset, glyph)`, where
/// a glyph of `'.'` is floor the stamp keeps clear. Spaces are anything and drop out.
fn turned(rows: &[String], turn: u8) -> Vec<(Cell, char)> {
    let mut tiles: Vec<(Cell, char)> = rows
        .iter()
        .enumerate()
        .flat_map(|(y, row)| {
            row.chars()
                .enumerate()
                .filter(|&(_, glyph)| glyph != ' ')
                .map(move |(x, glyph)| {
                    let at = (i32::try_from(x).unwrap_or(0), i32::try_from(y).unwrap_or(0));
                    (at, glyph)
                })
        })
        .collect();
    for _ in 0..turn {
        for (at, _) in &mut tiles {
            *at = (-at.1, at.0);
        }
    }
    let min_x = tiles.iter().map(|t| t.0.0).min().unwrap_or(0);
    let min_y = tiles.iter().map(|t| t.0.1).min().unwrap_or(0);
    for (at, _) in &mut tiles {
        *at = (at.0 - min_x, at.1 - min_y);
    }
    tiles
}

/// The floor graph from the door: which cells it reaches and which of them are articulation
/// points (Tarjan, iterative), so a single tile can be judged without a flood.
struct Reach {
    reached: Vec<Cell>,
    cut: Vec<Cell>,
}

impl Reach {
    fn of(shell: &Shell) -> Self {
        let node = |at: Cell| shell.is_building(at) && shell.passable(at);
        let root = shell.door;
        let mut disc: BTreeMap<Cell, u32> = BTreeMap::new();
        let mut low: BTreeMap<Cell, u32> = BTreeMap::new();
        let mut parent: BTreeMap<Cell, Cell> = BTreeMap::new();
        let mut cut: Vec<Cell> = Vec::new();
        let mut root_children = 0;
        let mut timer = 1;
        let mut stack: Vec<(Cell, usize)> = Vec::new();
        if node(root) {
            disc.insert(root, 0);
            low.insert(root, 0);
            stack.push((root, 0));
        }
        let mut steps = 0usize;
        while let Some(top) = stack.last_mut() {
            steps += 1;
            if steps > crate::MAX_ITERATIONS {
                break;
            }
            let (here, next) = *top;
            if next < 4 {
                top.1 += 1;
                let there = n4(here)[next];
                if !node(there) {
                    continue;
                }
                match disc.get(&there).copied() {
                    None => {
                        disc.insert(there, timer);
                        low.insert(there, timer);
                        timer += 1;
                        parent.insert(there, here);
                        if here == root {
                            root_children += 1;
                        }
                        stack.push((there, 0));
                    }
                    Some(seen) if parent.get(&here) != Some(&there) => {
                        if let Some(l) = low.get_mut(&here) {
                            *l = (*l).min(seen);
                        }
                    }
                    Some(_) => {}
                }
            } else {
                stack.pop();
                if let Some(&up) = parent.get(&here) {
                    let mine = low.get(&here).copied().unwrap_or(0);
                    if let Some(l) = low.get_mut(&up) {
                        *l = (*l).min(mine);
                    }
                    let found = disc.get(&up).copied().unwrap_or(0);
                    if up != root && mine >= found && !cut.contains(&up) {
                        cut.push(up);
                    }
                }
            }
        }
        if root_children > 1 {
            cut.push(root);
        }
        Self {
            reached: disc.into_keys().collect(),
            cut,
        }
    }

    /// `reached` comes out of a `BTreeMap`, sorted by `Cell`'s own order.
    fn reaches(&self, at: Cell) -> bool {
        self.reached.binary_search(&at).is_ok()
    }
}

/// Every free floor reached from the door and every inside furniture tile touching a reached
/// floor: check 1, shared with `check::reached_inside`.
pub(super) fn reach_holds(shell: &Shell) -> Result<(), String> {
    let reach = Reach::of(shell);
    for at in shell.cells() {
        let tile = shell.tile(at);
        let floor = matches!(tile, Some(ShellTile::Floor | ShellTile::OpenSide));
        if floor && shell.item(at).is_none() && !reach.reaches(at) {
            return Err(format!("the floor at {at:?} is not reached from the door"));
        }
        if tile == Some(ShellTile::Floor)
            && shell.item(at).is_some()
            && !n4(at).iter().any(|&n| reach.reaches(n))
        {
            return Err(format!("the furniture at {at:?} touches no reached floor"));
        }
    }
    Ok(())
}

/// Whether furniture of piece `piece` with blueprint `id` may stand on `at` under keep-clear:
/// no other piece's furniture within the wider of the two distances.
fn clear_of(shell: &Shell, clearance: &Clearance, at: Cell, piece: usize, id: &str) -> bool {
    let reach = clearance.widest().max(clearance.get(id));
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let other = add(at, (dx, dy));
            if other == at {
                continue;
            }
            if let Some(item) = shell.item(other)
                && item.piece != piece
                && chebyshev(at, other) <= clearance.get(id).max(clearance.get(&item.id))
            {
                return false;
            }
        }
    }
    true
}

/// A wall cell, not the open side or a door: what a core or a wall piece stands against.
fn real_wall(shell: &Shell, at: Cell) -> bool {
    shell.tile(at) == Some(ShellTile::Wall)
}

/// Whether one inside tile may take furniture under the reach rule: free reached floor, not an
/// articulation point, the door's inside or the core's kept floor, and no neighbouring furniture
/// left without another reached floor.
fn inside_ok(shell: &Shell, reach: &Reach, at: Cell, taken: &[Cell]) -> bool {
    if !shell.free_floor(at)
        || at == shell.door_in
        || shell.reserved.contains(&at)
        || !reach.reaches(at)
        || reach.cut.contains(&at)
    {
        return false;
    }
    n4(at).iter().all(|&n| {
        shell.item(n).is_none()
            || shell.tile(n) != Some(ShellTile::Floor)
            || n4(n)
                .iter()
                .any(|&m| m != at && !taken.contains(&m) && reach.reaches(m))
    })
}

/// Whether `at` lies on a row or column with a door of the shell, beyond its step: a bed the
/// door looks straight down at is the second-worst siting.
fn in_line(shell: &Shell, at: Cell) -> bool {
    let door = shell.door_in;
    at != door && (at.0 == door.0 || at.1 == door.1)
}

/// Whether two walls meet at `at`: a corner, where a bed is tucked.
fn in_corner(shell: &Shell, at: Cell) -> bool {
    let wall = |d: Cell| real_wall(shell, add(at, d));
    (wall((0, -1)) || wall((0, 1))) && (wall((-1, 0)) || wall((1, 0)))
}

/// Whether a door stands on `at` or any cell touching it: where a bedroom's bed is laid last,
/// as a door opening onto the sleeper is the worst siting (the `Shy` part).
fn by_door(shell: &Shell, at: Cell) -> bool {
    std::iter::once(at)
        .chain(n8(at))
        .any(|near| shell.tile(near) == Some(ShellTile::Door))
}

/// Whether one outside tile may take furniture: open ground on the plot, off the building, near
/// it, and clear of its door and its yard's gate.
fn outside_ok(shell: &Shell, ground: &Ground, at: Cell) -> bool {
    let free = matches!(shell.tile(at), None | Some(ShellTile::Yard))
        && shell.item(at).is_none()
        && ground.plot.contains(at)
        && ground.walkable(at);
    let gate = shell
        .gate
        .is_some_and(|(g, beyond)| at == g || at == beyond);
    let door = at == shell.door_out || n4(shell.door_out).contains(&at);
    let close = (-OUTSIDE..=OUTSIDE)
        .flat_map(|dy| (-OUTSIDE..=OUTSIDE).map(move |dx| (dx, dy)))
        .any(|d| shell.is_building(add(at, d)));
    // Its zone: the yard, or the front of the building at its door.
    let zone = shell.tile(at) == Some(ShellTile::Yard) || chebyshev(at, shell.door_out) <= FRONT;
    free && !gate && !door && close && zone
}

fn near(ground: &Ground, at: Cell, feature: Feature) -> bool {
    (-NEAR..=NEAR)
        .flat_map(|dy| (-NEAR..=NEAR).map(move |dx| (dx, dy)))
        .map(|d| add(at, d))
        .any(|c| match feature {
            Feature::Water => ground.map.get(c.0, c.1) == Some(&Tile::DeepWater),
            Feature::Road => ground.road.contains(c),
            Feature::Entrance => ground.map.get(c.0, c.1) == Some(&Tile::StairsDown),
            Feature::Rock => ground.rock(c),
        })
}

/// `at` reflected about a symmetric room's axis (`Shell::axis`).
fn reflect((x, y): Cell, (along_x, mid): (bool, i32)) -> Cell {
    if along_x {
        (2 * mid - x, y)
    } else {
        (x, 2 * mid - y)
    }
}

/// Whether a stamp at `anchor` reads the same reflected about `axis`: what a core must do to
/// stand in a symmetric room.
fn on_axis(tiles: &[(Cell, char)], anchor: Cell, axis: (bool, i32)) -> bool {
    tiles.iter().all(|&(d, glyph)| {
        let r = reflect(add(anchor, d), axis);
        tiles
            .iter()
            .any(|&(e, other)| add(anchor, e) == r && other == glyph)
    })
}

/// What a placement changed, to restore on undo.
struct Placed(Vec<(Cell, Option<Item>)>);

fn undo(shell: &mut Shell, placed: Placed) {
    for (at, was) in placed.0.into_iter().rev() {
        shell.set_item(at, was);
    }
}

/// What one try places and how it is judged.
struct Try<'a> {
    building: &'a Building,
    clearance: &'a Clearance,
    ground: &'a Ground<'a>,
    inside: bool,
    /// Some tile must touch a real wall.
    wall: bool,
    /// No tile may touch a real wall, even at a corner.
    away: bool,
    /// Keep-clear is waived among this piece's own tiles only, and for the core not at all
    /// against nothing (the core goes first).
    piece: usize,
    /// The floor of the room an inside piece stands in; `None` is anywhere inside.
    room: Option<&'a [Cell]>,
}

impl Try<'_> {
    fn id(&self, glyph: char) -> Option<&String> {
        self.building.legend.get(&glyph)
    }

    /// Stamps `tiles` at `anchor` if every rule holds; the change is handed back for an undo.
    fn stamp(
        &self,
        shell: &mut Shell,
        reach: &Reach,
        anchor: Cell,
        tiles: &[(Cell, char)],
    ) -> Option<Placed> {
        let cells: Vec<Cell> = tiles.iter().map(|&(d, _)| add(anchor, d)).collect();
        let furniture: Vec<Cell> = tiles
            .iter()
            .filter(|&&(_, glyph)| glyph != '.')
            .map(|&(d, _)| add(anchor, d))
            .collect();
        for (&(_, glyph), &at) in tiles.iter().zip(&cells) {
            if self.inside
                && self.room.is_some_and(|room| {
                    room.binary_search_by_key(&(at.1, at.0), |&(x, y)| (y, x))
                        .is_err()
                })
            {
                return None;
            }
            let fits = if glyph == '.' {
                shell.free_floor(at) && reach.reaches(at)
            } else {
                let id = self.id(glyph)?;
                let spot = if self.inside {
                    inside_ok(shell, reach, at, &furniture)
                } else {
                    outside_ok(shell, self.ground, at)
                };
                spot && clear_of(shell, self.clearance, at, self.piece, id)
            };
            if !fits {
                return None;
            }
        }
        if self.away
            && furniture
                .iter()
                .any(|&at| n8(at).any(|n| real_wall(shell, n)))
        {
            return None;
        }
        if self.wall
            && !furniture
                .iter()
                .any(|&at| n4(at).iter().any(|&n| real_wall(shell, n)))
        {
            return None;
        }
        let mut placed = Placed(Vec::new());
        for &(d, glyph) in tiles {
            if glyph == '.' {
                continue;
            }
            let id = self.id(glyph)?.clone();
            let at = add(anchor, d);
            let was = shell.set_item(
                at,
                Some(Item {
                    piece: self.piece,
                    id,
                }),
            );
            placed.0.push((at, was));
        }
        // Outside, a piece in an L's notch can wall land in against the building (check 2).
        let shuts_in = !self.inside && super::check::nothing_shut_in(shell).is_err();
        if shuts_in || self.inside && furniture.len() > 1 && reach_holds(shell).is_err() {
            undo(shell, placed);
            return None;
        }
        Some(placed)
    }

    /// Every candidate anchor × turn in a seeded order, the first that fits.
    fn first_fit(
        &self,
        shell: &mut Shell,
        rows: &[String],
        rng: &mut Pcg64,
    ) -> Option<(Placed, Vec<Cell>)> {
        let reach = Reach::of(shell);
        let anchors: Vec<Cell> = shell
            .cells()
            .filter(|&at| {
                if self.inside {
                    shell.tile(at) == Some(ShellTile::Floor)
                } else {
                    outside_ok(shell, self.ground, at)
                }
            })
            .collect();
        let mut candidates: Vec<(Cell, u8)> = anchors
            .iter()
            .flat_map(|&at| (0..4u8).map(move |turn| (at, turn)))
            .collect();
        shuffle(&mut candidates, rng);
        candidates.into_iter().find_map(|(anchor, turn)| {
            let tiles = turned(rows, turn);
            let placed = self.stamp(shell, &reach, anchor, &tiles)?;
            let cells = tiles
                .iter()
                .filter(|&&(_, glyph)| glyph != '.')
                .map(|&(d, _)| add(anchor, d))
                .collect();
            Some((placed, cells))
        })
    }
}

/// Stamps the core against a real wall. Its kept floor (`'.'`) is reserved from every piece
/// after it.
fn core(
    shell: &mut Shell,
    building: &Building,
    clearance: &Clearance,
    ground: &Ground,
    rng: &mut Pcg64,
) -> Result<(), String> {
    // The core stands in a room of a kind that holds it, in a seeded order, the first it fits in;
    // with no kind flagged, in the common room.
    let rooms = shell.rooms.clone();
    let holders: Vec<&str> = building
        .rooms
        .iter()
        .filter(|r| r.holds_core)
        .map(|r| r.kind.as_str())
        .collect();
    let mut homes: Vec<Option<&[Cell]>> = rooms
        .iter()
        .enumerate()
        .filter(|(i, (kind, _))| {
            if holders.is_empty() {
                *i == 0
            } else {
                holders.contains(&kind.as_str())
            }
        })
        .map(|(_, (_, cells))| Some(cells.as_slice()))
        .collect();
    if homes.is_empty() {
        // A building without rooms is one floor: the core stands anywhere on it.
        homes.push(None);
    }
    shuffle(&mut homes, rng);
    let reach = Reach::of(shell);
    let first = shell.rooms.first().map(|(_, cells)| cells.clone());
    for home in homes {
        // In a symmetric room the core can only stand on its axis, as its own reflection.
        let axis = shell
            .axis
            .filter(|_| home.is_some() && first.as_deref() == home);
        let attempt = Try {
            building,
            clearance,
            ground,
            inside: true,
            wall: true,
            away: false,
            piece: 0,
            room: home,
        };
        let floor: Vec<Cell> = match home {
            Some(cells) => cells.to_vec(),
            None => shell.cells().collect(),
        };
        let mut candidates: Vec<(Cell, u8)> = floor
            .into_iter()
            .filter(|&at| shell.tile(at) == Some(ShellTile::Floor))
            .flat_map(|at| (0..4u8).map(move |turn| (at, turn)))
            .collect();
        shuffle(&mut candidates, rng);
        // A bed lies off the door when the room lets it, and anywhere it fits when it does not
        // (stable, so the seeded order holds within each tier).
        candidates.sort_by_key(|&(anchor, turn)| {
            let shy = |test: &dyn Fn(Cell) -> bool| {
                turned(&building.core, turn).iter().any(|&(d, glyph)| {
                    building
                        .legend
                        .get(&glyph)
                        .is_some_and(|id| clearance.shy(id))
                        && test(add(anchor, d))
                })
            };
            (
                shy(&|at| by_door(shell, at)),
                !shy(&|at| in_corner(shell, at)),
                shy(&|at| in_line(shell, at)),
            )
        });
        for (anchor, turn) in candidates {
            let tiles = turned(&building.core, turn);
            if axis.is_some_and(|axis| !on_axis(&tiles, anchor, axis)) {
                continue;
            }
            if attempt.stamp(shell, &reach, anchor, &tiles).is_some() {
                shell.core = tiles.iter().map(|&(d, _)| add(anchor, d)).collect();
                shell.reserved = tiles
                    .iter()
                    .filter(|&&(_, glyph)| glyph == '.')
                    .map(|&(d, _)| add(anchor, d))
                    .collect();
                shell.pieces = 1;
                return Ok(());
            }
        }
    }
    Err("the core fits against no wall".into())
}

/// One piece, its stamp and then its `around` glyphs one at a time; fewer than a glyph's minimum
/// undoes the whole piece.
fn piece(
    shell: &mut Shell,
    building: &Building,
    piece: &Piece,
    clearance: &Clearance,
    ground: &Ground,
    rng: &mut Pcg64,
) -> bool {
    // Each room of its kind in a seeded order, the first it fits in.
    let mut rooms: Vec<Option<Vec<Cell>>> = match &piece.room {
        Some(kind) if piece.inside => shell
            .rooms
            .iter()
            .filter(|(k, _)| k == kind)
            .map(|(_, cells)| Some(cells.clone()))
            .collect(),
        _ => vec![None],
    };
    shuffle(&mut rooms, rng);
    let common = shell.rooms.first().map(|(_, cells)| cells.clone());
    for room in &rooms {
        let attempt = Try {
            building,
            clearance,
            ground,
            inside: piece.inside,
            wall: piece.wall,
            away: piece.away,
            piece: shell.pieces,
            room: room.as_deref(),
        };
        // In a symmetric room every placement is a reflected pair (one on the axis stands
        // alone), so a count there counts placements, not tiles.
        let mirror = shell
            .axis
            .filter(|_| room.is_some() && room.as_deref() == common.as_deref());
        if let Some(first) = attempt.first_fit(shell, &piece.stamp, rng) {
            return placed_piece(shell, &attempt, piece, first, mirror, rng);
        }
    }
    false
}

/// The reflection of a placed stamp about `axis`, stamped under the same rules: the tiles whose
/// reflection is not already part of the stamp. `None` when it does not fit.
fn mirrored(
    shell: &mut Shell,
    attempt: &Try,
    stamp: &[Cell],
    axis: (bool, i32),
) -> Option<(Placed, Vec<Cell>)> {
    let tiles: Vec<(Cell, char)> = stamp
        .iter()
        .filter_map(|&at| {
            let there = reflect(at, axis);
            if stamp.contains(&there) {
                return None;
            }
            let id = &shell.item(at)?.id;
            let glyph = attempt
                .building
                .legend
                .iter()
                .find(|(_, name)| *name == id)?
                .0;
            Some((there, *glyph))
        })
        .collect();
    if tiles.is_empty() {
        return Some((Placed(Vec::new()), Vec::new()));
    }
    let reach = Reach::of(shell);
    let placed = attempt.stamp(shell, &reach, (0, 0), &tiles)?;
    Some((placed, tiles.iter().map(|&(at, _)| at).collect()))
}

/// A piece's stamp placed: moved near its feature if it wants one, then its `around` glyphs.
fn placed_piece(
    shell: &mut Shell,
    attempt: &Try,
    piece: &Piece,
    (mut placed, stamp): (Placed, Vec<Cell>),
    mirror: Option<(bool, i32)>,
    rng: &mut Pcg64,
) -> bool {
    let ground = attempt.ground;
    let mut stamp = stamp;
    if let Some(axis) = mirror {
        let Some((twin, cells)) = mirrored(shell, attempt, &stamp, axis) else {
            undo(shell, placed);
            return false;
        };
        placed.0.extend(twin.0);
        stamp.extend(cells);
    }
    if let Some(feature) = piece.near
        && !stamp.iter().any(|&at| near(ground, at, feature))
    {
        // Only spots near the feature count: try again over them alone.
        undo(shell, placed);
        let Some(found) = near_fit(shell, attempt, piece, feature, rng) else {
            return false;
        };
        placed = found.0;
        return gather(shell, attempt, piece, found.1, placed, rng);
    }
    gather(shell, attempt, piece, stamp, placed, rng)
}

/// The first fit among anchors near `feature`.
fn near_fit(
    shell: &mut Shell,
    attempt: &Try,
    piece: &Piece,
    feature: Feature,
    rng: &mut Pcg64,
) -> Option<(Placed, Vec<Cell>)> {
    let reach = Reach::of(shell);
    let mut candidates: Vec<(Cell, u8)> = shell
        .cells()
        .filter(|&at| outside_ok(shell, attempt.ground, at) && near(attempt.ground, at, feature))
        .flat_map(|at| (0..4u8).map(move |turn| (at, turn)))
        .collect();
    shuffle(&mut candidates, rng);
    candidates.into_iter().find_map(|(anchor, turn)| {
        let tiles = turned(&piece.stamp, turn);
        let placed = attempt.stamp(shell, &reach, anchor, &tiles)?;
        let cells = tiles.iter().map(|&(d, _)| add(anchor, d)).collect();
        Some((placed, cells))
    })
}

fn gather(
    shell: &mut Shell,
    attempt: &Try,
    piece: &Piece,
    stamp: Vec<Cell>,
    mut placed: Placed,
    rng: &mut Pcg64,
) -> bool {
    for around in &piece.around {
        let want = roll(around.count, rng);
        let mut got = 0;
        while got < want {
            let reach = Reach::of(shell);
            let mut spots: Vec<Cell> = stamp
                .iter()
                .flat_map(|&at| n8(at))
                .filter(|at| !stamp.contains(at))
                .collect();
            spots.sort_by_key(|&(x, y)| (y, x));
            spots.dedup();
            shuffle(&mut spots, rng);
            let tiles = [((0, 0), around.glyph)];
            let Some(one) = spots
                .into_iter()
                .find_map(|at| attempt.stamp(shell, &reach, at, &tiles))
            else {
                break;
            };
            placed.0.extend(one.0);
            got += 1;
        }
        if got < around.count.0 {
            undo(shell, placed);
            return false;
        }
    }
    shell.pieces += 1;
    true
}

/// Furnishes a raised shell in the spec's order: the core, wall pieces, free pieces, outside
/// pieces. Only a core that fits nowhere is an error; a dropped piece is a note.
pub fn furnish(
    shell: &mut Shell,
    building: &Building,
    clearance: &Clearance,
    ground: &Ground,
    rng: &mut Pcg64,
) -> Result<(), String> {
    core(shell, building, clearance, ground, rng)?;
    let pieces: Vec<&Piece> = building.pieces.iter().collect();
    lay_pieces(shell, building, clearance, ground, pieces, rng);
    Ok(())
}

/// Furnishes the rooms of `kinds` a building grew in place (`rooms::grow`): only the inside
/// pieces that name one of them, in the spec's order. What stood keeps its furniture.
pub(super) fn furnish_rooms(
    shell: &mut Shell,
    building: &Building,
    clearance: &Clearance,
    ground: &Ground,
    kinds: &[&str],
    rng: &mut Pcg64,
) {
    let pieces: Vec<&Piece> = building
        .pieces
        .iter()
        .filter(|p| p.inside && p.room.as_deref().is_some_and(|k| kinds.contains(&k)))
        .collect();
    lay_pieces(shell, building, clearance, ground, pieces, rng);
}

/// Wall pieces, free pieces, outside pieces, each rolled for its count; a piece that fits
/// nowhere is dropped with a note.
fn lay_pieces(
    shell: &mut Shell,
    building: &Building,
    clearance: &Clearance,
    ground: &Ground,
    mut pieces: Vec<&Piece>,
    rng: &mut Pcg64,
) {
    let order = |p: &Piece| match (p.inside, p.wall) {
        (true, true) => 0,
        (true, false) => 1,
        (false, _) => 2,
    };
    pieces.sort_by_key(|p| order(p));
    for p in pieces {
        let count = roll(p.count, rng);
        for _ in 0..count {
            if !piece(shell, building, p, clearance, ground, rng) {
                let what: String = p.stamp.concat();
                shell.notes.push(format!("no room for a {what:?}"));
                break;
            }
        }
    }
}
