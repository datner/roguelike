//! Explanations (docs/plans/self-explaining.md): what each skill,
//! proficiency, style and principle does, in their own data because they
//! have no one home (skills in `skills.ron`, blueprints, `Does` in code).
//! Load checks structure only (everything has one, nothing else does, none
//! empty); the rules of voice are `words_keep_their_rules`, a test.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::base::blueprint::{BlueprintError, BlueprintId};
use crate::base::blueprints::{Blueprints, ComponentDef};
use crate::base::entity::Does;
use crate::base::skill::SkillId;
#[cfg(test)]
use crate::base::thought::ThoughtsDef;

/// The longest sentence an explanation may have, in words.
#[cfg(test)]
const MAX_WORDS: usize = 20;
/// The most sentences an explanation may have.
#[cfg(test)]
const MAX_SENTENCES: usize = 2;
/// The longest sentence a thought may have, in words: the bible's "rarely
/// over fifteen".
#[cfg(test)]
const THOUGHT_WORDS: usize = 15;

/// `data/explanations.ron` as written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplanationsDef {
    /// By skill name: every entry of `skills.ron`.
    pub skills: BTreeMap<String, String>,
    /// By blueprint name: every blueprint with `Proficiency` or `Style`.
    pub blueprints: BTreeMap<String, String>,
    /// Every `Does` variant.
    pub principles: BTreeMap<Does, String>,
}

/// The explanations after load, every name resolved.
#[derive(Debug, Clone, Default)]
pub struct Explanations {
    skills: BTreeMap<SkillId, String>,
    blueprints: BTreeMap<BlueprintId, String>,
    principles: BTreeMap<Does, String>,
}

impl Explanations {
    /// What `skill` does; `None` for content with no explanations.
    pub fn skill(&self, skill: SkillId) -> Option<&str> {
        self.skills.get(&skill).map(String::as_str)
    }

    /// What a proficiency or style blueprint does.
    pub fn blueprint(&self, blueprint: BlueprintId) -> Option<&str> {
        self.blueprints.get(&blueprint).map(String::as_str)
    }

    /// What a principle does.
    pub fn principle(&self, does: Does) -> Option<&str> {
        self.principles.get(&does).map(String::as_str)
    }
}

/// `explanations.ron`.
impl crate::content::Table for ExplanationsDef {
    const NAME: &'static str = "explanations";

    fn needs() -> Vec<std::any::TypeId> {
        vec![std::any::TypeId::of::<crate::damage_type::DamageTypeTable>()]
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        crate::content::required(src, "explanations.ron")
    }
}

/// What each skill, proficiency, style and principle does
/// (`data/explanations.ron`); none for content without the file.
pub fn explanations(blueprints: &Blueprints) -> &Explanations {
    static NONE: Explanations = Explanations {
        skills: BTreeMap::new(),
        blueprints: BTreeMap::new(),
        principles: BTreeMap::new(),
    };
    blueprints.table::<Explanations>().unwrap_or(&NONE)
}

/// The explanation of the style or proficiency whose things are called
/// `noun` (entities keep no link to their blueprint, only their `Name`).
pub(crate) fn explanation_of<'a>(blueprints: &'a Blueprints, noun: &str) -> Option<&'a str> {
    blueprints
        .all()
        .filter(|(_, blueprint)| blueprint.noun() == Some(noun))
        .find_map(|(id, _)| explanations(blueprints).blueprint(id))
}

/// The assembly's load step for explanations, after the skills and
/// blueprints.
pub(crate) fn check(
    blueprints: &mut Blueprints,
    content: &crate::content::Content,
) -> Result<(), BlueprintError> {
    let def = content.require::<ExplanationsDef>()?.clone();
    *blueprints = with_explanations(std::mem::take(blueprints), def)?;
    Ok(())
}

/// `blueprints` with `def` as their explanations: every skill, proficiency,
/// style and principle needs one.
pub fn with_explanations(
    mut blueprints: Blueprints,
    def: ExplanationsDef,
) -> Result<Blueprints, BlueprintError> {
    let resolved = resolve(def, &blueprints)?;
    blueprints.insert_table(resolved);
    Ok(blueprints)
}

