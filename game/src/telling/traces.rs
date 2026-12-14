//! A floor's traces (docs/plans/telling.md, A floor's arrival is observed): what a visitor
//! notices of each family living on a floor, worded per family in `data/telling/traces/` and
//! told on arrival by the visitor under an `Arrival` angle. `traces/_.ron` words any family
//! that has no file of its own, naming nothing.
//!
//! A floor holds several facts of one key (a `Dwellers` a family), so this lays out facts by
//! their place among the facts, not by key as the account's planner does: each of an angle's
//! wants claims one fact, a family not yet told first, and the rest fill in by score with one
//! fact a family.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::path::Path;

use rand_pcg::Pcg64;
use serde::Deserialize;

use super::facts::{Band, Fact, Facts, GROUND, Key};
use super::tell::{
    FACTS, LIGHT, Line, SENTENCE_WORDS, SHUNNED, Speaker, TOLD, Telling, Told, WANTED, capitalise,
    choose, connective, shuffle, tidy, tries, words_in,
};
use super::words::{AT_LEAST, Angle, Form, Occasion, Place, Role, Tone, Want, Words, read};
use crate::blueprint::{BlueprintError, Blueprints};
use crate::rng::stream;

/// An arrival's telling has at most this many sentences: it follows the place's words.
pub const SENTENCES: usize = 2;
/// The file that words every family without one of its own.
const GENERAL: &str = "_";

/// The wording of one of a family's facts in one role, for some counts of it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Trace {
    /// How a struck line is struck: `scripts/tell.sh` prints it beside the line.
    pub id: String,
    pub fact: Key,
    pub role: Role,
    pub form: Form,
    pub tone: Tone,
    pub text: String,
    /// The counts it words; none, any.
    #[serde(default)]
    pub bands: Vec<Band>,
    /// It names its family, so it is skipped while the family is `Unknown`.
    #[serde(default)]
    pub names: bool,
    /// The ground a `Ground` trace words (`facts::GROUND`); empty for any other.
    #[serde(default)]
    pub what: String,
}

impl Trace {
    fn fits(&self, fact: &Fact) -> bool {
        self.bands.is_empty() || fact.band().is_some_and(|band| self.bands.contains(&band))
    }
}

/// Every family's traces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Traces {
    /// `_.ron`: any family without a file.
    pub general: Vec<Trace>,
    /// By blueprint name, in name order.
    pub families: Vec<(String, Vec<Trace>)>,
}

impl Traces {
    /// Reads `dir` (`data/telling/traces/`); no directory, no traces.
    pub(crate) fn load(dir: &Path) -> Result<Self, BlueprintError> {
        let mut traces = Self::default();
        if !dir.is_dir() {
            return Ok(traces);
        }
        let io = |err| BlueprintError::Io(dir.to_path_buf(), err);
        let mut paths = Vec::new();
        for entry in std::fs::read_dir(dir).map_err(io)? {
            let path = entry.map_err(io)?.path();
            if path.extension().is_some_and(|ext| ext == "ron") {
                paths.push(path);
            }
        }
        paths.sort();
        for path in paths {
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            let list = read(&path)?;
            if stem == GENERAL {
                traces.general = list;
            } else {
                traces.families.push((stem.to_string(), list));
            }
        }
        Ok(traces)
    }

    /// A family's own traces, if it has a file.
    #[must_use]
    pub fn of(&self, family: &str) -> Option<&[Trace]> {
        self.families
            .iter()
            .find(|(name, _)| name == family)
            .map(|(_, list)| list.as_slice())
    }

    /// The family a blueprint belongs to: itself or its nearest ancestor with a traces file;
    /// with none, itself.
    #[must_use]
    pub fn family<'a>(&self, blueprints: &'a Blueprints, name: &'a str) -> &'a str {
        let mut at = name;
        // Inheritance has no cycles (checked at load); the bound only keeps this total.
        for _ in 0..64 {
            if self.of(at).is_some() {
                return at;
            }
            match blueprints.parent(at) {
                Some(parent) => at = parent,
                None => break,
            }
        }
        name
    }

