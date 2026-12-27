//! Buildings and households as data (docs/specs/camp-generation.md, Data; ADR 0042): the
//! catalogue the camp's generator builds from. Read from `data/camp/buildings/*.ron` and
//! `data/camp/households.ron`, checked once against the blueprints at load, so a bad legend or a
//! household that names a building nobody drew fails the load, never a placement.

use crate::base::blueprint::BlueprintError;
use crate::base::blueprints::{Blueprints, ComponentDef};
use crate::content::{Content, Source, Table, folder, optional};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Where, relative to the lot's street, a building's door goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Door {
    #[default]
    Street,
    Side,
    Back,
}

/// A feature of the land a piece or household may lean towards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Feature {
    Water,
    Road,
    Entrance,
    Rock,
}

/// Loose glyphs gathered round a stamp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Around {
    pub glyph: char,
    pub count: (u32, u32),
}

fn once() -> (u32, u32) {
    (1, 1)
}

/// How an inside piece stands to the walls: it cannot both keep to one and off every one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    #[default]
    Anywhere,
    /// Some tile touches a wall.
    Wall,
    /// No tile touches a wall, even at a corner: it stands free in the room's middle.
    Away,
}

/// One rigid stamp, turned at random, with loose glyphs gathered round it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub inside: bool,
    pub stamp: Vec<String>,
    #[serde(default)]
    pub around: Vec<Around>,
    /// Where an inside piece stands against the walls.
    #[serde(default)]
    pub place: Place,
    /// An outside piece that stands close to this feature.
    #[serde(default)]
    pub near: Option<Feature>,
    #[serde(default = "once")]
    pub count: (u32, u32),
    /// The room kind an inside piece stands in (one of its building's `rooms`); `None` stands
    /// anywhere inside.
    #[serde(default)]
    pub room: Option<String>,
}

/// One kind of room a building is divided into (docs/plans/camp-growth.md, slice 7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    pub kind: String,
    #[serde(default = "once")]
    pub count: (u32, u32),
    /// Floor cells it needs at least.
    #[serde(default = "one")]
    pub min: u32,
    /// It must have floor against an outer wall.
    #[serde(default)]
    pub outer: bool,
    /// A hub: rooms grow off it and are reached through it, as off the common room. A kind is a
    /// class, so what a room does is said here, never by its name.
    #[serde(default)]
    pub hub: bool,
    /// The building's core stands in a room of this kind; with no room flagged it stands in the
    /// common room.
    #[serde(default)]
    pub holds_core: bool,
    /// The room has a mirror axis, from the middle of its door wall to the far wall: its door
    /// stands on the axis, furniture goes down in reflected pairs and its core, if it holds one,
    /// stands on the axis against the far wall. Only the first room (the one with the front door)
    /// may be symmetric.
    #[serde(default)]
    pub symmetric: bool,
    /// A small room cut off the back wall: it sits side by side with its kind-mates behind the
    /// common room, each two cells wide and entered from it by a door in the wall between. A
    /// building whose other rooms are all `rear` is divided so, not in slabs across its depth.
    #[serde(default)]
    pub rear: bool,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub w: (u32, u32),
    pub h: (u32, u32),
}

/// What a building keeps (its core), may flex (its shell, its pieces) and names (its legend).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Building {
    pub id: String,
    /// Local glyph to furniture blueprint, so two buildings never fight over a glyph.
    pub legend: BTreeMap<char, String>,
    /// Rows stamped against a real wall; ' ' is anything, '.' must stay floor.
    pub core: Vec<String>,
    pub size: Size,
    /// Percent chance of a second, overlapping rectangle.
    #[serde(default)]
    pub wing: u8,
    #[serde(default)]
    pub open_side: bool,
    #[serde(default)]
    pub door: Door,
    #[serde(default)]
    pub pieces: Vec<Piece>,
    /// Percent chance of a fenced yard behind the open side.
    #[serde(default)]
    pub yard: Option<u8>,
    /// The rooms its floor is divided into, the first the one its door opens into and its core
    /// stands in; empty keeps one undivided floor.
    #[serde(default)]
    pub rooms: Vec<Room>,
}

