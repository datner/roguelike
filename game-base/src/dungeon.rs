//! Dungeons (docs/plans/dives.md): `data/dungeons/<Name>.ron`, one per themed dungeon: what it is called, what you hear arriving, how its floors are generated and what lives on them. Loaded and checked with the blueprints, so a missing name fails at load, never on a floor.

use crate::map::Grid;
use crate::rng::stream;
use crate::zone::mix;
use rand::RngExt;
use std::collections::BTreeMap;

use serde::Deserialize;

use crate::base::blueprint::{BlueprintError, BlueprintId};
use crate::base::blueprints::{Blueprints, ComponentDef};
use rand_pcg::Pcg64;

pub use crate::base::curve::Amount;

use crate::map::{Terrain, Tile};
use crate::zone::{CaveParams, generate_cave};

/// A value by depth: one for every floor (a bare value), or a list `[(floor, value), ...]`, each
/// standing from its floor down to the next. The arrival line and the walls' look are such lists.
/// An empty list (the default) says nothing: the arrival is left to what the player sees
/// (docs/plans/strata.md).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum ByDepth<T> {
    Every(T),
    ByFloor(Vec<(u32, T)>),
}

/// The arrival line by depth.
pub type Lines = ByDepth<String>;

impl<T> ByDepth<T> {
    /// The value standing on `floor`; `None` above a list's first floor.
    pub fn at(&self, floor: u32) -> Option<&T> {
        match self {
            ByDepth::Every(value) => Some(value),
            ByDepth::ByFloor(values) => values
                .iter()
                .rev()
                .find(|(from, _)| *from <= floor)
                .map(|(_, value)| value),
        }
    }

    pub fn check(&self) -> Result<(), &'static str> {
        match self {
            ByDepth::Every(_) => Ok(()),
            ByDepth::ByFloor(values) if values.windows(2).any(|pair| pair[0].0 >= pair[1].0) => {
                Err("a list by depth's floors must be strictly increasing")
            }
            ByDepth::ByFloor(_) => Ok(()),
        }
    }
}

impl<T> Default for ByDepth<T> {
    fn default() -> Self {
        ByDepth::ByFloor(Vec::new())
    }
}

impl From<&str> for Lines {
    fn from(line: &str) -> Self {
        ByDepth::Every(line.into())
    }
}

impl From<crate::base::surface::Walls> for ByDepth<crate::base::surface::Walls> {
    fn from(walls: crate::base::surface::Walls) -> Self {
        ByDepth::Every(walls)
    }
}

/// A dungeon, as its file describes it. Known by its file stem.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dungeon {
    /// What the player reads: "the caves".
    pub name: String,
    /// Logged on arriving on each floor: one line, lines by depth, or none.
    #[serde(default)]
    pub arrival: Lines,
    /// How its floors are laid out.
    pub generator: Generator,
    /// How deep it goes: the last floor, its bottom, has no stairs down
    /// (docs/plans/depth.md).
    pub floors: u32,
    /// Every this many floors, and on the bottom, a way-landing: stairs up
    /// to camp beside the stairs down, across the floor from where you arrive. Between landings the only way is down.
    pub landing_every: u32,
    /// Patches of chasm on each floor but the bottom: a shove next to one is
    /// a kill (docs/plans/fights.md). None draws nothing.
    #[serde(default)]
    pub chasms: Amount,
    /// Patches of tall grass on each floor: it hides what stands in it.
    #[serde(default)]
    pub grass: Amount,
    /// Pools of deep water on each floor: a shove into one drowns a creature
    /// and costs the player a turn (docs/plans/fights-2.md).
    #[serde(default)]
    pub water: Amount,
    /// Patches of rubble on each floor: a step onto it costs double
    /// (docs/plans/fights-2.md).
    #[serde(default)]
    pub rubble: Amount,
    /// Single boulders on each floor, dug after the grass: they cover whoever
    /// stands behind one from missiles (docs/plans/ranged.md).
    #[serde(default)]
    pub boulders: Amount,
    /// Halls on each floor of a cave (docs/plans/strata.md), each a round
    /// chamber holding pillars, a pool or a beast, reached by its approach; dug
    /// right after the stairs. None draws nothing, so the floor is the floor it was.
    #[serde(default)]
    pub figures: Amount,
    /// The first floor of a cave whose stairs down stand at the far end of an
    /// approach when one fits (docs/plans/strata.md); 0 never.
    #[serde(default)]
    pub approach_stairs: u32,
    /// Tunnel mouths on each floor of a warren that get a line of rubble across them, laid
    /// after the rubble falls (docs/plans/strata.md). None draws nothing.
    #[serde(default)]
    pub barricades: Amount,
    /// Groups of creatures on each floor, placed in this order.
    pub encounters: Vec<Encounter>,
    /// Items scattered on each floor, after the creatures, each drawn from
    /// every blueprint with an `Item`.
    #[serde(default)]
    pub items: Vec<Scatter>,
    /// Vaults rolled on each floor (docs/plans/vaults.md).
    #[serde(default)]
    pub vaults: Amount,
    /// Fixtures (sconces, braziers) placed on each floor after the items
    /// (docs/plans/fixed-lights.md).
    #[serde(default)]
    pub fixtures: Vec<Fixture>,
    /// How its walls are drawn, by depth (docs/plans/terrain-look.md; the deep Caves' are even,
    /// docs/plans/strata.md).
    #[serde(default)]
    pub walls: ByDepth<crate::base::surface::Walls>,
    /// How far apart groups stand: a group's anchor is at least this many
    /// tiles from every creature already on the floor (docs/plans/longer-floors.md).
    /// 0 keeps none.
    #[serde(default)]
    pub spacing: i32,
    /// The blueprint of this dungeon's hold (`fix.rs`), fixed on a way-landing to start later
    /// dives there. None: no way-landing start here. How often one is found is its entry in
    /// the tables (`finds.ron`, `items`).
    #[serde(default)]
    pub hold: Option<String>,
}

