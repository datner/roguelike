//! Dives (docs/plans/dives.md): going down the stairs to a new floor. A floor exists only while you are on it: going down builds the next one from its own seed and forgets this one, keeping only you, what you hold, your effects and your summons.

use hecs::Entity;

use crate::base::resolve::Mutate;

use rand_pcg::Pcg64;

use crate::camp::{Camp, CampLayout};
use crate::dungeon::Dungeon;
use crate::entity::{Item, Made, Position, Stashed, Summoned};
use crate::map::{Grid, Terrain, Tile};
use crate::rng::Rngs;
use crate::state::GameState;
use crate::zone::{mix, place_stairs_down, place_stairs_up, region, start_position};

pub use crate::base::dive::Place;

/// Where the player is, named for reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceView {
    /// At camp; the phase the next dive will be in.
    Camp { next_phase: String },
    Floor {
        /// "the caves".
        dungeon: String,
        floor: u32,
        /// The bottom: how many floors it has.
        of: u32,
        /// The nearest floor at or below this one with a way back to camp.
        way_back: u32,
        /// "the embers".
        phase: String,
        /// The element the phase leans toward, if any: "fire".
        leans: Option<String>,
    },
}

/// The current place by the names content gives it.
pub fn place_view(state: &GameState) -> PlaceView {
    let phase_name = |key: &str| {
        crate::phase::list(&state.blueprints)
            .iter()
            .find(|phase| phase.key == key)
            .map_or_else(|| key.to_string(), |phase| phase.name.clone())
    };
    match &state.place {
        Place::Camp => PlaceView::Camp {
            next_phase: phase_name(&state.phase),
        },
        Place::Floor {
            dungeon,
            phase,
            floor,
            ..
        } => {
            let found = crate::dungeon::dungeon(&state.blueprints, dungeon);
            PlaceView::Floor {
                dungeon: found.map_or_else(|| dungeon.clone(), |found| found.name.clone()),
                floor: *floor,
                of: found.map_or(*floor, |found| found.floors),
                way_back: found.map_or(*floor, |found| found.way_back(*floor)),
                phase: phase_name(phase),
                leans: crate::phase::current(state)
                    .and_then(|phase| phase.element)
                    .and_then(|element| state.blueprints.damage_types().noun(element))
                    .map(str::to_string),
            }
        }
    }
}

use crate::base::dive::name_seed;

pub(crate) use crate::base::dive::floor_seed;

/// A floor, generated but not yet entered.
pub(crate) struct Floor {
    pub map: Terrain,
    /// The map stream after generation, and a fresh spawn stream, both
    /// from the floor's seed (ADR 0005).
    pub map_stream: Pcg64,
    pub spawn_stream: Pcg64,
    /// The stairs up, where the player arrives.
    pub arrival: (i32, i32),
    /// Floor around the arrival, nearest first: where summons land.
    pub near: Vec<(i32, i32)>,
    /// The vaults this floor stamps (`vault::Placed`), saved into `GameState.vaults`.
    pub vaults: Vec<crate::vault::Placed>,
    /// Each hall's disc (`figure::Laid`), into `GameState.halls`: `Spot::Hall`.
    pub halls: Vec<Vec<(i32, i32)>>,
}

use crate::base::vault::Stamp;

/// Generates `floor` of `dive` into `dungeon` (`found`, keyed `dungeon`): its
/// layout, where you arrive near the centre, the stairs down farthest
/// from it unless this is the bottom, and on a way-landing the stairs up to camp
/// beside the stairs down (`place_stairs_up`) (docs/plans/depth.md).
pub(crate) fn build(
    world_seed: u64,
    found: &Dungeon,
    dungeon: &str,
    phase: &str,
    dive: u32,
    floor: u32,
    stamp: Option<&Stamp<'_>>,
) -> Floor {
    let seed = floor_seed(world_seed, dungeon, phase, dive, floor);
    let (mut terrain, mut map_stream, suggested) = found.generator.generate(seed, floor);
    let arrival = suggested
        .or_else(|| start_position(&terrain))
        .unwrap_or((terrain.width / 2, terrain.height / 2));
    // No RNG in either, so the depth never changes a layout.
    let mut stairs = if found.is_bottom(floor) {
        None
    } else {
        place_stairs_down(&mut terrain, arrival)
    };
    // Before the chasms and pools, so they may break a figure; a cave's only.
    let figures = found.figures.at(floor);
    let approach_stairs = found.approach_stairs > 0 && floor >= found.approach_stairs;
    let mut halls = Vec::new();
    if let crate::dungeon::Generator::Cave(params) = &found.generator
        && (figures > 0 || approach_stairs)
    {
        // On an exactly mirrored floor the halls answer each other too.
        let mirror = params.mirror.at(floor) >= 100;
        let laid = crate::figure::dig(
            &mut terrain,
            &mut map_stream,
            figures,
            arrival,
            stairs,
            approach_stairs,
            mirror,
        );
        stairs = laid.stairs;
        halls = laid.halls;
    }
    // None on the bottom: there is nowhere to fall to.
    let chasms = found.chasms.at(floor);
    if chasms > 0 && !found.is_bottom(floor) {
        rift(
            &mut terrain,
            &mut map_stream,
            chasms,
            arrival,
            stairs,
            Tile::Chasm,
        );
    }
    let water = found.water.at(floor);
    if water > 0 {
        pool(
            &mut terrain,
            &mut map_stream,
            water,
            arrival,
            stairs,
            Tile::DeepWater,
        );
    }
    let grass = found.grass.at(floor);
    if grass > 0 {
        glade(&mut terrain, &mut map_stream, grass);
    }
    let rubble = found.rubble.at(floor);
    if rubble > 0 {
        fall(&mut terrain, &mut map_stream, rubble);
    }
    let barricades = found.barricades.at(floor);
    if barricades > 0 {
        barricade(&mut terrain, &mut map_stream, barricades, arrival);
    }
    let stones = found.boulders.at(floor);
    if stones > 0 {
        boulders(&mut terrain, &mut map_stream, stones, arrival, stairs);
    }
    // Last of the draws, so a floor with no vault is the floor it was.
    let vaults = stamp
        .map(|stamp| {
            crate::vault::stamp_floor(
                &mut terrain,
                &mut map_stream,
                stamp,
                found,
                dungeon,
                phase,
                dive,
                floor,
                world_seed,
                arrival,
                stairs,
            )
        })
        .unwrap_or_default();
    // After every tile is set: `region` walks plain floor.
    let near = region(
        &terrain,
        arrival,
        &mut Grid::new(terrain.width, terrain.height, false),
    );
    if found.is_landing(floor) {
        let footprints: Vec<_> = vaults
            .iter()
            .flat_map(|vault| vault.footprint.iter().copied())
            .collect();
        place_stairs_up(&mut terrain, arrival, stairs, &footprints);
    }
    Floor {
        map: terrain,
        map_stream,
        spawn_stream: Rngs::new(world_seed, seed).spawn,
        arrival,
        near,
        vaults,
        halls,
    }
}

/// A walled room of `width` × `height` with one shape of `tile` (a chasm, deep
/// water, grass or rubble) laid in it by the floor's own shape code: a frontend's
/// shot of what the shapes look like. Tries seeds from `seed` on until the shape
/// is big enough to read, so the shot never frames a stub.
#[cfg(feature = "testing")]
pub(crate) fn sample_room(tile: Tile, width: i32, height: i32, seed: u64) -> Terrain {
    use rand::SeedableRng;
    let wanted = match tile {
        Tile::Chasm => 9,
        Tile::DeepWater => 12,
        Tile::Grass => 14,
        _ => 10,
    };
    let mut room = Terrain::new(width, height, Tile::Wall);
    for attempt in 0..400 {
        room = Terrain::new(width, height, Tile::Wall);
        for y in 1..height - 1 {
            for x in 1..width - 1 {
                room.set(x, y, Tile::Floor);
            }
        }
        let mut rng = Pcg64::seed_from_u64(seed + attempt);
        match tile {
            Tile::Chasm => rift(&mut room, &mut rng, 1, (-9, -9), None, tile),
            Tile::DeepWater => pool(&mut room, &mut rng, 1, (-9, -9), None, tile),
            Tile::Grass => glade(&mut room, &mut rng, 1),
            _ => fall(&mut room, &mut rng, 1),
        }
        let made = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .filter(|&(x, y)| room.get(x, y) == Some(&tile))
            .count();
        // A rift must also bend: wider and taller than a straight band.
        let (mut xs, mut ys) = ((99, -99), (99, -99));
        for y in 0..height {
            for x in 0..width {
                if room.get(x, y) == Some(&tile) {
                    xs = (xs.0.min(x), xs.1.max(x));
                    ys = (ys.0.min(y), ys.1.max(y));
                }
            }
        }
        let bends = tile != Tile::Chasm || (xs.1 - xs.0 >= 3 && ys.1 - ys.0 >= 3);
        if made >= wanted && bends {
            break;
        }
    }
    room
}

