//! Which tiles a spell's `Shape` covers (ADR 0014): pure functions of the
//! map, the caster's tile and the aimed tile, so a cast and its preview cover
//! the same ground. Walls block. Tiles come nearest the centre first (ties by
//! row, then column), which is also the order an area is animated in.

use crate::base::entity::Shape;
use crate::base::fov;
use crate::base::map::{Terrain, Tile};
use crate::base::ranged::{distance, line};

/// The tiles `shape` covers, cast from `caster` at `aim`, reaching `range`
/// (cones and beams). For a burst, `aim` is where the missile landed: the
/// flight is the caller's, so it can stop at a creature.
pub fn tiles(
    terrain: &Terrain,
    shape: Shape,
    caster: (i32, i32),
    aim: (i32, i32),
    range: i32,
) -> Vec<(i32, i32)> {
    let mut tiles = match shape {
        Shape::Burst { radius } => ball(terrain, aim, radius),
        Shape::Nova { radius } => ball(terrain, caster, radius),
        Shape::Cone => cone(terrain, caster, aim, range),
        Shape::Beam => beam(terrain, caster, aim, range),
    };
    let from = centre(shape, caster, aim);
    tiles.sort_by_key(|&(x, y)| (squared(from, (x, y)), y, x));
    tiles
}

/// Where `shape` is measured from: falloff counts tiles from here.
pub fn centre(shape: Shape, caster: (i32, i32), aim: (i32, i32)) -> (i32, i32) {
    match shape {
        Shape::Burst { .. } => aim,
        Shape::Nova { .. } | Shape::Cone | Shape::Beam => caster,
    }
}

fn squared(from: (i32, i32), to: (i32, i32)) -> i32 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    dx * dx + dy * dy
}

/// Within `radius` of `from` on a circle rounded outward by half a tile, so
/// radius 1 is the 3×3 block and larger radii are round.
fn within(from: (i32, i32), to: (i32, i32), radius: i32) -> bool {
    squared(from, to) <= radius * radius + radius
}

/// Open tiles around `from`, within `radius`, that `from` can see: the
/// symmetric shadowcast of `fov`, so an area never reaches round a corner.
fn seen_around(terrain: &Terrain, from: (i32, i32), radius: i32) -> Vec<(i32, i32)> {
    // One ring further, since `fov`'s circle is the unrounded one.
    let seen = fov::compute(terrain, from, radius + 1);
    let mut tiles = Vec::new();
    for y in from.1 - radius..=from.1 + radius {
        for x in from.0 - radius..=from.0 + radius {
            if within(from, (x, y), radius)
                && seen.get(x, y).copied().unwrap_or(false)
                && Tile::is_clear(terrain.get(x, y))
            {
                tiles.push((x, y));
            }
        }
    }
    tiles
}

fn ball(terrain: &Terrain, centre: (i32, i32), radius: i32) -> Vec<(i32, i32)> {
    seen_around(terrain, centre, radius.max(0))
}

/// Tiles in view of the caster, out to `range`, no more than 45° off the line
/// toward `aim`. Integer test: the angle's cosine squared is at least ½.
fn cone(terrain: &Terrain, caster: (i32, i32), aim: (i32, i32), range: i32) -> Vec<(i32, i32)> {
    let toward = (i64::from(aim.0 - caster.0), i64::from(aim.1 - caster.1));
    if toward == (0, 0) {
        return Vec::new();
    }
    let length = toward.0 * toward.0 + toward.1 * toward.1;
    seen_around(terrain, caster, range.max(0))
        .into_iter()
        .filter(|&tile| {
            let v = (i64::from(tile.0 - caster.0), i64::from(tile.1 - caster.1));
            let dot = v.0 * toward.0 + v.1 * toward.1;
            dot > 0 && 2 * dot * dot >= (v.0 * v.0 + v.1 * v.1) * length
        })
        .collect()
}

/// The line from the caster through `aim`, carried on to `range` tiles,
/// stopping before the first wall.
fn beam(terrain: &Terrain, caster: (i32, i32), aim: (i32, i32), range: i32) -> Vec<(i32, i32)> {
    let step = distance(caster, aim);
    if step == 0 {
        return Vec::new();
    }
    // Far enough along the same line that `range` tiles fit before it.
    let reach = range.max(0) / step + 1;
    let far = (
        caster.0 + (aim.0 - caster.0) * reach,
        caster.1 + (aim.1 - caster.1) * reach,
    );
    line(caster, far)
        .into_iter()
        .take(range.max(0) as usize)
        .take_while(|&(x, y)| Tile::is_clear(terrain.get(x, y)))
        .collect()
}
