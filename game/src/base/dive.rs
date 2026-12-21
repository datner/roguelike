//! Where the player is: the place a dive put them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::base::rarity::Rarities;
use crate::base::vault::Vault;
use crate::base::zone::{ZoneCoord, mix, zone_seed};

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

/// FNV-1a over a name's bytes: stable across builds and platforms, unlike
/// `std::hash` (ADR 0009).
pub(crate) fn name_seed(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A floor's seed: a zone's (ADR 0009) in the world of this dungeon in this
/// phase, addressed by dive and floor. Every dive rerolls its floors;
/// leaving `dive` out of the address would keep their layouts.
pub(crate) fn floor_seed(
    world_seed: u64,
    dungeon: &str,
    phase: &str,
    dive: u32,
    floor: u32,
) -> u64 {
    let index = |n: u32| i32::try_from(n.saturating_sub(1)).unwrap_or(i32::MAX);
    zone_seed(
        mix(mix(world_seed, name_seed(dungeon)), name_seed(phase)),
        ZoneCoord {
            x: index(dive),
            y: index(floor),
        },
    )
}

/// What `build` may stamp: the content's vaults and rarities, and whether
/// the first dive's two are due (`GameState.kept.first_dive_fixed`).
pub(crate) struct Stamp<'a> {
    pub vaults: &'a BTreeMap<String, Vault>,
    pub rarities: &'a Rarities,
    pub first: bool,
}