impl Dungeon {
    /// Whether `floor` has a way back to camp.
    pub fn is_landing(&self, floor: u32) -> bool {
        self.is_bottom(floor) || floor.is_multiple_of(self.landing_every.max(1))
    }

    pub fn is_bottom(&self, floor: u32) -> bool {
        floor >= self.floors
    }

    /// The first landing at or below `floor`.
    pub fn way_back(&self, floor: u32) -> u32 {
        (floor..self.floors)
            .find(|&at| self.is_landing(at))
            .unwrap_or(self.floors)
    }

    /// The materials of here, by blueprint id: every material its named scatters lay in
    /// `phase`, plus every material its encounters in `phase` yield (docs/plans/finds.md).
    /// What a signature find is made from, so the phase leans the finds through data only.
    /// The `lineup()` names of the bottom guardians in `phase`, in file order.
    pub fn bottom_guardians(&self, phase: &str) -> Vec<&str> {
        self.encounters
            .iter()
            .filter(|encounter| encounter.bottom && encounter.in_phase(phase))
            .flat_map(|encounter| encounter.lineup())
            .collect()
    }

    /// The blueprints of the bottom relics in `phase`, in file order; a scatter
    /// naming none is skipped.
    pub fn bottom_relics(&self, phase: &str) -> Vec<&str> {
        self.items
            .iter()
            .filter(|scatter| scatter.bottom && scatter.in_phase(phase))
            .filter_map(|scatter| scatter.blueprint.as_deref())
            .collect()
    }

    pub fn materials(&self, phase: &str, blueprints: &Blueprints) -> Vec<BlueprintId> {
        let is_material = |name: &str| {
            blueprints.get(name).is_some_and(|found| {
                found
                    .components
                    .iter()
                    .any(|part| matches!(part, ComponentDef::Material(_)))
            })
        };
        let mut names: Vec<&str> = self
            .items
            .iter()
            .filter(|scatter| scatter.in_phase(phase))
            .filter_map(|scatter| scatter.blueprint.as_deref())
            .collect();
        for encounter in self.encounters.iter().filter(|e| e.in_phase(phase)) {
            for member in &encounter.members {
                let Some(creature) = blueprints.get(&member.blueprint) else {
                    continue;
                };
                for part in &creature.components {
                    if let ComponentDef::Yields(yields) = part {
                        names.extend(yields.0.iter().map(|entry| entry.blueprint.as_str()));
                    }
                }
            }
        }
        let mut ids: Vec<BlueprintId> = names
            .into_iter()
            .filter(|name| is_material(name))
            .filter_map(|name| blueprints.id(name))
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }
}

