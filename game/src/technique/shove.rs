use hecs::Entity;

use crate::command::Command;
use crate::entity::Rider;
use crate::grammar::Subject;
use crate::map::Tile;
use crate::ranged;
use crate::spell;
use crate::state::GameState;

use super::perform::stagger;

/// Applies `Command::Ride`: `rider` on `target`, unless the hit killed it (its
/// `Die` is queued after the rider, so health is what tells).
pub(crate) fn ride(state: &mut GameState, actor: Entity, target: Entity, rider: Rider) {
    let alive = state
        .part::<crate::entity::Health>(target)
        .is_some_and(|health| health.current > 0);
    if !alive {
        return;
    }
    match rider {
        Rider::Shove { tiles } => shove(state, actor, target, tiles),
        Rider::Effect(blueprint) => {
            crate::effect::apply_effect(state, target, blueprint, Some(actor));
        }
    }
}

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

/// `target` moves straight away from `pusher` (`shove_landing`). No RNG and
/// no damage from what it meets.
pub(crate) fn shove(state: &mut GameState, pusher: Entity, target: Entity, tiles: i32) {
    let Some(start) = ranged::position(state, target) else {
        return;
    };
    // A braced creature holds its ground, whether the shove is a rider or a
    // weapon's knock-back.
    if !crate::effect::braces(state.reads(), target, state.now).is_empty() {
        let held = Subject::of(state.reads(), target);
        state.log.push(held.sentence("hold", "firm"));
        return;
    }
    let Some(Landing { at, ends }) = shove_landing(state, pusher, target, tiles) else {
        return;
    };
    if let Some(command) = crate::sleep::harmed(state, target) {
        state.commands.push_back(command);
    }
    // Before a drop too: the player hauls out of water where the shove left them.
    crate::command::relocate(state, target, at, crate::fx::Moved::Shoved);
    // A broken wind-up leaves it open: a free shove makes no opening of its own.
    let broken = at != start && stagger(state, target);
    match ends {
        Ends::Drop(Tile::DeepWater) => {
            return state
                .commands
                .push_back(Command::from(crate::verbs::Sink(target)));
        }
        Ends::Drop(_) => {
            return state
                .commands
                .push_back(Command::from(crate::verbs::Fall(target)));
        }
        // Driven into something solid: an opening. A shove across open floor makes none.
        Ends::Stopped => crate::effect::unbalance(state, target),
        Ends::Free if broken => crate::effect::unbalance(state, target),
        Ends::Free => {}
    }
    let shoved = Subject::of(state.reads(), target);
    if at == start {
        state.log.push(shoved.sentence("hold", "firm"));
        return;
    }
    state.log.push(shoved.sentence("be", "shoved back"));
    if target == state.player {
        state.commands.push_back(Command::FindItems(target));
    }
}
