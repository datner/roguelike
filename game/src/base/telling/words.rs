//! The content of telling (docs/plans/telling.md, Decisions): angles (`angles.ron`), the
//! fragments that word each fact in each role (`fragments/<Key>.ron`), the connectives that
//! join a clause to its sentence (`connectives.ron`) and which fact can cause which
//! (`causes.ron`), all under `data/telling/`, checked when they load.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;

use super::facts::{Band, Fact, Facts, Key, SkillKind};
use super::ledger::Pool;
use super::tell::State;
use super::traces::Traces;
use crate::base::blueprint::BlueprintError;
use crate::content::{Content, Source, Table, optional, required};

/// The attitude an angle or a fragment has; an angle leans to fragments of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Tone {
    Wry,
    Flat,
    Gentle,
    Hard,
}

/// The job a fact does in a telling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Role {
    /// A sentence of its own; the lead's.
    Headline,
    /// Told as what the sentence before it led to (`causes.ron`).
    Cause,
    /// Hung on the sentence before it.
    Aside,
    /// Sets up a contrast with what follows.
    Turn,
    /// The last short sentence.
    Close,
}

/// How a fragment stands in a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Form {
    /// Stands alone.
    Sentence,
    /// Has its own subject; joins with a connective, or stands alone when a join would run long.
    Clause,
    /// Hangs on the sentence with no subject of its own ("since well before the third
    /// floor"); never stands alone.
    Phrase,
}

/// One condition of an angle's `reading`. A met condition has a strength, 0 to 100.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub enum Cond {
    /// The fact is there: its weight.
    Has(Key),
    /// The fact is absent: 100.
    Not(Key),
    /// Any of these is there: the heaviest's weight.
    Any(Vec<Key>),
    /// `Numbers` of at least n: its weight.
    Count(u32),
    /// The best skill works from afar: 100.
    Reaches,
    /// The pool the best skill draws on (arrows, mana) is not `Spent`: 100.
    Unspent,
    /// Always, at this strength.
    Always(u32),
    /// A fact of this key counts this many: 100.
    Band(Key, Band),
    /// At least this many families are on the floor: 100.
    Families(u32),
    /// Any of these holds: the strongest.
    Either(Vec<Cond>),
}

impl Cond {
    /// Its strength over these facts, or `None` when it fails. A key that several facts share
    /// (a floor's families) gives the heaviest's weight.
    fn strength(&self, facts: &Facts) -> Option<u32> {
        self.strength_at(facts, 0)
    }

    fn strength_at(&self, facts: &Facts, depth: usize) -> Option<u32> {
        if depth > crate::MAX_DEPTH {
            return None;
        }
        let weight = |key| {
            facts
                .0
                .iter()
                .take(crate::MAX_ITERATIONS)
                .filter(|weighed| weighed.fact.key() == key)
                .map(|weighed| weighed.weight)
                .max()
        };
        match self {
            Self::Has(key) => weight(*key),
            Self::Not(key) => weight(*key).is_none().then_some(100),
            Self::Any(keys) => keys
                .iter()
                .take(crate::MAX_ITERATIONS)
                .filter_map(|&key| weight(key))
                .max(),
            Self::Count(least) => facts
                .find(|fact| matches!(fact, Fact::Numbers(n) if n >= least))
                .map(|weighed| weighed.weight),
            Self::Reaches => facts
                .has(|fact| matches!(fact, Fact::Skill { kind, .. } if kind.reaches()))
                .then_some(100),
            Self::Unspent => {
                let pool = match skill_kind(facts) {
                    Some(SkillKind::Ranged) => Some(Pool::Arrows),
                    Some(SkillKind::Spell) => Some(Pool::Mana),
                    _ => None,
                };
                let spent = pool.is_some_and(|pool| spent(facts, pool));
                (!spent).then_some(100)
            }
            Self::Always(strength) => Some(*strength),
            Self::Band(key, band) => facts
                .has(|fact| fact.key() == *key && fact.band() == Some(*band))
                .then_some(100),
            Self::Families(least) => {
                let mut families: Vec<&str> = facts
                    .0
                    .iter()
                    .take(crate::MAX_ITERATIONS)
                    .filter_map(|w| w.fact.family())
                    .collect();
                families.sort_unstable();
                families.dedup();
                (u32::try_from(families.len()).unwrap_or(u32::MAX) >= *least).then_some(100)
            }
            Self::Either(conds) => conds
                .iter()
                .take(crate::MAX_ITERATIONS)
                .filter_map(|cond| cond.strength_at(facts, depth + 1))
                .max(),
        }
    }
}

