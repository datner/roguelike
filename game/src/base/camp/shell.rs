//! The shell (docs/specs/camp-generation.md, The shell): a building's walls, floor, door, open
//! side and yard, raised on a footprint the placer chose. Pure functions over a small local grid
//! with a site origin, flattened to `Standing` when the building is kept. Furnishing (`furnish`)
//! fills it; the checks (`check`) judge it.

use rand::RngExt;
use rand_pcg::Pcg64;

use super::CellSet;
use super::building::{Building, Door};
use super::layout::{ShellTile, Stage, Standing};
use crate::map::{Terrain, Tile};

/// A site cell.
pub type Cell = (i32, i32);

/// A side of a building, in site directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    North,
    East,
    South,
    West,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];

    /// One step outward through this side.
    pub fn step(self) -> Cell {
        match self {
            Side::North => (0, -1),
            Side::East => (1, 0),
            Side::South => (0, 1),
            Side::West => (-1, 0),
        }
    }

    /// One step along this side, in increasing site order.
    pub fn along(self) -> Cell {
        match self {
            Side::North | Side::South => (1, 0),
            Side::East | Side::West => (0, 1),
        }
    }

    pub fn back(self) -> Side {
        match self {
            Side::North => Side::South,
            Side::East => Side::West,
            Side::South => Side::North,
            Side::West => Side::East,
        }
    }

    /// The two sides at right angles to this one.
    pub fn turns(self) -> [Side; 2] {
        match self {
            Side::North | Side::South => [Side::East, Side::West],
            Side::East | Side::West => [Side::North, Side::South],
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Side::North => "north",
            Side::East => "east",
            Side::South => "south",
            Side::West => "west",
        }
    }
}

pub(super) fn add(a: Cell, b: Cell) -> Cell {
    (a.0 + b.0, a.1 + b.1)
}

pub(super) fn sub(a: Cell, b: Cell) -> Cell {
    (a.0 - b.0, a.1 - b.1)
}

/// The four orthogonal neighbours: interior reach is orthogonal, so nobody squeezes diagonally
/// between two pieces.
pub(super) fn n4(at: Cell) -> [Cell; 4] {
    Side::ALL.map(|side| add(at, side.step()))
}

pub(super) fn n8(at: Cell) -> impl Iterator<Item = Cell> {
    (-1..=1)
        .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
        .filter(|&d| d != (0, 0))
        .map(move |d| add(at, d))
}

pub(super) fn chebyshev(a: Cell, b: Cell) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

/// Fisher-Yates over the seeded stream, so candidate order is the operation's own.
pub(super) fn shuffle<T>(items: &mut [T], rng: &mut Pcg64) {
    for i in (1..items.len()).rev() {
        let j = rng.random_range(0..=i);
        items.swap(i, j);
    }
}

/// A count drawn from an inclusive range.
pub(super) fn roll(range: (u32, u32), rng: &mut Pcg64) -> u32 {
    if range.0 >= range.1 {
        range.0
    } else {
        rng.random_range(range.0..=range.1)
    }
}

pub(super) fn chance(pct: u8, rng: &mut Pcg64) -> bool {
    rng.random_range(0..100u8) < pct
}

/// An axis-aligned rectangle of site cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    /// The cells of one edge, in increasing site order.
    pub fn edge(self, side: Side) -> Vec<Cell> {
        let (x1, y1) = (self.x + self.w - 1, self.y + self.h - 1);
        match side {
            Side::North => (self.x..=x1).map(|x| (x, self.y)).collect(),
            Side::South => (self.x..=x1).map(|x| (x, y1)).collect(),
            Side::West => (self.y..=y1).map(|y| (self.x, y)).collect(),
            Side::East => (self.y..=y1).map(|y| (x1, y)).collect(),
        }
    }
}

/// A second rectangle out of the main one's back, overlapping two rows so the floors join (an L).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wing {
    /// Along the street.
    pub width: i32,
    /// From the main rectangle's back wall outward, the two overlapping rows included.
    pub depth: i32,
    /// At the right end, looking from the street.
    pub right: bool,
}

