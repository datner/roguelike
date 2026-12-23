//! The core's tests that play a game: they name systems above the core, so they live
//! in the assembly, which names every one (docs/plans/core-lift.md, Where test support lives).

mod blueprints;
pub(crate) mod command;
mod content;
mod damage_type;
mod equipment;
pub(crate) mod map;
mod means_table;
mod reasons;
mod save;
mod side;
pub(crate) mod skill_book;
mod stands;
mod state;
mod state_mutation;
mod tiles;
mod turn;
mod verbs;
mod worth;
pub(crate) mod zone;
