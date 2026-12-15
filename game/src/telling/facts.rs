//! Facts (docs/plans/telling.md, Decisions, A fact is typed and weighed; The facts of a
//! death): what happened, gathered by code from the simulation and the ledger, each with a
//! weight saying how much it mattered. Told text may state these and nothing else.

use serde::{Deserialize, Serialize};

use super::ledger::{Blow, Exchange, Landed, Ledger, Pool, Who};
use crate::entity::{Deepest, Health};
use crate::skill::Domain;
use crate::state::GameState;

/// What a skill does in a fight, as the facts need it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkillKind {
    Melee,
    Ranged,
    Spell,
    Other,
}

impl SkillKind {
    /// Whether it is done from afar.
    #[must_use]
    pub fn reaches(self) -> bool {
        matches!(self, Self::Ranged | Self::Spell)
    }
}

/// One thing that happened, with its numbers and names. The upper arms are things that
/// happened; from `Hurt` on they are readings of the fight as a whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fact {
    /// The killing blow: what struck it ("the goblin's blow") and how much it took.
    Blow {
        by: String,
        amount: i32,
        /// The creature that struck it, by its bare name ("goblin"); `None` for terrain,
        /// bleeding or the character's own doing, which only `by` can word.
        who: Option<String>,
        /// It was a fall, which the character did to themselves: told as something they did.
        #[serde(default)]
        fall: bool,
        /// It was a bleed: told as bleeding out, whoever gave it. A flag beside `fall`
        /// rather than one enum, so records already kept read as not bled.
        #[serde(default)]
        bled: bool,
    },
    /// Enemies beside the character beyond the first.
    Numbers(u32),
    /// Pools used this fight and at nil at the end.
    Spent(Vec<Pool>),
    Asleep,
    JustWoken,
    /// At most one free tile beside the character.
    Cornered {
        free: u32,
    },
    /// `missed` of the last `of` attacks at good odds failed.
    BadLuck {
        missed: u32,
        of: u32,
    },
    /// Hits landed on the killer, for a total that barely scratched it.
    NoEffect {
        hits: u32,
        damage: i32,
    },
    /// The best skill works from afar and the killer stood beside them.
    OutOfReach {
        skill: String,
    },
    /// The last moves each ended further from the killer.
    Fled,
    /// Terrain, bleeding or the character's own spell killed them.
    OwnDoing,
    /// In a dungeon; `deepest` when no earlier life of the lineage went further in it.
    Depth {
        dungeon: String,
        floor: u32,
        deepest: bool,
    },
    Skill {
        name: String,
        level: u32,
        kind: SkillKind,
    },
    /// Health entering the fight, under half.
    Hurt {
        health: i32,
    },
    /// The fight began on their terms.
    Favoured,
    /// Worn down across fights: fights since health was full, turns under a third.
    Worn {
        fights: u32,
        turns: u32,
    },
    /// No blow of the fight took over a third of full health.
    NoBigBlow,
    /// Well and unspent when the fight began.
    Fresh,
    /// Over in a few exchanges, or one big blow.
    Quick,
    /// The killer was under a fifth of its health.
    Nearly,
    /// Low on health for `turns` with a way out, not taken.
    Stayed {
        turns: u32,
    },
    /// The lineage's deepest floor, reached hurt or spent.
    Beyond,
    // What camp knows of a life (a ruin's epitaph): the facts below are no death's.
    /// They went down into this dungeon (by key, named as `Depth` is).
    WentDown {
        dungeon: String,
    },
    /// They did not come back up.
    NotBack,
    /// The origin they came as, by its name ("Hedge mage").
    Origin {
        name: String,
    },
    /// A thing they carried, by its name ("short bow").
    Carried {
        item: String,
    },
    /// How long ago the life ended, by the gap's name ("years"): the teller's distance.
    Ago {
        gap: String,
    },
    /// The teller only heard it: they were not there when it happened.
    Hearsay,
    // What a floor shows on arrival (docs/plans/telling.md, A floor's arrival is observed):
    // each names a family, by the blueprint whose traces word it.
    /// Members of the family live on the floor.
    Dwellers {
        family: String,
        band: Band,
    },
    /// Members of it are asleep.
    Sleeping {
        family: String,
        band: Band,
    },
    /// Members of it are awake: a patrol.
    Roaming {
        family: String,
        band: Band,
    },
    /// It lives on no earlier floor of this dungeon in this phase.
    New {
        family: String,
    },
    /// The player's beast lore has not sighted it: no line may name it.
    Unknown {
        family: String,
    },
    /// Ground the player sees on arriving (docs/plans/strata.md, The arrival is told from
    /// the ground), by its `what` (`water`, `chasm`, `grass`, `barricade`, `fire`, `tunnel`).
    Ground {
        what: String,
        band: Band,
    },
}

/// How many, as a visitor would say it: never a digit (docs/plans/telling.md, A floor's
/// arrival is observed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Band {
    /// One or two.
    Few,
    /// Three to five.
    Several,
    /// Six or more.
    Many,
}

impl Band {
    #[must_use]
    pub fn of(count: usize) -> Self {
        match count {
            0..=2 => Self::Few,
            3..=5 => Self::Several,
            _ => Self::Many,
        }
    }
}

/// Which fact a fact is, without its numbers: what angles and fragments name in data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Key {
    Blow,
    Numbers,
    Spent,
    Asleep,
    JustWoken,
    Cornered,
    BadLuck,
    NoEffect,
    OutOfReach,
    Fled,
    OwnDoing,
    Depth,
    Skill,
    Hurt,
    Favoured,
    Worn,
    NoBigBlow,
    Fresh,
    Quick,
    Nearly,
    Stayed,
    Beyond,
    WentDown,
    NotBack,
    Origin,
    Carried,
    Ago,
    Hearsay,
    Dwellers,
    Sleeping,
    Roaming,
    New,
    Unknown,
    Ground,
}

impl Key {
    /// Every key, in the order things happen: the state going in, the fight, the blow, what
    /// it amounted to. The planner lays out facts no angle placed in this order.
    pub const ALL: [Self; 34] = [
        Self::Origin,
        Self::Carried,
        Self::Asleep,
        Self::JustWoken,
        Self::Hurt,
        Self::Fresh,
        Self::Favoured,
        Self::Worn,
        Self::Skill,
        Self::Numbers,
        Self::Spent,
        Self::BadLuck,
        Self::NoEffect,
        Self::OutOfReach,
        Self::Fled,
        Self::Cornered,
        Self::Stayed,
        Self::NoBigBlow,
        Self::Quick,
        Self::Nearly,
        Self::Blow,
        Self::OwnDoing,
        Self::Depth,
        Self::Beyond,
        Self::WentDown,
        Self::NotBack,
        Self::Hearsay,
        Self::Ago,
        Self::Ground,
        Self::Dwellers,
        Self::New,
        Self::Roaming,
        Self::Sleeping,
        Self::Unknown,
    ];