/// A rift's length in steps (docs/plans/terrain-look.md).
const RIFT_STEPS: std::ops::RangeInclusive<u32> = 6..=14;
/// A pool's size before smoothing.
const POOL_SIZE: std::ops::RangeInclusive<usize> = 8..=25;
/// A glade's core radius.
const GLADE_RADIUS: std::ops::RangeInclusive<i32> = 1..=2;
/// How many steps a fall walks along a wall.
const FALL_STEPS: std::ops::RangeInclusive<u32> = 3..=7;

const DIRS8: [(i32, i32); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];
const DIRS4: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

fn plain(terrain: &Terrain, (x, y): (i32, i32)) -> bool {
    terrain.get(x, y) == Some(&Tile::Floor)
}

fn floor_tiles(terrain: &Terrain) -> Vec<(i32, i32)> {
    (0..terrain.height)
        .flat_map(|y| (0..terrain.width).map(move |x| (x, y)))
        .filter(|&p| plain(terrain, p))
        .collect()
}

fn walled(terrain: &Terrain, (x, y): (i32, i32)) -> bool {
    DIRS4
        .iter()
        .any(|&(dx, dy)| terrain.get(x + dx, y + dy) == Some(&Tile::Wall))
}

/// Sets `shape` to `tile` where it is plain floor and not within two tiles of
/// the arrival or the stairs; a shape that would cut the stairs off from the
/// arrival is filled back in, whole. Chasms and pools share it (docs/plans/fights.md,
/// fights-2.md).
fn dug(
    terrain: &mut Terrain,
    shape: &[(i32, i32)],
    arrival: (i32, i32),
    stairs: Option<(i32, i32)>,
    tile: Tile,
) {
    let keep: Vec<(i32, i32)> = std::iter::once(arrival).chain(stairs).collect();
    let near_kept = |(x, y): (i32, i32)| {
        keep.iter()
            .any(|&(kx, ky)| (kx - x).abs().max((ky - y).abs()) <= 2)
    };
    let patch: Vec<(i32, i32)> = shape
        .iter()
        .copied()
        .filter(|&p| plain(terrain, p) && !near_kept(p))
        .collect();
    for &(x, y) in &patch {
        terrain.set(x, y, tile);
    }
    if let Some(stairs) = stairs
        && !reachable(terrain, arrival, stairs)
    {
        for &(x, y) in &patch {
            terrain.set(x, y, Tile::Floor);
        }
    }
}

/// The tiles of one rift: a crack of 1 to 2 tiles wide that runs 6 to 14 steps
/// and bends now and then, so a shove has somewhere to go along its length.
fn rift_shape(terrain: &Terrain, rng: &mut Pcg64) -> Vec<(i32, i32)> {
    use rand::RngExt;
    let floor = floor_tiles(terrain);
    if floor.is_empty() {
        return Vec::new();
    }
    let mut pos = floor[rng.random_range(0..floor.len())];
    let mut dir = rng.random_range(0..8usize);
    let mut shape = Vec::new();
    for step in 0..rng.random_range(RIFT_STEPS) {
        if !plain(terrain, pos) {
            break;
        }
        shape.push(pos);
        if step > 0 && rng.random_range(0..5) == 0 {
            let (dx, dy) = DIRS8[dir];
            let side = (pos.0 - dy, pos.1 + dx);
            if plain(terrain, side) {
                shape.push(side);
            }
        }
        // Bends often, or a crack of 6 steps lies as a straight band that
        // reads as a block.
        if rng.random_range(0..2) == 0 {
            dir = (dir + if rng.random_range(0..2) == 0 { 1 } else { 7 }) % 8;
        }
        pos = (pos.0 + DIRS8[dir].0, pos.1 + DIRS8[dir].1);
    }
    shape
}

/// `count` rifts of `tile` (chasms), never walked, drawn on the map stream
/// after the layout. A crack across a cave reads as a cave.
fn rift(
    terrain: &mut Terrain,
    rng: &mut Pcg64,
    count: u32,
    arrival: (i32, i32),
    stairs: Option<(i32, i32)>,
    tile: Tile,
) {
    for _ in 0..count {
        let shape = rift_shape(terrain, rng);
        dug(terrain, &shape, arrival, stairs, tile);
    }
}

/// The tiles of one pool: grown tile by tile from a floor tile, then smoothed
/// once so it rounds off.
fn pool_shape(terrain: &Terrain, rng: &mut Pcg64) -> Vec<(i32, i32)> {
    use rand::RngExt;
    let floor = floor_tiles(terrain);
    if floor.is_empty() {
        return Vec::new();
    }
    let mut pool = vec![floor[rng.random_range(0..floor.len())]];
    let size = rng.random_range(POOL_SIZE);
    while pool.len() < size {
        let mut edge: Vec<(i32, i32)> = pool
            .iter()
            .flat_map(|&(x, y)| DIRS4.iter().map(move |&(dx, dy)| (x + dx, y + dy)))
            .filter(|&p| plain(terrain, p) && !pool.contains(&p))
            .collect();
        edge.sort_unstable();
        edge.dedup();
        if edge.is_empty() {
            break;
        }
        pool.push(edge[rng.random_range(0..edge.len())]);
    }
    let around = |pool: &[(i32, i32)], (x, y): (i32, i32)| {
        DIRS8
            .iter()
            .filter(|&&(dx, dy)| pool.contains(&(x + dx, y + dy)))
            .count()
    };
    let mut joins: Vec<(i32, i32)> = pool
        .iter()
        .flat_map(|&(x, y)| DIRS8.iter().map(move |&(dx, dy)| (x + dx, y + dy)))
        .filter(|&p| plain(terrain, p) && !pool.contains(&p) && around(&pool, p) >= 5)
        .collect();
    joins.sort_unstable();
    joins.dedup();
    let mut smooth: Vec<(i32, i32)> = pool
        .iter()
        .copied()
        .filter(|&p| around(&pool, p) > 2)
        .collect();
    smooth.extend(joins);
    smooth
}

/// `count` pools of `tile` (deep water), never walked.
fn pool(
    terrain: &mut Terrain,
    rng: &mut Pcg64,
    count: u32,
    arrival: (i32, i32),
    stairs: Option<(i32, i32)>,
    tile: Tile,
) {
    for _ in 0..count {
        let shape = pool_shape(terrain, rng);
        dug(terrain, &shape, arrival, stairs, tile);
    }
}

/// One glade: returns its centre and core radius. Tall grass is walked
/// through, so it needs no keep-clear rule.
fn glade_one(terrain: &mut Terrain, rng: &mut Pcg64) -> Option<((i32, i32), i32)> {
    use rand::RngExt;
    let floor = floor_tiles(terrain);
    if floor.is_empty() {
        return None;
    }
    let (cx, cy) = floor[rng.random_range(0..floor.len())];
    let r = rng.random_range(GLADE_RADIUS);
    let reach = |r: i32| r * r + r;
    for dy in -(r + 2)..=(r + 2) {
        for dx in -(r + 2)..=(r + 2) {
            let (x, y) = (cx + dx, cy + dy);
            let d = dx * dx + dy * dy;
            if !plain(terrain, (x, y)) {
                continue;
            }
            let grows = if d <= reach(r) {
                true
            } else if d <= reach(r + 1) {
                rng.random_range(0..2) == 0
            } else if d <= reach(r + 2) {
                rng.random_range(0..4) == 0
            } else {
                false
            };
            if grows {
                terrain.set(x, y, Tile::Grass);
            }
        }
    }
    Some(((cx, cy), r))
}

