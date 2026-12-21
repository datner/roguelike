//! The planner and the realiser (docs/plans/telling.md, Decisions): a speaker picks an
//! angle the facts support, the planner lays out the facts under its pulls, and the
//! realiser words each (fact, role) with a fragment and joins them. It joins, it does not
//! write: every word comes from a fragment or a connective.

use rand::RngExt;
use rand_pcg::Pcg64;
use serde::{Deserialize, Serialize};

use super::facts::{Fact, Facts, Key};
use super::words::{Angle, Form, Fragment, Occasion, Ornament, Place, Role, Words};
use crate::base::components::Pronoun;
use crate::rng::stream;

/// No sentence of a telling runs longer (bible, The game's own voice).
pub const SENTENCE_WORDS: usize = 15;
/// The account's told part has at most this many sentences.
pub const SENTENCES: usize = 3;
/// A fact scores at least this to be told beside the lead.
pub(super) const TOLD: i32 = 50;
/// What being wanted adds to a fact's score, and being shunned takes off.
pub(super) const WANTED: i32 = 40;
pub(super) const SHUNNED: i32 = 60;
/// A fact scoring under this, with no role of its own, is hung on another as an aside.
pub(super) const LIGHT: i32 = 70;
/// The facts a telling lays out, the lead among them.
pub(super) const FACTS: usize = 4;
/// How many of a voice's last tellings bar an ornament they carried.
pub const BAR: usize = 12;
/// A telling takes an ornament with a 1 in this chance.
const ORNAMENT_IN: u32 = 5;
/// A speaker who is not steady stumbles with a 1 in `STUMBLE_IN` chance a telling.
pub const STUMBLE_IN: u32 = 3;

/// Who a telling is about: the character, by name and pronoun.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    pub name: String,
    pub pronoun: Pronoun,
    /// The name of the dungeon a `Depth` fact names by key ("the Caves").
    pub dungeon: Option<String>,
}

/// What a speaker knows: a filter over facts (docs/plans/telling.md, A speaker).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Know {
    /// Every fact: the narrator, or someone who was there.
    #[default]
    All,
    /// Only facts of these keys.
    Only(Vec<Key>),
}

impl Know {
    /// The facts that pass.
    #[must_use]
    pub fn filter(&self, facts: &Facts) -> Facts {
        match self {
            Self::All => facts.clone(),
            Self::Only(keys) => Facts(
                facts
                    .0
                    .iter()
                    .filter(|weighed| keys.contains(&weighed.fact.key()))
                    .cloned()
                    .collect(),
            ),
        }
    }
}

/// How a speaker is; a speaker who is not steady may falter (Disfluency).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    #[default]
    Steady,
    Shaken,
    Grieving,
    Drunk,
    Failing,
}

/// Who tells: what they know, their temper (`tempers.ron`; `None` for the narrator, the game's
/// own voice), their tics (by id, from their temper's), their state, and what they told last.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Speaker {
    pub know: Know,
    pub temper: Option<String>,
    /// At most `TICS` of the temper's tics: the signature phrases this person uses.
    pub tics: Vec<String>,
    pub state: State,
    /// The angles of this voice's last two tellings, latest last; each is half as likely.
    pub recent: Vec<String>,
    /// The ornament bar: what each of this voice's last `BAR` tellings carried (`None` for a
    /// plain one), latest last. An ornament or tic in it is not used again.
    pub bar: Vec<Option<String>>,
}

/// How many tics a person has.
pub const TICS: usize = 3;

impl Speaker {
    /// The game's own voice: knows every fact, steady, no tics.
    #[must_use]
    pub fn narrator() -> Self {
        Self::default()
    }

    /// The narrator with the history the lineage kept: its ornament bar and its last angles.
    #[must_use]
    pub fn narrator_with(bar: Vec<Option<String>>, recent: Vec<String>) -> Self {
        Self {
            bar,
            recent,
            ..Self::default()
        }
    }

    /// The visitor arriving at a floor: knows only what the floor's creatures leave (the
    /// ground is told apart, before them: `traces::tell_ground`), steady, no temper
    /// (every arrival angle at weight 1) and no tics; its tellings carry no ornament.
    #[must_use]
    pub fn visitor() -> Self {
        Self {
            know: Know::Only(Key::FAMILIES.to_vec()),
            ..Self::default()
        }
    }

    /// A person of this temper who knows this much, with these tics.
    #[must_use]
    pub fn person(temper: &str, know: Know, tics: Vec<String>) -> Self {
        Self {
            know,
            temper: Some(temper.to_string()),
            tics,
            ..Self::default()
        }
    }

    /// Whether this is a person speaking, not the narrator: their words come first.
    #[must_use]
    pub fn is_person(&self) -> bool {
        self.temper.is_some()
    }

    /// Remembers a telling it gave: its angle and its ornament.
    pub fn used(&mut self, telling: &Telling) {
        self.recent.push(telling.angle.clone());
        let extra = self.recent.len().saturating_sub(2);
        self.recent.drain(..extra);
        self.bar.push(telling.ornament.clone());
        let extra = self.bar.len().saturating_sub(BAR);
        self.bar.drain(..extra);
    }
}

/// One fact as told: what it was, the job it did, the fragment that worded it, the
/// connective that joined it (none for a sentence of its own), and the other facts the
/// fragment stated with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub fact: Key,
    pub role: Role,
    pub fragment: String,
    pub joined: Option<String>,
    pub also: Vec<Key>,
}

/// One sentence of a telling and the facts it states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub told: Vec<Told>,
}

