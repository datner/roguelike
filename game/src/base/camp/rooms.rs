//! Rooms (docs/specs/camp-generation.md, Rooms and growing in place): a new building's floor
//! divided into its rooms, and a standing building grown in place into the next.
//!
//! A new building is divided by guillotine splits across its street axis: each room but the
//! first takes a slab off one end of the floor, walled off with one doorway into what is left,
//! so the first (the common room) keeps the middle and the front door. Growing keeps every
//! standing wall: each new room is seeded on open ground just outside a wall of the common room
//! or a hall and grows as a rectangle, along that wall first (so it takes the ground's whole
//! depth) and then away from it, until it has its area; one cell of the wall it grew from becomes
//! its doorway (Lopes et al., constrained growth with existing walls fixed).

use rand_pcg::Pcg64;

use super::building::{Building, Room};
use super::furnish::{Clearance, furnish_rooms};
use super::layout::{ShellTile, Standing};
use super::shell::{Cell, Ground, Shell, Side, add, n4, n8, roll, shuffle, sub};

/// The kinds of `building`'s rooms that are hubs: rooms are reached through them, besides the
/// common room. What a room is for is said by its flags, never by its name.
fn hubs(building: &Building) -> Vec<&str> {
    building
        .rooms
        .iter()
        .filter(|r| r.hub)
        .map(|r| r.kind.as_str())
        .collect()
}

/// How far beyond its standing walls a building may grow.
const REACH: i32 = 16;

/// The building's rooms with their counts rolled, the first (the common room) always once.
fn rolled<'a>(building: &'a Building, rng: &mut Pcg64) -> Vec<&'a Room> {
    let mut out = Vec::new();
    for (i, room) in building.rooms.iter().enumerate() {
        let count = if i == 0 { 1 } else { roll(room.count, rng) };
        for _ in 0..count {
            out.push(room);
        }
    }
    out
}

fn sorted(mut cells: Vec<Cell>) -> Vec<Cell> {
    cells.sort_by_key(|&(x, y)| (y, x));
    cells
}