/// Items on a dungeon's floors.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scatter {
    pub count: Amount,
    /// The phases these turn up in; none means every phase.
    #[serde(default)]
    pub phases: Vec<String>,
    /// This item only, such as a phase's find (docs/plans/phases.md);
    /// none picks each from every item that can be found lying about.
    #[serde(default)]
    pub blueprint: Option<String>,
    /// Places on a dungeon's bottom floor only (docs/plans/bottoms.md); a bottom's guardian or relic.
    #[serde(default)]
    pub bottom: bool,
}

impl Scatter {
    pub fn on_floor(&self, floor: u32) -> usize {
        self.count.at(floor) as usize
    }

    pub fn in_phase(&self, phase: &str) -> bool {
        self.phases.is_empty() || self.phases.iter().any(|p| p == phase)
    }

    /// Whether it turns up on `floor` of `dungeon` in `phase`. Rolls nothing.
    pub fn stands_on(&self, dungeon: &Dungeon, phase: &str, floor: u32) -> bool {
        self.in_phase(phase) && (!self.bottom || dungeon.is_bottom(floor))
    }
}

/// Fixtures (docs/plans/fixed-lights.md) on a dungeon's floors.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    pub blueprint: String,
    pub count: Amount,
    /// The phases it stands in; none means every phase.
    #[serde(default)]
    pub phases: Vec<String>,
    /// Where it stands: `Wall` for one on a wall, `Clear` for one that blocks.
    #[serde(default)]
    pub at: Spot,
}

impl Fixture {
    pub fn on_floor(&self, floor: u32) -> usize {
        self.count.at(floor) as usize
    }

    pub fn in_phase(&self, phase: &str) -> bool {
        self.phases.is_empty() || self.phases.iter().any(|p| p == phase)
    }
}

/// How a dungeon's floors are laid out: grown caves or built rooms.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum Generator {
    Cave(CaveParams),
    Rooms(RoomsParams),
}

impl Generator {
    pub fn check(&self) -> Result<(), &'static str> {
        match self {
            Generator::Cave(params) => params.check(),
            Generator::Rooms(params) => params.check(),
        }
    }

    /// A floor from `zone_seed`, the map stream it leaves, and where to
    /// arrive if the layout has a better place than the floor nearest the
    /// middle. `floor` reads the cave's openness there.
    pub fn generate(&self, zone_seed: u64, floor: u32) -> (Terrain, Pcg64, Option<(i32, i32)>) {
        match self {
            Generator::Cave(params) => {
                let (terrain, stream) = generate_cave(zone_seed, params, floor);
                (terrain, stream, None)
            }
            Generator::Rooms(params) => {
                let (terrain, stream, arrival) = generate_rooms(zone_seed, params);
                (terrain, stream, Some(arrival))
            }
        }
    }
}

/// A group of creatures on a dungeon's floors, set down together round one
/// anchor (docs/plans/encounters.md). A loner is a group of one: there is no
/// second way to place a creature.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encounter {
    /// Who stands in it, front line first: the order is the formation, so
    /// the archer or shaman listed last stands behind.
    pub members: Vec<Member>,
    /// How many groups on each floor: zero where they do not live (the GDD's "deeper is
    /// newer": a new kind of creature is new to fight, and novelty is what trains).
    pub count: Amount,
    /// The phases these live in; none means every phase.
    #[serde(default)]
    pub phases: Vec<String>,
    /// The ground the group stands on.
    #[serde(default)]
    pub at: Spot,
    /// Whether its members start asleep: those whose kind `Sleeps` begin
    /// `Dozing`, the rest stand about awake.
    #[serde(default)]
    pub asleep: bool,
    /// Places on a dungeon's bottom floor only (docs/plans/bottoms.md); a bottom's guardian or relic.
    #[serde(default)]
    pub bottom: bool,
}

/// `count` creatures of `blueprint` in a group.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub blueprint: String,
    #[serde(default = "one")]
    pub count: usize,
}

/// What kind of ground a group's anchor is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub enum Spot {
    /// Any floor tile.
    #[default]
    Open,
    /// In tall grass, which hides the group until you are near.
    Grass,
    /// On floor beside a door, so opening it shows them.
    Door,
    /// On floor beside a drop (chasm or deep water): a shove is a kill.
    Edge,
    /// A dead end: floor with at most two open neighbours, the two touching
    /// (a cap, not a corridor), so the group is walked into.
    Den,
    /// A wall with open ground beside it (orthogonally, so a fixture on it
    /// is not seen only across a corner): where a sconce hangs.
    Wall,
    /// Floor with floor on all eight sides: a thing that blocks walking
    /// here can never cut a way.
    Clear,
    /// Floor inside a chamber within 2 tiles of a tunnel's mouth, so a group
    /// stands behind its barricade (docs/plans/strata.md).
    Mouth,
    /// Floor inside a hall (docs/plans/strata.md), so a beast holds a ground
    /// made for it. Read from the halls `dive::build` laid, not the map: a
    /// floor with none falls back to `Den`, then `Open`.
    Hall,
}

