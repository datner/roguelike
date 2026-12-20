//! Rest (docs/plans/rest.md): health comes back a share at a time, from a budget per floor, so
//! careful play can heal between fights but a floor is still a budget. A `Regeneration` holder's
//! tick is a timer like bleeding's: it re-checks everything when it fires (ADR 0006). Camp heals in
//! full. Recovery (docs/plans/sturdiness.md), trained by healing wounds taken in a fight, quickens
//! the ticks and deepens the budget.

use hecs::Entity;

use crate::base::resolve::{Mutate, Resolve};
use crate::dive::Place;
use crate::entity::{Dead, Health, Regeneration, RestBudget, Wounds};
use crate::explore::visible_hostile;
use crate::grammar::Subject;
use crate::input::PlayerAction;
use crate::state::GameState;
use crate::time::{Tick, Timer, take_turn};

/// A new holder's full budget (`GameState::spawn`), built before it exists from what `builder`
/// holds; its first tick is `schedule`d once it does.
pub(crate) fn start(
    builder: &hecs::EntityBuilder,
    book: &crate::skill::SkillBook,
) -> Option<RestBudget> {
    let regeneration = builder.get::<&Regeneration>()?;
    let xp = book
        .core()
        .zip(builder.get::<&crate::entity::Skills>())
        .map_or(0, |(core, skills)| skills.xp(core.recovery));
    let max = builder.get::<&Health>()?.max;
    Some(budget_of(
        regeneration.per_floor,
        crate::skill::level(xp),
        max,
    ))
}

/// XP to Recovery for each point of a fight's wound healed back.
const RECOVERY_XP: u32 = 2;
/// What each level of Recovery does: ticks 10% sooner (of the base, by
/// division) and a budget deeper by this many percentage points.
const RECOVERY_BUDGET_PER_LEVEL: u32 = 10;

fn recovery(state: &GameState, entity: Entity) -> u32 {
    state.blueprints.skills().core().map_or(0, |core| {
        crate::skill::level(crate::skill::xp(state.reads(), entity, core.recovery))
    })
}

pub(crate) fn schedule(state: &mut GameState, entity: Entity) {
    let Some(at) = next_tick(state, entity) else {
        return;
    };
    crate::time::schedule(state, at, Timer::Regenerate(entity));
}

/// When the holder's next tick is due, shared by spawn's scheduler and the applier.
fn next_tick(state: &GameState, entity: Entity) -> Option<Tick> {
    let interval = state.part::<Regeneration>(entity)?.interval;
    let quickened = interval * 10 / (10 + u64::from(recovery(state, entity)));
    // A zero interval would fire forever within one tick.
    Some(state.now.after(quickened.max(1)))
}

// `Regenerate`'s rules: the scheduler's tick, which costs no one.
crate::action::rules_with_act!(RegenerateRules for crate::verbs::Regenerate, |verb, r, _action| {
    regenerate(r, verb.0);
});

/// `Command::Regenerate` applier: a share of max health if the holder is
/// hurt, as much as its budget has left, then the next tick. Healing back a
/// wound taken in a fight trains Recovery. A holder that is gone or dead gets
/// no next tick.
pub(crate) fn regenerate(r: &mut Resolve<'_>, entity: Entity) {
    let Some(share) = r.state().part::<Regeneration>(entity).map(|r| r.share) else {
        return;
    };
    if r.reads()
        .entity(entity)
        .is_some_and(|view| view.has::<Dead>())
    {
        return;
    }
    let left = r
        .reads()
        .part::<RestBudget>(entity)
        .map_or(0, |budget| budget.left);
    let healed = r.reads().part::<Health>(entity).map_or(0, |health| {
        let step = (u32::try_from(health.max).unwrap_or(0) * share / 100).max(1);
        let missing = u32::try_from(health.max - health.current).unwrap_or(0);
        step.min(missing).min(left)
    });
    let healed = u32::try_from(crate::health::heal(
        r,
        entity,
        i32::try_from(healed).unwrap_or(0),
    ))
    .unwrap_or(0);
    if healed > 0 {
        r.give(
            entity,
            RestBudget {
                left: left - healed,
            },
        );
        repay(r, entity, healed);
        if entity == r.state().player {
            let fresh = crate::hint::fresh(r.state(), crate::hint::Trigger::RestSpent);
            let beside = r.beside();
            crate::hint::keep(beside.log, beside.kept, fresh);
        }
    }
    if let Some(at) = next_tick(r.state(), entity) {
        r.schedule(at, Timer::Regenerate(entity));
    }
}

