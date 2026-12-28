//! Placing a household (docs/specs/camp-generation.md, Placing a household): the one entry
//! prosperity calls when a newcomer comes, `settle`. A household takes one lot: candidate lots
//! scored by its wants, the chosen one split to size, the front building fitted by enumerating
//! every position on the lot's frontage, each further building leaning on one already placed,
//! then its back and its paths, then every check. A failed lot is dropped whole and the next is
//! tried; after eight the household waits. Nothing is forced and nothing is half placed.

use std::collections::VecDeque;

use rand::RngExt;
use rand_pcg::Pcg64;

use super::building::{Building, Feature, Household, Target, Want, settlement};
use super::furnish::{Clearance, furnish};
use super::layout::{BackTile, HouseholdId, Settled, ShellTile};
use super::shell::{Cell, Footprint, Ground, Shell, Side, Wing, add, chebyshev, n4, raise};
use super::{Camp, CampLayout, CellSet, LotId, back, check, lots, wear};
use crate::base::blueprints::Blueprints;
use crate::map::{Terrain, Tile};
#[cfg(test)]
use crate::testkit;

/// Lots tried before the household waits a cycle.
const LOTS: usize = 8;
/// Candidate shells enumerated per building: the frame budget of a placement.
const CAP: usize = 4096;
/// Best candidates raised and furnished per building before the lot is given up.
const TRIES: usize = 24;

/// The weights that choose among valid buildings, for camplab's sliders. The defaults are the
/// shipped ones; nothing in the game sets them, so a camp stays a function of its seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tuning {
    /// Valid buildings raised per building before the best is kept (1 keeps the first).
    pub best_of: usize,
    /// Per road cell within 4 of the door, up to 8: a door that opens toward the road.
    pub road: i64,
    /// Per furnished floor cell.
    pub furnished: i64,
    /// Per tile a plan runs past two to one.
    pub long: i64,
    /// A front building's bonus for a door on the road itself rather than a lot's inner lane.
    pub front_road: i64,
    /// Percent of a candidate's placement score (frontage, wants) kept when valid buildings are
    /// compared: 0 lets the weights above decide alone.
    pub placement: i64,
    /// Candidates raised before giving up, best placement first.
    pub tries: usize,
}

impl Tuning {
    pub const SHIPPED: Self = Self {
        best_of: 4,
        road: 6,
        furnished: 2,
        long: 16,
        front_road: 200,
        placement: 100,
        tries: TRIES,
    };
}

thread_local! {
    static TUNING: std::cell::Cell<Tuning> = const { std::cell::Cell::new(Tuning::SHIPPED) };
}

/// Sets this thread's weights; camplab calls it before growing.
pub fn set_tuning(tuning: Tuning) {
    TUNING.with(|t| t.set(tuning));
}

fn tuning() -> Tuning {
    TUNING.with(std::cell::Cell::get)
}
/// Cells of back a household with one needs beyond its buildings.
const BACK: usize = 16;

/// Why a household could not settle: a note per lot tried, for camplab and a debug view. The
/// household waits and tries again next cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub notes: Vec<String>,
}

fn refused(why: impl Into<String>) -> Refusal {
    Refusal {
        notes: vec![why.into()],
    }
}

/// The id the next household to settle takes, which seeds its stream (`camp::seed`). A site's
/// household holds its id already.
pub fn next_id(layout: &CampLayout) -> HouseholdId {
    layout
        .households
        .iter()
        .chain(layout.sites.iter().map(|site| &site.settled))
        .map(|settled| settled.id + 1)
        .max()
        .unwrap_or(0)
}

