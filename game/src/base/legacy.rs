//! Legacy (docs/plans/legacy.md, ADR 0026): what a life leaves when it ends, as a plain record
//! the next characters of the same lineage are built from. Everything in it is a name, never an
//! id, so content can change under it: a name that no longer exists is skipped, never an error.

use rand::RngExt;
use rand_pcg::Pcg64;
use serde::{Deserialize, Serialize};

use crate::base::blueprint::BlueprintError;
use crate::base::components::Name;
use crate::base::dive::Place;
use crate::base::entity::{
    Ability, Discovered, Item, Made, Memoir, Note, Origin, Position, Reveals, Skills, Stashed,
    Teaches,
};
use crate::base::spawn::Spawn;
use crate::base::state::GameState;
use crate::base::telling::Epitaph;
use crate::base::telling::facts::{CAMP_KNOWS, Fact, Facts, Key, kind_of};
use crate::base::telling::tell::{About, Know, Speaker, TICS};

/// Bumped on any change to the lineage file's format; a file of another version is ignored.
pub const LINEAGE_VERSION: u32 = 7;

/// How much a legacy is worth (`data/legacy.ron`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Legacy {
    /// How many lives a lineage remembers; camp has a ruin spot for each.
    pub keep: usize,
    /// Shortest first.
    pub gaps: Vec<Gap>,
    /// How much income moves each gap's weight once: every `per` of income adds the gap's
    /// `lean` (docs/plans/prosperity.md, "Prosperity tilts the gap roll toward short"). 0 is no
    /// tilt.
    #[serde(default)]
    pub per: u64,
}

/// How far a gap lets the camp's buildings fall; a longer gap does at least what a shorter one
/// does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum Fall {
    /// At most one stage.
    #[default]
    Stage,
    /// Every building with upkeep stands shuttered, whatever its stage.
    Shutter,
    /// Every building with upkeep is a ruin; the inn stays, shuttered.
    Ruin,
}

/// How long ago a life ended, and what that left.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gap {
    /// "years": "An abandoned camp, left years ago."
    pub name: String,
    pub weight: u32,
    /// % chance each stashed item lasts.
    pub survives: u32,
    /// % of a predecessor's level a memoir can teach.
    pub lesson: u32,
    /// Whether their journal can still be read.
    pub journal: bool,
    /// How many places the phase wheel moves across this gap, rolled between these two
    /// (inclusive) on the legacy stream.
    pub turn: (u32, u32),
    /// How far the camp's buildings fall across this gap.
    #[serde(default)]
    pub fall: Fall,
    /// % of the purse's coin the gap drains.
    #[serde(default)]
    pub drain: u32,
    /// Whether food left on a site's pile rots (what is not food keeps).
    #[serde(default)]
    pub rots: bool,
    /// Added to the weight for every `Legacy::per` of income: negative for a long gap, so a
    /// richer camp rolls it less.
    #[serde(default)]
    pub lean: i32,
}

/// How many lives a lineage keeps and what time leaves of them
/// (`data/legacy.ron`); none kept for content without.
pub fn legacy(blueprints: &crate::base::blueprints::Blueprints) -> &Legacy {
    static NONE: Legacy = Legacy {
        keep: 0,
        gaps: Vec::new(),
        per: 0,
    };
    blueprints.table::<Legacy>().unwrap_or(&NONE)
}

/// The assembly's load step for legacy: ruins are built from
/// `AbandonedCamp`, so keeping lives needs it.
pub(crate) fn install(
    blueprints: &mut crate::base::blueprints::Blueprints,
    content: &crate::content::Content,
) -> Result<(), BlueprintError> {
    let legacy = content.require::<Legacy>()?.clone();
    *blueprints = with_legacy(std::mem::take(blueprints), legacy)?;
    Ok(())
}

/// `blueprints` with `legacy`, checked.
pub fn with_legacy(
    mut blueprints: crate::base::blueprints::Blueprints,
    legacy: Legacy,
) -> Result<crate::base::blueprints::Blueprints, BlueprintError> {
    check(&legacy)?;
    if legacy.keep > 0 && blueprints.id("AbandonedCamp").is_none() {
        return Err(BlueprintError::BadLegacy(
            "lives are kept, so there must be an AbandonedCamp blueprint".into(),
        ));
    }
    blueprints.insert_table(legacy);
    Ok(blueprints)
}

/// `legacy.ron`; content without one keeps no lives.
impl crate::content::Table for Legacy {
    const NAME: &'static str = "legacy";

    fn needs() -> Vec<std::any::TypeId> {
        crate::content::after_damage_types()
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        let Some(legacy) = crate::content::optional::<Legacy>(src, "legacy.ron")? else {
            return Ok(Self::default());
        };
        check(&legacy)?;
        Ok(legacy)
    }
}

pub(crate) fn check(legacy: &Legacy) -> Result<(), BlueprintError> {
    let bad = |why: String| Err(BlueprintError::BadLegacy(why));
    if legacy.keep > 0 && legacy.gaps.is_empty() {
        return bad("lives are kept, so there must be a gap".into());
    }
    for gap in &legacy.gaps {
        if gap.weight == 0 {
            return bad(format!("gap {:?} has weight 0", gap.name));
        }
        if gap.turn.0 > gap.turn.1 {
            return bad(format!(
                "gap {:?} turns the phase by a backwards range",
                gap.name
            ));
        }
        if gap.drain > 100 {
            return bad(format!("gap {:?} drains over 100%", gap.name));
        }
        if gap.survives > 100 || gap.lesson > 100 {
            return bad(format!("gap {:?} has a percentage over 100", gap.name));
        }
    }
    Ok(())
}

/// How a life ended. Retiring will be another variant, so nothing may read a record as a death.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ending {
    /// "the goblin's blow": the death chain's last link, named at the moment of death.
    Died { by: String },
    /// Deleted while alive. It counts as an ending so a new character can't reroll the ruins.
    Abandoned,
}

/// A life, as the lineage keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub name: String,
    /// How they are told about; a record from before pronouns reads as "they".
    #[serde(default)]
    pub pronoun: crate::base::components::Pronoun,
    /// The origin's key; `None` for a character made without one.
    pub origin: Option<String>,
    pub turn: u64,
    pub ending: Ending,
    pub place: Place,
    /// Each skill with a level, by name, highest first.
    pub skills: Vec<(String, u32)>,
    /// Known styles by blueprint name.
    pub styles: Vec<String>,
    /// Known techniques by blueprint name, abilities left out: they come from what a creature
    /// is and can't be passed on.
    pub techniques: Vec<String>,
    pub discoveries: Vec<String>,
    /// What they wore and carried, by blueprint name; it died with them. What a container
    /// holds (a quiver's arrows) is not listed.
    pub gear: Vec<String>,
    /// What they left in camp, by blueprint name.
    pub stash: Vec<String>,
    /// What the death left to be told, kept as facts so the words can change under it
    /// (docs/plans/telling.md); `None` in a record from before, and for a life abandoned.
    #[serde(default)]
    pub facts: Option<crate::base::telling::Facts>,
    /// The seed of its telling: the same facts and seed give the same account.
    #[serde(default)]
    pub seed: u64,
    /// The narrator's ornament bar when it told this death: what each of its last tellings
    /// carried, latest last. Kept so the same record tells the same account, and so the next
    /// life of the lineage starts from it (`bar`).
    #[serde(default)]
    pub bar: Vec<Option<String>>,
    /// The angles of the narrator's last two tellings when it told this death, kept with the
    /// bar and for the same reasons.
    #[serde(default)]
    pub recent: Vec<String>,
    /// The keys of the hints this life was shown (`hint.rs`): the next character starts having
    /// seen them. Names only (ADR 0026); `default`, so a lineage file from before still loads
    /// and `LINEAGE_VERSION` stays.
    #[serde(default)]
    pub hints: Vec<String>,
    /// The relics this life brought home (`GameState.kept.brought_home`), by blueprint name; `default`, so a lineage file from before still loads and `LINEAGE_VERSION` stays.
    #[serde(default)]
    pub brought_home: Vec<String>,
    /// The guardians this lineage met on a bottom, by blueprint name; `default`, so a lineage file from before still loads and `LINEAGE_VERSION` stays.
    #[serde(default)]
    pub met_guardians: Vec<String>,
    /// Whether the inn standing as this life ended locked the stash up: the gap takes from it as
    /// one a size shorter would (`stash_survives`). Not in a file from version 6 and older.
    #[serde(default)]
    pub locked: bool,
}

/// The relics `state`'s character has brought home, by blueprint name, oldest first.
pub fn brought_home(state: &GameState) -> &[String] {
    &state.kept().brought_home
}

/// The lineage file: its lives and the camp they grew (docs/specs/camp-generation.md, The
/// stored camp). The camp is history, so it is kept here, never regenerated from seeds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lineage {
    #[serde(default)]
    pub version: u32,
    /// Newest first.
    pub records: Vec<Record>,
    /// Empty in a file from before the camp grew (version 2 and older).
    #[serde(default)]
    pub camp: crate::base::camp::CampLayout,
    /// The camp's coin and income (`prosperity`): the camp's, so the lineage's, never a
    /// life's. Empty in a file from before the purse (version 3 and older).
    #[serde(default)]
    pub purse: crate::base::worth::Purse,
    /// The way-landings the newest life fixed a hold on, as (dungeon, floor): its spent holds
    /// lie there as signs for the next character. Its remains need no field: they are the
    /// newest record's place and gear (`remains_of`). Empty in a file from version 4 and older.
    #[serde(default)]
    pub signs: Vec<(String, u32)>,
    /// The box the newest life left at the inn, by blueprint name; only the next life can claim
    /// it, by its tally. Empty in a file from version 6 and older.
    #[serde(default)]
    pub left_box: Vec<String>,
    /// Who keeps the inn (`Kept.keeper`), once she has come. Empty in a file from before her:
    /// she comes at the next life's start.
    #[serde(default)]
    pub keeper: Option<u64>,
}

