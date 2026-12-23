//! The find table (docs/plans/finds.md, Decisions): everything that can lie about, one entry
//! each, rolled by rarity through `rarity::roll`. A floor's unnamed scatter asks it "what is
//! found here"; a cache and a guardian's hoard will ask the same question.

use hecs::Entity;
use rand::RngExt;
use rand_pcg::Pcg64;
use serde::Deserialize;

use crate::base::blueprint::{BlueprintError, BlueprintId};
use crate::base::blueprints::{Blueprints, ComponentDef};
use crate::base::craft;
use crate::base::entity::Quality;
use crate::base::resolve::Mutate;
use crate::base::spawn::Spawn;
use crate::base::state::GameState;

fn any_floor() -> (u32, u32) {
    (1, u32::MAX)
}

/// One thing that can be found: a blueprint as it is, or a recipe made when rolled.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FindDef {
    #[serde(default)]
    pub blueprint: Option<String>,
    /// A signature find: made from the materials of here when rolled (`make`).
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

#[allow(unused_imports)]
// re-exported through crate::find, whose glob rustc does not count as a use
pub use crate::base::floor::FindRoll;

/// Where a find is rolled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Here {
    pub dungeon: String,
    pub floor: u32,
    pub phase: String,
}

/// The find table as a content table (a local type, so `Table` is not orphaned).
#[derive(Debug, Clone)]
pub struct Finds(pub Vec<FindDef>);

impl std::ops::Deref for Finds {
    type Target = Vec<FindDef>;

    fn deref(&self) -> &Vec<FindDef> {
        &self.0
    }
}

/// `finds.ron` when it exists, else an empty table (content then scatters uniformly).
impl crate::content::Table for Finds {
    const NAME: &'static str = "finds";

    fn needs() -> Vec<std::any::TypeId> {
        crate::content::after_damage_types()
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        Ok(Self(
            crate::content::optional(src, "finds.ron")?.unwrap_or_default(),
        ))
    }
}

/// The find table, in `data/finds.ron`'s order; empty when content has none.
pub fn finds(blueprints: &Blueprints) -> &[FindDef] {
    blueprints
        .table::<Finds>()
        .map_or(&[], |finds| finds.as_slice())
}

/// The assembly's load step for finds: each checked (so after the rarities,
/// dungeons and crafting), then kept.
pub(crate) fn install(
    blueprints: &mut Blueprints,
    content: &crate::base::content::Content,
) -> Result<(), BlueprintError> {
    let table = content.require::<Finds>()?.0.clone();
    *blueprints = with_finds(std::mem::take(blueprints), table)?;
    Ok(())
}

/// `blueprints` with `table` as their finds, each checked.
pub fn with_finds(
    mut blueprints: Blueprints,
    table: Vec<FindDef>,
) -> Result<Blueprints, BlueprintError> {
    for (at, def) in table.iter().enumerate() {
        check(at, def, &blueprints)?;
    }
    blueprints.insert_table(Finds(table));
    Ok(blueprints)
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
            let Some(recipe) = crate::base::craft::recipe_defs(blueprints)
                .iter()
                .find(|recipe| &recipe.name == name)
            else {
                return Err(bad(format!("names unknown recipe {name:?}")));
            };
            if recipe.shapes.is_some() {
                return Err(bad(format!("find {name:?} names a working recipe")));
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
        if crate::base::dungeon::dungeon(blueprints, dungeon).is_none() {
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
/// of `tags` (none: all), by `rarity::roll` on the caller's stream. The entry is a blueprint or
/// a recipe; `make` turns it into a thing.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "play rolls through `found`; the tests check the roll alone"
    )
)]
pub(crate) fn roll(
    blueprints: &Blueprints,
    here: &Here,
    least: Option<&str>,
    tags: &[String],
    rng: &mut Pcg64,
) -> Option<FindDef> {
    let at = pick(blueprints, here, least, tags, None, rng)?;
    crate::base::find::finds(blueprints).get(at).cloned()
}

/// Makes what `def` names at `at`: a blueprint entry is spawned as it is; a recipe entry draws
/// each slot's material on the spawn stream from the materials of here that fit it (by id
/// order) and is made by `craft::make` with no carrier and `Plain`. None when a slot has no
/// material here that fits (`found` then rolls again).
pub(crate) fn make(
    state: &mut GameState,
    def: &FindDef,
    here: &Here,
    at: (i32, i32),
) -> Option<Entity> {
    if let Some(name) = &def.blueprint {
        return state.spawn(Spawn::blueprint(name).at(at.0, at.1)).ok();
    }
    let recipe = crate::base::craft::recipe_defs(&state.blueprints)
        .iter()
        .find(|recipe| Some(&recipe.name) == def.recipe.as_ref())?
        .clone();
    let materials = crate::base::dungeon::dungeon(&state.blueprints, &here.dungeon)?
        .materials(&here.phase, &state.blueprints);
    let mut chosen = Vec::with_capacity(recipe.slots.len());
    for slot in &recipe.slots {
        let fits: Vec<BlueprintId> = materials
            .iter()
            .copied()
            .filter(|&id| {
                state.blueprints.by_id(id).is_some_and(|found| {
                    crate::base::craft::fits(
                        &recipe,
                        slot,
                        &crate::base::craft::Fitting::of_blueprint(found),
                    )
                })
            })
            .collect();
        if fits.is_empty() {
            return None;
        }
        chosen.push(fits[state.rngs.spawn.random_range(0..fits.len())]);
    }
    let product = craft::make(state, &recipe, &chosen, Quality::Plain, None)?;
    state.place(product, at);
    Some(product)
}

