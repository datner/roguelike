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

/// The creature at `at` left open (an `OffBalance` on it, as a trip leaves
/// it): a frontend's shot of the `!` over it. Whether one stood there.
pub fn unbalance(state: &mut GameState, at: (i32, i32)) -> bool {
    let Some(creature) = crate::technique::creature_at(&state.world, at) else {
        return false;
    };
    crate::effect::unbalance(state, creature);
    crate::command::apply_commands(state);
    state.fx.clear();
    true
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

/// `hostile_along`, and the creature gets the `Opportunist` part: the frozen
/// `fixtures/data/` creatures lack it, so `front` flow tests of the free-blow
/// warning (docs/plans/opportunity.md) call this instead of regenerating them.
pub fn opportunist_along(
    state: &mut GameState,
    name: &str,
    dir: (i32, i32),
    reach: i32,
) -> Option<(i32, i32)> {
    let at = hostile_along(state, name, dir, reach)?;
    let foe = state
        .world
        .query::<(hecs::Entity, &crate::entity::Position)>()
        .iter()
        .find(|(entity, pos)| (pos.x, pos.y) == at && *entity != state.player)
        .map(|(entity, _)| entity)?;
    let _ = state.world.insert_one(foe, crate::entity::Opportunist);
    Some(at)
}

/// One of blueprint `name`, awake, on the open tile furthest from the player
/// along `dir` (a unit step) within `reach` tiles, with a clear line to the
/// player; an archer's quiver is stocked. Where it stands: a hostile whose
/// forecast to look at.
pub fn hostile_along(
    state: &mut GameState,
    name: &str,
    dir: (i32, i32),
    reach: i32,
) -> Option<(i32, i32)> {
    let me = state
        .world
        .get::<&crate::entity::Position>(state.player)
        .ok()
        .map(|pos| (pos.x, pos.y))?;
    let mut spot = None;
    for step in 1..=reach {
        let at = (me.0 + dir.0 * step, me.1 + dir.1 * step);
        if !crate::map::Tile::is_open(state.map.get(at.0, at.1)) {
            break;
        }
        spot = Some(at);
    }
    let at = spot?;
    let hostile = state.spawn(Spawn::blueprint(name).at(at.0, at.1)).ok()?;
    let quiver = crate::equipment::equipped(&state.world, hostile)
        .into_iter()
        .map(|(item, _)| item)
        .find(|&item| state.world.satisfies::<&crate::entity::Quiver>(item));
    if let Some(quiver) = quiver {
        for _ in 0..4 {
            let _ = state.spawn(Spawn::blueprint("Arrow").carried_by(quiver));
        }
    }
    Some(at)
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
        state.run(
            crate::verbs::Wake {
                actor,
                harmed: false,
            }
            .into(),
        );
    }
}