/// Divides a raised shell's floor into `building`'s rooms. A building with none keeps one floor;
/// a building with one room makes its whole floor that room. An error is a shell that cannot
/// hold its rooms, and the placer tries its next candidate.
///
/// A symmetric common room (`Room::symmetric`) is sized first and its door moved after: the side
/// rooms' slabs are counted before any is cut, a hall of even width takes one more cell off the
/// first side room (or is refused when there is none), and the front door then stands on the
/// hall's middle cell, which is the mirror axis (`Shell::axis`) its furniture is laid about.
pub(super) fn divide(
    shell: &mut Shell,
    building: &Building,
    ground: &Ground,
    rng: &mut Pcg64,
) -> Result<(), String> {
    let rooms = rolled(building, rng);
    let Some((&common, others)) = rooms.split_first() else {
        return Ok(());
    };
    let floor: Vec<Cell> = shell
        .cells()
        .filter(|&at| shell.tile(at) == Some(ShellTile::Floor))
        .collect();
    let main = shell.main;
    // Along the street, the interior runs `lo..=hi`; across it, `depth` cells.
    let along_x = matches!(shell.street, Side::North | Side::South);
    let (mut lo, mut hi, depth) = if along_x {
        (main.x + 1, main.x + main.w - 2, main.h - 2)
    } else {
        (main.y + 1, main.y + main.h - 2, main.w - 2)
    };
    let cross0 = if along_x { main.y + 1 } else { main.x + 1 };
    let cell = |a: i32, c: i32| if along_x { (a, c) } else { (c, a) };
    let column = |a: i32| -> Vec<Cell> { (cross0..cross0 + depth).map(|c| cell(a, c)).collect() };
    let mut low_end = roll((0, 1), rng) == 0;
    let symmetric = common.symmetric;
    let slab = |room: &Room| {
        let deep = depth.max(1);
        ((i32::try_from(room.min).unwrap_or(1) + deep - 1) / deep).max(1)
    };
    // The hall's width once every slab and its wall are taken, counted before any is cut.
    let widen = symmetric && {
        let (mut a, mut b, mut low) = (lo, hi, low_end);
        for room in others {
            if low {
                a += slab(room) + 1;
            } else {
                b -= slab(room) + 1;
            }
            low = !low;
        }
        (b - a + 1) % 2 == 0
    };
    if widen && others.is_empty() {
        return Err("the symmetric room's width is even".into());
    }
    let mut divided: Vec<(String, Vec<Cell>)> = Vec::new();
    let rear = !others.is_empty() && others.iter().all(|r| r.rear);
    if rear {
        // The street's side is the front: the rooms sit at the far end of the depth.
        let back_low = matches!(shell.street, Side::South | Side::East);
        divided = rear_row(
            shell,
            others,
            (lo, hi),
            (cross0, depth),
            (along_x, back_low),
            rng,
        )?;
    }
    for (i, room) in others.iter().enumerate().filter(|_| !rear) {
        let width = slab(room) + i32::from(widen && i == 0);
        // The slab, then its wall: what is left must still be floor.
        if hi - lo + 1 < width + 2 {
            return Err(format!("no room for the {}", room.kind));
        }
        let (cells, wall): (Vec<Cell>, i32) = if low_end {
            let cells = (lo..lo + width).flat_map(&column).collect();
            let wall = lo + width;
            lo = wall + 1;
            (cells, wall)
        } else {
            let cells = (hi - width + 1..=hi).flat_map(&column).collect();
            let wall = hi - width;
            hi = wall - 1;
            (cells, wall)
        };
        let mut wall_cells = column(wall);
        for &at in &wall_cells {
            shell.set_tile(at, Some(ShellTile::Wall));
        }
        shuffle(&mut wall_cells, rng);
        if let Some(&door) = wall_cells.first() {
            shell.set_tile(door, Some(ShellTile::Door));
        }
        divided.push((room.kind.clone(), sorted(cells)));
        low_end = !low_end;
    }
    if symmetric {
        centre_door(shell, ground, (lo + hi) / 2, along_x)?;
        shell.axis = Some((along_x, (lo + hi) / 2));
    }
    let taken: Vec<Cell> = divided
        .iter()
        .flat_map(|(_, c)| c.iter().copied())
        .collect();
    let common_cells: Vec<Cell> = floor
        .into_iter()
        .filter(|&at| !taken.contains(&at) && shell.tile(at) == Some(ShellTile::Floor))
        .collect();
    if !common_cells.contains(&shell.door_in) {
        return Err(format!("the door does not open into the {}", common.kind));
    }
    if common_cells.len() < usize::try_from(common.min).unwrap_or(0) {
        return Err(format!("the {} is too small", common.kind));
    }
    shell.rooms = vec![(common.kind.clone(), sorted(common_cells))];
    shell.rooms.extend(divided);
    for (i, room) in rooms.iter().enumerate() {
        if room.outer && !touches_outside(shell, &shell.rooms[i].1) {
            return Err(format!("the {} has no outer wall", room.kind));
        }
    }
    Ok(())
}

