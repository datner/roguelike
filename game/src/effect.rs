//! Kept path: timed effects live in `game-base` now (docs/plans/base-lift.md); the tests stay
//! here, since they need `testkit`.

pub use game_base::effect::*;

#[cfg(test)]
mod tests {
    use hecs::Entity;

    use super::*;
    use crate::command::Attack;
    use crate::command::Command;
    use crate::entity::{Duration, EffectTarget, Timed};
    use crate::entity::{Energy, Health, Melee, OnHit, OnHitEntry};
    use crate::holding;
    use crate::state::GameState;
    use crate::testkit::Kit;
    use crate::testkit::bare_state;
    use crate::testkit::{last_log, sure_hits, thing};
    use crate::time::Tick;
    use crate::time::{Step, step};
    use crate::verbs::ApplyEffect;
    use crate::verbs::Die;

    /// Bare state with an unscheduled player, so only timers move the clock.
    fn quiet_state() -> GameState {
        let mut state = bare_state();
        state.take::<Energy>(state.player()).unwrap();
        state
    }

    fn apply_bleeding(state: &mut GameState) -> Entity {
        let target = state.player();
        apply_bleeding_to(state, target)
    }

    fn apply_bleeding_to(state: &mut GameState, target: Entity) -> Entity {
        let blueprint = state.blueprints.id("Bleeding").unwrap();
        state.run(
            ApplyEffect {
                target,
                blueprint,
                giver: None,
            }
            .into(),
        );
        *holding::attached(state.reads(), target).last().unwrap()
    }

    /// Fires every timer due up to and including `tick`, then sets the
    /// clock there.
    fn run_until(state: &mut GameState, tick: u64) {
        while state.timers.next_due().is_some_and(|due| due <= Tick(tick)) {
            assert_ne!(step(state), Step::GameOver, "the scheduler has stopped");
        }
        state.now = state.now.max(Tick(tick));
    }

    fn modify(state: &mut GameState, effect: Entity, change: DurationChange) {
        state.run(Command::from(crate::verbs::ModifyDuration {
            effect,
            change,
        }));
    }

    fn timed(state: &GameState, effect: Entity) -> Timed {
        *state.part::<Timed>(effect).unwrap()
    }

    fn health(state: &GameState) -> i32 {
        state.part::<Health>(state.player()).unwrap().current
    }

    #[test]
    fn applying_an_effect_starts_it_now_and_attaches_it() {
        let mut state = quiet_state();
        state.now = Tick(40);
        let effect = apply_bleeding(&mut state);
        assert_eq!(
            timed(&state, effect),
            Timed {
                start: Tick(40),
                duration: 500
            }
        );
        assert_eq!(
            state.part::<EffectTarget>(effect).unwrap().0,
            state.player()
        );
        assert!(!state.entity(effect).unwrap().has::<Duration>());
    }

    #[test]
    fn applying_an_effect_to_a_despawned_target_does_nothing() {
        let mut state = quiet_state();
        let target = thing("dummy").make(&mut state);
        state.drop_entity(target);
        let (entities, log) = (state.reads().len(), state.log.clone());
        let blueprint = state.blueprints.id("Bleeding").unwrap();
        state.run(
            ApplyEffect {
                target,
                blueprint,
                giver: None,
            }
            .into(),
        );
        assert_eq!(state.reads().len(), entities);
        assert_eq!(state.log, log);
        assert!(state.timers.is_empty());
    }

    #[test]
    fn applying_an_effect_is_announced() {
        let mut state = quiet_state();
        apply_bleeding(&mut state);
        assert_eq!(last_log(&state), "You start bleeding.");
    }