/// Where a shell stands: its main rectangle and every cell of it and its wing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Footprint {
    pub main: Rect,
    pub street: Side,
    /// Row-major, no repeats.
    pub cells: Vec<Cell>,
}

impl Footprint {
    /// A main rectangle `width` along the street and `depth` back from it, its top-left cell at
    /// `at`, with an optional wing out of its back.
    pub fn new(at: Cell, street: Side, width: i32, depth: i32, wing: Option<Wing>) -> Self {
        // Laid out with the street to the south, then turned to face `street`.
        let mut local: Vec<Cell> = (0..depth)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .collect();
        if let Some(wing) = wing {
            let x0 = if wing.right { width - wing.width } else { 0 };
            for y in (2 - wing.depth)..2 {
                for x in x0..x0 + wing.width {
                    local.push((x, y));
                }
            }
        }
        let turn = |(x, y): Cell| match street {
            Side::South => (x, y),
            Side::North => (x, -y),
            Side::East => (y, x),
            Side::West => (-y, x),
        };
        let main_cells: Vec<Cell> = (0..depth)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(turn)
            .collect();
        let min_x = main_cells.iter().map(|c| c.0).min().unwrap_or(0);
        let min_y = main_cells.iter().map(|c| c.1).min().unwrap_or(0);
        let shift = |c: Cell| (c.0 - min_x + at.0, c.1 - min_y + at.1);
        let (w, h) = match street {
            Side::North | Side::South => (width, depth),
            Side::East | Side::West => (depth, width),
        };
        let mut cells: Vec<Cell> = local.into_iter().map(turn).map(shift).collect();
        cells.sort_by_key(|&(x, y)| (y, x));
        cells.dedup();
        Self {
            main: Rect {
                x: at.0,
                y: at.1,
                w,
                h,
            },
            street,
            cells,
        }
    }

    /// Sizes from the building's ranges and a wing by its chance: the placer's enumeration
    /// (slice 5) picks sizes itself; this is the stand-in for a fixed plot.
    pub fn roll(building: &Building, at: Cell, street: Side, rng: &mut Pcg64) -> Self {
        let width = i32::try_from(roll(building.size.w, rng)).unwrap_or(4);
        let depth = i32::try_from(roll(building.size.h, rng)).unwrap_or(4);
        let wing = (chance(building.wing, rng) && width - 2 >= 4).then(|| Wing {
            width: rng.random_range(4..=width - 2),
            depth: rng.random_range(3..=depth.max(3)),
            right: rng.random_range(0..2u8) == 1,
        });
        Self::new(at, street, width, depth, wing)
    }
}

/// The land a shell is raised on: the site as it stands, and the cells this building may take.
#[derive(Debug, Clone, Copy)]
pub struct Ground<'a> {
    pub map: &'a Terrain,
    pub plot: &'a CellSet,
    pub road: &'a CellSet,
}

impl Ground<'_> {
    pub fn walkable(&self, at: Cell) -> bool {
        Tile::is_open(self.map.get(at.0, at.1))
    }

    /// Site rock, which a shell reuses as wall.
    pub fn rock(&self, at: Cell) -> bool {
        self.map.get(at.0, at.1) == Some(&Tile::Wall)
    }
}

/// What a doorstep with no way to the road counts as: further than any real walk.
const UNREACHED: i32 = 200;

/// Steps from the road to each cell (see `Shell::road_steps`).
struct RoadSteps {
    width: i32,
    steps: Vec<Option<i32>>,
}

impl RoadSteps {
    fn index(&self, (x, y): Cell) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.width)
            .then(|| usize::try_from(y * self.width + x).ok())
            .flatten()
    }

    fn get(&self, at: Cell) -> Option<i32> {
        self.steps.get(self.index(at)?).copied().flatten()
    }

    fn set(&mut self, at: Cell, steps: i32) {
        if let Some(i) = self.index(at)
            && let Some(slot) = self.steps.get_mut(i)
        {
            *slot = Some(steps);
        }
    }
}