impl Spot {
    /// Tiles of `map` the anchor may be drawn from, row-major; a pure
    /// function of what `dive::build` laid. Empty when the floor has none:
    /// the caller falls back to `Open`.
    pub fn candidates(self, terrain: &Terrain) -> Vec<(i32, i32)> {
        let mut found = Vec::new();
        for y in 0..terrain.height {
            for x in 0..terrain.width {
                if self.allows(terrain, x, y) {
                    found.push((x, y));
                }
            }
        }
        found
    }

    fn allows(self, terrain: &Terrain, x: i32, y: i32) -> bool {
        use crate::input::Dir;
        let here = terrain.get(x, y);
        let around = || {
            Dir::ALL.into_iter().map(move |dir| {
                let (dx, dy) = dir.delta();
                (x + dx, y + dy)
            })
        };
        match self {
            Spot::Grass => here == Some(&Tile::Grass),
            Spot::Wall => {
                here == Some(&Tile::Wall)
                    && [(0, -1), (1, 0), (0, 1), (-1, 0)]
                        .into_iter()
                        .any(|(dx, dy)| Tile::is_open(terrain.get(x + dx, y + dy)))
            }
            _ if here != Some(&Tile::Floor) => false,
            // The map alone cannot tell a hall from a cave: `GameState.halls` does.
            Spot::Hall => false,
            Spot::Open => true,
            Spot::Door => around()
                .any(|(nx, ny)| matches!(terrain.get(nx, ny), Some(Tile::Door | Tile::DoorOpen))),
            Spot::Edge => around().any(|(nx, ny)| Tile::is_drop(terrain.get(nx, ny))),
            Spot::Clear => around().all(|(nx, ny)| terrain.get(nx, ny) == Some(&Tile::Floor)),
            Spot::Mouth => {
                crate::zone::open_around(terrain, x, y) >= 6
                    && (-2..=2)
                        .any(|dy| (-2..=2).any(|dx| crate::zone::is_mouth(terrain, x + dx, y + dy)))
            }
            Spot::Den => {
                let open: Vec<_> = around()
                    .filter(|&(nx, ny)| Tile::is_open(terrain.get(nx, ny)))
                    .collect();
                match open[..] {
                    [_] => true,

                    [a, b] => (a.0 - b.0).abs().max((a.1 - b.1).abs()) <= 1,
                    _ => false,
                }
            }
        }
    }
}

fn one() -> usize {
    1
}

impl Encounter {
    /// A group of `members` (blueprint, count), `count` of them on the first
    /// floor, anywhere, in every phase.
    #[cfg(any(test, feature = "testing"))]
    pub fn of(members: &[(&str, usize)], count: usize) -> Self {
        Encounter {
            members: members
                .iter()
                .map(|&(blueprint, count)| Member {
                    blueprint: blueprint.into(),
                    count,
                })
                .collect(),
            count: Amount::Flat(u32::try_from(count).unwrap_or(u32::MAX)),
            phases: Vec::new(),
            at: Spot::Open,
            asleep: false,
            bottom: false,
        }
    }

    /// How many groups on `floor`, counted from 1.
    pub fn on_floor(&self, floor: u32) -> usize {
        self.count.at(floor) as usize
    }

    pub fn in_phase(&self, phase: &str) -> bool {
        self.phases.is_empty() || self.phases.iter().any(|p| p == phase)
    }

    /// Whether it lives on `floor` of `dungeon` in `phase`. Rolls nothing.
    pub fn stands_on(&self, dungeon: &Dungeon, phase: &str, floor: u32) -> bool {
        self.in_phase(phase) && (!self.bottom || dungeon.is_bottom(floor))
    }

    /// The members one by one, front line first.
    pub fn lineup(&self) -> impl Iterator<Item = &str> {
        self.members
            .iter()
            .flat_map(|member| std::iter::repeat_n(member.blueprint.as_str(), member.count))
    }
}

