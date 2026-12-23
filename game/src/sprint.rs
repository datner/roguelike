//! Sprinting (docs/plans/fights.md): a toggle that makes a step cost half the energy and a point of
//! stamina, and rules out attacking. Fleeing a foe as fast as you never works under the energy
//! model; sprinting makes it a choice that runs out. A creature with `SprintAi` sprints while it
//! chases from afar (the spirit wolf's charge).

use hecs::Entity;

use crate::base::resolve::{Mutate, Resolve};
use crate::command::Command;
use crate::entity::{Position, SprintAi, Sprinting, Stamina};
use crate::grammar::Subject;
use crate::state::GameState;
use crate::technique;

/// Stamina a sprinting step costs.
const STEP: u32 = 1;
/// A `SprintAi` creature sprints while its quarry is farther than this.
const CHARGE_FROM: i32 = 3;

pub(crate) fn is_sprinting(state: &GameState, actor: Entity) -> bool {
    state
        .entity(actor)
        .is_some_and(|view| view.has::<Sprinting>())
}

// `Sprint`'s rules: the toggle is free, the steps pay.
crate::action::rules_with_act!(SprintRules for crate::verbs::Sprint, |verb, r, _action| {
    toggle(r, verb.0);
});

/// Whether the player is sprinting, for the status line.
pub fn sprinting(state: &GameState) -> bool {
    is_sprinting(state, state.player())
}

fn stamina_left(state: &GameState, actor: Entity) -> u32 {
    technique::stamina(state, actor).map_or(0, |(pool, rates)| pool.current(rates, state.now))
}

/// Why `actor` can't start sprinting now, or `None`.
pub(crate) fn refusal(state: &GameState, actor: Entity) -> Option<&'static str> {
    (!is_sprinting(state, actor) && stamina_left(state, actor) < STEP)
        .then_some("You are too winded to sprint.")
}

/// `Command::Sprint` applier: starts or stops sprinting.
pub(crate) fn toggle(r: &mut Resolve<'_>, actor: Entity) {
    let runner = Subject::of(r.reads(), actor);
    if is_sprinting(r.state(), actor) {
        r.forget::<Sprinting>(actor);
        if actor == r.state().player() {
            r.beside().log.push(runner.sentence("slow", "to a walk"));
        }
    } else if refusal(r.state(), actor).is_none() {
        r.give(actor, Sprinting);
        if actor == r.state().player() || crate::ai::in_view(&r.state().sight(), actor) {
            r.beside()
                .log
                .push(runner.sentence("break", "into a sprint"));
        }
    }
}

/// A step `actor` is about to pay for: if it is sprinting and has the
/// stamina, the stamina is spent and the step is a sprinting one (half the
/// energy). Out of stamina, the sprint ends and the step is a walk.
/// Whether `pay_step` would pay for `actor`'s next step: the step's price,
/// read before the step is taken.
pub(crate) fn can_step(state: &GameState, actor: Entity) -> bool {
    is_sprinting(state, actor)
        && technique::stamina(state, actor)
            .is_some_and(|(pool, rates)| pool.current(rates, state.now) >= STEP)
}

pub(crate) fn pay_step(r: &mut Resolve<'_>, actor: Entity) -> bool {
    let state = r.state();
    if !is_sprinting(state, actor) {
        return false;
    }
    let Some((pool, rates)) = technique::stamina(state, actor) else {
        r.forget::<Sprinting>(actor);
        return false;
    };
    if pool.current(rates, state.now) < STEP {
        r.forget::<Sprinting>(actor);
        if actor == r.state().player() {
            r.beside().log.push("You are out of breath.");
        }
        return false;
    }
    let spent = pool.spend(STEP, rates, state.now);
    r.give(actor, Stamina(spent));
    true
}