/// `count` glades of tall grass: a solid core that thins out at its edge,
/// where light gets in.
fn glade(terrain: &mut Terrain, rng: &mut Pcg64, count: u32) {
    for _ in 0..count {
        if glade_one(terrain, rng).is_none() {
            return;
        }
    }
}

/// `count` rubble falls: stone that came off the wall lies at its foot, so a
/// fall walks along a wall and scatters a little beyond it.
fn fall(terrain: &mut Terrain, rng: &mut Pcg64, count: u32) {
    use rand::RngExt;
    for _ in 0..count {
        let starts: Vec<(i32, i32)> = floor_tiles(terrain)
            .into_iter()
            .filter(|&p| walled(terrain, p))
            .collect();
        if starts.is_empty() {
            return;
        }
        let mut pos = starts[rng.random_range(0..starts.len())];
        let mut walk = vec![pos];
        terrain.set(pos.0, pos.1, Tile::Rubble);
        for _ in 1..rng.random_range(FALL_STEPS) {
            let next: Vec<(i32, i32)> = DIRS4
                .iter()
                .map(|&(dx, dy)| (pos.0 + dx, pos.1 + dy))
                .filter(|&p| plain(terrain, p) && walled(terrain, p))
                .collect();
            if next.is_empty() {
                break;
            }
            pos = next[rng.random_range(0..next.len())];
            terrain.set(pos.0, pos.1, Tile::Rubble);
            walk.push(pos);
        }
        let mut scatter: Vec<(i32, i32)> = walk
            .iter()
            .flat_map(|&(x, y)| DIRS8.iter().map(move |&(dx, dy)| (x + dx, y + dy)))
            .filter(|&p| plain(terrain, p) && !walled(terrain, p))
            .collect();
        scatter.sort_unstable();
        scatter.dedup();
        for (x, y) in scatter {
            if rng.random_range(0..3) == 0 {
                terrain.set(x, y, Tile::Rubble);
            }
        }
    }
}

/// `count` tunnel mouths each get a line of rubble across the tunnel: stacked stone a goblin
/// piled. Rubble is walked at double cost, so it slows and does not block. Never on the arrival.
pub(crate) fn barricade(terrain: &mut Terrain, rng: &mut Pcg64, count: u32, arrival: (i32, i32)) {
    use rand::RngExt;
    let mut mouths: Vec<(i32, i32)> = (0..terrain.height)
        .flat_map(|y| (0..terrain.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            terrain.get(x, y) == Some(&Tile::Floor)
                && (x, y) != arrival
                && crate::zone::is_mouth(terrain, x, y)
        })
        .collect();
    for _ in 0..count {
        if mouths.is_empty() {
            return;
        }
        let (x, y) = mouths.remove(rng.random_range(0..mouths.len()));
        terrain.set(x, y, Tile::Rubble);
    }
}

/// `count` single boulders (docs/plans/ranged.md), each on a floor tile with
/// floor on both sides along a row or a column, so it stands in the open and
/// not in a wall's nook; drawn on the map stream after the grass. Never on the
/// arrival or the stairs, and one that would cut the stairs off is taken back.
fn boulders(
    terrain: &mut Terrain,
    rng: &mut Pcg64,
    count: u32,
    arrival: (i32, i32),
    stairs: Option<(i32, i32)>,
) {
    use rand::RngExt;
    for _ in 0..count {
        let floor = |terrain: &Terrain, x, y| terrain.get(x, y) == Some(&Tile::Floor);
        let spots: Vec<(i32, i32)> = (0..terrain.height)
            .flat_map(|y| (0..terrain.width).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                floor(terrain, x, y)
                    && (x, y) != arrival
                    && Some((x, y)) != stairs
                    && ((floor(terrain, x - 1, y) && floor(terrain, x + 1, y))
                        || (floor(terrain, x, y - 1) && floor(terrain, x, y + 1)))
            })
            .collect();
        if spots.is_empty() {
            return;
        }
        let (x, y) = spots[rng.random_range(0..spots.len())];
        terrain.set(x, y, Tile::Boulder);
        if let Some(stairs) = stairs
            && !reachable(terrain, arrival, stairs)
        {
            terrain.set(x, y, Tile::Floor);
        }
    }
}

/// Whether `to` (the stairs) is beside floor reachable from `from`.
fn reachable(terrain: &Terrain, from: (i32, i32), to: (i32, i32)) -> bool {
    let mut seen = Grid::new(terrain.width, terrain.height, false);
    region(terrain, from, &mut seen);
    (-1..=1).any(|dy| (-1..=1).any(|dx| seen.get(to.0 + dx, to.1 + dy) == Some(&true)))
}

/// Who goes with the player between floors: the player and their summons.
fn travellers(state: &GameState) -> Vec<Entity> {
    let player = state.player();
    let mut travellers = vec![player];
    travellers.extend(
        state
            .select::<(Entity, &Summoned, &Position)>()
            .iter()
            .filter(|(_, summoned, _)| summoned.owner == player)
            .map(|(summon, _, _)| summon),
    );
    travellers
}

/// The camp as a place to enter: its site with what the lineage grew on it
/// (`layout`), arriving on its `@`. Nothing there draws randomness, but its
/// streams are seeded like any place's.
pub(crate) fn camp_floor(world_seed: u64, camp: &Camp, layout: &CampLayout) -> Floor {
    let terrain = layout.lay(&camp.map);
    let near = region(
        &terrain,
        camp.arrival,
        &mut Grid::new(terrain.width, terrain.height, false),
    );
    let rngs = Rngs::new(world_seed, mix(world_seed, name_seed("camp")));
    Floor {
        map: terrain,
        map_stream: rngs.map,
        spawn_stream: rngs.spawn,
        arrival: camp.arrival,
        near,
        vaults: Vec::new(),
        halls: Vec::new(),
    }
}

/// Moves the player and who travels with them into `next`, now `place`,
/// forgetting everything else about the place they leave.
fn enter(state: &mut GameState, next: Floor, place: Place) {
    let travellers = travellers(state);
    if state.place == Place::Camp {
        stash(state);
        // What the keeper still owed them lapses as they go down.
        state.beside().kept.credit = 0;
    }
    let left_behind: Vec<Entity> = state
        .select::<(Entity, &Position)>()
        .iter()
        .map(|(entity, _)| entity)
        .filter(|entity| !travellers.contains(entity))
        .collect();
    for entity in left_behind {
        crate::holding::drop_with_holdings(state, entity);
    }

    state.rngs.map = next.map_stream;
    state.rngs.spawn = next.spawn_stream;
    state
        .beside()
        .board
        .enter(next.map, next.vaults, next.halls);
    state.place = place;

    let arrival = next.arrival;
    let mut spots =
        std::iter::once(arrival).chain(next.near.into_iter().filter(|&at| at != arrival));
    for &traveller in &travellers {
        let Some((x, y)) = spots.next() else {
            break;
        };
        crate::command::place(state, traveller, (x, y));
    }
    crate::rest::arrive(state, &travellers);
    crate::telling::ledger::arrive(state);
    if state.place == Place::Camp {
        unstash(state);
        bring_home(state);
    }
}

/// Records the relics the player holds as they come home (`GameState.kept.brought_home`), each
/// blueprint once. A relic left on a floor or in camp never reaches it.
fn bring_home(state: &mut GameState) {
    let player = state.player();
    let mut held = crate::holding::attached(state.reads(), player);
    held.extend(crate::holding::carried(state.reads(), player));
    let found: Vec<(String, String, String)> = held
        .into_iter()
        .filter_map(|item| {
            let relic = state.part::<crate::entity::Relic>(item)?.phase.clone();
            let made = state.part::<crate::entity::Made>(item)?.0.clone();
            let noun = state
                .part::<crate::entity::Name>(item)
                .map_or_else(|| made.clone(), |name| name.0.clone());
            let phase = crate::phase::list(&state.blueprints)
                .iter()
                .find(|phase| phase.key == relic)
                .map_or_else(|| relic.clone(), |phase| phase.name.clone());
            Some((made, noun, phase))
        })
        .collect();
    for (made, noun, phase) in found {
        if state.kept().brought_home.contains(&made) {
            continue;
        }
        state
            .log
            .push(format!("You bring the {noun} home from {phase}."));
        state.beside().kept.brought_home.push(made);
    }
}