    #[test]
    fn an_effect_expires_at_its_end_with_a_message() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        run_until(&mut state, 499);
        assert!(state.entity(effect).is_some());
        run_until(&mut state, 500);
        assert!(state.entity(effect).is_none());
        assert!(holding::attached(state.reads(), state.player()).is_empty());
        assert!(state.log.recent(3).any(|m| m == "You stop bleeding."));
    }

    #[test]
    fn activity_is_read_from_timestamps_before_the_expiry_timer_runs() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        state.now = Tick(500);
        assert!(state.entity(effect).is_some(), "no timer has run");
        assert!(!timed(&state, effect).is_active(state.now));
        state.now = Tick(499);
        assert!(timed(&state, effect).is_active(state.now));
    }

    #[test]
    fn an_extended_effect_outlives_its_old_end() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        run_until(&mut state, 200);
        modify(&mut state, effect, DurationChange::AddTicks(300));
        run_until(&mut state, 799);
        assert!(state.entity(effect).is_some(), "old end (500) passed");
        run_until(&mut state, 800);
        assert!(state.entity(effect).is_none());
    }

    #[test]
    fn a_shortened_effect_expires_early_and_the_old_timer_is_a_no_op() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        run_until(&mut state, 100);
        modify(&mut state, effect, DurationChange::AddTicks(-200));
        run_until(&mut state, 299);
        assert!(state.entity(effect).is_some());
        run_until(&mut state, 300);
        assert!(state.entity(effect).is_none());

        let log = state.log.clone();
        assert_eq!(state.timers.next_due(), Some(Tick(500)));
        run_until(&mut state, 500);
        assert_eq!(state.log, log);
        assert!(state.timers.is_empty());
    }

    #[test]
    fn shortening_past_elapsed_time_expires_in_the_same_step() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        run_until(&mut state, 300);
        modify(&mut state, effect, DurationChange::ScaleTotal(5_000));
        assert!(state.entity(effect).is_none());
        assert_eq!(last_log(&state), "You stop bleeding.");
    }

    #[test]
    fn shortening_to_zero_expires_before_later_queued_commands() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        state.commands_mut().push_back(
            crate::verbs::ModifyDuration {
                effect,
                change: DurationChange::ScaleTotal(0),
            }
            .into(),
        );
        let player = state.player();
        state
            .commands_mut()
            .push_back(Die { entity: player }.into());
        crate::command::apply_commands(&mut state);

        assert!(state.entity(effect).is_none());
        assert!(
            state
                .entity(state.player())
                .unwrap()
                .has::<crate::entity::Dead>()
        );
        let log: Vec<_> = state.log.recent(6).collect();
        let stopped = log
            .iter()
            .position(|line| line.as_str() == "You stop bleeding.");
        let died = log.iter().position(|line| line.contains("die"));
        assert!(
            stopped.is_some_and(|stop| died.is_some_and(|death| stop > death)),
            "{log:?}"
        );
    }

    #[test]
    fn spending_an_opening_expires_it_before_later_commands() {
        let mut state = crate::testkit::bare_state_with(crate::testkit::blueprints());
        let target = thing("goblin").health(100).at(2, 1).make(&mut state);
        let blueprint = state.blueprints.id("OffBalance").unwrap();
        state.run(
            ApplyEffect {
                target,
                blueprint,
                giver: None,
            }
            .into(),
        );
        spend(&mut state, target);
        state
            .commands_mut()
            .push_back(Die { entity: target }.into());
        crate::command::apply_commands(&mut state);

        let log: Vec<_> = state.log.recent(6).collect();
        let stopped = log.iter().position(|line| line.contains("stops reeling"));
        let died = log.iter().position(|line| line.contains("dies"));
        assert!(
            stopped.is_some_and(|stop| died.is_some_and(|death| stop > death)),
            "{log:?}"
        );
    }

    #[test]
    fn a_stale_timer_does_not_expire_a_newer_effect_of_the_same_kind() {
        let mut state = quiet_state();
        let old = apply_bleeding(&mut state);
        run_until(&mut state, 100);
        modify(&mut state, old, DurationChange::ScaleTotal(0));
        assert!(state.entity(old).is_none());

        let new = apply_bleeding(&mut state);
        run_until(&mut state, 500);
        assert!(
            state.entity(new).is_some(),
            "old effect's timer fired at 500"
        );
        run_until(&mut state, 600);
        assert!(state.entity(new).is_none());
    }

    #[test]
    fn scale_total_and_scale_remaining_round_down() {
        // Started at 0, 999 long, applied at 400: 400 elapsed, 599 left.
        let timed = Timed {
            start: Tick(0),
            duration: 999,
        };
        let now = Tick(400);
        // 999 × 1/3 = 332.9…
        assert_eq!(DurationChange::ScaleTotal(3_333).apply(timed, now), 332);
        // 400 + 599 × 1/3 = 400 + 199.6…
        assert_eq!(DurationChange::ScaleRemaining(3_333).apply(timed, now), 599);
        assert_eq!(DurationChange::ScaleTotal(20_000).apply(timed, now), 1998);
        assert_eq!(
            DurationChange::ScaleRemaining(20_000).apply(timed, now),
            1598
        );
        assert_eq!(DurationChange::AddTicks(-5_000).apply(timed, now), 0);
    }

    #[test]
    fn scale_total_and_scale_remaining_mid_effect() {
        let mut state = quiet_state();
        let total = apply_bleeding(&mut state);
        let remaining = apply_bleeding(&mut state);
        run_until(&mut state, 200);
        modify(&mut state, total, DurationChange::ScaleTotal(15_000));
        modify(
            &mut state,
            remaining,
            DurationChange::ScaleRemaining(15_000),
        );
        assert_eq!(timed(&state, total).end(), Tick(750));
        assert_eq!(timed(&state, remaining).end(), Tick(650));

        run_until(&mut state, 650);
        assert!(state.entity(remaining).is_none());
        assert!(state.entity(total).is_some());
        run_until(&mut state, 750);
        assert!(state.entity(total).is_none());
    }

    #[test]
    fn bleeding_hurts_every_interval_and_stops_exactly_at_the_end() {
        let mut state = quiet_state();
        apply_bleeding(&mut state);
        let mut damage_ticks = Vec::new();
        let mut last = health(&state);
        for tick in 1..=1000 {
            run_until(&mut state, tick);
            if health(&state) < last {
                damage_ticks.push(tick);
                last = health(&state);
            }
        }
        assert_eq!(damage_ticks, [100, 200, 300, 400]);
        assert_eq!(health(&state), 16);
        assert!(state.timers.is_empty());
    }

    #[test]
    fn extended_bleeding_keeps_hurting() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        run_until(&mut state, 450);
        modify(&mut state, effect, DurationChange::AddTicks(200));
        run_until(&mut state, 2000);
        // Ticks at 100..=600; the end is 700.
        assert_eq!(health(&state), 14);
    }

    #[test]
    fn bleeding_dies_with_its_target() {
        let mut state = quiet_state();
        let dummy = thing("dummy").health(10).make(&mut state);
        let effect = apply_bleeding_to(&mut state, dummy);
        state.run(Die { entity: dummy }.into());
        assert!(state.entity(effect).is_none());
        let log = state.log.clone();
        run_until(&mut state, 1000);
        assert_eq!(state.log, log, "orphaned timers are no-ops");
        assert!(state.timers.is_empty());
    }

    /// A 100-HP dummy, and a player whose every damaging hit (exactly 1)
    /// makes the victim bleed.
    fn bleeding_striker() -> (GameState, Entity) {
        let mut state = quiet_state();
        let player = state.player();
        sure_hits(&mut state, player);
        let dummy = thing("dummy").health(100).make(&mut state);
        let certain_bleed = OnHit(vec![OnHitEntry {
            effect: state.blueprints.id("Bleeding").unwrap(),
            chance_bp: 10_000,
            on_graze: false,
        }]);
        let player = state.player();
        state.give_all(player, (Melee { min: 1, max: 1 }, certain_bleed));
        (state, dummy)
    }

    fn player_hits(state: &mut GameState, target: Entity) {
        let attacker = state.player();
        state.run(Attack { attacker, target }.into());
    }

    fn attachments(state: &GameState, entity: Entity) -> Vec<Entity> {
        holding::attached(state.reads(), entity)
    }

    #[test]
    fn each_successful_hit_applies_an_independent_instance() {
        let (mut state, dummy) = bleeding_striker();
        player_hits(&mut state, dummy);
        run_until(&mut state, 200);
        player_hits(&mut state, dummy);

        let [first, second] = attachments(&state, dummy)[..] else {
            panic!("expected two bleeds");
        };
        assert_eq!(timed(&state, first).start, Tick(0));
        assert_eq!(timed(&state, second).start, Tick(200));

        run_until(&mut state, 500);
        assert_eq!(attachments(&state, dummy), [second]);
        run_until(&mut state, 700);
        assert!(attachments(&state, dummy).is_empty());
        // Two hits, then four ticks from each bleed.
        assert_eq!(state.part::<Health>(dummy).unwrap().current, 90);
    }

    #[test]
    fn bleed_damage_does_not_trigger_on_hit_effects() {
        let (mut state, dummy) = bleeding_striker();
        // On the victim too, so neither side of a bleed tick may fire it.
        let on_hit = OnHit::clone(&state.part::<OnHit>(state.player()).unwrap());
        state.give(dummy, on_hit);
        player_hits(&mut state, dummy);
        for tick in 1..=1000 {
            run_until(&mut state, tick);
            assert!(attachments(&state, dummy).len() <= 1, "tick {tick}");
        }
        assert_eq!(state.part::<Health>(dummy).unwrap().current, 95);
    }

    /// The trigger of docs/plans/log-reading.md: a bleed's start is a status
    /// line; its tick and its end are the effect's own, so they read as
    /// lasting.
    #[test]
    fn a_bleeds_lines_are_lasting_and_name_the_effect() {
        use crate::state::LineClass;
        let mut state = quiet_state();
        apply_bleeding(&mut state);
        let start = crate::testkit::marked(&state).pop().expect("a start line");
        assert_eq!(start.2.class, LineClass::Status);

        run_until(&mut state, 100);
        let tick = crate::testkit::marked(&state).pop().expect("a tick line");
        assert_eq!(tick.2.class, LineClass::Hurt, "{tick:?}");
        assert_eq!(tick.2.source, Some(crate::state::Source::Lasting));

        run_until(&mut state, 1000);
        let end = crate::testkit::marked(&state).pop().expect("a stop line");
        assert_eq!(end.2.class, LineClass::Status, "{end:?}");
        assert_eq!(end.2.source, Some(crate::state::Source::Lasting));
    }

    #[test]
    fn a_loaded_log_reads_plain_with_no_thread() {
        use crate::state::LineClass;
        let mut state = quiet_state();
        apply_bleeding(&mut state);
        let saved = ron::to_string(&state.log).expect("it saves");
        let loaded: crate::state::MessageLog = ron::from_str(&saved).expect("it loads");
        let lines = loaded.recent_with_mark(usize::MAX / 2).collect::<Vec<_>>();
        assert!(!lines.is_empty());
        assert!(
            lines
                .iter()
                .all(|(_, _, _, mark)| *mark == crate::state::Mark::default()
                    && mark.class == LineClass::Plain)
        );
    }
}

