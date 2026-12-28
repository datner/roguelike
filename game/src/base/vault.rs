//! Vaults (docs/plans/vaults.md): `data/vaults/<Key>.ron`, one handmade layout each, with the creatures and things it lays. Checked at load with the blueprints, so a bad layout fails there, never on a floor.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use rand::RngExt;
use rand_pcg::Pcg64;
use serde::Deserialize;

use crate::base::blueprint::BlueprintError;
use crate::base::blueprints::Blueprints;
use crate::base::dive::floor_seed;
use crate::base::dungeon::Dungeon;
use crate::base::rarity::Rarities;
use crate::map::{Grid, Terrain, Tile};
use crate::zone::mix;

/// The one-armed man's vaults, placed by code on a first dive, never rolled (docs/plans/vaults.md, Decisions).
pub const FIRST_DIVE: [&str; 2] = ["LostArm", "FirstSign"];
/// The largest a layout may be, in cells, each way.
pub const MAX_SIDE: usize = 20;
/// Top-left corners tried for a vault on one floor before it is dropped.
pub const SITE_TRIES: usize = 40;
/// How far, at least, a footprint stays from the arrival and the stairs down.
pub const VAULT_CLEARANCE: i32 = 6;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vault {
    pub layout: Vec<String>,
    #[serde(default)]
    pub things: BTreeMap<char, Thing>,
    #[serde(default)]
    pub dungeons: Vec<String>,
    #[serde(default = "any_floor")]
    pub floors: (u32, u32),
    #[serde(default)]
    pub phases: Vec<String>,
    /// None: `Rarities::commonest`.
    #[serde(default)]
    pub rarity: Option<String>,
    #[serde(default = "one")]
    pub weight: u32,
    #[serde(default)]
    pub site: Site,
}

pub use crate::base::floor::{Placed, Thing};

/// What `build` may stamp: the content's vaults and rarities, and whether
/// the first dive's two are due (`GameState.kept.first_dive_fixed`).
pub(crate) struct Stamp<'a> {
    pub vaults: &'a BTreeMap<String, Vault>,
    pub rarities: &'a Rarities,
    pub first: bool,
}

/// Where a vault sits: off in a corner of the floor, or on the way to the stairs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum Site {
    #[default]
    Aside,
    OnTheWay,
}

fn any_floor() -> (u32, u32) {
    (1, 999)
}

fn one() -> u32 {
    1
}

/// What a layout character lays. The characters are read here and nowhere else.
pub(crate) enum Mark {
    /// ' ': left as the generator made it.
    Keep,
    Tile(Tile),
    /// Any other character: a key of `things`.
    Thing(char),
}

pub(crate) fn mark(ch: char) -> Mark {
    match ch {
        ' ' => Mark::Keep,
        '#' => Mark::Tile(Tile::Wall),
        '.' => Mark::Tile(Tile::Floor),
        '+' => Mark::Tile(Tile::Door),
        ':' => Mark::Tile(Tile::Chasm),
        '~' => Mark::Tile(Tile::DeepWater),
        '"' => Mark::Tile(Tile::Grass),
        ',' => Mark::Tile(Tile::Rubble),
        '0' => Mark::Tile(Tile::Boulder),
        '|' => Mark::Tile(Tile::Rope),
        '=' => Mark::Tile(Tile::Slit),
        other => Mark::Thing(other),
    }
}

/// Handmade layouts stamped into floors (`data/vaults/`,
/// docs/plans/vaults.md); none for content without.
pub fn vaults(blueprints: &Blueprints) -> &BTreeMap<String, Vault> {
    static NONE: BTreeMap<String, Vault> = BTreeMap::new();
    blueprints
        .table::<Vaults>()
        .map_or(&NONE, |vaults| &vaults.0)
}

/// The assembly's load step for vaults: checked against the blueprints,
/// dungeons and rarities (so after them), then kept.
pub(crate) fn install(
    blueprints: &mut Blueprints,
    content: &crate::base::content::Content,
) -> Result<(), BlueprintError> {
    let table = content.require::<Vaults>()?.0.clone();
    *blueprints = with_vaults(std::mem::take(blueprints), table)?;
    Ok(())
}

/// `blueprints` with `table` as their vaults, each checked.
pub fn with_vaults(
    mut blueprints: Blueprints,
    table: BTreeMap<String, Vault>,
) -> Result<Blueprints, BlueprintError> {
    for (key, vault) in &table {
        check(key, vault, &blueprints)?;
    }
    blueprints.insert_table(Vaults(table));
    Ok(blueprints)
}