/// Up to `wanted` free standing tiles round `anchor`, nearest first by
/// walking distance (open tiles, eight ways), within `radius` steps; ties
/// fall in `Dir::ALL` order of discovery and no RNG is drawn. `anchor`
/// itself leads when it is free. Tiles `free` refuses are skipped.
pub fn gather(
    terrain: &Terrain,
    anchor: (i32, i32),
    free: impl Fn((i32, i32)) -> bool,
    wanted: usize,
    radius: i32,
) -> Vec<(i32, i32)> {
    use crate::input::Dir;
    let mut seen = vec![anchor];
    let mut queue = std::collections::VecDeque::from([(anchor, 0)]);
    let mut found = Vec::new();
    let mut budget = 0usize;
    while let Some((at, steps)) = queue.pop_front() {
        budget += 1;
        if budget > game_core::MAX_ITERATIONS {
            break;
        }
        if found.len() >= wanted {
            break;
        }
        if matches!(terrain.get(at.0, at.1), Some(Tile::Floor | Tile::Grass)) && free(at) {
            found.push(at);
        }
        if steps >= radius {
            continue;
        }
        for dir in Dir::ALL {
            let (dx, dy) = dir.delta();
            let next = (at.0 + dx, at.1 + dy);
            if Tile::is_open(terrain.get(next.0, next.1)) && !seen.contains(&next) {
                seen.push(next);
                queue.push_back((next, steps + 1));
            }
        }
    }
    found
}

/// The dungeons as a content table (a local type, so `Table` is not orphaned).
#[derive(Debug, Clone)]
pub struct Dungeons(pub BTreeMap<String, Dungeon>);

impl std::ops::Deref for Dungeons {
    type Target = BTreeMap<String, Dungeon>;

    fn deref(&self) -> &BTreeMap<String, Dungeon> {
        &self.0
    }
}

/// Every `dungeons/*.ron`, by file stem.
impl crate::content::Table for Dungeons {
    const NAME: &'static str = "dungeons";

    fn needs() -> Vec<std::any::TypeId> {
        crate::content::after_damage_types()
    }
    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        crate::content::folder(src, "dungeons").map(Self)
    }
}

/// The dungeons (`data/dungeons/`), by file stem; empty for content without.
fn table(blueprints: &Blueprints) -> &BTreeMap<String, Dungeon> {
    static NONE: BTreeMap<String, Dungeon> = BTreeMap::new();
    blueprints
        .table::<Dungeons>()
        .map_or(&NONE, |dungeons| &dungeons.0)
}

/// The dungeon `key`, if content has it.
pub fn dungeon<'a>(blueprints: &'a Blueprints, key: &str) -> Option<&'a Dungeon> {
    table(blueprints).get(key)
}

/// Every dungeon, by key.
pub fn all(blueprints: &Blueprints) -> impl Iterator<Item = (&str, &Dungeon)> {
    table(blueprints)
        .iter()
        .map(|(key, dungeon)| (key.as_str(), dungeon))
}

/// The dungeon a new game starts in, until there is a camp: the first by name.
pub fn first(blueprints: &Blueprints) -> Option<&str> {
    table(blueprints).keys().next().map(String::as_str)
}

/// The assembly's load step for dungeons: each checked against the
/// blueprints and the phases (so after the phases), then kept.
pub fn install(
    blueprints: &mut Blueprints,
    content: &crate::base::content::Content,
) -> Result<(), BlueprintError> {
    let dungeons = content.require::<Dungeons>()?.0.clone();
    *blueprints = with_dungeons(std::mem::take(blueprints), dungeons)?;
    Ok(())
}

/// `blueprints` with `dungeons`, each checked (`check`).
pub fn with_dungeons(
    mut blueprints: Blueprints,
    dungeons: BTreeMap<String, Dungeon>,
) -> Result<Blueprints, BlueprintError> {
    for (key, dungeon) in &dungeons {
        check(key, dungeon, &blueprints)?;
    }
    blueprints.insert_table(Dungeons(dungeons));
    Ok(blueprints)
}

