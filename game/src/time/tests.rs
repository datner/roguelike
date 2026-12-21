use crate::command::{Move, Wait};
use std::ops::ControlFlow;

use super::*;
use crate::action::{Done, Exit};
use crate::command::MAX_COMMANDS_PER_STEP;
use crate::command::tests::UNSOURCED;
use crate::cost;
use crate::damage::Damage;
use crate::entity::{Health, Position};
use crate::input::{Dir, InputEvent};
use crate::state::tests::{bare_state, test_blueprints};
use crate::testkit::{blank, last_log, sure_hits};
use crate::verbs::Die;

/// A state whose player is not scheduled, so `step` never stops for input.
fn unscheduled_player() -> GameState {
    let mut state = bare_state();
    state.world.remove_one::<Energy>(state.player).unwrap();
    state
}

fn actor(state: &mut GameState, speed: u32, energy: i64, seq: u64) -> Entity {
    blank().speed(speed).energy(energy).seq(seq).make(state)
}

fn steps(state: &mut GameState, n: usize) -> Vec<Step> {
    (0..n).map(|_| step(state)).collect()
}

fn actors_in_order(state: &mut GameState, n: usize) -> Vec<Entity> {
    let mut acted = Vec::new();
    while acted.len() < n {
        if let Step::Actor(actor) = step(state) {
            acted.push(actor);
        }
    }
    acted
}

#[test]
fn a_double_speed_actor_acts_twice_per_normal_action() {
    let mut state = unscheduled_player();
    let fast = actor(&mut state, 200, 0, 1);
    let slow = actor(&mut state, 100, 0, 2);

    let order = actors_in_order(&mut state, 2 + 3 * 9);
    assert_eq!(order[..2], [fast, slow], "both ready at tick 0");
    // After the first round, every slow action is preceded by exactly
    // two fast ones.
    for window in order[2..].chunks(3) {
        assert_eq!(window, [fast, fast, slow]);
    }
    assert_eq!(state.now, Tick(900));
}

#[test]
fn equally_ready_actors_act_in_spawn_seq_order_not_entity_order() {
    let mut state = unscheduled_player();
    let spawned_first = actor(&mut state, 100, 0, 9);
    let spawned_second = actor(&mut state, 100, 0, 3);
    assert_eq!(
        actors_in_order(&mut state, 4),
        [spawned_second, spawned_first, spawned_second, spawned_first]
    );
}

#[test]
fn rescheduling_keeps_stable_effect_order_and_collapses_duplicates() {
    let mut state = unscheduled_player();
    let first = actor(&mut state, 100, 0, 1);
    let second = actor(&mut state, 100, 0, 2);
    let third = actor(&mut state, 100, 0, 3);
    for effect in [first, second, third] {
        schedule(&mut state, Tick(100), Timer::ExpireEffect(effect));
    }
    schedule(&mut state, Tick(100), Timer::ExpireEffect(second));
    assert_eq!(state.timers.len(), 3, "one logical expiry per effect");
    assert_eq!(
        (0..3)
            .map(|_| state.timers.pop_due(Tick(100)).unwrap())
            .collect::<Vec<_>>(),
        [
            Timer::ExpireEffect(first),
            Timer::ExpireEffect(second),
            Timer::ExpireEffect(third),
        ]
    );
}

#[test]
fn the_clock_jumps_straight_to_the_next_ready_actor() {
    let mut state = unscheduled_player();
    let slow = actor(&mut state, 30, -cost::STANDARD, 1);
    // 10 000 energy at 30 per tick: ready after ceil(333.3) ticks.
    assert_eq!(
        steps(&mut state, 2),
        [Step::Clock(Tick(334)), Step::Actor(slow)]
    );
}