/// Every rule a vault must keep, in the order they are reported.
pub(crate) fn check(
    key: &str,
    vault: &Vault,
    blueprints: &Blueprints,
) -> Result<(), BlueprintError> {
    let bad = |why: String| BlueprintError::BadVault {
        vault: key.to_string(),
        why,
    };
    let Some(first) = vault.layout.first().filter(|row| !row.is_empty()) else {
        return Err(bad("the layout is empty".into()));
    };
    let width = first.chars().count();
    let height = vault.layout.len();
    if vault.layout.iter().any(|row| row.chars().count() != width) {
        return Err(bad(
            "every row of the layout must be as long as the first".into()
        ));
    }
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(bad(format!(
            "the layout is larger than {MAX_SIDE}×{MAX_SIDE}"
        )));
    }
    for ch in vault.layout.iter().flat_map(|row| row.chars()) {
        if matches!(mark(ch), Mark::Thing(_)) && !vault.things.contains_key(&ch) {
            return Err(bad(format!("{ch:?} is neither a tile nor a key of things")));
        }
    }
    for ch in vault.things.keys() {
        if !matches!(mark(*ch), Mark::Thing(_)) {
            return Err(bad(format!(
                "{ch:?} is a tile and cannot be a key of things"
            )));
        }
    }
    for thing in vault.things.values() {
        match (&thing.blueprint, &thing.find) {
            (Some(name), None) => {
                if blueprints.id(name).is_none() {
                    return Err(bad(format!("things names unknown blueprint {name:?}")));
                }
            }
            (None, Some(roll)) => {
                if let Some(least) = &roll.least
                    && !blueprints.rarities().knows(least)
                {
                    return Err(bad(format!("a find asks for unknown rarity {least:?}")));
                }
            }
            _ => {
                return Err(bad("a thing needs exactly one of blueprint and find".into()));
            }
        }
        if thing.offered && thing.find.is_none() {
            return Err(bad("only a find can be offered".into()));
        }
    }
    if vault.floors.0 == 0 || vault.floors.0 > vault.floors.1 {
        return Err(bad(
            "floors must start at 1 and not end before they start".into()
        ));
    }
    if let Some(rarity) = &vault.rarity
        && !blueprints.rarities().knows(rarity)
    {
        return Err(bad(format!("rarity {rarity:?} is not in rarity.ron")));
    }
    if vault.weight == 0 {
        return Err(bad("weight must be above 0".into()));
    }
    for dungeon in &vault.dungeons {
        if crate::base::dungeon::dungeon(blueprints, dungeon).is_none() {
            return Err(bad(format!("names unknown dungeon {dungeon:?}")));
        }
    }
    // A space on the border does not count: what the generator keeps there is unknown.
    let way_in = vault.layout.iter().enumerate().any(|(y, row)| {
        row.chars().enumerate().any(|(x, ch)| {
            let border = y == 0 || y + 1 == height || x == 0 || x + 1 == width;
            border
                && match mark(ch) {
                    Mark::Keep => false,
                    Mark::Thing(_) => true,
                    Mark::Tile(tile) => Tile::is_open(Some(&tile)),
                }
        })
    });
    if !way_in {
        return Err(bad("no way in: no open tile on the layout's border".into()));
    }
    Ok(())
}

/// The vaults as a content table (a local type, so `Table` is not orphaned).
#[derive(Debug, Clone)]
pub struct Vaults(pub BTreeMap<String, Vault>);

impl std::ops::Deref for Vaults {
    type Target = BTreeMap<String, Vault>;

    fn deref(&self) -> &BTreeMap<String, Vault> {
        &self.0
    }
}

/// `vaults/*.ron` when the folder exists, else none.
impl crate::content::Table for Vaults {
    const NAME: &'static str = "vaults";

    fn needs() -> Vec<std::any::TypeId> {
        crate::content::after_damage_types()
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        crate::content::folder(src, "vaults").map(Self)
    }
}

/// Whether `vault` may be rolled on this floor of this dungeon in this phase.
pub(crate) fn applies(vault: &Vault, dungeon_key: &str, floor: u32, phase: &str) -> bool {
    (vault.dungeons.is_empty() || vault.dungeons.iter().any(|d| d == dungeon_key))
        && (vault.floors.0..=vault.floors.1).contains(&floor)
        && (vault.phases.is_empty() || vault.phases.iter().any(|p| p == phase))
}

/// The tile of a thing of the first dive's `FirstSign` vault in the player's view, if one is:
/// the hint fires on it and a frontend points its notice there (`Fx::Sign`).
pub(crate) fn sign_seen(state: &crate::base::state::GameState) -> Option<(i32, i32)> {
    state
        .vaults()
        .iter()
        .filter(|placed| placed.key == FIRST_DIVE[1])
        .flat_map(|placed| placed.things.iter())
        .map(|(tile, _)| *tile)
        .find(|(x, y)| state.board.memory.visible.get(*x, *y) == Some(&true))
}