/// `record`'s remains, if the life ended below: where, and all it wore and carried, before the
/// gap takes its share (`build_ruins`).
#[must_use]
pub fn remains_of(record: &Record) -> Option<crate::base::state::Fallen> {
    match &record.place {
        Place::Floor { dungeon, floor, .. } => Some(crate::base::state::Fallen {
            name: record.name.clone(),
            dungeon: dungeon.clone(),
            floor: *floor,
            gear: record.gear.clone(),
            epitaph: None,
            tally: false,
        }),
        Place::Camp => None,
    }
}

/// Ends the life `name` led in `state` in `lineage`: its record joins the lives, and its
/// remains (its record's place and gear) and the signs of its holds wait below for the next
/// character, replacing the last's. The purse is the camp's, so it is handed on as it stands,
/// with the worth of the box this life never claimed: only it could have, so the keeper sells
/// what is in it. Its own box waits for the next.
pub fn end(lineage: &mut Lineage, state: &GameState, name: &str) {
    let record = record(state, name);
    let kept = state.kept();
    lineage.signs = kept.held.iter().cloned().collect();
    lineage.purse = kept.purse.clone();
    let unclaimed = crate::base::prosperity::worth_of(&state.blueprints, &kept.left_box);
    lineage.purse.coin = lineage.purse.coin.saturating_add(unclaimed);
    lineage.left_box = kept.own_box.clone();
    lineage.keeper = kept.keeper;
    add(&mut lineage.records, record, legacy(&state.blueprints));
}

/// Reads only the version, so another version's layout can't fail first.
#[derive(Deserialize)]
struct Header {
    version: u32,
}

/// % chance each thing in `record`'s stash lasts across the gap at index `gap`: a locked stash's
/// is the next shorter gap's, and the shortest takes nothing from it.
fn stash_survives(legacy: &Legacy, record: &Record, gap: usize) -> u32 {
    let of = |gap: usize| legacy.gaps.get(gap).map_or(0, |gap| gap.survives);
    if !record.locked {
        return of(gap);
    }
    gap.checked_sub(1).map_or(100, of)
}

/// The life `name` led in `state`: a death if it ended in one, otherwise abandoned (the only way
/// a living character's life is recorded).
pub fn record(state: &GameState, name: &str) -> Record {
    let player = state.player();
    let made = |things: Vec<hecs::Entity>| -> Vec<String> {
        things
            .into_iter()
            .filter(|&thing| !crate::base::prosperity::is_tally(state, thing))
            .filter_map(|thing| state.part::<Made>(thing).map(|made| made.0.clone()))
            .collect()
    };
    let book = state.blueprints.skills();
    let mut skills: Vec<(String, u32)> = state
        .part::<Skills>(player)
        .map(|skills| {
            skills
                .0
                .iter()
                .filter_map(|&(id, xp)| {
                    let level = crate::base::skill_book::level(xp);
                    (level > 0).then_some((book.get(id)?.name.clone(), level))
                })
                .collect()
        })
        .unwrap_or_default();
    skills.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut gear = crate::holding::attached(state.reads(), player);
    gear.extend(crate::holding::carried(state.reads(), player));
    gear.retain(|&thing| state.part::<Item>(thing).is_some());
    // What camp keeps: stashed while away, on its floor if the life ended there.
    let mut stash: Vec<hecs::Entity> = state
        .select::<(hecs::Entity, &Stashed)>()
        .iter()
        .map(|(item, _)| item)
        .collect();
    if state.place == Place::Camp {
        stash.extend(
            state
                .select::<(hecs::Entity, &Position, &Item)>()
                .iter()
                .map(|(item, _, _)| item),
        );
    }
    let mut techniques = crate::base::technique::known(state.reads(), player);
    techniques.retain(|&technique| !state.part::<Ability>(technique).is_some());
    Record {
        name: name.to_string(),
        pronoun: state
            .part::<crate::base::components::Pronoun>(player)
            .map(|pronoun| *pronoun)
            .unwrap_or_default(),
        origin: state.part::<Origin>(player).map(|origin| origin.0.clone()),
        turn: state.now.turn(),
        ending: state
            .death()
            .as_ref()
            .map_or(Ending::Abandoned, |death| Ending::Died {
                by: death.killer.clone(),
            }),
        place: state.place.clone(),
        skills,
        styles: made(crate::base::style::known(state.reads(), player)),
        techniques: made(techniques),
        discoveries: state
            .part::<Discovered>(player)
            .map(|discovered| discovered.0.clone())
            .unwrap_or_default(),
        gear: made(gear),
        stash: made(stash),
        facts: state.death().as_ref().map(|death| death.facts.clone()),
        seed: state.seed.wrapping_add(state.now.turn()),
        bar: state
            .part::<crate::base::telling::Bar>(player)
            .map(|bar| bar.ornaments.clone())
            .unwrap_or_default(),
        recent: state
            .part::<crate::base::telling::Bar>(player)
            .map(|bar| bar.recent.clone())
            .unwrap_or_default(),
        hints: state.kept().hints.iter().cloned().collect(),
        brought_home: state.kept().brought_home.clone(),
        met_guardians: state.kept().met_guardians.iter().cloned().collect(),
        locked: crate::base::prosperity::locks(state),
    }
}

/// A life as the player reads it, its names resolved against the content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifeView {
    pub name: String,
    /// The origin's name, as the menu shows it.
    pub origin: Option<String>,
    /// "killed by the goblin's blow", "abandoned".
    pub ending: String,
    /// "camp", "the caves, floor 3".
    pub place: String,
    pub turn: u64,
    /// The highest skills, at most three.
    pub best: Vec<(String, u32)>,
    /// How a death is told, a sentence each (`telling::tell`); empty for a life abandoned and
    /// for content with no telling.
    pub told: Vec<String>,
    /// What the account left out of the life (its depth, its skill), told in one sentence
    /// (`life_of`); `None` where there is nothing left to tell.
    pub life: Option<String>,
}

/// How many skills a summary names.
const BEST: usize = 3;

/// `record` for reading: what the death panel and the title's Fallen list
/// say. A name the content no longer has is shown as it was recorded.
pub fn summary(blueprints: &crate::base::blueprints::Blueprints, record: &Record) -> LifeView {
    let origin = record.origin.as_ref().map(|key| {
        crate::base::origin::defs(blueprints)
            .iter()
            .find(|origin| &origin.key == key)
            .map_or_else(|| key.clone(), |origin| origin.name.clone())
    });
    let place = match &record.place {
        Place::Camp => "camp".to_string(),
        Place::Floor { dungeon, floor, .. } => {
            let name = crate::base::dungeon::dungeon(blueprints, dungeon)
                .map_or(dungeon.as_str(), |found| found.name.as_str());
            format!("{name}, floor {floor}")
        }
    };
    let account = telling_of(blueprints, record);
    let life = account
        .as_ref()
        .and_then(|account| life_of(blueprints, record, account))
        .map(|life| life.text());
    LifeView {
        name: record.name.clone(),
        origin,
        ending: match &record.ending {
            Ending::Died { by } => format!("killed by {by}"),
            Ending::Abandoned => "abandoned".to_string(),
        },
        place,
        turn: record.turn,
        best: record.skills.iter().take(BEST).cloned().collect(),
        told: account.map_or_else(Vec::new, |telling| {
            telling.lines.into_iter().map(|line| line.text).collect()
        }),
        life,
    }
}

/// `last` as the inn's keeper heard it. `None` for a life that walked off or ended at camp, where
/// she saw it herself and the ruin says it.
pub(crate) fn heard_at_inn(state: &GameState, last: &Record) -> Option<String> {
    let (Ending::Died { .. }, Place::Floor { dungeon, .. }) = (&last.ending, &last.place) else {
        return None;
    };
    crate::base::telling::keeper::of_fallen(state, &last.name, last.pronoun, dungeon, last.seed)
}

/// A death as the narrator tells it (docs/plans/telling.md): from the facts the record kept, and
/// for one from before facts, the `plain` line from what it does have, the blow and the floor.
/// `None` for a life not lost to a death and for content with no telling.
fn telling_of(
    blueprints: &crate::base::blueprints::Blueprints,
    record: &Record,
) -> Option<crate::base::telling::Telling> {
    use crate::base::telling::facts::{Fact, Facts, Weighed};
    use crate::base::telling::words::Occasion;
    use crate::base::telling::{About, Speaker, tell, tell::tell_as};
    let Ending::Died { by } = &record.ending else {
        return None;
    };
    let words = crate::base::telling::telling(blueprints);
    let dungeon = match &record.place {
        Place::Floor { dungeon, .. } => Some(
            crate::base::dungeon::dungeon(blueprints, dungeon)
                .map_or(dungeon.clone(), |found| found.name.clone()),
        ),
        Place::Camp => None,
    };
    let about = About {
        name: record.name.clone(),
        pronoun: record.pronoun,
        dungeon,
    };
    let telling = match &record.facts {
        Some(facts) => tell(
            words,
            Occasion::Death,
            &about,
            facts,
            &Speaker::narrator_with(record.bar.clone(), record.recent.clone()),
            record.seed,
        ),
        None => {
            let plain = words.angle(Occasion::Death, "plain")?;
            let mut facts = vec![Weighed {
                fact: Fact::Blow {
                    by: by.clone(),
                    amount: 0,
                    who: None,
                    fall: by.starts_with("the fall"),
                    bled: false,
                },
                weight: 40,
            }];
            if let Place::Floor { dungeon, floor, .. } = &record.place {
                facts.push(Weighed {
                    fact: Fact::Depth {
                        dungeon: dungeon.clone(),
                        floor: *floor,
                        deepest: false,
                    },
                    weight: 30,
                });
            }
            tell_as(words, plain, &about, &Facts(facts), record.seed)
        }
    };
    Some(telling)
}

