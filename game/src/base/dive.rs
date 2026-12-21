//! Where the player is: the place a dive put them.

use serde::{Deserialize, Serialize};

/// Where the player is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// Between dives (`camp`).
    Camp,
    /// `floor` of the `dive`th dive, both counted from 1, in the dungeon
    /// `data/dungeons/<dungeon>.ron` describes, during `phase` (fixed for
    /// the whole dive).
    Floor {
        dungeon: String,
        phase: String,
        dive: u32,
        floor: u32,
    },
}