    fn files(&self) -> impl Iterator<Item = (&str, &[Trace])> {
        std::iter::once((GENERAL, self.general.as_slice())).chain(
            self.families
                .iter()
                .map(|(name, list)| (name.as_str(), list.as_slice())),
        )
    }

    /// Every (fact, role) an arrival angle asks for has `AT_LEAST` traces in `_.ron` and in
    /// each family's file, one of them for any count.
    pub(super) fn check_angle(&self, angle: &Angle) -> Result<(), String> {
        for (key, role) in Words::asks(angle) {
            for (file, list) in self.files() {
                let of = || list.iter().filter(|t| t.fact == key && t.role == role);
                let count = of().count();
                if count < AT_LEAST || !of().any(|t| t.bands.is_empty()) {
                    return Err(format!(
                        "angle {:?} asks for {key:?} as {role:?}: traces/{file}.ron has \
                         {count}, {AT_LEAST} wanted, one of them for any count",
                        angle.name
                    ));
                }
            }
        }
        Ok(())
    }

    /// What can be checked without the blueprints: ids unique among all of telling's, no
    /// exclamation mark, no digit, no slot, only a floor's facts, an aside never a sentence,
    /// and nothing in `_.ron` that names a family.
    pub(super) fn check<'a>(&'a self, ids: &mut BTreeSet<&'a str>) -> Result<(), String> {
        for (file, list) in self.files() {
            for trace in list {
                let id = &trace.id;
                let why = if !ids.insert(id.as_str()) {
                    Some("is there twice")
                } else if trace.text.contains('!') {
                    Some("has an exclamation mark")
                } else if trace.text.chars().any(|c| c.is_ascii_digit()) {
                    Some("has a digit: a count is told in words")
                } else if trace.text.contains(['{', '}']) {
                    Some("has a slot: a trace is fixed words")
                } else if !Key::ARRIVAL.contains(&trace.fact) || trace.fact == Key::Unknown {
                    Some("words no fact a floor shows")
                } else if trace.role == Role::Aside && trace.form == Form::Sentence {
                    Some("is an aside, so a clause or a phrase")
                } else if file == GENERAL && trace.names {
                    Some("names a family, and _.ron names nothing")
                } else if trace.fact == Key::Ground && file != GENERAL {
                    Some("words the ground, which only _.ron does")
                } else if (trace.fact == Key::Ground)
                    != GROUND.iter().any(|(what, _)| *what == trace.what)
                {
                    Some(
                        "words the ground and names no `what` of it, or names one and is no Ground",
                    )
                } else if trace.fact == Key::Ground && trace.form != Form::Sentence {
                    Some("words the ground, so a sentence")
                } else {
                    None
                };
                if let Some(why) = why {
                    return Err(format!("trace {id:?} in traces/{file}.ron {why}"));
                }
            }
        }
        // No traces at all (no `traces/` directory) tells no arrival, ground or families.
        let told = !self.general.is_empty() || !self.families.is_empty();
        for (what, _) in GROUND.iter().filter(|_| told) {
            let any = |t: &&Trace| t.what == *what && t.bands.is_empty();
            let count = self.general.iter().filter(|t| t.what == *what).count();
            if count < AT_LEAST || !self.general.iter().any(|t| any(&t)) {
                return Err(format!(
                    "the ground {what:?} has {count} traces in traces/_.ron, {AT_LEAST} \
                     wanted, one of them for any count"
                ));
            }
        }
        Ok(())
    }

    /// Checks the traces against the blueprints: a family's file is a blueprint's, a trace
    /// that names its family is marked so, and `_.ron` names no creature of any dungeon.
    pub(crate) fn check_names(&self, blueprints: &Blueprints) -> Result<(), String> {
        let mut nouns: BTreeSet<&str> = BTreeSet::new();
        for (family, list) in &self.families {
            let Some(blueprint) = blueprints.get(family) else {
                return Err(format!("traces/{family}.ron: no blueprint {family:?}"));
            };
            let Some(noun) = blueprint.noun() else {
                continue;
            };
            nouns.insert(noun);
            if let Some(trace) = list.iter().find(|t| !t.names && mentions(&t.text, noun)) {
                return Err(format!(
                    "trace {:?} names {noun:?} and is not marked `names`",
                    trace.id
                ));
            }
        }
        for (_, dungeon) in blueprints.dungeons() {
            for encounter in &dungeon.encounters {
                for member in encounter.lineup() {
                    if let Some(noun) = blueprints.get(member).and_then(|b| b.noun()) {
                        nouns.insert(noun);
                    }
                }
            }
        }
        for trace in &self.general {
            if let Some(noun) = nouns.iter().find(|noun| mentions(&trace.text, noun)) {
                return Err(format!(
                    "trace {:?} in traces/_.ron names {noun:?}",
                    trace.id
                ));
            }
        }
        Ok(())
    }
}