#[test]
fn same_tick_timers_fire_in_insertion_order_before_actors() {
    let mut state = unscheduled_player();
    let ready_at_100 = actor(&mut state, 100, -cost::STANDARD, 0);
    let timers = [
        Timer::BleedTick(Entity::DANGLING),
        Timer::ExpireEffect(Entity::DANGLING),
        Timer::BleedTick(Entity::DANGLING),
    ];
    for timer in timers {
        schedule(&mut state, Tick(100), timer);
    }
    assert_eq!(
        steps(&mut state, 5),
        [
            Step::Clock(Tick(100)),
            Step::Timer(timers[0]),
            Step::Timer(timers[1]),
            Step::Timer(timers[2]),
            Step::Actor(ready_at_100),
        ]
    );
}

#[test]
fn the_scheduler_stops_when_the_player_is_ready() {
    let mut state = bare_state();
    assert_eq!(step(&mut state), Step::PlayerReady);

    take_turn(&mut state, PlayerAction::Wait);
    assert_eq!(state.now, Tick(100));
    assert_eq!(state.now.turn(), 1);
    assert_eq!(state.world.get::<&Energy>(state.player).unwrap().0, 0);
}

#[test]
fn a_bump_attack_costs_one_standard_action() {
    let mut state = bare_state();
    let dummy = blank().at(2, 1).health(100).make(&mut state);
    state.run(Command::from(Move {
        actor: state.player,
        dir: Dir::E,
    }));
    assert!(state.world.contains(dummy));
    assert_eq!(
        state.world.get::<&Energy>(state.player).unwrap().0,
        -cost::STANDARD
    );
}

#[test]
fn nothing_scheduled_is_idle() {
    let mut state = unscheduled_player();
    assert_eq!(step(&mut state), Step::Idle);
}

#[test]
fn a_dead_player_is_kept_but_never_scheduled() {
    let mut state = bare_state();
    let player = state.player;

    state.run(Die { entity: player }.into());

    assert!(state.game_over);
    assert!(state.world.satisfies::<&Dead>(player));
    assert_eq!(state.world.get::<&Energy>(player).unwrap().0, 0);
    assert_eq!(next_ready(&state), None);
    assert_eq!(ticks_until_next(&state), None);
    assert_eq!(step(&mut state), Step::GameOver);

    let view = crate::state::render_view(&state, 40, 20);
    assert_eq!(view.get(1, 1).map(|cell| cell.glyph), Some('@'));
}

type ActorState = (Entity, Option<Energy>, Option<Position>, Option<Health>);

/// Every entity's scheduler-visible state, for before/after comparisons.
fn snapshot(state: &GameState) -> Vec<ActorState> {
    state
        .world
        .query::<(Entity, Option<&Energy>, Option<&Position>, Option<&Health>)>()
        .iter()
        .map(|(e, energy, pos, health)| (e, energy.copied(), pos.copied(), health.copied()))
        .collect()
}

#[test]
fn walking_into_a_wall_is_refused_without_spending_time() {
    let mut state = bare_state();
    advance(&mut state);
    let (now, before) = (state.now, snapshot(&state));
    // (1,1) -> north is (1,0), a wall in the test room.
    take_turn(&mut state, PlayerAction::Move(Dir::N));

    assert_eq!(state.now, now);
    assert_eq!(snapshot(&state), before);
    assert!(state.commands.is_empty());
    assert_eq!(last_log(&state), "You bump into a wall.");
}

fn logged_an_error(state: &GameState) -> bool {
    state.log.recent(usize::MAX).any(|m| m.starts_with("Error"))
}

/// `per_hit` extra no-op commands for every hit landed, to make each
/// attack step as long as the test needs.
fn pad_hits(state: &mut GameState, per_hit: usize) {
    state
        .events
        .on::<Done<Damage>, Health>(i32::MAX, crate::event::Side::On, move |ctx, _, ev| {
            // A hit that dealt something, as `Damaged` was.
            let hit = matches!(ev.exit, Exit::Did(dealt) if dealt > 0);
            for _ in 0..if hit { per_hit } else { 0 } {
                ctx.out.push(Command::from(Wait {
                    actor: Entity::DANGLING,
                }));
            }
            ControlFlow::Continue(ev)
        });
}

