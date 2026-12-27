//! The telling's saved vocabulary (docs/plans/telling.md, core-free.md): the data types a
//! save and the player's parts hold — the ledger, the facts, the speaker, the epitaph. Their
//! rules (gathering facts, planning and realising a telling) stay in `ledger`, `facts`,
//! `tell` and `epitaph`, which re-export these so telling's own paths stay.

use serde::{Deserialize, Serialize};

use crate::base::components::Pronoun;

// ---- The ledger ----

/// Saved part on the player.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    /// The current fight's last exchanges, oldest first, at most `EXCHANGES`.
    pub exchanges: Vec<Exchange>,
    /// The state the current fight began in; `None` between fights.
    pub fight: Option<FightStart>,
    /// The last turn a hostile was in view.
    pub last_hostile: u64,
    /// What outlives a fight.
    pub wear: Wear,
    /// Turns in a row with health under a third and a free step away from every enemy in
    /// view, none taken.
    pub stayed: u32,
    /// Hostiles beside the player, each with how many of the player's turns in a row it
    /// has stood there.
    pub beside: Vec<(u64, u32)>,
    /// Where the player stood at the end of their last turn, to tell a step from a stand.
    pub at: Option<(i32, i32)>,
}

/// One thing that happened in a fight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Exchange {
    Blow(Blow),
    /// The player stepped; each hostile in view with its distance before and after.
    Step {
        turn: u64,
        away: Vec<(u64, i32, i32)>,
    },
}

/// A blow, shot, spell or effect that the player struck or took.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blow {
    pub turn: u64,
    pub striker: Who,
    pub struck: Who,
    /// The chance to hit shown in the why-line, in percent; `None` for what is not rolled
    /// (a spell, bleeding, a fall).
    pub odds: Option<u32>,
    pub landed: Landed,
    /// Health it took.
    pub damage: i32,
    /// Tiles between striker and struck (the larger axis); 0 when either has no place.
    pub distance: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    You,
    /// A creature by its `SpawnSeq`, and its name as it was.
    Creature {
        seq: u64,
        name: String,
    },
    /// Terrain, bleeding, or nobody.
    World,
}

/// How a rolled exchange came out, or `Unrolled` for damage with no roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Landed {
    Hit,
    Graze,
    Miss,
    Dodged,
    Deflected,
    Blocked,
    Unrolled,
}

/// The state a fight began in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FightStart {
    pub turn: u64,
    pub health: i32,
    pub max: i32,
    pub pools: Pools,
    /// Each hostile in view with its distance.
    pub foes: Vec<(u64, i32)>,
    /// Blows exchanged in the fight, all of them (the list keeps only the last).
    pub blows: u32,
}

/// The pools a fight can spend. `None` for one the character does not have.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pools {
    pub rest: Option<u32>,
    pub stamina: Option<u32>,
    pub mana: Option<u32>,
    pub arrows: Option<u32>,
}

impl Pools {
    /// Whether any pool is at nil.
    #[must_use]
    pub fn any_spent(&self) -> bool {
        self.all().iter().any(|&(_, value)| value == Some(0))
    }