/// `healed` points paid back against the wounds owed: each trains Recovery.
/// Healing with nothing owed teaches nothing, so resting can't be farmed.
fn repay(r: &mut Resolve<'_>, entity: Entity, healed: u32) {
    let Some(owed) = r.reads().part::<Wounds>(entity).map(|w| w.owed) else {
        return;
    };
    let repaid = healed.min(owed);
    if repaid == 0 {
        return;
    }
    r.give(
        entity,
        Wounds {
            owed: owed - repaid,
        },
    );
    if let Some(core) = r.state().blueprints.skills().core() {
        crate::skill::gain_on(
            r,
            entity,
            &[(core.recovery, repaid * RECOVERY_XP)],
            r.state().player,
        );
    }
}

/// The budget a holder gets on a floor: `per_floor` percent of max health,
/// deepened by Recovery.
fn full_budget(state: &GameState, entity: Entity) -> Option<RestBudget> {
    let per_floor = state.part::<Regeneration>(entity)?.per_floor;
    let max = state.part::<Health>(entity)?.max;
    Some(budget_of(per_floor, recovery(state, entity), max))
}

/// `per_floor` percent of `max`, deepened by `recovery` levels.
fn budget_of(per_floor: u32, recovery: u32, max: i32) -> RestBudget {
    let per_floor = per_floor + RECOVERY_BUDGET_PER_LEVEL * recovery;
    let max = u32::try_from(max).unwrap_or(0);
    RestBudget {
        left: max * per_floor / 100,
    }
}

fn refill(state: &mut GameState, entity: Entity) {
    if let Some(budget) = full_budget(state, entity) {
        state.give(entity, budget);
    }
}

/// Arriving somewhere (`dive::enter`): a new floor refills every traveller's
/// budget; camp heals them in full as well.
pub(crate) fn arrive(state: &mut GameState, travellers: &[Entity]) {
    let at_camp = matches!(state.place, Place::Camp);
    for &traveller in travellers {
        if !state
            .entity(traveller)
            .is_some_and(|view| view.has::<Regeneration>())
        {
            continue;
        }
        refill(state, traveller);
        // Wounds are owed per floor: what a new place doesn't heal is forgotten.
        state.forget::<Wounds>(traveller);
        if at_camp {
            crate::health::fill(state, traveller);
        }
    }
}

/// Why resting now would do nothing, or `None` if it would heal.
pub fn rest_refusal(state: &GameState) -> Option<String> {
    let player = state.player;
    if let Some(hostile) = visible_hostile(state) {
        return Some(Subject::of(state.reads(), hostile).sentence("be", "in view"));
    }
    let Some(left) = budget(state) else {
        return Some("You can't rest.".into());
    };
    let hurt = state
        .part::<Health>(player)
        .is_some_and(|health| health.current < health.max);
    if !hurt {
        return Some("You are rested.".into());
    }
    if left == 0 {
        return Some("You can rest no more on this floor.".into());
    }
    None
}

/// Takes one turn of rest as the player's and returns whether to keep going,
/// like `explore_step`. Stops without spending time when resting would do
/// nothing (the log says why): rested, the budget spent, an enemy in view.
pub fn rest_step(state: &mut GameState) -> bool {
    if state.game_over {
        return false;
    }
    if let Some(reason) = rest_refusal(state) {
        state.log.push(reason);
        return false;
    }
    state.resting = true;
    take_turn(state, PlayerAction::Wait);
    state.resting = false;
    state.last_rest = Some(state.now.turn());
    !state.game_over
}

/// How many turns after a rest ends a death still says the player had only
/// just woken.
pub(crate) const JUST_WOKEN: u64 = 5;

