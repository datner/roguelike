//! A shove and the ride that carries it: the rules the landing forecast in
//! `base::technique` leaves out.

use hecs::Entity;

use crate::base::fx::Moved;
use crate::base::map::Tile;
use crate::base::ranged;
use crate::base::resolve::Resolve;
use crate::base::technique::{Ends, Landing, shove_landing, stagger_resolve};
use crate::base::verbs::{Fall, Sink};
use crate::command::{Command, relocate};
use crate::effect;
use crate::entity::Rider;
use crate::grammar::Subject;
use crate::sleep;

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
    relocate(r, target, at, Moved::Shoved);
    // A broken wind-up leaves it open: a free shove makes no opening of its own.
    let broken = at != start && stagger_resolve(r, target);
    match ends {
        Ends::Drop(Tile::DeepWater) => {
            return r.push(Command::from(Sink(target)));
        }
        Ends::Drop(_) => {
            return r.push(Command::from(Fall(target)));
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
    if target == r.state().player() {
        r.push(Command::FindItems(target));
    }
}

/// A shove as a test sets it up: through `Ride`'s bracket, so it runs on a `Resolve`.
#[cfg(test)]
pub(crate) fn shove_now(
    state: &mut crate::state::GameState,
    pusher: Entity,
    target: Entity,
    tiles: i32,
) {
    state.run(
        crate::base::verbs::Ride {
            actor: pusher,
            target,
            rider: Rider::Shove { tiles },
        }
        .into(),
    );
}