/// Settles `household` on `layout` grown on `camp`, drawing from `rng` (seeded for this household
/// by `camp::seed` with `next_id`): the layout with it kept, or why it must wait. A fresh camp is
/// cut into lots first. `content` holds the buildings and their furniture.
pub fn settle(
    layout: &CampLayout,
    camp: &Camp,
    content: &Blueprints,
    household: &Household,
    rng: &mut Pcg64,
) -> Result<CampLayout, Refusal> {
    let catalogue = settlement(content);
    let buildings = household
        .buildings
        .iter()
        .map(|id| {
            catalogue
                .buildings
                .get(id)
                .ok_or_else(|| refused(format!("no building {id:?}")))
        })
        .collect::<Result<Vec<&Building>, Refusal>>()?;
    if buildings.is_empty() {
        return Err(refused("a household with no building"));
    }
    if household.once && layout.households.iter().any(|s| s.kind == household.id) {
        return Err(refused(format!("{} has settled already", household.id)));
    }
    let mut start = layout.clone();
    if start.lots.is_empty() {
        lots::first_cut(camp, &mut start, lots::least_footprint(catalogue), rng);
    }
    if household.lasting {
        return settle_held(start, camp, content, household, &buildings, rng);
    }
    let need = buildings
        .iter()
        .map(|b| usize::try_from(b.size.w.1 * b.size.h.1).unwrap_or(0))
        .sum::<usize>()
        + if household.back.is_empty() { 0 } else { BACK };
    let terrain = start.lay(&camp.map);
    let wants = Wants::of(camp, &start, &terrain, &household.wants);
    let mut candidates: Vec<(i64, LotId)> = start
        .lots
        .iter()
        .enumerate()
        .filter(|(_, lot)| lot.taken.is_none() && lot.cells.len() >= need)
        .filter(|(_, lot)| !lots::fronting(camp, &start, &lot.cells).is_empty())
        .map(|(id, lot)| {
            let best = lot.cells.iter().map(|at| wants.score(at)).max();
            let crossed = lots::crossing(camp, &start, &lot.cells);
            (best.unwrap_or(0) + crossed + rng.random_range(0..4i64), id)
        })
        .collect();
    candidates.sort_by_key(|&(score, id)| (std::cmp::Reverse(score), id));
    if candidates.is_empty() {
        return Err(refused("no free lot fronts a way and holds the household"));
    }
    let id = next_id(&start);
    let mut notes = Vec::new();
    for &(_, chosen) in candidates.iter().take(LOTS) {
        let mut trial = start.clone();
        let lot = lots::split(
            camp,
            &mut trial,
            chosen,
            need,
            lots::least_footprint(catalogue),
            rng,
        );
        let placing = Placing {
            camp,
            content,
            household,
            buildings: &buildings,
            wants: &wants,
            id,
            lot,
        };
        match placing.place(&mut trial, rng) {
            Ok(()) => return Ok(trial),
            Err(why) => notes.push(format!("lot {lot}: {why}")),
        }
    }
    Err(Refusal { notes })
}

/// A distance map per want, computed once per placement.
struct Wants {
    width: i32,
    /// Near (true) or away, and each cell's walking distance from the target.
    maps: Vec<(bool, Vec<i32>)>,
}

/// Distances beyond this read as far: a want never outweighs everything else.
const FAR: i32 = 80;

impl Wants {
    fn of(camp: &Camp, layout: &CampLayout, terrain: &Terrain, wants: &[Want]) -> Self {
        let maps = wants
            .iter()
            .map(|want| {
                let (near, target) = match want {
                    Want::Near(target) => (true, target),
                    Want::Away(target) => (false, target),
                };
                (near, distances(terrain, &sources(camp, layout, target)))
            })
            .collect();
        Self {
            width: terrain.width,
            maps,
        }
    }

    /// How well `at` meets the wants: nearer what is wanted near, farther from what is not.
    fn score(&self, (x, y): Cell) -> i64 {
        let Ok(i) = usize::try_from(y * self.width + x) else {
            return 0;
        };
        self.maps
            .iter()
            .filter_map(|(near, map)| {
                let d = i64::from((*map.get(i)?).min(FAR));
                Some(if *near { -d } else { d })
            })
            .sum()
    }
}

/// The cells a want's target stands on.
fn sources(camp: &Camp, layout: &CampLayout, target: &Target) -> Vec<Cell> {
    let map = &camp.map;
    let tiles = |tile: Tile| -> Vec<Cell> {
        (0..map.height)
            .flat_map(|y| (0..map.width).map(move |x| (x, y)))
            .filter(|&(x, y)| map.get(x, y) == Some(&tile))
            .collect()
    };
    match target {
        Target::Feature(Feature::Water) => tiles(Tile::DeepWater),
        Target::Feature(Feature::Rock) => tiles(Tile::Wall),
        Target::Feature(Feature::Road) => camp.road.iter().collect(),
        Target::Feature(Feature::Entrance) => camp.entrances.iter().map(|&(at, _)| at).collect(),
        Target::Household(kind) => layout
            .households
            .iter()
            .filter(|settled| &settled.kind == kind)
            .flat_map(|settled| &settled.buildings)
            .flat_map(|building| building.tiles.iter().map(|&(at, _)| at))
            .collect(),
    }
}

