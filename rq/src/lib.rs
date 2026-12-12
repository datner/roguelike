//! `rq`: a query tool for the RON content (docs/plans/rq.md). The library holds the parser and
//! the index so the pin tests can reach them; the commands live in `main.rs`.

pub mod index;
pub mod resolve;
pub mod search;
pub mod tree;
