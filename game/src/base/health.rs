//! The health types. Their rules (growing with Toughness, taking, healing, recovery) are
//! `crate::health`, the one writer (`scripts/owners.tsv`).

use hecs::Entity;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    pub current: i32,
    pub max: i32,
}

/// `entity` dies (`command::die`): pushed by the `Damage` that killed it, a
/// fall or a drowning. The player is marked `Dead` and kept; the rest despawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Die {
    pub entity: Entity,
}

/// Max health before Toughness: what the blueprint gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseHealth(pub i32);