/// Whether `text` says `noun` ("goblin"), or its plural or possessive, as words of its own.
fn mentions(text: &str, noun: &str) -> bool {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    let noun = noun.to_lowercase();
    let wanted: Vec<&str> = noun.split_whitespace().collect();
    let Some((last, before)) = wanted.split_last() else {
        return false;
    };
    words.windows(wanted.len()).any(|window| {
        let Some((said, said_before)) = window.split_last() else {
            return false;
        };
        said_before == before
            && [String::new(), "s".into(), "es".into()]
                .iter()
                .any(|end| *said == format!("{last}{end}"))
    })
}

/// One fact of an arrival laid out: where it is among the facts, its role and score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub at: usize,
    pub role: Role,
    pub score: i32,
    pub shunned: bool,
}

fn rank(want: Option<&Want>) -> u8 {
    match want.map(|want| want.place) {
        Some(Place::First | Place::Early) => 0,
        None => 1,
        Some(Place::Late) => 2,
        Some(Place::Last) => 3,
    }
}

/// The planner for an arrival: which facts the angle tells, in what order and role.
#[must_use]
pub fn layout(angle: &Angle, facts: &Facts) -> Vec<Placed> {
    let fact = |at: usize| &facts.0[at].fact;
    let family = |at: usize| fact(at).family();
    let shunned = |at: usize| angle.shuns(fact(at).key()).is_some();
    // `Unknown` is never told: it only keeps a family's name out.
    let items: Vec<usize> = (0..facts.0.len())
        .filter(|&at| fact(at).key() != Key::Unknown && !angle.never(fact(at).key()))
        .collect();
    let weight = |at: usize| i32::try_from(facts.0[at].weight).unwrap_or(i32::MAX);
    let score = |at: usize| weight(at) - if shunned(at) { SHUNNED } else { 0 };

    let mut chosen: Vec<(usize, Option<&Want>, i32)> = Vec::new();
    for want in &angle.wants {
        let taken = |at: &usize| chosen.iter().any(|&(c, ..)| c == *at);
        let Some(key) = want
            .facts
            .iter()
            .find(|&&key| items.iter().any(|at| fact(*at).key() == key && !taken(at)))
        else {
            continue;
        };
        let free: Vec<usize> = items
            .iter()
            .copied()
            .filter(|at| fact(*at).key() == *key && !taken(at))
            .collect();
        let told: Vec<Option<&str>> = chosen.iter().map(|&(at, ..)| family(at)).collect();
        let heaviest =
            |list: &mut dyn Iterator<Item = usize>| list.min_by_key(|&at| (Reverse(score(at)), at));
        let pick = heaviest(
            &mut free
                .iter()
                .copied()
                .filter(|at| !told.contains(&family(*at))),
        )
        .or_else(|| heaviest(&mut free.iter().copied()));
        if let Some(at) = pick {
            chosen.push((at, Some(want), score(at) + WANTED));
        }
    }
    if chosen.is_empty()
        && let Some(lead) = items
            .iter()
            .copied()
            .min_by_key(|&at| (Reverse(score(at)), at))
    {
        chosen.push((lead, None, score(lead)));
    }
    let mut rest: Vec<usize> = items
        .iter()
        .copied()
        .filter(|at| !chosen.iter().any(|&(c, ..)| c == *at) && score(*at) >= TOLD)
        .collect();
    rest.sort_by_key(|&at| (Reverse(score(at)), at));
    for at in rest {
        if chosen.len() >= FACTS {
            break;
        }
        if !chosen.iter().any(|&(c, ..)| family(c) == family(at)) {
            chosen.push((at, None, score(at)));
        }
    }
    if chosen.is_empty() {
        return Vec::new();
    }
    let lead = chosen.remove(0);
    chosen.sort_by_key(|&(_, want, _)| rank(want));
    let lead_key = fact(lead.0).key();

    let mut placed: Vec<Placed> = std::iter::once(lead)
        .chain(chosen)
        .enumerate()
        .map(|(index, (at, want, score))| {
            let shunned = shunned(at);
            let role = match want.and_then(|want| want.role) {
                _ if index == 0 => want.and_then(|want| want.role).unwrap_or(Role::Headline),
                Some(role) => role,
                // More of what the lead told is said in passing.
                None if shunned || fact(at).key() == lead_key || score < LIGHT => Role::Aside,
                None => Role::Headline,
            };
            Placed {
                at,
                role,
                score,
                shunned,
            }
        })
        .collect();
    while placed.iter().filter(|p| p.role != Role::Aside).count() > SENTENCES {
        let lightest = (1..placed.len())
            .filter(|&i| placed[i].role != Role::Aside)
            .min_by_key(|&i| placed[i].score);
        match lightest {
            Some(i) => placed[i].role = Role::Aside,
            None => break,
        }
    }
    placed
}