/// Walking distance from the nearest of `sources` to every cell; `FAR` where none reaches.
fn distances(terrain: &Terrain, sources: &[Cell]) -> Vec<i32> {
    let width = terrain.width;
    let index = |(x, y): Cell| {
        (x >= 0 && y >= 0 && x < width && y < terrain.height)
            .then(|| usize::try_from(y * width + x).ok())
            .flatten()
    };
    let mut dist = vec![FAR; usize::try_from(width * terrain.height).unwrap_or(0)];
    let mut open = VecDeque::new();
    for &at in sources {
        if let Some(d) = index(at).and_then(|i| dist.get_mut(i)) {
            *d = 0;
            open.push_back(at);
        }
    }
    let mut steps = 0usize;
    while let Some(here) = open.pop_front() {
        steps += 1;
        if steps > crate::MAX_ITERATIONS {
            break;
        }
        let next_d = index(here)
            .and_then(|i| dist.get(i))
            .copied()
            .unwrap_or(FAR)
            + 1;
        if next_d >= FAR {
            continue;
        }
        for next in n4(here) {
            if !Tile::is_open(terrain.get(next.0, next.1)) {
                continue;
            }
            if let Some(d) = index(next).and_then(|i| dist.get_mut(i))
                && *d > next_d
            {
                *d = next_d;
                open.push_back(next);
            }
        }
    }
    dist
}

/// How far from the street `at` lies: larger is deeper into the lot.
fn depth(street: Side, at: Cell) -> i32 {
    let (dx, dy) = street.step();
    -(at.0 * dx + at.1 * dy)
}

/// The middle of a footprint's main rectangle.
fn middle(footprint: &Footprint) -> Cell {
    let main = footprint.main;
    (main.x + main.w / 2, main.y + main.h / 2)
}

/// How far a shell's proportions run past two to one: a long thin house is not how anyone
/// builds, whatever the frontage it would take.
fn long(width: i32, depth: i32) -> i64 {
    let (long, short) = (width.max(depth), width.min(depth));
    i64::from((long - short * 2).max(0))
}

/// Every size in `building`'s ranges with each wing it may take: none, or one at either end
/// (both mirrorings) when its chance comes up this placement.
fn shapes(building: &Building, rng: &mut Pcg64) -> Vec<(i32, i32, Option<Wing>)> {
    let winged = rng.random_range(0..100u8) < building.wing;
    let span = |(lo, hi): (u32, u32)| {
        let lo = i32::try_from(lo).unwrap_or(4);
        lo..=i32::try_from(hi).unwrap_or(lo).max(lo)
    };
    let mut out = Vec::new();
    for width in span(building.size.w) {
        for depth in span(building.size.h) {
            out.push((width, depth, None));
            if winged && width - 2 >= 4 {
                for right in [false, true] {
                    let wing = Wing {
                        width: width - 2,
                        depth: 3,
                        right,
                    };
                    out.push((width, depth, Some(wing)));
                }
            }
        }
    }
    out
}

/// One household being placed on one lot.
struct Placing<'a> {
    camp: &'a Camp,
    content: &'a Blueprints,
    household: &'a Household,
    buildings: &'a [&'a Building],
    wants: &'a Wants,
    id: HouseholdId,
    lot: LotId,
}

/// The land a household's buildings are raised on: the site with everything already standing
/// shut to it (another household's cells as chasm, never reused; its own placed walls as rock, so
/// a lean-to shares them), and the plot of its lot nobody holds.
struct Land {
    map: Terrain,
    plot: CellSet,
    /// Its own placed buildings' walls, which a lean-to may stand its wall on.
    walls: CellSet,
}

impl Land {
    fn of(camp: &Camp, layout: &CampLayout, lot: &CellSet) -> Self {
        let mut map = layout.lay(&camp.map);
        let mut plot = lot.clone();
        for building in layout.households.iter().flat_map(|s| &s.buildings) {
            let cells = building
                .tiles
                .iter()
                .map(|&(at, _)| at)
                .chain(building.pieces.iter().map(|(at, _)| *at));
            for at in cells {
                map.set(at.0, at.1, Tile::Chasm);
                // The one-tile gap between households (check 8).
                plot.remove(at);
                for near in super::shell::n8(at) {
                    plot.remove(near);
                }
            }
            plot.remove(building.door_out);
        }
        Self {
            map,
            plot,
            walls: CellSet::new(lot.width(), lot.height()),
        }
    }

    fn ground<'a>(&'a self, camp: &'a Camp) -> Ground<'a> {
        Ground {
            map: &self.map,
            plot: &self.plot,
            road: &camp.road,
        }
    }

    /// Takes a kept shell out of the land: its walls become rock for the next to lean on, the
    /// rest is shut, and its door's step stays clear.
    fn keep(&mut self, shell: &Shell) {
        let standing = shell.standing();
        for &(at, tile) in &standing.tiles {
            self.plot.remove(at);
            if tile == ShellTile::Wall {
                self.map.set(at.0, at.1, Tile::Wall);
                self.walls.insert(at);
            } else {
                self.map.set(at.0, at.1, Tile::Chasm);
            }
        }
        for (at, _) in &standing.pieces {
            self.plot.remove(*at);
            self.map.set(at.0, at.1, Tile::Chasm);
            self.walls.remove(*at);
        }
        self.plot.remove(shell.door_out);
    }