/// The life line (`Occasion::Life`): the record's `Depth` and `Skill` less what its `account`
/// stated, told by the narrator right after it, so an ornament the account used is barred
/// from it. Its seed is derived from the account's, so the record keeps no field for it.
/// `None` for a record with no facts, and when nothing is left to say or the content has no
/// words for what is.
fn life_of(
    blueprints: &crate::base::blueprints::Blueprints,
    record: &Record,
    account: &crate::base::telling::Telling,
) -> Option<crate::base::telling::Telling> {
    use crate::base::telling::facts::{Facts, Key, Weighed};
    use crate::base::telling::tell::{About, Speaker, tell};
    use crate::base::telling::words::Occasion;
    /// Mixed into the account's seed; any odd constant that is not the seed itself.
    const LIFE_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
    let stated = account.stated();
    let facts = Facts(
        record
            .facts
            .as_ref()?
            .0
            .iter()
            .filter(|weighed| matches!(weighed.fact.key(), Key::Depth | Key::Skill))
            .filter(|weighed| !stated.contains(&weighed.fact.key()))
            .map(|weighed| Weighed {
                fact: weighed.fact.clone(),
                // The account weighed them against a death; here they are all there is.
                weight: 100,
            })
            .collect(),
    );
    if facts.0.is_empty() {
        return None;
    }
    let dungeon = match &record.place {
        Place::Floor { dungeon, .. } => Some(
            crate::base::dungeon::dungeon(blueprints, dungeon)
                .map_or(dungeon.clone(), |found| found.name.clone()),
        ),
        Place::Camp => None,
    };
    let about = About {
        name: record.name.clone(),
        pronoun: record.pronoun,
        dungeon,
    };
    let mut narrator = Speaker::narrator_with(record.bar.clone(), record.recent.clone());
    crate::base::telling::tell::used(&mut narrator, account);
    let telling = tell(
        crate::base::telling::telling(blueprints),
        Occasion::Life,
        &about,
        &facts,
        &narrator,
        record.seed.wrapping_add(LIFE_SEED),
    );
    (!telling.lines.is_empty()).then_some(telling)
}

/// The narrator's memory for the next life of a lineage (`records`, newest first): the newest
/// death's bar and last angles with its own telling added, so an ornament stays barred and an
/// angle less likely across lives. Other endings tell nothing and leave it as it was.
pub(crate) fn bar(
    blueprints: &crate::base::blueprints::Blueprints,
    records: &[Record],
) -> crate::base::telling::Bar {
    let Some(newest) = records.first() else {
        return crate::base::telling::Bar::default();
    };
    let mut narrator =
        crate::base::telling::Speaker::narrator_with(newest.bar.clone(), newest.recent.clone());
    if let Some(telling) = telling_of(blueprints, newest) {
        crate::base::telling::tell::used(&mut narrator, &telling);
        if let Some(life) = life_of(blueprints, newest, &telling) {
            // Its ornament spends the same budget; its angle is no death's, so the death
            // angles' memory keeps its two places.
            let recent = narrator.recent.clone();
            crate::base::telling::tell::used(&mut narrator, &life);
            narrator.recent = recent;
        }
    }
    crate::base::telling::Bar {
        ornaments: narrator.bar,
        recent: narrator.recent,
    }
}

/// `record` added to a lineage, newest first, trimmed to the `keep` the
/// content sets.
pub fn add(records: &mut Vec<Record>, record: Record, legacy: &Legacy) {
    records.insert(0, record);
    records.truncate(legacy.keep);
}

/// Whether `record` ended in a death, so what they had on them stayed with them.
fn died(record: &Record) -> bool {
    matches!(record.ending, Ending::Died { .. })
}

/// The ruins `records` (newest first) left at camp's ruin spots, newest
/// nearest the fire: an abandoned camp saying how long ago, and what
/// survived of what they left. Built once, when a game starts at camp; the
/// legacy stream is seeded from the world seed and draws, per record, the gap
/// and then each item in order, so the same seed and records give the same
/// ruins.
pub(crate) fn build_ruins(state: &mut GameState, records: &[Record]) -> Result<(), BlueprintError> {
    let Some(camp) = crate::base::camp::camp(&state.blueprints).cloned() else {
        return Ok(());
    };
    if state.place != Place::Camp {
        return Ok(());
    }
    let legacy = crate::base::legacy::legacy(&state.blueprints).clone();

    // Only here, once, at creation: never part of a running game's `Rngs`.
    let mut rng = Pcg64::new(u128::from(state.seed), crate::rng::stream::LEGACY);
    let weights = weights(&legacy, &crate::base::prosperity::purse(state).clone());
    let mut gap = 0;
    let mut newest = None;
    let mut newest_gap = None;
    let lives = records.iter().take(legacy.keep).zip(&camp.ruins);
    for (i, (record, &spot)) in lives.enumerate() {
        let roll = weighted(&mut rng, &weights);
        // Older ruins are never better kept than newer ones.
        gap = if i == 0 { roll } else { gap + roll }.min(legacy.gaps.len().saturating_sub(1));
        let Some(this) = legacy.gaps.get(gap) else {
            break;
        };
        if i == 0 {
            newest = Some(this.turn);
            newest_gap = Some(gap);
        }
        let ruin = Spawn::blueprint("AbandonedCamp")
            .at(spot.0, spot.1)
            .with(Note(format!("An abandoned camp, left {} ago.", this.name)));
        // Its teller is rolled from its own seed, never the legacy stream.
        let epitaph = epitaph(&state.blueprints, record, state.seed, gap, &this.name);
        state.spawn(match epitaph {
            Some(epitaph) => ruin.with(epitaph),
            None => ruin,
        })?;
        let kept = stash_survives(&legacy, record, gap);
        let mut left: Vec<(String, u32)> = record
            .stash
            .iter()
            .map(|name| (name.clone(), kept))
            .collect();
        // Gear died with them, unless they died at camp; no lock was on it.
        if record.place == Place::Camp {
            let gear = record.gear.iter().cloned();
            left.extend(gear.map(|name| (name, this.survives)));
            // So was the tally to the box they left. One who walked off took theirs along.
            if i == 0 && died(record) && !state.kept().left_box.is_empty() {
                left.push((crate::base::prosperity::OLD_TALLY.into(), this.survives));
            }
        }
        let mut around = around(&camp.map, spot).into_iter().cycle();
        let (x, y) = around.next().unwrap_or(spot);
        state.spawn(memoir(state, record, this).at(x, y))?;
        let (x, y) = around.next().unwrap_or(spot);
        // Writing that carries nothing is not left: the tile is taken either way.
        if let Some(first) = record.discoveries.first() {
            state.spawn(if this.journal {
                Spawn::blueprint("Journal")
                    .with(Name(format!("journal of {}", record.name)))
                    .with(Reveals(record.discoveries.clone()))
                    .at(x, y)
            } else {
                // Named for its life, so each life's page is its own kind to study.
                Spawn::blueprint("RuinedPage")
                    .with(Name(format!("ruined page of {}", record.name)))
                    .with(Reveals(vec![first.clone()]))
                    .at(x, y)
            })?;
        }
        for (name, survives) in left {
            let lasts = rng.random_range(0..100) < survives;
            if !lasts || state.blueprints.id(&name).is_none() {
                continue;
            }
            let (x, y) = around.next().unwrap_or(spot);
            state.spawn(Spawn::blueprint(&name).at(x, y))?;
        }
    }
    // The gap since the newest life turned the phase wheel. Drawn after every ruin's draws,
    // so the ruins are what they were. A first life has no gap behind it.
    if let Some((least, most)) = newest {
        let places = rng.random_range(least..=most);
        crate::base::phase::turn(state, usize::try_from(places).unwrap_or(0));
    }
    // The newest life's remains wait below, holding what the same gap left of its gear. Drawn
    // last, so the ruins and the phase are what they were.
    let fallen = records.first().zip(newest_gap).and_then(|(record, gap)| {
        let this = legacy.gaps.get(gap)?;
        let mut fallen = remains_of(record)?;
        fallen
            .gear
            .retain(|_| rng.random_range(0..100) < this.survives);
        // Never rolled: reaching the body is what the box costs.
        fallen.tally = died(record) && !state.kept().left_box.is_empty();
        fallen.epitaph = remains_told(&state.blueprints, record, state.seed, gap, &this.name);
        Some(fallen)
    });
    crate::base::resolve::Mutate::beside(state).kept.remains = fallen;
    Ok(())
}

/// How a life's remains are told (`remains.rs`): by the narrator, who knows all the record
/// holds, from the same facts a ruin is told from, on the `Remains` occasion. `None` when the
/// content has no words.
fn remains_told(
    blueprints: &crate::base::blueprints::Blueprints,
    record: &Record,
    world: u64,
    gap: usize,
    ago: &str,
) -> Option<Epitaph> {
    let words = crate::base::telling::telling(blueprints);
    if words.angles.is_empty() {
        return None;
    }
    let dungeon = match &record.place {
        Place::Floor { dungeon, .. } => crate::base::dungeon::dungeon(blueprints, dungeon)
            .map_or_else(|| dungeon.clone(), |found| found.name.clone()),
        Place::Camp => return None,
    };
    Some(Epitaph {
        about: About {
            name: record.name.clone(),
            pronoun: record.pronoun,
            dungeon: Some(dungeon),
        },
        facts: of_life(blueprints, record, gap, ago),
        speaker: Speaker::narrator(),
        seed: world ^ record.seed.rotate_left(17),
    })
}