/// What makes an opening besides a technique: a blow turned aside, rubble
/// underfoot, a shove that hits something solid.
#[cfg(test)]
mod openings {
    use hecs::Entity;

    use super::*;
    use crate::blueprint::ResolvedBlueprint;
    use crate::combat::CERTAIN;
    use crate::command::Attack;
    use crate::command::Command;
    use crate::entity::{Deflect, Melee, OffBalance, Rider};
    use crate::entity::{EffectTarget, Timed};
    use crate::input::Dir;
    use crate::map::Tile;
    use crate::state::GameState;
    use crate::testkit::Kit;
    use crate::testkit::bare_state_with;
    use crate::testkit::thing;
    use crate::time::Tick;
    use crate::verbs::ApplyEffect;
    use crate::verbs::Ride;

    /// The real content, the player at (1, 1).
    fn state() -> GameState {
        let data = crate::testkit::blueprints();
        bare_state_with(data)
    }

    /// How long `who`'s off balance lasts, or `None` if it isn't off balance.
    fn reeling_for(state: &GameState, who: Entity) -> Option<u64> {
        state
            .select::<(&EffectTarget, &Timed, &OffBalance)>()
            .iter()
            .find(|(target, _, _)| target.0 == who)
            .map(|(_, timed, _)| timed.duration)
    }

