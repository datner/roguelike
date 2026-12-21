//! The missile verbs' payloads. The flight's rules stay in `ranged`, which
//! re-exports these.

use hecs::Entity;

use crate::base::state::GameState;
use crate::entity::Position;

/// Where `entity` stands, as a tile: the read every aim and shove starts from.
pub(crate) fn position(state: &GameState, entity: Entity) -> Option<(i32, i32)> {
    let at = state.part::<Position>(entity)?;
    Some((at.x, at.y))
}

/// `actor` hurls `item`, carried or equipped, at the tile `at`: it flies to
/// the first creature or wall on the line (ADR 0013) and comes to rest there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Throw {
    pub actor: Entity,
    pub item: Entity,
    pub at: (i32, i32),
}

/// `actor` shoots the launcher it wields at the tile `at`, with the nocked
/// arrow or else the next one in an equipped quiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fire {
    pub actor: Entity,
    pub at: (i32, i32),
}

/// A missile comes to rest after its flight: on the floor where the flight
/// ended, found, or broken if it struck a creature and its chance came up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Land {
    pub shooter: Entity,
    pub missile: Entity,
    /// Where the flight ended.
    pub at: (i32, i32),
    /// The creature the flight hit, so there is a strike to read.
    pub target: Option<Entity>,
    /// Chance, out of 10 000, that it is lost when it struck a creature.
    pub break_bp: Option<u32>,
}
