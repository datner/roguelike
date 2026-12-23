//! What is laid on this floor, as saved.

use serde::{Deserialize, Serialize};

/// A creature or thing a layout character lays.
/// Exactly one of `blueprint` (it as it is) or `find` (rolled from the find table when the floor
/// is populated, on the spawn stream); `offered` marks one of a cache's finds.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thing {
    #[serde(default)]
    pub blueprint: Option<String>,
    #[serde(default)]
    pub find: Option<FindRoll>,
    #[serde(default)]
    pub offered: bool,
    #[serde(default)]
    pub asleep: bool,
}

/// A vault as stamped on this floor (saved in `GameState.vaults`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub key: String,
    /// Every tile the layout laid, kept tiles excluded.
    pub footprint: Vec<(i32, i32)>,
    pub things: Vec<((i32, i32), Thing)>,
}

/// What a cache asks of the roll.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FindRoll {
    /// A rarity: nothing commoner is rolled.
    #[serde(default)]
    pub least: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}