/// The floor of this dive that holds the `index`th of `FIRST_DIVE`: one of those above the
/// dungeon's first landing, picked from the dive's own seed so no stream is drawn and every
/// floor agrees without seeing the others.
pub(crate) fn first_dive_floor(
    dungeon: &Dungeon,
    world_seed: u64,
    dungeon_key: &str,
    phase: &str,
    dive: u32,
    index: u64,
) -> Option<u32> {
    let above = (1..)
        .take(crate::MAX_ITERATIONS)
        .take_while(|&f| !dungeon.is_landing(f))
        .count();
    let count = u64::try_from(above).ok().filter(|&n| n > 0)?;
    let pick = mix(floor_seed(world_seed, dungeon_key, phase, dive, 1), index) % count;
    u32::try_from(1 + pick).ok()
}

/// `n % 4` quarter turns clockwise, mirrored left to right first when `n >= 4`.
pub(crate) fn orient(layout: &[Vec<char>], n: u8) -> Vec<Vec<char>> {
    let mut out = layout.to_vec();
    if n >= 4 {
        for row in &mut out {
            row.reverse();
        }
    }
    for _ in 0..n % 4 {
        let height = out.len();
        let width = out.first().map_or(0, Vec::len);
        out = (0..width)
            .map(|c| (0..height).rev().map(|r| out[r][c]).collect())
            .collect();
    }
    out
}

fn walkable(tile: Option<&Tile>) -> bool {
    Tile::is_open(tile) || matches!(tile, Some(Tile::Door))
}

fn far_from(tile: (i32, i32), other: (i32, i32), by: i32) -> bool {
    (tile.0 - other.0).abs().max((tile.1 - other.1).abs()) >= by
}

/// Breadth-first from `from`, 8-way over walkable tiles, never stepping on `avoid`: each
/// reached tile holds the one it was reached from (the start, itself). No RNG.
fn walk(
    terrain: &Terrain,
    from: (i32, i32),
    avoid: &BTreeSet<(i32, i32)>,
) -> Grid<Option<(i32, i32)>> {
    let mut came = Grid::new(terrain.width, terrain.height, None);
    came.set(from.0, from.1, Some(from));
    let mut queue = VecDeque::from([from]);
    let mut steps = 0usize;
    while let Some((x, y)) = queue.pop_front() {
        steps += 1;
        if steps > crate::MAX_ITERATIONS {
            break;
        }
        for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
            let next = (x + dx, y + dy);
            if (dx, dy) != (0, 0)
                && !avoid.contains(&next)
                && walkable(terrain.get(next.0, next.1))
                && came.get(next.0, next.1) == Some(&None)
            {
                came.set(next.0, next.1, Some((x, y)));
                queue.push_back(next);
            }
        }
    }
    came
}

/// The shortest walk between `from` and `to`, if there is one: both ends included, listed from
/// `to` back to `from`.
pub(crate) fn shortest(
    terrain: &Terrain,
    from: (i32, i32),
    to: (i32, i32),
) -> Option<Vec<(i32, i32)>> {
    let came = walk(terrain, from, &BTreeSet::new());
    let mut path = vec![to];
    let mut at = to;
    let mut steps = 0usize;
    while at != from {
        steps += 1;
        if steps > crate::MAX_ITERATIONS {
            return None;
        }
        at = (*came.get(at.0, at.1)?)?;
        path.push(at);
    }
    Some(path)
}

/// Lays `layout` with its top-left at `corner`; the spaces keep what the map had.
pub(crate) fn stamp(
    terrain: &mut Terrain,
    key: &str,
    vault: &Vault,
    layout: &[Vec<char>],
    corner: (i32, i32),
) -> Placed {
    let mut placed = Placed {
        key: key.to_string(),
        footprint: Vec::new(),
        things: Vec::new(),
    };
    for (dy, row) in layout.iter().enumerate() {
        for (dx, &ch) in row.iter().enumerate() {
            let at = (
                corner.0 + i32::try_from(dx).unwrap_or(0),
                corner.1 + i32::try_from(dy).unwrap_or(0),
            );
            match mark(ch) {
                Mark::Keep => continue,
                Mark::Tile(tile) => terrain.set(at.0, at.1, tile),
                Mark::Thing(key) => {
                    terrain.set(at.0, at.1, Tile::Floor);
                    if let Some(thing) = vault.things.get(&key) {
                        placed.things.push((at, thing.clone()));
                    }
                }
            }
            placed.footprint.push(at);
        }
    }
    placed
}

