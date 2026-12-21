//! The technique payload. The rules that ready and resolve it stay in
//! `technique`, which re-exports this.

use hecs::Entity;

/// `actor` performs `technique`, which it knows, at the tile `at` (ADR 0024):
/// a verb (ADR 0037).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Perform {
    pub actor: Entity,
    pub technique: Entity,
    pub at: (i32, i32),
}