/// `record`'s memoir: who they were and how it ended, skills it can raise to
/// `gap.lesson`% of theirs, and the techniques they knew. Names the content
/// no longer has are left out.
fn memoir(state: &GameState, record: &Record, gap: &Gap) -> Spawn {
    let caps: Vec<(String, u32)> = record
        .skills
        .iter()
        .map(|(skill, level)| (skill.clone(), level * gap.lesson / 100))
        .filter(|&(_, cap)| cap > 0)
        .collect();
    let teaches: Vec<_> = record
        .techniques
        .iter()
        .filter_map(|name| state.blueprints.id(name))
        .collect();
    let life = summary(&state.blueprints, record);
    let origin = life
        .origin
        .map_or_else(String::new, |origin| format!(", {}", origin.to_lowercase()));
    let story = format!(
        "The memoir of {}{origin}. It ends on turn {}: {}.",
        life.name, life.turn, life.ending
    );
    let spawn = Spawn::blueprint("Memoir")
        .with(Name(format!("memoir of {}", record.name)))
        .with(Note(story))
        .with(Memoir(caps));
    if teaches.is_empty() {
        spawn
    } else {
        spawn.with(Teaches(teaches))
    }
}

/// An index into the gaps, by weight.
fn weighted(rng: &mut Pcg64, weights: &[u32]) -> usize {
    let total: u32 = weights.iter().sum();
    let mut roll = rng.random_range(0..total.max(1));
    weights
        .iter()
        .position(|&weight| {
            let here = roll < weight;
            roll = roll.saturating_sub(weight);
            here
        })
        .unwrap_or(0)
}

/// Each gap's weight, shifted by the camp's income: a camp people talk about gets its next
/// visitor sooner.
fn weights(legacy: &Legacy, purse: &crate::base::worth::Purse) -> Vec<u32> {
    let steps = crate::base::prosperity::income(purse)
        .total()
        .checked_div(legacy.per)
        .map_or(0, |s| i64::try_from(s).unwrap_or(i64::MAX));
    legacy
        .gaps
        .iter()
        .map(|gap| {
            let shifted =
                i64::from(gap.weight).saturating_add(i64::from(gap.lean).saturating_mul(steps));
            u32::try_from(shifted.max(0)).unwrap_or(u32::MAX)
        })
        .collect()
}

/// The newest life's gap: the first draw of the legacy stream, weighted by the camp's income.
pub(crate) fn first_gap(seed: u64, legacy: &Legacy, purse: &crate::base::worth::Purse) -> usize {
    let mut rng = Pcg64::new(u128::from(seed), crate::rng::stream::LEGACY);
    weighted(&mut rng, &weights(legacy, purse))
}

/// The camp and purse a new life finds after the gap since the newest life: the camp declines
/// by the gap's size, the purse drains, site piles keep or rot. It rolls the newest life's gap
/// as `build_ruins` does (the first draw of the same stream and weights), so both agree.
/// Without a past life there is no gap.
pub(crate) fn after_gap(
    seed: u64,
    blueprints: &crate::base::blueprints::Blueprints,
    records: &[Record],
    camp: &crate::base::camp::CampLayout,
    purse: &crate::base::worth::Purse,
) -> (crate::base::camp::CampLayout, crate::base::worth::Purse) {
    let mut camp = camp.clone();
    let mut purse = purse.clone();
    let legacy = legacy(blueprints);
    let ruins = crate::base::camp::camp(blueprints).is_some_and(|c| !c.ruins.is_empty());
    if records.is_empty() || legacy.keep == 0 || !ruins {
        return (camp, purse);
    }
    if let Some(gap) = legacy.gaps.get(first_gap(seed, legacy, &purse)) {
        crate::base::prosperity::pass(blueprints, &mut camp, &mut purse, gap);
    }
    crate::base::prosperity::raise_inn(blueprints, seed, &mut camp);
    (camp, purse)
}

/// The floor tiles around `spot`, in a fixed order; the spot itself if none.
fn around(terrain: &crate::map::Terrain, spot: (i32, i32)) -> Vec<(i32, i32)> {
    let tiles: Vec<(i32, i32)> = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ]
    .iter()
    .map(|(dx, dy)| (spot.0 + dx, spot.1 + dy))
    .filter(|&(x, y)| terrain.get(x, y) == Some(&crate::map::Tile::Floor))
    .collect();
    if tiles.is_empty() { vec![spot] } else { tiles }
}

/// The epitaph of `record`'s ruin, `gap` (an index into the gaps, shortest first, named
/// `ago`) after the life ended; `None` when the content has no tempers to tell it.
/// A life that ended below is known only as camp knew it; one that ended at camp, wholly.
/// Rolled here, not in `telling`, because the record is legacy's.
#[must_use]
pub fn epitaph(
    blueprints: &crate::base::blueprints::Blueprints,
    record: &Record,
    world: u64,
    gap: usize,
    ago: &str,
) -> Option<Epitaph> {
    let words = crate::base::telling::telling(blueprints);
    if words.tempers.is_empty() {
        return None;
    }
    let gap_seed = u64::try_from(gap).unwrap_or(u64::MAX);
    let mixed = (u128::from(world) << 64) | u128::from(record.seed ^ gap_seed.rotate_left(32));
    let mut rng = Pcg64::new(mixed, crate::rng::stream::TELLING);
    let temper = &words.tempers[rng.random_range(0..words.tempers.len())];
    let mut ids: Vec<String> = temper.tics.iter().map(|tic| tic.id.clone()).collect();
    let mut tics = Vec::new();
    while tics.len() < TICS && !ids.is_empty() {
        tics.push(ids.remove(rng.random_range(0..ids.len())));
    }
    let (know, dungeon) = match &record.place {
        Place::Floor { dungeon, .. } => (
            Know::Only(CAMP_KNOWS.to_vec()),
            Some(
                crate::base::dungeon::dungeon(blueprints, dungeon)
                    .map_or_else(|| dungeon.clone(), |found| found.name.clone()),
            ),
        ),
        Place::Camp => (Know::All, None),
    };
    Some(Epitaph {
        about: About {
            name: record.name.clone(),
            pronoun: record.pronoun,
            dungeon,
        },
        facts: of_life(blueprints, record, gap, ago),
        speaker: Speaker::person(&temper.name, know, tics),
        seed: rng.random_range(0..u64::MAX),
    })
}

/// The facts of a ruin's life as camp tells them: the death's own facts (if it kept any), and
/// what camp saw of the life. `gap` is the index of how long ago it ended (`Legacy::gaps`,
/// shortest first), `ago` that gap's name. Who may know which of them is the speaker's `know`.
fn of_life(
    blueprints: &crate::base::blueprints::Blueprints,
    record: &Record,
    gap: usize,
    ago: &str,
) -> Facts {
    let mut facts = record.facts.clone().unwrap_or_default();
    let below = match &record.place {
        Place::Floor { dungeon, .. } => Some(dungeon.clone()),
        Place::Camp => None,
    };
    if let Some(dungeon) = below {
        facts.add(Fact::WentDown { dungeon }, 60);
        facts.add(Fact::NotBack, 70);
        facts.add(Fact::Hearsay, 30);
    }
    if let Some(origin) = &record.origin {
        let name = crate::base::origin::defs(blueprints)
            .iter()
            .find(|found| &found.key == origin)
            .map_or_else(|| origin.clone(), |found| found.name.clone());
        facts.add(Fact::Origin { name }, 40);
    }
    if facts.of(Key::Skill).is_none() {
        let book = blueprints.skills();
        let best = record.skills.iter().find_map(|(name, level)| {
            let kind = kind_of(book, book.id(name)?)?;
            Some((name.clone(), *level, kind))
        });
        if let Some((name, level, kind)) = best {
            facts.add(Fact::Skill { name, level, kind }, 20 + 2 * level);
        }
    }
    // The first thing they wore or carried that has a name of its own, a weapon first.
    let named = |name: &String| {
        let found = blueprints.get(name)?;
        let noun = found.components.iter().find_map(|part| match part {
            crate::base::blueprints::ComponentDef::Name(noun) => Some(noun.0.clone()),
            _ => None,
        })?;
        let weapon = found.components.iter().any(|part| {
            matches!(
                part,
                crate::base::blueprints::ComponentDef::Weapon(_)
                    | crate::base::blueprints::ComponentDef::Launcher(_)
            )
        });
        Some((noun, weapon))
    };
    let gear: Vec<(String, bool)> = record.gear.iter().filter_map(named).collect();
    let carried = gear
        .iter()
        .find(|(_, weapon)| *weapon)
        .or_else(|| gear.first());
    if let Some((item, _)) = carried {
        facts.add(Fact::Carried { item: item.clone() }, 50);
    }
    let far = u32::try_from(gap).unwrap_or(u32::MAX);
    facts.add(
        Fact::Ago {
            gap: ago.to_string(),
        },
        far.saturating_mul(20).saturating_add(40),
    );
    facts
}

/// The deepest floor of each dungeon the lives in `records` reached, for the facts of a
/// death (`telling::facts`).
pub(crate) fn deepest(records: &[Record]) -> crate::base::telling::Deepest {
    let mut deepest: Vec<(String, u32)> = Vec::new();
    for record in records {
        if let Place::Floor { dungeon, floor, .. } = &record.place {
            match deepest.iter_mut().find(|(name, _)| name == dungeon) {
                Some((_, best)) => *best = (*best).max(*floor),
                None => deepest.push((dungeon.clone(), *floor)),
            }
        }
    }
    crate::base::telling::Deepest(deepest)
}

/// `lineage` as the lineage file writes it, at this build's version.
pub fn to_ron(lineage: &Lineage) -> Result<String, ron::Error> {
    ron::ser::to_string_pretty(
        &Lineage {
            version: LINEAGE_VERSION,
            ..lineage.clone()
        },
        ron::ser::PrettyConfig::default(),
    )
}

#[derive(Debug)]
pub enum LineageError {
    Parse(ron::error::SpannedError),
    Version { found: u32, expected: u32 },
}

impl std::fmt::Display for LineageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(err) => write!(f, "{err}"),
            Self::Version { found, expected } => {
                write!(f, "lineage version {found} (this build reads {expected})")
            }
        }
    }
}