/// What a telling is told for: an angle is a candidate only for its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Occasion {
    /// A death's account, in the narrator's voice.
    Death,
    /// A ruin's epitaph, in a person's at camp.
    Ruin,
    /// A floor's traces, as the visitor arriving notices them.
    Arrival,
    /// A life's line after its account: what the account left out, in the narrator's voice.
    Life,
    /// A life's remains where it fell below (`remains.rs`), in the narrator's voice.
    Remains,
    /// How the camp stands as the player comes home, in the innkeeper's voice (`keeper.rs`).
    Homecoming,
    /// What she says of her box: taken in, handed over or refused (`prosperity::deposit`).
    Box,
    /// The last life as the inn heard it, in her voice, to the one who comes after.
    Fallen,
}

fn skill_kind(facts: &Facts) -> Option<SkillKind> {
    facts.0.iter().find_map(|weighed| match &weighed.fact {
        Fact::Skill { kind, .. } => Some(*kind),
        _ => None,
    })
}

fn spent(facts: &Facts, pool: Pool) -> bool {
    facts.has(|fact| matches!(fact, Fact::Spent(pools) if pools.contains(&pool)))
}

/// Where a wanted fact goes in the layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Place {
    First,
    Early,
    Late,
    Last,
}

/// A fact an angle would like told: the first of `facts` present, at `place`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Want {
    pub facts: Vec<Key>,
    pub place: Place,
    #[serde(default)]
    pub role: Option<Role>,
}

/// A fact an angle tries to leave out; `never` when telling it would contradict the angle.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Shun {
    pub fact: Key,
    #[serde(default)]
    pub never: bool,
}

/// A reading of a whole death (docs/plans/telling.md, An angle is a reading).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Angle {
    pub name: String,
    /// Unique among its occasion's angles.
    pub occasion: Occasion,
    pub tone: Tone,
    pub reading: Vec<Cond>,
    pub wants: Vec<Want>,
    #[serde(default)]
    pub shuns: Vec<Shun>,
    /// Shuns everything it does not want (`plain`).
    #[serde(default)]
    pub alone: bool,
    /// A candidate only when no other angle of its occasion fits (`plain`): a death with a
    /// reading is told from it, not as nothing much.
    #[serde(default)]
    pub fallback: bool,
    /// The most sentences it tells (a clause or phrase hangs on one, so is none); a life's line
    /// is one.
    #[serde(default = "sentences")]
    pub sentences: usize,
}

fn sentences() -> usize {
    super::tell::SENTENCES
}

impl Angle {
    /// The weakest of its conditions' strengths, or `None` when one fails.
    #[must_use]
    pub fn fit(&self, facts: &Facts) -> Option<u32> {
        self.reading
            .iter()
            .map(|cond| cond.strength(facts))
            .try_fold(100, |fit, strength| {
                strength.map(|strength| fit.min(strength))
            })
    }

    /// The want this fact answers among these facts: one whose first present fact it is.
    #[must_use]
    pub fn want(&self, key: Key, facts: &Facts) -> Option<&Want> {
        self.wants
            .iter()
            .find(|want| want.facts.iter().find(|&&k| facts.of(k).is_some()) == Some(&key))
    }

    /// A want that lists the fact, present or not.
    #[must_use]
    pub fn wants(&self, key: Key) -> Option<&Want> {
        self.wants.iter().find(|want| want.facts.contains(&key))
    }

    /// Whether it shuns the fact, and whether never to tell it.
    #[must_use]
    pub fn shuns(&self, key: Key) -> Option<bool> {
        match self.shuns.iter().find(|shun| shun.fact == key) {
            Some(shun) => Some(shun.never),
            None if self.alone && self.wants(key).is_none() => Some(false),
            None => None,
        }
    }

    /// Whether the fact is never to be told under it.
    #[must_use]
    pub fn never(&self, key: Key) -> bool {
        self.shuns(key) == Some(true)
    }
}

