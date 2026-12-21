//! The step and wait payloads. The rules that move and resolve them stay in
//! `assembly::movement`, which re-exports these.

use hecs::Entity;

/// Doing nothing for a standard action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wait {
    pub actor: Entity,
}