/// What a household's back holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Back {
    Garden,
    Coop,
    Pen,
}

/// What a want points at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Feature(Feature),
    Household(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Want {
    Near(Target),
    Away(Target),
}

/// Who comes: a trade's buildings (front first), what its back holds and where it wants to be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Household {
    pub id: String,
    pub buildings: Vec<String>,
    #[serde(default)]
    pub back: Vec<Back>,
    #[serde(default)]
    pub wants: Vec<Want>,
    /// Only one of it ever settles.
    #[serde(default)]
    pub once: bool,
    /// How the camp's economy draws it (docs/plans/prosperity.md, Buildings).
    #[serde(default)]
    pub trade: Trade,
    /// A service trade comes once the camp has this many households.
    #[serde(default)]
    pub from: usize,
    /// What it costs the purse each cycle while it stands thriving or struggling.
    #[serde(default)]
    pub upkeep: u64,
    /// What its site wants before it opens (docs/plans/prosperity.md, A slot is bought or
    /// found). Empty opens at once: the inn's lean-to needs nothing.
    #[serde(default)]
    pub slots: Vec<Slot>,
    /// The household that opens in its place when a find fills one of its bought-or-found
    /// slots (the smith whose forge-stone came from below). It shares its buildings and is
    /// never drawn itself.
    #[serde(default)]
    pub found: Option<String>,
    /// The inn's kind: it never goes. A fallen one drops a tier, down to its free first.
    #[serde(default)]
    pub lasting: bool,
    /// Poorest first; empty for a household with one rung, paying `upkeep`.
    #[serde(default)]
    pub tiers: Vec<Tier>,
}

/// What draws a household to the camp.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trade {
    /// The camp's own people, never drawn by the economy.
    #[default]
    Home,
    /// Turns what dives bring home into worth: drawn by the tag of recent income.
    Base(crate::base::worth::Tag),
    /// Lives off the people already there: drawn by the camp's size.
    Service,
}

/// One thing a site wants: its words on the site's list, how it may be filled, what the purse
/// pays to order it, and what finds fill it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub what: String,
    pub fill: Fill,
    /// What ordering it costs the purse (`Either`, `Bought`).
    #[serde(default)]
    pub price: u64,
    /// The finds that fill it (`Either`, `Found`): worth of one tag, delivered over as many
    /// dives as it takes.
    #[serde(default)]
    pub takes: Option<Takes>,
}

/// How a slot may be filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fill {
    /// Ordered with the purse, or filled at once by a find.
    Either,
    /// Only a find fills it: rare, for special buildings.
    Found,
    /// Only coin: glass, a bell, foreign wine. Never on a lasting household's lowest tier.
    Bought,
}

/// The finds a slot takes: this much worth of this tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Takes {
    pub tag: crate::base::worth::Tag,
    pub worth: u32,
}

/// One rung of a household that can fall and climb: the inn's lean-to, alehouse, crossroads inn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tier {
    pub name: String,
    pub upkeep: u64,
    /// The building that stands at this rung; the inn grows into the next one in place.
    pub building: String,
    /// Whether the stash is locked up at this rung: a gap takes from it as one a size shorter
    /// would (docs/plans/prosperity.md, An alehouse's lock softens the gap).
    #[serde(default)]
    pub locks: bool,
    /// The box the inn keeps at this rung, if it keeps one.
    #[serde(default)]
    pub strongbox: Option<Strongbox>,
}

/// The crossroads inn's box (docs/plans/prosperity.md, The bank is one box).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Strongbox {
    /// How much of the character's credit each thing put in costs.
    pub fee: u64,
    /// How many things it holds.
    pub holds: usize,
}

impl Household {
    /// What it pays a cycle at `tier`.
    pub fn due(&self, tier: usize) -> u64 {
        self.tiers.get(tier).map_or(self.upkeep, |t| t.upkeep)
    }
}

/// The camp's catalogue, unchecked until `Blueprints::from_content` has the furniture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settlement {
    pub buildings: BTreeMap<String, Building>,
    pub households: Vec<Household>,
}

