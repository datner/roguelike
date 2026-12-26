//! Household mode: one household settled on a land made to order, so a placement bug shows in
//! seconds instead of inside a whole grown camp. The land is a small site with a road in, an
//! entrance, and whatever the spec asks for: rock, a lake, a desire path cut across it, a cliff.
//! The generator is the game's (`camp::settle`); only the ground is the lab's.

use std::fmt::Write as _;

use game::blueprint::Blueprints;
use game::camp::wear::{self, PATH};
use game::camp::{Camp, CampLayout, CellSet, settlement};
use game::map::{Terrain, Tile};

use crate::{Grown, Picture, export, grow_on, lots_text, picture};

/// How big the made land is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Medium, Size::Large];

    pub fn name(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Medium => "medium",
            Size::Large => "large",
        }
    }

    fn dims(self) -> (i32, i32) {
        match self {
            Size::Small => (36, 22),
            Size::Medium => (60, 34),
            Size::Large => (90, 46),
        }
    }
}

/// What the made land has on it, beside floor, a road in and an entrance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Land {
    pub size: Size,
    /// Scattered rock and boulders.
    pub rocks: bool,
    /// A lake of deep water.
    pub lake: bool,
    /// A worn path cutting across the land, which lots must not be cut over.
    pub path: bool,
    /// A chasm along the east edge.
    pub cliff: bool,
}

impl Land {
    pub fn plain(size: Size) -> Self {
        Self {
            size,
            rocks: false,
            lake: false,
            path: false,
            cliff: false,
        }
    }

    /// Everything at once: the worst land the lab can make.
    pub fn rough(size: Size) -> Self {
        Self {
            size,
            rocks: true,
            lake: true,
            path: true,
            cliff: true,
        }
    }

    /// The land as a flag line, for an export's header.
    pub fn describe(&self) -> String {
        let mut out = self.size.name().to_string();
        for (on, word) in [
            (self.rocks, "rocks"),
            (self.lake, "lake"),
            (self.path, "path"),
            (self.cliff, "cliff"),
        ] {
            if on {
                out.push(' ');
                out.push_str(word);
            }
        }
        out
    }
}

/// A splitmix64 step: the lab's own scatter, so rocks need no rng crate and a seed lays the
/// same land every time.
fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn below(state: &mut u64, n: i32) -> i32 {
    i32::try_from(next(state) % u64::try_from(n.max(1)).unwrap_or(1)).unwrap_or(0)
}

/// The made land: `camp` to settle on and an empty layout, with the desire path already worn
/// when asked for.
pub fn land(spec: &Land, seed: u64) -> (Camp, CampLayout) {
    let (w, h) = spec.size.dims();
    let mut rng = seed ^ 0xCA3B_1AB0;
    let mut map = Terrain::new(w, h, Tile::Floor);
    for y in 0..h {
        for x in 0..w {
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                map.set(x, y, Tile::Wall);
            }
        }
    }
    if spec.cliff {
        for y in 1..h - 1 {
            for x in w - 4..w - 1 {
                map.set(x, y, Tile::Chasm);
            }
        }
    }
    if spec.lake {
        let (cx, cy) = (w / 4, h / 3);
        let (rx, ry) = (w / 8 + 2, h / 6 + 1);
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let (dx, dy) = (
                    f64::from(x - cx) / f64::from(rx),
                    f64::from(y - cy) / f64::from(ry),
                );
                if dx * dx + dy * dy <= 1.0 {
                    map.set(x, y, Tile::DeepWater);
                }
            }
        }
    }
    if spec.rocks {
        for _ in 0..w * h / 120 {
            let (cx, cy) = (2 + below(&mut rng, w - 4), 2 + below(&mut rng, h - 4));
            let reach = below(&mut rng, 3);
            if reach == 0 {
                map.set(cx, cy, Tile::Boulder);
                continue;
            }
            for y in cy - reach..=cy + reach {
                for x in cx - reach..=cx + reach {
                    if (x - cx).abs() + (y - cy).abs() <= reach + 1
                        && map.get(x, y) == Some(&Tile::Floor)
                    {
                        map.set(x, y, Tile::Wall);
                    }
                }
            }
        }
    }
    // The road comes in from the south edge to the middle, two wide, as the shipped camp's does.
    let (rx, top) = (w / 2, h * 2 / 5);
    let mut road = CellSet::new(w, h);
    for y in top..h {
        for x in rx..rx + 2 {
            map.set(x, y, Tile::Floor);
            road.insert((x, y));
        }
    }
    let arrival = (rx, top - 1);
    let entrance = (w - 8, 3);
    let keep_open = |map: &mut Terrain, (cx, cy): (i32, i32)| {
        for y in cy - 1..=cy + 1 {
            for x in cx - 1..=cx + 1 {
                map.set(x, y, Tile::Floor);
            }
        }
    };
    keep_open(&mut map, arrival);
    keep_open(&mut map, entrance);
    map.set(entrance.0, entrance.1, Tile::StairsDown);
    let mut layout = CampLayout::empty(w, h);
    if spec.path {
        // Walked as people would: the game's own cheapest way from the west side of the land to
        // the entrance, so it bends round a lake or rock instead of ending at its edge.
        let mut goal = CellSet::new(w, h);
        goal.insert(entrance);
        let from = (2, h * 3 / 4);
        if let Some(way) = wear::route(&map, &layout, from, &goal) {
            for (x, y) in way {
                if let Ok(i) = usize::try_from(y * w + x)
                    && let Some(worn) = layout.wear.get_mut(i)
                {
                    *worn = PATH;
                }
            }
        }
    }
    let camp = Camp::made(map, arrival, vec![(entrance, "Caves".to_string())], road);
    (camp, layout)
}

