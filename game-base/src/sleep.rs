//! What sleep does that the body's own harm path needs: a sleeper wakes when harmed. The rest of
//! sleep (dozing, noticing, the alarm) is in `game`'s `sleep`.

use hecs::Entity;

use crate::command::Command;
use crate::entity::Dozing;
use crate::state::GameState;
use crate::verbs::Wake;

/// Something aimed at `target` has resolved (a blow, hit or miss, a shot, a
/// shove, damage, an effect): if it sleeps, it wakes. Only ever from the real
/// resolution, never from odds or previews.
pub fn harmed(state: &GameState, target: Entity) -> Option<Command> {
    state
        .entity(target)
        .is_some_and(|view| view.has::<Dozing>())
        .then(|| {
            Wake {
                actor: target,
                harmed: true,
            }
            .into()
        })
}