/// Camp keeps what's left in it (docs/plans/legacy.md): its floor items
/// trade their `Position` for `Stashed`, so `enter` keeps them.
fn stash(state: &mut GameState) {
    let left: Vec<(Entity, Position)> = state
        .select::<(Entity, &Position, &Item)>()
        .iter()
        .map(|(item, &at, _)| (item, at))
        .collect();
    for (item, at) in left {
        crate::command::lift(state, item);
        state.give(item, Stashed(at));
    }
}

/// Back at camp: stashed items lie where they were left.
fn unstash(state: &mut GameState) {
    let stashed: Vec<(Entity, Stashed)> = state
        .select::<(Entity, &Stashed)>()
        .iter()
        .map(|(item, &stashed)| (item, stashed))
        .collect();
    for (item, Stashed(at)) in stashed {
        state.forget::<Stashed>(item);
        crate::command::place(state, item, (at.x, at.y));
    }
}

/// Why `actor` may not take the camp entrance they stand on: the first dive is fixed to another
/// (`camp::FirstDive`). Only at camp, only while the fix holds.
pub(crate) fn fixed_entrance_refusal(state: &GameState, actor: Entity) -> Option<String> {
    let fixed = crate::camp::fix(state)?;
    if state.place != Place::Camp {
        return None;
    }
    let at = state.part::<Position>(actor)?;
    let entrance = crate::camp::camp(&state.blueprints)?.entrance_at((at.x, at.y))?;
    (entrance != fixed.dungeon).then(|| crate::camp::words(state, crate::reason::WAY_SHUT))
}

/// `Command::Descend` applier: from camp, the first floor of a new dive
/// into the dungeon this entrance leads to; from a floor, the next one.
/// `reject_input` has checked the player stands on stairs down.
pub(crate) fn descend(state: &mut GameState, actor: Entity) {
    descend_to(state, actor, 1);
}

pub(crate) use crate::command::FloorEntry;

/// Applies a queued floor transition as one kernel operation.
pub(crate) fn apply(state: &mut GameState, request: FloorEntry) {
    match request {
        FloorEntry::Next(actor) => descend(state, actor),
        FloorEntry::Start { actor, floor } => descend_to(state, actor, floor),
        FloorEntry::Camp(actor) => ascend(state, actor),
    }
}

/// `descend`, starting a dive from camp on `start`: floor 1 or a landing the character holds
/// in that dungeon (`fix::starts`). From a floor `start` is ignored.
pub(crate) fn descend_to(state: &mut GameState, actor: Entity, start: u32) {
    if actor != state.player() {
        return;
    }
    let (dungeon, phase, dive, floor) = match &state.place {
        Place::Camp => {
            let at = state.part::<Position>(actor).map(|pos| (pos.x, pos.y));
            let entrance = crate::camp::camp(&state.blueprints)
                .zip(at)
                .and_then(|(camp, at)| camp.entrance_at(at))
                .map(str::to_string);
            let Some(dungeon) = entrance else {
                state.log.push("These stairs lead nowhere.");
                return;
            };
            if !crate::fix::starts(state, &dungeon).contains(&start) {
                state.log.push("You hold no landing there.");
                return;
            }
            // A new dive, in the phase waited for.
            (dungeon, state.phase.clone(), state.dives + 1, start)
        }
        Place::Floor {
            dungeon,
            phase,
            dive,
            floor,
        } => (dungeon.clone(), phase.clone(), *dive, floor + 1),
    };
    go(state, dungeon, phase, dive, floor);
}

/// Builds floor `floor` of `dungeon` and moves the player there, as the
/// stairs do.
pub(crate) fn go(state: &mut GameState, dungeon: String, phase: String, dive: u32, floor: u32) {
    let Some(found) = crate::dungeon::dungeon(&state.blueprints, &dungeon) else {
        state.log.push("The stairs lead nowhere.");
        return;
    };
    let found = found.clone();
    let next = build(
        state.seed,
        &found,
        &dungeon,
        &phase,
        dive,
        floor,
        Some(&Stamp {
            vaults: crate::vault::vaults(&state.blueprints),
            rarities: state.blueprints.rarities(),
            first: state.kept().first_dive_fixed,
        }),
    );
    let name = found.name.clone();
    let (arrival, near) = (next.arrival, next.near.clone());
    state.dives = dive;
    enter(
        state,
        next,
        Place::Floor {
            dungeon,
            phase,
            dive,
            floor,
        },
    );
    if floor == 1 {
        state.beside().kept.reached_landing = false;
    }
    state.log.push(if floor == 1 {
        format!("You go down into {name}.")
    } else {
        format!("You descend to floor {floor}.")
    });
    if found.is_bottom(floor) {
        state.log.push(format!("This is the bottom of {name}."));
    } else if found.is_landing(floor) {
        state.log.push("Stairs lead back up to camp from here.");
    }
    if found.is_bottom(floor) || found.is_landing(floor) {
        state.beside().kept.reached_landing = true;
        crate::hint::fire(state, crate::hint::Trigger::WayLanding);
    }
    if let Err(err) = crate::start::populate(state) {
        state.log.push(format!("The floor is empty: {err}."));
    }
    crate::remains::lay(state, arrival, &near);
}
/// `Command::Ascend` applier: back up to camp, which ends the dive; the
/// floors below are gone. `reject_input` has checked for stairs up.
pub(crate) fn ascend(state: &mut GameState, actor: Entity) {
    if actor != state.player() {
        return;
    }
    let Some(camp) = crate::camp::camp(&state.blueprints).cloned() else {
        state.log.push("There is nowhere to climb back to.");
        return;
    };
    let on_rope = state
        .part::<Position>(actor)
        .is_some_and(|at| state.board.terrain.get(at.x, at.y) == Some(&crate::map::Tile::Rope));
    // A homecoming is a cycle: the doors wear their paths and the field fades. Within a life no
    // gap passes; the gap between lives is prosperity's (docs/plans/prosperity.md, The gap).
    let mut layout = crate::camp::layout(state);
    crate::camp::wear::cycle(&camp, &mut layout, 0);
    crate::camp::set_layout(state, layout);
    // A homecoming is one cycle of the camp's economy (docs/plans/prosperity.md), and what it
    // raises stands on the floor come home to: laid after it, never before.
    crate::base::prosperity::cycle(state);
    let floor = camp_floor(state.seed, &camp, &crate::camp::layout(state));
    enter(state, floor, Place::Camp);
    state.beside().kept.first_dive_fixed = false;
    state.log.push(if on_rope {
        "You climb the rope back to camp."
    } else {
        "You climb back to camp."
    });
    // Coming home from a way-landing turns the wheel one place; a dive that
    // reached none leaves the sky as it was.
    if std::mem::take(&mut state.beside().kept.reached_landing)
        && let Some(air) = crate::phase::turn(state, 1)
    {
        state.log.push(air);
    }
    // The first time anyone comes home, she is there; a stranger has no word on the camp yet.
    let arriving = crate::base::telling::keeper::arrive(state);
    let met = arriving.is_empty();
    // After the cycle, so she speaks of the camp as it now stands.
    if met && let Some(said) = crate::base::telling::keeper::line(state) {
        state.log.push_kind(said, crate::state::LineKind::Speech);
    }
    if let Some(said) = crate::base::prosperity::box_waits(state) {
        state.log.push_kind(said, crate::state::LineKind::Speech);
    }
    crate::hint::fire(state, crate::hint::Trigger::ArrivalHome);
    if let Err(err) = crate::start::populate(state) {
        state.log.push(format!("The camp is empty: {err}."));
    }
    // Last, so the camp's own arrival lines do not push hers out of sight.
    for line in arriving {
        state.log.push_kind(line, crate::state::LineKind::Speech);
    }
}

