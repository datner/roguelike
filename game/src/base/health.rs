//! The health types. Their rules (growing with Toughness, taking, healing, recovery) are
//! `crate::health`, the one writer (`scripts/owners.tsv`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    pub current: i32,
    pub max: i32,
}

/// Max health before Toughness: what the blueprint gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseHealth(pub i32);