    /// The keys of a floor's arrival, the ones its traces word.
    pub const ARRIVAL: [Self; 6] = [
        Self::Ground,
        Self::Dwellers,
        Self::New,
        Self::Roaming,
        Self::Sleeping,
        Self::Unknown,
    ];

    /// The keys of a floor's families, the ones its arrival angles tell.
    pub const FAMILIES: [Self; 5] = [
        Self::Dwellers,
        Self::New,
        Self::Roaming,
        Self::Sleeping,
        Self::Unknown,
    ];

    /// Where it falls in the order things happen.
    #[must_use]
    pub fn order(self) -> usize {
        Self::ALL.iter().position(|&key| key == self).unwrap_or(0)
    }
}

impl Fact {
    #[must_use]
    pub fn key(&self) -> Key {
        match self {
            Self::Blow { .. } => Key::Blow,
            Self::Numbers(_) => Key::Numbers,
            Self::Spent(_) => Key::Spent,
            Self::Asleep => Key::Asleep,
            Self::JustWoken => Key::JustWoken,
            Self::Cornered { .. } => Key::Cornered,
            Self::BadLuck { .. } => Key::BadLuck,
            Self::NoEffect { .. } => Key::NoEffect,
            Self::OutOfReach { .. } => Key::OutOfReach,
            Self::Fled => Key::Fled,
            Self::OwnDoing => Key::OwnDoing,
            Self::Depth { .. } => Key::Depth,
            Self::Skill { .. } => Key::Skill,
            Self::Hurt { .. } => Key::Hurt,
            Self::Favoured => Key::Favoured,
            Self::Worn { .. } => Key::Worn,
            Self::NoBigBlow => Key::NoBigBlow,
            Self::Fresh => Key::Fresh,
            Self::Quick => Key::Quick,
            Self::Nearly => Key::Nearly,
            Self::Stayed { .. } => Key::Stayed,
            Self::Beyond => Key::Beyond,
            Self::WentDown { .. } => Key::WentDown,
            Self::NotBack => Key::NotBack,
            Self::Origin { .. } => Key::Origin,
            Self::Carried { .. } => Key::Carried,
            Self::Ago { .. } => Key::Ago,
            Self::Hearsay => Key::Hearsay,
            Self::Dwellers { .. } => Key::Dwellers,
            Self::Sleeping { .. } => Key::Sleeping,
            Self::Roaming { .. } => Key::Roaming,
            Self::New { .. } => Key::New,
            Self::Unknown { .. } => Key::Unknown,
            Self::Ground { .. } => Key::Ground,
        }
    }

    /// The family a floor's fact is about.
    #[must_use]
    pub fn family(&self) -> Option<&str> {
        match self {
            Self::Dwellers { family, .. }
            | Self::Sleeping { family, .. }
            | Self::Roaming { family, .. }
            | Self::New { family }
            | Self::Unknown { family } => Some(family),
            _ => None,
        }
    }

    /// How many of the family it counts.
    #[must_use]
    pub fn band(&self) -> Option<Band> {
        match self {
            Self::Dwellers { band, .. }
            | Self::Sleeping { band, .. }
            | Self::Roaming { band, .. }
            | Self::Ground { band, .. } => Some(*band),
            _ => None,
        }
    }
}

/// A fact and how much it mattered, 0 to 100.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weighed {
    pub fact: Fact,
    pub weight: u32,
}

/// The facts of one telling, in the order they were gathered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facts(pub Vec<Weighed>);

impl Facts {
    fn add(&mut self, fact: Fact, weight: u32) {
        let cap = if matches!(fact, Fact::Depth { deepest: true, .. }) {
            DEEPEST
        } else {
            100
        };
        self.0.push(Weighed {
            fact,
            weight: weight.min(cap),
        });
    }

    /// The first fact `matches` accepts.
    pub fn find(&self, matches: impl Fn(&Fact) -> bool) -> Option<&Weighed> {
        self.0.iter().find(|weighed| matches(&weighed.fact))
    }

    /// The fact of this key, if it is among them.
    #[must_use]
    pub fn of(&self, key: Key) -> Option<&Weighed> {
        self.find(|fact| fact.key() == key)
    }

    /// Whether a fact `matches` accepts is among them.
    pub fn has(&self, matches: impl Fn(&Fact) -> bool) -> bool {
        self.find(matches).is_some()
    }
}

/// The odds at or above which a failed attack is bad luck, in percent.
const GOOD_ODDS: u32 = 60;

/// What the lineage's deepest floor weighs: above the 100 cap of every other fact, so that an
/// angle that shuns it (a shun takes 60) still leaves it the 50 it needs to be told as an aside.
pub const DEEPEST: u32 = 110;

fn share(part: i32, whole: i32) -> u32 {
    if whole <= 0 {
        return 0;
    }
    u32::try_from((part.max(0) * 100 / whole).min(100)).unwrap_or(0)
}

/// What a skill does in a fight; `None` for one that is no fighting skill.
fn kind_of(book: &crate::skill::SkillBook, id: crate::skill::SkillId) -> Option<SkillKind> {
    let core = book.core();
    match book.get(id)?.domain {
        Domain::Magic => Some(SkillKind::Spell),
        _ if core.is_some_and(|core| id == core.archery || id == core.thrown) => {
            Some(SkillKind::Ranged)
        }
        Domain::Martial => Some(SkillKind::Melee),
        _ => None,
    }
}

/// The best fighting skill (martial or magic), its level and kind.
fn best_skill(state: &GameState) -> Option<(String, u32, SkillKind)> {
    let book = state.blueprints.skills();
    let skills = state
        .world
        .get::<&crate::entity::Skills>(state.player)
        .ok()?
        .0
        .clone();
    skills
        .into_iter()
        .filter_map(|(id, xp)| {
            let def = book.get(id)?;
            let kind = kind_of(book, id)?;
            let level = crate::skill::level(xp);
            (level > 0).then(|| (def.name.clone(), level, kind))
        })
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
}

