//! The catalogue's model, the land and the generator. Throwaway: camplab is a proof of concept.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use rand::{RngExt, SeedableRng};
use rand_pcg::Pcg64;
use serde::{Deserialize, Serialize};

pub type P = (i32, i32);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Target {
    Water,
    Road,
    Entrance,
    Rock,
    Building(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Want {
    Near(Target),
    Away(Target),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Inside,
    Outside,
    /// A fenced patch behind the open side; it has no stamp (rooms are not built yet).
    Yard,
}

/// Loose glyphs gathered on free tiles touching a piece's stamp: chairs round a table.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Around {
    pub glyph: char,
    pub count: (u32, u32),
}

/// A piece of furniture or yard clutter: a rigid stamp, rotated at random, and what
/// gathers around it. Fixed groups and loose neighbours in one, so a table always has a
/// chair, never the same chairs, and nothing needs solving.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Extra {
    pub kind: Kind,
    #[serde(default)]
    pub stamp: Vec<String>,
    #[serde(default)]
    pub around: Vec<Around>,
    /// Inside: some stamp tile touches a wall.
    #[serde(default)]
    pub wall: bool,
    /// Placed as close to this as it fits (a trough by the water).
    #[serde(default)]
    pub near: Option<Target>,
    #[serde(default = "one")]
    pub count: (u32, u32),
    #[serde(default = "hundred")]
    pub chance: u32,
}

impl Extra {
    pub fn new(kind: Kind, stamp: &str) -> Self {
        Extra {
            kind,
            stamp: vec![stamp.into()],
            around: Vec::new(),
            wall: false,
            near: None,
            count: (1, 1),
            chance: 100,
        }
    }

    pub fn label(&self) -> String {
        match self.kind {
            Kind::Yard => "yard".into(),
            _ => format!("'{}'", self.stamp.join("/")),
        }
    }
}

/// The catalogue file: what each glyph is called, and the buildings.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Catalogue {
    #[serde(default)]
    pub names: BTreeMap<char, String>,
    /// Tiles round a glyph that no furniture may take (a fire's 1): the hazard says it once,
    /// and every piece in every building keeps away.
    #[serde(default)]
    pub clear: BTreeMap<char, i32>,
    pub buildings: Vec<Def>,
    #[serde(default)]
    pub households: Vec<Household>,
}

/// Who comes, not what is built: a household takes one lot for all its buildings, the
/// first fronting the street, the rest behind it, and its back laid out to fill the lot.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Household {
    pub name: String,
    /// Front first; each a building's name.
    pub buildings: Vec<String>,
    #[serde(default)]
    pub back: Vec<Back>,
    #[serde(default)]
    pub wants: Vec<Want>,
    /// Only one in a camp (the inn, the shrine).
    #[serde(default)]
    pub once: bool,
}

/// What fills the back of a lot: the part that stretches, so a lot is always used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Back {
    Garden,
    Coop,
    Pen,
}

/// Which way a building's door would face, relative to the street.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Door {
    #[default]
    Street,
    Side,
    Back,
}

fn facing(door: Door, street: Side, rng: &mut Pcg64) -> Side {
    match door {
        Door::Street => street,
        Door::Back => street.back(),
        Door::Side => {
            if rng.random_range(0..2) == 0 {
                street.turn()
            } else {
                street.back().turn()
            }
        }
    }
}

/// A stamp's tiles from the origin, turned a quarter `rot` times; ' ' is no tile.
fn stamp_cells(rows: &[String], rot: u32) -> Vec<(P, char)> {
    let mut v: Vec<(P, char)> = rows
        .iter()
        .enumerate()
        .flat_map(|(y, r)| {
            r.chars()
                .enumerate()
                .filter(|(_, c)| *c != ' ')
                .map(move |(x, c)| ((x as i32, y as i32), c))
        })
        .collect();
    for _ in 0..rot {
        for (p, _) in &mut v {
            *p = (-p.1, p.0);
        }
    }
    let mx = v.iter().map(|(p, _)| p.0).min().unwrap_or(0);
    let my = v.iter().map(|(p, _)| p.1).min().unwrap_or(0);
    for (p, _) in &mut v {
        *p = (p.0 - mx, p.1 - my);
    }
    v
}

/// Whether glyph `c` may go at `p` on this map.
type Allows<'a> = dyn Fn(&BTreeMap<P, char>, P, char) -> bool + 'a;

/// Gathers `e.around` on tiles touching `stamp` that `ok` allows, one at a time, each kept
/// only if `keep` still holds. False if some glyph got fewer than its minimum.
fn gather(
    map: &mut BTreeMap<P, char>,
    stamp: &[(P, char)],
    e: &Extra,
    rng: &mut Pcg64,
    ok: &Allows<'_>,
    keep: &dyn Fn(&BTreeMap<P, char>) -> bool,
) -> bool {
    for a in &e.around {
        let n = rng.random_range(a.count.0..=a.count.1.max(a.count.0));
        let mut got = 0;
        for _ in 0..n {
            let mut cands: Vec<P> = stamp
                .iter()
                .flat_map(|(p, _)| SIDES.map(|s| add(*p, s.d())))
                .filter(|p| ok(map, *p, a.glyph))
                .collect();
            cands.sort();
            cands.dedup();
            let mut placed = false;
            while !cands.is_empty() {
                let p = cands.remove(rng.random_range(0..cands.len()));
                // Undo by putting back what was there: removing it left a hole in the
                // floor, which showed the land (grass inside the inn).
                let was = map.insert(p, a.glyph);
                if keep(map) {
                    placed = true;
                    break;
                }
                match was {
                    Some(c) => map.insert(p, c),
                    None => map.remove(&p),
                };
            }
            if !placed {
                break;
            }
            got += 1;
        }
        if got < a.count.0 {
            return false;
        }
    }
    true
}

fn one() -> (u32, u32) {
    (1, 1)
}