impl Line {
    /// Every fact the sentence states.
    pub fn facts(&self) -> impl Iterator<Item = Key> + '_ {
        self.told
            .iter()
            .flat_map(|told| std::iter::once(told.fact).chain(told.also.iter().copied()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Telling {
    pub angle: String,
    pub lines: Vec<Line>,
    /// The id of the ornament it closes with, if it took one (at most one).
    pub ornament: Option<String>,
    /// How the speaker stumbled, if they did (at most once, and only a person who is not
    /// steady, in `say`).
    pub stumble: Option<Stumble>,
}

/// A disfluency (docs/plans/telling.md, Disfluency).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stumble {
    /// A number said wrong and put right ("two, no, three"); the fact it ends on.
    Corrected(Key),
    /// The telling stops short, on "..." .
    Trailed,
    /// A word said twice for weight ("alone, alone").
    Repeated,
}

impl Telling {
    #[must_use]
    pub fn text(&self) -> String {
        self.lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The keys of the facts it states, once each: what a later telling of the same life
    /// (`Occasion::Life`) leaves out.
    #[must_use]
    pub fn stated(&self) -> Vec<Key> {
        let mut keys: Vec<Key> = self.lines.iter().flat_map(Line::facts).collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// Its shape without its words: the angle, and each fact's role and joining.
    #[must_use]
    pub fn skeleton(&self) -> String {
        let parts: Vec<String> = self
            .lines
            .iter()
            .flat_map(|line| &line.told)
            .map(|told| format!("{:?}/{:?}/{:?}", told.fact, told.role, told.joined))
            .collect();
        format!("{} {}", self.angle, parts.join(" "))
    }
}

/// The angles these facts support, with their fit; a `fallback` angle only when no other does.
#[must_use]
pub fn candidates<'a>(
    words: &'a Words,
    occasion: Occasion,
    facts: &Facts,
) -> Vec<(&'a Angle, u32)> {
    let mut fitting: Vec<(&Angle, u32)> = words
        .angles
        .iter()
        .filter(|angle| angle.occasion == occasion)
        .filter_map(|angle| angle.fit(facts).map(|fit| (angle, fit)))
        .filter(|&(_, fit)| fit >= 40)
        .collect();
    if fitting.iter().any(|(angle, _)| !angle.fallback) {
        fitting.retain(|(angle, _)| !angle.fallback);
    }
    fitting
}

/// One fact in a layout, with its role and score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub fact: Key,
    pub role: Role,
    pub score: i32,
    /// The angle tries to leave it out: it is told only as an aside.
    pub shunned: bool,
}

/// The planner: which facts the angle tells, in what order, in which role.
#[must_use]
pub fn layout(words: &Words, angle: &Angle, facts: &Facts) -> Vec<Slot> {
    let want = |key: Key| angle.want(key, facts);
    let score = |key: Key, weight: u32| {
        let mut score = i32::try_from(weight).unwrap_or(i32::MAX);
        if want(key).is_some() {
            score += WANTED;
        }
        if angle.shuns(key).is_some() {
            score -= SHUNNED;
        }
        score
    };
    let present: Vec<(Key, i32)> = facts
        .0
        .iter()
        .map(|weighed| (weighed.fact.key(), weighed.weight))
        .filter(|&(key, _)| !angle.never(key))
        .map(|(key, weight)| (key, score(key, weight)))
        .collect();
    let lead = angle
        .wants
        .iter()
        .find_map(|want| {
            want.facts
                .iter()
                .find(|&&key| present.iter().any(|&(k, _)| k == key))
        })
        .copied()
        .or_else(|| {
            present
                .iter()
                .max_by_key(|&&(_, score)| score)
                .map(|&(k, _)| k)
        });
    let Some(lead) = lead else {
        return Vec::new();
    };
    let mut rest: Vec<(Key, i32)> = present
        .iter()
        .copied()
        .filter(|&(key, score)| key != lead && score >= TOLD)
        .collect();
    rest.sort_by_key(|&(_, score)| std::cmp::Reverse(score));
    rest.truncate(FACTS - 1);

    // Wanted facts go to their places; the rest fill the gaps in the order things happen.
    let mut places: Vec<Option<Key>> = vec![None; rest.len() + 1];
    places[0] = Some(lead);
    let last = places.len() - 1;
    for place in [Place::First, Place::Last, Place::Early, Place::Late] {
        for &(key, _) in &rest {
            if want(key).is_none_or(|want| want.place != place) {
                continue;
            }
            let free: Vec<usize> = (0..places.len()).filter(|&i| places[i].is_none()).collect();
            let at = match place {
                Place::First | Place::Early => free.first(),
                Place::Last => free.last(),
                Place::Late => free.iter().rev().find(|&&i| i != last).or(free.last()),
            };
            if let Some(&at) = at {
                places[at] = Some(key);
            }
        }
    }
    let mut unplaced: Vec<Key> = rest
        .iter()
        .map(|&(key, _)| key)
        .filter(|key| !places.contains(&Some(*key)))
        .collect();
    unplaced.sort_by_key(|key| key.order());
    let mut unplaced = unplaced.into_iter();
    for place in &mut places {
        if place.is_none() {
            *place = unplaced.next();
        }
    }

    let mut slots: Vec<Slot> = Vec::new();
    for (index, fact) in places.into_iter().flatten().enumerate() {
        let score = present
            .iter()
            .find(|&&(key, _)| key == fact)
            .map_or(0, |&(_, score)| score);
        let shunned = angle.shuns(fact).is_some();
        let before = slots
            .iter()
            .rev()
            .find(|slot| slot.role != Role::Aside)
            .map(|slot| slot.fact);
        let wanted = want(fact).and_then(|want| want.role);
        let role = if index == 0 {
            wanted.unwrap_or(Role::Headline)
        } else if let Some(role) = wanted {
            role
        } else if shunned {
            Role::Aside
        } else if before.is_some_and(|cause| words.causes.contains(&(cause, fact))) {
            Role::Cause
        } else if score < LIGHT {
            Role::Aside
        } else if index == last {
            Role::Close
        } else {
            Role::Headline
        };
        slots.push(Slot {
            fact,
            role,
            score,
            shunned,
        });
    }
    // More sentences than a telling has: the lightest in the middle hangs on another.
    while slots.iter().filter(|slot| slot.role != Role::Aside).count() > SENTENCES {
        let middle = slots.len().saturating_sub(1);
        let lightest = (1..middle)
            .filter(|&i| slots[i].role != Role::Aside)
            .min_by_key(|&i| slots[i].score);
        match lightest {
            Some(i) => slots[i].role = Role::Aside,
            None => break,
        }
    }
    slots
}

/// Tells these facts about `about` in `speaker`'s voice. The same seed and facts give the
/// same telling; it draws only from its own stream (`rng::stream::TELLING`).
#[must_use]
pub fn tell(
    words: &Words,
    occasion: Occasion,
    about: &About,
    facts: &Facts,
    speaker: &Speaker,
    seed: u64,
) -> Telling {
    told(words, occasion, about, facts, speaker, seed, false)
}

/// Tells these facts aloud: `tell` with a person's disfluency allowed. The narrator, the
/// visitor and written text (an epitaph cut in stone) use `tell`, which never stumbles.
#[must_use]
pub fn say(
    words: &Words,
    occasion: Occasion,
    about: &About,
    facts: &Facts,
    speaker: &Speaker,
    seed: u64,
) -> Telling {
    told(words, occasion, about, facts, speaker, seed, true)
}

fn told(
    words: &Words,
    occasion: Occasion,
    about: &About,
    facts: &Facts,
    speaker: &Speaker,
    seed: u64,
    aloud: bool,
) -> Telling {
    let mut rng = Pcg64::new(u128::from(seed), stream::TELLING);
    // A speaker tells only what they know.
    let facts = &speaker.know.filter(facts);
    let candidates = candidates(words, occasion, facts);
    let Some(chosen) = choose(words, speaker, &candidates, &mut rng) else {
        return Telling {
            angle: String::new(),
            lines: Vec::new(),
            ornament: None,
            stumble: None,
        };
    };
    let angle = candidates[chosen].0;
    let slots = layout(words, angle, facts);
    let mut telling = realise(words, angle, about, facts, &slots, speaker, &mut rng);
    adorn(words, speaker, angle.sentences, &mut telling, &mut rng);
    if aloud {
        stumble(words, speaker, facts, &mut telling, &mut rng);
    }
    telling
}

#[derive(Clone, Copy)]
enum Kind {
    Correct,
    Trail,
    Repeat,
}

/// A person who is not steady stumbles once in `STUMBLE_IN` tellings, in one of the three
/// ways. The rolls come after the words and the ornament, so neither moves with them. A kind
/// the telling has no place for gives way to another; if none fits there is no stumble.
fn stumble(
    words: &Words,
    speaker: &Speaker,
    facts: &Facts,
    telling: &mut Telling,
    rng: &mut Pcg64,
) {
    if speaker.state == State::Steady || !speaker.is_person() || telling.lines.is_empty() {
        return;
    }
    if rng.random_range(0..STUMBLE_IN) != 0 {
        return;
    }
    let kinds = vec![(Kind::Correct, 1), (Kind::Trail, 1), (Kind::Repeat, 1)];
    for kind in shuffle(rng, kinds) {
        let made = match kind {
            Kind::Correct => correct(facts, telling, rng),
            Kind::Trail => trail(words, speaker, telling, rng),
            Kind::Repeat => repeat(words, telling, rng),
        };
        if made.is_some() {
            telling.stumble = made;
            return;
        }
    }
}

/// The number a fact states, as the realiser words it, where it states one.
fn counted(fact: &Fact) -> Option<u32> {
    match fact {
        Fact::Numbers(n) => Some(n + 1),
        Fact::BadLuck { missed, .. } => Some(*missed),
        Fact::NoEffect { hits, .. } => Some(*hits),
        _ => None,
    }
}

/// Where `word` stands in `text` as a whole word, ignoring case.
fn find_word(text: &str, word: &str) -> Option<usize> {
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(word) {
        let start = from + at;
        let end = start + word.len();
        let before = lower[..start].chars().next_back();
        let after = lower[end..].chars().next();
        if !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric) {
            return Some(start);
        }
        from = end;
    }
    None
}

/// Says a number wrong and puts it right ("There had been two, no, three of them"). The right
/// number is always the one the fact the line states holds: a stumble is never a falsehood.
fn correct(facts: &Facts, telling: &mut Telling, rng: &mut Pcg64) -> Option<Stumble> {
    let mut found = Vec::new();
    for (at, line) in telling.lines.iter().enumerate() {
        for key in line.facts() {
            let Some(n) = facts.of(key).and_then(|weighed| counted(&weighed.fact)) else {
                continue;
            };
            if (1..=12).contains(&n)
                && let Some(start) = find_word(&line.text, &number(n))
            {
                found.push((at, key, n, start));
            }
        }
    }
    let down = rng.random_bool(0.5);
    if found.is_empty() {
        return None;
    }
    let (at, key, n, start) = found[rng.random_range(0..found.len())];
    let wrong = if n >= 2 && (n == 12 || down) {
        n - 1
    } else {
        n + 1
    };
    let right = number(n);
    let line = &mut telling.lines[at];
    let end = start + right.len();
    let wrong_word = if start == 0 {
        capitalise(&number(wrong))
    } else {
        number(wrong)
    };
    let text = format!(
        "{}{wrong_word}, no, {}{}",
        &line.text[..start],
        right,
        &line.text[end..]
    );
    if words_in(&text) > SENTENCE_WORDS {
        return None;
    }
    line.text = text;
    Some(Stumble::Corrected(key))
}

/// The telling stops short: a sentence that trails off after the last, or, with no room for
/// one, the last sentence's full stop turned to dots.
fn trail(
    words: &Words,
    speaker: &Speaker,
    telling: &mut Telling,
    rng: &mut Pcg64,
) -> Option<Stumble> {
    let fits: Vec<(&str, u32)> = words
        .stumbles
        .trails
        .iter()
        .filter(|t| t.states.is_empty() || t.states.contains(&speaker.state))
        .map(|t| (t.text.as_str(), 1))
        .collect();
    let chosen = shuffle(rng, fits).first().copied();
    match chosen {
        Some(text) if telling.lines.len() < SENTENCES => telling.lines.push(Line {
            text: text.to_string(),
            told: Vec::new(),
        }),
        _ => {
            let last = telling.lines.last_mut()?;
            let stem = last.text.strip_suffix('.')?;
            last.text = format!("{stem}...");
        }
    }
    Some(Stumble::Trailed)
}

/// Says a weighty word twice ("alone, alone"), where the telling has one.
fn repeat(words: &Words, telling: &mut Telling, rng: &mut Pcg64) -> Option<Stumble> {
    let mut found = Vec::new();
    for (at, line) in telling.lines.iter().enumerate() {
        for word in &words.stumbles.weights {
            if let Some(start) = find_word(&line.text, word) {
                found.push((at, start, word.len()));
            }
        }
    }
    if found.is_empty() {
        return None;
    }
    let (at, start, len) = found[rng.random_range(0..found.len())];
    let line = &mut telling.lines[at];
    let end = start + len;
    let said = &line.text[start..end];
    let text = format!(
        "{}{said}, {}{}",
        &line.text[..start],
        said.to_lowercase(),
        &line.text[end..]
    );
    if words_in(&text) > SENTENCE_WORDS {
        return None;
    }
    line.text = text;
    Some(Stumble::Repeated)
}

/// The speaker picks one of the candidates: each as likely as its fit, leant by their temper,
/// halved if they used it in either of their last two tellings.
pub(super) fn choose(
    words: &Words,
    speaker: &Speaker,
    candidates: &[(&Angle, u32)],
    rng: &mut Pcg64,
) -> Option<usize> {
    let temper = speaker
        .temper
        .as_deref()
        .and_then(|name| words.temper(name));
    let weights: Vec<u32> = candidates
        .iter()
        .map(|(angle, fit)| {
            let leaning = temper.map_or(*fit, |temper| {
                fit.saturating_mul(temper.weight(&angle.name)) / 100
            });
            if speaker.recent.contains(&angle.name) {
                leaning / 2
            } else {
                leaning
            }
        })
        .collect();
    pick(rng, &weights)
}

/// With a 1 in `ORNAMENT_IN` chance, closes `telling` with one ornament the voice has not
/// used in its last `BAR` tellings and whose role the last sentence plays. The narrator's are
/// `ornaments.ron`; a person's are their own tics, on the same budget. The rolls are drawn
/// after the words, so a telling's words do not move with its ornament.
fn adorn(
    words: &Words,
    speaker: &Speaker,
    sentences: usize,
    telling: &mut Telling,
    rng: &mut Pcg64,
) {
    let roll = rng.random_range(0..ORNAMENT_IN);
    let Some(role) = telling
        .lines
        .last()
        .and_then(|line| line.told.first())
        .map(|told| told.role)
    else {
        return;
    };
    if roll != 0 {
        return;
    }
    let own: Vec<&Ornament> = match speaker.temper.as_deref() {
        None => words.ornaments.iter().collect(),
        Some(name) => words.temper(name).map_or_else(Vec::new, |temper| {
            temper
                .tics
                .iter()
                .filter(|tic| speaker.tics.contains(&tic.id))
                .collect()
        }),
    };
    let free: Vec<(&Ornament, u32)> = own
        .into_iter()
        .filter(|o| o.closes.contains(&role))
        .filter(|o| !speaker.bar.iter().flatten().any(|used| *used == o.id))
        .map(|o| (o, 1))
        .collect();
    for ornament in shuffle(rng, free) {
        if ornament.form == Form::Phrase {
            let Some(last) = telling.lines.last_mut() else {
                return;
            };
            let stem = last.text.trim_end_matches('.');
            let text = tidy(&format!("{stem}{}.", ornament.text));
            if words_in(&text) > SENTENCE_WORDS {
                continue;
            }
            last.text = text;
        } else if telling.lines.len() < sentences {
            telling.lines.push(Line {
                text: capitalise(&ornament.text),
                told: Vec::new(),
            });
        } else {
            continue;
        }
        telling.ornament = Some(ornament.id.clone());
        return;
    }
}

/// Tells these facts under an angle chosen already, as `tell` would once it had chosen it.
#[must_use]
pub fn tell_as(words: &Words, angle: &Angle, about: &About, facts: &Facts, seed: u64) -> Telling {
    let mut rng = Pcg64::new(u128::from(seed), stream::TELLING);
    let slots = layout(words, angle, facts);
    realise(
        words,
        angle,
        about,
        facts,
        &slots,
        &Speaker::narrator(),
        &mut rng,
    )
}

/// An index into `weights`, each as likely as its weight; `None` if all are nil.
fn pick(rng: &mut Pcg64, weights: &[u32]) -> Option<usize> {
    let total: u32 = weights.iter().sum();
    if total == 0 {
        return None;
    }
    let mut roll = rng.random_range(0..total);
    weights.iter().position(|&weight| {
        if roll < weight {
            true
        } else {
            roll -= weight;
            false
        }
    })
}

/// Who has been mentioned, for referring expressions.
#[derive(Debug, Clone, Copy, Default)]
struct Refs {
    /// The character's name has been said.
    named: bool,
    /// The last plural said was the foes, so "they" would read as them.
    foes_last: bool,
    /// `Numbers` has been told, so the killer is "one of them".
    counted: bool,
    /// The last subject said was "they".
    plural: bool,
}

/// Fills a fragment's slots.
fn fill(text: &str, words: &Words, about: &About, facts: &Facts, refs: &mut Refs) -> String {
    let (they, them, their, themselves) = match about.pronoun {
        Pronoun::She => ("she", "her", "her", "herself"),
        Pronoun::He => ("he", "him", "his", "himself"),
        Pronoun::They => ("they", "them", "their", "themselves"),
    };
    let fact = |key: Key| facts.of(key).map(|weighed| &weighed.fact);
    let (by, who) = match fact(Key::Blow) {
        Some(Fact::Blow { by, who, .. }) => (by.clone(), who.clone()),
        _ => (String::from("something"), None),
    };
    let noun = who.unwrap_or_else(|| String::from("thing"));
    let count = match fact(Key::Numbers) {
        Some(Fact::Numbers(n)) => n + 1,
        _ => 1,
    };
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        let slot = &rest[open + 1..open + close];
        rest = &rest[open + close + 1..];
        // The name, unless it has been said and "they" cannot be mistaken for the foes.
        let name_again = !refs.named || (about.pronoun == Pronoun::They && refs.foes_last);
        let word = match slot {
            "who" | "whom" | "whose" => {
                let (plain, pronoun) = match slot {
                    "who" => (about.name.clone(), they),
                    "whom" => (about.name.clone(), them),
                    _ => (format!("{}'s", about.name), their),
                };
                let word = if name_again {
                    plain
                } else {
                    pronoun.to_string()
                };
                refs.named = true;
                refs.foes_last = false;
                refs.plural = word == "they";
                word
            }
            // A bare pronoun before the name has been said would point at nobody.
            "they" | "them" | "their" if !refs.named => {
                refs.named = true;
                refs.foes_last = false;
                refs.plural = false;
                if slot == "their" {
                    format!("{}'s", about.name)
                } else {
                    about.name.clone()
                }
            }
            "they" => {
                refs.plural = they == "they";
                refs.foes_last = false;
                they.to_string()
            }
            "them" => them.to_string(),
            "their" => their.to_string(),
            "themselves" => themselves.to_string(),
            "was" => if refs.plural { "were" } else { "was" }.to_string(),
            "killer" if refs.counted => String::from("one of them"),
            "killer" | "the_killer" => format!("the {noun}"),
            // The log says "your spell"; a telling is about someone, so it is their own.
            "by" => match by.strip_prefix("your ") {
                Some(rest) if refs.named => format!("{their} own {rest}"),
                Some(rest) => {
                    refs.named = true;
                    format!("{}'s own {rest}", about.name)
                }
                None => by.clone(),
            },
            "count" => {
                refs.counted = true;
                refs.foes_last = true;
                number(count)
            }
            "foes" => {
                refs.counted = true;
                refs.foes_last = true;
                format!("{} {}", number(count), plural(&noun))
            }
            "floor" => match fact(Key::Depth) {
                Some(Fact::Depth { floor, .. }) => ordinal(*floor),
                _ => String::new(),
            },
            "dungeon" => match fact(Key::Depth) {
                Some(Fact::Depth { dungeon, .. }) => {
                    about.dungeon.clone().unwrap_or_else(|| dungeon.clone())
                }
                _ => String::new(),
            },
            "skill_at" | "skill_with" => match fact(Key::Skill) {
                Some(Fact::Skill { name, .. }) => words.skill(name).map_or_else(String::new, |s| {
                    if slot == "skill_at" {
                        s.at.clone()
                    } else {
                        s.with.clone()
                    }
                }),
                _ => String::new(),
            },
            "missed" => match fact(Key::BadLuck) {
                Some(Fact::BadLuck { missed, .. }) => number(*missed),
                _ => String::new(),
            },
            "hits" => match fact(Key::NoEffect) {
                Some(Fact::NoEffect { hits, .. }) => number(*hits),
                _ => String::new(),
            },
            "went" => match fact(Key::WentDown) {
                Some(Fact::WentDown { dungeon }) => {
                    about.dungeon.clone().unwrap_or_else(|| dungeon.clone())
                }
                _ => String::new(),
            },
            "origin" => match fact(Key::Origin) {
                Some(Fact::Origin { name }) => {
                    let name = name.to_lowercase();
                    let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
                        "an"
                    } else {
                        "a"
                    };
                    format!("{article} {name}")
                }
                _ => String::new(),
            },
            "carried" => match fact(Key::Carried) {
                Some(Fact::Carried { item }) => item.clone(),
                _ => String::new(),
            },
            "ago" => match fact(Key::Ago) {
                Some(Fact::Ago { gap }) => gap.clone(),
                _ => String::new(),
            },
            _ => String::new(),
        };
        out.push_str(&word);
    }
    out.push_str(rest);
    out
}

