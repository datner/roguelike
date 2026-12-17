use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;

use super::*;
use crate::action::{Consider, Done, Exit};
use crate::combat::CERTAIN;
use crate::entity::Health;
use crate::event::Side;
use crate::prio;
use crate::state::tests::bare_state;
use crate::testkit::{sure_hits, thing};

/// Test part: its holder's hits are all critical, for double damage.
#[derive(Debug, Clone, Copy)]
struct Keen;

/// Test part: its holder dodges every blow perfectly.
#[derive(Debug, Clone, Copy)]
struct Slippery;

/// The player, with natural 4-4, and a 1000 HP dummy beside them.
fn duel() -> (GameState, Entity) {
    let mut state = bare_state();
    let player = state.player;
    state
        .world
        .insert_one(player, crate::entity::Melee { min: 4, max: 4 })
        .unwrap();
    let dummy = thing("dummy")
        .health(1000)
        .hostile()
        .at(2, 1)
        .make(&mut state);
    (state, dummy)
}

fn strike(state: &GameState, target: Entity) -> Strike {
    let dice = combat::strike(&state.world, state.blueprints.skills(), state.player).unwrap();
    Strike::of(state.player, target, dice)
}

fn health(state: &GameState, who: Entity) -> i32 {
    state.world.get::<&Health>(who).unwrap().current
}

#[test]
fn a_strike_that_lands_pushes_its_damage() {
    let (mut state, dummy) = duel();
    let player = state.player;
    sure_hits(&mut state, player);
    state.run(strike(&state, dummy).into());
    assert_eq!(health(&state, dummy), 1000 - 4);
}

/// The player wielding a weapon of `reach` tiles, with a dummy `apart`
/// tiles east of them along open floor.
fn wielding(reach: Option<i32>, apart: i32) -> (GameState, Entity) {
    let mut state = bare_state();
    let player = state.player;
    state
        .world
        .insert_one(player, crate::entity::Position { x: 1, y: 1 })
        .unwrap();
    let weapon = thing("pole")
        .item()
        .weapon(4, 4, crate::entity::Stat::Strength)
        .equipped_on(player, 2);
    match reach {
        Some(reach) => weapon.with(crate::entity::Reaches(reach)).make(&mut state),
        None => weapon.make(&mut state),
    };
    let dummy = thing("dummy")
        .health(1000)
        .hostile()
        .at(1 + apart, 1)
        .make(&mut state);
    sure_hits(&mut state, player);
    (state, dummy)
}

/// Whether the player's strike at `dummy` landed.
fn lands(state: &mut GameState, dummy: Entity) -> bool {
    let blow = strike(state, dummy);
    state.run(blow.into());
    health(state, dummy) < 1000
}

#[test]
fn a_reaching_weapon_strikes_two_tiles_across_open_floor() {
    let (mut state, dummy) = wielding(Some(2), 2);
    assert!(lands(&mut state, dummy));
}

#[test]
fn a_reaching_weapon_does_not_strike_past_a_creature() {
    let (mut state, dummy) = wielding(Some(2), 2);
    thing("man").health(100).at(2, 1).make(&mut state);
    assert!(!lands(&mut state, dummy));
}

#[test]
fn a_reaching_weapon_does_not_strike_past_a_wall() {
    let (mut state, dummy) = wielding(Some(2), 2);
    state.map.set(2, 1, crate::map::Tile::Wall);
    assert!(!lands(&mut state, dummy));
}

#[test]
fn a_weapon_without_reaches_strikes_one_tile_only() {
    let (mut state, dummy) = wielding(None, 2);
    assert!(!lands(&mut state, dummy));
    let (mut state, dummy) = wielding(None, 1);
    assert!(lands(&mut state, dummy));
}