/// A piece of furniture on a cell: its blueprint and which placed piece it belongs to (0 is the
/// core), so keep-clear spares a piece's own tiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub piece: usize,
    pub id: String,
}

/// How far round the footprint the local grid reaches: a yard (3 deep and a fence) and outside
/// pieces (2 off the wall) with a ring to spare for the checks' floods.
const MARGIN: i32 = 6;

/// How deep a yard runs out from its open side, inside its fence.
const YARD: i32 = 3;

/// A building being generated: shell tiles and furniture over a local grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell {
    pub kind: String,
    origin: Cell,
    width: i32,
    height: i32,
    tiles: Vec<Option<ShellTile>>,
    items: Vec<Option<Item>>,
    pub main: Rect,
    pub street: Side,
    pub door: Cell,
    /// The floor inside the door, which furniture never covers.
    pub door_in: Cell,
    pub door_out: Cell,
    pub open: Option<Side>,
    /// The yard's gap in its fence, and the ground outside it.
    pub gate: Option<(Cell, Cell)>,
    /// Every cell the core stamped, its kept-clear floor (`'.'`) included.
    pub core: Vec<Cell>,
    /// The core's kept-clear floor, which no piece covers.
    pub reserved: Vec<Cell>,
    /// Pieces placed, the core included: the next piece's number.
    pub pieces: usize,
    /// Every drop, for camplab and a debug view.
    pub notes: Vec<String>,
    /// Each room's kind and floor cells, the common room its door opens into first
    /// (`rooms::divide`); empty for one undivided floor.
    pub rooms: Vec<(String, Vec<Cell>)>,
    /// A symmetric common room's mirror axis: whether the street runs along x, and the
    /// coordinate along it. Furniture in that room goes down in reflected pairs about it.
    pub axis: Option<(bool, i32)>,
}

impl Shell {
    fn index(&self, at: Cell) -> Option<usize> {
        let (x, y) = sub(at, self.origin);
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        usize::try_from(y * self.width + x).ok()
    }

    pub fn tile(&self, at: Cell) -> Option<ShellTile> {
        self.index(at)
            .and_then(|i| self.tiles.get(i).copied().flatten())
    }

    pub fn item(&self, at: Cell) -> Option<&Item> {
        self.index(at)
            .and_then(|i| self.items.get(i))
            .and_then(Option::as_ref)
    }

    pub(super) fn set_tile(&mut self, at: Cell, tile: Option<ShellTile>) {
        if let Some(slot) = self.index(at).and_then(|i| self.tiles.get_mut(i)) {
            *slot = tile;
        }
    }

    /// Puts `item` on `at` and hands back what was there, so an undo restores it.
    pub(super) fn set_item(&mut self, at: Cell, item: Option<Item>) -> Option<Item> {
        match self.index(at).and_then(|i| self.items.get_mut(i)) {
            Some(slot) => std::mem::replace(slot, item),
            None => None,
        }
    }

    /// The local grid's top-left cell, width and height: `cells()` is row-major over it, so a
    /// flood can index a flat `Vec<bool>` instead of searching.
    pub fn bounds(&self) -> (Cell, i32, i32) {
        (self.origin, self.width, self.height)
    }