pub fn from_ron(text: &str) -> Result<Lineage, LineageError> {
    let header: Header = ron::from_str(text).map_err(LineageError::Parse)?;
    // Version 1 lacks only the pronoun, which reads as "they"; 2 and older lack the camp, which
    // reads as nothing grown yet; 3 and older lack the purse, which reads as empty.
    // 6 and older lack the box and the lock, which read as none.
    // Version 5 kept the camp's cell sets and wear a number a line: not readable as this form.
    if !(1..=LINEAGE_VERSION).contains(&header.version) || header.version == 5 {
        return Err(LineageError::Version {
            found: header.version,
            expected: LINEAGE_VERSION,
        });
    }
    ron::from_str(text).map_err(LineageError::Parse)
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::base::command::{Command, DamageCause};
    use crate::blueprint::Blueprints;
    use crate::damage::Damage;

    #[test]
    fn a_lock_reads_the_gap_one_size_shorter() {
        let legacy = Legacy {
            keep: 3,
            per: 0,
            gaps: [70, 35, 10]
                .map(|survives| Gap {
                    survives,
                    ..Gap::default()
                })
                .to_vec(),
        };
        let mut life = record(&pit_fighter(), "Ana");
        let odds = |life: &Record| [0, 1, 2].map(|gap| stash_survives(&legacy, life, gap));
        assert!(!life.locked, "no inn stands yet");
        assert_eq!(odds(&life), [70, 35, 10]);
        life.locked = true;
        assert_eq!(odds(&life), [100, 70, 35]);
    }

    fn pit_fighter() -> GameState {
        let data = crate::testkit::blueprints();
        crate::start::new_as(1, data, Some("PitFighter")).unwrap()
    }

    #[test]
    fn a_death_records_its_cause_kit_and_skills() {
        let mut state = pit_fighter();
        let player = state.player();
        state.run(
            Damage {
                target: player,
                amount: 1000,
                cause: DamageCause::Fall,
            }
            .into(),
        );
        assert!(state.fate.over);
        let record = record(&state, "Ana");
        assert_eq!(record.name, "Ana");
        assert_eq!(record.origin.as_deref(), Some("PitFighter"));
        assert_eq!(
            record.ending,
            Ending::Died {
                by: "the fall into the chasm".into()
            }
        );
        assert_eq!(record.place, state.place);
        assert_eq!(record.techniques, ["Trip"], "Headbutt is an ability");
        assert_eq!(record.styles, ["Brawling"]);
        for kit in ["LeatherArmor", "Torch"] {
            assert!(record.gear.contains(&kit.to_string()), "{kit}");
        }
        assert!(!record.skills.is_empty());
        assert!(record.skills.iter().all(|&(_, level)| level > 0));
        assert!(record.skills.is_sorted_by(|a, b| a.1 >= b.1));
    }

    fn level(state: &GameState, skill: &str) -> u32 {
        let id = state.blueprints.skills().id(skill).unwrap();
        crate::skill::level(crate::skill::xp(state.reads(), state.player(), id))
    }

    #[test]
    fn a_memoir_raises_skills_to_a_share_of_theirs_once_and_never_lowers_one() {
        let mut state = pit_fighter();
        let player = state.player();
        let dodge = state.blueprints.skills().id("Dodge").unwrap();
        crate::base::resolve::Mutate::parts::<&mut Skills>(&mut state, player)
            .unwrap()
            .set(dodge, crate::skill::xp_for(3));
        let gap = Gap {
            name: "years".into(),
            weight: 1,
            survives: 0,
            lesson: 50,
            journal: true,
            turn: (0, 0),
            ..Gap::default()
        };
        let record = Record {
            skills: vec![("Bow".into(), 8), ("Dodge".into(), 2), ("Gone".into(), 9)],
            techniques: vec!["PushKick".into(), "NoSuchKick".into()],
            ..life("Ana", &[], &[])
        };
        let book = memoir(&state, &record, &gap).carried_by(player);
        let book = state.spawn(book).unwrap();
        let discovered = state.part::<Discovered>(player).map(|d| d.0.clone());
        state.run(Command::from(crate::verbs::Study {
            actor: player,
            item: book,
        }));
        assert_eq!(level(&state, "Bow"), 4, "half of 8");
        assert_eq!(level(&state, "Dodge"), 3, "above its cap of 1, untouched");
        let known: Vec<String> = crate::technique::known(state.reads(), player)
            .into_iter()
            .filter_map(|t| state.part::<Made>(t).map(|m| m.0.clone()))
            .collect();
        assert!(known.contains(&"PushKick".to_string()), "{known:?}");
        assert!(state.log.recent(6).any(|line| line.starts_with(
            "The memoir of Ana, pit fighter. It ends on turn 0: killed by the goblin's blow."
        )));
        assert_eq!(
            state
                .reads()
                .part::<Discovered>(player)
                .map(|d| d.0.clone()),
            discovered,
            "a lesson has no stakes, so no inspiration"
        );
        state.run(Command::from(crate::verbs::Study {
            actor: player,
            item: book,
        }));
        assert_eq!(
            crate::testkit::last_log(&state),
            "You have nothing more to learn from the memoir of Ana."
        );
    }

    #[test]
    fn a_journal_reveals_what_they_discovered_and_a_ruined_page_teaches_nothing() {
        let mut state = pit_fighter();
        let player = state.player();
        let journal = Spawn::blueprint("Journal")
            .with(Name("journal of Ana".into()))
            .with(Reveals(vec!["Footwork".into()]))
            .carried_by(player);
        let journal = state.spawn(journal).unwrap();
        state.run(Command::from(crate::verbs::Study {
            actor: player,
            item: journal,
        }));
        assert_eq!(crate::testkit::last_log(&state), "You read of Footwork.");
        let footwork = crate::discovery::ideas(&state)
            .into_iter()
            .find(|idea| idea.name == "Footwork")
            .unwrap();
        assert_eq!(footwork.unmet, footwork.missing.len());
        let page = state
            .spawn(Spawn::blueprint("RuinedPage").carried_by(player))
            .unwrap();
        state.run(Command::from(crate::verbs::Study {
            actor: player,
            item: page,
        }));
        assert_eq!(
            crate::testkit::last_log(&state),
            "You find nothing to learn in the ruined page."
        );
    }

    #[test]
    fn a_carried_journal_and_memoir_offer_study_and_a_ruined_page_does_not() {
        let mut state = pit_fighter();
        let player = state.player();
        let journal = Spawn::blueprint("Journal")
            .with(Name("journal of Ana".into()))
            .with(Reveals(vec!["Footwork".into()]))
            .carried_by(player);
        state.spawn(journal).unwrap();
        let again = Spawn::blueprint("Journal")
            .with(Name("journal of Bo".into()))
            .with(Reveals(vec!["Footwork".into()]))
            .carried_by(player);
        let again = state.spawn(again).unwrap();
        let gap = Gap {
            name: "years".into(),
            weight: 1,
            survives: 0,
            lesson: 50,
            journal: true,
            turn: (0, 0),
            ..Gap::default()
        };
        let record = Record {
            skills: vec![("Bow".into(), 8)],
            ..life("Ana", &[], &[])
        };
        let book = memoir(&state, &record, &gap).carried_by(player);
        state.spawn(book).unwrap();
        state
            .spawn(Spawn::blueprint("RuinedPage").carried_by(player))
            .unwrap();
        let studiable: Vec<_> = crate::view::inventory_view(&state)
            .into_iter()
            .filter(|item| item.lesson)
            .map(|item| item.name)
            .collect();
        assert_eq!(studiable.len(), 3, "{studiable:?}");
        assert!(!studiable.iter().any(|name| name.contains("ruined")));
        // A second journal of other hands, naming the same discovery.
        state.run(Command::from(crate::verbs::Study {
            actor: player,
            item: again,
        }));
        assert_eq!(crate::testkit::last_log(&state), "You read of Footwork.");
        let second = state
            .spawn(
                Spawn::blueprint("Journal")
                    .with(Name("journal of Cy".into()))
                    .with(Reveals(vec!["Footwork".into()]))
                    .carried_by(player),
            )
            .unwrap();
        state.run(Command::from(crate::verbs::Study {
            actor: player,
            item: second,
        }));
        assert_eq!(
            crate::testkit::last_log(&state),
            "You read nothing you did not already know."
        );
    }

    #[test]
    fn the_stash_is_what_camp_keeps() {
        let mut state = pit_fighter();
        assert_eq!(state.place, Place::Camp);
        let spot = crate::spawn::Spawn::blueprint("RustyKnife");
        let at = state.part::<Position>(state.player()).map(|p| *p).unwrap();
        state.spawn(spot.at(at.x, at.y)).unwrap();
        let stashed = state
            .spawn(crate::spawn::Spawn::blueprint("Torch"))
            .unwrap();
        state.give(stashed, Stashed(at));
        let mut stash = record(&state, "Ana").stash;
        stash.sort();
        assert_eq!(
            stash,
            ["RustyKnife", "Torch"],
            "the camp floor counts at camp"
        );
        state.place = Place::Floor {
            dungeon: "Caves".into(),
            phase: "Stillness".into(),
            dive: 1,
            floor: 1,
        };
        assert_eq!(
            record(&state, "Ana").stash,
            ["Torch"],
            "a floor's items are not camp's"
        );
    }

    fn data() -> Blueprints {
        crate::testkit::blueprints()
    }

    /// A life that left `stash` at camp and died on a floor with `gear`.
    fn life(name: &str, stash: &[&str], gear: &[&str]) -> Record {
        Record {
            stash: stash.iter().map(|s| s.to_string()).collect(),
            gear: gear.iter().map(|s| s.to_string()).collect(),
            place: Place::Floor {
                dungeon: "Caves".into(),
                phase: "Stillness".into(),
                dive: 1,
                floor: 2,
            },
            ending: Ending::Died {
                by: "the goblin's blow".into(),
            },
            ..record(&pit_fighter(), name)
        }
    }

    const WRITINGS: [&str; 3] = ["Memoir", "Journal", "RuinedPage"];

    /// What lies at camp besides the player, the writings every ruin has, and the inn with
    /// its keeper: (blueprint, x, y), sorted.
    fn ruins(state: &GameState) -> Vec<(String, i32, i32)> {
        let keeper = crate::base::camp::camp(&state.blueprints)
            .and_then(|camp| camp.keeper.as_ref())
            .map(|keeper| keeper.blueprint.clone());
        let inn: Vec<((i32, i32), String)> = crate::base::camp::layout(state)
            .households
            .into_iter()
            .flat_map(|settled| settled.buildings)
            .flat_map(|building| building.pieces)
            .collect();
        let mut found: Vec<(String, i32, i32)> = state
            .reads()
            .select::<(hecs::Entity, &Made, &Position)>()
            .iter()
            .filter(|&(entity, made, _)| {
                entity != state.player() && !WRITINGS.contains(&made.0.as_str())
            })
            .map(|(_, made, at)| (made.0.clone(), at.x, at.y))
            .filter(|(name, x, y)| {
                Some(name) != keeper.as_ref()
                    && !inn.iter().any(|(at, id)| (at, id) == (&(*x, *y), name))
            })
            .collect();
        found.sort();
        found
    }

    fn new_game(seed: u64, records: &[Record]) -> GameState {
        crate::start::new_in_lineage(seed, data(), Some("PitFighter"), records).unwrap()
    }

    /// Where the phase wheel stands after a life's gap, as places past the first phase.
    fn turned_by(gap: &Gap, seed: u64) -> usize {
        let legacy = Legacy {
            keep: 3,
            per: 0,
            gaps: vec![gap.clone()],
        };
        let blueprints = crate::base::legacy::with_legacy(data(), legacy).unwrap();
        let state = crate::start::new_in_lineage(
            seed,
            blueprints,
            Some("PitFighter"),
            &[life("Ana", &[], &[])],
        )
        .unwrap();
        crate::base::phase::list(&state.blueprints)
            .iter()
            .position(|phase| phase.key == state.phase)
            .unwrap()
    }

    #[test]
    fn the_gap_turns_the_phase_by_a_roll_within_its_range_on_each_gap() {
        let shipped = crate::base::legacy::legacy(&data()).clone();
        let round = crate::base::phase::list(&data()).len();
        for gap in &shipped.gaps {
            let (least, most) = (gap.turn.0 as usize, gap.turn.1 as usize);
            let mut seen = std::collections::BTreeSet::new();
            for seed in crate::testkit::seeds(8, 40) {
                let at = turned_by(gap, seed);
                let places = (0..=most).find(|places| places % round == at && *places >= least);
                assert!(
                    places.is_some(),
                    "gap {:?}: {at} is out of {least}..={most}",
                    gap.name
                );
                seen.insert(at);
            }
            if least != most {
                assert!(seen.len() > 1, "gap {:?} always rolls {seen:?}", gap.name);
            }
        }
        let gap = &shipped.gaps[0];
        assert_eq!(
            turned_by(gap, 3),
            turned_by(gap, 3),
            "the same seed rolls the same"
        );
    }

    #[test]
    fn a_first_life_has_no_gap_behind_it_and_the_phase_stays() {
        let state = new_game(4, &[]);
        assert_eq!(
            state.phase,
            crate::base::phase::list(&state.blueprints)[0].key
        );
    }

    #[test]
    fn a_backwards_turn_range_is_refused() {
        let mut gap = crate::base::legacy::legacy(&data()).gaps[0].clone();
        gap.turn = (3, 1);
        let loaded = crate::base::legacy::with_legacy(
            data(),
            Legacy {
                keep: 1,
                per: 0,
                gaps: vec![gap],
            },
        );
        assert!(matches!(loaded, Err(BlueprintError::BadLegacy(why)) if why.contains("backwards")));
    }

    #[test]
    fn no_records_give_todays_camp() {
        assert!(ruins(&new_game(1, &[])).is_empty());
    }

    #[test]
    fn the_same_seed_and_records_give_the_same_ruins() {
        let records = [life("Ana", &["Torch", "RustyKnife", "Quiver"], &[])];
        assert_eq!(ruins(&new_game(4, &records)), ruins(&new_game(4, &records)));
    }

    #[test]
    fn ruins_stand_at_the_spot_nearest_the_fire_and_say_how_long_ago() {
        let state = new_game(4, &[life("Ana", &[], &[])]);
        let spot = crate::base::camp::camp(&state.blueprints).unwrap().ruins[0];
        assert_eq!(
            ruins(&state),
            [("AbandonedCamp".to_string(), spot.0, spot.1)]
        );
        let note = state
            .reads()
            .select::<(&Note, &Made)>()
            .iter()
            .find(|(_, made)| made.0 == "AbandonedCamp")
            .map(|(note, _)| note.0.clone())
            .unwrap();
        let gaps: Vec<String> = crate::base::legacy::legacy(&state.blueprints)
            .gaps
            .iter()
            .map(|gap| format!("An abandoned camp, left {} ago.", gap.name))
            .collect();
        assert!(gaps.contains(&note), "{note}");
    }

    /// Looking at a ruin shows its epitaph under its name, then its note; the teller is rolled
    /// with the world, so other worlds tell it otherwise.
    #[test]
    fn a_ruin_looked_at_tells_its_epitaph() {
        let records = [life("Ana", &[], &["Torch"])];
        let mut told = std::collections::BTreeSet::new();
        let mut tempers = std::collections::BTreeSet::new();
        for seed in 0..20 {
            let state = new_game(seed, &records);
            let spot = crate::base::camp::camp(&state.blueprints).unwrap().ruins[0];
            let epitaph = state
                .reads()
                .select::<&crate::telling::Epitaph>()
                .iter()
                .next()
                .cloned()
                .unwrap();
            let text = crate::base::telling::epitaph::tell(
                &epitaph,
                crate::base::telling::telling(&state.blueprints),
            )
            .text();
            let seen = crate::lore::inspect(&state, spot).unwrap();
            assert_eq!(seen.lines.first(), Some(&text), "the epitaph comes first");
            assert!(seen.lines.len() >= 2, "and the note after it: {seen:?}");
            tempers.extend(epitaph.speaker.temper);
            told.insert(text);
        }
        assert!(tempers.len() > 1, "one temper in 20 worlds: {tempers:?}");
        assert!(told.len() > 1, "one epitaph in 20 worlds: {told:?}");
    }

    #[test]
    fn unknown_names_and_gear_from_a_floor_death_are_not_spawned() {
        let records = [life("Ana", &["NoSuchThing"; 20], &["Torch"; 20])];
        for seed in 0..10 {
            let names: Vec<String> = ruins(&new_game(seed, &records))
                .into_iter()
                .map(|(name, ..)| name)
                .collect();
            assert_eq!(names, ["AbandonedCamp"], "seed {seed}");
        }
    }

    #[test]
    fn gear_is_left_when_the_death_was_at_camp() {
        let at_camp = Record {
            place: Place::Camp,
            ..life("Ana", &[], &["Torch"; 20])
        };
        let torches = ruins(&new_game(4, &[at_camp]))
            .iter()
            .filter(|(name, ..)| name == "Torch")
            .count();
        assert!(torches > 0);
    }

    /// The writing a camp holds: (blueprint, name, what it reveals).
    fn writings(state: &GameState) -> Vec<(String, String, Option<Vec<String>>)> {
        state
            .reads()
            .select::<(&Made, &Name, Option<&Reveals>)>()
            .iter()
            .filter(|(made, ..)| ["Journal", "RuinedPage"].contains(&made.0.as_str()))
            .map(|(made, name, reveals)| {
                (made.0.clone(), name.0.clone(), reveals.map(|r| r.0.clone()))
            })
            .collect()
    }

    #[test]
    fn a_gap_without_a_journal_leaves_a_ruined_page_that_reveals_the_first_discovery() {
        let known = Record {
            discoveries: vec!["Footwork".into(), "Fencing".into()],
            ..life("Ana", &[], &[])
        };
        let gaps = crate::base::legacy::legacy(&data()).gaps.clone();
        let (mut journals, mut pages) = (0, 0);
        for seed in 0..60 {
            let state = new_game(seed, std::slice::from_ref(&known));
            let spot = crate::base::camp::camp(&state.blueprints).unwrap().ruins[0];
            let gap = state
                .reads()
                .select::<(&Note, &Position)>()
                .iter()
                .find(|(_, at)| (at.x, at.y) == spot)
                .and_then(|(note, _)| gaps.iter().find(|g| note.0.contains(&g.name)).cloned())
                .unwrap();
            let found = writings(&state);
            let kinds: Vec<&str> = found.iter().map(|w| w.0.as_str()).collect();
            if gap.journal {
                journals += 1;
                assert_eq!(kinds, ["Journal"], "seed {seed}");
                assert_eq!(found[0].2, Some(known.discoveries.clone()));
            } else {
                pages += 1;
                assert_eq!(kinds, ["RuinedPage"], "seed {seed}");
                assert_eq!(found[0].1, "ruined page of Ana");
                assert_eq!(found[0].2, Some(vec!["Footwork".to_string()]));
            }
        }
        assert!(
            journals > 0 && pages > 0,
            "{journals} journals, {pages} pages"
        );
    }

    /// A writing: blueprint, name, what it reveals, x, y.
    type Placed = (String, String, Option<Vec<String>>, i32, i32);

    /// Every writing with where it lies, so a journal's place and words are compared too.
    fn writings_placed(state: &GameState) -> Vec<Placed> {
        let mut found: Vec<_> = state
            .reads()
            .select::<(&Made, &Name, Option<&Reveals>, &Position)>()
            .iter()
            .filter(|(made, ..)| WRITINGS.contains(&made.0.as_str()))
            .map(|(made, name, reveals, at)| {
                (
                    made.0.clone(),
                    name.0.clone(),
                    reveals.map(|r| r.0.clone()),
                    at.x,
                    at.y,
                )
            })
            .collect();
        found.sort();
        found
    }

    #[test]
    fn the_same_seed_and_records_give_the_same_ruins_writings_included() {
        let stash = ["Torch", "RustyKnife", "Quiver", "Torch", "Torch"];
        let known = Record {
            discoveries: vec!["Footwork".into(), "Fencing".into()],
            ..life("Ana", &stash, &["Torch"; 4])
        };
        let bare = life("Ana", &stash, &["Torch"; 4]);
        for seed in 0..20 {
            let again = new_game(seed, std::slice::from_ref(&known));
            let once = new_game(seed, std::slice::from_ref(&known));
            assert_eq!(
                writings_placed(&once),
                writings_placed(&again),
                "seed {seed}"
            );
            assert_eq!(ruins(&once), ruins(&again), "seed {seed}");
            // Writing draws nothing from the legacy stream: what survives of the
            // stash is the same whether or not the life left a discovery.
            let none = new_game(seed, std::slice::from_ref(&bare));
            assert_eq!(ruins(&once), ruins(&none), "seed {seed}");
        }
    }

    #[test]
    fn a_ruined_page_of_a_known_discovery_still_crumbles() {
        // Per the plan's Decisions: studying a `Crumbles` item that got past the `Studied`
        // check uses it up, whatever it taught; the page is gone either way.
        let mut state = pit_fighter();
        let player = state.player();
        let journal = Spawn::blueprint("Journal")
            .with(Name("journal of Ana".into()))
            .with(Reveals(vec!["Footwork".into()]))
            .carried_by(player);
        let journal = state.spawn(journal).unwrap();
        state.run(Command::from(crate::verbs::Study {
            actor: player,
            item: journal,
        }));
        let page = Spawn::blueprint("RuinedPage")
            .with(Name("ruined page of Bo".into()))
            .with(Reveals(vec!["Footwork".into()]))
            .carried_by(player);
        let page = state.spawn(page).unwrap();
        state.run(Command::from(crate::verbs::Study {
            actor: player,
            item: page,
        }));
        let log: Vec<String> = state.log.recent(4).cloned().collect();
        assert!(
            log.contains(&"You read nothing you did not already know.".to_string()),
            "{log:?}"
        );
        assert_eq!(
            crate::testkit::last_log(&state),
            "It falls apart in your hands."
        );
        assert!(state.reads().entity(page).is_none());
    }

    #[test]
    fn a_record_with_no_discovery_leaves_no_journal_and_no_page() {
        for seed in 0..20 {
            let state = new_game(seed, &[life("Ana", &[], &[])]);
            assert!(writings(&state).is_empty(), "seed {seed}");
        }
    }

    #[test]
    fn studying_a_ruined_page_reveals_its_discovery_and_it_crumbles() {
        let mut state = pit_fighter();
        let player = state.player();
        let study = |state: &mut GameState, who: &str| {
            let page = Spawn::blueprint("RuinedPage")
                .with(Name(format!("ruined page of {who}")))
                .with(Reveals(vec!["Footwork".into()]))
                .carried_by(player);
            let page = state.spawn(page).unwrap();
            state.run(Command::from(crate::verbs::Study {
                actor: player,
                item: page,
            }));
            page
        };
        let first = study(&mut state, "Ana");
        let log: Vec<String> = state.log.recent(4).cloned().collect();
        assert!(
            log.contains(&"You read of Footwork.".to_string()),
            "{log:?}"
        );
        assert_eq!(
            crate::testkit::last_log(&state),
            "It falls apart in your hands."
        );
        assert!(state.reads().entity(first).is_none());
        // A page of another life is its own kind.
        let second = study(&mut state, "Bo");
        assert_eq!(
            crate::testkit::last_log(&state),
            "It falls apart in your hands."
        );
        assert!(state.reads().entity(second).is_none());
        let studied = state.part::<crate::entity::Studied>(player).unwrap();
        assert!(studied.0.contains(&"ruined page of Ana".to_string()));
        assert!(studied.0.contains(&"ruined page of Bo".to_string()));
    }

    #[test]
    fn older_ruins_are_never_better_kept() {
        let full = ["Torch"; 30];
        let records = [life("New", &full, &[]), life("Old", &full, &[])];
        let spots = crate::base::camp::camp(&data()).unwrap().ruins.clone();
        let near = |state: &GameState, spot: (i32, i32)| {
            ruins(state)
                .iter()
                .filter(|(name, x, y)| {
                    name == "Torch" && (x - spot.0).abs() <= 1 && (y - spot.1).abs() <= 1
                })
                .count()
        };
        for seed in 0..20 {
            let state = new_game(seed, &records);
            let gap_at = |spot: (i32, i32)| {
                state
                    .reads()
                    .select::<(&Note, &Position)>()
                    .iter()
                    .find(|(_, at)| (at.x, at.y) == spot)
                    .and_then(|(note, _)| {
                        let gaps = &crate::base::legacy::legacy(&state.blueprints).gaps;
                        gaps.iter().position(|gap| note.0.contains(&gap.name))
                    })
                    .unwrap()
            };
            let gaps = [gap_at(spots[0]), gap_at(spots[1])];
            assert!(gaps[0] <= gaps[1], "seed {seed}: {gaps:?}");
            assert!(
                near(&state, spots[0]) + near(&state, spots[1]) > 0,
                "seed {seed}"
            );
        }
    }

    #[test]
    fn writings_are_never_found_lying_about() {
        let data = data();
        let pool: Vec<&str> = data
            .items()
            .into_iter()
            .filter_map(|id| data.by_id(id).map(|bp| bp.name.as_str()))
            .collect();
        for writing in WRITINGS {
            assert!(!pool.contains(&writing), "{writing}");
        }
        assert!(pool.contains(&"Torch"));
    }

    #[test]
    fn kept_lives_need_a_gap() {
        let legacy = Legacy {
            keep: 1,
            per: 0,
            gaps: Vec::new(),
        };
        assert!(check(&legacy).is_err());
    }

    #[test]
    fn a_living_character_is_recorded_as_abandoned() {
        assert_eq!(record(&pit_fighter(), "Ana").ending, Ending::Abandoned);
    }

    #[test]
    fn a_lineage_round_trips_newest_first_and_trimmed() {
        let state = pit_fighter();
        let one = record(&state, "One");
        let mut records = Vec::new();
        for name in ["A", "B", "C", "D"] {
            add(
                &mut records,
                Record {
                    name: name.into(),
                    ..one.clone()
                },
                crate::base::legacy::legacy(&state.blueprints),
            );
        }
        let names: Vec<&str> = records.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["D", "C", "B"]);
        let lineage = Lineage {
            records,
            ..Default::default()
        };
        let text = to_ron(&lineage).unwrap();
        assert_eq!(from_ron(&text).unwrap().records, lineage.records);
    }

    /// The ornament bar rides in the lineage: a record keeps the bar its death was told under,
    /// the next life starts from that bar with the death's own ornament added, and a record
    /// told under a bar never takes what the bar holds.
    #[test]
    fn the_ornament_bar_survives_a_save_and_a_new_life() {
        let blueprints = data();
        let facts = crate::telling::samples::rich().facts;
        let dead = |seed: u64, bar: Vec<Option<String>>| Record {
            facts: Some(facts.clone()),
            seed,
            bar,
            ..life("Ana", &[], &[])
        };
        let (seed, ornament) = (0..2000)
            .find_map(|seed| {
                let telling = telling_of(&blueprints, &dead(seed, Vec::new()))?;
                telling.ornament.map(|id| (seed, id))
            })
            .expect("some telling carries an ornament");
        // Told under a bar that holds it, the same death takes another or none.
        let barred = dead(seed, vec![Some(ornament.clone())]);
        let again = telling_of(&blueprints, &barred).unwrap();
        assert_ne!(again.ornament.as_ref(), Some(&ornament));

        let first = dead(seed, Vec::new());
        let records = vec![first];
        let lineage = Lineage {
            records,
            ..Default::default()
        };
        let text = to_ron(&lineage).unwrap();
        let loaded = from_ron(&text).unwrap().records;
        assert_eq!(loaded, lineage.records);
        let after = bar(&blueprints, &loaded);
        // The death's ornament, then its life line's if it has one: each is a telling.
        let account = telling_of(&blueprints, &loaded[0]).unwrap();
        let mut held_bar = vec![Some(ornament.clone())];
        if let Some(life) = life_of(&blueprints, &loaded[0], &account) {
            held_bar.push(life.ornament);
        }
        assert_eq!(after.ornaments, held_bar);
        // The angles ride with it.
        let angle = telling_of(&blueprints, &loaded[0]).map(|told| told.angle);
        assert_eq!(after.recent, Vec::from_iter(angle.clone()));
        let state = new_game(1, &loaded);
        let held = state.part::<crate::telling::Bar>(state.player()).unwrap();
        assert_eq!(*held, after);
        // The next death records the bar it was told under.
        assert_eq!(record(&state, "Next").bar, held_bar);
        assert_eq!(record(&state, "Next").recent, Vec::from_iter(angle));
        // And the bar never grows past its window.
        let long = Record {
            bar: vec![None; crate::telling::tell::BAR],
            ..loaded[0].clone()
        };
        assert_eq!(
            bar(&blueprints, &[long]).ornaments.len(),
            crate::telling::tell::BAR
        );
    }

    /// A death of the goblin's blow with these extra facts, `Depth` and a `Skill` named `skill`.
    fn lived(seed: u64, depth: bool, skill: &str) -> Record {
        use crate::telling::{Fact, Facts, SkillKind, Weighed};
        let mut list = vec![Weighed {
            fact: Fact::Blow {
                by: "the goblin's blow".into(),
                amount: 5,
                who: Some("goblin".into()),
                fall: false,
                bled: false,
            },
            weight: 41,
        }];
        if depth {
            list.push(Weighed {
                fact: Fact::Depth {
                    dungeon: "Caves".into(),
                    floor: 2,
                    deepest: false,
                },
                weight: 30,
            });
        }
        list.push(Weighed {
            fact: Fact::Skill {
                name: skill.into(),
                level: 9,
                kind: SkillKind::Melee,
            },
            weight: 30,
        });
        Record {
            facts: Some(Facts(list)),
            seed,
            ..life("Ana", &[], &[])
        }
    }

    fn worded_skill(blueprints: &Blueprints) -> String {
        crate::base::telling::telling(blueprints).skills[0]
            .name
            .clone()
    }

    /// The life tells what the account left out, and no fact twice.
    #[test]
    fn the_life_tells_no_fact_the_account_stated() {
        use crate::telling::Key;
        let blueprints = data();

        let skill = worded_skill(&blueprints);
        let (mut told_life, mut left_out) = (0, 0);
        for seed in crate::testkit::seeds(60, 600) {
            // Alternately a death that tells its depth and one that leaves it out.
            let record = if seed % 2 == 0 {
                lived(seed, true, &skill)
            } else {
                Record {
                    facts: Some(crate::telling::samples::tired_archer().facts),
                    seed,
                    ..life("Ana", &[], &[])
                }
            };
            let account = telling_of(&blueprints, &record).unwrap();
            let stated = account.stated();
            let Some(life) = life_of(&blueprints, &record, &account) else {
                assert!(
                    stated.contains(&Key::Depth) && stated.contains(&Key::Skill),
                    "seed {seed}: a Depth or Skill the account left out went untold"
                );
                continue;
            };
            told_life += 1;
            for key in life.stated() {
                assert!(
                    matches!(key, Key::Depth | Key::Skill),
                    "seed {seed}: {key:?}"
                );
                assert!(!stated.contains(&key), "seed {seed}: {key:?} told twice");
            }
            left_out += usize::from(!stated.contains(&Key::Depth));
            assert_eq!(life.lines.len(), 1, "seed {seed}: one sentence");
        }
        assert!(told_life > 0, "no life line was told");
        assert!(
            left_out > 0,
            "the account always stated Depth ({told_life} lives)"
        );
    }

    /// No dungeon and no skill: nothing to tell, so no life line.
    #[test]
    fn a_death_outside_a_dungeon_with_no_skill_has_no_life_line() {
        let blueprints = data();
        for seed in 0..50 {
            let mut record = lived(seed, false, "Blunt");
            if let Some(facts) = record.facts.as_mut() {
                facts
                    .0
                    .retain(|weighed| weighed.fact.key() != crate::telling::Key::Skill);
            }
            let account = telling_of(&blueprints, &record).unwrap();
            assert!(life_of(&blueprints, &record, &account).is_none());
            assert_eq!(summary(&blueprints, &record).life, None);
        }
        // And none for a record with no facts.
        let old = Record {
            facts: None,
            ..life("Ana", &[], &[])
        };
        assert_eq!(summary(&blueprints, &old).life, None);
    }

    /// The life is a telling of the same narrator: it never carries what the account's bar
    /// holds, and never what the account just carried.
    #[test]
    fn the_life_never_carries_an_ornament_barred_by_the_account() {
        let blueprints = data();
        let skill = worded_skill(&blueprints);
        let mut ornamented = 0;
        for seed in crate::testkit::seeds(60, 600) {
            let record = lived(seed, true, &skill);
            let account = telling_of(&blueprints, &record).unwrap();
            let Some(life) = life_of(&blueprints, &record, &account) else {
                continue;
            };
            let Some(ornament) = life.ornament else {
                continue;
            };
            ornamented += 1;
            assert_ne!(Some(&ornament), account.ornament.as_ref(), "seed {seed}");
            assert!(!record.bar.contains(&Some(ornament)), "seed {seed}");
        }
        assert!(ornamented > 0, "no life line took an ornament");
        // Told under a bar that holds every ornament, neither takes one.
        let all: Vec<Option<String>> = crate::base::telling::telling(&blueprints)
            .ornaments
            .iter()
            .map(|o| Some(o.id.clone()))
            .collect();
        for seed in crate::testkit::seeds(30, 300) {
            let record = Record {
                bar: all.clone(),
                ..lived(seed, true, &skill)
            };
            let account = telling_of(&blueprints, &record).unwrap();
            let life = life_of(&blueprints, &record, &account);
            assert!(
                life.is_none_or(|life| life.ornament.is_none()),
                "seed {seed}"
            );
        }
    }

    #[test]
    fn another_version_is_refused_before_its_layout_is_read() {
        let text = "(version: 0, records: [(nonsense: true)])";
        assert!(matches!(
            from_ron(text),
            Err(LineageError::Version { found: 0, .. })
        ));
    }
}

