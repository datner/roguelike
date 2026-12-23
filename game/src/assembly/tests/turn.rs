use crate::base::turn::*;
use crate::event::{Ctx, Side};
use crate::state::GameState;
use crate::testkit::Kit;
use hecs::Entity;
use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;

use crate::command::{Command, Move, Step, Wait};
use crate::cost;
use crate::entity::{Dead, Energy, Position};
use crate::input::Dir;
use crate::prio;
use crate::reason::Reasons;
use crate::testkit::bare_state;
use crate::testkit::thing;

/// A step to `to` that no part has given a stumble.
fn step_to(to: (i32, i32)) -> Step {
    Step {
        to: Some(to),
        stumble_bp: None,
    }
}

/// Test part: refuses every step its holder's wearer takes.
struct Rooted;
/// Test part: blows every step its holder's wearer takes one tile south.
struct Drifts;
/// Test part: when its holder waits, it moves `0` east.
struct Shoves(Entity);
/// Test part: after every step it takes, its holder steps east again.
struct Restless;
/// Test part: lets a test hear what its holder hears.
struct Watched;

fn at(state: &GameState, who: Entity) -> (i32, i32) {
    let pos = state.part::<Position>(who).expect("has a tile");
    (pos.x, pos.y)
}

fn energy(state: &GameState, who: Entity) -> i64 {
    state.part::<Energy>(who).map_or(0, |e| e.0)
}

fn step(actor: Entity) -> Move {
    Move { actor, dir: Dir::E }
}