    /// Whether every cell of `footprint` may be raised on: plot, or site rock and its own walls
    /// on its edge.
    fn holds(&self, footprint: &Footprint) -> bool {
        let inside = |at: Cell| {
            footprint
                .cells
                .binary_search_by_key(&(at.1, at.0), |&(x, y)| (y, x))
                .is_ok()
        };
        footprint.cells.iter().all(|&at| {
            self.plot.contains(at)
                || self.map.get(at.0, at.1) == Some(&Tile::Wall)
                    && super::shell::n8(at).any(|n| !inside(n))
        })
    }
}

impl Placing<'_> {
    fn place(&self, layout: &mut CampLayout, rng: &mut Pcg64) -> Result<(), String> {
        let lot = layout
            .lots
            .get(self.lot)
            .map(|lot| lot.cells.clone())
            .ok_or("no such lot")?;
        let mut land = Land::of(self.camp, layout, &lot);
        let mut shells: Vec<Shell> = Vec::new();
        let mut street = Side::South;
        for (i, &building) in self.buildings.iter().enumerate() {
            let candidates = if i == 0 {
                self.fronts(building, layout, &lot, &land, rng)
            } else {
                self.leans(building, street, &shells, &land, rng)
            };
            let shell = self
                .fit(
                    building,
                    candidates,
                    &land,
                    shells.first().map(|s| s.door_out),
                    rng,
                )
                .ok_or_else(|| format!("no room for the {}", building.id))?;
            street = shell.street;
            land.keep(&shell);
            shells.push(shell);
        }
        let buildings: Vec<_> = shells.iter().map(Shell::standing).collect();
        let (back, _notes) = back::lay(
            self.camp,
            layout,
            &lot,
            &buildings,
            street,
            &self.household.back,
            rng,
        );
        let doors: Vec<Cell> = buildings.iter().map(|b| b.door_out).collect();
        // Once taken the homestead has a shape: its fence's ring is its own ground, whoever's
        // spare lot it was cut from.
        let ring: Vec<Cell> = back
            .iter()
            .filter(|(_, tile)| *tile == BackTile::Fence)
            .map(|&(at, _)| at)
            .collect();
        for (id, other) in layout.lots.iter_mut().enumerate() {
            for &at in &ring {
                if id == self.lot {
                    other.cells.insert(at);
                } else {
                    other.cells.remove(at);
                }
            }
        }
        if let Some(taken) = layout.lots.get_mut(self.lot) {
            taken.taken = Some(self.id);
        }
        layout.households.push(Settled {
            id: self.id,
            kind: self.household.id.clone(),
            lot: Some(self.lot),
            buildings,
            back,
        });
        wear::walk_from(self.camp, layout, &doors);
        self.checks(layout, &lot)
            .map_err(|fault| format!("check {} failed: {}", fault.check, fault.why))
    }

    /// Checks 3, 7, 8 and 9 on the household as kept (1, 2, 4, 5 and 6 ran on each building as it
    /// was fitted).
    fn checks(&self, layout: &CampLayout, lot: &CellSet) -> Result<(), check::Fault> {
        let Some(settled) = layout.households.last() else {
            return Ok(());
        };
        for building in &settled.buildings {
            check::on_land(self.camp, building)?;
        }
        check::in_lot(self.camp, lot, settled)?;
        check::apart(layout)?;
        check::commute(self.camp, layout, settled)?;
        check::reached_from_road(self.camp, layout)
    }

    /// The front building's candidates: every position whose street-facing wall lies on the
    /// lot's frontage edge, every size, both mirrorings, scored by frontage used and its wants.
    fn fronts(
        &self,
        building: &Building,
        layout: &CampLayout,
        lot: &CellSet,
        land: &Land,
        rng: &mut Pcg64,
    ) -> Vec<(i64, Footprint)> {
        let shapes = shapes(building, rng);
        let mut out = Vec::new();
        let front = lots::fronting(self.camp, layout, lot);
        for street in Side::ALL {
            let mut edge = CellSet::new(lot.width(), lot.height());
            for at in lot.iter() {
                if !lot.contains(add(at, street.step()))
                    && land.plot.contains(at)
                    && front.contains(at)
                {
                    edge.insert(at);
                }
            }
            for start in edge.iter() {
                // A door on the road is the front; one on a cut lane in a lot's own interior leads
                // nowhere the camp walks to, so the road's side wins unless it cannot be had.
                let road = (-2..=2).any(|dy| {
                    (-2..=2).any(|dx| self.camp.road.contains((start.0 + dx, start.1 + dy)))
                });
                for &(width, depth, wing) in &shapes {
                    let along = street.along();
                    let on_edge = (0..width)
                        .all(|k| edge.contains((start.0 + along.0 * k, start.1 + along.1 * k)));
                    if !on_edge {
                        continue;
                    }
                    let at = match street {
                        Side::South => (start.0, start.1 - depth + 1),
                        Side::East => (start.0 - depth + 1, start.1),
                        Side::North | Side::West => start,
                    };
                    let footprint = Footprint::new(at, street, width, depth, wing);
                    if !land.holds(&footprint) {
                        continue;
                    }
                    let score = i64::from(width.min(depth * 2)) * 8 - long(width, depth) * 16
                        + self.wants.score(middle(&footprint))
                        + if road { tuning().front_road } else { 0 };
                    out.push((score, footprint));
                    if out.len() >= CAP {
                        return out;
                    }
                }
            }
        }
        out
    }

    /// A further building's candidates: positions sharing a wall with one already placed (a
    /// lean-to), then positions one tile off, scored by shared wall (strongly), then by depth
    /// behind the front.
    fn leans(
        &self,
        building: &Building,
        street: Side,
        shells: &[Shell],
        land: &Land,
        rng: &mut Pcg64,
    ) -> Vec<(i64, Footprint)> {
        let shapes = shapes(building, rng);
        let reach = shapes
            .iter()
            .map(|&(w, d, _)| w.max(d) + 3)
            .max()
            .unwrap_or(8);
        let walls: Vec<Cell> = land.walls.iter().collect();
        let (Some(x0), Some(x1), Some(y0), Some(y1)) = (
            walls.iter().map(|c| c.0).min(),
            walls.iter().map(|c| c.0).max(),
            walls.iter().map(|c| c.1).min(),
            walls.iter().map(|c| c.1).max(),
        ) else {
            return Vec::new();
        };
        let front = shells
            .first()
            .map_or(0, |s| depth(street, (s.main.x, s.main.y)));
        let mut out = Vec::new();
        for y in y0 - reach..=y1 + reach {
            for x in x0 - reach..=x1 + reach {
                for &(width, d, wing) in &shapes {
                    let footprint = Footprint::new((x, y), street, width, d, wing);
                    let shared = footprint
                        .cells
                        .iter()
                        .filter(|&&at| land.walls.contains(at))
                        .count();
                    let off = shared == 0
                        && footprint
                            .cells
                            .iter()
                            .any(|&at| walls.iter().any(|&w| chebyshev(at, w) <= 2));
                    if (shared < 2 && !off) || !land.holds(&footprint) {
                        continue;
                    }
                    let behind = depth(street, middle(&footprint)) - front;
                    let score = i64::try_from(shared).unwrap_or(0) * 100
                        + if off { 10 } else { 0 }
                        + i64::from(behind) * 2
                        - long(width, d) * 16;
                    out.push((score, footprint));
                    if out.len() >= CAP {
                        return out;
                    }
                }
            }
        }
        out
    }

    /// Raises and furnishes the best candidates in turn: the first that passes the building's
    /// checks (1, 2, 4, 5 and 6) is kept.
    fn fit(
        &self,
        building: &Building,
        mut candidates: Vec<(i64, Footprint)>,
        land: &Land,
        toward: Option<Cell>,
        rng: &mut Pcg64,
    ) -> Option<Shell> {
        // Stable: equal scores keep enumeration order, which is cell order.
        candidates.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        let clearance = Clearance::of(building, self.content);
        let ground = land.ground(self.camp);
        // Best of a few: the checks only say a building is valid, so several valid ones are
        // built and the best-liked kept, which spreads quality over a household's tries instead
        // of over the seed.
        let mut best: Option<(i64, Shell)> = None;
        let mut passed = 0;
        for (score, footprint) in candidates.iter().take(tuning().tries) {
            let Ok(mut shell) = raise(building, footprint, &ground, toward, rng) else {
                continue;
            };
            if furnish(&mut shell, building, &clearance, &ground, rng).is_err()
                || check::building(&shell, &clearance, &ground).is_err()
            {
                continue;
            }
            let total = score * tuning().placement / 100 + self.liking(&shell);
            if best.as_ref().is_none_or(|(top, _)| total > *top) {
                best = Some((total, shell));
            }
            passed += 1;
            if passed >= tuning().best_of {
                break;
            }
        }
        best.map(|(_, shell)| shell)
    }

    /// How well a valid building suits its place: a door that opens toward the road, a floor
    /// that is furnished, and a plan that is not a corridor.
    fn liking(&self, shell: &Shell) -> i64 {
        let (x, y) = shell.door_out;
        let road = (-4..=4)
            .flat_map(|dy| (-4..=4).map(move |dx| (dx, dy)))
            .filter(|&(dx, dy)| self.camp.road.contains((x + dx, y + dy)))
            .count();
        let furnished = shell.cells().filter(|&at| shell.item(at).is_some()).count();
        let main = shell.main;
        let t = tuning();
        i64::try_from(road.min(8)).unwrap_or(0) * t.road
            + i64::try_from(furnished).unwrap_or(0) * t.furnished
            - long(main.w, main.h) * t.long
    }
}

