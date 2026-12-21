//! The cache verbs' payloads. The rules that offer and take finds stay in
//! `cache`, which re-exports these.

use hecs::Entity;

/// `actor` took `item`, one of a cache's offered finds: the rest of its group are lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Forfeit {
    pub actor: Entity,
    pub item: Entity,
}