    fn shipped_duration(state: &GameState) -> u64 {
        let id = state.blueprints.id("OffBalance").unwrap();
        state
            .blueprints
            .by_id(id)
            .and_then(ResolvedBlueprint::duration)
            .unwrap()
    }

    fn shove(state: &mut GameState, target: Entity, tiles: i32) {
        let actor = state.player();
        state.run(
            Ride {
                actor,
                target,
                rider: Rider::Shove { tiles },
            }
            .into(),
        );
    }

    fn goblin(state: &mut GameState, x: i32, y: i32) -> Entity {
        thing("goblin").health(100).hostile().at(x, y).make(state)
    }

    #[test]
    fn a_deflected_blow_leaves_its_attacker_reeling_for_what_the_data_says() {
        let mut state = state();
        let player = state.player();
        state.give(player, Melee { min: 1, max: 1 });
        let dummy = goblin(&mut state, 2, 1);
        thing("buckler")
            .with(Deflect(CERTAIN))
            .equipped_on(dummy, 2)
            .make(&mut state);
        for _ in 0..500 {
            // A hit may shove it out of reach (a strike beyond reach is
            // refused): stand it beside the player again.
            state.stand(dummy, (2, 1));
            state.run(
                Attack {
                    attacker: player,
                    target: dummy,
                }
                .into(),
            );
            if state.log.recent(usize::MAX).any(|l| l.contains("turns")) {
                break;
            }
        }
        assert_eq!(reeling_for(&state, player), Some(shipped_duration(&state)));
        assert_eq!(reeling_for(&state, dummy), None);
    }

    #[test]
    fn blows_that_are_not_deflected_leave_no_one_reeling() {
        let mut state = state();
        let player = state.player();
        state.give(player, Melee { min: 1, max: 1 });
        let dummy = goblin(&mut state, 2, 1);
        for _ in 0..60 {
            state.run(
                Attack {
                    attacker: player,
                    target: dummy,
                }
                .into(),
            );
        }
        assert_eq!(reeling_for(&state, player), None, "hits, grazes, misses");
    }

