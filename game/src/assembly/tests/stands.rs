//! `Stands`, who stands where: the index answers as the world does, after every way a thing
//! comes to a tile, leaves one, or goes.

use hecs::Entity;

use crate::base::stands::Stands;
use crate::command::{Command, Move};
use crate::entity::{BlocksMovement, Position};
use crate::input::Dir;
use crate::state::GameState;
use crate::testkit::{Kit, bare_state, thing};

/// The index rebuilt from the world, to compare with the one play kept.
fn rebuilt(state: &GameState) -> Stands {
    Stands::of(state.reads())
}

/// Every entity's tile agrees both ways with its `Position`.
pub(super) fn agrees(state: &GameState) {
    let fresh = rebuilt(state);
    for (entity, at) in state.select::<(Entity, &Position)>().iter() {
        let tile = (at.x, at.y);
        assert_eq!(state.tile_of(entity), Some(tile), "{entity:?}: its tile");
        assert!(
            state.at(tile).things().any(|e| e == entity),
            "{entity:?}: on its tile"
        );
        assert_eq!(fresh.tile_of(entity), Some(tile));
    }
}

#[test]
fn a_spawn_with_a_position_stands_on_it() {
    let mut state = bare_state();
    let rat = thing("rat").at(4, 2).health(3).hostile().make(&mut state);
    assert_eq!(state.tile_of(rat), Some((4, 2)));
    assert_eq!(state.at((4, 2)).creature(), Some(rat));
    agrees(&state);
}

#[test]
fn a_step_moves_it_off_one_tile_and_onto_the_next() {
    let mut state = bare_state();
    let player = state.player();
    let from = state.tile_of(player).unwrap();
    state.run(Command::from(Move {
        actor: player,
        dir: Dir::E,
    }));
    let to = state.tile_of(player).unwrap();
    assert_ne!(from, to);
    assert!(
        state.at(from).things().all(|e| e != player),
        "off the tile it left"
    );
    assert_eq!(state.at(to).creature(), Some(player));
    agrees(&state);
}

#[test]
fn an_older_thing_stepping_onto_a_tile_after_a_newer_one_is_listed_first() {
    let mut state = bare_state();
    let player = state.player();
    let (x, y) = state.tile_of(player).unwrap();
    let newer = thing("crate").at(x + 1, y).make(&mut state);
    state.run(Command::from(Move {
        actor: player,
        dir: Dir::E,
    }));
    assert_eq!(state.tile_of(player), Some((x + 1, y)));
    let here: Vec<Entity> = state.at((x + 1, y)).things().collect();
    assert_eq!(here, vec![player, newer]);
    agrees(&state);
}

#[test]
fn a_despawned_thing_stands_nowhere() {
    let mut state = bare_state();
    let rat = thing("rat").at(4, 2).health(3).hostile().make(&mut state);
    state.drop_entity(rat);
    assert_eq!(state.tile_of(rat), None);
    assert!(state.at((4, 2)).things().next().is_none());
}

#[test]
fn a_tile_answers_what_is_on_it() {
    let mut state = bare_state();
    let rat = thing("rat").at(4, 2).health(3).hostile().make(&mut state);
    let boulder = thing("crate")
        .at(5, 2)
        .with(BlocksMovement)
        .make(&mut state);
    assert!(state.at((4, 2)).occupied() && !state.at((4, 2)).blocker());
    assert!(state.at((5, 2)).occupied() && state.at((5, 2)).blocker());
    assert_eq!(state.at((5, 2)).creature(), None);
    assert!(state.at((6, 2)).can_enter(), "open and empty");
    assert!(!state.at((4, 2)).can_enter());
    let _ = (rat, boulder);
}

#[test]
fn a_corpse_blocks_nothing_and_is_no_creature() {
    let mut state = bare_state();
    let rat = thing("rat").at(4, 2).health(3).hostile().make(&mut state);
    state.give(rat, crate::entity::Dead);
    assert_eq!(state.at((4, 2)).creature(), None);
    assert!(!state.at((4, 2)).occupied());
}

#[test]
fn the_nearest_ring_is_every_tile_exactly_that_far_and_none_twice() {
    let state = bare_state();
    for r in 0..=3 {
        let ring: Vec<(i32, i32)> = state.at((10, 5)).ring(r).map(|t| t.pos()).collect();
        let mut sorted = ring.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), ring.len(), "r={r}: no tile twice");
        assert!(
            ring.iter()
                .all(|&(x, y)| (x - 10).abs().max((y - 5).abs()) == r),
            "r={r}: every tile exactly r away"
        );
        let expected = if r == 0 { 1 } else { 8 * r as usize };
        assert_eq!(ring.len(), expected, "r={r}");
    }
}

#[test]
fn an_enemy_beside_is_found_and_one_two_away_is_not() {
    let mut state = bare_state();
    let player = state.player();
    let (x, y) = state.tile_of(player).unwrap();
    let near = thing("rat")
        .at(x + 1, y)
        .health(3)
        .hostile()
        .make(&mut state);
    assert_eq!(state.adjacent_enemy(player), Some(near));
    state.drop_entity(near);
    thing("rat")
        .at(x + 2, y)
        .health(3)
        .hostile()
        .make(&mut state);
    assert_eq!(state.adjacent_enemy(player), None);
}

#[test]
fn an_enemy_within_range_is_found_nearer_first_and_none_past_it() {
    let mut state = bare_state();
    let player = state.player();
    let (x, y) = state.tile_of(player).unwrap();
    let far = thing("rat")
        .at(x + 3, y)
        .health(3)
        .hostile()
        .make(&mut state);
    assert_eq!(state.enemy_within(player, 2), None);
    assert_eq!(state.enemy_within(player, 3), Some(far));
    let near = thing("rat")
        .at(x, y + 2)
        .health(3)
        .hostile()
        .make(&mut state);
    assert_eq!(state.enemy_within(player, 3), Some(near));
}