/// A condition on the facts for a fragment to be used: one that reads a detail of a fact.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub enum When {
    /// The best skill is of this kind.
    Kind(SkillKind),
    /// The best skill is one of these, by name.
    Skill(Vec<String>),
    /// This pool is among the `Spent`.
    Pool(Pool),
    /// A creature struck the blow.
    Creature,
    /// No creature struck it: terrain, bleeding, their own doing.
    Thing,
    /// `Numbers` is exactly this many beyond the first.
    Count(u32),
    /// `Numbers` is at least this many beyond the first.
    Many(u32),
    /// The blow was a fall into a chasm.
    Fall,
    /// It was not.
    NotFall,
    /// The blow was a bleed: the effect's tick killed them.
    Bled,
    /// It was not.
    NotBled,
    /// The floor is the deepest the lineage has reached.
    Deepest,
}

impl When {
    fn holds(&self, facts: &Facts) -> bool {
        let numbers = facts.0.iter().find_map(|weighed| match weighed.fact {
            Fact::Numbers(n) => Some(n),
            _ => None,
        });
        match self {
            Self::Kind(kind) => skill_kind(facts) == Some(*kind),
            Self::Skill(names) => {
                facts.has(|fact| matches!(fact, Fact::Skill { name, .. } if names.contains(name)))
            }
            Self::Pool(pool) => spent(facts, *pool),
            Self::Creature => facts.has(|fact| matches!(fact, Fact::Blow { who: Some(_), .. })),
            Self::Thing => facts.has(|fact| matches!(fact, Fact::Blow { who: None, .. })),
            Self::Fall => facts.has(|fact| matches!(fact, Fact::Blow { fall: true, .. })),
            Self::NotFall => !facts.has(|fact| matches!(fact, Fact::Blow { fall: true, .. })),
            Self::Bled => facts.has(|fact| matches!(fact, Fact::Blow { bled: true, .. })),
            Self::NotBled => !facts.has(|fact| matches!(fact, Fact::Blow { bled: true, .. })),
            Self::Count(n) => numbers == Some(*n),
            Self::Many(n) => numbers.is_some_and(|numbers| numbers >= *n),
            Self::Deepest => facts.has(|fact| matches!(fact, Fact::Depth { deepest: true, .. })),
        }
    }
}

/// What a clause or phrase hangs on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub enum On {
    /// One fragment, by id.
    Id(String),
    /// Every fragment of this fact in this role, so a new one is hung on without editing
    /// the clause.
    Of(Key, Role),
}

impl On {
    /// Whether the fragment told last in a sentence is one it hangs on.
    #[must_use]
    pub fn holds(&self, told: &crate::base::telling::Told) -> bool {
        match self {
            Self::Id(id) => *id == told.fragment,
            Self::Of(key, role) => told.fact == *key && told.role == *role,
        }
    }
}

/// The wording of one fact in one role. Its slots (`{who}`, `{killer}`…) are filled by the
/// realiser; each slot that reads a fact belongs to a fact the fragment names.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Fragment {
    /// How a struck line is struck: `scripts/tell.sh` prints it beside the line.
    pub id: String,
    pub role: Role,
    pub form: Form,
    pub tone: Tone,
    pub text: String,
    #[serde(default)]
    pub when: Vec<When>,
    /// Other facts it states, which must be among the facts.
    #[serde(default)]
    pub needs: Vec<Key>,
    /// Used only right after a sentence about one of these facts, which it leans on.
    #[serde(default)]
    pub after: Vec<Key>,
    /// A clause or phrase that reads right only on certain sentences hangs only on these
    /// fragments (by id).
    #[serde(default)]
    pub on: Vec<On>,
    /// In a person's words, not the narrator's: only a person says it, and a person says
    /// it before the narrator's words for the same (fact, role).
    #[serde(default)]
    pub person: bool,
    /// The tempers (`tempers.ron`) that lean to it; any person may still say it.
    #[serde(default)]
    pub tempers: Vec<String>,
}

impl Fragment {
    /// Whether it can word its fact here: its conditions hold, what it needs is there, and
    /// it leans on the sentence before it if it must.
    #[must_use]
    pub fn fits(&self, facts: &Facts, before: Option<Key>) -> bool {
        self.when.iter().all(|when| when.holds(facts))
            && self.needs.iter().all(|&key| facts.of(key).is_some())
            && (self.after.is_empty() || before.is_some_and(|key| self.after.contains(&key)))
    }
}