/// The inn's held ground (`Camp.inn`) less what any other household holds and the gap round it
/// (check 8): where a lasting household stands and grows.
fn held(camp: &Camp, layout: &CampLayout, except: Option<HouseholdId>) -> Land {
    // Its own standing cells are not shut to it with a gap: `rooms::grow` keeps and leans on
    // them, and the grown shell already holds them.
    let mut others = layout.clone();
    others.households.retain(|s| Some(s.id) != except);
    Land::of(camp, &others, &camp.inn)
}

/// Settles a lasting household (the inn) on the camp's held ground, never a lot: its first
/// building in the middle of the ground, its door to the north or south so both ends stay free
/// to grow into (`rise`). It has no back: the held ground is the inn's alone.
fn settle_held(
    mut layout: CampLayout,
    camp: &Camp,
    content: &Blueprints,
    household: &Household,
    buildings: &[&Building],
    rng: &mut Pcg64,
) -> Result<CampLayout, Refusal> {
    let Some(&building) = buildings.first() else {
        return Err(refused("a household with no building"));
    };
    let land = held(camp, &layout, None);
    let ground = land.ground(camp);
    let cells: Vec<Cell> = camp.inn.iter().collect();
    let (Some(x0), Some(x1), Some(y0), Some(y1)) = (
        cells.iter().map(|c| c.0).min(),
        cells.iter().map(|c| c.0).max(),
        cells.iter().map(|c| c.1).min(),
        cells.iter().map(|c| c.1).max(),
    ) else {
        return Err(refused("the camp holds no ground for the inn"));
    };
    let centre = (x0 + x1, y0 + y1);
    let mut candidates: Vec<(i64, Footprint)> = Vec::new();
    for street in [Side::South, Side::North] {
        for &(width, depth, _) in &shapes(building, rng) {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let footprint = Footprint::new((x, y), street, width, depth, None);
                    if !land.holds(&footprint) {
                        continue;
                    }
                    let main = footprint.main;
                    let off = (2 * main.x + main.w - 1 - centre.0).abs()
                        + (2 * main.y + main.h - 1 - centre.1).abs();
                    candidates.push((-i64::from(off), footprint));
                }
            }
        }
    }
    candidates.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let clearance = Clearance::of(building, content);
    let shell = candidates
        .iter()
        .take(TRIES)
        .find_map(|(_, footprint)| {
            let mut shell = raise(building, footprint, &ground, None, rng).ok()?;
            furnish(&mut shell, building, &clearance, &ground, rng).ok()?;
            check::building(&shell, &clearance, &ground).ok()?;
            Some(shell)
        })
        .ok_or_else(|| {
            refused(format!(
                "no room for the {} on the inn's ground",
                building.id
            ))
        })?;
    let standing = shell.standing();
    let door = standing.door_out;
    layout.households.push(Settled {
        id: next_id(&layout),
        kind: household.id.clone(),
        lot: None,
        buildings: vec![standing],
        back: Vec::new(),
    });
    wear::walk_from(camp, &mut layout, &[door]);
    check::apart(&layout)
        .and_then(|()| check::reached_from_road(camp, &layout))
        .map_err(|fault| refused(format!("check {} failed: {}", fault.check, fault.why)))?;
    Ok(layout)
}

