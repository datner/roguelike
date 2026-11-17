//! Telling (docs/plans/telling.md, ADR 0035): text that is told, such as a death's account,
//! is built from recorded facts by a speaker with an angle. This holds the fact layer: the
//! facts a death leaves (`facts`) and the ledger they are read from (`ledger`).

pub mod facts;
pub mod ledger;

pub use facts::{Fact, Facts, SkillKind, Weighed};
pub use ledger::{Deepest, Ledger};