/// The camp's buildings and households (`data/camp/`); empty for content
/// without.
pub fn settlement(blueprints: &Blueprints) -> &Settlement {
    static NONE: Settlement = Settlement {
        buildings: BTreeMap::new(),
        households: Vec::new(),
    };
    blueprints.table::<Settlement>().unwrap_or(&NONE)
}

/// The assembly's load step for the settlement: checked against the
/// furniture, then kept.
pub(crate) fn install(
    blueprints: &mut Blueprints,
    content: &Content,
) -> Result<(), BlueprintError> {
    let settlement = content.require::<Settlement>()?.clone();
    check(&settlement, blueprints)?;
    blueprints.insert_table(settlement);
    Ok(())
}

impl Table for Settlement {
    const NAME: &'static str = "camp catalogue";

    fn build(src: &dyn Source, _: &Content) -> Result<Self, BlueprintError> {
        Ok(Self {
            buildings: folder(src, "camp/buildings")?,
            households: optional(src, "camp/households.ron")?.unwrap_or_default(),
        })
    }
}

fn bad(why: String) -> BlueprintError {
    BlueprintError::BadSettlement(why)
}

/// The rows' width and height; rows of different length are the widest.
fn extent(rows: &[String]) -> (u32, u32) {
    let width = rows
        .iter()
        .map(|row| row.chars().count())
        .max()
        .unwrap_or(0);
    (
        u32::try_from(width).unwrap_or(u32::MAX),
        u32::try_from(rows.len()).unwrap_or(u32::MAX),
    )
}

fn check_building(stem: &str, building: &Building, blueprints: &Blueprints) -> Result<(), String> {
    let id = &building.id;
    if id != stem {
        return Err(format!("building {id:?} is in the file {stem}.ron"));
    }
    for (glyph, name) in &building.legend {
        let furniture = blueprints.get(name).is_some_and(|b| {
            b.components
                .iter()
                .any(|c| matches!(c, ComponentDef::Furniture))
        });
        if !furniture {
            return Err(format!(
                "building {id:?}: legend {glyph:?} names {name:?}, which is not a furniture blueprint"
            ));
        }
    }
    let known = |glyph: char| glyph == ' ' || glyph == '.' || building.legend.contains_key(&glyph);
    let rows = building
        .core
        .iter()
        .chain(building.pieces.iter().flat_map(|piece| piece.stamp.iter()));
    for glyph in rows.flat_map(|row| row.chars()) {
        if !known(glyph) {
            return Err(format!(
                "building {id:?}: glyph {glyph:?} is not in its legend"
            ));
        }
    }
    for piece in &building.pieces {
        if let Some(around) = piece.around.iter().find(|a| !known(a.glyph)) {
            return Err(format!(
                "building {id:?}: glyph {:?} is not in its legend",
                around.glyph
            ));
        }
        if piece.stamp.iter().all(|row| row.trim().is_empty()) {
            return Err(format!("building {id:?}: a piece's stamp is empty"));
        }
        if let Some(room) = &piece.room {
            if !piece.inside {
                return Err(format!(
                    "building {id:?}: an outside piece names the room {room:?}"
                ));
            }
            if !building.rooms.iter().any(|r| r.kind == *room) {
                return Err(format!(
                    "building {id:?}: a piece names the room {room:?}, which it does not list"
                ));
            }
        }
    }
    if let Some(room) = building.rooms.iter().find(|r| r.count.0 > r.count.1) {
        return Err(format!(
            "building {id:?}: room {:?}'s count runs backwards",
            room.kind
        ));
    }
    if building.core.iter().all(|row| row.trim().is_empty()) {
        return Err(format!("building {id:?}: the core is empty"));
    }
    if let Some(room) = building
        .rooms
        .iter()
        .find(|r| r.holds_core && r.count.0 == 0)
    {
        return Err(format!(
            "building {id:?}: room {:?} holds the core but may be rolled away",
            room.kind
        ));
    }
    if building.rooms.iter().skip(1).any(|r| r.symmetric) {
        return Err(format!(
            "building {id:?}: only the first room, the one with the front door, may be symmetric"
        ));
    }
    if building.rooms.first().is_some_and(|r| r.symmetric) {
        // Mirrored about an axis, a core that is not its own reflection could not stand on it.
        let mirrored = building.core.iter().all(|row| {
            let cells: Vec<char> = row.chars().collect();
            cells.iter().eq(cells.iter().rev())
        });
        if !mirrored {
            return Err(format!(
                "building {id:?}: a symmetric room's core must read the same mirrored"
            ));
        }
    }
    let (min_w, min_h) = (building.size.w.0, building.size.h.0);
    if building.size.w.0 > building.size.w.1 || building.size.h.0 > building.size.h.1 {
        return Err(format!("building {id:?}: a size range runs backwards"));
    }
    // The smallest shell's floor is inside its walls.
    let (core_w, core_h) = extent(&building.core);
    if core_w + 2 > min_w || core_h + 2 > min_h {
        return Err(format!(
            "building {id:?}: its core ({core_w}x{core_h}) does not fit the smallest shell ({min_w}x{min_h})"
        ));
    }
    Ok(())
}

