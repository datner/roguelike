//! Vaults (docs/plans/vaults.md): `data/vaults/<Key>.ron`, one handmade layout each, with the creatures and things it lays. Checked at load with the blueprints, so a bad layout fails there, never on a floor.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::blueprint::{BlueprintError, Blueprints};
use crate::map::Tile;

/// The one-armed man's vaults, placed by code on a first dive, never rolled (docs/plans/vaults.md, Decisions).
#[expect(dead_code, reason = "slice 5 places the first dive's vaults")]
pub const FIRST_DIVE: [&str; 2] = ["LostArm", "FirstSign"];
/// The largest a layout may be, in cells, each way.
pub const MAX_SIDE: usize = 20;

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

/// A creature or thing a layout character lays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thing {
    pub blueprint: String,
    #[serde(default)]
    pub asleep: bool,
}

/// A vault as stamped on this floor (saved in `GameState.vaults`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub key: String,
    /// Every tile the layout laid, kept tiles excluded.
    pub footprint: Vec<(i32, i32)>,
    pub things: Vec<((i32, i32), Thing)>,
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
    #[cfg_attr(not(test), expect(dead_code, reason = "slice 4 places things"))]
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
        other => Mark::Thing(other),
    }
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
        if blueprints.id(&thing.blueprint).is_none() {
            return Err(bad(format!(
                "things names unknown blueprint {:?}",
                thing.blueprint
            )));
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
        if blueprints.dungeon(dungeon).is_none() {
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

/// `data/vaults/*.ron` when the directory exists, else none.
pub(crate) fn read(data: &Path) -> Result<BTreeMap<String, Vault>, BlueprintError> {
    let dir = data.join("vaults");
    if !dir.is_dir() {
        return Ok(BTreeMap::new());
    }
    crate::dungeon::read_dir(&dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blueprint::ron_options;
    use crate::state::tests::test_blueprints;
    use std::path::Path;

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
        ];
        for (ch, tile) in tiles {
            assert!(matches!(mark(ch), Mark::Tile(t) if t == tile), "{ch:?}");
        }
        assert!(matches!(mark(' '), Mark::Keep));
        assert!(matches!(mark('g'), Mark::Thing('g')));
    }

    #[test]
    fn no_vault_directory_means_none() {
        assert!(read(Path::new("no/such/dir")).unwrap().is_empty());
    }
}