/// Resolves `def` against `blueprints`: every skill, every blueprint with
/// `Proficiency` or `Style` and every `Does` has a non-empty text, and no
/// text belongs to anything else.
pub(crate) fn resolve(
    def: ExplanationsDef,
    blueprints: &Blueprints,
) -> Result<Explanations, BlueprintError> {
    let bad = |why: String| BlueprintError::BadExplanations(why);
    let book = blueprints.skills();
    let mut out = Explanations::default();
    let text = |entry: &str, written: Option<&String>| -> Result<String, BlueprintError> {
        match written {
            None => Err(bad(format!("{entry} has no explanation"))),
            Some(t) if t.trim().is_empty() => Err(bad(format!("{entry} has an empty explanation"))),
            Some(t) => Ok(t.clone()),
        }
    };

    for name in book.names() {
        let entry = format!("skill {name:?}");
        let id = book
            .id(name)
            .ok_or_else(|| bad(format!("{entry} is gone")))?;
        out.skills.insert(id, text(&entry, def.skills.get(name))?);
    }
    for name in def.skills.keys() {
        if book.id(name).is_none() {
            return Err(bad(format!("skill {name:?} is no skill")));
        }
    }

    for (id, blueprint) in blueprints.all() {
        if blueprint.style.is_none() && !blueprint.components.contains(&ComponentDef::Proficiency) {
            continue;
        }
        let entry = format!("blueprint {:?}", blueprint.name);
        out.blueprints
            .insert(id, text(&entry, def.blueprints.get(&blueprint.name))?);
    }
    for name in def.blueprints.keys() {
        let known = blueprints
            .id(name)
            .is_some_and(|id| out.blueprints.contains_key(&id));
        if !known {
            return Err(bad(format!(
                "blueprint {name:?} is neither a proficiency nor a style"
            )));
        }
    }

    for does in Does::ALL {
        let entry = format!("principle {does:?}");
        out.principles
            .insert(does, text(&entry, def.principles.get(&does))?);
    }
    for does in def.principles.keys() {
        if !Does::ALL.contains(does) {
            return Err(bad(format!("principle {does:?} is no principle")));
        }
    }
    Ok(out)
}

/// The entries of `def` whose text breaks the rules of voice, each as
/// `entry: why`: no digit, no brace, no `!` or `?`, at most two sentences,
/// each at most twenty words.
#[cfg(test)]
pub(crate) fn explanation_faults(def: &ExplanationsDef) -> Vec<String> {
    let texts = def
        .skills
        .iter()
        .map(|(k, t)| (format!("skill {k:?}"), t))
        .chain(
            def.blueprints
                .iter()
                .map(|(k, t)| (format!("blueprint {k:?}"), t)),
        )
        .chain(
            def.principles
                .iter()
                .map(|(k, t)| (format!("principle {k:?}"), t)),
        );
    texts
        .filter_map(|(entry, text)| {
            voice(text, MAX_WORDS, Some(MAX_SENTENCES)).map(|why| format!("{entry}: {why}"))
        })
        .collect()
}

/// The thoughts whose text breaks the rules of voice, each as `entry: why`:
/// no digit, `!` or `?`, no sentence over fifteen words, none naming its own
/// skill (a discovery's requirement; a style's skill for its invention).
#[cfg(test)]
pub(crate) fn thought_faults(def: &ThoughtsDef, blueprints: &Blueprints) -> Vec<String> {
    let book = blueprints.skills();
    let mut faults = Vec::new();
    let mut judge = |entry: String, text: &str, skill: &str| {
        let why = if names(text, skill) {
            Some(format!("names its skill: {text:?}"))
        } else {
            voice(text, THOUGHT_WORDS, None)
        };
        faults.extend(why.map(|why| format!("{entry}: {why}")));
    };
    for (discovery, written) in &def.discoveries {
        for (skill, text) in written {
            judge(format!("discovery {discovery:?}, {skill:?}"), text, skill);
        }
    }
    for (technique, text) in &def.inventions {
        let skill = blueprints.all().find_map(|(_, b)| {
            let style = b.style.as_ref()?;
            let invents = style
                .invents
                .iter()
                .any(|&(_, t)| blueprints.by_id(t).is_some_and(|i| &i.name == technique));
            invents.then(|| book.get(style.skill).map_or("", |s| s.name.as_str()))
        });
        judge(
            format!("invention {technique:?}"),
            text,
            skill.unwrap_or_default(),
        );
    }
    faults
}