/// The camp with its lasting household `kind` (the inn) grown in place into `next`, the building
/// of its next tier (`rooms::grow`), on its held ground: every wall that stood still stands. An
/// error leaves it as it stands; raising the tier is prosperity's.
pub fn rise(
    layout: &CampLayout,
    camp: &Camp,
    content: &Blueprints,
    kind: &str,
    next: &str,
    rng: &mut Pcg64,
) -> Result<CampLayout, Refusal> {
    let building = settlement(content)
        .buildings
        .get(next)
        .ok_or_else(|| refused(format!("no building {next:?}")))?;
    let Some(i) = layout.households.iter().position(|s| s.kind == kind) else {
        return Err(refused(format!("{kind} has not settled")));
    };
    let settled = &layout.households[i];
    let standing = settled
        .buildings
        .first()
        .ok_or_else(|| refused(format!("{kind} has no building")))?;
    let land = held(camp, layout, Some(settled.id));
    let clearance = Clearance::of(building, content);
    let grown = super::rooms::grow(standing, building, &clearance, &land.ground(camp), rng)
        .map_err(refused)?;
    let mut out = layout.clone();
    if let Some(first) = out.households[i].buildings.first_mut() {
        *first = grown;
    }
    check::apart(&out)
        .and_then(|()| check::reached_from_road(camp, &out))
        .map_err(|fault| refused(format!("check {} failed: {}", fault.check, fault.why)))?;
    Ok(out)
}