/// Every blueprint a dungeon names exists, and its cave can be generated.
pub fn check(key: &str, dungeon: &Dungeon, blueprints: &Blueprints) -> Result<(), BlueprintError> {
    if let Err(why) = dungeon.generator.check() {
        return Err(BlueprintError::BadDungeon {
            dungeon: key.to_string(),
            why: why.to_string(),
        });
    }
    let bad = |why: String| BlueprintError::BadDungeon {
        dungeon: key.to_string(),
        why,
    };
    if dungeon.floors == 0 || dungeon.landing_every == 0 {
        return Err(bad("floors and landing_every must be at least 1".into()));
    }
    for encounter in dungeon.encounters.iter().take(game_core::MAX_ITERATIONS) {
        if encounter.members.is_empty() {
            return Err(bad("an encounter needs at least one member".into()));
        }
    }
    let blueprints_named = dungeon
        .encounters
        .iter()
        .flat_map(|encounter| encounter.members.iter().map(|member| &member.blueprint))
        .chain(
            dungeon
                .items
                .iter()
                .filter_map(|scatter| scatter.blueprint.as_ref()),
        )
        .chain(dungeon.fixtures.iter().map(|fixture| &fixture.blueprint));
    for name in blueprints_named.chain(dungeon.hold.as_ref()) {
        if blueprints.id(name).is_none() {
            return Err(bad(format!("unknown blueprint {name:?}")));
        }
    }
    let named = dungeon
        .encounters
        .iter()
        .flat_map(|encounter| &encounter.phases)
        .chain(dungeon.items.iter().flat_map(|scatter| &scatter.phases))
        .chain(dungeon.fixtures.iter().flat_map(|fixture| &fixture.phases));
    for phase in named {
        if !crate::base::phase::list(blueprints)
            .iter()
            .any(|known| &known.key == phase)
        {
            return Err(bad(format!("unknown phase {phase:?}")));
        }
    }
    let amounts = [
        &dungeon.chasms,
        &dungeon.grass,
        &dungeon.water,
        &dungeon.rubble,
        &dungeon.boulders,
        &dungeon.figures,
        &dungeon.barricades,
        &dungeon.vaults,
    ]
    .into_iter()
    .chain(dungeon.encounters.iter().map(|encounter| &encounter.count))
    .chain(dungeon.items.iter().map(|scatter| &scatter.count))
    .chain(dungeon.fixtures.iter().map(|fixture| &fixture.count));
    for amount in amounts {
        amount.check().map_err(|why| bad(why.into()))?;
    }
    dungeon.arrival.check().map_err(|why| bad(why.into()))?;
    dungeon.walls.check().map_err(|why| bad(why.into()))?;
    check_bottoms(dungeon, blueprints).map_err(bad)?;
    check_floors_change(dungeon, blueprints).map_err(bad)?;
    Ok(())
}

/// Every floor from the second down places a different set of kinds than the floor above, in
/// every phase (docs/plans/strata.md): a tuning pass that flattens a curve would otherwise bring
/// back floors that repeat, unseen.
pub fn check_floors_change(dungeon: &Dungeon, blueprints: &Blueprints) -> Result<(), String> {
    // A dungeon with no encounters has no kinds to change.
    if dungeon.encounters.is_empty() {
        return Ok(());
    }
    for phase in crate::base::phase::list(blueprints) {
        let kinds = |floor: u32| {
            dungeon
                .encounters
                .iter()
                .filter(|e| e.stands_on(dungeon, &phase.key, floor) && e.count.at(floor) > 0)
                .flat_map(|e| e.members.iter().map(|m| m.blueprint.as_str()))
                .collect::<std::collections::BTreeSet<_>>()
        };
        for floor in (2..=dungeon.floors).take(game_core::MAX_ITERATIONS) {
            if kinds(floor) == kinds(floor - 1) {
                return Err(format!(
                    "floor {floor} places the same kinds as floor {} in phase {:?}",
                    floor - 1,
                    phase.key
                ));
            }
        }
    }
    Ok(())
}