/// For trying a guardian out (`gui --bottom`): a new dive straight to the
/// bottom of the first dungeon that has a guardian in the phase waited for,
/// the player beside it. `false` if there is no such dungeon or no room. No
/// play reaches this.
pub(crate) fn to_bottom(state: &mut GameState) -> bool {
    let phase = state.phase.clone();
    let Some((key, floor, guardians)) =
        crate::dungeon::all(&state.blueprints).find_map(|(key, found)| {
            let guardians: Vec<String> = found
                .bottom_guardians(&phase)
                .into_iter()
                .map(str::to_string)
                .collect();
            (!guardians.is_empty()).then(|| (key.to_string(), found.floors, guardians))
        })
    else {
        return false;
    };
    state.lift_first_dive();
    let dive = state.dives + 1;
    go(state, key, phase, dive, floor);
    let Some(at) = state
        .select::<(&Position, &Made)>()
        .iter()
        .find(|(_, made)| guardians.contains(&made.0))
        .map(|(pos, _)| (pos.x, pos.y))
    else {
        return false;
    };
    let taken: Vec<(i32, i32)> = state
        .select::<&Position>()
        .iter()
        .map(|pos| (pos.x, pos.y))
        .collect();
    let beside = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ]
    .into_iter()
    .map(|(dx, dy)| (at.0 + dx, at.1 + dy))
    .find(|&(x, y)| Tile::is_open(state.board.terrain.get(x, y)) && !taken.contains(&(x, y)));
    let Some(at) = beside else {
        return false;
    };
    let player = state.player();
    crate::command::place(state, player, at);
    crate::fov::update(state);
    true
}