/// A signature phrase of a voice ("It happens."): tied to no fact, it closes a telling whose
/// last sentence does one of its `closes` jobs. A telling carries at most one, and one just
/// used is barred for a while (`tell::BAR`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Ornament {
    pub id: String,
    /// A `Sentence` stands after the last one (when the telling has room); a `Phrase` hangs on
    /// it and brings its own comma.
    pub form: Form,
    pub text: String,
    /// The roles of the last sentence it may close.
    pub closes: Vec<Role>,
}

/// The words that join a clause or phrase to the sentence it hangs on, by the host's role.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Connective {
    /// The role of the sentence it hangs on; `None` for any.
    #[serde(default)]
    pub host: Option<Role>,
    pub form: Form,
    pub words: Vec<String>,
}

/// A way a failing voice trails off (`stumbles.ron`): a sentence that stops short.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Trail {
    pub id: String,
    pub text: String,
    /// The states of speaker that may say it; none listed, any that is not steady.
    #[serde(default)]
    pub states: Vec<State>,
}

/// What a speaker who is not steady stumbles with (`stumbles.ron`; docs/plans/telling.md,
/// Disfluency). The self-correction needs no words: it re-says a number the speaker knows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Stumbles {
    /// Sentences that trail off, said after the telling's last.
    pub trails: Vec<Trail>,
    /// Words a speaker says twice for weight ("alone, alone"), when the telling has one.
    pub weights: Vec<String>,
}

/// How a kind of person tells (`tempers.ron`): how much more or less they lean to each angle,
/// and the tics a person of the temper may have.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Temper {
    pub name: String,
    /// Angle weights in percent of its fit; an angle not listed is 100.
    #[serde(default)]
    pub angles: Vec<(String, u32)>,
    /// Signature phrases, worded and budgeted as ornaments are; a person has up to
    /// `tell::TICS` of them.
    #[serde(default)]
    pub tics: Vec<Ornament>,
}

impl Temper {
    /// Its weight for an angle, in percent.
    #[must_use]
    pub fn weight(&self, angle: &str) -> u32 {
        self.angles
            .iter()
            .find(|(name, _)| name == angle)
            .map_or(100, |&(_, weight)| weight)
    }
}

/// All of telling's content.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    pub angles: Vec<Angle>,
    /// By fact, in the order they were written.
    pub fragments: Vec<(Key, Vec<Fragment>)>,
    pub connectives: Vec<Connective>,
    /// (cause, effect): a fact told right after `cause` may be told as its result.
    pub causes: Vec<(Key, Key)>,
    /// The signature phrases a voice may close a telling with (`ornaments.ron`).
    pub ornaments: Vec<Ornament>,
    /// The kinds of person who tell (`tempers.ron`); none, and no person tells anything.
    pub tempers: Vec<Temper>,
    /// How a speaker who is not steady stumbles (`stumbles.ron`).
    pub stumbles: Stumbles,
    /// What a visitor notices of each family on arriving at a floor (`traces/`).
    pub traces: Traces,
    /// How each skill is told (`skills.ron`); a skill with no entry is never named.
    pub skills: Vec<SkillWords>,
}

/// A skill in words of its own: a telling concern, not a field of the skill.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SkillWords {
    /// The skill's name in `data/skills.ron`.
    pub name: String,
    /// What doing it is, after "good at": "swinging a club".
    pub at: String,
    /// The thing, after "handy with": "a club".
    pub with: String,
}

/// The slots a fragment's text may hold, and the fact each one reads (`None`: the
/// character, who is always there).
const SLOTS: [(&str, Option<Key>); 25] = [
    ("struggling", Some(Key::Struggling)),
    ("shuttered", Some(Key::Shuttered)),
    ("went", Some(Key::WentDown)),
    ("origin", Some(Key::Origin)),
    ("carried", Some(Key::Carried)),
    ("ago", Some(Key::Ago)),
    ("who", None),
    ("whom", None),
    ("whose", None),
    ("they", None),
    ("them", None),
    ("their", None),
    ("themselves", None),
    ("was", None),
    ("killer", Some(Key::Blow)),
    ("the_killer", Some(Key::Blow)),
    ("by", Some(Key::Blow)),
    ("count", Some(Key::Numbers)),
    ("foes", Some(Key::Numbers)),
    ("floor", Some(Key::Depth)),
    ("dungeon", Some(Key::Depth)),
    ("skill_at", Some(Key::Skill)),
    ("skill_with", Some(Key::Skill)),
    ("missed", Some(Key::BadLuck)),
    ("hits", Some(Key::NoEffect)),
];