#[test]
fn a_crowd_acting_between_player_turns_does_not_share_one_budget() {
    const HOSTILES: u64 = 300;
    let mut state = bare_state();
    let player = state.player;
    state
        .world
        .insert_one(
            player,
            Health {
                current: 1000,
                max: 1000,
            },
        )
        .unwrap();
    sure_hits(&mut state, player);
    // Move, Attack, Damage and one pad per hostile's action.
    pad_hits(&mut state, 1);
    assert!(4 * HOSTILES as usize > MAX_COMMANDS_PER_STEP);
    for _ in 0..HOSTILES {
        blank()
            .at(2, 1)
            .hostile()
            .melee(1, 1)
            .speed(100)
            .make(&mut state);
    }

    take_turn(&mut state, PlayerAction::Wait);

    assert!(!logged_an_error(&state));
    assert_eq!(state.world.get::<&Health>(player).unwrap().current, 700);
    assert_eq!(step(&mut state), Step::PlayerReady);
}

#[test]
fn a_self_feeding_loop_within_one_step_still_hits_the_cap() {
    let mut state = unscheduled_player();
    let player = state.player;
    sure_hits(&mut state, player);
    // Every hit queues another hit: an endless chain inside one action.
    state
        .events
        .on::<Done<Damage>, Health>(i32::MAX, crate::event::Side::On, |ctx, _, ev| {
            ctx.out.push(
                Damage {
                    target: ev.verb.target,
                    amount: 1,
                    cause: UNSOURCED,
                }
                .into(),
            );
            ControlFlow::Continue(ev)
        });
    state
        .world
        .insert_one(
            player,
            Health {
                current: i32::MAX,
                max: i32::MAX,
            },
        )
        .unwrap();
    let hostile = blank()
        .at(2, 1)
        .hostile()
        .melee(1, 1)
        .speed(100)
        .make(&mut state);

    assert_eq!(step(&mut state), Step::Actor(hostile));
    assert!(logged_an_error(&state));
    assert!(state.commands.is_empty());
}

fn play(seed: u64, script: &[InputEvent]) -> GameState {
    let mut state = GameState::new(seed, test_blueprints()).unwrap();
    advance(&mut state);
    for &input in script {
        let action = match input {
            InputEvent::Move(dir) => PlayerAction::Move(dir),
            InputEvent::Wait => PlayerAction::Wait,
            InputEvent::PickUp => PlayerAction::PickUp,
            InputEvent::Descend => PlayerAction::Descend,
            InputEvent::Close => PlayerAction::Close,
            InputEvent::Sprint => PlayerAction::Sprint,
            InputEvent::Light => PlayerAction::Light,
            InputEvent::Ascend => PlayerAction::Ascend,
            InputEvent::Inventory
            | InputEvent::Equipment
            | InputEvent::Skills
            | InputEvent::Styles
            | InputEvent::Rest
            | InputEvent::Why
            | InputEvent::LogBack
            | InputEvent::LogForward
            | InputEvent::Help
            | InputEvent::Look
            | InputEvent::Throw
            | InputEvent::Fire
            | InputEvent::Cast
            | InputEvent::Techniques
            | InputEvent::Craft => continue,
            InputEvent::CycleExploreItems => {
                crate::explore::cycle_explore_items(&mut state);
                continue;
            }
            InputEvent::Explore => {
                while crate::explore::explore_step(&mut state) {}
                continue;
            }
            InputEvent::Quit => break,
        };
        take_turn(&mut state, action);
    }
    state
}

#[test]
fn replaying_the_same_seed_and_inputs_gives_the_same_game() {
    let mut script = Vec::new();
    for _ in 0..6 {
        script.extend([
            InputEvent::Move(Dir::E),
            InputEvent::Move(Dir::SE),
            InputEvent::Wait,
            InputEvent::Move(Dir::S),
        ]);
    }
    script.push(InputEvent::Explore);
    let a = play(7, &script);
    let b = play(7, &script);
    assert_eq!(a.log, b.log);
    assert_eq!(a.now, b.now);
    assert!(a.now > Tick(0));
}