/// Tells a floor's traces in the visitor's voice: the same seed and facts give the same
/// telling; it draws only from its own stream (`rng::stream::TELLING`), and carries no
/// ornament.
#[must_use]
pub fn tell(words: &Words, facts: &Facts, speaker: &Speaker, seed: u64) -> Telling {
    let mut rng = Pcg64::new(u128::from(seed), stream::TELLING);
    let facts = &speaker.know.filter(facts);
    let candidates = super::tell::candidates(words, Occasion::Arrival, facts);
    let Some(chosen) = choose(words, speaker, &candidates, &mut rng) else {
        return Telling {
            angle: String::new(),
            lines: Vec::new(),
            ornament: None,
            stumble: None,
        };
    };
    let angle = candidates[chosen].0;
    let placed = layout(angle, facts);
    realise(words, angle, facts, &placed, &mut rng)
}

/// The ground in view on arriving, told before the floor's families: the heaviest `Ground`
/// facts, each its own short sentence from `_.ron`, at most `GROUNDS` of them. The same seed
/// and facts give the same sentences; it draws only from its own stream.
#[must_use]
pub fn tell_ground(words: &Words, facts: &Facts, seed: u64) -> Vec<String> {
    let mut rng = Pcg64::new(u128::from(seed), stream::TELLING);
    let mut grounds: Vec<(&Fact, u32)> = facts
        .0
        .iter()
        .filter(|w| w.fact.key() == Key::Ground)
        .map(|w| (&w.fact, w.weight))
        .collect();
    grounds.sort_by_key(|&(_, weight)| Reverse(weight));
    grounds
        .into_iter()
        .take(GROUNDS)
        .filter_map(|(fact, _)| {
            let Fact::Ground { what, .. } = fact else {
                return None;
            };
            let found: Vec<(&Trace, u32)> = words
                .traces
                .general
                .iter()
                .filter(|t| t.fact == Key::Ground && t.what == *what && t.fits(fact))
                .map(|t| (t, 1))
                .collect();
            let trace = shuffle(&mut rng, found).into_iter().next()?;
            Some(format!("{}.", capitalise(&trace.text)))
        })
        .collect()
}

/// An arrival tells at most this much of the ground: the line the place's words were.
const GROUNDS: usize = 2;

