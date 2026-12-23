//! The missile verbs' payloads. The flight's rules stay in `ranged`, which
//! re-exports these.

use hecs::Entity;

use crate::base::action::Verb;
use crate::base::entity::Position;
use crate::base::state::GameState;

/// Where `entity` stands, as a tile: the read every aim and shove starts from.
pub fn position(state: &GameState, entity: Entity) -> Option<(i32, i32)> {
    let at = state.part::<Position>(entity)?;
    Some((at.x, at.y))
}

/// `actor` hurls `item`, carried or equipped, at the tile `at`: it flies to
/// the first creature or wall on the line (ADR 0013) and comes to rest there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Throw {
    pub actor: Entity,
    pub item: Entity,
    pub at: (i32, i32),
}

impl Verb for Throw {
    const NAME: &'static str = "Throw";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.item)]
    }
}

impl Verb for Fire {
    const NAME: &'static str = "Fire";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }
}

impl Verb for Land {
    const NAME: &'static str = "Land";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.shooter
    }

    /// Only the missile: it lands even if the shooter died on the way.
    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.missile), None]
    }
}

/// `actor` shoots the launcher it wields at the tile `at`, with the nocked
/// arrow or else the next one in an equipped quiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fire {
    pub actor: Entity,
    pub at: (i32, i32),
}

/// A missile comes to rest after its flight: on the floor where the flight
/// ended, found, or broken if it struck a creature and its chance came up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Land {
    pub shooter: Entity,
    pub missile: Entity,
    /// Where the flight ended.
    pub at: (i32, i32),
    /// The creature the flight hit, so there is a strike to read.
    pub target: Option<Entity>,
    /// Chance, out of 10 000, that it is lost when it struck a creature.
    pub break_bp: Option<u32>,
}

use crate::FlightLook;
use crate::Rgb;

/// A missile's flight, left for the frontend to animate: how it looks and the
/// tiles it crossed. The world has already moved on by the time it is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trail {
    pub glyph: char,
    pub fg: Rgb,
    pub path: Vec<(i32, i32)>,
    /// What its flight carries besides the glyph (its `FlightLook`).
    pub look: FlightLook,
}

/// Chebyshev distance: the steps of eight-way movement between two tiles.
pub fn distance(from: (i32, i32), to: (i32, i32)) -> i32 {
    (to.0 - from.0).abs().max((to.1 - from.1).abs())
}

/// The tiles from `from` (not included) to `to` (included): Bresenham's
/// line, integer only. Empty when the two are the same tile.
pub fn line(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let (dx, dy) = ((to.0 - from.0).abs(), -(to.1 - from.1).abs());
    let (step_x, step_y) = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
    let (mut x, mut y) = from;
    let mut error = dx + dy;
    let mut tiles = Vec::new();
    while (x, y) != to {
        let doubled = 2 * error;
        if doubled >= dy {
            error += dy;
            x += step_x;
        }
        if doubled <= dx {
            error += dx;
            y += step_y;
        }
        tiles.push((x, y));
    }
    tiles
}
