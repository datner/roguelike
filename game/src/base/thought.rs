//! Thoughts (docs/plans/growth-felt.md): the character's own words for what
//! a half-formed idea still lacks, one per skill requirement of a discovery
//! and one per style invention. Listed in `data/thoughts.ron`, their own data
//! because how a thing reads is its own concern (`game/CLAUDE.md`, One
//! concern per part). A thought points at its requirement and never names it,
//! load checks that each exists, `explain::words_keep_their_rules` the words.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::base::blueprint::{BlueprintError, BlueprintId};
use crate::base::blueprints::Blueprints;
use crate::base::skill::SkillId;

/// `data/thoughts.ron` as written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThoughtsDef {
    /// By discovery name, then by the name of the skill it requires.
    pub discoveries: BTreeMap<String, BTreeMap<String, String>>,
    /// By the blueprint name of the technique a style invents.
    pub inventions: BTreeMap<String, String>,
}

/// The thoughts after load, every name resolved.
#[derive(Debug, Clone, Default)]
pub(crate) struct Thoughts {
    discoveries: BTreeMap<String, BTreeMap<SkillId, String>>,
    inventions: BTreeMap<BlueprintId, String>,
}

impl Thoughts {
    /// The thought for `discovery`'s requirement of `skill`.
    pub(crate) fn of_requirement(&self, discovery: &str, skill: SkillId) -> Option<&str> {
        self.discoveries
            .get(discovery)?
            .get(&skill)
            .map(String::as_str)
    }

    /// The thought for a style's invention of `technique`.
    pub(crate) fn of_invention(&self, technique: BlueprintId) -> Option<&str> {
        self.inventions.get(&technique).map(String::as_str)
    }
}

/// `thoughts.ron`.
impl crate::content::Table for ThoughtsDef {
    const NAME: &'static str = "thoughts";

    fn needs() -> Vec<std::any::TypeId> {
        vec![std::any::TypeId::of::<crate::damage_type::DamageTypeTable>()]
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        crate::content::required(src, "thoughts.ron")
    }
}

/// What an idea still lacks, in the character's words
/// (`data/thoughts.ron`); none for content without them.
pub(crate) fn thoughts(blueprints: &Blueprints) -> &Thoughts {
    static NONE: Thoughts = Thoughts {
        discoveries: BTreeMap::new(),
        inventions: BTreeMap::new(),
    };
    blueprints.table::<Thoughts>().unwrap_or(&NONE)
}

/// The assembly's load step for thoughts, after the discoveries.
pub(crate) fn check(
    blueprints: &mut Blueprints,
    content: &crate::content::Content,
) -> Result<(), BlueprintError> {
    let def = content.require::<ThoughtsDef>()?.clone();
    *blueprints = with_thoughts(std::mem::take(blueprints), def)?;
    Ok(())
}

/// `blueprints` with `def` as their thoughts, set after the discoveries:
/// every skill requirement of each, and every style invention, needs a
/// thought.
pub fn with_thoughts(
    mut blueprints: Blueprints,
    def: ThoughtsDef,
) -> Result<Blueprints, BlueprintError> {
    let resolved = resolve(def, &blueprints)?;
    blueprints.insert_table(resolved);
    Ok(blueprints)
}

