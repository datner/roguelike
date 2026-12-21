use hecs::Entity;

use crate::base::map::Tile;
use crate::base::ranged;
use crate::base::spell;
use crate::base::state::GameState;

/// How a shove ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ends {
    /// Over the edge: into this chasm or deep water.
    Drop(Tile),
    /// Driven into a wall, a closed door or a creature: an opening.
    Stopped,
    /// All the tiles it had, across open floor.
    Free,
}

/// Where a shove leaves its target and how it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Landing {
    pub at: (i32, i32),
    pub ends: Ends,
}

/// Where `pusher`'s shove of up to `tiles` leaves `target`: straight away,
/// a tile at a time. One function for the shove and for the AI's forecast of
/// it, so the two agree as `footprint` makes aim and cast agree. Reads only.
pub(crate) fn shove_landing(
    state: &GameState,
    pusher: Entity,
    target: Entity,
    tiles: i32,
) -> Option<Landing> {
    let from = ranged::position(state, pusher)?;
    let start = ranged::position(state, target)?;
    let step = ((start.0 - from.0).signum(), (start.1 - from.1).signum());
    let mut at = start;
    for _ in 0..tiles {
        let next = (at.0 + step.0, at.1 + step.1);
        let tile = state.map.get(next.0, next.1);
        if step != (0, 0)
            && Tile::is_drop(tile)
            && let Some(&drop) = tile
        {
            return Some(Landing {
                at,
                ends: Ends::Drop(drop),
            });
        }
        if step == (0, 0) || !Tile::is_open(tile) || spell::occupied(state.reads(), next) {
            return Some(Landing {
                at,
                ends: Ends::Stopped,
            });
        }
        at = next;
    }
    Some(Landing {
        at,
        ends: Ends::Free,
    })
}
