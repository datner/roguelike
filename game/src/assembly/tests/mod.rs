//! The core's tests that play a game: they name systems above the core, so they live
//! in the assembly, which names every one (docs/plans/core-lift.md, Where test support lives).

pub(crate) mod command;
mod state;
mod turn;
