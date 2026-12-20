use hecs::Entity;
use rand::RngExt;
use rand_pcg::Pcg64;

use crate::area;
use crate::entity::{Area, BlocksMovement, Chain, Dead, Health, Hits, Position, Shape, SpawnSeq};
use crate::map::Tile;
use crate::ranged::{self, flight};
use crate::side;
use crate::state::{GameState, Reads};

use super::Ready;

/// Where a cast at a tile goes and whom it catches: one answer for the cast
/// and for the aim preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Footprint {
    /// The bolt's flight, or a burst's before it bursts; empty for shapes
    /// that don't fly.
    pub path: Vec<(i32, i32)>,
    /// Where a missile comes down, or the aimed tile for the rest.
    pub landing: (i32, i32),
    /// The tiles an area covers, nearest its centre first; empty for a bolt.
    pub area: Vec<(i32, i32)>,
    /// Where falloff is measured from.
    pub centre: (i32, i32),
    /// The creatures it affects, in `SpawnSeq` order (a chain's in the order
    /// it leaps).
    pub caught: Vec<Entity>,
    /// Where its summons appear, in the order they are called.
    pub placed: Vec<(i32, i32)>,
}

/// A bolt: a spell that flies its line to its first victim, with a strike and
/// no `Area` (a `Burst` is an area, so a fireball is not one). Cover stops
/// these and no other spell (docs/plans/ranged.md).
pub(crate) fn is_missile(ready: &Ready) -> bool {
    ready.strike.is_some() && ready.area.is_none()
}

/// The chance, out of 10 000, that a boulder beside the bolt's first victim
/// stops it. A chain checks its first leg only. Shared by the cast and the aim
/// preview, so they agree.
pub(crate) fn cover_bp(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    footprint: &Footprint,
) -> u32 {
    let covered = is_missile(ready)
        && footprint
            .caught
            .first()
            .and_then(|&first| ranged::position(state, first))
            .zip(ranged::position(state, actor))
            .is_some_and(|(victim, from)| ranged::in_cover(state, from, victim));
    if covered {
        ranged::COVER_BP.unsigned_abs()
    } else {
        0
    }
}

/// `rng` is the spell stream, which placing summons draws from: the cast
/// passes the real one, a preview a clone, so both place them alike.
pub(crate) fn footprint(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    at: (i32, i32),
    rng: &mut Pcg64,
) -> Option<Footprint> {
    let from = ranged::position(state, actor)?;
    let shape = ready.area.map(|area| area.shape);
    // Bolts and bursts fly; a spell that only summons is placed, not thrown.
    let flies = match shape {
        None => ready.strike.is_some(),
        Some(Shape::Burst { .. }) => true,
        Some(Shape::Cone | Shape::Beam | Shape::Nova { .. }) => false,
    };
    let flight = flies.then(|| flight(state, actor, from, at, ready.range));
    let landing = flight.as_ref().map_or(at, |flight| flight.landing);
    let mut path = flight
        .as_ref()
        .map_or_else(Vec::new, |flight| flight.path.clone());
    let (tiles, centre, mut caught) = match ready.area {
        Some(area) => {
            let cover = cover(state, actor, area, from, landing, ready.range);
            (cover.tiles, cover.centre, cover.caught)
        }
        None => {
            let hit = flight.as_ref().and_then(|flight| flight.hit);
            (Vec::new(), landing, hit.into_iter().collect())
        }
    };
    if let (None, Some(chain)) = (ready.area, ready.chain) {
        jump(state, actor, chain, &mut caught, &mut path);
    }
    let placed = ready.summon.map_or_else(Vec::new, |summon| {
        placement(state, landing, summon.count, rng)
    });
    Some(Footprint {
        path,
        landing,
        area: tiles,
        centre,
        caught,
        placed,
    })
}