fn hundred() -> u32 {
    100
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Def {
    pub name: String,
    pub core: Vec<String>,
    pub w: (i32, i32),
    pub h: (i32, i32),
    #[serde(default)]
    pub wing: u32,
    #[serde(default)]
    pub open_side: bool,
    #[serde(default)]
    pub extras: Vec<Extra>,
    #[serde(default)]
    pub wants: Vec<Want>,
    #[serde(default)]
    pub door: Door,
}

impl Def {
    pub fn blank() -> Self {
        Def {
            name: "new".into(),
            core: vec!["&".into()],
            w: (4, 6),
            h: (4, 5),
            wing: 0,
            open_side: false,
            extras: Vec::new(),
            wants: Vec::new(),
            door: Door::Street,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Rock,
    Grass,
    Ground,
    Water,
    Road,
    Entrance,
    Tree,
}

impl Terrain {
    pub fn walkable(self) -> bool {
        matches!(
            self,
            Terrain::Grass | Terrain::Ground | Terrain::Road | Terrain::Entrance
        )
    }

    /// A site clears its trees; rock and water stay.
    fn buildable(self) -> bool {
        matches!(self, Terrain::Grass | Terrain::Ground | Terrain::Tree)
    }
}

#[derive(Clone)]
pub struct Land {
    pub w: i32,
    pub h: i32,
    pub t: Vec<Terrain>,
}

fn add(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1)
}

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

fn n8(p: P) -> impl Iterator<Item = P> {
    (-1..=1)
        .flat_map(move |dy| (-1..=1).map(move |dx| (p.0 + dx, p.1 + dy)))
        .filter(move |q| *q != p)
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> impl Iterator<Item = P> {
    (y..y + h).flat_map(move |yy| (x..x + w).map(move |xx| (xx, yy)))
}

impl Land {
    fn new(w: i32, h: i32) -> Self {
        Land {
            w,
            h,
            t: vec![Terrain::Grass; (w * h) as usize],
        }
    }

    pub fn inside(&self, p: P) -> bool {
        p.0 >= 0 && p.1 >= 0 && p.0 < self.w && p.1 < self.h
    }

    pub fn idx(&self, p: P) -> usize {
        (p.1 * self.w + p.0) as usize
    }

    pub fn at(&self, p: P) -> Terrain {
        if self.inside(p) {
            self.t[self.idx(p)]
        } else {
            Terrain::Rock
        }
    }

    fn set(&mut self, p: P, v: Terrain) {
        if self.inside(p) {
            let i = self.idx(p);
            self.t[i] = v;
        }
    }

    fn cells(&self) -> Vec<P> {
        rect(0, 0, self.w, self.h).collect()
    }

    /// A rough stand-in for the hand-drawn site: cliffs round the edge, a pool, trees,
    /// two entrances in the north cliff and a road in from the west.
    pub fn camp(seed: u64) -> Land {
        Land::camp_sized(seed, 80, 30)
    }

    /// The stand-in site at any size: features scale with the area, so a big camp is the
    /// same kind of place with more room, not a stretched small one.
    pub fn camp_sized(seed: u64, w: i32, h: i32) -> Land {
        let mut rng = Pcg64::seed_from_u64(seed);
        let mut l = Land::new(w, h);
        let area = w * h;
        let scale = ((w as f32 / 80.0).min(h as f32 / 30.0)).max(0.5);
        // Bare ground in a few worn patches, not speckled over the grass.
        for _ in 0..(area / 300).max(4) {
            let c = (rng.random_range(0..w), rng.random_range(0..h));
            let r = (rng.random_range(2..7), rng.random_range(1..4));
            for p in rect(c.0 - r.0, c.1 - r.1, 2 * r.0 + 1, 2 * r.1 + 1) {
                let (dx, dy) = (
                    (p.0 - c.0) as f32 / r.0 as f32,
                    (p.1 - c.1) as f32 / r.1 as f32,
                );
                if dx * dx + dy * dy <= 1.0 && rng.random_range(0..100) < 80 {
                    l.set(p, Terrain::Ground);
                }
            }
        }
        let (mut top, mut bottom) = (2, 2);
        let mut tops = vec![0; w as usize];
        for x in 0..w {
            top = (top + rng.random_range(-1..=1)).clamp(1, 4);
            bottom = (bottom + rng.random_range(-1..=1)).clamp(1, 3);
            tops[x as usize] = top;
            for y in 0..top {
                l.set((x, y), Terrain::Rock);
            }
            for y in h - bottom..h {
                l.set((x, y), Terrain::Rock);
            }
        }
        let mut side = (2, 2);
        for y in 0..h {
            side.0 = (side.0 + rng.random_range(-1..=1)).clamp(1, 3);
            side.1 = (side.1 + rng.random_range(-1..=1)).clamp(1, 3);
            for x in 0..side.0 {
                l.set((x, y), Terrain::Rock);
            }
            for x in w - side.1..w {
                l.set((x, y), Terrain::Rock);
            }
        }
        for _ in 0..area / 34 {
            let p = (rng.random_range(0..w), rng.random_range(0..h));
            if l.at(p).buildable() {
                l.set(p, Terrain::Tree);
            }
        }
        for _ in 0..1 + area / 6000 {
            let c = (
                rng.random_range(w * 3 / 10..w * 7 / 10) as f32,
                rng.random_range(h * 4 / 10..h * 7 / 10) as f32,
            );
            let r = (
                rng.random_range(4..8) as f32 * scale,
                rng.random_range(2..4) as f32 * scale,
            );
            for p in l.cells() {
                let (dx, dy) = ((p.0 as f32 - c.0) / r.0, (p.1 as f32 - c.1) / r.1);
                let edge = 1.0 + rng.random_range(-15..15) as f32 / 100.0;
                if dx * dx + dy * dy <= edge && l.at(p) != Terrain::Rock {
                    l.set(p, Terrain::Water);
                }
            }
        }
        // The road comes in from the west to a hub, and on to each entrance; a big camp is
        // a crossroads, so its road goes on out to the east.
        let road_y = rng.random_range(h / 3..h * 2 / 3);
        let hub = (rng.random_range(w * 3 / 8..w * 9 / 16), road_y);
        carve(&mut l, (0, road_y), hub, &mut rng);
        if w >= 120 {
            let out_y = rng.random_range(h / 3..h * 2 / 3);
            carve(&mut l, hub, (w - 1, out_y), &mut rng);
        }
        let entrances = 2 + area / 6000;
        for k in 0..entrances {
            let seg = (w - 16) / entrances;
            let x = 8 + k * seg + rng.random_range(seg / 4..(seg * 3 / 4).max(seg / 4 + 1));
            let y = tops[x as usize] - 1;
            carve(&mut l, hub, (x, y + 1), &mut rng);
            l.set((x, y), Terrain::Entrance);
        }
        l
    }

    /// A small plot for one building: cliff to the north, a pool east, a road south.
    pub fn preview() -> Land {
        let mut l = Land::new(36, 18);
        let (w, h) = (l.w, l.h);
        for p in l.cells() {
            if p.1 < 2 || p.1 == h - 1 || p.0 == 0 || p.0 == w - 1 {
                l.set(p, Terrain::Rock);
            } else if ((p.0 - 9) * (p.0 - 9)) / 4 + (p.1 - 6) * (p.1 - 6) <= 4
                || ((p.0 - 22) * (p.0 - 22)) / 6 + (p.1 - 12) * (p.1 - 12) <= 3
            {
                l.set(p, Terrain::Ground);
            }
            let (dx, dy) = ((p.0 - 31) as f32 / 4.0, (p.1 - 8) as f32 / 4.0);
            if dx * dx + dy * dy <= 1.0 {
                l.set(p, Terrain::Water);
            }
        }
        for x in 0..w {
            if l.at((x, h - 3)) != Terrain::Water {
                l.set((x, h - 3), Terrain::Road);
            }
        }
        l
    }
}

fn carve(l: &mut Land, from: P, to: P, rng: &mut Pcg64) {
    let mut p = from;
    for _ in 0..4000 {
        if l.at(p) != Terrain::Entrance {
            l.set(p, Terrain::Road);
        }
        if p == to {
            break;
        }
        let (dx, dy) = (to.0 - p.0, to.1 - p.1);
        let horizontal =
            dy == 0 || (dx != 0 && rng.random_range(0..dx.abs() + dy.abs()) < dx.abs());
        let step = if horizontal {
            (dx.signum(), 0)
        } else {
            (0, dy.signum())
        };
        let mut next = add(p, step);
        if l.at(next) == Terrain::Water {
            let alt = if horizontal {
                (0, if dy != 0 { dy.signum() } else { 1 })
            } else {
                (if dx != 0 { dx.signum() } else { 1 }, 0)
            };
            next = add(p, alt);
        }
        p = next;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    N,
    S,
    E,
    W,
}

const SIDES: [Side; 4] = [Side::N, Side::S, Side::E, Side::W];

impl Side {
    fn back(self) -> Side {
        match self {
            Side::N => Side::S,
            Side::S => Side::N,
            Side::E => Side::W,
            Side::W => Side::E,
        }
    }

    fn turn(self) -> Side {
        match self {
            Side::N => Side::E,
            Side::E => Side::S,
            Side::S => Side::W,
            Side::W => Side::N,
        }
    }

    fn d(self) -> P {
        match self {
            Side::N => (0, -1),
            Side::S => (0, 1),
            Side::E => (1, 0),
            Side::W => (-1, 0),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Shape {
    pub cells: BTreeMap<P, char>,
    pub door_out: P,
    pub notes: Vec<String>,
}

#[derive(Clone, Copy)]
struct Ctx<'a> {
    land: &'a Land,
    occ: &'a [bool],
    /// Distance maps for the `near` targets of the building's extras.
    dists: &'a [(Target, Vec<i32>)],
    clear: &'a BTreeMap<char, i32>,
    force: bool,
}

/// Whether glyph `c` at `p` crowds a hazard, either way round: within the larger of the two
/// glyphs' keep-clear distances. Floors, walls, doors and the piece's own tiles never count.
fn crowds(m: &BTreeMap<P, char>, p: P, c: char, own: &[P], clear: &BTreeMap<char, i32>) -> bool {
    let quiet = |g: char| matches!(g, '.' | '#' | '\'' | '+');
    let reach = clear.values().copied().max().unwrap_or(0);
    let mine = clear.get(&c).copied().unwrap_or(0);
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let q = (p.0 + dx, p.1 + dy);
            if q == p || own.contains(&q) {
                continue;
            }
            let Some(&g) = m.get(&q) else { continue };
            if quiet(g) {
                continue;
            }
            if dx.abs().max(dy.abs()) <= mine.max(clear.get(&g).copied().unwrap_or(0)) {
                return true;
            }
        }
    }
    false
}

impl Ctx<'_> {
    fn free(&self, p: P) -> bool {
        self.land.inside(p)
            && (self.force || (self.land.at(p).buildable() && !self.occ[self.land.idx(p)]))
    }

    fn walk(&self, p: P) -> bool {
        self.land.inside(p)
            && (self.force || (self.land.at(p).walkable() && !self.occ[self.land.idx(p)]))
    }
}

/// Every '.' is reached from the door, and every piece of furniture stands beside a reached floor.
fn reachable(b: &BTreeMap<P, char>, start: P) -> bool {
    if b.get(&start) != Some(&'.') {
        return false;
    }
    let mut seen = std::collections::BTreeSet::from([start]);
    let mut q = VecDeque::from([start]);
    while let Some(p) = q.pop_front() {
        for s in SIDES {
            let n = add(p, s.d());
            if b.get(&n) == Some(&'.') && seen.insert(n) {
                q.push_back(n);
            }
        }
    }
    b.iter().all(|(p, &c)| match c {
        '.' => seen.contains(p),
        '#' | '\'' | '+' => true,
        _ => SIDES.iter().any(|s| seen.contains(&add(*p, s.d()))),
    })
}

/// Whether some tile in the bounds (plus a margin) is not the building's and cannot reach
/// the margin without crossing it: land shut in, which shows as grass inside.
fn shuts_in(m: &BTreeMap<P, char>) -> bool {
    let xs = m.keys().map(|p| p.0);
    let ys = m.keys().map(|p| p.1);
    let (x0, x1) = (xs.clone().min().unwrap_or(0) - 1, xs.max().unwrap_or(0) + 1);
    let (y0, y1) = (ys.clone().min().unwrap_or(0) - 1, ys.max().unwrap_or(0) + 1);
    let mut seen = std::collections::BTreeSet::from([(x0, y0)]);
    let mut q = vec![(x0, y0)];
    while let Some(p) = q.pop() {
        for s in SIDES {
            let n = add(p, s.d());
            if n.0 >= x0
                && n.0 <= x1
                && n.1 >= y0
                && n.1 <= y1
                && !m.contains_key(&n)
                && seen.insert(n)
            {
                q.push(n);
            }
        }
    }
    let area = ((x1 - x0 + 1) * (y1 - y0 + 1)) as usize;
    seen.len() + m.len() < area
}

/// The cells of a yard `depth` deep on side `s` of the shell's bounds, and its gate.
fn yard_at(
    s: Side,
    depth: i32,
    (x0, y0, x1, y1): (i32, i32, i32, i32),
    inside: &dyn Fn(&P) -> bool,
) -> (Vec<P>, P) {
    let (rx0, ry0, rx1, ry1) = match s {
        Side::N => (x0, y0 - depth, x1, y0 - 1),
        Side::S => (x0, y1 + 1, x1, y1 + depth),
        Side::W => (x0 - depth, y0, x0 - 1, y1),
        Side::E => (x1 + 1, y0, x1 + depth, y1),
    };
    let cells = rect(rx0, ry0, rx1 - rx0 + 1, ry1 - ry0 + 1)
        .filter(|p| !inside(p))
        .collect();
    let gate = match s {
        Side::N => ((rx0 + rx1) / 2, ry0),
        Side::S => ((rx0 + rx1) / 2, ry1),
        Side::W => (rx0, (ry0 + ry1) / 2),
        Side::E => (rx1, (ry0 + ry1) / 2),
    };
    (cells, gate)
}

fn pick<T: Copy>(rng: &mut Pcg64, v: &[T]) -> Option<T> {
    if v.is_empty() {
        None
    } else {
        Some(v[rng.random_range(0..v.len())])
    }
}

fn build(def: &Def, rng: &mut Pcg64, origin: P, toward: Side, ctx: &Ctx) -> Option<Shape> {
    let mut notes = Vec::new();
    let lw = def.w.0.max(3);
    let lh = def.h.0.max(3);
    let w = rng.random_range(lw..=def.w.1.max(lw));
    let h = rng.random_range(lh..=def.h.1.max(lh));
    let mut u: Vec<P> = rect(0, 0, w, h).collect();
    if def.wing > 0 && rng.random_range(0..100) < def.wing {
        let w2 = rng.random_range(3..=w.max(3));
        let h2 = rng.random_range(3..=h.max(3));
        let lo = -(h2 - 3);
        let by = rng.random_range(lo..=(h - 3).max(lo));
        u.extend(rect(w - 1, by, w2, h2));
    }
    let flip = rng.random_range(0..2) == 0;
    let maxx = u.iter().map(|p| p.0).max()?;
    let u: Vec<P> = u
        .into_iter()
        .map(|(x, y)| (if flip { maxx - x } else { x }, y))
        .collect();
    let (mx, my) = (u.iter().map(|p| p.0).min()?, u.iter().map(|p| p.1).min()?);
    let mut u: Vec<P> = u
        .into_iter()
        .map(|(x, y)| (x - mx + origin.0, y - my + origin.1))
        .collect();
    u.sort();
    u.dedup();
    let inside = |p: &P| u.binary_search(p).is_ok();
    let (x0, y0) = (origin.0, origin.1);
    let x1 = u.iter().map(|p| p.0).max()?;
    let y1 = u.iter().map(|p| p.1).max()?;

    let mut b: BTreeMap<P, char> = BTreeMap::new();
    for &p in &u {
        let wall = n8(p).any(|q| !inside(&q));
        b.insert(p, if wall { '#' } else { '.' });
    }
    if !b.values().any(|&c| c == '.') {
        return None;
    }

    // The door faces the way people come from.
    let mut doors: Vec<(P, Side)> = Vec::new();
    for (&p, &c) in &b {
        if c != '#' {
            continue;
        }
        for s in SIDES {
            if b.get(&sub(p, s.d())) == Some(&'.')
                && !inside(&add(p, s.d()))
                && ctx.walk(add(p, s.d()))
            {
                doors.push((p, s));
            }
        }
    }
    let facing: Vec<(P, Side)> = doors.iter().copied().filter(|d| d.1 == toward).collect();
    let (door, dside) = pick(rng, if facing.is_empty() { &doors } else { &facing })?;
    b.insert(door, '+');
    let door_in = sub(door, dside.d());
    let door_out = add(door, dside.d());

    // A yard's side is chosen first, so an open side can face it: the work spills into the yard.
    let mut yard = def
        .extras
        .iter()
        .find(|e| e.kind == Kind::Yard)
        .filter(|e| rng.random_range(0..100) < e.chance)
        .and_then(|_| {
            let depth = rng.random_range(3..=4);
            let mut sides: Vec<Side> = SIDES.iter().copied().filter(|s| *s != dside).collect();
            let turn = rng.random_range(0..sides.len());
            sides.rotate_left(turn);
            sides
                .into_iter()
                .find(|s| {
                    let (cells, gate) = yard_at(*s, depth, (x0, y0, x1, y1), &inside);
                    let front = add(door_out, dside.d());
                    cells
                        .iter()
                        .all(|p| ctx.free(*p) && *p != door_out && *p != front)
                        && ctx.walk(add(gate, s.d()))
                })
                .map(|s| (s, depth))
        });
    if def.open_side {
        let edge = |p: P, s: Side| match s {
            Side::N => p.1 == y0,
            Side::S => p.1 == y1,
            Side::W => p.0 == x0,
            Side::E => p.0 == x1,
        };
        let mut opts: Vec<(Side, Vec<P>)> = Vec::new();
        for s in SIDES {
            if s == dside {
                continue;
            }
            let cs: Vec<P> = b
                .iter()
                .filter(|(p, c)| {
                    **c == '#'
                        && b.get(&sub(**p, s.d())) == Some(&'.')
                        && !inside(&add(**p, s.d()))
                        && (yard.is_none() || edge(**p, s))
                })
                .map(|(p, _)| *p)
                .collect();
            if cs.len() >= 2 {
                opts.push((s, cs));
            }
        }
        let facing = yard.and_then(|(ys, _)| opts.iter().position(|o| o.0 == ys));
        if yard.is_some() && facing.is_none() {
            // The yard's side has too little straight wall to leave open: no yard, rather
            // than a yard the work cannot spill into.
            yard = None;
            notes.push("the yard's side could not be left open; no yard".to_string());
        }
        match facing.or_else(|| (!opts.is_empty()).then(|| rng.random_range(0..opts.len()))) {
            Some(i) => {
                for p in &opts[i].1 {
                    b.insert(*p, '\'');
                }
            }
            None => notes.push("no side to leave open".to_string()),
        }
    }

    // The core is stamped against a wall.
    let mut reserved: Vec<P> = Vec::new();
    let rows: Vec<Vec<char>> = def.core.iter().map(|r| r.chars().collect()).collect();
    if rows.iter().any(|r| r.iter().any(|c| *c != ' ')) {
        let mut spots = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                let mut ok = true;
                let mut against = false;
                for (dy, row) in rows.iter().enumerate() {
                    for (dx, &c) in row.iter().enumerate() {
                        if c == ' ' {
                            continue;
                        }
                        let p = (x + dx as i32, y + dy as i32);
                        if b.get(&p) != Some(&'.') || p == door_in {
                            ok = false;
                        }
                        if SIDES.iter().any(|s| b.get(&add(p, s.d())) == Some(&'#')) {
                            against = true;
                        }
                    }
                }
                if ok && against {
                    spots.push((x, y));
                }
            }
        }
        let (x, y) = pick(rng, &spots)?;
        for (dy, row) in rows.iter().enumerate() {
            for (dx, &c) in row.iter().enumerate() {
                let p = (x + dx as i32, y + dy as i32);
                match c {
                    ' ' => {}
                    '.' => reserved.push(p),
                    _ => {
                        b.insert(p, c);
                    }
                }
            }
        }
        if !reachable(&b, door_in) {
            return None;
        }
    }

    // Furniture: each piece's stamp on bare floor, then what gathers around it, kept only
    // while every floor and piece is still reached from the door.
    let free_floor = |m: &BTreeMap<P, char>, p: P| {
        m.get(&p) == Some(&'.') && p != door_in && !reserved.contains(&p)
    };
    // Pieces that need a wall go first: once tables and chairs fill the floor, no wall is
    // left that a long bed can stand against and still leave every tile reached.
    let mut inside_pieces: Vec<&Extra> = def
        .extras
        .iter()
        .filter(|e| e.kind == Kind::Inside)
        .collect();
    inside_pieces.sort_by_key(|e| !e.wall);
    for e in inside_pieces {
        if rng.random_range(0..100) >= e.chance {
            continue;
        }
        let n = rng.random_range(e.count.0..=e.count.1.max(e.count.0));
        for _ in 0..n {
            // Every floor and turn, in random order, until one fits: a few random tries
            // missed the one wall a long bed fits against.
            let mut options: Vec<(P, u32)> = b
                .iter()
                .filter(|(p, _)| free_floor(&b, **p))
                .flat_map(|(p, _)| (0..4).map(move |r| (*p, r)))
                .collect();
            let mut placed = false;
            while !options.is_empty() {
                let (at, rot) = options.swap_remove(rng.random_range(0..options.len()));
                let cells: Vec<(P, char)> = stamp_cells(&e.stamp, rot)
                    .into_iter()
                    .map(|(p, c)| (add(at, p), c))
                    .collect();
                let own: Vec<P> = cells.iter().map(|(p, _)| *p).collect();
                if !cells
                    .iter()
                    .all(|(p, c)| free_floor(&b, *p) && !crowds(&b, *p, *c, &own, ctx.clear))
                {
                    continue;
                }
                if e.wall
                    && !cells
                        .iter()
                        .any(|(p, _)| SIDES.iter().any(|s| b.get(&add(*p, s.d())) == Some(&'#')))
                {
                    continue;
                }
                let mut trial = b.clone();
                trial.extend(cells.iter().copied());
                if !reachable(&trial, door_in) {
                    continue;
                }
                let ok = |m: &BTreeMap<P, char>, p: P, c: char| {
                    free_floor(m, p) && !crowds(m, p, c, &[], ctx.clear)
                };
                if !gather(&mut trial, &cells, e, rng, &ok, &|m| reachable(m, door_in)) {
                    continue;
                }
                b = trial;
                placed = true;
                break;
            }
            if !placed {
                notes.push(format!("no room inside for {}", e.label()));
                break;
            }
        }
    }

    // Outside, on whatever ground is free.
    let mut out: BTreeMap<P, char> = BTreeMap::new();
    let front = add(door_out, dside.d());
    let blocked = |p: P, out: &BTreeMap<P, char>| -> bool {
        inside(&p) || out.contains_key(&p) || p == door_out || p == front || !ctx.free(p)
    };
    let ring: Vec<P> = {
        let mut r: Vec<P> = b
            .iter()
            .filter(|(_, c)| **c == '#')
            .flat_map(|(p, _)| SIDES.map(|s| add(*p, s.d())))
            .filter(|p| !inside(p))
            .collect();
        r.sort();
        r.dedup();
        r
    };
    for e in &def.extras {
        if e.kind == Kind::Inside || rng.random_range(0..100) >= e.chance {
            continue;
        }
        match e.kind {
            Kind::Inside => {}
            Kind::Outside => {
                let n = rng.random_range(e.count.0..=e.count.1.max(e.count.0));
                let dist = e
                    .near
                    .as_ref()
                    .and_then(|t| ctx.dists.iter().find(|d| &d.0 == t))
                    .map(|d| &d.1);
                for _ in 0..n {
                    // Every turned stamp touching the walls, best by `near` when it has one.
                    let mut options: Vec<(i32, Vec<(P, char)>)> = Vec::new();
                    for &q in &ring {
                        for rot in 0..4 {
                            let cells: Vec<(P, char)> = stamp_cells(&e.stamp, rot)
                                .into_iter()
                                .map(|(p, c)| (add(q, p), c))
                                .collect();
                            if cells.iter().any(|(p, _)| blocked(*p, &out)) {
                                continue;
                            }
                            let d = dist.map_or(0, |d| {
                                cells
                                    .iter()
                                    .map(|(p, _)| d[ctx.land.idx(*p)])
                                    .min()
                                    .unwrap_or(0)
                            });
                            options.push((d, cells));
                        }
                    }
                    let best = options.iter().map(|o| o.0).min();
                    let options: Vec<&Vec<(P, char)>> = options
                        .iter()
                        .filter(|o| Some(o.0) == best)
                        .map(|o| &o.1)
                        .collect();
                    let mut placed = false;
                    for _ in 0..options.len().min(20) {
                        let cells = options[rng.random_range(0..options.len())];
                        let mut trial = out.clone();
                        trial.extend(cells.iter().copied());
                        let ok = |m: &BTreeMap<P, char>, p: P, _: char| !blocked(p, m);
                        let open = |m: &BTreeMap<P, char>| {
                            let mut all = b.clone();
                            all.extend(m.iter().map(|(p, c)| (*p, *c)));
                            !shuts_in(&all)
                        };
                        if open(&trial) && gather(&mut trial, cells, e, rng, &ok, &open) {
                            out = trial;
                            placed = true;
                            break;
                        }
                    }
                    if !placed {
                        notes.push(format!("no room outside for {}", e.label()));
                        break;
                    }
                }
            }
            Kind::Yard => {
                let Some((s, depth)) = yard else {
                    if e.chance >= 100 {
                        notes.push("no room for a yard".to_string());
                    }
                    continue;
                };
                let (cells, gate) = yard_at(s, depth, (x0, y0, x1, y1), &inside);
                if cells.iter().any(|p| blocked(*p, &out)) {
                    notes.push("the yard was taken by another extra".to_string());
                    continue;
                }
                let (rx0, ry0) = cells
                    .iter()
                    .fold((i32::MAX, i32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
                let (rx1, ry1) = cells
                    .iter()
                    .fold((i32::MIN, i32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
                for p in cells {
                    let edge = match s {
                        Side::N => p.1 == ry0 || p.0 == rx0 || p.0 == rx1,
                        Side::S => p.1 == ry1 || p.0 == rx0 || p.0 == rx1,
                        Side::W => p.0 == rx0 || p.1 == ry0 || p.1 == ry1,
                        Side::E => p.0 == rx1 || p.1 == ry0 || p.1 == ry1,
                    };
                    out.insert(p, if edge { ':' } else { ',' });
                }
                out.insert(gate, '+');
            }
        }
    }
    b.extend(out);
    Some(Shape {
        cells: b,
        door_out,
        notes,
    })
}

#[derive(Clone, Debug)]
pub struct Placed {
    pub def: String,
    pub at: Option<P>,
    pub shape: Shape,
    pub forced: bool,
    /// The lot it stands on, under the lots plan.
    pub lot: Option<usize>,
    pub household: Option<String>,
}

/// How buildings find ground: anywhere their wants score best, or on lots cut from the land
/// between the roads, split smaller only where buildings come (Watabou's bisection, spread
/// over the camp's history).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Free,
    Lots,
    /// Lots taken by households, not buildings.
    Homes,
}

impl Plan {
    pub fn label(self) -> &'static str {
        match self {
            Plan::Free => "free",
            Plan::Lots => "lots",
            Plan::Homes => "homes",
        }
    }
}

/// A plot: a set of cells, not a rectangle, so roads, water and rock shape its edges.
#[derive(Clone, Debug)]
pub struct Lot {
    pub cells: BTreeSet<P>,
    pub taken: bool,
}

/// Smallest piece a split keeps; smaller scraps go back to the land.
const MIN_LOT: usize = 12;

fn components(cells: &BTreeSet<P>) -> Vec<BTreeSet<P>> {
    let mut left = cells.clone();
    let mut out = Vec::new();
    while let Some(&start) = left.iter().next() {
        left.remove(&start);
        let mut part = BTreeSet::from([start]);
        let mut q = vec![start];
        while let Some(p) = q.pop() {
            for s in SIDES {
                let n = add(p, s.d());
                if left.remove(&n) {
                    part.insert(n);
                    q.push(n);
                }
            }
        }
        out.push(part);
    }
    out
}

/// One Watabou cut: across the longest side, 30-70% along, the cut line left as an alley.
/// Returns the pieces and the alley's cells.
fn split_lot(cells: &BTreeSet<P>, rng: &mut Pcg64) -> (Vec<BTreeSet<P>>, Vec<P>) {
    let xs = cells.iter().map(|p| p.0);
    let ys = cells.iter().map(|p| p.1);
    let (x0, x1) = (xs.clone().min().unwrap_or(0), xs.max().unwrap_or(0));
    let (y0, y1) = (ys.clone().min().unwrap_or(0), ys.max().unwrap_or(0));
    let across_x = x1 - x0 >= y1 - y0;
    let (lo, hi) = if across_x { (x0, x1) } else { (y0, y1) };
    if hi - lo < 6 {
        return (vec![cells.clone()], Vec::new());
    }
    let c = lo + ((hi - lo) as f32 * rng.random_range(30..=70) as f32 / 100.0).round() as i32;
    let coord = |p: &P| if across_x { p.0 } else { p.1 };
    let a: BTreeSet<P> = cells.iter().copied().filter(|p| coord(p) < c).collect();
    let b: BTreeSet<P> = cells.iter().copied().filter(|p| coord(p) > c).collect();
    let alley = cells.iter().copied().filter(|p| coord(p) == c).collect();
    let parts = components(&a)
        .into_iter()
        .chain(components(&b))
        .filter(|l| l.len() >= MIN_LOT)
        .collect();
    (parts, alley)
}

/// The first lots: the land between the roads, less a one-tile verge (the setback), cut
/// until each is under a size re-rolled per cut, so lots never share one size.
fn initial_lots(land: &Land, rng: &mut Pcg64, lanes: &mut BTreeSet<P>) -> Vec<Lot> {
    let by_road = |p: P| n8(p).any(|q| matches!(land.at(q), Terrain::Road | Terrain::Entrance));
    let base: BTreeSet<P> = land
        .cells()
        .into_iter()
        .filter(|p| land.at(*p).buildable() && !by_road(*p))
        .collect();
    let mut todo = components(&base);
    let mut out = Vec::new();
    while let Some(l) = todo.pop() {
        let limit = 160.0 * 2f32.powf(2.0 * rng.random_range(0..100) as f32 / 100.0);
        if (l.len() as f32) <= limit {
            if l.len() >= MIN_LOT {
                out.push(l);
            }
            continue;
        }
        let (parts, alley) = split_lot(&l, rng);
        if parts.len() == 1 && parts[0].len() == l.len() {
            out.push(l);
        } else {
            lanes.extend(alley);
            todo.extend(parts);
        }
    }
    out.into_iter()
        .map(|cells| Lot {
            cells,
            taken: false,
        })
        .collect()
}

pub enum Look {
    Land(Terrain),
    Path,
    Garden,
    Building { forced: bool },
}

pub struct Camp {
    pub land: Land,
    pub placed: Vec<Placed>,
    pub seed: u64,
    /// The catalogue's keep-clear distances, set by whoever adds buildings.
    pub clear: BTreeMap<char, i32>,
    pub plan: Plan,
    pub lots: Vec<Lot>,
    /// The alleys left by every cut: frontage for the lots behind the road, never drawn;
    /// a path wears along one only where a door uses it.
    pub lanes: BTreeSet<P>,
    /// Each household lot's back: garden rows, coop, pen. Walkable, never occupied.
    pub gardens: BTreeMap<usize, BTreeMap<P, char>>,
    paths: Vec<bool>,
}

impl Camp {
    pub fn new(land: Land, seed: u64) -> Self {
        let n = land.t.len();
        Camp {
            land,
            placed: Vec::new(),
            seed,
            clear: BTreeMap::new(),
            plan: Plan::Free,
            lots: Vec::new(),
            lanes: BTreeSet::new(),
            gardens: BTreeMap::new(),
            paths: vec![false; n],
        }
    }

    pub fn planned(land: Land, seed: u64, plan: Plan) -> Self {
        let mut c = Camp::new(land, seed);
        c.plan = plan;
        if plan != Plan::Free {
            let mut rng = Pcg64::seed_from_u64(seed ^ 0x5EED_1075);
            let mut lanes = BTreeSet::new();
            c.lots = initial_lots(&c.land, &mut rng, &mut lanes);
            c.lanes = lanes;
        }
        c
    }

    /// Each cell's lot and whether it is taken, for the overlay and the export.
    pub fn lot_ids(&self) -> Vec<Option<(usize, bool)>> {
        let mut v = vec![None; self.land.t.len()];
        for (i, lot) in self.lots.iter().enumerate() {
            for p in &lot.cells {
                if self.land.inside(*p) {
                    v[self.land.idx(*p)] = Some((i, lot.taken));
                }
            }
        }
        v
    }

    fn occ(&self) -> Vec<bool> {
        let mut o = vec![false; self.land.t.len()];
        for pl in &self.placed {
            for p in pl.shape.cells.keys() {
                if self.land.inside(*p) {
                    o[self.land.idx(*p)] = true;
                }
            }
        }
        o
    }

    fn sources(&self, t: &Target) -> Vec<P> {
        let is = |want: Terrain| -> Vec<P> {
            self.land
                .cells()
                .into_iter()
                .filter(|p| self.land.at(*p) == want)
                .collect()
        };
        match t {
            Target::Water => is(Terrain::Water),
            Target::Rock => is(Terrain::Rock),
            Target::Entrance => is(Terrain::Entrance),
            Target::Road => {
                let mut v = is(Terrain::Road);
                v.extend(
                    self.land
                        .cells()
                        .into_iter()
                        .filter(|p| self.paths[self.land.idx(*p)]),
                );
                v
            }
            Target::Building(name) => self
                .placed
                .iter()
                .filter(|pl| &pl.def == name)
                .flat_map(|pl| pl.shape.cells.keys().copied())
                .collect(),
        }
    }

    /// Distance in steps (diagonals count one) from the nearest source, ignoring what is between.
    fn dist(&self, src: &[P]) -> Vec<i32> {
        let mut d = vec![i32::MAX / 4; self.land.t.len()];
        let mut q = VecDeque::new();
        for &p in src {
            if self.land.inside(p) {
                d[self.land.idx(p)] = 0;
                q.push_back(p);
            }
        }
        while let Some(p) = q.pop_front() {
            let dp = d[self.land.idx(p)];
            for n in n8(p) {
                if self.land.inside(n) && d[self.land.idx(n)] > dp + 1 {
                    d[self.land.idx(n)] = dp + 1;
                    q.push_back(n);
                }
            }
        }
        d
    }

    fn flood(&self, block: &[bool]) -> Vec<bool> {
        let mut seen = vec![false; self.land.t.len()];
        let mut q = VecDeque::new();
        for p in self.land.cells() {
            let i = self.land.idx(p);
            if self.land.at(p) == Terrain::Road && !block[i] {
                seen[i] = true;
                q.push_back(p);
            }
        }
        while let Some(p) = q.pop_front() {
            for s in SIDES {
                let n = add(p, s.d());
                if !self.land.inside(n) {
                    continue;
                }
                let i = self.land.idx(n);
                if !seen[i] && !block[i] && self.land.at(n).walkable() {
                    seen[i] = true;
                    q.push_back(n);
                }
            }
        }
        seen
    }

    /// The hard rules: on free ground, a lane from every other building, and every entrance and
    /// door still reached from the road.
    fn fits(&self, s: &Shape, occ: &[bool], must: &[P]) -> bool {
        for p in s.cells.keys() {
            if !self.land.inside(*p) || !self.land.at(*p).buildable() || occ[self.land.idx(*p)] {
                return false;
            }
            if n8(*p).any(|q| self.land.inside(q) && occ[self.land.idx(q)]) {
                return false;
            }
        }
        let o = s.door_out;
        if s.cells.contains_key(&o) || !self.land.at(o).walkable() || occ[self.land.idx(o)] {
            return false;
        }
        let mut block = occ.to_vec();
        for p in s.cells.keys() {
            block[self.land.idx(*p)] = true;
        }
        let reach = self.flood(&block);
        must.iter()
            .chain(std::iter::once(&o))
            .all(|p| !self.land.inside(*p) || reach[self.land.idx(*p)])
    }

    pub fn add(&mut self, def: &Def, at: Option<P>) -> String {
        let n = self.placed.len() as u64;
        let mut rng = Pcg64::seed_from_u64(
            self.seed
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(n * 7919 + 1),
        );
        let occ = self.occ();
        let mut dists: Vec<(Target, Vec<i32>)> = Vec::new();
        for t in def.extras.iter().filter_map(|e| e.near.as_ref()) {
            if !dists.iter().any(|d| &d.0 == t) {
                dists.push((t.clone(), self.dist(&self.sources(t))));
            }
        }
        let roads = self.sources(&Target::Road);
        let road_d = self.dist(&roads);
        let wants: Vec<(bool, Vec<i32>)> = def
            .wants
            .iter()
            .filter_map(|w| {
                let (near, t) = match w {
                    Want::Near(t) => (true, t),
                    Want::Away(t) => (false, t),
                };
                let s = self.sources(t);
                (!s.is_empty()).then(|| (near, self.dist(&s)))
            })
            .collect();
        let mut must = self.sources(&Target::Entrance);
        must.extend(self.placed.iter().map(|p| p.shape.door_out));
        if self.plan != Plan::Free && at.is_none() {
            // The lots plan changes the lots while it builds, so its context reads copies.
            let (land, clear) = (self.land.clone(), self.clear.clone());
            let ctx = Ctx {
                land: &land,
                occ: &occ,
                dists: &dists,
                clear: &clear,
                force: false,
            };
            let msg = self.add_on_lot(def, &mut rng, &ctx, &occ, &must, &roads, &road_d, &wants);
            self.repath();
            return msg;
        }
        let ctx = Ctx {
            land: &self.land,
            occ: &occ,
            dists: &dists,
            clear: &self.clear,
            force: false,
        };
        let tries = if at.is_some() { 150 } else { 500 };
        let mut best: Option<(f32, Shape)> = None;
        for _ in 0..tries {
            let origin = match at {
                Some(p) => (
                    p.0 - rng.random_range(0..def.w.1.max(3)),
                    p.1 - rng.random_range(0..def.h.1.max(3)),
                ),
                None => (
                    rng.random_range(0..self.land.w),
                    rng.random_range(0..self.land.h),
                ),
            };
            let centre = (origin.0 + def.w.0 / 2, origin.1 + def.h.0 / 2);
            let t = facing(def.door, toward(centre, &roads), &mut rng);
            let Some(shape) = build(def, &mut rng, origin, t, &ctx) else {
                continue;
            };
            if at.is_some_and(|p| !shape.cells.contains_key(&p)) || !self.fits(&shape, &occ, &must)
            {
                continue;
            }
            let near = |d: &[i32]| {
                shape
                    .cells
                    .keys()
                    .map(|p| d[self.land.idx(*p)])
                    .min()
                    .unwrap_or(0) as f32
            };
            let mut score = rng.random_range(0..300) as f32 / 100.0
                - 0.5 * road_d[self.land.idx(shape.door_out)] as f32;
            for (is_near, d) in &wants {
                let m = near(d);
                score += if *is_near { -2.0 * m } else { m.min(12.0) };
            }
            if best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, shape));
            }
        }
        let name = def.name.clone();
        let msg = match (best, at) {
            (Some((_, shape)), _) => {
                let msg = if shape.notes.is_empty() {
                    format!("{name}: placed")
                } else {
                    format!("{name}: placed; {}", shape.notes.join(", "))
                };
                self.placed.push(Placed {
                    def: name,
                    at,
                    shape,
                    forced: false,
                    lot: None,
                    household: None,
                });
                msg
            }
            (None, Some(p)) => {
                let fctx = Ctx { force: true, ..ctx };
                let origin = (p.0 - def.w.0 / 2, p.1 - def.h.0 / 2);
                match build(def, &mut rng, origin, Side::S, &fctx) {
                    Some(shape) => {
                        self.placed.push(Placed {
                            def: name.clone(),
                            at,
                            shape,
                            forced: true,
                            lot: None,
                            household: None,
                        });
                        format!(
                            "{name}: forced at {p:?}; it breaks a rule (overlap, lane or reach)"
                        )
                    }
                    None => format!("{name}: the core does not fit, even forced"),
                }
            }
            (None, None) => format!("{name}: no room anywhere"),
        };
        self.repath();
        msg
    }

    /// The lots plan: the best free lot that fronts a road or path, split down while it is
    /// much bigger than the building (less so far from the inn, so the camp is dense at its
    /// heart and loose at its edge), then the building fitted inside it.
    #[allow(clippy::too_many_arguments)]
    fn add_on_lot(
        &mut self,
        def: &Def,
        rng: &mut Pcg64,
        ctx: &Ctx,
        occ: &[bool],
        must: &[P],
        roads: &[P],
        road_d: &[i32],
        wants: &[(bool, Vec<i32>)],
    ) -> String {
        let land = &self.land;
        let inn = {
            let s = self.sources(&Target::Building("alehouse".into()));
            (!s.is_empty()).then(|| self.dist(&s))
        };
        let near = |cells: &BTreeSet<P>, d: &[i32]| {
            cells
                .iter()
                .map(|p| d[land.idx(*p)])
                .min()
                .unwrap_or(i32::MAX / 4)
        };
        let score = |cells: &BTreeSet<P>| {
            wants
                .iter()
                .map(|(is_near, d)| {
                    let m = near(cells, d) as f32;
                    if *is_near { -2.0 * m } else { m.min(12.0) }
                })
                .sum::<f32>()
        };
        let footprint = (def.w.1 * def.h.1) as f32;
        // A lot is usable if it fronts the road, a worn path or an alley: the alleys are
        // what let the camp grow back from the road once the frontage is gone.
        let mut lane_d = self.dist(&self.lanes.iter().copied().collect::<Vec<_>>());
        let mut rejected: Vec<usize> = Vec::new();
        for _ in 0..6 {
            let usable = |cells: &BTreeSet<P>, lane_d: &[i32]| {
                (near(cells, road_d) <= 2 || near(cells, lane_d) <= 1)
                    && cells.len() as f32 >= footprint * 0.8
            };
            let mut cand: Option<(f32, usize)> = None;
            for (i, lot) in self.lots.iter().enumerate() {
                if lot.taken || rejected.contains(&i) || !usable(&lot.cells, &lane_d) {
                    continue;
                }
                let s = score(&lot.cells) + rng.random_range(0..200) as f32 / 100.0;
                if cand.is_none_or(|c| s > c.0) {
                    cand = Some((s, i));
                }
            }
            let Some((_, i)) = cand else { break };
            let mut splits = 0;
            loop {
                let cells = &self.lots[i].cells;
                let far = inn.as_ref().map_or(10, |d| near(cells, d)) as f32;
                if cells.len() as f32 <= footprint * (2.0 + far / 8.0) {
                    break;
                }
                let (parts, alley) = split_lot(cells, rng);
                let mut with_alley = lane_d.clone();
                for p in &alley {
                    with_alley[land.idx(*p)] = 0;
                }
                let best = parts
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| usable(p, &with_alley))
                    .max_by(|a, b| score(a.1).total_cmp(&score(b.1)))
                    .map(|(j, _)| j);
                let Some(j) = best else { break };
                self.lanes.extend(alley);
                lane_d = self.dist(&self.lanes.iter().copied().collect::<Vec<_>>());
                let mut parts = parts;
                self.lots[i].cells = parts.swap_remove(j);
                self.lots.extend(parts.into_iter().map(|cells| Lot {
                    cells,
                    taken: false,
                }));
                splits += 1;
            }
            let cells = self.lots[i].cells.clone();
            let (x0, x1) = (
                cells.iter().map(|p| p.0).min().unwrap_or(0),
                cells.iter().map(|p| p.0).max().unwrap_or(0),
            );
            let (y0, y1) = (
                cells.iter().map(|p| p.1).min().unwrap_or(0),
                cells.iter().map(|p| p.1).max().unwrap_or(0),
            );
            let mut best: Option<(f32, Shape)> = None;
            for _ in 0..200 {
                let origin = (rng.random_range(x0..=x1), rng.random_range(y0..=y1));
                let centre = (origin.0 + def.w.0 / 2, origin.1 + def.h.0 / 2);
                let t = facing(def.door, toward(centre, roads), rng);
                let Some(shape) = build(def, rng, origin, t, ctx) else {
                    continue;
                };
                if !shape.cells.keys().all(|p| cells.contains(p)) || !self.fits(&shape, occ, must) {
                    continue;
                }
                let s = rng.random_range(0..200) as f32 / 100.0
                    - 1.0 * road_d[self.land.idx(shape.door_out)] as f32;
                if best.as_ref().is_none_or(|b| s > b.0) {
                    best = Some((s, shape));
                }
            }
            if let Some((_, shape)) = best {
                self.lots[i].taken = true;
                let notes = if shape.notes.is_empty() {
                    String::new()
                } else {
                    format!("; {}", shape.notes.join(", "))
                };
                self.placed.push(Placed {
                    def: def.name.clone(),
                    at: None,
                    shape,
                    forced: false,
                    lot: Some(i),
                    household: None,
                });
                return format!("{}: placed on lot {i} ({splits} splits){notes}", def.name);
            }
            rejected.push(i);
        }
        format!("{}: no lot fits", def.name)
    }

    /// The homes plan: one lot for a household's buildings, the front hugging the street,
    /// the rest behind it and leaning on it (shared walls), the back filled to the lot's edge.
    pub fn add_household(&mut self, hh: &Household, defs: &[Def]) -> String {
        let bs: Vec<&Def> = hh
            .buildings
            .iter()
            .filter_map(|n| defs.iter().find(|d| &d.name == n))
            .collect();
        if bs.is_empty() {
            return format!("{}: no buildings", hh.name);
        }
        let n = self.placed.len() as u64;
        let mut rng = Pcg64::seed_from_u64(
            self.seed
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(n * 7919 + 17),
        );
        let land = self.land.clone();
        let clear = self.clear.clone();
        let mut dists: Vec<(Target, Vec<i32>)> = Vec::new();
        for t in bs
            .iter()
            .flat_map(|d| d.extras.iter().filter_map(|e| e.near.as_ref()))
        {
            if !dists.iter().any(|d| &d.0 == t) {
                dists.push((t.clone(), self.dist(&self.sources(t))));
            }
        }
        let roads = self.sources(&Target::Road);
        let road_d = self.dist(&roads);
        let wants: Vec<(bool, Vec<i32>)> = hh
            .wants
            .iter()
            .filter_map(|w| {
                let (near, t) = match w {
                    Want::Near(t) => (true, t),
                    Want::Away(t) => (false, t),
                };
                let s = self.sources(t);
                (!s.is_empty()).then(|| (near, self.dist(&s)))
            })
            .collect();
        let inn = {
            let s = self.sources(&Target::Building("alehouse".into()));
            (!s.is_empty()).then(|| self.dist(&s))
        };
        let near = |cells: &BTreeSet<P>, d: &[i32]| {
            cells
                .iter()
                .map(|p| d[land.idx(*p)])
                .min()
                .unwrap_or(i32::MAX / 4)
        };
        let score = |cells: &BTreeSet<P>| {
            wants
                .iter()
                .map(|(is_near, d)| {
                    let m = near(cells, d) as f32;
                    if *is_near { -2.0 * m } else { m.min(12.0) }
                })
                .sum::<f32>()
        };
        let built: f32 = bs.iter().map(|d| (d.w.1 * d.h.1) as f32).sum();
        let footprint = built + if hh.back.is_empty() { 0.0 } else { 16.0 };
        let mut lane_d = self.dist(&self.lanes.iter().copied().collect::<Vec<_>>());
        let mut rejected: Vec<usize> = Vec::new();
        for _ in 0..8 {
            let usable = |cells: &BTreeSet<P>, lane_d: &[i32]| {
                (near(cells, &road_d) <= 2 || near(cells, lane_d) <= 1)
                    && cells.len() as f32 >= footprint
            };
            let mut cand: Option<(f32, usize)> = None;
            for (i, lot) in self.lots.iter().enumerate() {
                if lot.taken || rejected.contains(&i) || !usable(&lot.cells, &lane_d) {
                    continue;
                }
                let s = score(&lot.cells) + rng.random_range(0..200) as f32 / 100.0;
                if cand.is_none_or(|c| s > c.0) {
                    cand = Some((s, i));
                }
            }
            let Some((_, i)) = cand else { break };
            loop {
                let cells = &self.lots[i].cells;
                let far = inn.as_ref().map_or(10, |d| near(cells, d)) as f32;
                if cells.len() as f32 <= footprint * (1.3 + far / 10.0) {
                    break;
                }
                let (parts, alley) = split_lot(cells, &mut rng);
                let mut with_alley = lane_d.clone();
                for p in &alley {
                    with_alley[land.idx(*p)] = 0;
                }
                let best = parts
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| usable(p, &with_alley))
                    .max_by(|a, b| score(a.1).total_cmp(&score(b.1)))
                    .map(|(j, _)| j);
                let Some(j) = best else { break };
                self.lanes.extend(alley);
                lane_d = self.dist(&self.lanes.iter().copied().collect::<Vec<_>>());
                let mut parts = parts;
                self.lots[i].cells = parts.swap_remove(j);
                self.lots.extend(parts.into_iter().map(|cells| Lot {
                    cells,
                    taken: false,
                }));
            }
            let cells = self.lots[i].cells.clone();
            let found = self.fit_household(
                &bs, &cells, &land, &clear, &dists, &roads, &road_d, &mut rng,
            );
            let Some(shapes) = found else {
                rejected.push(i);
                continue;
            };
            let mut shared = 0;
            let mut seen: BTreeSet<P> = BTreeSet::new();
            for (def, shape) in bs.iter().zip(shapes) {
                for (p, c) in &shape.cells {
                    if *c == '#' && !seen.insert(*p) {
                        shared += 1;
                    }
                }
                self.placed.push(Placed {
                    def: def.name.clone(),
                    at: None,
                    shape,
                    forced: false,
                    lot: Some(i),
                    household: Some(hh.name.clone()),
                });
            }
            self.lots[i].taken = true;
            self.lay_back(i, &hh.back, &road_d);
            self.repath();
            let names: Vec<&str> = bs.iter().map(|d| d.name.as_str()).collect();
            return format!(
                "{}: placed on lot {i} ({}; {shared} wall tiles shared)",
                hh.name,
                names.join(", ")
            );
        }
        format!("{}: no lot fits the household", hh.name)
    }

    /// Fits a household's buildings into one lot in order; None if any does not fit.
    #[allow(clippy::too_many_arguments)]
    fn fit_household(
        &self,
        bs: &[&Def],
        cells: &BTreeSet<P>,
        land: &Land,
        clear: &BTreeMap<char, i32>,
        dists: &[(Target, Vec<i32>)],
        roads: &[P],
        road_d: &[i32],
        rng: &mut Pcg64,
    ) -> Option<Vec<Shape>> {
        let mut occ = self.occ();
        let mut must = self.sources(&Target::Entrance);
        must.extend(self.placed.iter().map(|p| p.shape.door_out));
        let x0 = cells.iter().map(|p| p.0).min()?;
        let x1 = cells.iter().map(|p| p.0).max()?;
        let y0 = cells.iter().map(|p| p.1).min()?;
        let y1 = cells.iter().map(|p| p.1).max()?;
        let mut own: BTreeMap<P, char> = BTreeMap::new();
        let mut shapes = Vec::new();
        for (k, def) in bs.iter().enumerate() {
            let ctx = Ctx {
                land,
                occ: &occ,
                dists,
                clear,
                force: false,
            };
            let mut best: Option<(f32, Shape)> = None;
            for _ in 0..250 {
                let origin = (rng.random_range(x0..=x1), rng.random_range(y0..=y1));
                let centre = (origin.0 + def.w.0 / 2, origin.1 + def.h.0 / 2);
                let t = facing(def.door, toward(centre, roads), rng);
                let Some(shape) = build(def, rng, origin, t, &ctx) else {
                    continue;
                };
                if !shape.cells.keys().all(|p| cells.contains(p))
                    || !self.fits_with(&shape, &occ, &must, &own)
                {
                    continue;
                }
                let s = if k == 0 {
                    // The front hugs the street.
                    -3.0 * road_d[land.idx(shape.door_out)] as f32
                } else {
                    // The rest lean on what is built, behind it.
                    let shared = shape
                        .cells
                        .iter()
                        .filter(|(p, c)| **c == '#' && own.get(p) == Some(&'#'))
                        .count() as f32;
                    let gap = shape
                        .cells
                        .keys()
                        .map(|p| {
                            own.keys()
                                .map(|q| (p.0 - q.0).abs().max((p.1 - q.1).abs()))
                                .min()
                                .unwrap_or(0)
                        })
                        .min()
                        .unwrap_or(0) as f32;
                    let behind = shape
                        .cells
                        .keys()
                        .map(|p| road_d[land.idx(*p)])
                        .min()
                        .unwrap_or(0) as f32;
                    2.0 * shared.min(6.0) - 2.0 * gap + 0.5 * behind
                } + rng.random_range(0..100) as f32 / 100.0;
                if best.as_ref().is_none_or(|b| s > b.0) {
                    best = Some((s, shape));
                }
            }
            let (_, shape) = best?;
            for p in shape.cells.keys() {
                occ[land.idx(*p)] = true;
            }
            must.push(shape.door_out);
            own.extend(shape.cells.iter().map(|(p, c)| (*p, *c)));
            shapes.push(shape);
        }
        Some(shapes)
    }

    /// `fits`, except a building may lean on its own household's: walls overlap into one
    /// shared wall, and the one-tile gap is waived between them.
    fn fits_with(&self, s: &Shape, occ: &[bool], must: &[P], own: &BTreeMap<P, char>) -> bool {
        for (p, c) in &s.cells {
            if !self.land.inside(*p) || !self.land.at(*p).buildable() {
                return false;
            }
            let shared = *c == '#' && own.get(p) == Some(&'#');
            if occ[self.land.idx(*p)] && !shared {
                return false;
            }
            if n8(*p).any(|q| self.land.inside(q) && occ[self.land.idx(q)] && !own.contains_key(&q))
            {
                return false;
            }
        }
        let o = s.door_out;
        if s.cells.contains_key(&o) || !self.land.at(o).walkable() || occ[self.land.idx(o)] {
            return false;
        }
        let mut block = occ.to_vec();
        for p in s.cells.keys() {
            block[self.land.idx(*p)] = true;
        }
        let reach = self.flood(&block);
        must.iter()
            .chain(std::iter::once(&o))
            .all(|p| !self.land.inside(*p) || reach[self.land.idx(*p)])
    }

    /// The back of a household's lot: pen and coop at the far end, garden rows over the rest,
    /// a walking verge left round every building.
    fn lay_back(&mut self, i: usize, back: &[Back], road_d: &[i32]) {
        let occ = self.occ();
        let land = &self.land;
        let Some(lot) = self.lots.get(i) else { return };
        let mut free: Vec<P> = lot
            .cells
            .iter()
            .copied()
            .filter(|p| {
                !occ[land.idx(*p)]
                    && !n8(*p).any(|q| land.inside(q) && occ[land.idx(q)])
                    && road_d[land.idx(*p)] > 2
                    && land.at(*p).buildable()
            })
            .collect();
        free.sort_by_key(|p| std::cmp::Reverse(road_d[land.idx(*p)]));
        let set: BTreeSet<P> = free.iter().copied().collect();
        let xs = lot.cells.iter().map(|p| p.0);
        let ys = lot.cells.iter().map(|p| p.1);
        let wide = xs.clone().max().unwrap_or(0) - xs.min().unwrap_or(0)
            >= ys.clone().max().unwrap_or(0) - ys.min().unwrap_or(0);
        let mut g: BTreeMap<P, char> = BTreeMap::new();
        let mut order: Vec<Back> = back.to_vec();
        order.sort_by_key(|b| *b == Back::Garden);
        for b in order {
            match b {
                Back::Pen => {
                    let mut best: Option<(i32, i32, i32, i32, i32)> = None;
                    for &p in &free {
                        for (w, h) in [(4, 3), (3, 4)] {
                            let ok = rect(p.0, p.1, w, h)
                                .all(|q| set.contains(&q) && !g.contains_key(&q));
                            if !ok {
                                continue;
                            }
                            let d = rect(p.0, p.1, w, h)
                                .map(|q| road_d[land.idx(q)])
                                .min()
                                .unwrap_or(0);
                            if best.is_none_or(|b| d > b.0) {
                                best = Some((d, p.0, p.1, w, h));
                            }
                        }
                    }
                    if let Some((_, x, y, w, h)) = best {
                        for q in rect(x, y, w, h) {
                            let edge = q.0 == x || q.0 == x + w - 1 || q.1 == y || q.1 == y + h - 1;
                            g.insert(q, if edge { ':' } else { ',' });
                        }
                    }
                }
                Back::Coop => {
                    if let Some(&p) = free.iter().find(|p| !g.contains_key(p)) {
                        g.insert(p, 'c');
                        let q = if wide { (p.0 + 1, p.1) } else { (p.0, p.1 + 1) };
                        if set.contains(&q) && !g.contains_key(&q) {
                            g.insert(q, 'c');
                        }
                    }
                }
                Back::Garden => {
                    for &p in &free {
                        if g.contains_key(&p) {
                            continue;
                        }
                        let row = if wide { p.1 } else { p.0 };
                        g.insert(p, if row.rem_euclid(2) == 0 { 'v' } else { '.' });
                    }
                }
            }
        }
        self.gardens.insert(i, g);
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.placed.len() {
            // A ruin keeps its lot: freed once nobody of its household stands, never merged back.
            let lot = self.placed[i].lot;
            self.placed.remove(i);
            if let Some(l) = lot
                && !self.placed.iter().any(|p| p.lot == Some(l))
            {
                if let Some(x) = self.lots.get_mut(l) {
                    x.taken = false;
                }
                self.gardens.remove(&l);
            }
            self.repath();
        }
    }

    /// Paths wear from each door to the nearest road or path, in the order buildings came.
    fn repath(&mut self) {
        let occ = self.occ();
        let n = self.land.t.len();
        let mut paths = vec![false; n];
        for pl in &self.placed {
            let start = pl.shape.door_out;
            if !self.land.inside(start) {
                continue;
            }
            let mut prev = vec![usize::MAX; n];
            let mut seen = vec![false; n];
            let mut q = VecDeque::from([start]);
            seen[self.land.idx(start)] = true;
            let mut goal = None;
            while let Some(p) = q.pop_front() {
                let i = self.land.idx(p);
                let t = self.land.at(p);
                if t == Terrain::Road || t == Terrain::Entrance || paths[i] {
                    goal = Some(i);
                    break;
                }
                for s in SIDES {
                    let m = add(p, s.d());
                    if !self.land.inside(m) {
                        continue;
                    }
                    let j = self.land.idx(m);
                    if !seen[j] && !occ[j] && self.land.at(m).walkable() {
                        seen[j] = true;
                        prev[j] = i;
                        q.push_back(m);
                    }
                }
            }
            let mut i = goal.unwrap_or(usize::MAX);
            while i != usize::MAX {
                if self.land.t[i].buildable() {
                    paths[i] = true;
                }
                i = prev[i];
            }
        }
        self.paths = paths;
    }

    pub fn grid(&self) -> Vec<(char, Look)> {
        let mut g: Vec<(char, Look)> = self
            .land
            .t
            .iter()
            .enumerate()
            .map(|(i, t)| {
                if self.paths[i] {
                    return (',', Look::Path);
                }
                let c = match t {
                    Terrain::Rock => '#',
                    Terrain::Grass => '"',
                    Terrain::Ground => '.',
                    Terrain::Road => '=',
                    Terrain::Water => '~',
                    Terrain::Entrance => '>',
                    Terrain::Tree => 'T',
                };
                (c, Look::Land(*t))
            })
            .collect();
        for garden in self.gardens.values() {
            for (p, c) in garden {
                if self.land.inside(*p) && !self.paths[self.land.idx(*p)] {
                    g[self.land.idx(*p)] = (*c, Look::Garden);
                }
            }
        }
        for pl in &self.placed {
            for (p, c) in &pl.shape.cells {
                if self.land.inside(*p) {
                    g[self.land.idx(*p)] = (*c, Look::Building { forced: pl.forced });
                }
            }
        }
        g
    }
}

fn toward(c: P, roads: &[P]) -> Side {
    let Some(r) = roads
        .iter()
        .min_by_key(|r| (r.0 - c.0).abs().max((r.1 - c.1).abs()))
    else {
        return Side::S;
    };
    let (dx, dy) = (r.0 - c.0, r.1 - c.1);
    if dx.abs() > dy.abs() {
        if dx > 0 { Side::E } else { Side::W }
    } else if dy > 0 {
        Side::S
    } else {
        Side::N
    }
}