/// The slot names in a text, in order.
pub(crate) fn slots(text: &str) -> Vec<&str> {
    text.split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}').map(|(slot, _)| slot))
        .collect()
}

/// The fact a slot reads, or `Err` for a slot that does not exist.
pub(crate) fn slot_fact(slot: &str) -> Result<Option<Key>, ()> {
    SLOTS
        .iter()
        .find(|(name, _)| *name == slot)
        .map(|&(_, key)| key)
        .ok_or(())
}

/// The fragments that word each (fact, role) an angle asks for. Fewer than this and the
/// same words come back too often.
pub const AT_LEAST: usize = 3;

impl Words {
    /// Loads `data/telling/` and checks it, without the rest of the content:
    /// for tools that only tell.
    pub fn load(data: &Path) -> Result<Self, BlueprintError> {
        let mut loader = crate::content::Loader::new();
        loader
            .register::<crate::damage_type::DamageTypeTable>()
            .register::<Self>()
            .want::<Self>();
        let got = loader.load(&crate::content::Dir::new(data))?;
        got.require::<Self>().cloned()
    }

    /// Reads `telling/` and checks it; content without `telling/angles.ron`
    /// has no words.
    fn from_source(src: &dyn Source) -> Result<Self, BlueprintError> {
        let Some(angles) = optional(src, "telling/angles.ron")? else {
            return Ok(Self::default());
        };
        let connectives = required(src, "telling/connectives.ron")?;
        let causes = required(src, "telling/causes.ron")?;
        let ornaments = required(src, "telling/ornaments.ron")?;
        let tempers = optional(src, "telling/tempers.ron")?.unwrap_or_default();
        let stumbles = optional(src, "telling/stumbles.ron")?.unwrap_or_default();
        let skills = optional(src, "telling/skills.ron")?.unwrap_or_default();
        let mut fragments = Vec::new();
        for key in Key::ALL {
            if let Some(list) = optional(src, &format!("telling/fragments/{key:?}.ron"))? {
                fragments.push((key, list));
            }
        }
        let words = Self {
            angles,
            fragments,
            connectives,
            causes,
            ornaments,
            tempers,
            stumbles,
            traces: Traces::from_source(src)?,
            skills,
        };
        words.check().map_err(BlueprintError::BadTelling)?;
        Ok(words)
    }

    #[must_use]
    pub fn temper(&self, name: &str) -> Option<&Temper> {
        self.tempers.iter().find(|temper| temper.name == name)
    }

    /// The fragments of a fact.
    #[must_use]
    pub fn of(&self, key: Key) -> &[Fragment] {
        self.fragments
            .iter()
            .find(|(of, _)| *of == key)
            .map_or(&[], |(_, fragments)| fragments.as_slice())
    }

    /// The words a skill is told in, if it has any.
    #[must_use]
    pub fn skill(&self, name: &str) -> Option<&SkillWords> {
        self.skills.iter().find(|skill| skill.name == name)
    }

    /// Whether the fragment can word its fact here: it fits, and if it names the best skill,
    /// that skill has words of its own.
    #[must_use]
    pub fn can_word(&self, fragment: &Fragment, facts: &Facts, before: Option<Key>) -> bool {
        if !fragment.fits(facts, before) {
            return false;
        }
        let names_skill = slots(&fragment.text)
            .iter()
            .any(|slot| matches!(*slot, "skill_at" | "skill_with"));
        !names_skill
            || facts.0.iter().any(|weighed| match &weighed.fact {
                Fact::Skill { name, .. } => self.skill(name).is_some(),
                _ => false,
            })
    }

    #[must_use]
    pub fn angle(&self, occasion: Occasion, name: &str) -> Option<&Angle> {
        self.angles
            .iter()
            .find(|angle| angle.occasion == occasion && angle.name == name)
    }

