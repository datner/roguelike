//! Telling (docs/plans/telling.md, ADR 0035): text that is told, such as a death's account,
//! is built from recorded facts by a speaker with an angle. This holds the fact layer: the
//! facts a death leaves (`facts`) and the ledger they are read from (`ledger`); the angles,
//! fragments and connectives that tell them (`words`); and the planner and realiser that
//! turn facts into a `Telling` (`tell`); a floor's traces, told on arrival (`traces`).

pub mod epitaph;
pub mod facts;
pub mod ledger;
pub mod samples;
pub mod tell;
pub mod traces;
pub mod words;

pub use epitaph::Epitaph;
pub use facts::{Band, Fact, Facts, Key, SkillKind, Weighed};
pub use ledger::{Bar, Deepest, Ledger};
pub use tell::{About, Know, Line, Speaker, State, Stumble, Telling, Told, say, tell};
pub use words::{Occasion, Words};
