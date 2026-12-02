//! The find table (docs/plans/finds.md, Decisions): everything that can lie about, one entry
//! each, rolled by rarity through `rarity::roll`. A floor's unnamed scatter asks it "what is
//! found here"; a cache and a guardian's hoard will ask the same question.

use std::path::Path;

use rand_pcg::Pcg64;
use serde::Deserialize;

use crate::blueprint::{BlueprintError, BlueprintId, Blueprints, ComponentDef, ron_options};

fn any_floor() -> (u32, u32) {
    (1, u32::MAX)
}

/// One thing that can be found: a blueprint as it is, or a recipe made when rolled.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FindDef {
    #[serde(default)]
    pub blueprint: Option<String>,
    /// A signature find (slice 7 makes it); until then `roll` skips it.
    #[serde(default)]
    pub recipe: Option<String>,
    /// None: `Rarities::commonest`.
    #[serde(default)]
    pub rarity: Option<String>,
    /// None: 1.
    #[serde(default)]
    pub weight: Option<u32>,
    #[serde(default)]
    pub dungeons: Vec<String>,
    #[serde(default = "any_floor")]
    pub floors: (u32, u32),
    #[serde(default)]
    pub phases: Vec<String>,
    /// Free words a cache asks for (`blade`, `focus`, `charm`, `tool`).
    #[serde(default)]
    pub tags: Vec<String>,
}

/// What a cache asks of the roll.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "the cache vault's things ask with it (finds slice 8)"
)]
pub struct FindRoll {
    /// A rarity: nothing commoner is rolled.
    #[serde(default)]
    pub least: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Where a find is rolled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Here {
    pub dungeon: String,
    pub floor: u32,
    pub phase: String,
}

/// `data/finds.ron` when it exists, else an empty table (content then scatters uniformly).
pub(crate) fn read(data: &Path) -> Result<Vec<FindDef>, BlueprintError> {
    let path = data.join("finds.ron");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(BlueprintError::Io(path, err)),
    };
    ron_options()
        .from_str(&text)
        .map_err(|err| BlueprintError::Parse(path.clone(), Box::new(err)))
}

/// Every rule an entry must keep, so a roll never fails during play.
pub(crate) fn check(
    at: usize,
    def: &FindDef,
    blueprints: &Blueprints,
) -> Result<(), BlueprintError> {
    let bad = |why: String| BlueprintError::BadFind(format!("entry {at}: {why}"));
    match (&def.blueprint, &def.recipe) {
        (Some(_), Some(_)) | (None, None) => {
            return Err(bad("needs exactly one of blueprint and recipe".into()));
        }
        (Some(name), None) => {
            let Some(found) = blueprints.get(name) else {
                return Err(bad(format!("names unknown blueprint {name:?}")));
            };
            let has = |want: fn(&ComponentDef) -> bool| found.components.iter().any(want);
            if !has(|def| matches!(def, ComponentDef::Item)) {
                return Err(bad(format!("{name:?} is no Item")));
            }
            if has(|def| matches!(def, ComponentDef::Material(_) | ComponentDef::Keepsake)) {
                return Err(bad(format!("{name:?} is a Material or a Keepsake")));
            }
            // Tools never heal (a heal undoes the rest budget): add a healing part here.
            if has(|def| matches!(def, ComponentDef::Regeneration(_))) {
                return Err(bad(format!("{name:?} restores health")));
            }
        }
        (None, Some(name)) => {
            if !blueprints
                .recipes()
                .iter()
                .any(|recipe| &recipe.name == name)
            {
                return Err(bad(format!("names unknown recipe {name:?}")));
            }
        }
    }
    if let Some(rarity) = &def.rarity
        && !blueprints.rarities().knows(rarity)
    {
        return Err(bad(format!("rarity {rarity:?} is not in rarity.ron")));
    }
    if def.weight == Some(0) {
        return Err(bad("weight must be above 0".into()));
    }
    if def.floors.0 == 0 || def.floors.0 > def.floors.1 {
        return Err(bad(
            "floors must start at 1 and not end before they start".into()
        ));
    }
    for dungeon in &def.dungeons {
        if blueprints.dungeon(dungeon).is_none() {
            return Err(bad(format!("names unknown dungeon {dungeon:?}")));
        }
    }
    Ok(())
}

fn applies(def: &FindDef, here: &Here) -> bool {
    (def.dungeons.is_empty() || def.dungeons.contains(&here.dungeon))
        && (def.floors.0..=def.floors.1).contains(&here.floor)
        && (def.phases.is_empty() || def.phases.contains(&here.phase))
}