/// Cuts `rooms` side by side off the back wall: each at least two cells wide and deep enough for
/// its minimum, split by walls, with a wall across their front and a door through it into the
/// hall for each. Spare width goes to the rooms in turn.
fn rear_row(
    shell: &mut Shell,
    rooms: &[&Room],
    (lo, hi): (i32, i32),
    (cross0, depth): (i32, i32),
    (along_x, back_low): (bool, bool),
    rng: &mut Pcg64,
) -> Result<Vec<(String, Vec<Cell>)>, String> {
    let cell = |a: i32, c: i32| if along_x { (a, c) } else { (c, a) };
    let n = i32::try_from(rooms.len()).unwrap_or(1);
    let row = rooms
        .iter()
        .map(|r| (i32::try_from(r.min).unwrap_or(2) + 1) / 2)
        .max()
        .unwrap_or(1)
        .max(2);
    let need = 3 * n - 1;
    let span = hi - lo + 1;
    if span < need {
        return Err("no width for the rear rooms".into());
    }
    if depth - row - 1 < 2 {
        return Err("no depth for a hall before the rear rooms".into());
    }
    let (row_cs, wall_c): (Vec<i32>, i32) = if back_low {
        ((cross0..cross0 + row).collect(), cross0 + row)
    } else {
        (
            (cross0 + depth - row..cross0 + depth).collect(),
            cross0 + depth - row - 1,
        )
    };
    for a in lo..=hi {
        shell.set_tile(cell(a, wall_c), Some(ShellTile::Wall));
    }
    let extra = span - need;
    let mut order: Vec<&Room> = rooms.to_vec();
    shuffle(&mut order, rng);
    let mut out = Vec::new();
    let mut a = lo;
    for (i, room) in order.iter().enumerate() {
        let i = i32::try_from(i).unwrap_or(0);
        let width = 2 + extra / n + i32::from(i < extra % n);
        let cells: Vec<Cell> = (a..a + width)
            .flat_map(|x| row_cs.iter().map(move |&c| (x, c)))
            .map(|(x, c)| cell(x, c))
            .collect();
        let door =
            a + i32::try_from(roll((0, u32::try_from(width - 1).unwrap_or(0)), rng)).unwrap_or(0);
        shell.set_tile(cell(door, wall_c), Some(ShellTile::Door));
        out.push((room.kind.clone(), sorted(cells)));
        a += width;
        if i < n - 1 {
            for &c in &row_cs {
                shell.set_tile(cell(a, c), Some(ShellTile::Wall));
            }
            a += 1;
        }
    }
    Ok(out)
}

/// Whether some floor of `cells` lies against an outer wall: a wall with open land beyond.
fn touches_outside(shell: &Shell, cells: &[Cell]) -> bool {
    cells.iter().flat_map(|&at| n4(at)).any(|wall| {
        shell.tile(wall) == Some(ShellTile::Wall) && n8(wall).any(|n| !shell.is_building(n))
    })
}

/// A rectangle of floor, inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl Span {
    fn cells(self) -> impl Iterator<Item = Cell> {
        (self.y0..=self.y1).flat_map(move |y| (self.x0..=self.x1).map(move |x| (x, y)))
    }

    fn area(self) -> i32 {
        (self.x1 - self.x0 + 1) * (self.y1 - self.y0 + 1)
    }

    /// Its wall ring: every cell round it, corners included.
    fn ring(self) -> impl Iterator<Item = Cell> {
        (self.y0 - 1..=self.y1 + 1)
            .flat_map(move |y| (self.x0 - 1..=self.x1 + 1).map(move |x| (x, y)))
            .filter(move |&(x, y)| x < self.x0 || x > self.x1 || y < self.y0 || y > self.y1)
    }

    /// One row or column further out through `side`.
    fn grown(self, side: Side) -> Self {
        let mut out = self;
        match side {
            Side::North => out.y0 -= 1,
            Side::South => out.y1 += 1,
            Side::West => out.x0 -= 1,
            Side::East => out.x1 += 1,
        }
        out
    }
}

/// Whether a room may stand as `span`: its floor on open ground of the plot nothing stands on,
/// its ring on standing wall or on ground a wall may take, clear of the front door's step.
fn fits(shell: &Shell, ground: &Ground, span: Span) -> bool {
    let free =
        |at: Cell| shell.tile(at).is_none() && shell.item(at).is_none() && at != shell.door_out;
    span.cells()
        .all(|at| free(at) && ground.plot.contains(at) && ground.walkable(at))
        && span.ring().all(|at| {
            shell.tile(at) == Some(ShellTile::Wall)
                || free(at) && (ground.plot.contains(at) || ground.rock(at))
        })
}