/// Whether the vault, already `stamp`ed into `laid`, may stand there (Decisions, A site fits).
#[expect(clippy::too_many_arguments, reason = "one site's every fact")]
fn fits(
    laid: &Terrain,
    layout: &[Vec<char>],
    corner: (i32, i32),
    placed: &Placed,
    site: Site,
    arrival: (i32, i32),
    stairs: Option<(i32, i32)>,
    taken: &[Placed],
) -> bool {
    let clear = placed.footprint.iter().all(|&tile| {
        far_from(tile, arrival, VAULT_CLEARANCE)
            && stairs.is_none_or(|s| far_from(tile, s, VAULT_CLEARANCE))
            && !taken.iter().any(|t| t.footprint.contains(&tile))
    });
    if !clear {
        return false;
    }
    let came = walk(laid, arrival, &BTreeSet::new());
    let reached = |at: (i32, i32)| matches!(came.get(at.0, at.1), Some(Some(_)));
    let (height, width) = (layout.len(), layout.first().map_or(0, Vec::len));
    let way_in = layout.iter().enumerate().any(|(y, row)| {
        row.iter().enumerate().any(|(x, &ch)| {
            let border = y == 0 || y + 1 == height || x == 0 || x + 1 == width;
            let at = (
                corner.0 + i32::try_from(x).unwrap_or(0),
                corner.1 + i32::try_from(y).unwrap_or(0),
            );
            border
                && !matches!(mark(ch), Mark::Keep)
                && walkable(laid.get(at.0, at.1))
                && reached(at)
        })
    });
    if !way_in {
        return false;
    }
    let Some(stairs) = stairs else {
        // The bottom has no stairs to pass; only an aside vault can stand there.
        return site == Site::Aside;
    };
    if !reached(stairs) {
        return false;
    }
    match site {
        Site::Aside => {
            let footprint: BTreeSet<_> = placed.footprint.iter().copied().collect();
            matches!(
                walk(laid, arrival, &footprint).get(stairs.0, stairs.1),
                Some(Some(_))
            )
        }
        Site::OnTheWay => shortest(laid, arrival, stairs).is_some_and(|path| {
            placed
                .things
                .iter()
                .any(|(at, _)| path.iter().any(|&step| !far_from(*at, step, 3)))
        }),
    }
}

/// Draws an orientation and up to `SITE_TRIES` corners for one vault; the first that fits is
/// stamped into `map` and recorded, none drops the vault. A vault that `must` land (the first
/// dive's: a dive without one misses its scene) then tries every corner in rows, drawing
/// nothing, so a floor where the draws found a site is as it was.
#[expect(
    clippy::too_many_arguments,
    reason = "one vault and the floor it goes on"
)]
fn place(
    terrain: &mut Terrain,
    rng: &mut Pcg64,
    key: &str,
    vault: &Vault,
    arrival: (i32, i32),
    stairs: Option<(i32, i32)>,
    taken: &mut Vec<Placed>,
    must: bool,
) {
    let base: Vec<Vec<char>> = vault
        .layout
        .iter()
        .map(|row| row.chars().collect())
        .collect();
    let layout = orient(&base, rng.random_range(0..8u8));
    let height = i32::try_from(layout.len()).unwrap_or(i32::MAX);
    let width = i32::try_from(layout.first().map_or(0, Vec::len)).unwrap_or(i32::MAX);
    if width > terrain.width || height > terrain.height {
        return;
    }
    // Drawn one at a time, as each is tried: the stream stops at the corner that fits.
    let (right, bottom) = (terrain.width - width, terrain.height - height);
    let drawn =
        (0..SITE_TRIES).map(|_| (rng.random_range(0..=right), rng.random_range(0..=bottom)));
    let every = (0..=bottom)
        .flat_map(|y| (0..=right).map(move |x| (x, y)))
        .filter(|_| must);
    for corner in drawn.into_iter().chain(every) {
        let mut laid = terrain.clone();
        let placed = stamp(&mut laid, key, vault, &layout, corner);
        if fits(
            &laid, &layout, corner, &placed, vault.site, arrival, stairs, taken,
        ) {
            *terrain = laid;
            taken.push(placed);
            return;
        }
    }
}

