//! The list of every content table and the order the auxiliary tables are
//! checked in: the assembly names every system, so the core loads its own
//! tables and leaves the rest here (ADR 0042, superseding note;
//! docs/plans/core-free.md, Decisions).

use std::collections::BTreeMap;
use std::path::Path;

use crate::base::blueprint::BlueprintError;
use crate::base::blueprints::Blueprints;
use crate::base::content::{Content, Dir, Loader};
use crate::base::{craft, discovery, explain, spark, thought, vault};
use crate::damage_type::DamageTypeTable;

/// Loads the game's content from `data`: the core's tables, then every
/// auxiliary check (`from_content`). Free, not an inherent `load`: an
/// inherent impl of a core type outside the core would be an orphan once
/// the core is its own crate.
pub fn load(data: &Path) -> Result<Blueprints, BlueprintError> {
    from_content(&loader().load(&Dir::new(data))?)
}

/// Every table the game has, in the order content was once read, all
/// wanted.
pub fn loader() -> Loader {
    use crate::base::blueprints::RawEntities;
    use crate::base::camp::{CampFile, Settlement};
    use crate::base::craft::Crafting;
    use crate::base::discovery::DiscoveryDefs;
    use crate::base::dungeon::Dungeon;
    use crate::base::explain::ExplanationsDef;
    use crate::base::find::FindDef;
    use crate::base::hint::Hints;
    use crate::base::legacy::Legacy;
    use crate::base::means_table::MeansTable;
    use crate::base::origin::OriginDef;
    use crate::base::phase::Phase;
    use crate::base::rarity::Rarities;
    use crate::base::reasons::Reasons;
    use crate::base::skill_book::SkillBook;
    use crate::base::telling::Words;
    use crate::base::thought::ThoughtsDef;
    use crate::base::tiles::Tiles;
    let mut loader = Loader::new();
    loader
        .register::<DamageTypeTable>()
        .register::<SkillBook>()
        .register::<Words>()
        .register::<RawEntities>()
        .register::<DiscoveryDefs>()
        .register::<spark::SparkTable>()
        .register::<ThoughtsDef>()
        .register::<ExplanationsDef>()
        .register::<Tiles>()
        .register::<Vec<OriginDef>>()
        .register::<Vec<Phase>>()
        .register::<BTreeMap<String, Dungeon>>()
        .register::<Rarities>()
        .register::<BTreeMap<String, vault::Vault>>()
        .register::<Legacy>()
        .register::<Reasons>()
        .register::<Hints>()
        .register::<MeansTable>()
        .register::<Crafting>()
        .register::<Vec<FindDef>>()
        .register::<CampFile>()
        .register::<Settlement>();
    loader
        .want::<DamageTypeTable>()
        .want::<SkillBook>()
        .want::<Words>()
        .want::<RawEntities>()
        .want::<DiscoveryDefs>()
        .want::<spark::SparkTable>()
        .want::<ThoughtsDef>()
        .want::<ExplanationsDef>()
        .want::<Tiles>()
        .want::<Vec<OriginDef>>()
        .want::<Vec<Phase>>()
        .want::<BTreeMap<String, Dungeon>>()
        .want::<Rarities>()
        .want::<BTreeMap<String, vault::Vault>>()
        .want::<Legacy>()
        .want::<Reasons>()
        .want::<Hints>()
        .want::<MeansTable>()
        .want::<Crafting>()
        .want::<Vec<FindDef>>()
        .want::<CampFile>()
        .want::<Settlement>();
    loader
}

/// One auxiliary module's load step: checks its table against what is
/// loaded so far and puts it into `Blueprints`' tables.
type Check = fn(&mut Blueprints, &Content) -> Result<(), BlueprintError>;

/// The auxiliary checks, in the order they run after the core resolves.
/// Each reads only what comes before it: thoughts need the discoveries,
/// crafting the discoveries' and sparks' recipe grants, the finds the
/// recipes.
const CHECKS: [Check; 6] = [
    discovery::check,
    spark::check,
    thought::check,
    explain::check,
    craft::check,
    finds,
];

/// The find table, checked against the recipes (`find::check`).
fn finds(blueprints: &mut Blueprints, content: &Content) -> Result<(), BlueprintError> {
    let finds = content
        .require::<Vec<crate::base::find::FindDef>>()?
        .clone();
    *blueprints = std::mem::take(blueprints).with_finds(finds)?;
    Ok(())
}

/// Builds from a full `Content` (`loader()`): the core resolves, then each
/// auxiliary check runs in `CHECKS`' order, under the damage-type table
/// content names.
pub fn from_content(content: &Content) -> Result<Blueprints, BlueprintError> {
    let mut blueprints = Blueprints::from_content(content)?;
    let damage = content.require::<DamageTypeTable>()?;
    crate::damage_type::scoped(damage, || {
        CHECKS
            .iter()
            .try_for_each(|check| check(&mut blueprints, content))
    })?;
    Ok(blueprints)
}