/// Records `seen(ctx, ev)` each time `E` reaches a `Watched` holder on
/// `side`.
fn watch<E: 'static, T: 'static>(
    state: &mut GameState,
    side: Side,
    seen: impl Fn(&Ctx<'_>, &E) -> T + 'static,
) -> Rc<RefCell<Vec<T>>> {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    state
        .events_mut()
        .on::<E, Watched>(prio::TEST_WATCH, side, move |ctx, _, ev| {
            log.borrow_mut().push(seen(ctx, &ev));
            ControlFlow::Continue(ev)
        });
    heard
}

fn goblin(state: &mut GameState, x: i32, y: i32) -> Entity {
    thing("goblin").at(x, y).health(5).energy(0).make(state)
}

#[test]
fn a_refusing_part_stops_the_step_and_its_holder_is_named() {
    let mut state = bare_state();
    let player = state.player();
    state.blueprints = state
        .blueprints
        .clone()
        .with_reasons(Reasons::listing(&["rooted"]));
    let roots = thing("roots")
        .with(Rooted)
        .attached_to(player)
        .make(&mut state);
    state.give(player, Watched);
    state
        .events_mut()
        .on::<Consider<Move>, Rooted>(prio::TEST_PART, Side::Actor, |ctx, _, ev| {
            let reason = ctx.blueprints.reasons().id("rooted").unwrap();
            ev.refuse(reason)
        });
    let exits = watch(&mut state, Side::Actor, |_, ev: &Done<Move>| ev.exit);
    let before = at(&state, player);

    state.run(step(player).into());

    assert_eq!(at(&state, player), before);
    let rooted = state.blueprints.reasons().id("rooted").unwrap();
    assert_eq!(
        *exits.borrow(),
        [Exit::Refused(Why {
            by: roots,
            reason: rooted
        })]
    );
}

#[test]
fn a_refusal_at_the_consider_costs_no_energy() {
    let mut state = bare_state();
    let player = state.player();
    state.blueprints = state
        .blueprints
        .clone()
        .with_reasons(Reasons::listing(&["rooted"]));
    state.give(player, Rooted);
    state.give(player, Energy(cost::MOVE));
    state
        .events_mut()
        .on::<Consider<Move>, Rooted>(prio::TEST_PART, Side::Actor, |ctx, _, ev| {
            let reason = ctx.blueprints.reasons().id("rooted").unwrap();
            ev.refuse(reason)
        });

    state.run(step(player).into());

    assert_eq!(energy(&state, player), cost::MOVE);
}

#[test]
fn an_action_nobody_answers_is_considered_once() {
    let mut state = bare_state();
    let player = state.player();
    state.give(player, Watched);
    let asked = watch(&mut state, Side::Actor, |_, ev: &Consider<Move>| ev.ask.to);

    state.run(step(player).into());

    assert_eq!(asked.borrow().len(), 1);
}

#[test]
fn a_commit_is_heard_near_the_action_and_not_beyond() {
    let mut state = bare_state();
    let player = state.player();
    let (x, y) = at(&state, player);
    let near = goblin(&mut state, x + NEAR, y);
    let far = goblin(&mut state, x + NEAR + 1, y + NEAR + 1);
    for who in [near, far] {
        state.give(who, Watched);
    }
    let heard = watch(&mut state, Side::Near, |ctx, _: &Commit<Any>| ctx.holder);

    state.run(Wait { actor: player }.into());

    assert_eq!(*heard.borrow(), [near]);
}

#[test]
fn a_done_reads_its_cause_and_root_from_the_turn() {
    let mut state = bare_state();
    let player = state.player();
    let goblin = goblin(&mut state, 5, 5);
    state.give(player, Shoves(goblin));
    state.give(goblin, Watched);
    state
        .events_mut()
        .on::<Done<Wait>, Shoves>(prio::TEST_PART, Side::Actor, |ctx, shoves, ev| {
            ctx.out.push(step(shoves.0).into());
            ControlFlow::Continue(ev)
        });
    let read = watch(&mut state, Side::Actor, |ctx, ev: &Done<Move>| {
        let during = ctx.during.unwrap();
        let cause = during.cause.unwrap();
        let root = ctx.turn.action(ctx.turn.root(ev.action)).unwrap();
        (
            ctx.turn.action(cause).unwrap().verb,
            ctx.turn.exit::<Wait>(cause),
            ctx.turn.ended(cause),
            root.verb,
            root.actor,
        )
    });

    state.run(Wait { actor: player }.into());

    assert_eq!(at(&state, goblin), (6, 5));
    assert_eq!(
        *read.borrow(),
        [(
            VerbId("Wait"),
            Some(Exit::Did(())),
            Some(Exit::Did(())),
            VerbId("Wait"),
            player
        )]
    );
}

#[test]
fn damage_reports_what_it_dealt_and_a_killing_blow_pushes_die() {
    use crate::assembly::tests::command::UNSOURCED;
    use crate::damage::Damage;
    let mut state = bare_state();
    let goblin = goblin(&mut state, 3, 1);
    state.give(goblin, Watched);
    let exits = watch(&mut state, Side::On, |_, ev: &Done<Damage>| ev.exit);

    state.run(
        Damage {
            target: goblin,
            amount: 2,
            cause: UNSOURCED,
        }
        .into(),
    );
    assert_eq!(*exits.borrow(), [Exit::Did(2)]);
    assert!(state.entity(goblin).is_some());

    state.run(
        Damage {
            target: goblin,
            amount: 9,
            cause: UNSOURCED,
        }
        .into(),
    );
    assert_eq!(*exits.borrow(), [Exit::Did(2), Exit::Did(9)]);
    // `Die` ran after the Do, before the turn drained.
    assert!(state.entity(goblin).is_none());
}

#[test]
fn damage_to_the_dead_ends_interrupted() {
    use crate::assembly::tests::command::UNSOURCED;
    use crate::damage::Damage;
    let mut state = bare_state();
    let goblin = goblin(&mut state, 3, 1);
    state.give(goblin, Watched);
    state.give(goblin, Dead);
    let exits = watch(&mut state, Side::On, |_, ev: &Done<Damage>| ev.exit);

    state.run(
        Damage {
            target: goblin,
            amount: 2,
            cause: UNSOURCED,
        }
        .into(),
    );
    assert_eq!(*exits.borrow(), [Exit::Interrupted]);
}

#[test]
fn done_any_hears_every_verb() {
    let mut state = bare_state();
    let player = state.player();
    state.give(player, Watched);
    let verbs = watch(&mut state, Side::Actor, |ctx, _: &Done<Any>| {
        ctx.during.unwrap().verb
    });

    state.run(Wait { actor: player }.into());
    state.run(step(player).into());

    assert_eq!(*verbs.borrow(), [VerbId("Wait"), VerbId("Move")]);
}

#[test]
fn a_move_of_the_dead_or_the_gone_is_interrupted() {
    let mut state = bare_state();
    let dead = goblin(&mut state, 5, 5);
    state.give(dead, Dead);
    let gone = goblin(&mut state, 8, 8);
    crate::holding::drop_with_holdings(&mut state, gone);

    for actor in [dead, gone] {
        let id = state.turn().next_id();
        crate::command::bracket_with::<_, crate::assembly::movement::MoveRules>(
            &mut state,
            step(actor),
            None,
        );
        assert_eq!(state.turn().ended(id), Some(Exit::Interrupted));
    }
    assert_eq!(at(&state, dead), (5, 5));
}

#[test]
fn only_the_turns_own_actor_pays() {
    let mut state = bare_state();
    let player = state.player();
    state.give(player, Energy(0));
    let goblin = goblin(&mut state, 5, 5);
    state.give(player, Shoves(goblin));
    state
        .events_mut()
        .on::<Done<Wait>, Shoves>(prio::TEST_PART, Side::Actor, |ctx, shoves, ev| {
            ctx.out.push(step(shoves.0).into());
            ControlFlow::Continue(ev)
        });

    state.run(Wait { actor: player }.into());
    assert_eq!(at(&state, goblin), (6, 5), "the goblin was moved");
    assert_eq!(energy(&state, goblin), 0, "on the player's turn, for free");
    assert_eq!(energy(&state, player), -cost::WAIT);

    state.run(step(goblin).into());
    assert_eq!(energy(&state, goblin), -cost::MOVE, "its own step costs");
}

#[test]
fn reactions_stop_at_the_cap_the_last_refused_exhausted() {
    let mut state = bare_state();
    let player = state.player();
    let goblin = goblin(&mut state, 5, 5);
    state.give(player, Shoves(goblin));
    state.give(goblin, Restless);
    state.give(goblin, Watched);
    state
        .events_mut()
        .on::<Done<Wait>, Shoves>(prio::TEST_PART, Side::Actor, |ctx, shoves, ev| {
            ctx.out.react(step(shoves.0).into());
            ControlFlow::Continue(ev)
        })
        .on::<Done<Move>, Restless>(prio::TEST_PART, Side::Actor, |ctx, _, ev| {
            if let Exit::Did(()) = ev.exit {
                ctx.out.react(step(ctx.during.unwrap().actor).into());
            }
            ControlFlow::Continue(ev)
        });
    let exits = watch(&mut state, Side::Actor, |ctx, ev: &Done<Move>| {
        (ctx.turn.depth(ev.action), ev.exit)
    });

    state.run(Wait { actor: player }.into());

    let exhausted = Why {
        by: goblin,
        reason: state.blueprints.reasons().exhausted(),
    };
    assert_eq!(
        *exits.borrow(),
        [
            (1, Exit::Did(())),
            (2, Exit::Did(())),
            (3, Exit::Did(())),
            (MAX_REACTIONS + 1, Exit::Refused(exhausted)),
        ]
    );
}

#[test]
fn only_reactions_count_toward_the_depth() {
    let mut state = bare_state();
    let action = Action::of_verb::<_, crate::assembly::movement::WaitRules>(
        &state,
        &Wait {
            actor: state.player(),
        },
    );
    let root = state.turn_mut().mint(action.clone(), None);
    let riposte = state
        .turn_mut()
        .mint(action.clone(), Some(Cause::Reaction(root)));
    let damage = state
        .turn_mut()
        .mint(action.clone(), Some(Cause::Consequence(riposte)));
    let death = state
        .turn_mut()
        .mint(action, Some(Cause::Consequence(damage)));

    assert_eq!(state.turn().depth(riposte), 1);
    assert_eq!(
        state.turn().depth(death),
        1,
        "its damage and death are no deeper"
    );
    assert_eq!(state.turn().root(death), root);
}

#[test]
fn a_tile_is_heard_by_what_stands_on_it_but_the_actor_in_spawn_order() {
    let mut state = bare_state();
    let player = state.player();
    let (first, second) = (goblin(&mut state, 3, 1), goblin(&mut state, 3, 1));
    let beside = goblin(&mut state, 4, 1);
    let mut action =
        Action::of_verb::<_, crate::assembly::movement::WaitRules>(&state, &Wait { actor: player });
    action.on = On::Tile(3, 1);

    assert_eq!(
        sides(state.reads(), &action),
        [(player, Side::Actor), (first, Side::On), (second, Side::On)]
    );
    // The actor is no occupant of the tile it acts on, only its actor.
    let mut action =
        Action::of_verb::<_, crate::assembly::movement::WaitRules>(&state, &Wait { actor: first });
    action.on = On::Tile(3, 1);
    assert_eq!(
        sides(state.reads(), &action),
        [(first, Side::Actor), (second, Side::On)]
    );
    assert!(
        !sides(state.reads(), &action)
            .iter()
            .any(|(who, _)| *who == beside)
    );
}

#[test]
fn what_a_do_pushes_is_caused_by_it() {
    let mut state = bare_state();
    let goblin = goblin(&mut state, 5, 5);
    let id = state.turn().next_id();

    crate::command::bracket_with::<_, crate::verbs::FallRules>(
        &mut state,
        crate::verbs::Fall(goblin),
        None,
    );

    let queued: Vec<Command> = state.commands().iter().copied().collect();
    assert_eq!(
        queued,
        [Command::Die(
            crate::verbs::Die { entity: goblin },
            Some(Cause::Consequence(id))
        )]
    );
}

#[test]
fn what_a_do_pushes_runs_before_what_its_done_pushes() {
    let mut state = bare_state();
    let player = state.player();
    state.give(player, Restless);
    state
        .events_mut()
        .on::<Done<Move>, Restless>(prio::TEST_PART, Side::Actor, |ctx, _, ev| {
            ctx.out.push(
                Wait {
                    actor: ctx.during.unwrap().actor,
                }
                .into(),
            );
            ControlFlow::Continue(ev)
        });
    let id = state.turn().next_id();

    crate::command::bracket_with::<_, crate::assembly::movement::MoveRules>(
        &mut state,
        step(player),
        None,
    );

    // The step's Do looks for items underfoot; its Done's part waits.
    let queued: Vec<Command> = state.commands().iter().copied().collect();
    assert_eq!(
        queued,
        [
            Command::FindItems(player),
            Command::Wait(Wait { actor: player }, Some(Cause::Consequence(id))),
        ]
    );
}

#[test]
fn the_turn_is_empty_once_the_queues_drain() {
    let mut state = bare_state();
    state.run(step(state.player()).into());
    assert!(state.turn().is_empty());
}

#[test]
fn a_preview_pushes_nothing() {
    let mut state = bare_state();
    let player = state.player();
    state.give(player, Drifts);
    state
        .events_mut()
        .on::<Consider<Move>, Drifts>(prio::TEST_PART, Side::Actor, |ctx, _, ev| {
            ctx.out.push(
                Wait {
                    actor: ev.verb.actor,
                }
                .into(),
            );
            ctx.out.react(
                Wait {
                    actor: ev.verb.actor,
                }
                .into(),
            );
            ControlFlow::Continue(ev)
        });

    let _ = preview::<_, crate::assembly::movement::MoveRules>(&state, step(player));

    assert!(state.commands().is_empty() && state.set_off().is_empty());
    assert!(state.turn().is_empty());
}

#[test]
fn a_rewritten_destination_is_where_the_step_goes_and_what_the_preview_says() {
    let mut state = bare_state();
    let player = state.player();
    let wind = thing("wind")
        .with(Drifts)
        .attached_to(player)
        .make(&mut state);
    state.events_mut().on::<Consider<Move>, Drifts>(
        prio::TEST_PART,
        Side::Actor,
        |_, _, mut ev| {
            ev.ask.to = ev.ask.to.map(|(x, y)| (x, y + 1));
            ControlFlow::Continue(ev)
        },
    );
    let (x, y) = at(&state, player);

    let asked = preview::<_, crate::assembly::movement::MoveRules>(&state, step(player));
    state.run(step(player).into());

    assert_eq!(
        asked,
        Asked {
            ask: step_to((x + 1, y + 1)),
            refused: None,
            trace: vec![Changed {
                by: wind,
                before: step_to((x + 1, y)),
                after: step_to((x + 1, y + 1)),
            }],
        }
    );
    assert_eq!(at(&state, player), (x + 1, y + 1));
}
