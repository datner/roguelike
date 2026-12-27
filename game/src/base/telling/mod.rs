//! Telling (docs/plans/telling.md, ADR 0035): text that is told, such as a death's account,
//! is built from recorded facts by a speaker with an angle. This holds the fact layer: the
//! facts a death leaves (`facts`) and the ledger they are read from (`ledger`); the angles,
//! fragments and connectives that tell them (`words`); and the planner and realiser that
//! turn facts into a `Telling` (`tell`); a floor's traces, told on arrival (`traces`).

pub mod arrival;
pub mod epitaph;
pub mod keeper;
pub use game_base::telling::{facts, ledger, record};
pub mod samples;
pub mod tell;
pub mod traces;
pub mod words;

pub use record::{
    About, Band, Bar, Deepest, Epitaph, Fact, Facts, Key, Know, Ledger, SkillKind, Speaker, State,
    Weighed,
};
pub use tell::{Line, Stumble, Telling, Told, say, tell};
pub use words::{Occasion, Words, telling};