#[cfg(test)]
mod epitaph_tests {
    use super::*;
    use crate::base::blueprints::Blueprints;
    use crate::base::telling::samples;
    use crate::base::telling::tell::{Line, Telling, tell};
    use crate::base::telling::words::{Occasion, Temper, Words};

    fn data() -> Blueprints {
        crate::testkit::blueprints()
    }

    /// A life that died below, with a rich death's facts, as the lineage keeps it.
    fn died_below() -> Record {
        let state = crate::start::new_as(1, data(), Some("Wanderer")).unwrap();
        Record {
            place: Place::Floor {
                dungeon: "Caves".into(),
                phase: "Stillness".into(),
                dive: 1,
                floor: 3,
            },
            ending: Ending::Died {
                by: "the goblin's blow".into(),
            },
            facts: Some(samples::rich().facts),
            seed: 11,
            ..record(&state, "Ana")
        }
    }

    fn told(telling: &Telling) -> Vec<Key> {
        telling.lines.iter().flat_map(Line::facts).collect()
    }

    #[test]
    fn an_epitaph_for_a_life_that_died_below_states_no_fact_from_below() {
        let blueprints = data();
        let life = died_below();
        let gaps = crate::base::legacy::legacy(&blueprints).gaps.clone();
        for world in 0..200 {
            let gap = usize::try_from(world).unwrap() % gaps.len();
            let epitaph = epitaph(&blueprints, &life, world, gap, &gaps[gap].name).unwrap();
            let telling = crate::base::telling::epitaph::tell(
                &epitaph,
                crate::base::telling::telling(&blueprints),
            );
            assert!(!telling.lines.is_empty(), "told nothing: {epitaph:?}");
            for key in told(&telling) {
                assert!(
                    CAMP_KNOWS.contains(&key),
                    "told {key:?}: {}",
                    telling.text()
                );
            }
            assert!(
                !telling.text().contains(['{', '}', '!']),
                "{}",
                telling.text()
            );
        }
    }