/// A dungeon with bottom entries names one guardian and one relic in every phase, each a
/// creature or an item. A dungeon with none is as it was.
fn check_bottoms(dungeon: &Dungeon, blueprints: &Blueprints) -> Result<(), String> {
    let any_bottom =
        dungeon.encounters.iter().any(|e| e.bottom) || dungeon.items.iter().any(|s| s.bottom);
    if !any_bottom {
        return Ok(());
    }
    if dungeon
        .items
        .iter()
        .any(|scatter| scatter.bottom && scatter.blueprint.is_none())
    {
        return Err("a bottom item must name its blueprint".into());
    }
    let has = |name: &str, part: fn(&ComponentDef) -> bool| {
        blueprints
            .get(name)
            .is_some_and(|found| found.components.iter().any(part))
    };
    for phase in crate::base::phase::list(blueprints) {
        let guardians = dungeon.bottom_guardians(&phase.key);
        if guardians.len() != 1 {
            return Err(format!(
                "phase {:?} needs exactly one bottom guardian, has {}",
                phase.key,
                guardians.len()
            ));
        }
        let relics = dungeon.bottom_relics(&phase.key);
        if relics.len() != 1 {
            return Err(format!(
                "phase {:?} needs exactly one bottom relic, has {}",
                phase.key,
                relics.len()
            ));
        }
        for name in guardians {
            if !has(name, |part| matches!(part, ComponentDef::Health(_))) {
                return Err(format!("bottom guardian {name:?} is not a creature"));
            }
        }
        for name in relics {
            if !has(name, |part| matches!(part, ComponentDef::Item)) {
                return Err(format!("bottom relic {name:?} is not an item"));
            }
        }
    }
    Ok(())
}

/// Tuning for `generate_rooms`, part of a dungeon's data.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomsParams {
    /// Tries at placing a room; one that would overlap another is skipped.
    pub attempts: u32,
    /// A room's inside, in tiles, each way.
    pub min_size: i32,
    pub max_size: i32,
    /// The chance, in percent, of a door in each doorway where a corridor
    /// meets a room. 0 draws nothing, so a dungeon without doors keeps its
    /// layouts.
    #[serde(default)]
    pub doors: u32,
    /// The floor's size in tiles (docs/plans/longer-floors.md); a zone's when absent (ADR 0009).
    #[serde(default = "crate::zone::zone_width")]
    pub width: i32,
    #[serde(default = "crate::zone::zone_height")]
    pub height: i32,
}

/// A `width` × `height` floor (a zone's by default) of rooms. Draws only from
/// `Pcg64::new(mix(zone_seed, 0), stream::MAP)`, like the cave's first
/// attempt, and returns that stream to become `Rngs::map`, and the centre
/// of the room nearest the middle: arriving in a room, not a corridor.
/// Always at least one room.
pub fn generate_rooms(zone_seed: u64, params: &RoomsParams) -> (Terrain, Pcg64, (i32, i32)) {
    let mut rng = Pcg64::new(u128::from(mix(zone_seed, 0)), stream::MAP);
    let mut terrain = Grid::new(params.width, params.height, Tile::Wall);
    let mut rooms: Vec<Room> = Vec::new();
    for _ in (0..params.attempts).take(game_core::MAX_ITERATIONS) {
        let w = rng.random_range(params.min_size..=params.max_size);
        let h = rng.random_range(params.min_size..=params.max_size);
        let x = rng.random_range(1..=(params.width - w - 1).max(1));
        let y = rng.random_range(1..=(params.height - h - 1).max(1));
        let room = Room { x, y, w, h };
        if rooms.iter().any(|other| room.crowds(*other)) {
            continue;
        }
        for ry in room.y..room.y + room.h {
            for rx in room.x..room.x + room.w {
                carve(&mut terrain, (rx, ry));
            }
        }
        rooms.push(room);
    }
    connect(&mut terrain, &rooms, &mut rng);
    if params.doors > 0 {
        hang_doors(&mut terrain, &rooms, params.doors, &mut rng);
    }
    let (cx, cy) = (params.width / 2, params.height / 2);
    if rooms.is_empty() {
        // Only with no attempts at all, which `check` refuses.
        for y in cy - 1..=cy + 1 {
            for x in cx - 1..=cx + 1 {
                carve(&mut terrain, (x, y));
            }
        }
    }
    let arrival = rooms
        .iter()
        .map(|room| room.centre())
        .min_by_key(|&(x, y)| (x - cx).pow(2) + (y - cy).pow(2))
        .unwrap_or((cx, cy));
    (terrain, rng, arrival)
}

impl RoomsParams {
    /// Whether these parameters can lay out a floor, and why not.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.width < 20 || self.height < 10 {
            return Err("width must be at least 20 and height at least 10");
        }
        if self.attempts == 0 {
            return Err("attempts must be at least 1");
        }
        if self.min_size < 2 || self.max_size < self.min_size {
            return Err("room sizes must be at least 2, max_size no less than min_size");
        }
        if self.max_size + 2 > self.height.min(self.width) {
            return Err("max_size must leave room for walls");
        }
        Ok(())
    }
}