    /// The (fact, role) pairs an angle asks wording for: each want's facts, in the want's role,
    /// or the lead's headline, or a close when it goes last.
    pub(crate) fn asks(angle: &Angle) -> impl Iterator<Item = (Key, Role)> + '_ {
        angle.wants.iter().enumerate().flat_map(|(index, want)| {
            let role = want.role.unwrap_or(match want.place {
                _ if index == 0 => Role::Headline,
                Place::Last => Role::Close,
                _ => Role::Headline,
            });
            want.facts.iter().map(move |&key| (key, role))
        })
    }

    pub(super) fn check(&self) -> Result<(), String> {
        let mut names = BTreeSet::new();
        for angle in &self.angles {
            if !names.insert((angle.occasion, angle.name.as_str())) {
                return Err(format!("angle {:?} twice", angle.name));
            }
            if angle.wants.is_empty() {
                return Err(format!("angle {:?} wants nothing", angle.name));
            }
            if angle.occasion == Occasion::Arrival {
                self.traces.check_angle(angle)?;
                continue;
            }
            {
                for (key, role) in Self::asks(angle) {
                    let count = self.of(key).iter().filter(|f| f.role == role).count();
                    // Open to any facts, whether the blow was a fall, a bleed or a strike: one
                    // of each.
                    let open_to = |kinds: &[When]| {
                        self.of(key).iter().any(|f| {
                            f.role == role
                                && f.after.is_empty()
                                && f.when.iter().all(|when| kinds.contains(when))
                        })
                    };
                    let open = open_to(&[When::Fall])
                        && open_to(&[When::NotFall, When::NotBled])
                        && open_to(&[When::Bled]);
                    if count < AT_LEAST || !open {
                        return Err(format!(
                            "angle {:?} asks for {key:?} as {role:?}: {count} fragments, \
                             {AT_LEAST} wanted, one of them with no `when` or `after`",
                            angle.name
                        ));
                    }
                }
            }
        }
        let mut ids = BTreeSet::new();
        for (key, fragments) in &self.fragments {
            for fragment in fragments {
                let id = &fragment.id;
                if !ids.insert(id.as_str()) {
                    return Err(format!("fragment {id:?} twice"));
                }
                if fragment.text.contains('!') {
                    return Err(format!("fragment {id:?} has an exclamation mark"));
                }
                if fragment.role == Role::Aside && fragment.form == Form::Sentence {
                    return Err(format!("fragment {id:?}: an aside is a clause or a phrase"));
                }
                for slot in slots(&fragment.text) {
                    let reads = slot_fact(slot)
                        .map_err(|()| format!("fragment {id:?} has no slot {{{slot}}}"))?;
                    if let Some(fact) = reads
                        && fact != *key
                        && !fragment.needs.contains(&fact)
                        && !fragment.after.contains(&fact)
                    {
                        return Err(format!(
                            "fragment {id:?} words {fact:?} with {{{slot}}} and does not name it"
                        ));
                    }
                }
            }
        }
        for (_, fragments) in &self.fragments {
            for fragment in fragments {
                let missing = fragment.on.iter().find(|on| match on {
                    On::Id(id) => !ids.contains(id.as_str()),
                    On::Of(key, role) => !self
                        .of(*key)
                        .iter()
                        .any(|f| f.role == *role && f.id != fragment.id),
                });
                if let Some(on) = missing {
                    return Err(format!(
                        "fragment {:?} hangs on no fragment {on:?}",
                        fragment.id
                    ));
                }
            }
        }
        let mut tempers = BTreeSet::new();
        for temper in &self.tempers {
            if !tempers.insert(temper.name.as_str()) {
                return Err(format!("temper {:?} twice", temper.name));
            }
            if let Some((angle, _)) = temper
                .angles
                .iter()
                .find(|(a, _)| !self.angles.iter().any(|angle| angle.name == *a))
            {
                return Err(format!(
                    "temper {:?} weighs no angle {angle:?}",
                    temper.name
                ));
            }
        }
        for (_, fragments) in &self.fragments {
            for fragment in fragments {
                if let Some(temper) = fragment
                    .tempers
                    .iter()
                    .find(|t| !tempers.contains(t.as_str()))
                {
                    return Err(format!("fragment {:?}: no temper {temper:?}", fragment.id));
                }
                if !fragment.tempers.is_empty() && !fragment.person {
                    return Err(format!(
                        "fragment {:?}: a temper leans to a person's words",
                        fragment.id
                    ));
                }
            }
        }
        let tics = self.tempers.iter().flat_map(|temper| &temper.tics);
        for ornament in self.ornaments.iter().chain(tics) {
            let id = &ornament.id;
            if !ids.insert(id.as_str()) {
                return Err(format!("ornament {id:?} twice"));
            }
            if ornament.text.contains('!') {
                return Err(format!("ornament {id:?} has an exclamation mark"));
            }
            if ornament.closes.is_empty() || ornament.form == Form::Clause {
                return Err(format!(
                    "ornament {id:?} is a sentence or a phrase and closes some role"
                ));
            }
            if !slots(&ornament.text).is_empty() {
                return Err(format!("ornament {id:?} has a slot: a signature is fixed"));
            }
        }
        for trail in &self.stumbles.trails {
            let id = &trail.id;
            if !ids.insert(id.as_str()) {
                return Err(format!("trail {id:?} twice"));
            }
            if !trail.text.ends_with("...") || trail.text.contains('!') {
                return Err(format!("trail {id:?} trails off in \"...\", with no \"!\""));
            }
            if !slots(&trail.text).is_empty() {
                return Err(format!("trail {id:?} has a slot: it states no fact"));
            }
            if trail.states.contains(&State::Steady) {
                return Err(format!("trail {id:?} is for a speaker who is not steady"));
            }
        }
        if let Some(word) = self
            .stumbles
            .weights
            .iter()
            .find(|word| word.is_empty() || !word.chars().all(char::is_alphabetic))
        {
            return Err(format!("weight {word:?} is not one plain word"));
        }
        self.traces.check(&mut ids)?;
        for form in [Form::Clause, Form::Phrase] {
            if !self
                .connectives
                .iter()
                .any(|c| c.form == form && c.host.is_none())
            {
                return Err(format!("no connective for any {form:?}"));
            }
        }
        Ok(())
    }
}