/// Grows `n` households on a fresh camp, as prosperity would over `n` cycles: the catalogue's
/// households in turn, each a cycle, a refused one waiting. The layout and how many settled.
#[cfg(test)]
pub(crate) fn grow(world_seed: u64, n: usize) -> (Camp, CampLayout, usize) {
    let blueprints = testkit::blueprints();
    let camp = super::camp(&blueprints).expect("a camp ships").clone();
    let households = settlement(&blueprints).households.clone();
    let mut layout = CampLayout::empty(camp.map.width, camp.map.height);
    let mut settled = 0;
    let mut turn = households.iter().cycle();
    for cycle in 0..n {
        // One lap at most: `cycle()` never ends, so a `find` over it spins forever once every
        // household that may settle only once has settled.
        let Some(household) = turn
            .by_ref()
            .take(households.len())
            .find(|h| !(h.once && layout.households.iter().any(|s| s.kind == h.id)))
        else {
            break;
        };
        let mut rng = super::seed(world_seed, cycle as u64, next_id(&layout));
        if let Ok(grown) = settle(&layout, &camp, &blueprints, household, &mut rng) {
            layout = grown;
            settled += 1;
        }
    }
    (camp, layout, settled)
}

#[cfg(test)]
mod tests {
    use super::*;

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(2))]

        /// Growing 10 households on the shipped site from any seed settles at least one, and every
        /// check holds on what stands. (The hang was `grow` lapping `cycle()` forever once every
        /// once-only household had settled; it takes one lap now.)
        #[test]
        fn growing_households_passes_every_check(seed in 0u64..1_000_000) {
            let (camp, layout, settled) = grow(seed, 10);
            proptest::prop_assert!(settled >= 1, "seed {seed}: nothing settled");
            if let Err(fault) = check::reached_from_road(&camp, &layout) {
                return Err(proptest::test_runner::TestCaseError::fail(format!(
                    "seed {seed}: check {}: {}",
                    fault.check, fault.why
                )));
            }
            if let Err(fault) = check::apart(&layout) {
                return Err(proptest::test_runner::TestCaseError::fail(format!(
                    "seed {seed}: check {}: {}",
                    fault.check, fault.why
                )));
            }
            for household in &layout.households {
                let Some(lot) = household.lot.map(|lot| &layout.lots[lot]) else {
                    // The inn stands on its held ground.
                    let held = household
                        .buildings
                        .iter()
                        .flat_map(|b| &b.tiles)
                        .all(|&(at, _)| camp.inn.contains(at));
                    proptest::prop_assert!(held, "seed {seed}: the inn left its ground");
                    continue;
                };
                proptest::prop_assert_eq!(lot.taken, Some(household.id), "seed {}", seed);
                if let Err(fault) = check::in_lot(&camp, &lot.cells, household) {
                    return Err(proptest::test_runner::TestCaseError::fail(format!(
                        "seed {seed}: check {}: {}",
                        fault.check, fault.why
                    )));
                }
                for building in &household.buildings {
                    if let Err(fault) = check::on_land(&camp, building) {
                        return Err(proptest::test_runner::TestCaseError::fail(format!(
                            "seed {seed}: check {}: {}",
                            fault.check, fault.why
                        )));
                    }
                }
            }
        }
    }

    /// A household's further building leans on its first more often than not.
    #[test]
    fn a_house_leans_on_its_shop() {
        let mut leaning = 0;
        let mut pairs = 0;
        for seed in testkit::seeds(2, 6) {
            let (_, layout, _) = grow(seed, 8);
            for household in layout.households.iter().filter(|h| h.buildings.len() > 1) {
                pairs += 1;
                let walls = |i: usize| -> Vec<Cell> {
                    household.buildings[i]
                        .tiles
                        .iter()
                        .filter(|(_, t)| *t == ShellTile::Wall)
                        .map(|&(at, _)| at)
                        .collect()
                };
                let (a, b) = (walls(0), walls(1));
                if a.iter().filter(|at| b.contains(at)).count() >= 2 {
                    leaning += 1;
                }
            }
        }
        assert!(pairs > 0);
        assert!(
            leaning * 2 > pairs,
            "only {leaning} of {pairs} lean on their front"
        );
    }

    /// One placement on a camp grown to ten stays inside a frame budget.
    #[test]
    fn one_placement_stays_under_its_time_ceiling() {
        let (camp, layout, _) = grow(5, 10);
        let blueprints = crate::testkit::blueprints();
        let household = settlement(&blueprints)
            .households
            .iter()
            .find(|h| !h.once)
            .expect("a household ships")
            .clone();
        let mut rng = super::super::seed(5, 99, next_id(&layout));
        let began = std::time::Instant::now();
        let _ = settle(&layout, &camp, &blueprints, &household, &mut rng);
        let took = began.elapsed();
        assert!(
            took < std::time::Duration::from_millis(500),
            "one placement took {took:?}"
        );
    }

    #[test]
    fn a_once_household_settles_once() {
        let (camp, layout, _) = grow(3, 7);
        let blueprints = crate::testkit::blueprints();
        let inn = settlement(&blueprints)
            .households
            .iter()
            .find(|h| h.once)
            .expect("the inn ships")
            .clone();
        if layout.households.iter().any(|s| s.kind == inn.id) {
            let mut rng = super::super::seed(3, 50, next_id(&layout));
            assert!(settle(&layout, &camp, &blueprints, &inn, &mut rng).is_err());
        }
    }

    /// The inn settled on a fresh camp and grown through its tiers' buildings, each rise drawing
    /// from its own stream. The layout after each stage, or why one failed.
    pub(crate) fn inn_stages(
        blueprints: &Blueprints,
        world_seed: u64,
    ) -> Result<(Camp, Vec<CampLayout>), String> {
        let camp = super::super::camp(blueprints).ok_or("no camp")?.clone();
        let inn = settlement(blueprints)
            .households
            .iter()
            .find(|h| h.lasting)
            .ok_or("no inn")?
            .clone();
        let mut layout = CampLayout::empty(camp.map.width, camp.map.height);
        let mut rng = super::super::seed(world_seed, 0, 0);
        layout =
            settle(&layout, &camp, blueprints, &inn, &mut rng).map_err(|r| r.notes.join("; "))?;
        let mut stages = vec![layout.clone()];
        for (i, tier) in inn.tiers.iter().enumerate().skip(1) {
            let mut rng = super::super::seed(world_seed, i as u64, 0);
            layout = rise(
                &layout,
                &camp,
                blueprints,
                &inn.id,
                &tier.building,
                &mut rng,
            )
            .map_err(|r| format!("{}: {}", tier.building, r.notes.join("; ")))?;
            stages.push(layout.clone());
        }
        Ok((camp, stages))
    }

    /// On every seed the inn stands on its held ground and grows through its three stages: each
    /// keeps every wall of the last, stays on the held ground, keeps its rooms sound, and its
    /// rooms' pieces stand only in their rooms.
    #[test]
    fn the_inn_grows_in_place_keeping_every_wall() {
        let blueprints = testkit::blueprints();
        let catalogue = settlement(&blueprints);
        for seed in testkit::seeds(16, 200) {
            let (camp, stages) =
                inn_stages(&blueprints, seed).unwrap_or_else(|why| panic!("seed {seed}: {why}"));
            assert_eq!(stages.len(), 3);
            let inn = |layout: &CampLayout| layout.households[0].buildings[0].clone();
            for pair in stages.windows(2) {
                let (was, now) = (inn(&pair[0]), inn(&pair[1]));
                for &(at, tile) in was.tiles.iter().filter(|(_, t)| *t == ShellTile::Wall) {
                    let kept = now.tiles.iter().find(|(t, _)| *t == at).map(|&(_, t)| t);
                    // A wall a room grew from may give one cell to its doorway.
                    assert!(
                        matches!(kept, Some(ShellTile::Wall | ShellTile::Door)),
                        "seed {seed}: the {} lost its wall at {at:?} ({tile:?} -> {kept:?})",
                        now.kind
                    );
                }
                assert!(
                    now.tiles.len() > was.tiles.len(),
                    "seed {seed}: the {} did not grow",
                    now.kind
                );
                for (at, id) in &was.pieces {
                    assert!(
                        now.pieces.contains(&(*at, id.clone())),
                        "seed {seed}: the {id} at {at:?} went"
                    );
                }
            }
            for layout in &stages {
                let building = inn(layout);
                assert_eq!(layout.households[0].lot, None);
                assert!(
                    building.tiles.iter().all(|&(at, _)| camp.inn.contains(at)),
                    "seed {seed}"
                );
                assert_eq!(
                    super::super::rooms::fault(&building, &catalogue.buildings[&building.kind]),
                    None,
                    "seed {seed}: {}",
                    building.kind
                );
                let kind = &catalogue.buildings[&building.kind];
                assert_eq!(
                    building.rooms.len(),
                    kind.rooms.len(),
                    "seed {seed}: {}",
                    building.kind
                );
                super::super::check::tests::assert_rooms_hold_their_pieces(&building, kind);
                check::reached_from_road(&camp, layout).unwrap();
            }
        }
    }
}