fn check_household(
    household: &Household,
    settlement: &Settlement,
    seen: &mut Vec<String>,
) -> Result<(), String> {
    let id = &household.id;
    if seen.contains(id) {
        return Err(format!("household {id:?} is listed twice"));
    }
    seen.push(id.clone());
    if household.buildings.is_empty() {
        return Err(format!("household {id:?} has no building"));
    }
    if let Some(name) = household
        .buildings
        .iter()
        .find(|name| !settlement.buildings.contains_key(*name))
    {
        return Err(format!("household {id:?} names unknown building {name:?}"));
    }
    if household.lasting && household.due(0) != 0 {
        return Err(format!(
            "household {id:?} is lasting, so its first rung is free"
        ));
    }
    check_slots(household)?;
    if let Some(tier) = household
        .tiers
        .iter()
        .find(|t| !settlement.buildings.contains_key(&t.building))
    {
        return Err(format!(
            "household {id:?}: tier {:?} names unknown building {:?}",
            tier.name, tier.building
        ));
    }
    if let Some(first) = household.tiers.first()
        && household.buildings.first() != Some(&first.building)
    {
        return Err(format!(
            "household {id:?}: its first building is not its first tier's {:?}",
            first.building
        ));
    }
    if let Some(variant) = &household.found {
        let Some(other) = settlement.households.iter().find(|h| h.id == *variant) else {
            return Err(format!(
                "household {id:?} has unknown found variant {variant:?}"
            ));
        };
        if other.buildings != household.buildings {
            return Err(format!(
                "household {id:?}: its found variant {variant:?} has other buildings"
            ));
        }
    }
    for want in &household.wants {
        let (Want::Near(target) | Want::Away(target)) = want;
        if let Target::Household(other) = target
            && !settlement.households.iter().any(|h| h.id == *other)
        {
            return Err(format!(
                "household {id:?} wants unknown household {other:?}"
            ));
        }
    }
    Ok(())
}

/// Each slot can be filled the way it says, and a lasting household's lowest tier (its site's
/// list) wants nothing only coin buys: there is always an inn.
fn check_slots(household: &Household) -> Result<(), String> {
    let id = &household.id;
    for slot in &household.slots {
        let what = &slot.what;
        let found = matches!(slot.fill, Fill::Either | Fill::Found);
        let bought = matches!(slot.fill, Fill::Either | Fill::Bought);
        if found != slot.takes.is_some_and(|t| t.worth > 0) {
            return Err(format!(
                "household {id:?}: slot {what:?} takes finds only if it can be found"
            ));
        }
        if bought != (slot.price > 0) {
            return Err(format!(
                "household {id:?}: slot {what:?} has a price only if it can be bought"
            ));
        }
        if household.lasting && slot.fill == Fill::Bought {
            return Err(format!(
                "household {id:?} is lasting, so its lowest tier wants no bought-only {what:?}"
            ));
        }
    }
    Ok(())
}