    #[test]
    fn a_life_that_ended_at_camp_is_known_wholly() {
        let blueprints = data();
        let life = Record {
            place: Place::Camp,
            ..died_below()
        };
        let epitaph = epitaph(&blueprints, &life, 3, 0, "a season").unwrap();
        assert_eq!(epitaph.speaker.know, Know::All);
        assert!(epitaph.facts.of(Key::NotBack).is_none());
        assert!(epitaph.facts.of(Key::Blow).is_some());
    }

    /// Tempers of the test's own, each leaning hard to one angle.
    fn leaning(words: &Words) -> Words {
        let temper = |name: &str, angle: &str| Temper {
            name: name.into(),
            angles: vec![(angle.into(), 1000)],
            tics: Vec::new(),
        };
        Words {
            tempers: vec![temper("a", "went-down"), temper("b", "what-they-had")],
            ..words.clone()
        }
    }

    #[test]
    fn two_tempers_given_the_same_record_choose_different_angles_more_often_than_not() {
        let blueprints = data();
        let words = leaning(crate::base::telling::telling(&blueprints));
        let facts = of_life(&blueprints, &died_below(), 1, "years");
        let about = About {
            name: "Ana".into(),
            pronoun: crate::entity::Pronoun::She,
            dungeon: Some("the Caves".into()),
        };
        let know = || Know::Only(CAMP_KNOWS.to_vec());
        let (a, b) = (
            Speaker::person("a", know(), Vec::new()),
            Speaker::person("b", know(), Vec::new()),
        );
        let differ = (0..100)
            .filter(|&seed| {
                tell(&words, Occasion::Ruin, &about, &facts, &a, seed).angle
                    != tell(&words, Occasion::Ruin, &about, &facts, &b, seed).angle
            })
            .count();
        assert!(differ > 50, "the same angle {} times in 100", 100 - differ);
    }

    #[test]
    fn tics_obey_the_ornament_budget() {
        let blueprints = data();
        let words = crate::base::telling::telling(&blueprints);
        let facts = of_life(&blueprints, &died_below(), 1, "years");
        let life = died_below();
        let mut used = 0;
        for temper in &words.tempers {
            let tics: Vec<String> = temper
                .tics
                .iter()
                .take(TICS)
                .map(|t| t.id.clone())
                .collect();
            let mut speaker = Speaker::person(&temper.name, Know::Only(CAMP_KNOWS.to_vec()), tics);
            let about = epitaph(&blueprints, &life, 0, 0, "a season").unwrap().about;
            for seed in 0..500 {
                let telling = tell(words, Occasion::Ruin, &about, &facts, &speaker, seed);
                if let Some(tic) = &telling.ornament {
                    used += 1;
                    assert!(speaker.tics.contains(tic), "{tic} is not {}'s", temper.name);
                    assert!(
                        !speaker.bar.iter().flatten().any(|barred| barred == tic),
                        "{tic} inside its bar"
                    );
                }
                crate::base::telling::tell::used(&mut speaker, &telling);
            }
        }
        assert!(used > 0, "no tic was ever used");
    }
}