    #[test]
    fn a_step_onto_rubble_leaves_the_stepper_reeling_but_floor_does_not() {
        let mut state = state();
        let player = state.player();
        state.board.terrain.set(3, 1, Tile::Rubble);
        state.run(Command::from(crate::command::Move {
            actor: player,
            dir: Dir::E,
        }));
        assert_eq!(reeling_for(&state, player), None, "floor");
        state.run(Command::from(crate::command::Move {
            actor: player,
            dir: Dir::E,
        }));
        assert_eq!(reeling_for(&state, player), Some(shipped_duration(&state)));
    }

    #[test]
    fn a_shove_that_hits_a_wall_a_creature_or_a_door_leaves_the_target_reeling() {
        for blocker in ["wall", "creature", "door", "boulder"] {
            let mut state = state();
            let target = goblin(&mut state, 2, 1);
            match blocker {
                "wall" => state.board.terrain.set(4, 1, Tile::Wall),
                "door" => state.board.terrain.set(4, 1, Tile::Door),
                "boulder" => state.board.terrain.set(4, 1, Tile::Boulder),
                _ => {
                    goblin(&mut state, 4, 1);
                }
            }
            shove(&mut state, target, 3);
            assert_eq!(
                reeling_for(&state, target),
                Some(shipped_duration(&state)),
                "{blocker}"
            );
        }
    }

    #[test]
    fn a_shove_that_runs_its_length_leaves_no_opening() {
        let mut state = state();
        let target = goblin(&mut state, 2, 1);
        shove(&mut state, target, 2);
        assert_eq!(reeling_for(&state, target), None);
    }

    fn reel(state: &mut GameState, target: Entity) {
        let blueprint = state.blueprints.id("OffBalance").unwrap();
        state.run(
            ApplyEffect {
                target,
                blueprint,
                giver: None,
            }
            .into(),
        );
    }

    fn opened(state: &mut GameState) -> Vec<crate::fx::Fx> {
        crate::fx::take_fx(state)
            .into_iter()
            .filter(|fx| matches!(fx, crate::fx::Fx::Opened { .. }))
            .collect()
    }

    fn drawn_open(state: &GameState, who: Entity) -> bool {
        let seq = *state.part::<crate::entity::SpawnSeq>(who).unwrap();
        crate::state::creatures(state, 40, 20)
            .iter()
            .find(|creature| creature.who == seq)
            .unwrap()
            .open
    }

    #[test]
    fn making_an_opening_in_view_says_so_once_at_the_creatures_tile() {
        let mut state = state();
        crate::testkit::see_everything(&mut state);
        let target = goblin(&mut state, 3, 1);
        let who = *state.part::<crate::entity::SpawnSeq>(target).unwrap();
        reel(&mut state, target);
        assert_eq!(
            opened(&mut state),
            [crate::fx::Fx::Opened { who, at: (3, 1) }]
        );
        // Renewed, it says so again.
        reel(&mut state, target);
        assert_eq!(opened(&mut state).len(), 1);
    }

    #[test]
    fn an_opening_out_of_view_says_nothing() {
        let mut state = state();
        crate::testkit::see_everything(&mut state);
        let target = goblin(&mut state, 3, 1);
        state.board.memory.visible.set(3, 1, false);
        reel(&mut state, target);
        assert!(opened(&mut state).is_empty());
    }

    #[test]
    fn a_creature_is_drawn_open_while_its_opening_lasts_and_not_a_moment_after() {
        let mut state = state();
        crate::testkit::see_everything(&mut state);
        let target = thing("goblin")
            .health(100)
            .hostile()
            .look('g', crate::cell::Rgb(0, 200, 0))
            .at(3, 1)
            .make(&mut state);
        assert!(!drawn_open(&state, target));
        reel(&mut state, target);
        assert!(drawn_open(&state, target));
        spend(&mut state, target);
        assert!(!drawn_open(&state, target), "spent");

        reel(&mut state, target);
        assert!(drawn_open(&state, target));
        state.now = Tick(state.now.0 + shipped_duration(&state));
        assert!(!drawn_open(&state, target), "run out");
    }

    #[test]
    fn looking_at_a_reeling_creature_says_off_balance_until_it_is_spent() {
        let mut state = state();
        crate::testkit::see_everything(&mut state);
        let target = goblin(&mut state, 3, 1);
        let says = |state: &GameState| {
            crate::lore::inspect(state, (3, 1))
                .unwrap()
                .lines
                .iter()
                .any(|line| line == "off balance")
        };
        assert!(!says(&state));
        reel(&mut state, target);
        assert!(says(&state));
        spend(&mut state, target);
        assert!(!says(&state));
    }
}
