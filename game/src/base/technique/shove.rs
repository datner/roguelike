use hecs::Entity;

use crate::base::command::Command;
use crate::base::entity::Rider;
use crate::base::grammar::Subject;
use crate::base::ranged;
use crate::base::spell;
use crate::base::state::GameState;
use crate::effect;
use crate::map::Tile;
use crate::sleep;

use super::perform::stagger_resolve;
use crate::base::resolve::Resolve;

/// Applies `Command::Ride`: `rider` on `target`, unless the hit killed it (its
/// `Die` is queued after the rider, so health is what tells).
pub(crate) fn ride(r: &mut Resolve<'_>, actor: Entity, target: Entity, rider: Rider) {
    let alive = r
        .state()
        .part::<crate::base::health::Health>(target)
        .is_some_and(|health| health.current > 0);
    if !alive {
        return;
    }
    match rider {
        Rider::Shove { tiles } => shove(r, actor, target, tiles),
        Rider::Effect(blueprint) => {
            effect::apply_effect_resolve(r, target, blueprint, Some(actor));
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
fn shove(r: &mut Resolve<'_>, pusher: Entity, target: Entity, tiles: i32) {
    let Some(start) = ranged::position(r.state(), target) else {
        return;
    };
    // A braced creature holds its ground, whether the shove is a rider or a
    // weapon's knock-back.
    if !effect::braces(r.state().reads(), target, r.state().now).is_empty() {
        let held = Subject::of(r.state().reads(), target);
        r.beside().log.push(held.sentence("hold", "firm"));
        return;
    }
    let Some(Landing { at, ends }) = shove_landing(r.state(), pusher, target, tiles) else {
        return;
    };
    if let Some(command) = sleep::harmed(r.state(), target) {
        r.push(command);
    }
    // Before a drop too: the player hauls out of water where the shove left them.
    crate::command::relocate(r, target, at, crate::base::fx::Moved::Shoved);
    // A broken wind-up leaves it open: a free shove makes no opening of its own.
    let broken = at != start && stagger_resolve(r, target);
    match ends {
        Ends::Drop(Tile::DeepWater) => {
            return r.push(Command::from(crate::base::verbs::Sink(target)));
        }
        Ends::Drop(_) => {
            return r.push(Command::from(crate::base::verbs::Fall(target)));
        }
        // Driven into something solid: an opening. A shove across open floor makes none.
        Ends::Stopped => effect::unbalance_resolve(r, target),
        Ends::Free if broken => effect::unbalance_resolve(r, target),
        Ends::Free => {}
    }
    let shoved = Subject::of(r.state().reads(), target);
    if at == start {
        r.beside().log.push(shoved.sentence("hold", "firm"));
        return;
    }
    r.beside().log.push(shoved.sentence("be", "shoved back"));
    if target == r.state().player {
        r.push(Command::FindItems(target));
    }
}

/// A shove as a test sets it up: through `Ride`'s bracket, so it runs on a `Resolve`.
#[cfg(test)]
pub(crate) fn shove_now(state: &mut GameState, pusher: Entity, target: Entity, tiles: i32) {
    state.run(
        crate::base::verbs::Ride {
            actor: pusher,
            target,
            rider: Rider::Shove { tiles },
        }
        .into(),
    );
}