/// Rolls a find and makes it at `at`; a recipe nothing here fits rolls once more over the other
/// entries, then gives up.
pub(crate) fn found(
    state: &mut GameState,
    here: &Here,
    least: Option<&str>,
    tags: &[String],
    at: (i32, i32),
) -> Option<Entity> {
    let mut skip = None;
    for _ in 0..2 {
        let index = pick(
            &state.blueprints,
            here,
            least,
            tags,
            skip,
            &mut state.rngs.spawn,
        )?;
        let def = crate::base::find::finds(&state.blueprints)
            .get(index)?
            .clone();
        if let Some(made) = make(state, &def, here, at) {
            return Some(made);
        }
        skip = Some(index);
    }
    None
}

/// The index in the table of what `roll` picks, never `skip`'s.
fn pick(
    blueprints: &Blueprints,
    here: &Here,
    least: Option<&str>,
    tags: &[String],
    skip: Option<usize>,
    rng: &mut Pcg64,
) -> Option<usize> {
    let rarities = blueprints.rarities();
    let commonest = rarities.commonest();
    let rarity_of = |def: &FindDef| def.rarity.clone().unwrap_or_else(|| commonest.to_string());
    // Rarest first, so an entry is rare enough when its place is no later than `least`'s.
    let place = |name: &str| rarities.all().iter().position(|r| r.name == name);
    let floor = match least {
        Some(name) => Some(place(name)?),
        None => None,
    };
    let entries: Vec<(String, u32, usize)> = crate::base::find::finds(blueprints)
        .iter()
        .enumerate()
        .filter(|(at, _)| Some(*at) != skip)
        .filter(|(_, def)| applies(def, here))
        .filter(|(_, def)| tags.is_empty() || def.tags.iter().any(|tag| tags.contains(tag)))
        .filter(|(_, def)| {
            floor.is_none_or(|floor| place(&rarity_of(def)).is_some_and(|own| own <= floor))
        })
        .map(|(at, def)| (rarity_of(def), def.weight.unwrap_or(1), at))
        .collect();
    // With `least`, a band commoner than it is rolled as `least` itself: the roll falls only
    // toward the commoner, so a cache's pedestal would otherwise lie empty on most rolls. The
    // same one band draw, so the plain scatter's rolls are unchanged.
    let lifted;
    let bands = match floor {
        Some(floor) => {
            let mut all = rarities.all().to_vec();
            let commoner: u32 = all[floor + 1..].iter().map(|r| r.odds).sum();
            all.truncate(floor + 1);
            all[floor].odds += commoner;
            lifted = crate::rarity::Rarities::new(all).ok()?;
            &lifted
        }
        None => rarities,
    };
    let pick = crate::rarity::roll(
        bands,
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
        crate::base::find::with_finds(
            crate::testkit::test_blueprints().with_rarities(rarities()),
            table,
        )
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
                let def = roll(
                    blueprints,
                    here,
                    least,
                    tags,
                    &mut Pcg64::seed_from_u64(seed),
                )?;
                blueprints.id(def.blueprint.as_deref()?)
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
        let blueprints = crate::testkit::blueprints();
        let listed: BTreeSet<_> = crate::base::find::finds(&blueprints)
            .iter()
            .filter_map(|def| blueprints.id(def.blueprint.as_deref()?))
            .collect();
        let items: BTreeSet<_> = blueprints.items().into_iter().collect();
        assert_eq!(listed, items);
    }

    use crate::base::craft::{Crafting, Give, PropertyDef, RecipeDef, Slot};
    use crate::dungeon::Scatter;
    use crate::entity::{Focus, Material, Name, School};
    use crate::testkit::bare_state_seeded;

    fn recipe_entry(recipe: &str) -> FindDef {
        FindDef {
            blueprint: None,
            recipe: Some(recipe.into()),
            ..entry("Shiv", "common")
        }
    }

    /// A state whose test dungeon scatters a hot hard material and a flexible one in the
    /// Embers only, and whose table has a staff recipe and, beside it, a plain `Shiv` when asked.
    fn embers(seed: u64, with_shiv: bool) -> GameState {
        let mut state = bare_state_seeded(seed);
        let name = |n: &str| ComponentDef::Name(Name(n.into()));
        let material = |props: &[&str]| {
            vec![
                name("scrap"),
                ComponentDef::Item,
                ComponentDef::Material(Material(props.iter().map(|p| p.to_string()).collect())),
                ComponentDef::Stock(crate::entity::Stock("chunk".into())),
            ]
        };
        let property = |name: &str, gives: Vec<Give>| PropertyDef {
            name: name.into(),
            note: String::new(),
            gives,
        };
        let scatter = |blueprint: &str| Scatter {
            count: 1.into(),
            phases: vec!["Embers".into()],
            blueprint: Some(blueprint.into()),
            bottom: false,
        };
        let dungeon = crate::dungeon::Dungeon {
            encounters: Vec::new(),
            items: vec![scatter("Cinder"), scatter("Withy")],

            ..crate::dungeon::tests::test_dungeon()
        };
        let mut table = vec![recipe_entry("Staff")];
        if with_shiv {
            table.push(entry("Shiv", "common"));
        }
        state.blueprints = crate::base::find::with_finds(
            crate::base::dungeon::with_dungeons(
                crate::base::craft::with_crafting_unchecked(
                    state.blueprints.clone().with_rarities(rarities()),
                    Crafting {
                        stocks: Vec::new(),
                        properties: vec![
                            property("hard", vec![]),
                            property("flexible", vec![]),
                            property("hot", vec![Give::School(School::Pyromancy)]),
                        ],
                        recipes: vec![RecipeDef {
                            name: "Staff".into(),
                            makes: "Staff".into(),
                            shapes: None,
                            named_by: None,
                            field: false,
                            slots: vec![
                                Slot {
                                    role: "core".into(),
                                    stocks: vec!["chunk".into()],
                                    needs: vec!["hard".into()],
                                },
                                Slot {
                                    role: "haft".into(),
                                    stocks: vec!["chunk".into()],
                                    needs: vec!["flexible".into()],
                                },
                            ],
                            skills: Vec::new(),
                            difficulty: 0,
                        }],
                    },
                )
                .with_unchecked(
                    "Staff",
                    vec![
                        name("staff"),
                        ComponentDef::Item,
                        ComponentDef::Focus(Focus {
                            school: School::Arcane,
                            range: 0,
                            power: 0,
                            damage: 0,
                        }),
                    ],
                )
                .with_unchecked("Cinder", material(&["hard", "hot"]))
                .with_unchecked("Withy", material(&["flexible"])),
                std::collections::BTreeMap::from([("Test".to_string(), dungeon)]),
            )
            .expect("dungeon loads"),
            table,
        )
        .expect("table loads");
        state
    }

    #[test]
    fn a_staff_found_in_the_embers_is_a_pyromancy_focus() {
        use crate::base::entity::Position;
        let mut state = embers(1, false);
        let staff = found(&mut state, &here(), None, &[], (3, 3)).expect("a staff");
        let school = state.part::<Focus>(staff).expect("a focus").school;
        assert_eq!(school, School::Pyromancy);
        let at = *state.part::<Position>(staff).expect("lies somewhere");
        assert_eq!((at.x, at.y), (3, 3));
    }

    #[test]
    fn a_recipe_nothing_here_fits_rolls_another_entry_or_nothing() {
        let rime = Here {
            phase: "Rime".into(),
            ..here()
        };
        for seed in 0..30 {
            let mut alone = embers(seed, false);
            assert_eq!(found(&mut alone, &rime, None, &[], (3, 3)), None);
            let mut beside = embers(seed, true);
            let shiv = found(&mut beside, &rime, None, &[], (3, 3)).expect("the shiv");
            assert!(beside.part::<Focus>(shiv).is_none());
        }
    }

    #[test]
    fn the_same_seed_finds_the_same() {
        let describe = |seed| {
            let mut state = embers(seed, true);
            (0..8)
                .map(|n| {
                    let at = (2 + n, 2);
                    let found = found(&mut state, &here(), None, &[], at);
                    found.map(|e| {
                        let focus = state.part::<Focus>(e).map(|f| f.school);
                        (state.part::<Name>(e).map(|n| n.0.clone()), focus)
                    })
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(describe(7), describe(7));
    }

    #[test]
    fn a_signature_find_taken_apart_teaches_its_recipe() {
        let blueprints = crate::testkit::blueprints();
        let mut seen = 0;
        for def in crate::base::find::finds(&blueprints)
            .iter()
            .filter(|def| def.recipe.is_some())
        {
            let name = def.recipe.as_deref().unwrap_or_default();
            let recipe = crate::base::craft::recipe_defs(&blueprints)
                .iter()
                .find(|recipe| recipe.name == name)
                .expect("a checked recipe");
            // A working makes a stock, not a named product.
            if recipe.shapes.is_some() {
                continue;
            }
            let product = blueprints.get(&recipe.makes).expect("the product");
            assert!(
                product
                    .components
                    .iter()
                    .any(|part| matches!(part, ComponentDef::Salvage(s) if s.recipe.as_deref() == Some(name))),
                "{name} has no Salvage naming itself"
            );
            seen += 1;
        }
        assert!(seen > 0, "the table has no signature finds");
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