/// An axis-aligned room's inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Room {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Room {
    fn centre(self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    /// Overlapping, or touching: rooms keep a wall between them.
    fn crowds(self, other: Room) -> bool {
        self.x <= other.x + other.w
            && other.x <= self.x + self.w
            && self.y <= other.y + other.h
            && other.y <= self.y + self.h
    }
}

fn carve(terrain: &mut Terrain, (x, y): (i32, i32)) {
    if x > 0 && y > 0 && x < terrain.width - 1 && y < terrain.height - 1 {
        terrain.set(x, y, Tile::Floor);
    }
}

/// Joins every room to the rest, nearest first (a spanning tree grown from
/// the first room): each time, the unjoined room nearest a joined one digs
/// an L-shaped corridor toward it, and stops at the first joined floor it
/// reaches. So corridors stay short and never run beside one another to the
/// same place.
fn connect(terrain: &mut Terrain, rooms: &[Room], rng: &mut Pcg64) {
    let mut joined = Grid::new(terrain.width, terrain.height, false);
    let mut done = vec![false; rooms.len()];
    let join = |joined: &mut Grid<bool>, room: Room| {
        for y in room.y..room.y + room.h {
            for x in room.x..room.x + room.w {
                joined.set(x, y, true);
            }
        }
    };
    let Some(&first) = rooms.first() else {
        return;
    };
    join(&mut joined, first);
    done[0] = true;
    let distance = |a: Room, b: Room| {
        let ((ax, ay), (bx, by)) = (a.centre(), b.centre());
        (ax - bx).pow(2) + (ay - by).pow(2)
    };
    let mut budget = 0usize;
    while let Some((next, to)) = (0..rooms.len())
        .take(game_core::MAX_ITERATIONS)
        .filter(|&i| !done[i])
        .flat_map(|i| (0..rooms.len()).filter(|&j| done[j]).map(move |j| (i, j)))
        .min_by_key(|&(i, j)| (distance(rooms[i], rooms[j]), i, j))
    {
        budget += 1;
        if budget > game_core::MAX_ITERATIONS {
            break;
        }
        let ((ax, ay), (bx, by)) = (rooms[next].centre(), rooms[to].centre());
        // Horizontal first or vertical first, so corridors vary.
        let corner = if rng.random_bool(0.5) {
            (bx, ay)
        } else {
            (ax, by)
        };
        let (mut x, mut y) = (ax, ay);
        'dig: for target in [corner, (bx, by)] {
            while (x, y) != target {
                x += (target.0 - x).signum();
                y += (target.1 - y).signum();
                if joined.get(x, y) == Some(&true) {
                    break 'dig;
                }
                carve(terrain, (x, y));
                joined.set(x, y, true);
            }
        }
        join(&mut joined, rooms[next]);
        done[next] = true;
    }
}

/// A door, at `percent` chance each, in every doorway: a one-tile gap in a
/// room's surrounding wall, with wall on both sides along it, and no door
/// already within two tiles. Rooms in the
/// order placed, each ring clockwise from its top-left corner.
fn hang_doors(terrain: &mut Terrain, rooms: &[Room], percent: u32, rng: &mut Pcg64) {
    let wall = |terrain: &Terrain, x, y| terrain.get(x, y) == Some(&Tile::Wall);
    for room in rooms {
        let (left, top, right, bottom) = (room.x - 1, room.y - 1, room.x + room.w, room.y + room.h);
        let ring = (left + 1..right)
            .map(|x| (x, top, true))
            .chain((top + 1..bottom).map(|y| (right, y, false)))
            .chain((left + 1..right).rev().map(|x| (x, bottom, true)))
            .chain((top + 1..bottom).rev().map(|y| (left, y, false)));
        for (x, y, across) in ring.collect::<Vec<_>>() {
            let doorway = terrain.get(x, y) == Some(&Tile::Floor)
                && if across {
                    wall(terrain, x - 1, y) && wall(terrain, x + 1, y)
                } else {
                    wall(terrain, x, y - 1) && wall(terrain, x, y + 1)
                };
            // One door to a passage: two rooms a step apart would hang one each.
            let near_door = (-2..=2)
                .flat_map(|dy| (-2..=2).map(move |dx| (x + dx, y + dy)))
                .any(|(nx, ny)| terrain.get(nx, ny) == Some(&Tile::Door));
            if doorway && !near_door && rng.random_range(0..100) < percent {
                terrain.set(x, y, Tile::Door);
            }
        }
    }
}