/// The words told text is built from; empty for content without any,
/// which then tells nothing.
pub fn telling(blueprints: &crate::base::blueprints::Blueprints) -> &Words {
    static NONE: std::sync::LazyLock<Words> = std::sync::LazyLock::new(Words::default);
    blueprints.table::<Words>().unwrap_or(&NONE)
}

/// The assembly's load step for telling: the traces checked against the
/// blueprints (a family's file is a blueprint's, and `_.ron` names no
/// creature that lives in a dungeon, so after the dungeons), then kept.
pub(crate) fn install(
    blueprints: &mut crate::base::blueprints::Blueprints,
    content: &Content,
) -> Result<(), BlueprintError> {
    let words = content.require::<Words>()?.clone();
    words
        .traces
        .check_names(blueprints)
        .map_err(BlueprintError::BadTelling)?;
    blueprints.insert_table(words);
    Ok(())
}

impl Table for Words {
    const NAME: &'static str = "telling";

    fn needs() -> Vec<std::any::TypeId> {
        crate::content::after_damage_types()
    }

    fn build(src: &dyn Source, _: &Content) -> Result<Self, BlueprintError> {
        Self::from_source(src)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telling::Weighed;

    fn data() -> std::path::PathBuf {
        crate::testkit::data()
    }

    /// Words the bible bans from the game's voice (bible, The game's own voice; Tone).
    const BANNED: [&str; 24] = [
        "slain",
        "slay",
        "slew",
        "behold",
        "thee",
        "thou",
        "'tis",
        "naught",
        "okay",
        "loot",
        "boss",
        "destiny",
        "doom",
        "doomed",
        "ancient",
        "legendary",
        "epic",
        "soul",
        "hungers",
        "hero",
        "heroic",
        "valiant",
        "fate",
        "you feel",
    ];

    #[test]
    fn the_words_load_and_use_no_word_the_bible_bans() {
        let words = crate::testkit::table::<Words>(&data()).unwrap();
        let traces = words.traces.general.iter().chain(
            words
                .traces
                .families
                .iter()
                .flat_map(|(_, list)| list.iter()),
        );
        let worded = words.fragments.iter().flat_map(|(_, fragments)| {
            fragments
                .iter()
                .map(|fragment| (fragment.id.as_str(), fragment.text.as_str()))
        });
        for (id, text) in worded.chain(traces.map(|t| (t.id.as_str(), t.text.as_str()))) {
            let lower = format!(" {} ", text.to_lowercase());
            for banned in BANNED {
                let found = lower
                    .split(|c: char| !c.is_alphanumeric() && c != '\'')
                    .collect::<Vec<_>>()
                    .join(" ")
                    .contains(&format!(" {banned} "));
                assert!(!found, "{id} says {banned:?}");
            }
            assert!(!text.contains('!'), "{id}");
        }
    }

    fn fragment(id: &str, role: Role, text: &str) -> Fragment {
        Fragment {
            id: id.into(),
            role,
            form: Form::Sentence,
            tone: Tone::Flat,
            text: text.into(),
            when: Vec::new(),
            needs: Vec::new(),
            after: Vec::new(),
            on: Vec::new(),
            person: false,
            tempers: Vec::new(),
        }
    }

    fn small() -> Words {
        Words {
            angles: vec![Angle {
                name: "plain".into(),
                occasion: Occasion::Death,
                tone: Tone::Flat,
                reading: vec![Cond::Always(40)],
                wants: vec![Want {
                    facts: vec![Key::Blow],
                    place: Place::First,
                    role: None,
                }],
                shuns: Vec::new(),
                alone: true,
                fallback: true,
                sentences: crate::telling::tell::SENTENCES,
            }],
            fragments: vec![(
                Key::Blow,
                vec![
                    fragment("a", Role::Headline, "{by} did it"),
                    fragment("b", Role::Headline, "{by} took {whom}"),
                    fragment("c", Role::Headline, "{who} died to {by}"),
                ],
            )],
            connectives: vec![
                Connective {
                    host: None,
                    form: Form::Clause,
                    words: vec![", and ".into()],
                },
                Connective {
                    host: None,
                    form: Form::Phrase,
                    words: vec![" ".into()],
                },
            ],
            causes: Vec::new(),
            ornaments: Vec::new(),
            tempers: Vec::new(),
            stumbles: Stumbles::default(),
            traces: Traces::default(),
            skills: Vec::new(),
        }
    }

    #[test]
    fn a_fragment_with_the_raw_skill_slot_is_refused() {
        let mut words = small();
        words.fragments.push((
            Key::Skill,
            vec![fragment("s", Role::Headline, "{who} was good at {skill}")],
        ));
        assert!(words.check().is_err_and(|err| err.contains("{skill}")));
    }

    #[test]
    fn a_skill_with_no_words_is_never_named() {
        let mut words = small();
        words.skills.push(SkillWords {
            name: "Blunt".into(),
            at: "swinging a club".into(),
            with: "a club".into(),
        });
        let naming = fragment("s", Role::Headline, "{who} was good at {skill_at}");
        let skill = |name: &str| {
            Facts(vec![Weighed {
                fact: Fact::Skill {
                    name: name.into(),
                    level: 3,
                    kind: SkillKind::Melee,
                },
                weight: 50,
            }])
        };
        assert!(words.can_word(&naming, &skill("Blunt"), None));
        assert!(!words.can_word(&naming, &skill("Nothing"), None));
    }

    #[test]
    fn every_skill_in_the_data_has_words() {
        let words = crate::testkit::table::<Words>(&data()).unwrap();
        #[derive(Deserialize)]
        struct Named {
            name: String,
        }
        let named: Vec<Named> =
            crate::content::required(&crate::content::Dir::new(data()), "skills.ron").unwrap();
        assert!(!named.is_empty());
        for Named { name } in named {
            assert!(words.skill(&name).is_some(), "{name} has no words");
        }
    }

    #[test]
    fn checks_pass_on_whole_words() {
        assert_eq!(small().check(), Ok(()));
    }

    #[test]
    fn an_angle_needs_three_fragments_for_each_fact_and_role_it_asks_for() {
        let mut words = small();
        words.fragments[0].1.pop();
        assert!(words.check().unwrap_err().contains("asks for Blow"));
    }

    #[test]
    fn a_fragment_states_only_the_facts_it_names() {
        let mut words = small();
        words.fragments[0].1[0].text = "{by} did it, {count} of them".into();
        assert!(words.check().unwrap_err().contains("does not name it"));
        words.fragments[0].1[0].needs = vec![Key::Numbers];
        assert_eq!(words.check(), Ok(()));
    }

    #[test]
    fn a_fragment_has_no_exclamation_mark_or_unknown_slot() {
        let mut words = small();
        words.fragments[0].1[0].text = "{by} did it!".into();
        assert!(words.check().unwrap_err().contains("exclamation"));
        words.fragments[0].1[0].text = "{weather} did it".into();
        assert!(words.check().unwrap_err().contains("no slot"));
    }
}