/// A means the content adds that does not roll, and a thing that
/// delivers by it.
fn psionic(state: &mut GameState) -> Entity {
    use crate::entity::Delivers;
    use crate::means::MeansTable;
    state
        .blueprints
        .set_means(MeansTable::listing(&[("Psionic", false, HurtBy::Shot)]));
    thing("focus")
        .with(Delivers(vec!["Psionic".into()]))
        .make(state)
}

#[test]
fn a_means_from_data_that_does_not_roll_always_lands() {
    let (mut state, dummy) = duel();
    // Odds that would never land a blow, and a dodge that never fails.
    state.world.insert_one(dummy, Slippery).unwrap();
    state
        .events
        .on::<Consider<Strike>, Slippery>(prio::TEST_PART, Side::On, |_, _, mut ev| {
            ev.ask.hit_bp = 0;
            ev.ask.perfect_bp = CERTAIN;
            ControlFlow::Continue(ev)
        });
    let focus = psionic(&mut state);
    let mut plain = state.rngs.combat.clone();
    let _ = rand::RngExt::random_range(&mut plain, 4..=4);
    let focused = Strike {
        via: Some(focus),
        ..strike(&state, dummy)
    };
    assert!(!state.blueprints.means().rolls(&focused.how(&state).means));
    state.run(focused.into());
    assert_eq!(health(&state, dummy), 1000 - 4, "it landed, odds ignored");
    assert_eq!(state.rngs.combat, plain, "no odds were drawn, only damage");
    // The same strike by its default means is dodged.
    state.run(strike(&state, dummy).into());
    assert_eq!(
        health(&state, dummy),
        1000 - 4,
        "a blow rolls and is dodged"
    );
}

#[test]
fn a_crit_adds_its_percent_and_draws_only_when_it_can_happen() {
    let (mut state, dummy) = duel();
    let player = state.player;
    sure_hits(&mut state, player);
    state.world.insert_one(player, Keen).unwrap();
    state
        .events
        .on::<Consider<Strike>, Keen>(prio::TEST_PART, Side::Actor, |_, _, mut ev| {
            ev.ask.crit_bp = CERTAIN;
            ev.ask.crit_pct = 100;
            ControlFlow::Continue(ev)
        });
    state.run(strike(&state, dummy).into());
    assert_eq!(health(&state, dummy), 1000 - 8, "a crit doubles");

    // No chance, no draw: a plain strike draws only its damage.
    let _ = state.world.remove_one::<Keen>(player);
    let mut plain = state.rngs.combat.clone();
    let _ = rand::RngExt::random_range(&mut plain, 4..=4);
    state.run(strike(&state, dummy).into());
    assert_eq!(state.rngs.combat, plain);
}

#[test]
fn its_done_tells_the_defender_how_it_landed() {
    let (mut state, dummy) = duel();
    state.world.insert_one(dummy, Slippery).unwrap();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    state
        .events
        .on::<Consider<Strike>, Slippery>(prio::TEST_PART, Side::On, |_, _, mut ev| {
            ev.ask.hit_bp = 0;
            ev.ask.perfect_bp = CERTAIN;
            ControlFlow::Continue(ev)
        })
        .on::<Done<Strike>, Slippery>(prio::TEST_PART, Side::On, move |_, _, ev| {
            log.borrow_mut().push(ev.exit);
            ControlFlow::Continue(ev)
        });
    state.run(strike(&state, dummy).into());
    assert_eq!(
        *heard.borrow(),
        [Exit::Did(Struck {
            outcome: Outcome::PerfectDodge,
            crit: false
        })]
    );
    assert_eq!(health(&state, dummy), 1000);
}

#[test]
fn a_strike_at_the_gone_is_interrupted_and_draws_nothing() {
    let (mut state, dummy) = duel();
    let verb = strike(&state, dummy);
    state.world.despawn(dummy).unwrap();
    let before = state.rngs.combat.clone();
    let id = state.turn.next_id();
    crate::command::bracket(&mut state, verb, None);
    assert_eq!(state.turn.exit::<Strike>(id), Some(Exit::Interrupted));
    assert_eq!(state.rngs.combat, before);
}