/// Resolves `def` against `blueprints`, whose discoveries are already set:
/// every skill requirement of every discovery and every style invention has
/// a thought, and every thought belongs to one. How a thought reads is
/// `explain::thought_faults`'s, a test.
pub(crate) fn resolve(
    def: ThoughtsDef,
    blueprints: &Blueprints,
) -> Result<Thoughts, BlueprintError> {
    let bad = |why: String| BlueprintError::BadThoughts(why);
    let book = blueprints.skills();
    let skill_name = |id: SkillId| book.get(id).map_or("", |s| s.name.as_str());
    let mut thoughts = Thoughts::default();

    for discovery in crate::base::discovery::discoveries(blueprints) {
        let written = def.discoveries.get(&discovery.name);
        for &(skill, _) in &discovery.requires {
            let name = skill_name(skill);
            let entry = format!("discovery {:?}, {name:?}", discovery.name);
            let thought = written
                .and_then(|w| w.get(name))
                .ok_or_else(|| bad(format!("{entry} has no thought")))?;
            thoughts
                .discoveries
                .entry(discovery.name.clone())
                .or_default()
                .insert(skill, thought.clone());
        }
    }
    for (discovery, written) in &def.discoveries {
        let requires = crate::base::discovery::discoveries(blueprints)
            .iter()
            .find(|d| &d.name == discovery)
            .map(|d| &d.requires);
        for skill in written.keys() {
            let required = requires
                .is_some_and(|reqs| reqs.iter().any(|&(id, _)| skill_name(id) == skill.as_str()));
            if !required {
                return Err(bad(format!(
                    "discovery {discovery:?}, {skill:?} is no skill requirement of a discovery"
                )));
            }
        }
    }

    for (_, blueprint) in blueprints.all() {
        let Some(style) = &blueprint.style else {
            continue;
        };
        for &(_, technique) in &style.invents {
            let Some(invented) = blueprints.by_id(technique) else {
                continue;
            };
            let entry = format!("invention {:?}", invented.name);
            let thought = def
                .inventions
                .get(&invented.name)
                .ok_or_else(|| bad(format!("{entry} has no thought")))?;
            thoughts.inventions.insert(technique, thought.clone());
        }
    }
    for technique in def.inventions.keys() {
        let invented = blueprints
            .id(technique)
            .is_some_and(|id| thoughts.inventions.contains_key(&id));
        if !invented {
            return Err(bad(format!(
                "invention {technique:?} is no style's invention"
            )));
        }
    }
    Ok(thoughts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::{DiscoveryDef, Grant, Requirement};

    /// Loading this test's own discovery ("Odd": Dodge then Poise) with
    /// `odd` as its thoughts, the data's inventions kept: the error, if any.
    fn load(odd: &[(&str, &str)]) -> Result<(), String> {
        let data = crate::testkit::data();
        let mut def = crate::testkit::table::<ThoughtsDef>(&data).unwrap();
        def.discoveries = BTreeMap::from([(
            "Odd".to_string(),
            odd.iter()
                .map(|&(skill, thought)| (skill.to_string(), thought.to_string()))
                .collect(),
        )]);
        crate::base::discovery::with_discoveries(
            crate::testkit::load(&data).unwrap(),
            vec![DiscoveryDef {
                name: "Odd".into(),
                requires: vec![
                    Requirement::Skill("Dodge".into(), 1),
                    Requirement::Skill("Poise".into(), 1),
                ],
                grants: Grant::Proficiency("Footwork".into()),
            }],
        )
        .and_then(|blueprints| crate::base::thought::with_thoughts(blueprints, def))
        .map(|_| ())
        .map_err(|err| err.to_string())
    }

    #[test]
    fn a_thought_must_be_there_point_without_naming_and_stay_short() {
        let fine = "Not there yet.";
        assert_eq!(load(&[("Dodge", fine), ("Poise", fine)]), Ok(()));
        assert_eq!(
            load(&[("Dodge", fine)]).unwrap_err(),
            r#"thoughts: discovery "Odd", "Poise" has no thought"#
        );
        assert!(
            load(&[("Dodge", fine), ("Poise", fine), ("Melee", fine)])
                .unwrap_err()
                .contains(r#""Melee" is no skill requirement"#)
        );
    }

    #[test]
    fn every_style_invention_needs_a_thought() {
        let data = crate::testkit::data();
        let mut def = crate::testkit::table::<ThoughtsDef>(&data).unwrap();
        let (technique, _) = def.inventions.pop_first().unwrap();
        let error = crate::base::thought::with_thoughts(crate::testkit::load(&data).unwrap(), def)
            .map(|_| ())
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            format!("thoughts: invention {technique:?} has no thought")
        );
    }
}
