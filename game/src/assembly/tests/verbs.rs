use crate::base::action::{On, Verb};
use crate::base::effect::DurationChange;
use crate::base::state::GameState;
use crate::base::verbs::*;
use crate::cost;
use crate::entity::{Dead, Energy, Position};
use crate::prio;
use crate::reason::Reasons;
use crate::testkit::bare_state;
use crate::testkit::thing;
use hecs::Entity;

struct Numb;

fn floor_knife(state: &mut GameState) -> Entity {
    let at = *state.part::<Position>(state.player).unwrap();
    thing("knife").item().at(at.x, at.y).make(state)
}

#[test]
fn a_plain_verb_runs_in_its_bracket_and_pays_its_price() {
    let mut state = bare_state();
    let player = state.player;
    let knife = floor_knife(&mut state);
    state.give(player, Energy(cost::PICK_UP));

    state.run(PickUp(player).into());

    assert!(state.part::<Position>(knife).is_none(), "it is carried");
    assert_eq!(state.part::<Energy>(player).unwrap().0, 0);
    assert!(state.turn.is_empty(), "the turn drained");
}

#[test]
fn a_part_refusing_a_plain_verb_leaves_the_world_and_the_energy_alone() {
    let mut state = bare_state();
    let player = state.player;
    let knife = floor_knife(&mut state);
    state.give(player, Energy(cost::PICK_UP));
    state.blueprints = state
        .blueprints
        .clone()
        .with_reasons(Reasons::listing(&["numb"]));
    thing("numbness")
        .with(Numb)
        .attached_to(player)
        .make(&mut state);
    state.events.on::<crate::action::Consider<PickUp>, Numb>(
        prio::TEST_PART,
        crate::event::Side::Actor,
        |ctx, _, ev| ev.refuse(ctx.blueprints.reasons().id("numb").unwrap()),
    );

    state.run(PickUp(player).into());

    assert!(
        state.part::<Position>(knife).is_some(),
        "still on the floor"
    );
    assert_eq!(state.part::<Energy>(player).unwrap().0, cost::PICK_UP);
}

#[test]
fn a_dead_actors_plain_verb_is_interrupted() {
    let mut state = bare_state();
    let player = state.player;
    let knife = floor_knife(&mut state);
    state.give(player, Dead);

    state.run(PickUp(player).into());

    assert!(state.part::<Position>(knife).is_some());
}
