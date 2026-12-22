//! `Spawn`: what to create and where it goes, handed to `GameState::spawn`,
//! the only way entities are made (ADR 0008). Placement and holding are
//! described here once instead of patched on after each spawn.

#[cfg(test)]
pub(crate) use crate::base::spawn::Held;
pub(crate) use crate::base::spawn::Spawn;