/// Health still to regain on this floor, for the status line; `None` for a
/// creature that doesn't regenerate.
pub fn budget(state: &GameState) -> Option<u32> {
    let player = state.player;
    if !state
        .entity(player)
        .is_some_and(|view| view.has::<Regeneration>())
    {
        return None;
    }
    Some(
        state
            .part::<RestBudget>(player)
            .map_or(0, |budget| budget.left),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::resolve::Mutate;
    use crate::entity::Energy;
    use crate::state::tests::bare_state;
    use crate::time::{Step, step};
    use crate::verbs::Die;

    const INTERVAL: u64 = 300;

    /// A bare state whose player regenerates, hurt to `current`, and is
    /// unscheduled so only timers move the clock.
    fn hurt(current: i32) -> GameState {
        let mut state = bare_state();
        let player = state.player;
        state.take::<Energy>(player).unwrap();
        state.give(
            player,
            Regeneration {
                interval: INTERVAL,
                per_floor: 125,
                share: 5,
            },
        );
        refill(&mut state, player);
        schedule(&mut state, player);
        state.parts::<&mut Health>(player).unwrap().current = current;
        state
    }

    fn health(state: &GameState) -> i32 {
        state.part::<Health>(state.player).unwrap().current
    }

    /// Steps the clock until `ticks` have passed and whatever was due then
    /// has fired (the clock reaches a timer's tick a step before it fires).
    fn wait(state: &mut GameState, ticks: u64) {
        let until = state.now.after(ticks);
        while state.now <= until {
            if step(state) == Step::Idle {
                break;
            }
        }
    }

    #[test]
    fn a_death_says_whether_it_came_in_a_rest_or_just_after_one() {
        let die = |state: &mut GameState| {
            let player = state.player;
            state.run(Die { entity: player }.into());
            crate::view::death(state).unwrap().clone()
        };
        let mut sleeping = hurt(10);
        sleeping.resting = true;
        let death = die(&mut sleeping);
        assert!(death.resting && !death.just_woken);

        let mut woken = hurt(10);
        woken.last_rest = Some(woken.now.turn());
        let death = die(&mut woken);
        assert!(!death.resting && death.just_woken);

        let mut long_ago = hurt(10);
        long_ago.now = long_ago
            .now
            .after((JUST_WOKEN + 1) * crate::cost::TICKS_PER_TURN);
        long_ago.last_rest = Some(0);
        let death = die(&mut long_ago);
        assert!(!death.resting && !death.just_woken);

        let death = die(&mut hurt(10));
        assert!(!death.resting && !death.just_woken, "never rested");
    }

    #[test]
    fn a_hurt_holder_heals_a_point_per_interval() {
        let mut state = hurt(10);
        assert_eq!(budget(&state), Some(25), "125% of 20");
        wait(&mut state, INTERVAL * 3);
        assert_eq!(health(&state), 13);
        assert_eq!(budget(&state), Some(22));
    }

    #[test]
    fn healing_stops_at_max_and_keeps_the_budget() {
        let mut state = hurt(19);
        wait(&mut state, INTERVAL * 5);
        assert_eq!(health(&state), 20);
        assert_eq!(budget(&state), Some(24));
    }

    #[test]
    fn the_first_healing_fires_its_hint_once() {
        let mut state = hurt(1);
        crate::hint::teach(&mut state, &[crate::hint::Trigger::RestSpent]);
        wait(&mut state, INTERVAL * 10);
        assert_eq!(
            crate::hint::shown(&state, crate::hint::Trigger::RestSpent),
            1
        );
    }

    #[test]
    fn healing_stops_when_the_budget_is_spent() {
        let mut state = hurt(1);
        let player = state.player;
        state.give(player, RestBudget { left: 2 });
        wait(&mut state, INTERVAL * 10);
        assert_eq!(health(&state), 3);
        assert_eq!(budget(&state), Some(0));
    }

    #[test]
    fn arriving_refills_and_camp_heals_in_full() {
        let mut state = hurt(5);
        let player = state.player;
        state.give(player, RestBudget { left: 0 });
        arrive(&mut state, &[player]);
        assert_eq!(budget(&state), Some(25));
        assert_eq!(health(&state), 5, "a floor does not heal");
        state.place = Place::Camp;
        arrive(&mut state, &[player]);
        assert_eq!(health(&state), 20);
    }

    #[test]
    fn a_dead_holder_neither_heals_nor_ticks_again() {
        let mut state = hurt(5);
        let player = state.player;
        state.give(player, Dead);
        state.run(crate::verbs::Regenerate(player).into());
        assert_eq!(health(&state), 5);
        let ticks = state
            .timers
            .queue
            .values()
            .filter(|&&timer| timer == Timer::Regenerate(player))
            .count();
        assert_eq!(ticks, 1, "only the tick scheduled at start");
    }

    #[test]
    fn resting_waits_until_rested_and_then_says_so() {
        let mut state = hurt(18);
        let player = state.player;
        state.give(player, Energy(0));
        while rest_step(&mut state) {}
        assert_eq!(health(&state), 20);
        assert_eq!(crate::testkit::last_log(&state), "You are rested.");
    }

    #[test]
    fn resting_is_refused_with_no_budget_or_an_enemy_in_view() {
        let mut state = hurt(10);
        let player = state.player;
        state.give(player, RestBudget { left: 0 });
        let before = state.now;
        assert!(!rest_step(&mut state));
        assert_eq!(state.now, before);
        assert_eq!(
            rest_refusal(&state).as_deref(),
            Some("You can rest no more on this floor.")
        );
        state.give(player, RestBudget { left: 5 });
        crate::testkit::thing("goblin")
            .with(crate::entity::Hostile)
            .at(2, 1)
            .make(&mut state);
        crate::testkit::see_everything(&mut state);
        assert_eq!(
            rest_refusal(&state).as_deref(),
            Some("The goblin is in view.")
        );
    }

    fn recovery_xp(state: &GameState) -> u32 {
        let core = state.blueprints.skills().core().unwrap();
        crate::skill::xp(state.reads(), state.player, core.recovery)
    }

    #[test]
    fn a_tick_heals_a_share_of_max_health() {
        let mut state = hurt(10);
        let player = state.player;
        state.parts::<&mut Health>(player).unwrap().max = 40;
        refill(&mut state, player);
        state.run(crate::verbs::Regenerate(player).into());
        assert_eq!(health(&state), 12, "5% of 40");
    }

    #[test]
    fn healing_back_a_fights_wound_trains_recovery_and_idle_healing_does_not() {
        let mut state = hurt(15);
        let player = state.player;
        state.give(player, crate::entity::Learner);
        state.run(crate::verbs::Regenerate(player).into());
        assert_eq!(recovery_xp(&state), 0, "nothing owed");
        state.give(player, Wounds { owed: 2 });
        state.run(crate::verbs::Regenerate(player).into());
        state.run(crate::verbs::Regenerate(player).into());
        state.run(crate::verbs::Regenerate(player).into());
        assert_eq!(
            recovery_xp(&state),
            2 * RECOVERY_XP,
            "two points owed, two repaid"
        );
        assert_eq!(state.part::<Wounds>(player).unwrap().owed, 0);
    }

    #[test]
    fn recovery_quickens_the_ticks_and_deepens_the_budget() {
        let mut state = hurt(10);
        let player = state.player;
        let core = state.blueprints.skills().core().unwrap();
        let mut skills = crate::entity::Skills::default();
        skills.set(core.recovery, crate::skill::xp_for(5));
        state.give(player, skills);
        refill(&mut state, player);
        assert_eq!(budget(&state), Some(20 * (125 + 50) / 100));
        state.timers.queue.clear();
        schedule(&mut state, player);
        let due = state.timers.queue.keys().map(|key| key.at).next().unwrap();
        assert_eq!(
            due,
            state.now.after(INTERVAL * 10 / 15),
            "a third sooner at level 5"
        );
    }

    #[test]
    fn the_tick_runs_through_the_command_queue() {
        let mut state = hurt(5);
        let player = state.player;
        state.run(crate::verbs::Regenerate(player).into());
        assert_eq!(health(&state), 6);
    }
}