/// Words each laid-out fact with a trace of its family (or `_.ron`'s where the family has
/// none it can use) and joins them as the account's realiser does.
fn realise(
    words: &Words,
    angle: &Angle,
    facts: &Facts,
    placed: &[Placed],
    rng: &mut Pcg64,
) -> Telling {
    let traces = &words.traces;
    let mut lines: Vec<Line> = Vec::new();
    let mut used: Vec<&str> = Vec::new();
    'facts: for (index, place) in placed.iter().enumerate() {
        let fact = &facts.0[place.at].fact;
        let family = fact.family().unwrap_or_default();
        let unknown = facts.has(|f| matches!(f, Fact::Unknown { family: u } if u == family));
        let kept = placed[index + 1..]
            .iter()
            .filter(|later| later.role != Role::Aside)
            .count();
        let room = lines.len() + kept < SENTENCES;
        let roles: &[Role] = if place.shunned {
            &[Role::Aside]
        } else {
            tries(place.role)
        };
        for &role in roles {
            let fits = |t: &&Trace| {
                t.fact == fact.key()
                    && t.role == role
                    && t.fits(fact)
                    && !(t.names && unknown)
                    && !used.contains(&t.id.as_str())
            };
            let mut found: Vec<&Trace> = traces
                .of(family)
                .map(|list| list.iter().filter(fits).collect())
                .unwrap_or_default();
            if found.is_empty() {
                found = traces.general.iter().filter(fits).collect();
            }
            let weighed = found
                .into_iter()
                .map(|t| (t, if t.tone == angle.tone { 3 } else { 1 }))
                .collect();
            let order = shuffle(rng, weighed);
            let told = |trace: &Trace, joined: Option<String>| Told {
                fact: fact.key(),
                role,
                fragment: trace.id.clone(),
                joined,
                also: Vec::new(),
            };
            // First as a clause or phrase on the sentence before, then as a sentence.
            for trace in &order {
                if trace.form == Form::Sentence {
                    continue;
                }
                let Some(host) = lines.last() else { break };
                if host.told.len() >= 2 {
                    continue;
                }
                let host_role = host.told.first().map_or(Role::Headline, |t| t.role);
                let Some(join) = connective(words, trace.form, host_role, &host.text, rng) else {
                    continue;
                };
                let stem = host.text.trim_end_matches('.');
                let text = tidy(&format!("{stem}{join}{}.", trace.text));
                if words_in(&text) > SENTENCE_WORDS {
                    continue;
                }
                if let Some(host) = lines.last_mut() {
                    host.text = text;
                    host.told.push(told(trace, Some(join)));
                }
                used.push(&trace.id);
                continue 'facts;
            }
            if room && !place.shunned {
                for trace in &order {
                    if trace.form == Form::Phrase {
                        continue;
                    }
                    let text = format!("{}.", capitalise(&trace.text));
                    if words_in(&text) > SENTENCE_WORDS {
                        continue;
                    }
                    lines.push(Line {
                        text,
                        told: vec![told(trace, None)],
                    });
                    used.push(&trace.id);
                    continue 'facts;
                }
            }
        }
    }
    Telling {
        angle: angle.name.clone(),
        lines,
        ornament: None,
        stumble: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::GameState;
    use crate::state::tests::test_blueprints;
    use crate::telling::facts::{Family, arrival, of_arrival};
    use crate::telling::samples;

    fn words() -> Words {
        Words::load(&crate::testkit::data()).unwrap()
    }

    fn family(name: &str, count: usize, dozing: usize) -> Family {
        Family {
            name: name.into(),
            count,
            dozing,
            new: false,
            known: true,
        }
    }

    fn fits(words: &Words, facts: &Facts, name: &str) -> bool {
        super::super::tell::candidates(words, Occasion::Arrival, facts)
            .iter()
            .any(|(angle, _)| angle.name == name)
    }

    #[test]
    fn an_arrival_telling_states_no_fact_outside_its_facts_and_no_digit() {
        let words = words();
        let speaker = Speaker::visitor();
        for sample in samples::arrivals() {
            for seed in 0..100 {
                let telling = tell(&words, &sample.facts, &speaker, seed);
                assert!(!telling.lines.is_empty(), "{}: told nothing", sample.name);
                assert!(telling.lines.len() <= SENTENCES, "{telling:?}");
                assert_eq!(telling.ornament, None);
                for line in &telling.lines {
                    for told in &line.told {
                        let given = sample.facts.0.iter().any(|w| w.fact.key() == told.fact);
                        assert!(given, "{}: told {:?}", sample.name, told.fact);
                        assert_ne!(told.fact, Key::Unknown);
                    }
                    assert!(words_in(&line.text) <= SENTENCE_WORDS, "{}", line.text);
                    assert!(
                        !line
                            .text
                            .contains(|c: char| c.is_ascii_digit() || "{}!".contains(c)),
                        "{}",
                        line.text
                    );
                }
            }
        }
    }

    #[test]
    fn the_ground_tells_only_what_is_in_view_and_no_digit() {
        let words = words();
        for sample in samples::arrivals() {
            let seen: Vec<&str> = sample
                .facts
                .0
                .iter()
                .filter_map(|w| match &w.fact {
                    Fact::Ground { what, .. } => Some(what.as_str()),
                    _ => None,
                })
                .collect();
            for seed in 0..100 {
                let told = tell_ground(&words, &sample.facts, seed);
                assert_eq!(told.len(), seen.len().min(GROUNDS), "{}", sample.name);
                for line in &told {
                    let trace = words
                        .traces
                        .general
                        .iter()
                        .find(|t| format!("{}.", capitalise(&t.text)) == *line);
                    let what = trace.map(|t| t.what.as_str()).unwrap_or_default();
                    assert!(seen.contains(&what), "{}: told {line}", sample.name);
                    assert!(
                        !line.contains(|c: char| c.is_ascii_digit() || "{}!".contains(c)),
                        "{line}"
                    );
                }
            }
        }
    }

    #[test]
    fn with_a_family_unknown_no_line_names_it() {
        let mut words = words();
        // The family's own file: every trace of `_.ron`, and the same again naming it.
        let named: Vec<Trace> = words
            .traces
            .general
            .iter()
            .map(|trace| Trace {
                id: format!("{}-named", trace.id),
                names: true,
                ..trace.clone()
            })
            .collect();
        let ids: Vec<String> = named.iter().map(|t| t.id.clone()).collect();
        let mut own = words.traces.general.clone();
        own.extend(named);
        words.traces.families.push(("Thing".into(), own));
        let mut unknown = arrival(&[Family {
            known: false,
            ..family("Thing", 4, 2)
        }]);
        let known = arrival(&[family("Thing", 4, 2)]);
        let said = |words: &Words, facts: &Facts, seed| {
            tell(words, facts, &Speaker::visitor(), seed)
                .lines
                .iter()
                .flat_map(|line| line.told.iter().map(|t| t.fragment.clone()))
                .collect::<Vec<_>>()
        };
        let named_in = |words: &Words, facts: &Facts| {
            (0..200).any(|seed| said(words, facts, seed).iter().any(|id| ids.contains(id)))
        };
        assert!(
            named_in(&words, &known),
            "a known family is named sometimes"
        );
        assert!(
            !named_in(&words, &unknown),
            "an unknown family is never named"
        );
        // With every trace of its own naming it, an unknown family falls back on `_.ron`.
        words.traces.families[0].1.retain(|t| t.names);
        unknown.0.retain(|w| w.fact.key() != Key::New);
        assert!(!named_in(&words, &unknown));
        assert!((0..20).all(|seed| !said(&words, &unknown, seed).is_empty()));
    }

    #[test]
    fn abroad_fires_only_with_a_waking_member() {
        let words = words();
        let asleep = arrival(&[family("Thing", 3, 3), family("Other", 2, 2)]);
        let one_awake = arrival(&[family("Thing", 3, 2), family("Other", 2, 2)]);
        assert!(!fits(&words, &asleep, "abroad"));
        assert!(fits(&words, &asleep, "asleep"));
        assert!(fits(&words, &one_awake, "abroad"));
        assert!(!fits(&words, &one_awake, "asleep"));
    }

    #[test]
    fn newcomer_fires_only_with_a_new_family() {
        let words = words();
        let old = arrival(&[family("Thing", 3, 3)]);
        let new = arrival(&[Family {
            new: true,
            ..family("Thing", 3, 3)
        }]);
        assert!(!fits(&words, &old, "newcomer"));
        assert!(fits(&words, &new, "newcomer"));
    }

    #[test]
    fn a_death_never_gets_an_arrival_angle_and_an_arrival_never_a_death_one() {
        let words = words();
        let arrival_angle = |name: &str| words.angle(Occasion::Arrival, name).is_some();
        let death_angle = |name: &str| words.angle(Occasion::Death, name).is_some();
        for sample in samples::all() {
            let angles = super::super::tell::candidates(&words, Occasion::Death, &sample.facts);
            assert!(angles.iter().all(|(a, _)| a.occasion == Occasion::Death));
            for seed in 0..50 {
                let speaker = Speaker::narrator();
                let told = crate::telling::tell(
                    &words,
                    Occasion::Death,
                    &sample.about,
                    &sample.facts,
                    &speaker,
                    seed,
                );
                assert!(death_angle(&told.angle), "{}", told.angle);
            }
        }
        for sample in samples::arrivals() {
            let angles = super::super::tell::candidates(&words, Occasion::Arrival, &sample.facts);
            assert!(angles.iter().all(|(a, _)| a.occasion == Occasion::Arrival));
            for seed in 0..50 {
                let told = tell(&words, &sample.facts, &Speaker::visitor(), seed);
                assert!(arrival_angle(&told.angle), "{}", told.angle);
            }
        }
    }

    #[test]
    fn of_arrival_and_the_telling_draw_from_no_stream_but_their_seed() {
        let state = GameState::new(7, test_blueprints()).unwrap();
        let rngs = state.rngs.clone();
        let facts = of_arrival(&state);
        assert_eq!(state.rngs, rngs);
        assert!(facts.of(Key::Dwellers).is_some(), "{facts:?}");
        let words = words();
        let speaker = Speaker::visitor();
        assert_eq!(
            tell(&words, &facts, &speaker, 3),
            tell(&words, &facts, &speaker, 3)
        );
    }

    #[test]
    fn traces_check_digits_slots_names_and_counts() {
        let words = words();
        assert_eq!(words.check(), Ok(()));
        let mut bad = words.clone();
        bad.traces.general[0].text = "Two bones, 2 of them".into();
        assert!(bad.check().unwrap_err().contains("digit"));
        let mut bad = words.clone();
        bad.traces.general[0].names = true;
        assert!(bad.check().unwrap_err().contains("names"));
        let mut bad = words.clone();
        bad.traces.general.retain(|t| t.fact != Key::Roaming);
        assert!(bad.check().unwrap_err().contains("asks for Roaming"));

        // A family's trace that says its noun is marked so; `_.ron` never says one.
        let blueprints = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let (name, noun) = blueprints
            .dungeons()
            .flat_map(|(_, d)| d.encounters.iter().flat_map(|e| e.lineup()))
            .find_map(|m| Some((m.to_string(), blueprints.get(m)?.noun()?.to_string())))
            .unwrap();
        let mut traces = words.traces.clone();
        // Alone, so the family's real file (if it has one) is not the one pushed to.
        traces.families.clear();
        let mut own = traces.general.clone();
        own[0].text = format!("Old {noun} marks");
        traces.families.push((name, own));
        assert!(
            traces
                .check_names(&blueprints)
                .unwrap_err()
                .contains("not marked")
        );
        traces.families[0].1[0].names = true;
        assert_eq!(traces.check_names(&blueprints), Ok(()));
        traces.general[0].text = format!("Old {noun} marks");
        assert!(
            traces
                .check_names(&blueprints)
                .unwrap_err()
                .contains("_.ron")
        );
    }
}
