//! The fact layer of telling (docs/plans/telling.md): the facts a death leaves (`facts`) and
//! the ledger they are read from (`ledger`).

pub mod facts;
pub mod ledger;
pub use game_core::base::telling::record;