/// Moves the front door along its wall to `mid`, the middle of a symmetric hall. Only a door on
/// the street or back wall can: one on a side wall has no axis to stand on.
fn centre_door(shell: &mut Shell, ground: &Ground, mid: i32, along_x: bool) -> Result<(), String> {
    let main = shell.main;
    let door = shell.door;
    let on_wall = if along_x {
        door.1 == main.y || door.1 == main.y + main.h - 1
    } else {
        door.0 == main.x || door.0 == main.x + main.w - 1
    };
    if !on_wall {
        return Err("a symmetric room's door is on a side wall".into());
    }
    let step = sub(shell.door_out, door);
    let to = if along_x {
        (mid, door.1)
    } else {
        (door.0, mid)
    };
    let out = add(to, step);
    if shell.tile(to) != Some(ShellTile::Wall) || shell.tile(out).is_some() || !ground.walkable(out)
    {
        return Err("the symmetric room's middle takes no door".into());
    }
    shell.set_tile(door, Some(ShellTile::Wall));
    shell.set_tile(to, Some(ShellTile::Door));
    shell.door = to;
    shell.door_in = sub(to, step);
    shell.door_out = out;
    Ok(())
}

/// Grows one room of `room`'s kind off a wall of the common room or a hall, or says why not.
fn grow_room(
    shell: &mut Shell,
    ground: &Ground,
    building: &Building,
    room: &Room,
    rng: &mut Pcg64,
) -> Result<(), String> {
    let hubs = hubs(building);
    let reached: Vec<Cell> = shell
        .rooms
        .iter()
        .enumerate()
        .filter(|(i, (kind, _))| *i == 0 || hubs.contains(&kind.as_str()))
        .flat_map(|(_, (_, cells))| cells.iter().copied())
        .collect();
    // (seed outside, the wall cell between, the way out from the wall)
    let mut seeds: Vec<(Cell, Cell, Side)> = reached
        .iter()
        .flat_map(|&inside| Side::ALL.map(|side| (inside, side)))
        .filter_map(|(inside, side)| {
            let wall = add(inside, side.step());
            let seed = add(wall, side.step());
            (shell.tile(wall) == Some(ShellTile::Wall)).then_some((seed, wall, side))
        })
        .collect();
    shuffle(&mut seeds, rng);
    let min = i32::try_from(room.min).unwrap_or(1).max(1);
    let target = min + i32::try_from(roll((0, room.min / 2), rng)).unwrap_or(0);
    for (seed, _, out) in seeds {
        let mut span = Span {
            x0: seed.0,
            y0: seed.1,
            x1: seed.0,
            y1: seed.1,
        };
        if !fits(shell, ground, span) {
            continue;
        }
        // Along the wall it grew from as far as the ground lets it, then away from it.
        for side in out.turns() {
            while fits(shell, ground, span.grown(side)) {
                span = span.grown(side);
            }
        }
        while span.area() < target && fits(shell, ground, span.grown(out)) {
            span = span.grown(out);
        }
        if span.area() < min {
            continue;
        }
        let was_wall: Vec<Cell> = span.ring().filter(|&at| shell.tile(at).is_some()).collect();
        for at in span.ring() {
            if shell.tile(at).is_none() {
                shell.set_tile(at, Some(ShellTile::Wall));
            }
        }
        let cells: Vec<Cell> = span.cells().collect();
        for &at in &cells {
            shell.set_tile(at, Some(ShellTile::Floor));
        }
        // Its doorway: a cell of the wall it grew from, between it and a reached room.
        let mut doors: Vec<Cell> = span
            .cells()
            .map(|at| sub(at, out.step()))
            .filter(|&w| {
                let inside = sub(w, out.step());
                shell.tile(w) == Some(ShellTile::Wall)
                    && reached.contains(&inside)
                    && shell.item(inside).is_none()
                    && !shell.reserved.contains(&inside)
            })
            .collect();
        shuffle(&mut doors, rng);
        let Some(&door) = doors.first() else {
            // Furniture stands inside every cell of the wall it grew from: undo, try elsewhere.
            for &at in &cells {
                shell.set_tile(at, None);
            }
            for at in span.ring() {
                if !was_wall.contains(&at) {
                    shell.set_tile(at, None);
                }
            }
            continue;
        };
        shell.set_tile(door, Some(ShellTile::Door));
        if room.outer && !touches_outside(shell, &cells) {
            return Err(format!("the {} has no outer wall", room.kind));
        }
        shell.rooms.push((room.kind.clone(), cells));
        return Ok(());
    }
    Err(format!("no room for the {}", room.kind))
}

