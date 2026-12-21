//! The core set: the small modules every other module stands on (docs/plans/game-split.md).
//! Each is re-exported at the crate root under its old path, so no call site names `base`.
//! Edges leaving the set are listed in `scripts/cut-edges.tsv`, which only shrinks.

pub(crate) mod action;
pub(crate) mod attack;
pub(crate) mod blueprint;
pub(crate) mod blueprints;
pub(crate) mod cache;
pub mod cell;
pub(crate) mod climb;
pub(crate) mod combat;
pub mod command;
pub(crate) mod components;
pub mod content;
pub mod cost;
pub(crate) mod damage;
pub mod damage_type;
pub mod entity;
pub mod event;
pub mod health;
pub mod holding;
pub mod input;
pub mod map;
pub(crate) mod means;
pub(crate) mod means_table;
pub(crate) mod movement;
pub(crate) mod opportunity;
pub mod prio;
pub(crate) mod provoked;
pub(crate) mod ranged;
pub mod rarity;
pub(crate) mod reason;
pub(crate) mod reasons;
pub mod resolve;
pub mod rng;
pub(crate) mod scratch;
pub mod side;
pub mod skill;
mod spawning;
pub(crate) mod spell;
pub mod state;
pub(crate) mod strike;
pub(crate) mod technique;
pub mod time;
pub mod worth;
pub mod zone;
