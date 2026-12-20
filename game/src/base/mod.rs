//! The core set: the small modules every other module stands on (docs/plans/game-split.md).
//! Each is re-exported at the crate root under its old path, so no call site names `base`.
//! Edges leaving the set are listed in `scripts/cut-edges.tsv`, which only shrinks.

pub mod cell;
pub mod command;
pub mod content;
pub mod cost;
pub mod damage_type;
pub mod event;
pub mod health;
pub mod input;
pub mod map;
pub mod prio;
pub mod rarity;
pub mod resolve;
pub mod rng;
pub mod side;
pub mod state;
pub mod time;
pub mod worth;
pub mod zone;