/// Grows `standing` in place into `next`: every room `next` lists that it lacks grows off its
/// common room or a hall onto `ground`, and is furnished with `next`'s pieces for that kind. What
/// stood is kept: every wall (one cell of a wall a room grew from becomes its doorway), every
/// floor and every piece. An error leaves the building as it stands.
pub fn grow(
    standing: &Standing,
    next: &Building,
    clearance: &Clearance,
    ground: &Ground,
    rng: &mut Pcg64,
) -> Result<Standing, String> {
    let mut shell = Shell::regrown(standing, REACH)?;
    if shell.rooms.is_empty() {
        let floor = shell
            .cells()
            .filter(|&at| shell.tile(at) == Some(ShellTile::Floor))
            .collect();
        let kind = next.rooms.first().map_or("common", |r| r.kind.as_str());
        shell.rooms.push((kind.to_owned(), floor));
    }
    let mut stood: Vec<String> = shell.rooms.iter().map(|(kind, _)| kind.clone()).collect();
    let mut grown: Vec<String> = Vec::new();
    for room in rolled(next, rng).into_iter().skip(1) {
        if let Some(i) = stood.iter().position(|kind| *kind == room.kind) {
            stood.remove(i);
            continue;
        }
        grow_room(&mut shell, ground, next, room, rng)?;
        if !grown.contains(&room.kind) {
            grown.push(room.kind.clone());
        }
    }
    shell.kind = next.id.clone();
    let kinds: Vec<&str> = grown.iter().map(String::as_str).collect();
    furnish_rooms(&mut shell, next, clearance, ground, &kinds, rng);
    super::check::reached_inside(&shell).map_err(|f| f.why)?;
    super::check::nothing_shut_in(&shell).map_err(|f| f.why)?;
    super::check::kept_clear(&shell, clearance).map_err(|f| f.why)?;
    let mut out = shell.standing();
    out.stage = standing.stage;
    Ok(out)
}

/// What is wrong with a building's rooms: a room's cell that is not floor, a cell in two rooms,
/// a floor in none, a room without exactly one doorway, or one not reached from the common room
/// or a hall. A building with no rooms has nothing wrong.
pub fn fault(standing: &Standing, building: &Building) -> Option<String> {
    standing.rooms.first()?;
    let hubs = hubs(building);
    let tile = |at: Cell| {
        standing
            .tiles
            .iter()
            .find(|(t, _)| *t == at)
            .map(|&(_, tile)| tile)
    };
    let room_of = |at: Cell| {
        standing
            .rooms
            .iter()
            .position(|(_, cells)| cells.contains(&at))
    };
    for &(at, t) in &standing.tiles {
        if t == ShellTile::Floor && room_of(at).is_none() {
            return Some(format!("the floor at {at:?} is in no room"));
        }
    }
    for (i, (kind, cells)) in standing.rooms.iter().enumerate() {
        for &at in cells {
            if tile(at) != Some(ShellTile::Floor) {
                return Some(format!("the {kind} at {at:?} is not floor"));
            }
            if room_of(at) != Some(i) {
                return Some(format!("{at:?} is in two rooms"));
            }
        }
        if i == 0 {
            if !n4(standing.door_out).iter().any(|&d| {
                tile(d) == Some(ShellTile::Door) && cells.iter().any(|c| n4(*c).contains(&d))
            }) {
                return Some(format!("the front door does not open into the {kind}"));
            }
            continue;
        }
        let mut doors: Vec<Cell> = cells
            .iter()
            .flat_map(|&at| n4(at))
            .filter(|&d| tile(d) == Some(ShellTile::Door))
            .collect();
        doors.sort_unstable();
        doors.dedup();
        let [door] = doors[..] else {
            return Some(format!("the {kind} has {} doorways", doors.len()));
        };
        let through = n4(door)
            .into_iter()
            .find_map(|n| room_of(n).filter(|&j| j != i));
        let reached = through.is_some_and(|j| {
            j == 0
                || standing
                    .rooms
                    .get(j)
                    .is_some_and(|(k, _)| hubs.contains(&k.as_str()))
        });
        if !reached {
            return Some(format!(
                "the {kind} is not reached through the common room or a hall"
            ));
        }
    }
    None
}