/// Why `text` reads wrong, if it does. Braces are only barred when
/// `max_sentences` is set (explanations), as they always were for thoughts.
#[cfg(test)]
fn voice(text: &str, max_words: usize, max_sentences: Option<usize>) -> Option<String> {
    if text.chars().any(|c| c.is_ascii_digit()) {
        return Some(format!("holds a number: {text:?}"));
    }
    if max_sentences.is_some() && text.contains(['{', '}']) {
        return Some(format!("holds a brace: {text:?}"));
    }
    if text.contains(['!', '?']) {
        return Some(format!("exclaims or asks: {text:?}"));
    }
    let sentences: Vec<&str> = text.split('.').filter(|s| !s.trim().is_empty()).collect();
    if max_sentences.is_some_and(|max| sentences.len() > max) {
        return Some(format!("has more than two sentences: {text:?}"));
    }
    if sentences
        .iter()
        .any(|s| s.split_whitespace().count() > max_words)
    {
        return Some(format!("has a sentence over {max_words} words: {text:?}"));
    }
    None
}

/// Whether `text` holds `word` as a whole word (or phrase), in any case.
#[cfg(test)]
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

    /// The shipped file with `change` applied, loaded over the data's
    /// blueprints: the error text, if any.
    fn load(change: impl FnOnce(&mut ExplanationsDef)) -> Result<(), String> {
        let data = crate::testkit::data();
        let mut def = crate::content::table::<ExplanationsDef>(&data).unwrap();
        change(&mut def);
        crate::base::explain::with_explanations(crate::testkit::load(&data).unwrap(), def)
            .map(|_| ())
            .map_err(|err| err.to_string())
    }

    #[test]
    fn the_shipped_file_loads() {
        assert_eq!(load(|_| {}), Ok(()));
    }

    #[test]
    fn a_missing_entry_fails_naming_it() {
        let err = load(|d| {
            d.skills.remove("Melee");
        })
        .unwrap_err();
        assert_eq!(err, r#"explanations: skill "Melee" has no explanation"#);
        let err = load(|d| {
            d.blueprints.remove("Fencing");
        })
        .unwrap_err();
        assert_eq!(
            err,
            r#"explanations: blueprint "Fencing" has no explanation"#
        );
        let err = load(|d| {
            d.principles.remove(&Does::Riposte);
        })
        .unwrap_err();
        assert_eq!(err, "explanations: principle Riposte has no explanation");
    }

    #[test]
    fn a_stray_key_fails_naming_it() {
        let err = load(|d| {
            d.skills.insert("Nothing".into(), "Fine.".into());
        })
        .unwrap_err();
        assert_eq!(err, r#"explanations: skill "Nothing" is no skill"#);
        let err = load(|d| {
            d.blueprints.insert("Rat".into(), "Fine.".into());
        })
        .unwrap_err();
        assert!(err.contains(r#"blueprint "Rat" is neither"#), "{err}");
    }

    #[test]
    fn an_empty_text_fails_naming_it() {
        let err = load(|d| {
            d.skills.insert("Melee".into(), "  ".into());
        })
        .unwrap_err();
        assert_eq!(
            err,
            r#"explanations: skill "Melee" has an empty explanation"#
        );
    }

    #[test]
    fn every_principle_is_listed() {
        // Adding a `Does` variant stops this compiling until it is in `ALL`.
        for does in Does::ALL {
            match does {
                Does::Riposte
                | Does::SteadyClose
                | Does::Gather
                | Does::Pins
                | Does::Opens
                | Does::ShootsFree
                | Does::PointBlank
                | Does::Holds
                | Does::ShieldBlow
                | Does::StandsFast => {}
            }
        }
        assert_eq!(Does::ALL.len(), 10);
    }

    #[test]
    fn words_keep_their_rules() {
        let data = crate::testkit::data();
        let blueprints = crate::testkit::load(&data).unwrap();
        let mut faults =
            explanation_faults(&crate::content::table::<ExplanationsDef>(&data).unwrap());
        faults.extend(thought_faults(
            &crate::content::table::<crate::thought::ThoughtsDef>(&data).unwrap(),
            &blueprints,
        ));
        assert!(faults.is_empty(), "{}", faults.join("\n"));
        // An empty list of faults over empty data would prove nothing.
        let def = crate::content::table::<ExplanationsDef>(&data).unwrap();
        assert!(!def.skills.is_empty() && !def.blueprints.is_empty() && !def.principles.is_empty());
        assert!(
            !crate::content::table::<crate::thought::ThoughtsDef>(&data)
                .unwrap()
                .discoveries
                .is_empty()
        );
    }

    #[test]
    fn every_style_and_proficiency_resolves_by_its_noun() {
        let blueprints = crate::testkit::blueprints();
        let mut seen = 0;
        for (_, blueprint) in blueprints.all() {
            let held = blueprint.style.is_some()
                || blueprint.components.contains(&ComponentDef::Proficiency);
            if !held {
                continue;
            }
            seen += 1;
            let noun = blueprint.noun().unwrap_or_default();
            assert!(
                crate::base::explain::explanation_of(&blueprints, noun).is_some(),
                "{} ({noun:?}) has no explanation by its noun",
                blueprint.name
            );
        }
        assert!(seen > 0);
    }

    #[test]
    fn a_thought_naming_its_own_skill_is_a_fault() {
        let blueprints = crate::testkit::blueprints();
        let mut def = ThoughtsDef::default();
        let mut written = BTreeMap::new();
        written.insert("Dodge".to_string(), "My dodge is sharper now.".to_string());
        written.insert("Poise".to_string(), "My feet are steady.".to_string());
        def.discoveries.insert("Footwork".into(), written);
        let faults = thought_faults(&def, &blueprints);
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(faults[0].contains("Dodge") && faults[0].contains("names its skill"));
    }

    #[test]
    fn each_rule_of_voice_catches_its_breach() {
        let breach = |text: &str| voice(text, MAX_WORDS, Some(MAX_SENTENCES));
        assert_eq!(breach("It raises the skill. It does more."), None);
        assert!(breach("Twice, maybe 3 times.").unwrap().contains("number"));
        assert!(breach("A {with} thing.").unwrap().contains("brace"));
        assert!(breach("Why not?").unwrap().contains("exclaims"));
        assert!(breach("Go!").unwrap().contains("exclaims"));
        assert!(
            breach("One. Two. Three.")
                .unwrap()
                .contains("more than two")
        );
        let long = "one two three four five six seven eight nine ten eleven twelve thirteen \
                    fourteen fifteen sixteen seventeen eighteen nineteen twenty twentyone.";
        assert!(breach(long).unwrap().contains("over 20 words"));
        let twenty = long.replace(" twentyone", "");
        assert_eq!(breach(&twenty), None);
    }

    #[test]
    fn each_rule_of_thought_catches_its_breach() {
        let fifteen = "one two three four five six seven eight nine ten eleven twelve thirteen \
                       fourteen fifteen.";
        assert_eq!(voice(fifteen, THOUGHT_WORDS, None), None);
        let sixteen = fifteen.replace("fifteen.", "fifteen sixteen.");
        assert!(
            voice(&sixteen, THOUGHT_WORDS, None)
                .unwrap()
                .contains("over 15")
        );
        assert!(names("I never DODGE.", "Dodge"));
    }

    #[test]
    fn a_skill_is_named_only_as_a_whole_word() {
        assert!(names("Your Bow is fine.", "bow"));
        assert!(names("No empty offhand here.", "Empty offhand"));
        assert!(!names("He bows low.", "Bow"));
        assert!(!names("An elbow.", "Bow"));
    }
}