/// What camp can know of a life that ended below (docs/plans/telling.md): that they
/// went down and did not come back, what they came as, were good at and carried, how long ago,
/// and that the teller has it from others.
pub const CAMP_KNOWS: [Key; 7] = [
    Key::WentDown,
    Key::NotBack,
    Key::Origin,
    Key::Skill,
    Key::Carried,
    Key::Ago,
    Key::Hearsay,
];

/// The facts of a ruin's life as camp tells them: the death's own facts (if it kept any), and
/// what camp saw of the life. `gap` is the index of how long ago it ended (`Legacy::gaps`,
/// shortest first), `ago` that gap's name. Who may know which of them is the speaker's `know`.
pub(crate) fn of_life(
    blueprints: &crate::blueprint::Blueprints,
    record: &crate::legacy::Record,
    gap: usize,
    ago: &str,
) -> Facts {
    let mut facts = record.facts.clone().unwrap_or_default();
    let below = match &record.place {
        crate::dive::Place::Floor { dungeon, .. } => Some(dungeon.clone()),
        crate::dive::Place::Camp => None,
    };
    if let Some(dungeon) = below {
        facts.add(Fact::WentDown { dungeon }, 60);
        facts.add(Fact::NotBack, 70);
        facts.add(Fact::Hearsay, 30);
    }
    if let Some(origin) = &record.origin {
        let name = blueprints
            .origins()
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
            crate::blueprint::ComponentDef::Name(noun) => Some(noun.0.clone()),
            _ => None,
        })?;
        let weapon = found.components.iter().any(|part| {
            matches!(
                part,
                crate::blueprint::ComponentDef::Weapon(_)
                    | crate::blueprint::ComponentDef::Launcher(_)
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

/// The facts of the player's death, from the death just recorded, the ledger and the
/// world as it was when they fell. Called once, from the death itself.
pub(crate) fn of_death(state: &GameState) -> Facts {
    let mut facts = Facts::default();
    let world = &state.world;
    let player = state.player;
    let ledger = world
        .get::<&Ledger>(player)
        .map(|ledger| (*ledger).clone())
        .unwrap_or_default();
    let max = world.get::<&Health>(player).map_or(1, |health| health.max);
    let blows: Vec<&Blow> = ledger
        .exchanges
        .iter()
        .filter_map(|exchange| match exchange {
            Exchange::Blow(blow) => Some(blow),
            Exchange::Step { .. } => None,
        })
        .collect();
    let last = blows
        .iter()
        .rev()
        .find(|blow| blow.struck == Who::You && blow.damage > 0)
        .copied();
    let killer = last.and_then(|blow| match &blow.striker {
        Who::Creature { seq, .. } => Some(*seq),
        _ => None,
    });
    let killer_health = killer
        .and_then(|seq| super::ledger::find(world, seq))
        .and_then(|entity| world.get::<&Health>(entity).ok().map(|health| *health));
    let (by, amount, fall, bled) = state
        .last_hurt
        .clone()
        .unwrap_or_else(|| ("something unseen".to_string(), 0, false, false));
    let who = last.and_then(|blow| match &blow.striker {
        Who::Creature { name, .. } => Some(name.clone()),
        _ => None,
    });
    facts.add(
        Fact::Blow {
            by,
            amount,
            who,
            fall,
            bled,
        },
        30 + share(amount, max) * 7 / 10,
    );

    let numbers = crate::combat::outnumbered(state, player);
    if numbers >= 1 {
        facts.add(Fact::Numbers(numbers), 30 + 20 * numbers);
    }

    let now = super::ledger::pools(state);
    if let Some(fight) = &ledger.fight {
        let spent: Vec<Pool> = fight
            .pools
            .all()
            .into_iter()
            .zip(now.all())
            .filter_map(|((pool, before), (_, after))| match (before, after) {
                (Some(before), Some(0)) if before > 0 => Some(pool),
                _ => None,
            })
            .collect();
        if !spent.is_empty() {
            let weight = 50 + 15 * u32::try_from(spent.len()).unwrap_or(0);
            facts.add(Fact::Spent(spent), weight);
        }
    }

    if state.resting {
        facts.add(Fact::Asleep, 90);
    } else if state.death.as_ref().is_some_and(|death| death.just_woken) {
        facts.add(Fact::JustWoken, 70);
    }

    if let Ok(pos) = world.get::<&crate::entity::Position>(player) {
        let free = super::ledger::neighbours((pos.x, pos.y))
            .into_iter()
            .filter(|&tile| super::ledger::open(state, tile))
            .count();
        let free = u32::try_from(free).unwrap_or(u32::MAX);
        if free <= 1 {
            facts.add(Fact::Cornered { free }, 80 - 20 * free);
        }
    }

    let attacks: Vec<&&Blow> = blows
        .iter()
        .filter(|blow| blow.striker == Who::You && blow.odds.is_some_and(|odds| odds >= GOOD_ODDS))
        .collect();
    let recent = &attacks[attacks.len().saturating_sub(5)..];
    let missed = recent
        .iter()
        .filter(|blow| blow.landed != Landed::Hit)
        .count();
    let missed = u32::try_from(missed).unwrap_or(0);
    if missed >= 3 {
        facts.add(
            Fact::BadLuck {
                missed,
                of: u32::try_from(recent.len()).unwrap_or(0),
            },
            40 + 15 * (missed - 2),
        );
    }

    if let (Some(seq), Some(health)) = (killer, killer_health) {
        let landed: Vec<&&Blow> = blows
            .iter()
            .filter(|blow| {
                blow.striker == Who::You
                    && matches!(blow.struck, Who::Creature { seq: s, .. } if s == seq)
                    && blow.damage > 0
            })
            .collect();
        let hits = u32::try_from(landed.len()).unwrap_or(0);
        let damage: i32 = landed.iter().map(|blow| blow.damage).sum();
        if hits >= 3 && damage * 10 < health.max {
            facts.add(Fact::NoEffect { hits, damage }, 60 + 5 * hits);
        }
    }

    let skill = best_skill(state);
    if let (Some((name, _, kind)), Some(seq)) = (&skill, killer)
        && kind.reaches()
        && ledger
            .beside
            .iter()
            .any(|&(s, turns)| s == seq && turns >= 3)
    {
        facts.add(
            Fact::OutOfReach {
                skill: name.clone(),
            },
            // Under `Spent`'s 65, so `ironic`, whose blow already says how close the killer
            // stood, tells the tiredness rather than the reach again.
            60,
        );
    }

    if let Some(seq) = killer {
        let steps: Vec<(i32, i32)> = ledger
            .exchanges
            .iter()
            .filter_map(|exchange| match exchange {
                Exchange::Step { away, .. } => away
                    .iter()
                    .find(|&&(s, _, _)| s == seq)
                    .map(|&(_, before, after)| (before, after)),
                Exchange::Blow(_) => None,
            })
            .collect();
        if steps.len() >= 3
            && steps[steps.len() - 3..]
                .iter()
                .all(|&(before, after)| after > before)
        {
            facts.add(Fact::Fled, 60);
        }
    }

    if last.is_some_and(|blow| matches!(blow.striker, Who::You | Who::World)) {
        facts.add(Fact::OwnDoing, 80);
    }

    let mut deepest = false;
    if let crate::dive::Place::Floor { dungeon, floor, .. } = &state.place {
        let before = world
            .get::<&Deepest>(player)
            .ok()
            .and_then(|deepest| deepest.of(dungeon));
        deepest = before.is_none_or(|before| *floor >= before);
        facts.add(
            Fact::Depth {
                dungeon: dungeon.clone(),
                floor: *floor,
                deepest,
            },
            if deepest {
                DEEPEST
            } else {
                (20 + 5 * floor).min(60)
            },
        );
    }

    if let Some((name, level, kind)) = skill.clone() {
        facts.add(Fact::Skill { name, level, kind }, 20 + 2 * level);
    }

    if let Some(fight) = &ledger.fight {
        let unspent = !fight.pools.any_spent();
        if fight.health * 2 < fight.max {
            facts.add(
                Fact::Hurt {
                    health: fight.health,
                },
                50 + (100 - share(fight.health, fight.max)) / 4,
            );
        }
        let killer_far = killer.and_then(|seq| {
            fight
                .foes
                .iter()
                .find(|&&(s, _)| s == seq)
                .map(|&(_, distance)| distance)
        });
        let ranged = skill.as_ref().is_some_and(|(_, _, kind)| kind.reaches());
        if fight.health * 2 > fight.max
            && unspent
            && fight.foes.len() <= 2
            && (!ranged || killer_far.is_some_and(|distance| distance >= 4))
        {
            facts.add(Fact::Favoured, 60);
        }
        if fight.health * 3 > fight.max * 2 && unspent {
            facts.add(Fact::Fresh, 50);
        }
        if fight.blows <= 4 || last.is_some_and(|blow| blow.damage * 2 >= max) {
            facts.add(Fact::Quick, 60);
        }
    }

    let wear = &ledger.wear;
    if wear.fights >= 3 || wear.low_turns >= 30 {
        facts.add(
            Fact::Worn {
                fights: wear.fights,
                turns: wear.low_turns,
            },
            50 + 10 * wear.fights.min(4),
        );
    }

    if !blows
        .iter()
        .any(|blow| blow.struck == Who::You && blow.damage * 3 > max)
    {
        facts.add(Fact::NoBigBlow, 50);
    }

    if killer_health.is_some_and(|health| health.current * 5 < health.max) {
        facts.add(Fact::Nearly, 70);
    }

    if ledger.stayed >= 3 {
        facts.add(
            Fact::Stayed {
                turns: ledger.stayed,
            },
            60 + 5 * ledger.stayed.min(6),
        );
    }

    if deepest
        && let (Some(arrival), crate::dive::Place::Floor { dungeon, floor, .. }) =
            (&wear.arrival, &state.place)
        && arrival.dungeon == *dungeon
        && arrival.floor == *floor
        && (arrival.health * 2 < arrival.max || arrival.pools.any_spent())
    {
        facts.add(Fact::Beyond, 80);
    }
    facts
}

/// One family on a floor, as `arrival` weighs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    /// The blueprint whose traces word it.
    pub name: String,
    pub count: usize,
    /// How many of them are asleep.
    pub dozing: usize,
    /// It lives on no earlier floor of this dungeon in this phase.
    pub new: bool,
    /// The player's beast lore has sighted one of them.
    pub known: bool,
}

/// What a newcomer weighs: something new below is the most worth saying.
const NEW: u32 = 80;

/// The facts of a floor's families (docs/plans/telling.md, A floor's arrival is observed),
/// the largest family first. A family weighs its share of the floor's creatures; one awake is
/// worth more than one asleep, since the player can act on a patrol.
#[must_use]
pub fn arrival(families: &[Family]) -> Facts {
    let mut families: Vec<&Family> = families.iter().filter(|f| f.count > 0).collect();
    families.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    let total: usize = families.iter().map(|f| f.count).sum();
    let share = |n: usize| {
        let whole = i32::try_from(total).unwrap_or(i32::MAX);
        share(i32::try_from(n).unwrap_or(i32::MAX), whole)
    };
    let mut facts = Facts::default();
    for f in families {
        let family = f.name.clone();
        facts.add(
            Fact::Dwellers {
                family: family.clone(),
                band: Band::of(f.count),
            },
            share(f.count),
        );
        let awake = f.count.saturating_sub(f.dozing);
        if awake > 0 {
            let band = Band::of(awake);
            let family = family.clone();
            facts.add(Fact::Roaming { family, band }, 50 + share(awake) / 2);
        }
        if f.dozing > 0 {
            let band = Band::of(f.dozing);
            let family = family.clone();
            facts.add(Fact::Sleeping { family, band }, 40 + share(f.dozing) / 2);
        }
        if f.new {
            facts.add(
                Fact::New {
                    family: family.clone(),
                },
                NEW,
            );
        }
        if !f.known {
            facts.add(Fact::Unknown { family }, 0);
        }
    }
    facts
}

/// Whether `family` lives on no earlier floor of `dungeon` in `phase`. Every family is on no
/// earlier floor of the first, where nothing is new yet, so nothing is new there.
fn new_here(
    blueprints: &crate::blueprint::Blueprints,
    dungeon: &crate::dungeon::Dungeon,
    phase: &str,
    floor: u32,
    family: &str,
) -> bool {
    let traces = &blueprints.telling().traces;
    floor > 1
        && !dungeon
            .encounters
            .iter()
            .filter(|encounter| {
                (1..floor).any(|above| {
                    encounter.stands_on(dungeon, phase, above) && encounter.on_floor(above) > 0
                })
            })
            .any(|encounter| {
                encounter
                    .lineup()
                    .any(|member| traces.family(blueprints, member) == family)
            })
}

/// The facts of the floor the player has just reached: its creatures (the player's enemies),
/// grouped by family. Reads the world only; draws nothing.
pub(crate) fn of_arrival(state: &GameState) -> Facts {
    use crate::entity::{Dead, Dozing, Made, Name, Position, Sighted};
    let crate::dive::Place::Floor {
        dungeon,
        phase,
        floor,
        ..
    } = &state.place
    else {
        return Facts::default();
    };
    let blueprints = &state.blueprints;
    let traces = &blueprints.telling().traces;
    let player = state.player;
    let sighted = state
        .world
        .get::<&Sighted>(player)
        .map(|sighted| sighted.0.clone())
        .unwrap_or_default();
    let mut families: Vec<Family> = Vec::new();
    for (entity, made, name, dozing) in state
        .world
        .query::<(hecs::Entity, &Made, &Name, Option<&Dozing>)>()
        .with::<(&Health, &Position)>()
        .without::<&Dead>()
        .iter()
    {
        if entity == player || !crate::side::enemies(&state.world, player, entity) {
            continue;
        }
        let family = traces.family(blueprints, &made.0);
        let at = match families.iter().position(|f| f.name == family) {
            Some(at) => at,
            None => {
                let noun = blueprints.get(family).and_then(|b| b.noun());
                families.push(Family {
                    name: family.to_string(),
                    count: 0,
                    dozing: 0,
                    new: blueprints.dungeon(dungeon).is_some_and(|dungeon| {
                        new_here(blueprints, dungeon, phase, *floor, family)
                    }),
                    known: noun.is_some_and(|noun| sighted.iter().any(|s| s == noun)),
                });
                families.len() - 1
            }
        };
        let f = &mut families[at];
        f.count += 1;
        f.dozing += usize::from(dozing.is_some());
        f.known |= sighted.contains(&name.0);
    }
    grounded(arrival(&families), &ground(state))
}

/// `facts` and the ground in view (`what`, how much of it), each weighed by `GROUND`.
#[must_use]
pub fn grounded(mut facts: Facts, ground: &[(&str, usize)]) -> Facts {
    for &(what, count) in ground {
        let weight = GROUND
            .iter()
            .find(|(name, _)| *name == what)
            .map_or(0, |&(_, weight)| weight);
        facts.add(
            Fact::Ground {
                what: what.to_string(),
                band: Band::of(count),
            },
            weight,
        );
    }
    facts
}

/// What `Fact::Ground` names, and what each weighs: what someone made first, then what can
/// kill, then what is only there. An arrival words the heaviest one in view.
pub const GROUND: [(&str, u32); 6] = [
    ("barricade", 70),
    ("fire", 65),
    ("chasm", 60),
    ("water", 55),
    ("tunnel", 50),
    ("grass", 45),
];

/// The ground in the player's sight (`memory.visible`), each `what` with how much of it is
/// seen: tiles of water, chasm and grass, rubble tiles in a line of three or more (a
/// barricade), lights standing on the floor or a wall (fire), and one for a tunnel when the
/// player stands in one. Only what is seen, so a line built from it never says what is not
/// there (docs/plans/strata.md, The arrival is told from the ground).
fn ground(state: &GameState) -> Vec<(&'static str, usize)> {
    use crate::entity::{Light, Position};
    use crate::map::Tile;
    let map = &state.map;
    let seen = |x: i32, y: i32| state.memory.visible.get(x, y) == Some(&true);
    let is = |x: i32, y: i32, tile: Tile| map.get(x, y) == Some(&tile);
    let mut water = 0;
    let mut chasm = 0;
    let mut grass = 0;
    let mut barricade = 0;
    for y in 0..map.height {
        for x in 0..map.width {
            if !seen(x, y) {
                continue;
            }
            match map.get(x, y) {
                Some(Tile::DeepWater) => water += 1,
                Some(Tile::Chasm) => chasm += 1,
                Some(Tile::Grass) => grass += 1,
                Some(Tile::Rubble) => {
                    let run = |dx: i32, dy: i32| {
                        (1..3)
                            .take_while(|&step| is(x + dx * step, y + dy * step, Tile::Rubble))
                            .count()
                    };
                    let lined = [(1, 0), (0, 1), (1, 1), (1, -1)]
                        .iter()
                        .any(|&(dx, dy)| 1 + run(dx, dy) + run(-dx, -dy) >= 3);
                    barricade += usize::from(lined);
                }
                _ => {}
            }
        }
    }
    // A light with a place of its own is a fixture (or a torch let fall); a held one has none.
    let fire = state
        .world
        .query::<&Position>()
        .with::<&Light>()
        .without::<&Health>()
        .iter()
        .filter(|at| seen(at.x, at.y))
        .count();
    let tunnel = state
        .world
        .get::<&Position>(state.player)
        .is_ok_and(|at| in_tunnel(map, (at.x, at.y)));
    [
        ("barricade", barricade),
        ("fire", fire),
        ("chasm", chasm),
        ("water", water),
        ("tunnel", usize::from(tunnel)),
        ("grass", grass),
    ]
    .into_iter()
    .filter(|&(_, count)| count > 0)
    .collect()
}

/// Whether `at` is in a tunnel: it and the open tiles joined to it make a row of four, each
/// with at most two open tiles beside it (north, south, east, west).
fn in_tunnel(map: &crate::map::Map, at: (i32, i32)) -> bool {
    use crate::map::Tile;
    const ROW: usize = 4;
    let open = |(x, y): (i32, i32)| Tile::is_open(map.get(x, y));
    let beside = |(x, y): (i32, i32)| [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)];
    let narrow = |at| open(at) && beside(at).into_iter().filter(|&b| open(b)).count() <= 2;
    if !narrow(at) {
        return false;
    }
    let mut row = vec![at];
    let mut next = 0;
    while next < row.len() && row.len() < ROW {
        for b in beside(row[next]) {
            if narrow(b) && !row.contains(&b) {
                row.push(b);
            }
        }
        next += 1;
    }
    row.len() >= ROW
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::command::Move;
    use crate::entity::{AmmoKind, BlocksMovement, SpawnSeq, Stat};
    use crate::input::Dir;
    use crate::state::tests::{bare_state, bare_state_seeded};
    use crate::telling::ledger::{FightStart, Pools};
    use crate::testkit::{see_everything, thing};

    fn foe(state: &mut GameState, x: i32, y: i32, health: i32) -> (hecs::Entity, u64) {
        let foe = thing("brute")
            .hostile()
            .health(health)
            .with(BlocksMovement)
            .at(x, y)
            .make(state);
        let seq = state.world.get::<&SpawnSeq>(foe).unwrap().0;
        (foe, seq)
    }

    fn ledger(state: &mut GameState) -> hecs::RefMut<'_, Ledger> {
        state.world.get::<&mut Ledger>(state.player).unwrap()
    }

    fn max(state: &GameState) -> i32 {
        state.world.get::<&Health>(state.player).unwrap().max
    }

    fn start(state: &GameState, health: i32, foes: Vec<(u64, i32)>, blows: u32) -> FightStart {
        FightStart {
            turn: 0,
            health,
            max: max(state),
            pools: Pools::default(),
            foes,
            blows,
        }
    }

    fn blow(striker: Who, struck: Who, odds: Option<u32>, landed: Landed, damage: i32) -> Exchange {
        Exchange::Blow(Blow {
            turn: 0,
            striker,
            struck,
            odds,
            landed,
            damage,
            distance: 1,
        })
    }

    fn by(seq: u64) -> Who {
        Who::Creature {
            seq,
            name: "brute".into(),
        }
    }

    fn has(state: &GameState, matches: impl Fn(&Fact) -> bool) -> bool {
        of_death(state).has(matches)
    }

    #[test]
    fn a_cornered_death_has_at_most_one_free_tile_beside_it() {
        let mut state = bare_state();
        foe(&mut state, 2, 1, 10);
        assert!(!has(&state, |fact| matches!(fact, Fact::Cornered { .. })));
        foe(&mut state, 2, 2, 10);
        assert!(has(&state, |fact| *fact == Fact::Cornered { free: 1 }));
    }

    #[test]
    fn three_misses_in_the_last_five_attacks_at_good_odds_are_bad_luck() {
        let mut state = bare_state();
        let (_, seq) = foe(&mut state, 3, 3, 10);
        let attack = |landed, odds| blow(Who::You, by(seq), Some(odds), landed, 0);
        let mut five = vec![
            attack(Landed::Miss, GOOD_ODDS),
            attack(Landed::Hit, 90),
            attack(Landed::Graze, 70),
            attack(Landed::Hit, 70),
        ];
        ledger(&mut state).exchanges = five.clone();
        assert!(!has(&state, |fact| matches!(fact, Fact::BadLuck { .. })));
        five.push(attack(Landed::Dodged, 75));
        ledger(&mut state).exchanges = five.clone();
        assert!(has(&state, |fact| *fact == Fact::BadLuck { missed: 3, of: 5 }));
        // Under good odds a miss is no bad luck.
        five[0] = attack(Landed::Miss, GOOD_ODDS - 1);
        ledger(&mut state).exchanges = five;
        assert!(!has(&state, |fact| matches!(fact, Fact::BadLuck { .. })));
    }

    #[test]
    fn an_emptied_quiver_is_spent_and_a_full_one_is_not() {
        let mut state = bare_state();
        let player = state.player;
        let bow = thing("bow")
            .item()
            .launcher(5, AmmoKind::Arrow, Stat::Agility)
            .make(&mut state);
        crate::holding::stow(&mut state.world, player, bow);
        let quiver = thing("quiver")
            .item()
            .quiver(AmmoKind::Arrow, 4)
            .make(&mut state);
        crate::holding::stow(&mut state.world, player, quiver);
        let arrow = thing("arrow").item().ammo(AmmoKind::Arrow).make(&mut state);
        crate::holding::stow(&mut state.world, quiver, arrow);
        let pools = super::super::ledger::pools(&state);
        assert_eq!(pools.arrows, Some(1));
        let mut fight = start(&state, max(&state), Vec::new(), 1);
        fight.pools = pools;
        ledger(&mut state).fight = Some(fight);
        assert!(!has(&state, |fact| matches!(fact, Fact::Spent(_))));
        crate::holding::unstow(&mut state.world, quiver, arrow);
        let _ = state.world.despawn(arrow);
        assert!(has(&state, |fact| *fact == Fact::Spent(vec![Pool::Arrows])));
    }

    #[test]
    fn readings_of_how_the_fight_began_fire_on_their_thresholds() {
        let mut state = bare_state();
        let full = max(&state);
        let (_, seq) = foe(&mut state, 2, 1, 10);
        let fresh = |state: &GameState| has(state, |fact| *fact == Fact::Fresh);
        let favoured = |state: &GameState| has(state, |fact| *fact == Fact::Favoured);
        let hurt = |state: &GameState| has(state, |fact| matches!(fact, Fact::Hurt { .. }));
        ledger(&mut state).fight = Some(start(&state, full, vec![(seq, 1)], 9));
        assert!(fresh(&state) && favoured(&state) && !hurt(&state));
        ledger(&mut state).fight = Some(start(&state, full / 2 - 1, vec![(seq, 1)], 9));
        assert!(!fresh(&state) && !favoured(&state) && hurt(&state));
        let crowd = vec![(seq, 1), (seq + 100, 2), (seq + 101, 3)];
        ledger(&mut state).fight = Some(start(&state, full, crowd, 9));
        assert!(
            fresh(&state) && !favoured(&state),
            "two enemies beyond the first"
        );
    }

    #[test]
    fn quick_no_big_blow_and_nearly_read_the_blows() {
        let mut state = bare_state();
        let full = max(&state);
        let (brute, seq) = foe(&mut state, 2, 1, 10);
        let quick = |state: &GameState| has(state, |fact| *fact == Fact::Quick);
        let small = |state: &GameState| has(state, |fact| *fact == Fact::NoBigBlow);
        let nearly = |state: &GameState| has(state, |fact| *fact == Fact::Nearly);
        let mut fight = start(&state, full, vec![(seq, 1)], 4);
        ledger(&mut state).fight = Some(fight.clone());
        ledger(&mut state).exchanges = vec![blow(by(seq), Who::You, Some(50), Landed::Hit, 1)];
        assert!(quick(&state) && small(&state) && !nearly(&state));
        fight.blows = 5;
        ledger(&mut state).fight = Some(fight);
        assert!(!quick(&state));
        ledger(&mut state).exchanges =
            vec![blow(by(seq), Who::You, Some(50), Landed::Hit, full / 2 + 1)];
        assert!(quick(&state) && !small(&state), "one big blow");
        state.world.get::<&mut Health>(brute).unwrap().current = 1;
        assert!(nearly(&state));
    }

    #[test]
    fn wasted_hits_flight_staying_and_wear_fire_on_their_counts() {
        let mut state = bare_state();
        let (_, seq) = foe(&mut state, 2, 1, 100);
        let hit = |damage| blow(Who::You, by(seq), Some(80), Landed::Hit, damage);
        let step = |before, after| Exchange::Step {
            turn: 0,
            away: vec![(seq, before, after)],
        };
        let killing = blow(by(seq), Who::You, Some(50), Landed::Hit, 1);
        ledger(&mut state).exchanges =
            vec![hit(3), hit(3), step(1, 2), step(2, 3), killing.clone()];
        assert!(!has(&state, |fact| matches!(fact, Fact::NoEffect { .. })));
        assert!(!has(&state, |fact| *fact == Fact::Fled));
        ledger(&mut state).exchanges = vec![
            hit(3),
            hit(3),
            hit(3),
            step(1, 2),
            step(2, 3),
            step(3, 4),
            killing,
        ];
        assert!(has(&state, |fact| *fact
            == Fact::NoEffect { hits: 3, damage: 9 }));
        assert!(has(&state, |fact| *fact == Fact::Fled));
        assert!(!has(&state, |fact| matches!(
            fact,
            Fact::Stayed { .. } | Fact::Worn { .. }
        )));
        ledger(&mut state).stayed = 3;
        ledger(&mut state).wear.fights = 3;
        assert!(has(&state, |fact| *fact == Fact::Stayed { turns: 3 }));
        assert!(has(&state, |fact| matches!(
            fact,
            Fact::Worn { fights: 3, .. }
        )));
    }

    #[test]
    fn a_fall_or_the_world_is_their_own_doing_and_a_creature_is_not() {
        let mut state = bare_state();
        let (_, seq) = foe(&mut state, 3, 3, 10);
        ledger(&mut state).exchanges = vec![blow(by(seq), Who::You, None, Landed::Unrolled, 2)];
        assert!(!has(&state, |fact| *fact == Fact::OwnDoing));
        ledger(&mut state).exchanges = vec![blow(Who::World, Who::You, None, Landed::Unrolled, 2)];
        assert!(has(&state, |fact| *fact == Fact::OwnDoing));
        state.resting = true;
        assert!(has(&state, |fact| *fact == Fact::Asleep));
    }

    /// Bleeds the player at 1 health to death from a bleed `giver` gave, through
    /// the real `ApplyEffect` and `BleedTick`.
    fn bled_out(state: &mut GameState, giver: Option<hecs::Entity>) {
        let player = state.player;
        state.world.get::<&mut Health>(player).unwrap().current = 1;
        let blueprint = state.blueprints.id("Bleeding").unwrap();
        state.run(
            crate::verbs::ApplyEffect {
                target: player,
                blueprint,
                giver,
            }
            .into(),
        );
        let effect = *crate::holding::attached(&state.world, player)
            .last()
            .unwrap();
        state.run(crate::verbs::BleedTick(effect).into());
    }

    #[test]
    fn a_bleed_a_creature_gave_is_not_their_own_doing_and_names_it() {
        let mut state = bare_state();
        let (brute, seq) = foe(&mut state, 3, 3, 10);
        bled_out(&mut state, Some(brute));
        assert!(!has(&state, |fact| *fact == Fact::OwnDoing));
        let last = state
            .world
            .get::<&Ledger>(state.player)
            .unwrap()
            .exchanges
            .last()
            .cloned();
        assert!(
            matches!(last, Some(Exchange::Blow(Blow { striker, .. })) if striker == by(seq)),
            "the last exchange's striker is the giver"
        );
        assert!(has(&state, |fact| matches!(
            fact,
            Fact::Blow { who: Some(who), bled: true, .. } if who == "brute"
        )));
    }

    #[test]
    fn a_bleed_the_character_gave_themselves_is_their_own_doing() {
        let mut state = bare_state();
        let player = state.player;
        bled_out(&mut state, Some(player));
        assert!(has(&state, |fact| *fact == Fact::OwnDoing));
        assert!(has(&state, |fact| matches!(
            fact,
            Fact::Blow {
                who: None,
                bled: true,
                ..
            }
        )));
        let mut state = bare_state();
        bled_out(&mut state, None);
        assert!(has(&state, |fact| *fact == Fact::OwnDoing));
    }

    #[test]
    fn a_bump_is_recorded_with_its_odds_and_damage_and_a_turn_starts_the_fight() {
        let mut state = bare_state();
        see_everything(&mut state);
        let (_, seq) = foe(&mut state, 2, 1, 50);
        let player = state.player;
        crate::testkit::sure_hits(&mut state, player);
        let player = state.player;
        crate::time::submit(
            &mut state,
            Command::from(Move {
                actor: player,
                dir: Dir::E,
            }),
        );
        let ledger = state.world.get::<&Ledger>(state.player).unwrap();
        assert!(ledger.fight.is_some());
        let Some(Exchange::Blow(first)) = ledger.exchanges.first() else {
            panic!("no blow in {:?}", ledger.exchanges);
        };
        assert_eq!(
            (first.striker.clone(), first.struck.clone()),
            (Who::You, by(seq))
        );
        assert!(first.odds.is_some() && first.landed == Landed::Hit && first.damage > 0);
    }

    /// Plays the same turns into two games, one of them without a ledger.
    fn fought(seed: u64, keep: bool) -> GameState {
        let mut state = bare_state_seeded(seed);
        if !keep {
            state.world.remove_one::<Ledger>(state.player).unwrap();
        }
        see_everything(&mut state);
        foe(&mut state, 2, 1, 30);
        for _ in 0..6 {
            let player = state.player;
            crate::time::submit(
                &mut state,
                Command::from(Move {
                    actor: player,
                    dir: Dir::E,
                }),
            );
        }
        state
    }

    #[test]
    fn the_ledger_draws_no_randomness() {
        let (with, without) = (fought(7, true), fought(7, false));
        assert_eq!(with.rngs, without.rngs);
        assert_eq!(with.log, without.log);
        let again = fought(7, true);
        let ledger =
            |state: &GameState| (*state.world.get::<&Ledger>(state.player).unwrap()).clone();
        assert_eq!(ledger(&with), ledger(&again));
        assert!(!ledger(&with).exchanges.is_empty());
    }

    #[test]
    fn a_save_round_trips_the_ledger() {
        let state = fought(3, true);
        let text = crate::save::to_ron(&state).unwrap();
        let loaded = crate::save::from_ron(&text, crate::state::tests::test_blueprints()).unwrap();
        let ledger =
            |state: &GameState| (*state.world.get::<&Ledger>(state.player).unwrap()).clone();
        assert_eq!(ledger(&loaded), ledger(&state));
    }

    /// A floor of the test caves and its goblins (the test content has no traces, so each
    /// blueprint is its own family).
    fn arrived() -> (GameState, Vec<hecs::Entity>) {
        let state = GameState::new(5, crate::state::tests::test_blueprints()).unwrap();
        let goblins: Vec<hecs::Entity> = state
            .world
            .query::<(hecs::Entity, &crate::entity::Made)>()
            .iter()
            .filter(|(_, made)| made.0 == "Goblin")
            .map(|(entity, _)| entity)
            .collect();
        assert!(!goblins.is_empty());
        (state, goblins)
    }

    #[test]
    fn an_arrival_counts_a_family_in_bands_and_tells_who_is_awake() {
        use crate::entity::Dozing;
        let (mut state, goblins) = arrived();
        for &goblin in &goblins {
            state.world.insert_one(goblin, Dozing).unwrap();
        }
        let facts = of_arrival(&state);
        let band = Band::of(goblins.len());
        let goblin = String::from("Goblin");
        assert!(facts.has(|f| *f
            == Fact::Dwellers {
                family: goblin.clone(),
                band
            }));
        assert!(facts.has(|f| *f
            == Fact::Sleeping {
                family: goblin.clone(),
                band
            }));
        assert!(facts.of(Key::Roaming).is_none());
        state.world.remove_one::<Dozing>(goblins[0]).unwrap();
        let facts = of_arrival(&state);
        let awake = Fact::Roaming {
            family: goblin,
            band: Band::Few,
        };
        assert!(facts.has(|f| *f == awake), "{facts:?}");
    }

    /// The ground facts of `state`, by `what`.
    fn grounds(state: &GameState) -> Vec<String> {
        of_arrival(state)
            .0
            .into_iter()
            .filter_map(|w| match w.fact {
                Fact::Ground { what, .. } => Some(what),
                _ => None,
            })
            .collect()
    }

    /// Every tile of the map out of the player's sight but `at`, which is floor.
    fn blind_but(state: &mut GameState, at: (i32, i32)) {
        let (width, height) = (state.map.width, state.map.height);
        state.memory.visible = crate::map::Grid::new(width, height, false);
        state.memory.visible.set(at.0, at.1, true);
    }

    #[test]
    fn an_arrival_tells_no_ground_it_does_not_see() {
        use crate::map::Tile;
        let (mut state, _) = arrived();
        let at = *state
            .world
            .get::<&crate::entity::Position>(state.player)
            .unwrap();
        let words =
            crate::content::table::<crate::telling::Words>(&crate::testkit::data()).unwrap();
        // Water everywhere but where the player stands, and none of it in sight.
        for y in 0..state.map.height {
            for x in 0..state.map.width {
                if (x, y) != (at.x, at.y) && state.map.get(x, y) == Some(&Tile::Floor) {
                    state.map.set(x, y, Tile::DeepWater);
                }
            }
        }
        blind_but(&mut state, (at.x, at.y));
        assert!(!grounds(&state).contains(&"water".to_string()));
        let water: Vec<&str> = words
            .traces
            .general
            .iter()
            .filter(|t| t.what == "water")
            .map(|t| t.text.as_str())
            .collect();
        for seed in 0..50 {
            for line in crate::telling::traces::tell_ground(&words, &of_arrival(&state), seed) {
                assert!(!water.iter().any(|w| line.starts_with(w)), "{line}");
                assert!(!line.to_lowercase().contains("water"), "{line}");
            }
        }
        crate::fov::update(&mut state);
        assert!(grounds(&state).contains(&"water".to_string()));
    }

    #[test]
    fn an_arrival_beside_a_barricade_tells_stacked_stone() {
        use crate::map::Tile;
        let (mut state, _) = arrived();
        let at = *state
            .world
            .get::<&crate::entity::Position>(state.player)
            .unwrap();
        let words =
            crate::content::table::<crate::telling::Words>(&crate::testkit::data()).unwrap();
        blind_but(&mut state, (at.x, at.y));
        for dy in -1..=1 {
            state.map.set(at.x + 1, at.y + dy, Tile::Rubble);
            state.memory.visible.set(at.x + 1, at.y + dy, true);
        }
        let barricade = "barricade".to_string();
        assert!(grounds(&state).contains(&barricade));
        // Two rubble tiles are no line.
        state.map.set(at.x + 1, at.y + 1, Tile::Floor);
        assert!(!grounds(&state).contains(&barricade));
        state.map.set(at.x + 1, at.y + 1, Tile::Rubble);
        let stacked: Vec<String> = words
            .traces
            .general
            .iter()
            .filter(|t| t.what == "barricade")
            .map(|t| format!("{}.", t.text))
            .collect();
        assert!(stacked.iter().all(|t| t.contains("stone")));
        for seed in 0..20 {
            let told = crate::telling::traces::tell_ground(&words, &of_arrival(&state), seed);
            // The heaviest ground first: what someone stacked.
            assert!(stacked.contains(&told[0]), "{told:?}");
        }
    }

    #[test]
    fn an_arrival_family_is_unknown_until_sighted() {
        let (mut state, _) = arrived();
        let player = state.player;
        let _ = state.world.remove_one::<crate::entity::Sighted>(player);
        assert!(of_arrival(&state).of(Key::Unknown).is_some());
        state
            .world
            .insert_one(player, crate::entity::Sighted(vec!["goblin".into()]))
            .unwrap();
        assert!(of_arrival(&state).of(Key::Unknown).is_none());
    }

    #[test]
    fn a_family_is_new_on_the_first_floor_it_lives_on_and_not_below_it() {
        use crate::dungeon::{Encounter, tests::test_dungeon};
        let blueprints = crate::state::tests::test_blueprints();
        let dungeon = crate::dungeon::Dungeon {
            encounters: vec![Encounter {
                count: crate::dungeon::Amount::Curve(vec![(3, 2)]),
                ..Encounter::of(&[("Goblin", 1)], 2)
            }],
            ..test_dungeon()
        };
        let new = |floor| new_here(&blueprints, &dungeon, "Still", floor, "Goblin");
        assert!(new(3));
        assert!(!new(4));
        assert!(!new(1), "nothing is new on the first floor");
        let elsewhere = crate::dungeon::Dungeon {
            encounters: vec![Encounter {
                phases: vec!["Embers".into()],
                ..Encounter::of(&[("Goblin", 1)], 2)
            }],
            ..dungeon.clone()
        };
        let mut both = elsewhere.clone();
        both.encounters.extend(dungeon.encounters.clone());
        // Living above in another phase does not make it old in this one.
        assert!(new_here(&blueprints, &both, "Still", 3, "Goblin"));
        assert!(!new_here(&blueprints, &both, "Embers", 3, "Goblin"));
    }
}