/// Rolls one thing found here: among the entries that apply, are at least `least` and carry any
/// of `tags` (none: all), by `rarity::roll` on the caller's stream. A recipe entry is skipped
/// until signature finds are made.
pub(crate) fn roll(
    blueprints: &Blueprints,
    here: &Here,
    least: Option<&str>,
    tags: &[String],
    rng: &mut Pcg64,
) -> Option<BlueprintId> {
    let rarities = blueprints.rarities();
    let commonest = rarities.commonest();
    let rarity_of = |def: &FindDef| def.rarity.clone().unwrap_or_else(|| commonest.to_string());
    // Rarest first, so an entry is rare enough when its place is no later than `least`'s.
    let place = |name: &str| rarities.all().iter().position(|r| r.name == name);
    let floor = match least {
        Some(name) => Some(place(name)?),
        None => None,
    };
    let entries: Vec<(String, u32, BlueprintId)> = blueprints
        .finds()
        .iter()
        .filter(|def| applies(def, here))
        .filter(|def| tags.is_empty() || def.tags.iter().any(|tag| tags.contains(tag)))
        .filter(|def| {
            floor.is_none_or(|floor| place(&rarity_of(def)).is_some_and(|own| own <= floor))
        })
        .filter_map(|def| {
            let id = blueprints.id(def.blueprint.as_deref()?)?;
            Some((rarity_of(def), def.weight.unwrap_or(1), id))
        })
        .collect();
    let pick = crate::rarity::roll(
        rarities,
        &entries,
        |entry| entry.0.as_str(),
        |entry| entry.1,
        rng,
    )?;
    Some(pick.2)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use rand::SeedableRng;

    use super::*;
    use crate::rarity::{Rarities, Rarity};

    fn entry(blueprint: &str, rarity: &str) -> FindDef {
        FindDef {
            blueprint: Some(blueprint.into()),
            recipe: None,
            rarity: Some(rarity.into()),
            weight: None,
            dungeons: vec![],
            floors: any_floor(),
            phases: vec![],
            tags: vec![],
        }
    }

    fn rarities() -> Rarities {
        let r = |name: &str, odds| Rarity {
            name: name.into(),
            odds,
        };
        Rarities::new(vec![r("rare", 5), r("uncommon", 20), r("common", 75)]).expect("odds sum")
    }

    fn with(table: Vec<FindDef>) -> Result<Blueprints, BlueprintError> {
        crate::state::tests::test_blueprints()
            .with_rarities(rarities())
            .with_finds(table)
    }

    fn here() -> Here {
        Here {
            dungeon: "Test".into(),
            floor: 2,
            phase: "Embers".into(),
        }
    }

    fn rolled(
        blueprints: &Blueprints,
        here: &Here,
        least: Option<&str>,
        tags: &[String],
    ) -> BTreeSet<BlueprintId> {
        (0..400u64)
            .filter_map(|seed| {
                roll(
                    blueprints,
                    here,
                    least,
                    tags,
                    &mut Pcg64::seed_from_u64(seed),
                )
            })
            .collect()
    }

    /// The test content has two items, so two rarities are told apart.
    fn three() -> Blueprints {
        with(vec![
            entry("Shiv", "common"),
            entry("LeatherArmor", "uncommon"),
        ])
        .expect("table loads")
    }

    #[test]
    fn an_entry_per_rarity_is_rolled_by_its_band() {
        let blueprints = three();
        let got = rolled(&blueprints, &here(), None, &[]);
        let ids: BTreeSet<_> = ["Shiv", "LeatherArmor"]
            .iter()
            .filter_map(|n| blueprints.id(n))
            .collect();
        assert_eq!(got, ids);
    }

    #[test]
    fn least_never_rolls_a_commoner_find() {
        let blueprints = three();
        let shiv = blueprints.id("Shiv").expect("Shiv");
        let got = rolled(&blueprints, &here(), Some("uncommon"), &[]);
        assert!(!got.is_empty() && !got.contains(&shiv));
    }

    #[test]
    fn tags_keep_only_tagged_entries() {
        let mut shiv = entry("Shiv", "common");
        shiv.tags = vec!["blade".into()];
        let blueprints = with(vec![shiv, entry("LeatherArmor", "common")]).expect("loads");
        let got = rolled(&blueprints, &here(), None, &["blade".to_string()]);
        assert_eq!(got, BTreeSet::from([blueprints.id("Shiv").expect("Shiv")]));
    }

    #[test]
    fn an_entry_outside_its_place_never_rolls() {
        let mut floors = entry("Shiv", "common");
        floors.floors = (5, 6);
        let mut dungeon = entry("Shiv", "common");
        dungeon.dungeons = vec!["Test".into()];
        let mut phase = entry("Shiv", "common");
        phase.phases = vec!["Rime".into()];
        for def in [floors, phase] {
            let blueprints = with(vec![def]).expect("loads");
            assert!(rolled(&blueprints, &here(), None, &[]).is_empty());
        }
        let blueprints = with(vec![dungeon]).expect("loads");
        let elsewhere = Here {
            dungeon: "Other".into(),
            ..here()
        };
        assert!(rolled(&blueprints, &elsewhere, None, &[]).is_empty());
        assert!(!rolled(&blueprints, &here(), None, &[]).is_empty());
    }

    #[test]
    fn a_bad_table_is_refused() {
        let mut both = entry("Shiv", "common");
        both.recipe = Some("Anything".into());
        let mut neither = entry("Shiv", "common");
        neither.blueprint = None;
        let mut zero = entry("Shiv", "common");
        zero.weight = Some(0);
        for def in [
            both,
            neither,
            entry("Nothing", "common"),
            entry("Bone", "common"),
            entry("Shiv", "mythic"),
            zero,
        ] {
            let got = with(vec![def.clone()]);
            assert!(
                matches!(got, Err(BlueprintError::BadFind(_))),
                "{def:?} loaded"
            );
        }
    }

    /// The shipped table lists exactly what the floors scattered before it, so they hold the
    /// same kinds.
    #[test]
    fn the_shipped_table_lists_every_item() {
        let blueprints = Blueprints::load(&crate::testkit::data()).expect("content loads");
        let listed: BTreeSet<_> = blueprints
            .finds()
            .iter()
            .filter_map(|def| blueprints.id(def.blueprint.as_deref()?))
            .collect();
        let items: BTreeSet<_> = blueprints.items().into_iter().collect();
        assert_eq!(listed, items);
    }

    #[test]
    fn the_same_seed_finds_the_same_things() {
        let blueprints = three();
        let run = || -> Vec<_> {
            let mut rng = Pcg64::seed_from_u64(7);
            (0..20)
                .map(|_| roll(&blueprints, &here(), None, &[], &mut rng))
                .collect()
        };
        assert_eq!(run(), run());
    }
}