    /// Every cell of the local grid, row-major.
    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        let (ox, oy, w) = (self.origin.0, self.origin.1, self.width);
        (0..self.height).flat_map(move |y| (0..w).map(move |x| (ox + x, oy + y)))
    }

    /// Wall, floor, door or open side: the building itself, not its yard.
    pub fn is_building(&self, at: Cell) -> bool {
        matches!(
            self.tile(at),
            Some(ShellTile::Wall | ShellTile::Floor | ShellTile::Door | ShellTile::OpenSide)
        )
    }

    /// Walked inside: floor, the open side and the door, with nothing on it.
    pub fn passable(&self, at: Cell) -> bool {
        matches!(
            self.tile(at),
            Some(ShellTile::Floor | ShellTile::OpenSide | ShellTile::Door)
        ) && self.item(at).is_none()
    }

    /// Floor nothing stands on.
    pub fn free_floor(&self, at: Cell) -> bool {
        self.tile(at) == Some(ShellTile::Floor) && self.item(at).is_none()
    }

    /// As the layout keeps it.
    pub fn standing(&self) -> Standing {
        Standing {
            kind: self.kind.clone(),
            tiles: self
                .cells()
                .filter_map(|at| self.tile(at).map(|tile| (at, tile)))
                .collect(),
            pieces: self
                .cells()
                .filter_map(|at| self.item(at).map(|item| (at, item.id.clone())))
                .collect(),
            door_out: self.door_out,
            stage: Stage::Thriving,
            rooms: self.rooms.clone(),
        }
    }

    /// A standing building back on a local grid `reach` cells wider each way, to grow in place
    /// (`rooms::grow`). Its furniture counts as one piece (0), so keep-clear spares it among
    /// itself and judges only what is added.
    pub(super) fn regrown(standing: &Standing, reach: i32) -> Result<Shell, String> {
        let cells: Vec<Cell> = standing.tiles.iter().map(|&(at, _)| at).collect();
        let (Some(x0), Some(x1), Some(y0), Some(y1)) = (
            cells.iter().map(|c| c.0).min(),
            cells.iter().map(|c| c.0).max(),
            cells.iter().map(|c| c.1).min(),
            cells.iter().map(|c| c.1).max(),
        ) else {
            return Err(format!("no {} stands", standing.kind));
        };
        let door = n4(standing.door_out)
            .into_iter()
            .find(|&n| standing.tiles.contains(&(n, ShellTile::Door)))
            .ok_or_else(|| format!("the {} has no door by its step", standing.kind))?;
        let step = sub(standing.door_out, door);
        let street = Side::ALL
            .into_iter()
            .find(|side| side.step() == step)
            .unwrap_or(Side::South);
        let grown = reach + MARGIN;
        let origin = (x0 - grown, y0 - grown);
        let (width, height) = (x1 - x0 + 1 + 2 * grown, y1 - y0 + 1 + 2 * grown);
        let size = usize::try_from(width * height).unwrap_or(0);
        let mut shell = Shell {
            kind: standing.kind.clone(),
            origin,
            width,
            height,
            tiles: vec![None; size],
            items: vec![None; size],
            main: Rect {
                x: x0,
                y: y0,
                w: x1 - x0 + 1,
                h: y1 - y0 + 1,
            },
            street,
            door,
            door_in: sub(door, step),
            door_out: standing.door_out,
            open: None,
            gate: None,
            core: Vec::new(),
            reserved: Vec::new(),
            pieces: 1,
            notes: Vec::new(),
            rooms: standing.rooms.clone(),
            axis: None,
        };
        for &(at, tile) in &standing.tiles {
            shell.set_tile(at, Some(tile));
        }
        for (at, id) in &standing.pieces {
            shell.set_item(
                *at,
                Some(Item {
                    piece: 0,
                    id: id.clone(),
                }),
            );
        }
        Ok(shell)
    }

    /// The main rectangle's straight wall cells on `side` that could be left open: not its
    /// corners, floor inside, open ground outside. The longest unbroken run.
    fn open_run(&self, side: Side, ground: &Ground) -> Vec<Cell> {
        let edge = self.main.edge(side);
        let inner = edge.get(1..edge.len().saturating_sub(1)).unwrap_or(&[]);
        let mut best: Vec<Cell> = Vec::new();
        let mut run: Vec<Cell> = Vec::new();
        for &at in inner {
            let out = add(at, side.step());
            let fits = self.tile(at) == Some(ShellTile::Wall)
                && self.tile(sub(at, side.step())) == Some(ShellTile::Floor)
                && self.tile(out).is_none()
                && ground.walkable(out);
            if fits {
                run.push(at);
            } else {
                if run.len() > best.len() {
                    best = std::mem::take(&mut run);
                }
                run.clear();
            }
        }
        if run.len() > best.len() {
            best = run;
        }
        best
    }

    /// A fenced yard out of `run` on `side`: its yard, fence and gate cells, if the ground holds
    /// it.
    fn yard_on(&self, side: Side, run: &[Cell], ground: &Ground, rng: &mut Pcg64) -> Option<Yard> {
        let (first, last) = (*run.first()?, *run.last()?);
        let (step, along) = (side.step(), side.along());
        let out = |at: Cell, d: i32| (at.0 + step.0 * d, at.1 + step.1 * d);
        let before = sub(first, along);
        let after = add(last, along);
        let yard: Vec<Cell> = (1..=YARD)
            .flat_map(|d| run.iter().map(move |&at| out(at, d)))
            .collect();
        let mut fence: Vec<Cell> = (1..=YARD + 1)
            .flat_map(|d| [out(before, d), out(after, d)])
            .collect();
        fence.extend(run.iter().map(|&at| out(at, YARD + 1)));
        let free = |at: Cell| {
            self.tile(at).is_none()
                && self.index(at).is_some()
                && ground.plot.contains(at)
                && ground.walkable(at)
        };
        if !yard.iter().chain(&fence).all(|&at| free(at)) {
            return None;
        }
        // A gate on the far fence or its sides, never a corner, onto open ground.
        let mut gates: Vec<(Cell, Cell)> = run
            .iter()
            .map(|&at| (out(at, YARD + 1), out(at, YARD + 2)))
            .chain((1..=YARD).flat_map(|d| {
                [
                    (out(before, d), sub(out(before, d), along)),
                    (out(after, d), add(out(after, d), along)),
                ]
            }))
            .filter(|&(_, beyond)| {
                ground.walkable(beyond)
                    && self.tile(beyond).is_none()
                    && !yard.contains(&beyond)
                    && !fence.contains(&beyond)
            })
            .collect();
        shuffle(&mut gates, rng);
        let gate = *gates.first()?;
        Some((yard, fence, gate))
    }

    /// Steps from the road to each walkable cell outside this building, by 8-way walking that may
    /// not cut a corner, with the building's own cells in the way. `None` is no way.
    fn road_steps(&self, ground: &Ground) -> RoadSteps {
        let (width, height) = (ground.map.width, ground.map.height);
        let mut field = RoadSteps {
            width,
            steps: vec![None; usize::try_from(width * height).unwrap_or(0)],
        };
        let free = |at: Cell| ground.walkable(at) && !self.is_building(at);
        let mut open = std::collections::VecDeque::new();
        for at in ground.road.iter() {
            field.set(at, 0);
            open.push_back(at);
        }
        let mut steps = 0usize;
        while let Some(here) = open.pop_front() {
            steps += 1;
            if steps > crate::MAX_ITERATIONS {
                break;
            }
            let next = field.get(here).unwrap_or(0) + 1;
            for to in n8(here) {
                let diagonal = to.0 != here.0 && to.1 != here.1;
                if !free(to)
                    || field.get(to).is_some()
                    || diagonal && !(free((to.0, here.1)) && free((here.0, to.1)))
                {
                    continue;
                }
                field.set(to, next);
                open.push_back(to);
            }
        }
        field
    }

    /// The main rectangle's wall cells on `side` a door can take: floor inside, open ground out.
    fn door_cells(&self, side: Side, ground: &Ground) -> Vec<Cell> {
        self.main
            .edge(side)
            .into_iter()
            .filter(|&at| {
                let out = add(at, side.step());
                self.tile(at) == Some(ShellTile::Wall)
                    && self.tile(sub(at, side.step())) == Some(ShellTile::Floor)
                    && self.tile(out).is_none()
                    && ground.walkable(out)
            })
            .collect()
    }
}