fn number(n: u32) -> String {
    const WORDS: [&str; 13] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve",
    ];
    usize::try_from(n)
        .ok()
        .and_then(|n| WORDS.get(n))
        .map_or_else(|| String::from("many"), |word| (*word).to_string())
}

fn ordinal(n: u32) -> String {
    const WORDS: [&str; 13] = [
        "", "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth", "eleventh", "twelfth",
    ];
    usize::try_from(n)
        .ok()
        .and_then(|n| WORDS.get(n))
        .filter(|word| !word.is_empty())
        .map_or_else(|| format!("{n}th"), |word| (*word).to_string())
}

fn plural(noun: &str) -> String {
    if let Some(stem) = noun.strip_suffix('f') {
        format!("{stem}ves")
    } else if noun.ends_with('s') || noun.ends_with('x') || noun.ends_with("ch") {
        format!("{noun}es")
    } else {
        format!("{noun}s")
    }
}

pub(super) fn words_in(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Draws the fragments' order: each as likely as its weight, without putting one back.
pub(super) fn shuffle<T: Copy>(rng: &mut Pcg64, mut items: Vec<(T, u32)>) -> Vec<T> {
    let mut out = Vec::new();
    while !items.is_empty() {
        let weights: Vec<u32> = items.iter().map(|&(_, weight)| weight).collect();
        let at = pick(rng, &weights).unwrap_or(0);
        out.push(items.remove(at).0);
    }
    out
}

/// The roles to try for a fact, its own first.
pub(super) fn tries(role: Role) -> &'static [Role] {
    match role {
        Role::Headline => &[Role::Headline, Role::Close],
        Role::Close => &[Role::Close, Role::Headline],
        Role::Cause => &[Role::Cause, Role::Headline],
        Role::Aside => &[Role::Aside, Role::Headline],
        Role::Turn => &[Role::Turn, Role::Headline],
    }
}