/// Where a new game begins: camp if the content has one, as `layout` has grown it.
pub(crate) fn start(world_seed: u64, camp: &Camp, layout: &CampLayout) -> Floor {
    camp_floor(world_seed, camp, layout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::fixture::player_position;
    use crate::command::Command;
    use crate::entity::Timed;
    use crate::input::PlayerAction;
    use crate::testkit::Kit;
    use crate::testkit::thing;
    use crate::testkit::{bare_state, test_blueprints};
    use crate::time::take_turn;

    /// A new game whose content can build floors, standing on the stairs.
    fn at_the_stairs(seed: u64) -> GameState {
        let mut state = crate::start::new(seed, test_blueprints()).unwrap();
        let stairs = stairs_down(&state);
        let player = state.player();
        state.stand(player, stairs);
        state
    }

    fn stairs_down(state: &GameState) -> (i32, i32) {
        (0..state.board.terrain.height)
            .flat_map(|y| (0..state.board.terrain.width).map(move |x| (x, y)))
            .find(|&(x, y)| state.board.terrain.get(x, y) == Some(&Tile::StairsDown))
            .expect("every floor has stairs down")
    }

    #[test]
    fn going_down_off_the_stairs_is_refused() {
        let mut state = bare_state();
        let before = state.now;
        take_turn(&mut state, PlayerAction::Descend);
        assert_eq!(state.now, before, "no time passed");
        assert_eq!(
            crate::testkit::last_log(&state),
            "There are no stairs down here."
        );
    }
    #[test]
    fn the_stairs_lead_to_a_new_floor_the_same_from_the_same_seed() {
        let mut a = at_the_stairs(9);
        let mut b = at_the_stairs(9);
        let first = a.board.terrain.clone();
        take_turn(&mut a, PlayerAction::Descend);
        take_turn(&mut b, PlayerAction::Descend);
        assert_eq!(
            a.place,
            Place::Floor {
                dungeon: "Test".into(),
                phase: "Still".into(),
                dive: 1,
                floor: 2
            }
        );
        assert_ne!(a.board.terrain, first, "a new floor");
        assert_eq!(a.board.terrain, b.board.terrain);
        let arrived = player_position(&a);
        assert_ne!(
            a.board.terrain.get(arrived.x, arrived.y),
            Some(&Tile::StairsUp)
        );
        assert!(
            has(&a.board.terrain, Tile::StairsUp),
            "the way back is across the floor"
        );
        assert!(
            a.log
                .recent(5)
                .any(|line| line == "You descend to floor 2.")
        );
    }

    #[test]
    fn the_player_brings_what_they_hold_and_their_summons_and_nothing_else() {
        let mut state = at_the_stairs(9);
        let player = state.player();
        let knife = thing("knife").item().carried_by(player).make(&mut state);
        let at = player_position(&state);
        let wolf = thing("wolf")
            .at(at.x + 1, at.y)
            .with(Summoned { owner: player })
            .make(&mut state);
        let stranger = thing("rat").at(at.x - 1, at.y).make(&mut state);
        let effect = thing("haste")
            .with(Timed {
                start: state.now,
                duration: 10_000,
            })
            .attached_to(player)
            .make(&mut state);
        let trip = thing("trip")
            .with(crate::entity::Technique {
                domain: crate::skill::Domain::Martial,
                reach: 1,
                recharge: 0,
                stamina: 0,
                requires: Vec::new(),
                riders: Vec::new(),
                uses: None,
                bonuses: Vec::new(),
                combo: None,
            })
            .attached_to(player)
            .make(&mut state);

        state.run(Command::from(crate::verbs::Descend(player)));
        assert!(state.entity(knife).is_some());
        assert!(state.entity(effect).is_some());
        assert_eq!(crate::technique::known(state.reads(), player), [trip]);
        assert!(!state.entity(stranger).is_some());
        let wolf_at = *state.part::<Position>(wolf).unwrap();
        let player_at = player_position(&state);
        assert!(
            (wolf_at.x - player_at.x).abs() <= 1 && (wolf_at.y - player_at.y).abs() <= 1,
            "the summon arrives beside the player"
        );
        assert_ne!(wolf_at, player_at);
    }

    #[test]
    fn a_save_on_a_lower_floor_loads_there() {
        let mut state = at_the_stairs(9);
        take_turn(&mut state, PlayerAction::Descend);
        let text = crate::save::to_ron(&state).unwrap();
        let loaded = crate::save::from_ron(&text, test_blueprints()).unwrap();
        assert_eq!(
            loaded.place,
            Place::Floor {
                dungeon: "Test".into(),
                phase: "Still".into(),
                dive: 1,
                floor: 2
            }
        );
        assert_eq!(loaded.board.terrain, state.board.terrain);
    }

    #[test]
    fn a_new_floor_is_unknown_ground() {
        let mut state = at_the_stairs(9);
        take_turn(&mut state, PlayerAction::Descend);
        let at = player_position(&state);
        assert_eq!(
            state.board.memory.seen.get(at.x, at.y),
            Some(&true),
            "seen on arrival"
        );
        let seen = (0..state.board.terrain.height)
            .flat_map(|y| (0..state.board.terrain.width).map(move |x| (x, y)))
            .filter(|&(x, y)| state.board.memory.seen.get(x, y) == Some(&true))
            .count();
        let visible = (0..state.board.terrain.height)
            .flat_map(|y| (0..state.board.terrain.width).map(move |x| (x, y)))
            .filter(|&(x, y)| state.board.memory.visible.get(x, y) == Some(&true))
            .count();
        assert_eq!(seen, visible, "nothing remembered from the floor above");
    }

    #[test]
    fn deeper_floors_hold_what_the_dungeon_adds() {
        let goblins = |state: &GameState| {
            state
                .select::<&crate::entity::Name>()
                .iter()
                .filter(|name| name.0 == "goblin")
                .count()
        };
        let mut state = at_the_stairs(9);
        let first = goblins(&state);
        take_turn(&mut state, PlayerAction::Descend);
        assert_eq!(goblins(&state), first + 1, "one more goblin per floor");
    }

    /// The test dungeon, four floors deep with a landing every third.
    fn deep() -> Dungeon {
        Dungeon {
            floors: 4,
            landing_every: 3,
            ..crate::dungeon::tests::test_dungeon()
        }
    }

    fn made(seed: u64, shape: impl FnOnce(&mut Terrain, &mut Pcg64)) -> Terrain {
        use rand::SeedableRng;
        let mut map = crate::assembly::tests::map::room();
        shape(&mut map, &mut Pcg64::seed_from_u64(seed));
        map
    }

    fn tiles_of(map: &Terrain, tile: Tile) -> Vec<(i32, i32)> {
        (0..map.height)
            .flat_map(|y| (0..map.width).map(move |x| (x, y)))
            .filter(|&(x, y)| map.get(x, y) == Some(&tile))
            .collect()
    }

    /// Whether `tiles` form one piece, stepping to `dirs`' neighbours.
    fn joined(tiles: &[(i32, i32)], dirs: &[(i32, i32)]) -> bool {
        let Some(&first) = tiles.first() else {
            return true;
        };
        let mut seen = vec![first];
        let mut open = vec![first];
        while let Some((x, y)) = open.pop() {
            for &(dx, dy) in dirs {
                let p = (x + dx, y + dy);
                if tiles.contains(&p) && !seen.contains(&p) {
                    seen.push(p);
                    open.push(p);
                }
            }
        }
        seen.len() == tiles.len()
    }

    #[test]
    fn a_rift_is_one_connected_line() {
        let (mut long, mut bent) = (0, 0);
        for seed in 0..40 {
            let map = made(seed, |m, r| rift(m, r, 1, (-9, -9), None, Tile::Chasm));
            let tiles = tiles_of(&map, Tile::Chasm);
            assert!(tiles.len() <= 28, "seed {seed}");
            assert!(joined(&tiles, &DIRS8), "seed {seed}: one piece");
            // A wall can cut a rift short; one that ran its length is a line.
            if tiles.len() >= 6 {
                long += 1;
                let (x0, x1) = tiles
                    .iter()
                    .fold((99, -99), |(a, b), t| (a.min(t.0), b.max(t.0)));
                let (y0, y1) = tiles
                    .iter()
                    .fold((99, -99), |(a, b), t| (a.min(t.1), b.max(t.1)));
                assert!((x1 - x0).max(y1 - y0) >= 4, "seed {seed}: a line");
                if x1 - x0 >= 2 && y1 - y0 >= 2 {
                    bent += 1;
                }
            }
        }
        assert!(long >= 10, "most rifts run their length");
        assert!(
            bent * 2 >= long,
            "rifts wander, not a straight band: {bent}/{long}"
        );
    }

    #[test]
    fn a_pool_is_connected_and_sized() {
        for seed in 0..40 {
            let map = made(seed, |m, r| pool(m, r, 1, (-9, -9), None, Tile::DeepWater));
            let tiles = tiles_of(&map, Tile::DeepWater);
            assert!((4..=35).contains(&tiles.len()), "seed {seed}");
            assert!(joined(&tiles, &DIRS4), "seed {seed}: one piece");
        }
    }

    #[test]
    fn a_glade_has_a_solid_core() {
        use rand::SeedableRng;
        for seed in 0..40 {
            let mut map = crate::assembly::tests::map::room();
            let before = map.clone();
            let ((cx, cy), r) = glade_one(&mut map, &mut Pcg64::seed_from_u64(seed)).unwrap();
            for dy in -r..=r {
                for dx in -r..=r {
                    let p = (cx + dx, cy + dy);
                    if dx * dx + dy * dy <= r * r + r && plain(&before, p) {
                        assert_eq!(map.get(p.0, p.1), Some(&Tile::Grass), "seed {seed}");
                    }
                }
            }
        }
    }

    #[test]
    fn rubble_falls_at_the_foot_of_a_wall() {
        for seed in 0..40 {
            let map = made(seed, |m, r| fall(m, r, 1));
            let tiles = tiles_of(&map, Tile::Rubble);
            assert!(tiles.iter().any(|&p| walled(&map, p)), "seed {seed}");
            for &(x, y) in &tiles {
                let near = (-2..=2)
                    .any(|dy| (-2..=2).any(|dx| map.get(x + dx, y + dy) == Some(&Tile::Wall)));
                assert!(near, "seed {seed}: ({x}, {y}) lies far from any wall");
            }
        }
    }

    #[test]
    fn each_shape_is_the_same_from_the_same_seed() {
        let all = |seed| {
            made(seed, |m, r| {
                rift(m, r, 2, (-9, -9), None, Tile::Chasm);
                pool(m, r, 2, (-9, -9), None, Tile::DeepWater);
                glade(m, r, 2);
                fall(m, r, 2);
            })
        };
        assert_eq!(all(3), all(3));
        assert_ne!(all(3), all(4));
    }

    fn has(map: &Terrain, tile: Tile) -> bool {
        (0..map.height).any(|y| (0..map.width).any(|x| map.get(x, y) == Some(&tile)))
    }

    /// `map` with every `tile` back to floor.
    fn without(map: &Terrain, tile: Tile) -> Terrain {
        let mut map = map.clone();
        for y in 0..map.height {
            for x in 0..map.width {
                if map.get(x, y) == Some(&tile) {
                    map.set(x, y, Tile::Floor);
                }
            }
        }
        map
    }

    #[test]
    fn only_landings_have_a_way_back_and_the_bottom_no_way_down() {
        let dungeon = deep();
        let floor = |n| build(9, &dungeon, "Test", "Still", 1, n, None);
        for (n, up, down) in [
            (1, false, true),
            (2, false, true),
            (3, true, true),
            (4, true, false),
        ] {
            let map = floor(n).map;
            assert_eq!(has(&map, Tile::StairsUp), up, "floor {n} up");
            assert_eq!(has(&map, Tile::StairsDown), down, "floor {n} down");
        }
        let landing = floor(3);
        let ups: Vec<_> = (0..landing.map.height)
            .flat_map(|y| (0..landing.map.width).map(move |x| (x, y)))
            .filter(|&(x, y)| landing.map.get(x, y) == Some(&Tile::StairsUp))
            .collect();
        assert_eq!(ups.len(), 1);
        assert_ne!(ups[0], landing.arrival, "not where you arrive");
    }

    #[test]
    fn depth_changes_no_layout_but_the_stairs() {
        let shallow = crate::dungeon::tests::test_dungeon();
        let (a, b) = (
            build(9, &deep(), "Test", "Still", 1, 1, None),
            build(9, &shallow, "Test", "Still", 1, 1, None),
        );
        // The way back stands where the stairs down let it, so compare the
        // layouts with every stairs up read as floor.
        let plain = |map: &Terrain| {
            let mut map = map.clone();
            for y in 0..map.height {
                for x in 0..map.width {
                    if map.get(x, y) == Some(&Tile::StairsUp) {
                        map.set(x, y, Tile::Floor);
                    }
                }
            }
            map
        };
        assert_eq!(plain(&a.map), plain(&b.map));
    }

    #[test]
    fn a_dungeon_without_depth_fails_to_load() {
        let dungeon = Dungeon {
            floors: 0,
            ..crate::dungeon::tests::test_dungeon()
        };
        assert!(crate::dungeon::check("Test", &dungeon, &test_blueprints()).is_err());
    }

    #[test]
    fn chasms_leave_the_stairs_reachable_and_change_nothing_else() {
        let plain = build(
            9,
            &crate::dungeon::tests::test_dungeon(),
            "Test",
            "Still",
            1,
            1,
            None,
        );
        let dungeon = Dungeon {
            chasms: 6.into(),
            ..crate::dungeon::tests::test_dungeon()
        };
        let with = build(9, &dungeon, "Test", "Still", 1, 1, None);
        assert!(has(&with.map, Tile::Chasm));
        assert_eq!(
            without(&with.map, Tile::Chasm),
            plain.map,
            "only chasms differ"
        );
        let stairs = (0..with.map.height)
            .flat_map(|y| (0..with.map.width).map(move |x| (x, y)))
            .find(|&(x, y)| with.map.get(x, y) == Some(&Tile::StairsDown))
            .unwrap();
        // The region walk starts from floor; the arrival is stairs up here.
        let mut walked = with.map.clone();
        walked.set(with.arrival.0, with.arrival.1, Tile::Floor);
        assert!(reachable(&walked, with.arrival, stairs));
        let bottom = build(
            9,
            &Dungeon {
                floors: 1,
                ..dungeon
            },
            "Test",
            "Still",
            1,
            1,
            None,
        );
        assert!(
            !has(&bottom.map, Tile::Chasm),
            "nowhere to fall from the bottom"
        );
    }

    #[test]
    fn walking_into_deep_water_is_refused_at_the_edge() {
        let mut state = bare_state();
        state.board.terrain.set(2, 1, Tile::DeepWater);
        let before = state.now;
        take_turn(&mut state, PlayerAction::Move(crate::input::Dir::E));
        assert_eq!(state.now, before);
        assert_eq!(
            crate::testkit::last_log(&state),
            "You stop at the water's edge."
        );
        assert!(Tile::is_transparent(Some(&Tile::DeepWater)), "seen across");
        assert!(Tile::is_clear(Some(&Tile::DeepWater)), "shot across");
    }

    #[test]
    fn water_leaves_the_stairs_reachable_and_changes_nothing_else() {
        let test = crate::dungeon::tests::test_dungeon;
        let plain = build(9, &test(), "Test", "Still", 1, 1, None);
        let dungeon = Dungeon {
            water: 6.into(),
            ..test()
        };
        let with = build(9, &dungeon, "Test", "Still", 1, 1, None);
        assert!(has(&with.map, Tile::DeepWater));
        assert_eq!(
            without(&with.map, Tile::DeepWater),
            plain.map,
            "only water differs"
        );
        let stairs = (0..with.map.height)
            .flat_map(|y| (0..with.map.width).map(move |x| (x, y)))
            .find(|&(x, y)| with.map.get(x, y) == Some(&Tile::StairsDown))
            .unwrap();
        let mut walked = with.map.clone();
        walked.set(with.arrival.0, with.arrival.1, Tile::Floor);
        assert!(reachable(&walked, with.arrival, stairs));
    }

    #[test]
    fn boulders_stand_in_the_open_leave_the_stairs_reachable_and_change_nothing_else() {
        let test = crate::dungeon::tests::test_dungeon;
        let plain = build(9, &test(), "Test", "Still", 1, 1, None);
        let dungeon = Dungeon {
            boulders: 8.into(),
            ..test()
        };
        let with = build(9, &dungeon, "Test", "Still", 1, 1, None);
        assert!(has(&with.map, Tile::Boulder));
        assert_eq!(
            with.map,
            build(9, &dungeon, "Test", "Still", 1, 1, None).map
        );
        assert_eq!(
            without(&with.map, Tile::Boulder),
            plain.map,
            "only boulders differ"
        );
        assert_ne!(
            with.map.get(with.arrival.0, with.arrival.1),
            Some(&Tile::Boulder)
        );
        let stairs = (0..with.map.height)
            .flat_map(|y| (0..with.map.width).map(move |x| (x, y)))
            .find(|&(x, y)| with.map.get(x, y) == Some(&Tile::StairsDown))
            .unwrap();
        let mut walked = with.map.clone();
        walked.set(with.arrival.0, with.arrival.1, Tile::Floor);
        assert!(reachable(&walked, with.arrival, stairs));
    }

    #[test]
    fn nothing_walks_onto_a_boulder_and_it_is_seen_and_shot_across() {
        let mut state = bare_state();
        state.board.terrain.set(2, 1, Tile::Boulder);
        let before = state.now;
        take_turn(&mut state, PlayerAction::Move(crate::input::Dir::E));
        assert_eq!(state.now, before);
        assert_eq!(crate::testkit::last_log(&state), "You bump into a boulder.");
        let boulder = Some(&Tile::Boulder);
        assert!(Tile::is_transparent(boulder) && Tile::is_clear(boulder));
        assert!(!Tile::is_open(boulder) && !Tile::is_way(boulder) && !Tile::is_drop(boulder));
    }

    #[test]
    fn rubble_covers_only_floor_and_is_the_same_from_the_same_seed() {
        let test = crate::dungeon::tests::test_dungeon;
        let plain = build(9, &test(), "Test", "Still", 1, 1, None);
        let dungeon = Dungeon {
            rubble: 5.into(),
            ..test()
        };
        let with = build(9, &dungeon, "Test", "Still", 1, 1, None);
        assert!(has(&with.map, Tile::Rubble));
        assert_eq!(
            with.map,
            build(9, &dungeon, "Test", "Still", 1, 1, None).map
        );
        assert_eq!(
            without(&with.map, Tile::Rubble),
            plain.map,
            "only rubble differs"
        );
    }

    #[test]
    fn the_player_falls_a_floor_and_is_hurt() {
        let mut state = at_the_stairs(9);
        let player = state.player();
        state.run(Command::from(crate::verbs::Fall(player)));
        assert!(matches!(state.place, Place::Floor { floor: 2, .. }));
        let health = state.part::<crate::entity::Health>(player).unwrap().current;
        assert_eq!(health, 20 - 4);
        let at = player_position(&state);
        assert_eq!(
            state.board.memory.visible.get(at.x, at.y),
            Some(&true),
            "it looks around on landing"
        );
        assert!(
            state
                .log
                .recent(6)
                .any(|line| line == "You fall into the chasm.")
        );
    }

    #[test]
    fn walking_into_a_chasm_is_refused_at_the_edge() {
        let mut state = bare_state();
        state.board.terrain.set(2, 1, Tile::Chasm);
        let before = state.now;
        take_turn(&mut state, PlayerAction::Move(crate::input::Dir::E));
        assert_eq!(state.now, before);
        assert_eq!(
            crate::testkit::last_log(&state),
            "You stop at the edge of the chasm."
        );
    }

    fn at_camp() -> GameState {
        let blueprints =
            crate::camp::with_camp(test_blueprints(), Some(crate::camp::tests::test_camp()));
        crate::start::new(9, blueprints).unwrap()
    }

    fn walk_to_the_entrance(state: &mut GameState) {
        // The test camp's entrance is two steps east of the arrival.
        for _ in 0..2 {
            take_turn(state, PlayerAction::Move(crate::input::Dir::E));
        }
    }

    #[test]
    fn a_new_game_starts_at_a_quiet_camp() {
        let state = at_camp();
        assert_eq!(state.place, Place::Camp);
        assert_eq!(player_position(&state), Position { x: 2, y: 1 });
        assert_eq!(crate::testkit::last_log(&state), "The fire is warm.");
        let others = state.select::<&Position>().iter().count();
        assert_eq!(others, 1, "only the player");
    }

    #[test]
    fn reaching_a_landing_and_coming_home_each_fire_a_hint_once() {
        use crate::hint::{Trigger, shown, teach};
        let mut state = at_camp();
        teach(&mut state, &[Trigger::WayLanding, Trigger::ArrivalHome]);
        walk_to_the_entrance(&mut state);
        take_turn(&mut state, PlayerAction::Descend);
        let player = state.player();
        // Down until a floor with a way back; a dungeon has one before its bottom.
        for _ in 0..12 {
            if shown(&state, Trigger::WayLanding) > 0 {
                break;
            }
            descend(&mut state, player);
        }
        assert_eq!(shown(&state, Trigger::WayLanding), 1);
        assert_eq!(shown(&state, Trigger::ArrivalHome), 0);
        ascend(&mut state, player);
        walk_to_the_entrance(&mut state);
        take_turn(&mut state, PlayerAction::Descend);
        ascend(&mut state, player);
        assert_eq!(shown(&state, Trigger::ArrivalHome), 1);
        assert_eq!(shown(&state, Trigger::WayLanding), 1);
    }

    #[test]
    fn coming_home_from_a_landing_turns_the_phase_one_place_and_says_its_air() {
        let mut state = at_camp();
        walk_to_the_entrance(&mut state);
        take_turn(&mut state, PlayerAction::Descend);
        let player = state.player();
        for _ in 0..12 {
            if state.kept().reached_landing {
                break;
            }
            descend(&mut state, player);
        }
        assert!(state.kept().reached_landing, "the dive reached a landing");
        assert_eq!(state.phase, "Still");
        ascend(&mut state, player);
        assert_eq!(state.phase, "Embers");
        assert!(!state.kept().reached_landing, "the turn is spent");
    }

    #[test]
    fn coming_home_from_a_dive_that_reached_no_landing_leaves_the_phase() {
        // The plain test dungeon makes floor 1 a landing; this one does not.
        let blueprints = crate::camp::with_camp(
            crate::dungeon::with_dungeons(
                test_blueprints(),
                std::collections::BTreeMap::from([("Test".to_string(), deep())]),
            )
            .unwrap(),
            Some(crate::camp::tests::test_camp()),
        );
        let mut state = crate::start::new(9, blueprints).unwrap();
        walk_to_the_entrance(&mut state);
        take_turn(&mut state, PlayerAction::Descend);
        assert!(!state.kept().reached_landing, "floor 1 is no landing");
        let player = state.player();
        ascend(&mut state, player);
        assert_eq!(state.phase, "Still");
    }

    #[test]
    fn camp_to_a_dive_and_back() {
        let mut state = at_camp();
        walk_to_the_entrance(&mut state);
        take_turn(&mut state, PlayerAction::Descend);
        assert_eq!(
            state.place,
            Place::Floor {
                dungeon: "Test".into(),
                phase: "Still".into(),
                dive: 1,
                floor: 1
            }
        );
        assert!(
            state
                .log
                .recent(5)
                .any(|line| line == "You go down into the test caves.")
        );
        let first_dive = state.board.terrain.clone();

        crate::testkit::to_stairs_up(&mut state);
        take_turn(&mut state, PlayerAction::Ascend);
        assert_eq!(state.place, Place::Camp);
        assert_eq!(player_position(&state), Position { x: 2, y: 1 });
        assert!(
            state
                .log
                .recent(5)
                .any(|line| line == "You climb back to camp.")
        );

        walk_to_the_entrance(&mut state);
        take_turn(&mut state, PlayerAction::Descend);
        assert_eq!(state.dives, 2);
        assert_ne!(
            state.board.terrain, first_dive,
            "every dive rerolls its floors"
        );
    }

    #[test]
    fn camp_keeps_what_is_left_there_across_a_dive_and_a_save() {
        let mut state = at_camp();
        let knife = thing("knife").item().at(3, 1).make(&mut state);
        walk_to_the_entrance(&mut state);
        take_turn(&mut state, PlayerAction::Descend);
        assert!(state.entity(knife).is_some());
        assert!(
            state.part::<Position>(knife).is_none(),
            "nothing on a floor sees it"
        );
        let text = crate::save::to_ron(&state).unwrap();
        let blueprints =
            crate::camp::with_camp(test_blueprints(), Some(crate::camp::tests::test_camp()));
        let mut state = crate::save::from_ron(&text, blueprints).unwrap();
        crate::testkit::to_stairs_up(&mut state);
        take_turn(&mut state, PlayerAction::Ascend);
        let left: Vec<(String, Position)> = state
            .select::<(&crate::entity::Name, &Position, &Item)>()
            .iter()
            .map(|(name, &at, _)| (name.0.clone(), at))
            .collect();
        assert_eq!(left, [("knife".to_string(), Position { x: 3, y: 1 })]);
    }

    #[test]
    fn going_up_off_the_stairs_is_refused() {
        let mut state = at_camp();
        let before = state.now;
        take_turn(&mut state, PlayerAction::Ascend);
        assert_eq!(state.now, before);
        assert_eq!(
            crate::testkit::last_log(&state),
            "There are no stairs up here."
        );
    }

    #[test]
    fn a_save_at_camp_loads_at_camp() {
        let mut state = at_camp();
        walk_to_the_entrance(&mut state);
        take_turn(&mut state, PlayerAction::Descend);
        crate::testkit::to_stairs_up(&mut state);
        take_turn(&mut state, PlayerAction::Ascend);
        let text = crate::save::to_ron(&state).unwrap();
        let blueprints =
            crate::camp::with_camp(test_blueprints(), Some(crate::camp::tests::test_camp()));
        let loaded = crate::save::from_ron(&text, blueprints).unwrap();
        assert_eq!(loaded.place, Place::Camp);
        assert_eq!(loaded.dives, 1);
    }

    /// The test dungeon with three more goblins in the embers.
    fn ember_goblins_at_camp() -> GameState {
        let mut dungeon = crate::dungeon::tests::test_dungeon();
        dungeon.encounters.push(crate::dungeon::Encounter {
            phases: vec!["Embers".into()],
            ..crate::dungeon::Encounter::of(&[("Goblin", 1)], 3)
        });
        let blueprints = crate::camp::with_camp(
            crate::dungeon::with_dungeons(
                test_blueprints(),
                std::collections::BTreeMap::from([("Test".to_string(), dungeon)]),
            )
            .unwrap(),
            Some(crate::camp::tests::test_camp()),
        );
        crate::start::new(9, blueprints).unwrap()
    }

    fn goblins(state: &GameState) -> usize {
        state
            .select::<&crate::entity::Name>()
            .iter()
            .filter(|name| name.0 == "goblin")
            .count()
    }

    #[test]
    fn the_phase_decides_what_lives_below_and_holds_for_the_dive() {
        let mut still = ember_goblins_at_camp();
        walk_to_the_entrance(&mut still);
        take_turn(&mut still, PlayerAction::Descend);

        let mut embers = ember_goblins_at_camp();
        embers.phase = "Embers".into();
        walk_to_the_entrance(&mut embers);
        take_turn(&mut embers, PlayerAction::Descend);
        assert!(matches!(&embers.place, Place::Floor { phase, .. } if phase == "Embers"));
        assert!(goblins(&embers) > goblins(&still), "the embers bring more");

        // The dive keeps its phase all the way down.
        let stairs = stairs_down(&embers);
        let player = embers.player();
        embers.stand(player, stairs);
        take_turn(&mut embers, PlayerAction::Descend);
        assert!(matches!(&embers.place, Place::Floor { phase, floor: 2, .. } if phase == "Embers"));
    }

    #[test]
    fn every_dive_rerolls_its_floors() {
        let seed = |dungeon, phase, dive, floor| floor_seed(9, dungeon, phase, dive, floor);
        assert_ne!(seed("Caves", "Still", 1, 2), seed("Caves", "Still", 2, 2));
        assert_ne!(seed("Caves", "Still", 1, 1), seed("Castle", "Still", 1, 1));
        assert_ne!(seed("Caves", "Still", 1, 1), seed("Caves", "Embers", 1, 1));
    }

    fn idol_camp() -> GameState {
        use crate::blueprint::ComponentDef;
        use crate::entity::{Name, Relic};
        let mut state = at_camp();
        state.blueprints = state.blueprints.clone().with_unchecked(
            "Idol",
            vec![
                ComponentDef::Name(Name("idol".into())),
                ComponentDef::Item,
                ComponentDef::Relic(Relic {
                    phase: "Embers".into(),
                }),
            ],
        );
        state
    }

    /// Dives once, with an Idol either carried home or left on the floor.
    fn dive_with_idol(state: &mut GameState, carried: bool) {
        walk_to_the_entrance(state);
        take_turn(state, PlayerAction::Descend);
        let player = state.player();
        let spawn = crate::spawn::Spawn::blueprint("Idol");
        if carried {
            state.spawn(spawn.carried_by(player)).unwrap();
        } else {
            let at = *state.part::<Position>(player).unwrap();
            state.spawn(spawn.at(at.x, at.y)).unwrap();
        }
        crate::testkit::to_stairs_up(state);
        take_turn(state, PlayerAction::Ascend);
    }

    #[test]
    fn relic_home_carried_relic_is_recorded_once_and_logged() {
        use crate::legacy::brought_home;
        let mut state = idol_camp();
        dive_with_idol(&mut state, true);
        assert_eq!(brought_home(&state), ["Idol"]);
        assert!(
            state
                .log
                .recent(50)
                .any(|line| line.contains("You bring the idol home from the embers.")),
        );
        dive_with_idol(&mut state, true);
        assert_eq!(brought_home(&state), ["Idol"]);
        let lines = state
            .log
            .recent(50)
            .filter(|line| line.contains("home from the embers"))
            .count();
        assert_eq!(lines, 1);
    }

    #[test]
    fn relic_home_left_on_the_floor_is_not_recorded() {
        use crate::legacy::brought_home;
        let mut state = idol_camp();
        dive_with_idol(&mut state, false);
        assert!(brought_home(&state).is_empty());
        assert!(
            !state
                .log
                .recent(50)
                .any(|line| line.contains("bring the idol"))
        );
    }

    #[test]
    fn relic_home_survives_save_and_load() {
        use crate::legacy::brought_home;
        let mut state = idol_camp();
        dive_with_idol(&mut state, true);
        let text = crate::save::to_ron(&state).unwrap();
        let loaded = crate::save::from_ron(&text, state.blueprints.clone()).unwrap();
        assert_eq!(brought_home(&loaded), ["Idol"]);
    }

    #[test]
    fn relic_home_reaches_the_record() {
        let mut state = idol_camp();
        dive_with_idol(&mut state, true);
        assert_eq!(crate::legacy::record(&state, "Ana").brought_home, ["Idol"]);
    }
}
