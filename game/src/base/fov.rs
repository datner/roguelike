//! What perception reads. The rules that compute it stay in `fov`, which
//! re-exports this (ADR 0038).

use hecs::Entity;

use crate::base::map::{Grid, Map};
use crate::base::state::Reads;

/// How far the line of sight is followed from the player: no creature's eyes
/// reach farther (`Eyes.far`, checked at load). [Claude] draft.
pub const FAR: i32 = 20;

/// What perception reads: the world, the map and the player's view. Built by
/// `GameState::sight` or `Ctx::sight`, so a handler perceives with a `Ctx`
/// alone (ADR 0038).
#[derive(Clone, Copy)]
pub(crate) struct Sight<'a> {
    pub reads: Reads<'a>,
    pub map: &'a Map,
    pub visible: &'a Grid<bool>,
    /// In line of the player (`Memory::los`).
    pub los: &'a Grid<bool>,
    /// Lit (`Memory::lit`).
    pub lit: &'a Grid<bool>,
    pub player: Entity,
}
