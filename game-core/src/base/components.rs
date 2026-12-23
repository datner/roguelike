//! The entity components core names: plain data, no rules. The rules over them
//! stay in `entity`, which re-exports these.

use serde::{Deserialize, Serialize};

use crate::base::cell::Rgb;
use crate::base::damage_type::DamageTypes;

/// Which kind of magic a spell is. A caster's discipline for the school
/// decides what casting it costs (ADR 0014).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum School {
    Pyromancy,
    Arcane,
    Hemomancy,
}

/// How a person is referred to when they are told about (docs/plans/telling.md): a language
/// part beside `Name`, set when a character is made and kept in its `Record`. A creature has
/// none and is "it".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Pronoun {
    She,
    He,
    #[default]
    They,
}

impl Pronoun {
    /// The next one, for a key that changes it.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::She => Self::He,
            Self::He => Self::They,
            Self::They => Self::She,
        }
    }

    /// The subject form: "she", "he", "they".
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::She => "she",
            Self::He => "he",
            Self::They => "they",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    pub glyph: char,
    pub fg: Rgb,
    pub bg: Rgb,
    /// A sprite from `data/tiles.ron`, for frontends that draw them
    /// (ADR 0023). By name, so saves and blueprints share it.
    #[serde(default)]
    pub sprite: Option<String>,
}

/// How a thing looks while it flies (a display part beside `Appearance`): a
/// spell or a missile names what its flight carries, so each reads as its
/// own. Every field defaults to off: an entity without the part, or with
/// `FlightLook()`, flies as its bare glyph.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FlightLook {
    /// The light it carries, as a radius in tenths of a tile (`10`: a
    /// tile): a soft halo in its colour that lights the map it passes.
    pub halo: u8,
    /// How many fading copies trail it.
    pub wake: u8,
    /// What the wake is drawn as (embers `'·'`, drops `'.'`); its own
    /// glyph when unset.
    pub wake_glyph: Option<char>,
    /// How far, in percent, its core flickers toward white: `0` steady,
    /// `100` a crackle.
    pub shine: u8,
}

/// Marker component: an entity with this blocks movement onto its tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlocksMovement;

/// Marker component: the player character, addressed as "you" in messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player;

/// Marker component: died but kept in the world (only the player, so the
/// frontend can still render and report on it). The scheduler skips it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dead;

/// Bare noun without an article, e.g. "goblin"; `grammar::Subject` adds "the".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Name(pub String);

/// Inclusive natural (unarmed) melee damage range, boosted by Strength.
/// An equipped `Weapon` replaces it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Melee {
    pub min: i32,
    pub max: i32,
}

/// What a creature's own blows (`Melee`) carry, beside it: a rime wisp's
/// touch is cold. Without one, a natural blow is blunt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Natural(pub DamageTypes);

/// A creature's attribute scores. 16 is average: see `Stats::modifier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub strength: i32,
    pub agility: i32,
    pub intelligence: i32,
    pub willpower: i32,
}

impl Stats {
    /// Every score 16: no modifier anywhere.
    pub const AVERAGE: Self = Self {
        strength: 16,
        agility: 16,
        intelligence: 16,
        willpower: 16,
    };

    pub fn score(self, stat: Stat) -> i32 {
        match stat {
            Stat::Strength => self.strength,
            Stat::Agility => self.agility,
            Stat::Intelligence => self.intelligence,
            Stat::Willpower => self.willpower,
        }
    }

    /// Qud's bonus: +1 per 2 points above 16, -1 per 2 below (rounded down).
    pub fn modifier(self, stat: Stat) -> i32 {
        (self.score(stat) - 16).div_euclid(2)
    }
}

/// Item part: it can be thrown up to `range` tiles, hitting the first
/// creature on the way for `min..=max` plus the thrower's `stat` modifier.
/// Separate from `Weapon`, so a blade is a weaker missile than a dagger
/// is in the hand (ADR 0012: versatility is paid for in the dice).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Throwable {
    pub range: i32,
    pub min: i32,
    pub max: i32,
    pub stat: Stat,
    pub types: DamageTypes,
}

/// Spell part: a spell a creature knows, held in its `Attachments`. `power`
/// is an abstract magnitude; each discipline converts it into its own cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spell {
    pub school: School,
    pub range: i32,
    pub power: i32,
}

/// Spell part: hits the first creature on the line for `min..=max` plus the
/// caster's modifier for the stat of the discipline casting it, resisted by
/// armor of its `types`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellDamage {
    pub min: i32,
    pub max: i32,
    /// The kinds it is (elements, usually); none for raw force, which no
    /// armor resists.
    #[serde(default)]
    pub types: DamageTypes,
}

/// A creature attribute an item can draw on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stat {
    Strength,
    Agility,
    Intelligence,
    Willpower,
}

impl Stat {
    /// As the character sheet names it: "STR".
    pub fn abbr(self) -> &'static str {
        match self {
            Stat::Strength => "STR",
            Stat::Agility => "AGI",
            Stat::Intelligence => "INT",
            Stat::Willpower => "WIL",
        }
    }
}