/// The households the catalogue holds, by id.
pub fn household_ids(blueprints: &Blueprints) -> Vec<String> {
    settlement(blueprints)
        .households
        .iter()
        .map(|household| household.id.clone())
        .collect()
}

/// Settles `n` of household `id` on the land `spec` makes.
pub fn settle_on(
    blueprints: &Blueprints,
    spec: &Land,
    id: &str,
    seed: u64,
    n: usize,
) -> Result<(Camp, Grown), String> {
    let (camp, layout) = land(spec, seed);
    grow_on(blueprints, camp, layout, seed, n, Some(id))
}

/// Household mode as a picture: the land with its household grown.
pub fn lab_picture(
    blueprints: &Blueprints,
    spec: &Land,
    id: &str,
    seed: u64,
    n: usize,
) -> Result<(Picture, Grown), String> {
    let (camp, grown) = settle_on(blueprints, spec, id, seed, n)?;
    Ok((picture(blueprints, &camp, &grown.layout), grown))
}

/// Household mode as text: the land, the lots, who settled and why the rest waited.
pub fn household_export(
    blueprints: &Blueprints,
    spec: &Land,
    id: &str,
    seed: u64,
    n: usize,
) -> Result<String, String> {
    let (pic, grown) = lab_picture(blueprints, spec, id, seed, n)?;
    let mut extra = lots_text(&pic);
    extra.push_str("\nlog:\n");
    for line in &grown.log {
        let _ = writeln!(extra, "  {line}");
    }
    Ok(export(
        &format!(
            "household {id} on {} land, seed {seed}, {} settled",
            spec.describe(),
            grown.settled
        ),
        &pic,
        &extra,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fixtures, load};

    /// Every household settles somewhere on every land the lab can make, or says why not: the
    /// lab never panics and a refusal is a log line, never an error.
    #[test]
    fn every_land_grows_every_household_or_says_why() {
        let blueprints = load(&fixtures()).unwrap();
        for id in household_ids(&blueprints) {
            for size in Size::ALL {
                for spec in [Land::plain(size), Land::rough(size)] {
                    let (_, grown) = settle_on(&blueprints, &spec, &id, 3, 2).unwrap();
                    // A `once` household stops after one; the rest log a line per cycle.
                    assert!(
                        (1..=2).contains(&grown.log.len()),
                        "{id} on {}",
                        spec.describe()
                    );
                }
            }
        }
    }

    /// A garden grows from the house's own ground: the healer of seed 4 once ran a row up a
    /// one-wide neck into a far arm of her lot, hanging off nothing.
    #[test]
    fn a_garden_never_runs_off_down_a_neck() {
        let blueprints = load(&crate::live()).unwrap();
        let (_, grown) =
            settle_on(&blueprints, &Land::plain(Size::Small), "the healer", 4, 1).unwrap();
        let back = &grown.layout.households[0].back;
        let strays: Vec<_> = back.iter().filter(|((_, y), _)| *y < 8).collect();
        assert!(strays.is_empty(), "garden up the neck: {strays:?}");
    }

    #[test]
    fn a_land_is_the_same_for_the_same_seed() {
        let a = land(&Land::rough(Size::Medium), 7);
        let b = land(&Land::rough(Size::Medium), 7);
        assert_eq!(a.0, b.0);
        assert_eq!(a.1, b.1);
    }
}