    #[must_use]
    pub fn all(&self) -> [(Pool, Option<u32>); 4] {
        [
            (Pool::Rest, self.rest),
            (Pool::Stamina, self.stamina),
            (Pool::Mana, self.mana),
            (Pool::Arrows, self.arrows),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Pool {
    Rest,
    Stamina,
    Mana,
    Arrows,
}

/// What wears a character down across fights; cleared when health is full.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wear {
    /// Fights begun since health was last full.
    pub fights: u32,
    /// Turns spent under a third of health since it was last full.
    pub low_turns: u32,
    /// Health and pools on arriving at the current floor; never cleared by full health.
    pub arrival: Option<Arrival>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrival {
    pub dungeon: String,
    pub floor: u32,
    pub health: i32,
    pub max: i32,
    pub pools: Pools,
}

/// Saved part on the player: the deepest floor of each dungeon any earlier life of the
/// lineage reached, so a death can say it went further than any of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Deepest(pub Vec<(String, u32)>);

impl Deepest {
    #[must_use]
    pub fn of(&self, dungeon: &str) -> Option<u32> {
        self.0
            .iter()
            .find(|(name, _)| name == dungeon)
            .map(|&(_, floor)| floor)
    }
}

/// Saved part on the player: the narrator's memory of its last tellings. `ornaments` is the
/// ornament bar, one entry a telling (the ornament it carried, if any), latest last; `recent`
/// the angles of its last two. A new life takes both from the lineage (`legacy::bar`), so an
/// ornament stays barred and an angle stays less likely across lives.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bar {
    pub ornaments: Vec<Option<String>>,
    pub recent: Vec<String>,
}

// ---- The facts ----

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
    // How the camp stands at a homecoming (docs/plans/prosperity.md, The player reads the camp),
    // read from the purse. One key per band, so an angle can want one and a fragment can never
    // word another; no coin is counted here, so none can be told.
    /// The purse pays the camp's upkeep for several homecomings.
    PurseFull,
    /// It pays the next one.
    PurseEnough,
    /// It does not pay the next one.
    PurseLow,
    /// Nothing is in it.
    PurseEmpty,
    /// Something was sold since the homecoming before.
    Sold,
    Unsold,
    /// A household whose upkeep went unpaid, by its id ("the smith").
    Struggling {
        household: String,
    },
    /// One that has closed its doors.
    Shuttered {
        household: String,
    },
    // What the keeper says of her box (docs/plans/prosperity.md, The bank is one box): each is
    // the whole of what one line has to say.
    /// A thing went into the character's box.
    BoxTaken,
    /// The box holds all it can.
    BoxFull,
    /// What they sold since coming home does not cover her fee.
    BoxShort,
    /// The inn as it stands keeps no box.
    BoxNone,
    /// A box was handed over for its tally.
    BoxHanded,
    /// The tally shown opens nothing.
    BoxGone,
    /// The last life's box is still unclaimed.
    BoxWaits,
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
    PurseFull,
    PurseEnough,
    PurseLow,
    PurseEmpty,
    Sold,
    Unsold,
    Struggling,
    Shuttered,
    BoxTaken,
    BoxFull,
    BoxShort,
    BoxNone,
    BoxHanded,
    BoxGone,
    BoxWaits,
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
    pub const ALL: [Self; 49] = [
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
        Self::PurseFull,
        Self::PurseEnough,
        Self::PurseLow,
        Self::PurseEmpty,
        Self::BoxTaken,
        Self::BoxFull,
        Self::BoxShort,
        Self::BoxNone,
        Self::BoxHanded,
        Self::BoxGone,
        Self::BoxWaits,
        Self::Sold,
        Self::Unsold,
        Self::Struggling,
        Self::Shuttered,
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
            Self::PurseFull => Key::PurseFull,
            Self::PurseEnough => Key::PurseEnough,
            Self::PurseLow => Key::PurseLow,
            Self::PurseEmpty => Key::PurseEmpty,
            Self::BoxTaken => Key::BoxTaken,
            Self::BoxFull => Key::BoxFull,
            Self::BoxShort => Key::BoxShort,
            Self::BoxNone => Key::BoxNone,
            Self::BoxHanded => Key::BoxHanded,
            Self::BoxGone => Key::BoxGone,
            Self::BoxWaits => Key::BoxWaits,
            Self::Sold => Key::Sold,
            Self::Unsold => Key::Unsold,
            Self::Struggling { .. } => Key::Struggling,
            Self::Shuttered { .. } => Key::Shuttered,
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

/// What the lineage's deepest floor weighs: above the 100 cap of every other fact, so that an
/// angle that shuns it (a shun takes 60) still leaves it the 50 it needs to be told as an aside.
pub const DEEPEST: u32 = 110;

/// The facts of one telling, in the order they were gathered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facts(pub Vec<Weighed>);

impl Facts {
    pub fn add(&mut self, fact: Fact, weight: u32) {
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

// ---- The speaker ----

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
}

// ---- The epitaph ----

/// Saved part on a ruin: who tells of the life it was, and what they tell it from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Epitaph {
    pub about: About,
    /// Everything the record and camp hold of the life; the teller's `know` passes only what
    /// they could know.
    pub facts: Facts,
    pub speaker: Speaker,
    pub seed: u64,
}