/// Every building against the blueprints, every household against the buildings.
pub(crate) fn check(
    settlement: &Settlement,
    blueprints: &Blueprints,
) -> Result<(), BlueprintError> {
    for (stem, building) in &settlement.buildings {
        check_building(stem, building, blueprints).map_err(bad)?;
    }
    let mut seen = Vec::new();
    for household in &settlement.households {
        check_household(household, settlement, &mut seen).map_err(bad)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Files;

    fn shipped() -> Settlement {
        let content = crate::testkit::loader()
            .load(&crate::content::Dir::new(crate::testkit::data()))
            .expect("the data loads");
        content.require::<Settlement>().expect("loaded").clone()
    }

    #[test]
    fn the_shipped_catalogue_loads() {
        let settlement = shipped();
        assert_eq!(settlement.buildings.len(), 13);
        // Ten trades and the smith's found variant.
        assert_eq!(settlement.households.len(), 11);
        check(&settlement, &crate::testkit::blueprints()).expect("it is valid");
    }

    fn refused(edit: impl FnOnce(&mut Settlement)) -> String {
        let mut settlement = shipped();
        edit(&mut settlement);
        check(&settlement, &crate::testkit::blueprints())
            .expect_err("a bad catalogue is refused")
            .to_string()
    }

    #[test]
    fn a_legend_must_name_furniture() {
        let why = refused(|s| {
            s.buildings
                .get_mut("smithy")
                .map(|b| b.legend.insert('^', "campfire".into()));
        });
        assert!(why.contains("not a furniture blueprint"), "{why}");
        let why = refused(|s| {
            s.buildings
                .get_mut("smithy")
                .map(|b| b.legend.insert('^', "nothing_like_it".into()));
        });
        assert!(why.contains("not a furniture blueprint"), "{why}");
    }

    #[test]
    fn a_glyph_must_be_in_the_legend() {
        let why = refused(|s| {
            s.buildings.get_mut("smithy").unwrap().core = vec!["^?".into()];
        });
        assert!(why.contains("not in its legend"), "{why}");
    }

    #[test]
    fn a_core_must_fit_the_smallest_shell() {
        let why = refused(|s| {
            s.buildings.get_mut("shrine").unwrap().core = vec!["*_*".into(); 4];
        });
        assert!(why.contains("does not fit"), "{why}");
    }

    #[test]
    fn a_stamp_must_not_be_empty() {
        let why = refused(|s| {
            s.buildings.get_mut("house").unwrap().pieces[0].stamp = vec![" ".into()];
        });
        assert!(why.contains("stamp is empty"), "{why}");
    }

    #[test]
    fn a_piece_names_a_room_its_building_lists() {
        let why = refused(|s| {
            s.buildings.get_mut("alehouse").unwrap().pieces[0].room = Some("cellar".into());
        });
        assert!(why.contains("does not list"), "{why}");
    }

    #[test]
    fn a_tier_names_a_known_building() {
        let why = refused(|s| s.households[0].tiers[1].building = "castle".into());
        assert!(why.contains("unknown building"), "{why}");
    }

    #[test]
    fn a_household_names_known_buildings_and_households() {
        let why = refused(|s| s.households[0].buildings.push("castle".into()));
        assert!(why.contains("unknown building"), "{why}");
        let why = refused(|s| {
            s.households[0]
                .wants
                .push(Want::Near(Target::Household("nobody".into())));
        });
        assert!(why.contains("unknown household"), "{why}");
    }

    /// The two files read, from text, into the types the spec shows.
    #[test]
    fn the_formats_read() {
        let files = Files::new([
            (
                "camp/buildings/hut.ron",
                r#"Building(id: "hut", legend: {'b': "Bed"}, core: ["b"], size: (w: (4, 5), h: (4, 4)), yard: Some(70))"#,
            ),
            (
                "camp/households.ron",
                r#"[Household(id: "a", buildings: ["hut"], back: [Garden], wants: [Near(Feature(Water)), Away(Household("a"))], once: true)]"#,
            ),
        ]);
        let settlement = Settlement::build(&files, &Content::default()).expect("reads");
        assert_eq!(settlement.buildings["hut"].yard, Some(70));
        assert_eq!(settlement.households[0].wants.len(), 2);
    }
}
