//! Helpers for other crates' tests, behind the `testing` feature that only their dev-dependencies turn on: a frontend's flow test sets up what play would take many turns to reach. Never in play.

use crate::spawn::Spawn;
use crate::state::GameState;
use crate::view::ItemRef;

/// One of blueprint `name` in the player's pack, as if picked up.
pub fn give(state: &mut GameState, name: &str) -> Option<ItemRef> {
    let player = state.player;
    let thing = state
        .spawn(Spawn::blueprint(name).carried_by(player))
        .ok()?;
    ItemRef::of(&state.world, thing)
}

/// The player stands at `at`, on whatever is there.
pub fn put_player(state: &mut GameState, at: (i32, i32)) {
    let player = state.player;
    let _ = state
        .world
        .insert_one(player, crate::entity::Position { x: at.0, y: at.1 });
}

/// `count` of blueprint `name` asleep (`Sleeps` with this `hears`, no ambush
/// bonus) on the nearest open, empty tiles at least `from` tiles from the
/// player, ring by ring and by rows within a ring: a sleeping group to explore
/// round or to look at. Where each lies.
pub fn sleeping_group(
    state: &mut GameState,
    name: &str,
    hears: i32,
    from: i32,
    count: usize,
) -> Vec<(i32, i32)> {
    let Some(me) = state
        .world
        .get::<&crate::entity::Position>(state.player)
        .ok()
        .map(|pos| (pos.x, pos.y))
    else {
        return Vec::new();
    };
    let mut placed = Vec::new();
    for ring in from.. {
        if ring > from + state.map.width.max(state.map.height) || placed.len() == count {
            break;
        }
        for y in me.1 - ring..=me.1 + ring {
            for x in me.0 - ring..=me.0 + ring {
                let on_ring = (x - me.0).abs().max((y - me.1).abs()) == ring;
                let open = crate::map::Tile::is_open(state.map.get(x, y));
                if placed.len() < count
                    && on_ring
                    && open
                    && !crate::spell::occupied(&state.world, (x, y))
                {
                    let spawn = Spawn::blueprint(name)
                        .at(x, y)
                        .with(crate::entity::Sleeps { hears, hit_bp: 0 })
                        .with(crate::entity::Dozing);
                    if state.spawn(spawn).is_ok() {
                        placed.push((x, y));
                    }
                }
            }
        }
    }
    placed
}

/// Everything asleep wakes, as if each had been struck.
pub fn wake_all(state: &mut GameState) {
    let sleepers: Vec<hecs::Entity> = state
        .world
        .query::<hecs::Entity>()
        .with::<&crate::entity::Dozing>()
        .iter()
        .collect();
    for actor in sleepers {
        state.run(crate::command::Command::Wake {
            actor,
            harmed: false,
        });
    }
}