fn realise(
    words: &Words,
    angle: &Angle,
    about: &About,
    facts: &Facts,
    slots: &[Slot],
    speaker: &Speaker,
    rng: &mut Pcg64,
) -> Telling {
    // The narrator never speaks a person's words; a person speaks their own where they have
    // them for a (fact, role), and falls back on the narrator's where they have none.
    let person = speaker.is_person();
    let temper = speaker.temper.as_deref();
    let mut lines: Vec<Line> = Vec::new();
    let mut refs = Refs::default();
    let mut stated: Vec<Key> = Vec::new();
    let mut before: Option<Key> = None;
    for (index, slot) in slots.iter().enumerate() {
        if stated.contains(&slot.fact) {
            continue;
        }
        // Sentences kept for the facts after this one that need their own.
        let kept = slots[index + 1..]
            .iter()
            .filter(|later| later.role != Role::Aside && !stated.contains(&later.fact))
            .count();
        let room = lines.len() + kept < angle.sentences;
        let roles: &[Role] = if slot.shunned {
            &[Role::Aside]
        } else {
            tries(slot.role)
        };
        for &role in roles {
            let usable: Vec<&Fragment> = words
                .of(slot.fact)
                .iter()
                .filter(|f| f.role == role && words.can_word(f, facts, before))
                // Nothing it states on the side may be a fact the angle leaves out.
                .filter(|f| !f.needs.iter().any(|&k| angle.shuns(k).is_some()))
                .filter(|f| !f.after.iter().any(|&k| angle.never(k)))
                .collect();
            let own = usable.iter().any(|f| f.person == person);
            let fragments: Vec<_> = usable
                .into_iter()
                .filter(|f| f.person == person || (person && !own))
                .map(|f| {
                    let tone = if f.tone == angle.tone { 3 } else { 1 };
                    let leans = temper.is_some_and(|t| f.tempers.iter().any(|own| own == t));
                    (f, if leans { tone * 3 } else { tone })
                })
                .collect();
            let fragments = shuffle(rng, fragments);
            let told = |fragment: &Fragment, joined: Option<String>| {
                // What it needs, and the fact before it if it leans on that.
                let mut also: Vec<Key> = fragment
                    .needs
                    .iter()
                    .copied()
                    .chain(before.filter(|_| !fragment.after.is_empty()))
                    .filter(|&key| key != slot.fact)
                    .collect();
                also.sort();
                also.dedup();
                Told {
                    fact: slot.fact,
                    role,
                    fragment: fragment.id.clone(),
                    joined,
                    also,
                }
            };
            // First as a clause or phrase on the sentence before, then as a sentence.
            let mut done = false;
            for fragment in &fragments {
                if fragment.form == Form::Sentence {
                    continue;
                }
                let Some(host) = lines.last() else { break };
                // One clause or phrase a sentence, so a sentence never runs on.
                let host_last = host.told.last();
                if host.told.len() >= 2
                    || (!fragment.on.is_empty()
                        && !host_last
                            .is_some_and(|told| fragment.on.iter().any(|on| on.holds(told))))
                {
                    continue;
                }
                let host_role = host.told.first().map_or(Role::Headline, |t| t.role);
                let Some(join) = connective(words, fragment.form, host_role, &host.text, rng)
                else {
                    continue;
                };
                let mut trial = refs;
                let filled = fill(&fragment.text, words, about, facts, &mut trial);
                let stem = host.text.trim_end_matches('.');
                let text = tidy(&format!("{stem}{join}{filled}."));
                if words_in(&text) > SENTENCE_WORDS {
                    continue;
                }
                let told = told(fragment, Some(join));
                if let Some(host) = lines.last_mut() {
                    host.text = text;
                    host.told.push(told);
                }
                refs = trial;
                done = true;
                stated.push(slot.fact);
                stated.extend(fragment.needs.iter().copied());
                break;
            }
            // A shunned fact never gets a sentence of its own.
            if !done && room && !slot.shunned {
                for fragment in &fragments {
                    if fragment.form == Form::Phrase {
                        continue;
                    }
                    let mut trial = refs;
                    let text = format!(
                        "{}.",
                        capitalise(&fill(&fragment.text, words, about, facts, &mut trial))
                    );
                    if words_in(&text) > SENTENCE_WORDS {
                        continue;
                    }
                    lines.push(Line {
                        text,
                        told: vec![told(fragment, None)],
                    });
                    refs = trial;
                    done = true;
                    stated.push(slot.fact);
                    stated.extend(fragment.needs.iter().copied());
                    before = Some(slot.fact);
                    break;
                }
            }
            if done {
                break;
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

/// The words joining a clause or phrase to its host, by the host's role; never a second
/// "and" in a sentence that has one.
pub(super) fn connective(
    words: &Words,
    form: Form,
    host_role: Role,
    host: &str,
    rng: &mut Pcg64,
) -> Option<String> {
    let row = words
        .connectives
        .iter()
        .find(|c| c.form == form && c.host == Some(host_role))
        .or_else(|| {
            words
                .connectives
                .iter()
                .find(|c| c.form == form && c.host.is_none())
        })?;
    let fresh: Vec<&String> = row
        .words
        .iter()
        .filter(|w| !(host.contains(" and ") && w.contains("and")))
        .collect();
    let choice: Vec<&String> = if fresh.is_empty() {
        row.words.iter().collect()
    } else {
        fresh
    };
    if choice.is_empty() {
        return None;
    }
    Some(choice[rng.random_range(0..choice.len())].clone())
}

pub(super) fn capitalise(text: &str) -> String {
    crate::base::grammar::capitalize(text)
}

/// Joins without a space before a comma or a semicolon.
pub(super) fn tidy(text: &str) -> String {
    text.replace(" ,", ",")
        .replace(" ;", ";")
        .replace("  ", " ")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::telling::facts::{SkillKind, Weighed};
    use crate::telling::ledger::Pool;
    use crate::telling::samples;
    use crate::telling::words::{Cond, When};

    fn words() -> Words {
        let data = crate::testkit::data();
        crate::content::table::<Words>(&data).unwrap()
    }

    /// A fact of this key with details of the test's own.
    fn fact(key: Key) -> Fact {
        match key {
            Key::Blow => Fact::Blow {
                by: "the goblin's blow".into(),
                amount: 4,
                who: Some("goblin".into()),
                fall: false,
                bled: false,
            },
            Key::Numbers => Fact::Numbers(1),
            Key::Spent => Fact::Spent(vec![Pool::Stamina]),
            Key::Asleep => Fact::Asleep,
            Key::JustWoken => Fact::JustWoken,
            Key::Cornered => Fact::Cornered { free: 0 },
            Key::BadLuck => Fact::BadLuck { missed: 3, of: 4 },
            Key::NoEffect => Fact::NoEffect { hits: 3, damage: 2 },
            Key::OutOfReach => Fact::OutOfReach {
                skill: "Archery".into(),
            },
            Key::Fled => Fact::Fled,
            Key::OwnDoing => Fact::OwnDoing,
            Key::Depth => Fact::Depth {
                dungeon: "Caves".into(),
                floor: 2,
                deepest: false,
            },
            Key::Skill => Fact::Skill {
                name: "Archery".into(),
                level: 3,
                kind: SkillKind::Ranged,
            },
            Key::Hurt => Fact::Hurt { health: 5 },
            Key::Favoured => Fact::Favoured,
            Key::Worn => Fact::Worn {
                fights: 3,
                turns: 0,
            },
            Key::NoBigBlow => Fact::NoBigBlow,
            Key::Fresh => Fact::Fresh,
            Key::Quick => Fact::Quick,
            Key::Nearly => Fact::Nearly,
            Key::Stayed => Fact::Stayed { turns: 3 },
            Key::Beyond => Fact::Beyond,
            Key::WentDown => Fact::WentDown {
                dungeon: "Caves".into(),
            },
            Key::NotBack => Fact::NotBack,
            Key::Origin => Fact::Origin {
                name: "Wanderer".into(),
            },
            Key::Carried => Fact::Carried {
                item: "short bow".into(),
            },
            Key::Ago => Fact::Ago {
                gap: "years".into(),
            },
            Key::Hearsay => Fact::Hearsay,
            Key::Dwellers => Fact::Dwellers {
                family: "Rat".into(),
                band: crate::telling::Band::Several,
            },
            Key::Sleeping => Fact::Sleeping {
                family: "Rat".into(),
                band: crate::telling::Band::Few,
            },
            Key::Roaming => Fact::Roaming {
                family: "Rat".into(),
                band: crate::telling::Band::Few,
            },
            Key::New => Fact::New {
                family: "Rat".into(),
            },
            Key::Unknown => Fact::Unknown {
                family: "Rat".into(),
            },
            Key::Ground => Fact::Ground {
                what: "water".into(),
                band: crate::telling::Band::Few,
            },
        }
    }

    fn set(list: &[(Fact, u32)]) -> Facts {
        Facts(
            list.iter()
                .map(|(fact, weight)| Weighed {
                    fact: fact.clone(),
                    weight: *weight,
                })
                .collect(),
        )
    }

    /// A blow, and a fact for each condition of the angle's reading that asks for one.
    fn built_for(angle: &Angle) -> Vec<(Fact, u32)> {
        let mut list = vec![(fact(Key::Blow), 100)];
        for cond in &angle.reading {
            let add = match cond {
                Cond::Has(key) => Some(fact(*key)),
                Cond::Any(keys) => keys.first().map(|&key| fact(key)),
                Cond::Count(n) => Some(Fact::Numbers(*n)),
                Cond::Reaches => Some(fact(Key::Skill)),
                Cond::Not(_)
                | Cond::Unspent
                | Cond::Always(_)
                | Cond::Band(..)
                | Cond::Families(_)
                | Cond::Either(_) => None,
            };
            if let Some(add) = add
                && !list.iter().any(|(f, _)| f.key() == add.key())
            {
                list.push((add, 100));
            }
        }
        list
    }

    fn about() -> About {
        About {
            name: "Ana".into(),
            pronoun: Pronoun::She,
            dungeon: Some("the Caves".into()),
        }
    }

    fn told(telling: &Telling) -> Vec<Key> {
        telling.lines.iter().flat_map(Line::facts).collect()
    }

    #[test]
    fn a_telling_states_no_fact_outside_its_facts_and_keeps_the_limits() {
        let words = words();
        for sample in samples::all() {
            let given: Vec<Key> = sample.facts.0.iter().map(|w| w.fact.key()).collect();
            for seed in 0..100 {
                let telling = tell(
                    &words,
                    Occasion::Death,
                    &sample.about,
                    &sample.facts,
                    &Speaker::narrator(),
                    seed,
                );
                assert!(!telling.lines.is_empty(), "{}: told nothing", sample.name);
                assert!(telling.lines.len() <= SENTENCES, "{telling:?}");
                for key in told(&telling) {
                    assert!(
                        given.contains(&key),
                        "{}: told {key:?}: {telling:?}",
                        sample.name
                    );
                }
                for line in &telling.lines {
                    assert!(words_in(&line.text) <= SENTENCE_WORDS, "{}", line.text);
                    assert!(!line.text.contains(['{', '}', '!']), "{}", line.text);
                }
            }
        }
    }

    /// Every fragment id a telling used for the blow.
    fn blow_fragments(telling: &Telling) -> Vec<&str> {
        telling
            .lines
            .iter()
            .flat_map(|line| &line.told)
            .filter(|told| told.fact == Key::Blow)
            .map(|told| told.fragment.as_str())
            .collect()
    }

    #[test]
    fn a_bleeding_death_is_told_only_by_bled_fragments() {
        let words = words();
        let sample = samples::bleeder();
        let bled: Vec<&str> = words
            .of(Key::Blow)
            .iter()
            .filter(|f| f.when.contains(&When::Bled))
            .map(|f| f.id.as_str())
            .collect();
        assert!(!bled.is_empty());
        for seed in 0..200 {
            let telling = tell(
                &words,
                Occasion::Death,
                &sample.about,
                &sample.facts,
                &Speaker::narrator(),
                seed,
            );
            for id in blow_fragments(&telling) {
                assert!(bled.contains(&id), "{id} told a bleed: {telling:?}");
            }
        }
    }

    #[test]
    fn no_telling_of_any_sample_says_did_for() {
        let words = words();
        for sample in samples::all() {
            for seed in 0..200 {
                let telling = tell(
                    &words,
                    Occasion::Death,
                    &sample.about,
                    &sample.facts,
                    &Speaker::narrator(),
                    seed,
                );
                for line in &telling.lines {
                    assert!(!line.text.contains("did for"), "{}", line.text);
                }
            }
        }
    }

    #[test]
    fn plain_alone_fires_on_a_bare_death() {
        let words = words();
        let names: Vec<&str> = candidates(&words, Occasion::Death, &samples::bare().facts)
            .iter()
            .map(|(angle, _)| angle.name.as_str())
            .collect();
        assert_eq!(names, ["plain"]);
    }

    #[test]
    fn a_fallback_angle_steps_aside_when_another_fits() {
        let words = words();
        let names: Vec<&str> = candidates(&words, Occasion::Death, &samples::tired_archer().facts)
            .iter()
            .map(|(angle, _)| angle.name.as_str())
            .collect();
        assert!(!names.is_empty());
        assert!(!names.contains(&"plain"), "{names:?}");
    }

    #[test]
    fn each_angle_fits_a_set_built_for_it_and_never_one_that_fails_its_reading() {
        let words = words();
        let fits = |facts: &Facts, of: &Angle| {
            candidates(&words, of.occasion, facts)
                .iter()
                .any(|(angle, _)| angle.name == of.name)
        };
        for angle in words
            .angles
            .iter()
            .filter(|a| a.occasion != Occasion::Arrival)
        {
            let list = built_for(angle);
            assert!(fits(&set(&list), angle), "{} on {list:?}", angle.name);
            for cond in &angle.reading {
                let mut failing = list.clone();
                match cond {
                    Cond::Has(key) => failing.retain(|(f, _)| f.key() != *key),
                    Cond::Any(keys) => failing.retain(|(f, _)| !keys.contains(&f.key())),
                    Cond::Count(_) => failing.retain(|(f, _)| f.key() != Key::Numbers),
                    Cond::Reaches => failing.retain(|(f, _)| f.key() != Key::Skill),
                    Cond::Not(key) => failing.push((fact(*key), 100)),
                    Cond::Unspent => failing.push((Fact::Spent(vec![Pool::Arrows]), 100)),
                    Cond::Always(_) | Cond::Band(..) | Cond::Families(_) | Cond::Either(_) => {
                        continue;
                    }
                }
                assert!(
                    !fits(&set(&failing), angle),
                    "{} fits without {cond:?}",
                    angle.name
                );
            }
        }
    }

    #[test]
    fn a_never_fact_is_never_told() {
        let words = words();
        for angle in words
            .angles
            .iter()
            .filter(|a| a.occasion != Occasion::Arrival)
        {
            for shun in angle.shuns.iter().filter(|shun| shun.never) {
                let mut list = built_for(angle);
                list.push((fact(shun.fact), 100));
                let facts = set(&list);
                for seed in 0..50 {
                    let telling = tell_as(&words, angle, &about(), &facts, seed);
                    assert!(!told(&telling).contains(&shun.fact), "{telling:?}");
                }
            }
        }
    }

    #[test]
    fn a_shunned_fact_is_told_only_as_an_aside_and_only_when_it_scores_50() {
        let words = words();
        let mut ever = false;
        for angle in words
            .angles
            .iter()
            .filter(|a| a.occasion != Occasion::Arrival)
        {
            let shunned: Vec<Key> = Key::ALL
                .into_iter()
                .filter(|&key| angle.shuns(key) == Some(false))
                .filter(|&key| !built_for(angle).iter().any(|(f, _)| f.key() == key))
                .collect();
            for key in shunned {
                // `SHUNNED` off a weight: one under `TOLD`, then `TOLD`.
                for weight in [TOLD + SHUNNED - 1, TOLD + SHUNNED] {
                    let mut list = built_for(angle);
                    list.push((fact(key), u32::try_from(weight).unwrap()));
                    let facts = set(&list);
                    for seed in 0..20 {
                        let telling = tell_as(&words, angle, &about(), &facts, seed);
                        let as_told = telling
                            .lines
                            .iter()
                            .flat_map(|line| &line.told)
                            .find(|t| t.fact == key || t.also.contains(&key));
                        let Some(as_told) = as_told else { continue };
                        assert!(weight >= TOLD + SHUNNED, "{} told {key:?}", angle.name);
                        assert_eq!(as_told.fact, key, "{telling:?}");
                        assert_eq!(as_told.role, Role::Aside, "{telling:?}");
                        assert!(as_told.joined.is_some(), "{telling:?}");
                        ever = true;
                    }
                }
            }
        }
        assert!(ever, "no shunned fact was ever told");
    }

    #[test]
    fn ironic_tells_the_tired_archer_from_the_skill_and_leaves_out_the_depth() {
        let words = words();
        let sample = samples::tired_archer();
        let angle = words.angle(Occasion::Death, "ironic").unwrap();
        for seed in 0..50 {
            let telling = tell_as(&words, angle, &sample.about, &sample.facts, seed);
            assert_eq!(telling.lines[0].told[0].fact, Key::Skill, "{telling:?}");
            assert!(!told(&telling).contains(&Key::Depth), "{telling:?}");
        }
    }

    #[test]
    fn ironic_tells_the_lineages_deepest_floor_as_an_aside() {
        let words = words();
        // The archer's facts with the fight a little in her favour only, so that nothing
        // lighter than the deepest floor (50 after the shun) crowds it out.
        let mut sample = samples::tired_archer();
        sample.facts.0.retain(|w| {
            matches!(
                w.fact.key(),
                Key::Skill
                    | Key::Blow
                    | Key::Numbers
                    | Key::OutOfReach
                    | Key::Favoured
                    | Key::Depth
            )
        });
        for weighed in &mut sample.facts.0 {
            match &mut weighed.fact {
                Fact::Depth { deepest, .. } => {
                    *deepest = true;
                    weighed.weight = crate::telling::facts::DEEPEST;
                }
                Fact::OutOfReach { .. } | Fact::Favoured => weighed.weight = 45,
                _ => {}
            }
        }
        let angle = words.angle(Occasion::Death, "ironic").unwrap();
        let mut ever = false;
        for seed in 0..200 {
            let telling = tell_as(&words, angle, &sample.about, &sample.facts, seed);
            for as_told in telling.lines.iter().flat_map(|line| &line.told) {
                if as_told.fact == Key::Depth {
                    assert_eq!(as_told.role, Role::Aside, "{telling:?}");
                    assert!(as_told.joined.is_some(), "{telling:?}");
                    ever = true;
                }
            }
            assert_eq!(telling.lines[0].told[0].fact, Key::Skill, "{telling:?}");
        }
        assert!(ever, "the deepest floor was never told");
    }

    #[test]
    fn a_fall_is_told_as_something_the_character_did() {
        let words = words();
        let sample = samples::faller();
        for (angle, _) in candidates(&words, Occasion::Death, &sample.facts) {
            for seed in 0..50 {
                let telling = tell_as(&words, angle, &sample.about, &sample.facts, seed);
                let text = telling.text();
                assert!(!text.contains("fall into"), "{text}");
                if telling.lines.len() == 1 {
                    assert!(text.contains(&sample.about.name), "{text}");
                }
                assert!(!told(&telling).contains(&Key::Skill), "{text}");
            }
        }
    }

    #[test]
    fn slow_decline_opens_on_the_condition_and_names_no_skill() {
        let words = words();
        let sample = samples::tired_archer();
        let angle = words.angle(Occasion::Death, "slow-decline").unwrap();
        for seed in 0..50 {
            let telling = tell_as(&words, angle, &sample.about, &sample.facts, seed);
            let first = telling.lines[0].told[0].fact;
            assert!(matches!(first, Key::Spent | Key::Hurt), "{telling:?}");
            let named = told(&telling);
            assert!(!named.contains(&Key::Skill), "{telling:?}");
            assert!(!named.contains(&Key::OutOfReach), "{telling:?}");
        }
    }

    #[test]
    fn the_owners_examples_are_reachable_word_for_word() {
        let words = words();
        let sample = samples::tired_archer();
        for (angle, text) in [
            (
                "slow-decline",
                "Ana had been tired since well before the third floor of the Caves. Tired is \
                 how two goblins happen. One of them landed the blow.",
            ),
            (
                "ironic",
                "Ana could put an arrow wherever she liked. The goblin that killed her was \
                 close enough to touch. There had been two of them, and she had been tired a \
                 while.",
            ),
        ] {
            let angle = words.angle(Occasion::Death, angle).unwrap();
            let found = (0..20_000).any(|seed| {
                tell_as(&words, angle, &sample.about, &sample.facts, seed).text() == text
            });
            assert!(found, "not reached: {text}");
        }
    }

    #[test]
    fn the_same_seed_tells_the_same() {
        let words = words();
        let sample = samples::rich();
        for seed in 0..20 {
            let speaker = Speaker::narrator();
            assert_eq!(
                tell(
                    &words,
                    Occasion::Death,
                    &sample.about,
                    &sample.facts,
                    &speaker,
                    seed
                ),
                tell(
                    &words,
                    Occasion::Death,
                    &sample.about,
                    &sample.facts,
                    &speaker,
                    seed
                )
            );
        }
    }

    /// Decisions, Ornaments are budgeted: at most one a telling, about one in five, and none
    /// twice inside the bar.
    #[test]
    fn ornaments_are_one_a_telling_and_never_twice_inside_the_bar() {
        let words = words();
        let sample = samples::rich();
        let mut speaker = Speaker::narrator();
        let mut carried: Vec<Option<String>> = Vec::new();
        for seed in 0..500 {
            let telling = tell(
                &words,
                Occasion::Death,
                &sample.about,
                &sample.facts,
                &speaker,
                seed,
            );
            let text = telling.text();
            let said: Vec<&str> = words
                .ornaments
                .iter()
                .filter(|o| text.contains(o.text.trim_start_matches(", ")))
                .map(|o| o.id.as_str())
                .collect();
            assert_eq!(
                said.len(),
                usize::from(telling.ornament.is_some()),
                "{text}"
            );
            if let Some(id) = &telling.ornament {
                assert_eq!(said, [id.as_str()], "{text}");
                let window = carried.len().saturating_sub(BAR);
                assert!(
                    !carried[window..].contains(&Some(id.clone())),
                    "seed {seed}: {id} inside its bar"
                );
            }
            assert!(telling.lines.len() <= SENTENCES, "{text}");
            carried.push(telling.ornament.clone());
            speaker.used(&telling);
        }
        let taken = carried.iter().flatten().count();
        assert!(
            (50..=200).contains(&taken),
            "{taken} of 500 carried an ornament"
        );
    }

    fn person(words: &Words, state: State) -> Speaker {
        let mut speaker = Speaker::person(&words.tempers[0].name, Know::All, Vec::new());
        speaker.state = state;
        speaker
    }

    /// Decisions, Disfluency: a steady speaker never stumbles, and `say` for them is `tell`.
    #[test]
    fn a_steady_speaker_never_stumbles() {
        let words = words();
        let sample = samples::rich();
        let speaker = person(&words, State::Steady);
        for seed in 0..500 {
            let args = (&sample.about, &sample.facts, &speaker, seed);
            let said = say(&words, Occasion::Death, args.0, args.1, args.2, args.3);
            let told = tell(&words, Occasion::Death, args.0, args.1, args.2, args.3);
            assert_eq!(said.stumble, None);
            assert_eq!(said, told);
        }
    }

    /// Decisions, Disfluency: the narrator and written text never stumble, whatever the state.
    #[test]
    fn the_narrator_and_tell_never_stumble() {
        let words = words();
        let sample = samples::rich();
        let mut narrator = Speaker::narrator();
        narrator.state = State::Shaken;
        let shaken = person(&words, State::Shaken);
        for seed in 0..500 {
            let said = say(
                &words,
                Occasion::Death,
                &sample.about,
                &sample.facts,
                &narrator,
                seed,
            );
            assert_eq!(said.stumble, None);
            let written = tell(
                &words,
                Occasion::Death,
                &sample.about,
                &sample.facts,
                &shaken,
                seed,
            );
            assert_eq!(written.stumble, None);
        }
    }

    /// Decisions, Disfluency: about one telling in three of a shaken speaker stumbles, never
    /// twice, the words under it are the written telling's, and a self-correction ends on the
    /// number a fact the speaker knows holds.
    #[test]
    fn a_shaken_speaker_stumbles_once_at_most_and_never_falsely() {
        let words = words();
        let sample = samples::rich();
        let mut stumbled = [0, 0, 0];
        for state in [State::Shaken, State::Grieving, State::Failing] {
            let speaker = person(&words, state);
            for seed in 0..500 {
                let args = (&sample.about, &sample.facts, &speaker, seed);
                let said = say(&words, Occasion::Death, args.0, args.1, args.2, args.3);
                let told = tell(&words, Occasion::Death, args.0, args.1, args.2, args.3);
                let text = said.text();
                assert_eq!(said.skeleton(), told.skeleton(), "{text}");
                assert!(said.lines.len() <= SENTENCES, "{text}");
                assert!(text.matches(", no, ").count() <= 1, "{text}");
                assert!(text.matches("...").count() <= 1, "{text}");
                match said.stumble {
                    None => assert_eq!(text, told.text()),
                    Some(Stumble::Corrected(key)) => {
                        stumbled[0] += 1;
                        let n = speaker
                            .know
                            .filter(&sample.facts)
                            .of(key)
                            .and_then(|weighed| counted(&weighed.fact))
                            .expect("a corrected fact states a number the speaker knows");
                        assert!(
                            text.contains(&format!(", no, {}", number(n))),
                            "{text} should end on {n}"
                        );
                        assert_eq!(text.matches(", no, ").count(), 1, "{text}");
                    }
                    Some(Stumble::Trailed) => {
                        stumbled[1] += 1;
                        assert!(text.contains("..."), "{text}");
                    }
                    Some(Stumble::Repeated) => stumbled[2] += 1,
                }
            }
        }
        let total: u32 = stumbled.iter().sum();
        assert!(
            (350..=650).contains(&total),
            "{total} of 1500 stumbled ({stumbled:?})"
        );
        assert!(stumbled.iter().all(|&n| n > 0), "{stumbled:?}");
    }

    /// Decisions, Variety is measured: without ornaments, over a rich fact set.
    #[test]
    fn variety_holds_without_ornaments() {
        let words = words();
        let sample = samples::rich();
        let mut speaker = Speaker::narrator();
        let mut shapes: BTreeMap<String, usize> = BTreeMap::new();
        let mut last = String::new();
        for seed in 0..200 {
            let telling = tell(
                &words,
                Occasion::Death,
                &sample.about,
                &sample.facts,
                &speaker,
                seed,
            );
            speaker.used(&telling);
            *shapes.entry(telling.skeleton()).or_default() += 1;
            assert_ne!(telling.text(), last, "seed {seed} told the same twice");
            last = telling.text();
        }
        assert!(
            shapes.len() >= 12,
            "{} skeletons: {shapes:#?}",
            shapes.len()
        );
        let most = shapes.values().max().copied().unwrap_or(0);
        assert!(most * 4 <= 200, "one skeleton {most} of 200: {shapes:#?}");
    }
}
