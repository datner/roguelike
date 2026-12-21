//! The entity components core names: plain data, no rules. The rules over them
//! stay in `entity`, which re-exports these.

use serde::{Deserialize, Serialize};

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