/// A yard as `yard_on` lays it: its yard cells, its fence, and its gate with the ground beyond.
type Yard = (Vec<Cell>, Vec<Cell>, (Cell, Cell));

/// The sides a door may take, best first: the building's preference relative to the street,
/// then the rest.
fn door_sides(street: Side, door: Door, rng: &mut Pcg64) -> Vec<Side> {
    let mut first = match door {
        Door::Street => vec![street],
        Door::Back => vec![street.back()],
        Door::Side => street.turns().to_vec(),
    };
    shuffle(&mut first, rng);
    let mut rest: Vec<Side> = Side::ALL
        .into_iter()
        .filter(|side| !first.contains(side))
        .collect();
    shuffle(&mut rest, rng);
    first.extend(rest);
    first
}

/// Raises `building`'s shell on `footprint`: walls where a cell has a neighbour outside it, site
/// rock reused as wall, then the yard and its open side (chosen first), the door by preference,
/// and an open side for a building that keeps one without a yard. Furnishing is `furnish`'s.
pub fn raise(
    building: &Building,
    footprint: &Footprint,
    ground: &Ground,
    toward: Option<Cell>,
    rng: &mut Pcg64,
) -> Result<Shell, String> {
    let main = footprint.main;
    let min_x = footprint.cells.iter().map(|c| c.0).min().unwrap_or(main.x);
    let min_y = footprint.cells.iter().map(|c| c.1).min().unwrap_or(main.y);
    let max_x = footprint.cells.iter().map(|c| c.0).max().unwrap_or(main.x);
    let max_y = footprint.cells.iter().map(|c| c.1).max().unwrap_or(main.y);
    let origin = (min_x - MARGIN, min_y - MARGIN);
    let (width, height) = (
        max_x - min_x + 1 + 2 * MARGIN,
        max_y - min_y + 1 + 2 * MARGIN,
    );
    let cells = usize::try_from(width * height).unwrap_or(0);
    let mut shell = Shell {
        kind: building.id.clone(),
        origin,
        width,
        height,
        tiles: vec![None; cells],
        items: vec![None; cells],
        main,
        street: footprint.street,
        door: main_cell(main),
        door_in: main_cell(main),
        door_out: main_cell(main),
        open: None,
        gate: None,
        core: Vec::new(),
        reserved: Vec::new(),
        pieces: 0,
        notes: Vec::new(),
        rooms: Vec::new(),
        axis: None,
    };
    let inside = |at: Cell| {
        footprint
            .cells
            .binary_search_by_key(&(at.1, at.0), |&(x, y)| (y, x))
    };
    for &at in &footprint.cells {
        let wall = n8(at).any(|n| inside(n).is_err());
        let fits = ground.plot.contains(at) || wall && ground.rock(at);
        if !fits {
            return Err(format!("the shell does not fit at {at:?}"));
        }
        let tile = if wall {
            ShellTile::Wall
        } else {
            ShellTile::Floor
        };
        shell.set_tile(at, Some(tile));
    }
    let sides = door_sides(footprint.street, building.door, rng);
    let preferred = sides.first().copied().unwrap_or(footprint.street);
    if let Some(pct) = building.yard
        && chance(pct, rng)
    {
        lay_yard(&mut shell, preferred, ground, rng);
    }
    // Every side's cells are scored, not the first side with any: a door counts what a walk from
    // its doorstep to the road really is (round the building, round a lake), so a shop does not
    // face a shore it cannot cross. The preferred side wins ties and small differences.
    let field = shell.road_steps(ground);
    let (cx, cy) = (main.x + main.w / 2, main.y + main.h / 2);
    let mut best: Option<(i32, Side, Cell)> = None;
    for &side in sides.iter().filter(|&&side| Some(side) != shell.open) {
        let mut cells = shell.door_cells(side, ground);
        shuffle(&mut cells, rng);
        for at in cells {
            // No way to the road (or no road on this ground) is a bad door, not no door: check 3
            // judges the walk, and a plot without a road still takes a building.
            let steps = field.get(add(at, side.step())).unwrap_or(UNREACHED);
            // A house's door opens towards its shop's, the road counting for less; a shop's
            // towards the road alone.
            let mut score = match toward {
                Some(shop) => -chebyshev(add(at, side.step()), shop) * 8 - steps * 2,
                None => -steps * 8,
            };
            // The building's own preference stands unless the walk makes it absurd (a lake, a
            // wall of rock): a few steps' difference never turns a back door to the street. A
            // house, scored on its shop, bends further.
            if side == preferred {
                score += if toward.is_some() { 20 } else { 120 };
            }
            // Doors of one household do not face each other across a gap: a house's door a
            // step or two from its shop's, on the same line, is not an auspicious siting.
            if let Some(shop) = toward {
                let out = add(at, side.step());
                if chebyshev(out, shop) <= 3 && (out.0 == shop.0 || out.1 == shop.1) {
                    score -= 60;
                }
            }
            if building.rooms.len() > 1 {
                // Rooms at both ends leave the common room the middle: its door goes there, and
                // no walk to the road is worth a door opening into a side room's slab
                // (`rooms::divide` refuses it).
                score -= ((at.0 - cx).abs() + (at.1 - cy).abs()) * 30;
            }
            score += i32::try_from(roll((0, 3), rng)).unwrap_or(0);
            if best.is_none_or(|(top, _, _)| score > top) {
                best = Some((score, side, at));
            }
        }
    }
    let door_side = best.map(|(_, side, at)| (side, at));
    let Some((side, door)) = door_side else {
        return Err("no wall takes a door".into());
    };
    if side != preferred {
        shell
            .notes
            .push(format!("the door went to the {} side", side.word()));
    }
    shell.set_tile(door, Some(ShellTile::Door));
    shell.door = door;
    shell.door_in = sub(door, side.step());
    shell.door_out = add(door, side.step());
    if building.open_side && shell.open.is_none() {
        let mut open: Vec<Side> = Side::ALL.into_iter().filter(|&s| s != side).collect();
        shuffle(&mut open, rng);
        let found = open.into_iter().find_map(|s| {
            let run = shell.open_run(s, ground);
            (run.len() >= 2).then_some((s, run))
        });
        match found {
            Some((s, run)) => {
                for at in run {
                    shell.set_tile(at, Some(ShellTile::OpenSide));
                }
                shell.open = Some(s);
            }
            None => shell.notes.push("no side could be left open".into()),
        }
    }
    super::rooms::divide(&mut shell, building, ground, rng)?;
    Ok(shell)
}

