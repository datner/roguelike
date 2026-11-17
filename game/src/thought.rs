//! Thoughts (docs/plans/growth-felt.md): the character's own words for what
//! a half-formed idea still lacks, one per skill requirement of a discovery
//! and one per style invention. Listed in `data/thoughts.ron`, their own data
//! because how a thing reads is its own concern (`game/CLAUDE.md`, One
//! concern per part). A thought points at its requirement and never names it,
//! so the checks here keep the words honest at load.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::blueprint::{BlueprintError, BlueprintId, Blueprints, ron_options};
use crate::skill::SkillId;

/// The longest sentence a thought may have, in words: the bible's "rarely
/// over fifteen".
const MAX_WORDS: usize = 15;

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

/// Reads `data/thoughts.ron`.
pub(crate) fn read(data: &Path) -> Result<ThoughtsDef, BlueprintError> {
    let path = data.join("thoughts.ron");
    let text =
        std::fs::read_to_string(&path).map_err(|err| BlueprintError::Io(path.clone(), err))?;
    ron_options()
        .from_str(&text)
        .map_err(|err| BlueprintError::Parse(path, Box::new(err)))
}

/// Resolves `def` against `blueprints`, whose discoveries are already set:
/// every skill requirement of every discovery and every style invention has
/// a thought, every thought belongs to one, and each passes `check`.
pub(crate) fn resolve(
    def: ThoughtsDef,
    blueprints: &Blueprints,
) -> Result<Thoughts, BlueprintError> {
    let bad = |why: String| BlueprintError::BadThoughts(why);
    let book = blueprints.skills();
    let skill_name = |id: SkillId| book.get(id).map_or("", |s| s.name.as_str());
    let mut thoughts = Thoughts::default();

    for discovery in blueprints.discoveries() {
        let written = def.discoveries.get(&discovery.name);
        for &(skill, _) in &discovery.requires {
            let name = skill_name(skill);
            let entry = format!("discovery {:?}, {name:?}", discovery.name);
            let thought = written
                .and_then(|w| w.get(name))
                .ok_or_else(|| bad(format!("{entry} has no thought")))?;
            check(thought, name).map_err(|why| bad(format!("{entry}: {why}")))?;
            thoughts
                .discoveries
                .entry(discovery.name.clone())
                .or_default()
                .insert(skill, thought.clone());
        }
    }
    for (discovery, written) in &def.discoveries {
        let requires = blueprints
            .discoveries()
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
            check(thought, skill_name(style.skill))
                .map_err(|why| bad(format!("{entry}: {why}")))?;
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

/// Why `thought`, pointing at `skill`, reads wrong, if it does: it names the
/// skill (a whole word, any case), holds a digit, an exclamation or a
/// question, or has a sentence over `MAX_WORDS` words.
fn check(thought: &str, skill: &str) -> Result<(), String> {
    if names(thought, skill) {
        return Err(format!("names its skill: {thought:?}"));
    }
    if thought.chars().any(|c| c.is_ascii_digit()) {
        return Err(format!("holds a number: {thought:?}"));
    }
    if thought.contains(['!', '?']) {
        return Err(format!("exclaims or asks: {thought:?}"));
    }
    if thought
        .split('.')
        .any(|sentence| sentence.split_whitespace().count() > MAX_WORDS)
    {
        return Err(format!(
            "has a sentence over {MAX_WORDS} words: {thought:?}"
        ));
    }
    Ok(())
}

/// Whether `text` holds `word` as a whole word (or phrase), in any case.
fn names(text: &str, word: &str) -> bool {
    let (text, word) = (text.to_lowercase(), word.to_lowercase());
    if word.is_empty() {
        return false;
    }
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    text.match_indices(&word).any(|(at, _)| {
        edge(text[..at].chars().next_back()) && edge(text[at + word.len()..].chars().next())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::{DiscoveryDef, Grant, Requirement};

    /// Loading this test's own discovery ("Odd": Dodge then Poise) with
    /// `odd` as its thoughts, the data's inventions kept: the error, if any.
    fn load(odd: &[(&str, &str)]) -> Result<(), String> {
        let data = crate::testkit::data();
        let mut def = read(&data).unwrap();
        def.discoveries = BTreeMap::from([(
            "Odd".to_string(),
            odd.iter()
                .map(|&(skill, thought)| (skill.to_string(), thought.to_string()))
                .collect(),
        )]);
        Blueprints::load(&data)
            .unwrap()
            .with_discoveries(vec![DiscoveryDef {
                name: "Odd".into(),
                requires: vec![
                    Requirement::Skill("Dodge".into(), 1),
                    Requirement::Skill("Poise".into(), 1),
                ],
                grants: Grant::Proficiency("Footwork".into()),
            }])
            .and_then(|blueprints| blueprints.with_thoughts(def))
            .map(|_| ())
            .map_err(|err| err.to_string())
    }

    #[test]
    fn a_thought_must_be_there_point_without_naming_and_stay_short() {
        let fine = "Not there yet.";
        assert_eq!(load(&[("Dodge", fine), ("Poise", fine)]), Ok(()));
        let refused = |dodge: &str| load(&[("Dodge", dodge), ("Poise", fine)]).unwrap_err();
        assert_eq!(
            load(&[("Dodge", fine)]).unwrap_err(),
            r#"thoughts: discovery "Odd", "Poise" has no thought"#
        );
        assert_eq!(
            refused("I never DODGE."),
            r#"thoughts: discovery "Odd", "Dodge": names its skill: "I never DODGE.""#
        );
        assert!(
            refused("Twice, maybe 3 times.")
                .starts_with(r#"thoughts: discovery "Odd", "Dodge": holds a number"#)
        );
        assert!(refused("Why not?").contains("exclaims or asks"));
        let long = "one two three four five six seven eight nine ten eleven twelve thirteen \
                    fourteen fifteen sixteen.";
        assert!(refused(long).starts_with(r#"thoughts: discovery "Odd", "Dodge": has a sentence"#));
        assert!(
            load(&[("Dodge", fine), ("Poise", fine), ("Melee", fine)])
                .unwrap_err()
                .contains(r#""Melee" is no skill requirement"#)
        );
    }

    #[test]
    fn every_style_invention_needs_a_thought() {
        let data = crate::testkit::data();
        let mut def = read(&data).unwrap();
        let (technique, _) = def.inventions.pop_first().unwrap();
        let error = Blueprints::load(&data)
            .unwrap()
            .with_thoughts(def)
            .map(|_| ())
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            format!("thoughts: invention {technique:?} has no thought")
        );
    }

    #[test]
    fn a_skill_is_named_only_as_a_whole_word() {
        assert!(names("Your Bow is fine.", "bow"));
        assert!(names("No empty offhand here.", "Empty offhand"));
        assert!(!names("He bows low.", "Bow"));
        assert!(!names("An elbow.", "Bow"));
    }
}
