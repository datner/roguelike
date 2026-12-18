//! The catalogue's model, the land and the generator. Throwaway: camplab is a proof of concept.

use std::collections::{BTreeMap, VecDeque};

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Inside(char),
    Outside(char),
    Yard,
    Trough,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Extra {
    pub kind: Kind,
    #[serde(default = "one")]
    pub count: (u32, u32),
    #[serde(default = "hundred")]
    pub chance: u32,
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

    fn buildable(self) -> bool {
        matches!(self, Terrain::Grass | Terrain::Ground)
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
        let mut rng = Pcg64::seed_from_u64(seed);
        let mut l = Land::new(80, 30);
        for i in 0..l.t.len() {
            if rng.random_range(0..100) < 35 {
                l.t[i] = Terrain::Ground;
            }
        }
        let (w, h) = (l.w, l.h);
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
        for _ in 0..70 {
            let p = (rng.random_range(0..w), rng.random_range(0..h));
            if l.at(p).buildable() {
                l.set(p, Terrain::Tree);
            }
        }
        let c = (
            rng.random_range(28..48) as f32,
            rng.random_range(14..20) as f32,
        );
        let r = (rng.random_range(4..8) as f32, rng.random_range(2..4) as f32);
        for p in l.cells() {
            let (dx, dy) = ((p.0 as f32 - c.0) / r.0, (p.1 as f32 - c.1) / r.1);
            let edge = 1.0 + rng.random_range(-15..15) as f32 / 100.0;
            if dx * dx + dy * dy <= edge && l.at(p) != Terrain::Rock {
                l.set(p, Terrain::Water);
            }
        }
        let road_y = rng.random_range(10..20);
        let hub = (rng.random_range(30..45), road_y);
        carve(&mut l, (0, road_y), hub, &mut rng);
        for x in [rng.random_range(12..30), rng.random_range(48..68)] {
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
            } else if (p.0 * 7 + p.1 * 13) % 5 == 0 {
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
    for _ in 0..400 {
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
    water: &'a [i32],
    force: bool,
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
    let mut seen = vec![start];
    let mut q = VecDeque::from([start]);
    while let Some(p) = q.pop_front() {
        for s in SIDES {
            let n = add(p, s.d());
            if b.get(&n) == Some(&'.') && !seen.contains(&n) {
                seen.push(n);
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

    if def.open_side {
        let mut opts: Vec<Vec<P>> = Vec::new();
        for s in SIDES {
            if s == dside {
                continue;
            }
            let cs: Vec<P> = b
                .iter()
                .filter(|(p, c)| {
                    **c == '#' && b.get(&sub(**p, s.d())) == Some(&'.') && !inside(&add(**p, s.d()))
                })
                .map(|(p, _)| *p)
                .collect();
            if cs.len() >= 2 {
                opts.push(cs);
            }
        }
        if opts.is_empty() {
            notes.push("no side to leave open".to_string());
        } else {
            let i = rng.random_range(0..opts.len());
            for p in &opts[i] {
                b.insert(*p, '\'');
            }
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
                        if SIDES
                            .iter()
                            .any(|s| matches!(b.get(&add(p, s.d())), Some('#') | Some('\'')))
                        {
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

    for e in &def.extras {
        let Kind::Inside(c) = e.kind else { continue };
        if rng.random_range(0..100) >= e.chance {
            continue;
        }
        let n = rng.random_range(e.count.0..=e.count.1.max(e.count.0));
        for _ in 0..n {
            let cands: Vec<P> = b
                .iter()
                .filter(|(p, c)| {
                    **c == '.'
                        && **p != door_in
                        && !reserved.contains(p)
                        && SIDES.iter().any(|s| b.get(&add(**p, s.d())) == Some(&'#'))
                })
                .map(|(p, _)| *p)
                .collect();
            let mut placed = false;
            for _ in 0..8 {
                let Some(p) = pick(rng, &cands) else { break };
                b.insert(p, c);
                if reachable(&b, door_in) {
                    placed = true;
                    break;
                }
                b.insert(p, '.');
            }
            if !placed {
                notes.push(format!("no room inside for '{c}'"));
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
        if matches!(e.kind, Kind::Inside(_)) || rng.random_range(0..100) >= e.chance {
            continue;
        }
        match e.kind {
            Kind::Inside(_) => {}
            Kind::Outside(c) => {
                let n = rng.random_range(e.count.0..=e.count.1.max(e.count.0));
                for _ in 0..n {
                    let cands: Vec<P> = ring
                        .iter()
                        .copied()
                        .filter(|p| !blocked(*p, &out))
                        .collect();
                    match pick(rng, &cands) {
                        Some(p) => {
                            out.insert(p, c);
                        }
                        None => {
                            notes.push(format!("no room outside for '{c}'"));
                            break;
                        }
                    }
                }
            }
            Kind::Trough => {
                let mut best: Option<(i32, P, P)> = None;
                for &q in &ring {
                    for d in [(1, 0), (0, 1)] {
                        let r = add(q, d);
                        if blocked(q, &out) || blocked(r, &out) {
                            continue;
                        }
                        let dist = ctx.water[ctx.land.idx(q)];
                        if best.is_none_or(|b| dist < b.0) {
                            best = Some((dist, q, r));
                        }
                    }
                }
                match best {
                    Some((_, q, r)) => {
                        out.insert(q, '~');
                        out.insert(r, '~');
                    }
                    None => notes.push("no room for the trough".to_string()),
                }
            }
            Kind::Yard => {
                let depth = rng.random_range(3..=4);
                let mut sides: Vec<Side> = SIDES.iter().copied().filter(|s| *s != dside).collect();
                let turn = rng.random_range(0..sides.len());
                sides.rotate_left(turn);
                let mut done = false;
                for s in sides {
                    let (rx0, ry0, rx1, ry1) = match s {
                        Side::N => (x0, y0 - depth, x1, y0 - 1),
                        Side::S => (x0, y1 + 1, x1, y1 + depth),
                        Side::W => (x0 - depth, y0, x0 - 1, y1),
                        Side::E => (x1 + 1, y0, x1 + depth, y1),
                    };
                    let cells: Vec<P> = rect(rx0, ry0, rx1 - rx0 + 1, ry1 - ry0 + 1)
                        .filter(|p| !inside(p))
                        .collect();
                    if cells.iter().any(|p| blocked(*p, &out)) {
                        continue;
                    }
                    let gate = match s {
                        Side::N => ((rx0 + rx1) / 2, ry0),
                        Side::S => ((rx0 + rx1) / 2, ry1),
                        Side::W => (rx0, (ry0 + ry1) / 2),
                        Side::E => (rx1, (ry0 + ry1) / 2),
                    };
                    if !ctx.walk(add(gate, s.d())) {
                        continue;
                    }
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
                    done = true;
                    break;
                }
                if !done {
                    notes.push("no room for a yard".to_string());
                }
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
}

pub enum Look {
    Land(Terrain),
    Path,
    Building { forced: bool },
}

pub struct Camp {
    pub land: Land,
    pub placed: Vec<Placed>,
    pub seed: u64,
    paths: Vec<bool>,
}

impl Camp {
    pub fn new(land: Land, seed: u64) -> Self {
        let n = land.t.len();
        Camp {
            land,
            placed: Vec::new(),
            seed,
            paths: vec![false; n],
        }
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
        let water = self.dist(&self.sources(&Target::Water));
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
        let ctx = Ctx {
            land: &self.land,
            occ: &occ,
            water: &water,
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
            let Some(shape) = build(def, &mut rng, origin, toward(centre, &roads), &ctx) else {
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

    pub fn remove(&mut self, i: usize) {
        if i < self.placed.len() {
            self.placed.remove(i);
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
                    Terrain::Ground | Terrain::Road => '.',
                    Terrain::Water => '~',
                    Terrain::Entrance => '>',
                    Terrain::Tree => 'T',
                };
                (c, Look::Land(*t))
            })
            .collect();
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