fn main_cell(main: Rect) -> Cell {
    (main.x, main.y)
}

/// The yard's side is chosen before the door: any side but the door's preferred one, whose
/// straight wall can be left open and whose ground holds the yard. A yard that finds none is
/// dropped with a note, never forced.
fn lay_yard(shell: &mut Shell, door: Side, ground: &Ground, rng: &mut Pcg64) {
    let mut sides: Vec<Side> = Side::ALL.into_iter().filter(|&s| s != door).collect();
    shuffle(&mut sides, rng);
    // Nobody keeps a yard where everyone wants a building: the street's side is the last resort.
    sides.sort_by_key(|&s| s == shell.street);
    let mut opened = false;
    for side in sides {
        let run = shell.open_run(side, ground);
        if run.len() < 2 {
            continue;
        }
        opened = true;
        if let Some((yard, fence, gate)) = shell.yard_on(side, &run, ground, rng) {
            for at in run {
                shell.set_tile(at, Some(ShellTile::OpenSide));
            }
            for at in yard {
                shell.set_tile(at, Some(ShellTile::Yard));
            }
            for at in fence {
                shell.set_tile(at, Some(ShellTile::Fence));
            }
            shell.set_tile(gate.0, Some(ShellTile::Yard));
            shell.gate = Some(gate);
            shell.open = Some(side);
            return;
        }
    }
    shell.notes.push(if opened {
        "no room for the yard".into()
    } else {
        "the yard's side could not be left open".into()
    });
}