/// A `SprintAi` creature's toggle before it decides: on while chasing a
/// quarry farther than `CHARGE_FROM`, off once close.
pub(crate) fn decide(state: &GameState, actor: Entity) -> Option<Command> {
    if !state.part::<SprintAi>(actor).is_some() {
        return None;
    }
    let me = state.part::<Position>(actor).map(|p| *p)?;
    let far = state
        .part::<crate::entity::Quarry>(actor)
        .map(|quarry| quarry.at)
        .is_some_and(|(x, y)| (x - me.x).abs().max((y - me.y).abs()) > CHARGE_FROM);
    let sprinting = is_sprinting(state, actor);
    let want = far && (sprinting || refusal(state, actor).is_none());
    (want != sprinting).then_some(Command::from(crate::verbs::Sprint(actor)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::resolve::Mutate;
    use crate::command::Move;
    use crate::entity::{Energy, Pool};
    use crate::input::{Dir, PlayerAction};
    use crate::testkit::Kit;
    use crate::testkit::bare_state;
    use crate::testkit::{last_log, thing};
    use crate::time::take_turn;

    fn with_stamina(value: u32) -> GameState {
        let mut state = bare_state();
        let player = state.player();
        state.give(
            player,
            Stamina(Pool {
                value,
                max: 10,
                as_of: state.now,
                regen_ticks: 0,
                growth: Vec::new(),
            }),
        );
        state
    }

    fn energy(state: &GameState) -> i64 {
        state.part::<Energy>(state.player()).unwrap().0
    }

    #[test]
    fn a_sprinting_step_costs_half_and_a_point_of_stamina() {
        let mut state = with_stamina(5);
        let player = state.player();
        state.run(Command::from(crate::verbs::Sprint(player)));
        assert!(sprinting(&state));
        state.give(player, Energy(0));
        state.run(Command::from(Move {
            actor: player,
            dir: Dir::E,
        }));
        assert_eq!(energy(&state), -crate::cost::MOVE / 2);
        assert_eq!(stamina_left(&state, player), 4);
    }

    #[test]
    fn sprinting_onto_rubble_costs_a_plain_step() {
        let mut state = with_stamina(5);
        let player = state.player();
        state.map.set(2, 1, crate::map::Tile::Rubble);
        state.run(Command::from(crate::verbs::Sprint(player)));
        state.give(player, Energy(0));
        state.run(Command::from(Move {
            actor: player,
            dir: Dir::E,
        }));
        assert_eq!(energy(&state), -crate::cost::MOVE);
    }

    #[test]
    fn out_of_stamina_the_sprint_ends_and_the_step_is_a_walk() {
        let mut state = with_stamina(1);
        let player = state.player();
        state.run(Command::from(crate::verbs::Sprint(player)));
        state.run(Command::from(Move {
            actor: player,
            dir: Dir::E,
        }));
        state.give(player, Energy(0));
        state.run(Command::from(Move {
            actor: player,
            dir: Dir::E,
        }));
        assert!(!sprinting(&state));
        assert_eq!(energy(&state), -crate::cost::MOVE);
        assert_eq!(last_log(&state), "You are out of breath.");
    }

    #[test]
    fn winded_you_cannot_start_and_sprinting_you_cannot_attack() {
        let mut state = with_stamina(0);
        let before = state.now;
        take_turn(&mut state, PlayerAction::Sprint);
        assert_eq!(state.now, before);
        assert_eq!(last_log(&state), "You are too winded to sprint.");

        let mut state = with_stamina(5);
        thing("goblin")
            .health(5)
            .hostile()
            .at(2, 1)
            .make(&mut state);
        let player = state.player();
        state.run(Command::from(crate::verbs::Sprint(player)));
        let before = state.now;
        take_turn(&mut state, PlayerAction::Move(Dir::E));
        assert_eq!(state.now, before);
        assert_eq!(last_log(&state), "You can't attack while sprinting.");
    }

    #[test]
    fn a_charging_creature_sprints_from_afar_and_stops_close() {
        let mut state = bare_state();
        let wolf = thing("wolf").health(5).hostile().at(10, 1).make(&mut state);
        state.give(wolf, SprintAi);
        state.give(wolf, crate::entity::Quarry { at: (1, 1) });
        state.give(
            wolf,
            Stamina(Pool {
                value: 5,
                max: 5,
                as_of: state.now,
                regen_ticks: 0,
                growth: Vec::new(),
            }),
        );
        assert_eq!(
            decide(&state, wolf),
            Some(Command::from(crate::verbs::Sprint(wolf)))
        );
        state.run(Command::from(crate::verbs::Sprint(wolf)));
        assert_eq!(decide(&state, wolf), None, "still far");
        *state.parts::<&mut Position>(wolf).unwrap() = Position { x: 3, y: 1 };
        assert_eq!(
            decide(&state, wolf),
            Some(Command::from(crate::verbs::Sprint(wolf))),
            "close: stop"
        );
    }
}