/// Carries a bolt on from its last victim to the nearest enemy of `actor`
/// not yet hit, within `chain.reach` and with open ground between (ties by
/// `SpawnSeq`), up to `chain.jumps` times. Each jump's line joins `path`, so
/// the animation follows it.
fn jump(
    state: &GameState,
    actor: Entity,
    chain: Chain,
    caught: &mut Vec<Entity>,
    path: &mut Vec<(i32, i32)>,
) {
    let world = &state.world;
    let creatures: Vec<(Entity, (i32, i32), SpawnSeq)> = state
        .select::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, _, _)| other != actor && side::enemies(Reads::of(world), actor, other))
        .map(|(other, pos, seq)| (other, (pos.x, pos.y), *seq))
        .collect();
    for _ in 0..chain.jumps {
        let Some(&last) = caught.last() else {
            return;
        };
        let Some(from) = ranged::position(state, last) else {
            return;
        };
        let next = creatures
            .iter()
            .filter(|(other, at, _)| {
                !caught.contains(other)
                    && ranged::distance(from, *at) <= chain.reach
                    && ranged::line(from, *at)
                        .into_iter()
                        .all(|(x, y)| Tile::is_transparent(state.map.get(x, y)))
            })
            .min_by_key(|(_, at, seq)| (ranged::distance(from, *at), *seq));
        let Some(&(next, at, _)) = next else {
            return;
        };
        path.extend(ranged::line(from, at));
        caught.push(next);
    }
}

/// How far from the aimed spot a summon may appear.
const SUMMON_REACH: i32 = 2;

/// Up to `count` free tiles nearest `at`: open ground in view of it, within
/// `SUMMON_REACH`, with no creature or blocker. Tiles equally near are
/// shuffled from the spell stream, ring by ring and only as far as needed,
/// so where summons appear is fair but seeded.
fn placement(state: &GameState, at: (i32, i32), count: u32, rng: &mut Pcg64) -> Vec<(i32, i32)> {
    let count = count as usize;
    let ring = |(x, y): (i32, i32)| (x - at.0).pow(2) + (y - at.1).pow(2);
    let mut free: Vec<(i32, i32)> = area::tiles(
        &state.map,
        Shape::Nova {
            radius: SUMMON_REACH,
        },
        at,
        at,
        0,
    )
    .into_iter()
    .filter(|&tile| !occupied(state.reads(), tile))
    .collect();
    let mut start = 0;
    while start < free.len() && start < count {
        let key = ring(free[start]);
        let end = free[start..]
            .iter()
            .position(|&tile| ring(tile) != key)
            .map_or(free.len(), |len| start + len);
        let group = &mut free[start..end];
        for i in (1..group.len()).rev() {
            group.swap(i, rng.random_range(0..=i));
        }
        start = end;
    }
    free.truncate(count);
    free
}

pub(crate) fn occupied(reads: Reads<'_>, tile: (i32, i32)) -> bool {
    reads
        .select::<(&Position, Option<&Health>, Option<&BlocksMovement>)>()
        .without::<&Dead>()
        .iter()
        .any(|(pos, health, blocks)| {
            (pos.x, pos.y) == tile && (health.is_some() || blocks.is_some())
        })
}

/// The ground an area covers and who it affects there.
pub(crate) struct Cover {
    /// Nearest the centre first.
    pub tiles: Vec<(i32, i32)>,
    /// Where falloff is measured from.
    pub centre: (i32, i32),
    /// In `SpawnSeq` order.
    pub caught: Vec<Entity>,
}

/// What `area` covers from `from` toward `aim` (out to `range`): one answer
/// for spells and techniques (ADR 0024).
pub(crate) fn cover(
    state: &GameState,
    actor: Entity,
    area: Area,
    from: (i32, i32),
    aim: (i32, i32),
    range: i32,
) -> Cover {
    let tiles = area::tiles(&state.map, area.shape, from, aim, range);
    Cover {
        caught: caught(state.reads(), actor, area.hits, &tiles),
        centre: area::centre(area.shape, from, aim),
        tiles,
    }
}

/// Living creatures standing on `tiles` whom `hits` lets the spell affect,
/// in `SpawnSeq` order.
pub(crate) fn caught(
    reads: Reads<'_>,
    caster: Entity,
    hits: Hits,
    tiles: &[(i32, i32)],
) -> Vec<Entity> {
    let mut standing: Vec<(SpawnSeq, Entity)> = reads
        .select::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(_, pos, _)| tiles.contains(&(pos.x, pos.y)))
        .map(|(entity, _, seq)| (*seq, entity))
        .collect();
    standing.sort_by_key(|&(seq, _)| seq);
    let ours = side::side(reads, caster);
    standing
        .into_iter()
        .map(|(_, entity)| entity)
        .filter(|&entity| match hits {
            Hits::All => true,
            Hits::Enemies => side::side(reads, entity) != ours,
            Hits::Allies => side::side(reads, entity) == ours,
        })
        .collect()
}