/// Everything `dive::build` stamps on this floor: the first dive's vaults when `stamp.first`
/// holds and this is their floor, then the dungeon's `vaults` rolls. All draws are on `rng`
/// (the map stream), after every generated tile, so a floor with none is as it was.
#[expect(clippy::too_many_arguments, reason = "the floor's address and its map")]
pub(crate) fn stamp_floor(
    terrain: &mut Terrain,
    rng: &mut Pcg64,
    stamp: &Stamp<'_>,
    found: &Dungeon,
    dungeon_key: &str,
    phase: &str,
    dive: u32,
    floor: u32,
    world_seed: u64,
    arrival: (i32, i32),
    stairs: Option<(i32, i32)>,
) -> Vec<Placed> {
    let mut taken = Vec::new();
    if stamp.first {
        for (index, key) in (0u64..).zip(FIRST_DIVE) {
            let due =
                first_dive_floor(found, world_seed, dungeon_key, phase, dive, index) == Some(floor);
            if let (true, Some(vault)) = (due, stamp.vaults.get(key)) {
                place(terrain, rng, key, vault, arrival, stairs, &mut taken, true);
            }
        }
    }
    for _ in 0..found.vaults.at(floor) {
        let rarities = stamp.rarities;
        let candidates: Vec<(&str, &Vault)> = stamp
            .vaults
            .iter()
            .filter(|(key, vault)| {
                !FIRST_DIVE.contains(&key.as_str())
                    && !taken.iter().any(|t| t.key == **key)
                    && applies(vault, dungeon_key, floor, phase)
            })
            .map(|(key, vault)| (key.as_str(), vault))
            .collect();
        if candidates.is_empty() {
            // Nothing to roll: draw nothing, so the stream stays as it was.
            continue;
        }
        let rolled = crate::rarity::roll(
            rarities,
            &candidates,
            |(_, vault)| vault.rarity.as_deref().unwrap_or(rarities.commonest()),
            |(_, vault)| vault.weight,
            rng,
        );
        if let Some(&(key, vault)) = rolled {
            place(terrain, rng, key, vault, arrival, stairs, &mut taken, false);
        }
    }
    taken
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blueprint::ron_options;
    use crate::testkit::test_blueprints;

    const GOOD: &str = r####"(layout: ["###", "#g.", "###"], things: {'g': (blueprint: "Goblin", asleep: true)}, dungeons: ["Test"])"####;

    fn parse(text: &str) -> Vault {
        ron_options().from_str(text).unwrap()
    }

    fn refusal(text: &str) -> String {
        check("Test", &parse(text), &test_blueprints())
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn a_good_vault_passes_its_check() {
        let vault = parse(GOOD);
        assert!(check("Test", &vault, &test_blueprints()).is_ok());
        assert_eq!(vault.floors, (1, 999));
        assert_eq!(vault.weight, 1);
        assert_eq!(vault.site, Site::Aside);
        assert_eq!(vault.rarity, None);
    }

    #[test]
    fn a_bad_vault_is_refused() {
        let tall = format!("(layout: [{}])", vec!["\".\""; 21].join(", "));
        let cases: [(String, &str); 11] = [
            ("(layout: [])".into(), "the layout is empty"),
            (
                GOOD.replace("\"#g.\"", "\"#g\""),
                "every row of the layout must be as long as the first",
            ),
            (tall, "the layout is larger than 20×20"),
            (
                GOOD.replace("#g.", "#h."),
                "'h' is neither a tile nor a key of things",
            ),
            (
                r####"(layout: ["###", "#..", "###"], things: {'.': (blueprint: "Goblin")})"####
                    .into(),
                "'.' is a tile and cannot be a key of things",
            ),
            (
                GOOD.replace("\"Goblin\"", "\"Nope\""),
                "things names unknown blueprint \"Nope\"",
            ),
            (
                GOOD.replace("dungeons", "floors: (0, 5), dungeons"),
                "floors must start at 1",
            ),
            (
                GOOD.replace("dungeons", "rarity: Some(\"Mythic\"), dungeons"),
                "rarity \"Mythic\" is not in rarity.ron",
            ),
            (
                GOOD.replace("dungeons", "weight: 0, dungeons"),
                "weight must be above 0",
            ),
            (
                GOOD.replace("\"Test\"", "\"Nope\""),
                "names unknown dungeon \"Nope\"",
            ),
            (
                r####"(layout: ["###", "###", "###"])"####.into(),
                "no way in",
            ),
        ];
        for (text, why) in cases {
            let message = refusal(&text);
            assert!(message.contains(why), "{message:?} should say {why:?}");
        }
    }

    #[test]
    fn marks_read_as_the_tiles_they_draw() {
        let tiles = [
            ('#', Tile::Wall),
            ('.', Tile::Floor),
            ('+', Tile::Door),
            (':', Tile::Chasm),
            ('~', Tile::DeepWater),
            ('"', Tile::Grass),
            (',', Tile::Rubble),
            ('0', Tile::Boulder),
            ('|', Tile::Rope),
            ('=', Tile::Slit),
        ];
        for (ch, tile) in tiles {
            assert!(matches!(mark(ch), Mark::Tile(t) if t == tile), "{ch:?}");
        }
        assert!(matches!(mark(' '), Mark::Keep));
        assert!(matches!(mark('g'), Mark::Thing('g')));
    }

    fn dungeon() -> Dungeon {
        Dungeon {
            vaults: 1.into(),
            walls: Default::default(),
            floors: 9,
            landing_every: 3,
            encounters: Vec::new(),
            items: Vec::new(),
            ..crate::dungeon::tests::test_dungeon()
        }
    }

    fn room(site: Site) -> Vault {
        Vault {
            layout: ["#####", "#.g.#", "#...#", "##.##"]
                .map(String::from)
                .to_vec(),
            things: BTreeMap::from([(
                'g',
                Thing {
                    blueprint: Some("Goblin".into()),
                    asleep: true,
                    ..Default::default()
                },
            )]),
            dungeons: Vec::new(),
            floors: (1, 999),
            phases: Vec::new(),
            rarity: None,
            weight: 1,
            site,
        }
    }

    fn build_with(seed: u64, floor: u32, stamp: Option<&Stamp<'_>>) -> crate::dive::Floor {
        crate::dive::build(seed, &dungeon(), "Test", "Still", 1, floor, stamp)
    }

    fn stairs_of(map: &Terrain) -> Option<(i32, i32)> {
        (0..map.height)
            .flat_map(|y| (0..map.width).map(move |x| (x, y)))
            .find(|&(x, y)| map.get(x, y) == Some(&Tile::StairsDown))
    }

    #[test]
    fn orientations_turn_and_mirror() {
        let layout: Vec<Vec<char>> = ["ab", "cd", "ef"]
            .iter()
            .map(|row| row.chars().collect())
            .collect();
        let expected: [&[&str]; 8] = [
            &["ab", "cd", "ef"],
            &["eca", "fdb"],
            &["fe", "dc", "ba"],
            &["bdf", "ace"],
            &["ba", "dc", "fe"],
            &["fdb", "eca"],
            &["ef", "cd", "ab"],
            &["ace", "bdf"],
        ];
        for (n, rows) in (0u8..).zip(expected) {
            let got: Vec<String> = orient(&layout, n)
                .iter()
                .map(|row| row.iter().collect())
                .collect();
            assert_eq!(got, rows, "orientation {n}");
        }
    }

    #[test]
    fn a_floor_and_its_vaults_come_from_its_seed() {
        let vaults = BTreeMap::from([("Test".to_string(), room(Site::Aside))]);
        let rarities = crate::rarity::Rarities::default();
        let stamp = Stamp {
            vaults: &vaults,
            rarities: &rarities,
            first: false,
        };
        for seed in 0..10 {
            let a = build_with(seed, 2, Some(&stamp));
            let b = build_with(seed, 2, Some(&stamp));
            assert_eq!(a.map, b.map);
            assert_eq!(a.vaults, b.vaults);
        }
    }

    #[test]
    fn no_vault_leaves_the_floor_as_it_was() {
        let vaults = BTreeMap::new();
        let rarities = crate::rarity::Rarities::default();
        let stamp = Stamp {
            vaults: &vaults,
            rarities: &rarities,
            first: false,
        };
        for seed in 0..20 {
            let bare = build_with(seed, 2, None);
            let none = build_with(seed, 2, Some(&stamp));
            assert_eq!(bare.map, none.map);
            assert!(none.vaults.is_empty());
        }
    }

    #[test]
    fn an_aside_vault_is_a_choice() {
        let vaults = BTreeMap::from([("Test".to_string(), room(Site::Aside))]);
        let rarities = crate::rarity::Rarities::default();
        let stamp = Stamp {
            vaults: &vaults,
            rarities: &rarities,
            first: false,
        };
        let mut placed = 0;
        // A multiple of 8, so every floor depth is built.
        let seeds = crate::testkit::seeds(24, 200);
        let most = seeds.end;
        for seed in seeds {
            let floor = build_with(seed, 1 + u32::try_from(seed % 8).unwrap(), Some(&stamp));
            let stairs = stairs_of(&floor.map).expect("not the bottom");
            for vault in &floor.vaults {
                placed += 1;
                let footprint: BTreeSet<_> = vault.footprint.iter().copied().collect();
                let came = walk(&floor.map, floor.arrival, &footprint);
                assert!(
                    matches!(came.get(stairs.0, stairs.1), Some(Some(_))),
                    "seed {seed}"
                );
            }
        }
        // Placed on more than a quarter of the floors.
        assert!(placed > most / 4, "only {placed} placed");
    }

    #[test]
    fn an_on_the_way_vault_is_passed() {
        let vaults = BTreeMap::from([("Test".to_string(), room(Site::OnTheWay))]);
        let rarities = crate::rarity::Rarities::default();
        let stamp = Stamp {
            vaults: &vaults,
            rarities: &rarities,
            first: false,
        };
        let mut placed = 0;
        // A multiple of 8, so every floor depth is built.
        for seed in crate::testkit::seeds(8, 200) {
            let floor = build_with(seed, 1 + u32::try_from(seed % 8).unwrap(), Some(&stamp));
            let stairs = stairs_of(&floor.map).expect("not the bottom");
            let path = shortest(&floor.map, floor.arrival, stairs).expect("stairs are reached");
            for vault in &floor.vaults {
                placed += 1;
                assert!(
                    vault.things.iter().any(|(at, _)| path
                        .iter()
                        .any(|step| (at.0 - step.0).abs().max((at.1 - step.1).abs()) <= 2)),
                    "seed {seed}"
                );
            }
        }
        assert!(placed > 0, "none placed");
    }

    #[test]
    fn the_first_dives_vaults_land_once_above_the_first_landing() {
        let mut vaults = BTreeMap::from([("Other".to_string(), room(Site::Aside))]);
        for key in FIRST_DIVE {
            vaults.insert(key.to_string(), room(Site::Aside));
        }
        let rarities = crate::rarity::Rarities::default();
        for first in [true, false] {
            let stamp = Stamp {
                vaults: &vaults,
                rarities: &rarities,
                first,
            };
            let seeds = if first {
                crate::testkit::seeds(4, 50)
            } else {
                crate::testkit::seeds(1, 10)
            };
            for seed in seeds {
                let built: Vec<_> = (1..=8)
                    .map(|floor| build_with(seed, floor, Some(&stamp)))
                    .collect();
                for key in FIRST_DIVE {
                    let floors: Vec<u32> = (1..=8)
                        .zip(&built)
                        .filter(|(_, floor)| floor.vaults.iter().any(|v| v.key == key))
                        .map(|(n, _)| n)
                        .collect();
                    if first {
                        assert!(
                            matches!(floors.as_slice(), [1] | [2]),
                            "{key} on {floors:?} (seed {seed})"
                        );
                    } else {
                        assert!(floors.is_empty(), "{key} on {floors:?} without first");
                    }
                }
            }
        }
    }

    #[test]
    fn vault_things_and_sleepers_start_where_laid() {
        use crate::entity::{Dozing, Position};
        let mut vault = room(Site::Aside);
        vault.dungeons = vec!["Test".into()];
        vault.floors = (2, 2);
        let blueprints = crate::base::vault::with_vaults(
            crate::base::dungeon::with_dungeons(
                test_blueprints(),
                BTreeMap::from([("Test".to_string(), dungeon())]),
            )
            .unwrap(),
            BTreeMap::from([("Test".to_string(), vault)]),
        )
        .unwrap();
        let mut checked = false;
        for seed in 0..20 {
            let mut state = crate::start::new(seed, blueprints.clone()).unwrap();
            let stairs = stairs_of(&state.board.terrain).unwrap();
            let player = state.player();
            state.stand(player, stairs);
            let player = state.player();
            crate::dive::descend(&mut state, player);
            let Some(placed) = state.vaults().first() else {
                continue;
            };
            let (at, _) = placed.things[0].clone();
            let asleep = state
                .select::<(&Position, &Dozing)>()
                .iter()
                .any(|(pos, _)| (pos.x, pos.y) == at);
            assert!(asleep, "seed {seed}: nothing dozing at {at:?}");
            checked = true;
        }
        assert!(checked, "no seed placed the vault");
    }

    #[test]
    fn no_vault_directory_means_none() {
        let none = <Vaults as crate::content::Table>::build(
            &crate::content::Files::default(),
            &crate::content::Content::default(),
        );
        assert!(none.unwrap().is_empty());
    }

    #[test]
    fn every_shipped_vault_finds_a_site() {
        let data = crate::testkit::data();
        let vaults = crate::testkit::table::<Vaults>(&data).unwrap();
        let dungeons = crate::testkit::table::<crate::dungeon::Dungeons>(&data).unwrap();
        let rarities = crate::rarity::Rarities::default();
        for (key, vault) in &vaults.0 {
            if FIRST_DIVE.contains(&key.as_str()) {
                continue;
            }
            for name in &vault.dungeons {
                let mut dungeon = dungeons[name].clone();
                dungeon.vaults = 1.into();
                let mut only = vault.clone();
                only.rarity = None;
                let only = BTreeMap::from([(key.clone(), only)]);
                let stamp = Stamp {
                    vaults: &only,
                    rarities: &rarities,
                    first: false,
                };
                let found = (0..50).any(|seed| {
                    let floor = crate::dive::build(
                        seed,
                        &dungeon,
                        name,
                        "Still",
                        1,
                        vault.floors.0,
                        Some(&stamp),
                    );
                    floor.vaults.iter().any(|placed| placed.key == *key)
                });
                assert!(found, "{key} never fits in {name}");
            }
        }
    }

    /// Every rolled vault finds a site on some floor it applies to, in some dungeon it applies
    /// to, on one of seeds 1..=40: a vault that never fits is dead content.
    #[test]
    fn every_rolled_vault_fits_somewhere() {
        let data = crate::testkit::data();
        let vaults = crate::testkit::table::<Vaults>(&data).unwrap();
        let dungeons = crate::testkit::table::<crate::dungeon::Dungeons>(&data).unwrap();
        let rarities = crate::rarity::Rarities::default();
        for (key, vault) in &vaults.0 {
            if FIRST_DIVE.contains(&key.as_str()) {
                continue;
            }
            // The default table has only `common`: rarity is the roller's, not a fit's.
            let mut alone = vault.clone();
            alone.rarity = None;
            let only = BTreeMap::from([(key.clone(), alone)]);
            let stamp = Stamp {
                vaults: &only,
                rarities: &rarities,
                first: false,
            };
            let fits = dungeons
                .iter()
                .filter(|(name, _)| vault.dungeons.is_empty() || vault.dungeons.contains(name))
                .any(|(name, dungeon)| {
                    let mut dungeon = dungeon.clone();
                    dungeon.vaults = 3.into();
                    let phases = ["Stillness", "Embers", "Rime", "Tempest", "Mire"];
                    let phase = phases
                        .iter()
                        .find(|p| vault.phases.is_empty() || vault.phases.iter().any(|q| q == *p))
                        .copied()
                        .unwrap_or("Stillness");
                    (vault.floors.0..=vault.floors.1.min(dungeon.floors)).any(|floor| {
                        (1..=40).any(|seed| {
                            crate::dive::build(seed, &dungeon, name, phase, 1, floor, Some(&stamp))
                                .vaults
                                .iter()
                                .any(|placed| placed.key == *key)
                        })
                    })
                });
            assert!(fits, "{key} fits on no floor of any dungeon it applies to");
        }
    }

    /// The Castle's three vaults (docs/plans/dungeon-identity.md) lay on generated Castle floors
    /// and populate whole: each is laid somewhere, a bone archer behind its slit holds its tile and
    /// has arrows, and a floor never comes up empty. It asks whether each can be, so it stops once
    /// all have been seen.
    #[test]
    fn the_castles_vaults_lay_and_populate() {
        let data = crate::base::camp::with_camp(crate::testkit::blueprints(), None);
        let mut laid = BTreeMap::<String, usize>::new();
        let mut archers = 0;
        // One game, a new dive for each layout: the floor's seed is drawn from the dive too.
        let mut state = crate::start::new(1, data).unwrap();
        let castle = (1..=20u32).flat_map(|dive| [2u32, 3, 5, 8].map(|floor| (dive, floor)));
        for (dive, floor) in castle {
            if laid.len() == 3 && archers > 0 {
                break;
            }
            state.vaults_mut().clear();
            crate::dive::go(&mut state, "Castle".into(), "Stillness".into(), dive, floor);
            assert!(
                !state
                    .log
                    .recent(50)
                    .any(|line| line.contains("floor is empty")),
                "dive {dive} floor {floor}"
            );
            for placed in state.vaults() {
                if ["Guardroom", "Ossuary", "CastleCache"].contains(&placed.key.as_str()) {
                    *laid.entry(placed.key.clone()).or_default() += 1;
                }
            }
            let bone: Vec<_> = state
                .select::<(hecs::Entity, &crate::entity::Name)>()
                .iter()
                .filter(|(_, name)| name.0 == "bone archer")
                .map(|(entity, _)| entity)
                .collect();
            for archer in bone {
                archers += 1;
                assert!(
                    state
                        .entity(archer)
                        .is_some_and(|view| view.has::<crate::entity::Home>())
                );
                let arrows: usize = crate::equipment::equipped(state.reads(), archer)
                    .into_iter()
                    .filter_map(|(item, _)| {
                        state
                            .part::<crate::entity::Inventory>(item)
                            .map(|inv| inv.0.len())
                    })
                    .sum();
                assert!(arrows > 0, "a bone archer with no arrows (dive {dive})");
            }
        }
        for key in ["Guardroom", "Ossuary", "CastleCache"] {
            assert!(laid.contains_key(key), "{key} never laid: {laid:?}");
        }
        assert!(archers > 0);
    }

    /// The one-armed man's two vaults, as shipped, find a site on every first dive of the
    /// shipped camp's `first_dive`: a dive that drops one would miss its scene.
    #[test]
    fn his_vaults_fit_every_first_dive() {
        let blueprints = crate::testkit::blueprints();
        let fixed = crate::testkit::first_dive(&blueprints);
        let dungeon = crate::base::dungeon::dungeon(&blueprints, &fixed.dungeon).unwrap();
        let stamp = Stamp {
            vaults: crate::base::vault::vaults(&blueprints),
            rarities: blueprints.rarities(),
            first: true,
        };
        let above: Vec<u32> = (1..).take_while(|&f| !dungeon.is_landing(f)).collect();
        let mut missed = Vec::new();
        for seed in crate::testkit::sweep() {
            let built: Vec<_> = above
                .iter()
                .map(|&floor| {
                    crate::dive::build(
                        seed,
                        dungeon,
                        &fixed.dungeon,
                        &fixed.phase,
                        1,
                        floor,
                        Some(&stamp),
                    )
                })
                .collect();
            for key in FIRST_DIVE {
                let on = built
                    .iter()
                    .filter(|floor| floor.vaults.iter().any(|v| v.key == key))
                    .count();
                if on != 1 {
                    missed.push(format!("{key} on {on} floors (seed {seed})"));
                }
            }
        }
        assert!(missed.is_empty(), "{missed:?}");
    }
}
