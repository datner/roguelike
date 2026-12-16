use game::Trail;

use super::*;

fn gone() -> Cell {
    Cell {
        glyph: 'g',
        fg: Rgb(200, 200, 200),
        bg: Rgb(0, 0, 0),
        sprite: None,
    }
}

fn flight(len: i32) -> Fx {
    Fx::Flight(Trail {
        glyph: '|',
        fg: Rgb(1, 1, 1),
        path: (1..=len).map(|x| (x, 0)).collect(),
        look: game::FlightLook::default(),
    })
}

#[test]
fn progress_runs_from_start_to_end() {
    let start = Instant::now();
    let second = Duration::from_secs(1);
    assert_eq!(progress(start + second, second, start), None, "not yet");
    assert_eq!(progress(start, second, start), Some(0.0));
    assert_eq!(progress(start, second, start + second / 2), Some(0.5));
    assert_eq!(progress(start, second, start + second), None, "over");
}

#[test]
fn a_missile_glides_between_neighbours_and_jumps_across_an_area() {
    let line = [(1, 0), (2, 0), (3, 0), (4, 0)];
    assert_eq!(flight_at(&line, 0.0), Some(((1, 0), (2, 0), 0.0)));
    assert_eq!(flight_at(&line, 0.375), Some(((2, 0), (3, 0), 0.5)));
    assert_eq!(flight_at(&line, 1.0), Some(((4, 0), (4, 0), 0.0)));
    let area = [(5, 5), (7, 5)];
    assert_eq!(flight_at(&area, 0.25), Some(((5, 5), (5, 5), 0.0)));
    assert_eq!(flight_at(&[], 0.5), None);
}

#[test]
fn a_line_glyph_turns_along_its_flight() {
    let path = |to: (i32, i32)| [(0, 0), to];
    assert_eq!(oriented('-', &path((0, -5))), '|', "up");
    assert_eq!(oriented('-', &path((5, 1))), '-', "nearly level");
    assert_eq!(oriented('|', &path((-4, 0))), '-', "left");
    assert_eq!(oriented('-', &path((3, 3))), '\\', "down right");
    assert_eq!(oriented('-', &path((-3, -3))), '\\', "up left");
    assert_eq!(oriented('-', &path((3, -3))), '/', "up right");
    assert_eq!(oriented('*', &path((0, -5))), '*', "not a line glyph");
    assert_eq!(oriented('-', &[(2, 2)]), '-', "nowhere to go");
}

#[test]
fn a_long_flight_lands_within_its_cap() {
    assert_eq!(duration(&flight(2)), STEP * 2);
    assert_eq!(duration(&flight(30)), FLIGHT);
}

#[test]
fn flights_play_in_turn_and_their_hits_wait_for_them() {
    let now = Instant::now();
    let mut effects = Effects::default();
    let death = Fx::Death {
        who: game::SpawnSeq(0),
        at: (3, 0),
        glyph: gone(),
        from: None,
    };
    effects.add(vec![flight(3), flight(2), death], now, None);
    let starts: Vec<Instant> = effects.playing.iter().map(|p| p.start).collect();
    assert_eq!(starts, [now, now + STEP * 3, now + STEP * 5]);

    // Effects added mid-flight wait for it too.
    effects.add(
        vec![Fx::Death {
            who: game::SpawnSeq(0),
            at: (0, 0),
            glyph: gone(),
            from: None,
        }],
        now + STEP,
        None,
    );
    assert_eq!(effects.playing[3].start, now + STEP * 5);

    assert!(effects.update(now + STEP * 5));
    assert!(!effects.update(now + STEP * 5 + DEATH));
}

fn strike(who: u64, whom: u64, from: Tile, at: Tile, weight: Weight) -> Fx {
    Fx::Strike {
        who: SpawnSeq(who),
        whom: SpawnSeq(whom),
        from,
        at,
        weight,
    }
}

fn hit(at: Tile) -> Fx {
    Fx::Damage {
        at,
        amount: 5,
        blocked: 0,
        to_player: false,
    }
}

fn grew(skill: &str, level: u32) -> Fx {
    Fx::Grew {
        at: (0, 0),
        skill: skill.to_string(),
        level,
    }
}

#[test]
fn a_rise_plays_after_the_last_blows_outcome_and_two_are_a_gap_apart() {
    let now = Instant::now();
    let mut effects = Effects::default();
    // The rise is pushed during the blow, before its outcome.
    effects.add(
        vec![
            strike(1, 2, (0, 0), (1, 0), Weight::Solid),
            grew("dodge", 3),
            hit((1, 0)),
            grew("poise", 2),
        ],
        now,
        None,
    );
    let start = |i: usize| effects.playing[i].start;
    let outcome_end = start(2) + effects.playing[2].length;
    assert!(
        start(1) >= outcome_end,
        "after the number it must not cover"
    );
    assert!(start(1) >= start(0) + effects.playing[0].length);
    assert_eq!(start(3), start(1) + GROWTH_GAP);
    assert_eq!(effects.playing[1].length, GROWTH);
}

#[test]
fn a_rise_alone_starts_at_once() {
    let now = Instant::now();
    let mut effects = Effects::default();
    effects.add(vec![grew("dodge", 3)], now, None);
    assert_eq!(effects.playing[0].start, now);
}

#[test]
fn contact_falls_at_the_leans_fifty_ms() {
    let now = Instant::now();
    let mut effects = Effects::default();
    let blow = strike(1, 2, (0, 0), (1, 0), Weight::Heavy);
    effects.add(vec![blow, hit((1, 0))], now, None);
    assert_eq!(
        effects.playing[1].start,
        now + CONTACT,
        "the hit rises at contact"
    );
    assert!(!effects.holding(now + CONTACT / 2));
    assert!(effects.holding(now + CONTACT));
    let contact = effects.clock(now + CONTACT);
    assert_eq!(
        effects.blown(SpawnSeq(1), (0, 0), contact),
        Some((LEAN_REACH, 0.0)),
        "the lean is at its reach"
    );
    assert_eq!(
        effects.blown(SpawnSeq(2), (1, 0), contact),
        Some((0.0, 0.0)),
        "the recoil starts there"
    );
    assert!(effects.flashing((1, 0), contact));
    let (_, reach) = recoil(Weight::Heavy);
    let after = effects.clock(now + CONTACT + held(Weight::Heavy) + HEAVY_RECOIL / 3);
    let (away, _) = effects.blown(SpawnSeq(2), (1, 0), after).unwrap();
    assert!(away > reach * 0.9, "knocked away from the striker: {away}");
}

#[test]
fn a_death_starts_when_the_recoil_is_over_and_the_players_lasts_longer() {
    let now = Instant::now();
    let mut effects = Effects {
        player: Some(SpawnSeq(2)),
        ..Effects::default()
    };
    let blow = strike(1, 2, (0, 0), (1, 0), Weight::Heavy);
    let death = |who| Fx::Death {
        who: SpawnSeq(who),
        at: (1, 0),
        glyph: gone(),
        from: Some((0, 0)),
    };
    effects.add(vec![blow, death(2)], now, None);
    let dying = &effects.playing[1];
    assert_eq!(dying.start, now + CONTACT + HEAVY_RECOIL);
    assert_eq!(dying.length, PLAYER_DEATH);
    assert!(effects.player_dying());
    effects.finish();
    assert!(!effects.player_dying());
}

#[test]
fn a_death_in_a_flight_waits_for_it_and_lasts_the_sinking() {
    let now = Instant::now();
    let mut effects = Effects::default();
    let death = Fx::Death {
        who: SpawnSeq(5),
        at: (3, 0),
        glyph: gone(),
        from: None,
    };
    effects.add(vec![flight(3), death], now, None);
    assert_eq!(effects.playing[1].length, DEATH);
    assert!(!effects.player_dying());
}

#[test]
fn a_heavy_blow_stops_every_other_motion_for_its_hold() {
    let now = Instant::now();
    let mut effects = Effects::default();
    let walker = Fx::Move {
        who: SpawnSeq(3),
        from: (5, 5),
        to: (6, 5),
        how: Moved::Step,
    };
    let blow = strike(1, 2, (0, 0), (1, 0), Weight::Heavy);
    effects.add(vec![walker, blow], now, None);
    let along = |at: Instant| {
        let clock = effects.clock(at);
        effects.slide(SpawnSeq(3), (6, 5), clock).map(|(.., t)| t)
    };
    let hold = held(Weight::Heavy);
    let at_contact = along(now + CONTACT);
    assert!(at_contact.is_some_and(|t| t > 0.0), "the walk is under way");
    assert_eq!(along(now + CONTACT + hold / 2), at_contact, "held");
    assert_eq!(
        along(now + CONTACT + hold - Duration::from_millis(1)),
        at_contact
    );
    assert!(along(now + CONTACT + hold + Duration::from_millis(10)) > at_contact);
    // A light blow holds nothing.
    let mut light = Effects::default();
    light.add(vec![strike(1, 2, (0, 0), (1, 0), Weight::Light)], now, None);
    assert!(!light.holding(now + CONTACT));
}

#[test]
fn a_turns_blows_play_in_turn_and_five_are_over_inside_600_ms() {
    let now = Instant::now();
    let mut effects = Effects {
        player: Some(SpawnSeq(0)),
        ..Effects::default()
    };
    effects.add(
        vec![
            strike(0, 1, (0, 0), (1, 0), Weight::Light),
            strike(1, 0, (1, 0), (0, 0), Weight::Light),
        ],
        now,
        None,
    );
    let light = duration(&strike(0, 1, (0, 0), (1, 0), Weight::Light));
    assert_eq!(effects.playing[1].start, now + light, "one after the other");

    for weight in [Weight::Light, Weight::Heavy] {
        let mut effects = Effects {
            player: Some(SpawnSeq(0)),
            ..Effects::default()
        };
        let around = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];
        let blows = (1..)
            .zip(around)
            .map(|(who, from)| strike(who, 0, from, (0, 0), weight));
        effects.add(blows.collect(), now, None);
        assert!(effects.update(now + Duration::from_millis(100)));
        assert!(
            !effects.update(now + TURN),
            "{weight:?}: over inside {TURN:?}"
        );
    }
}

#[test]
fn a_creature_steps_before_it_strikes() {
    let now = Instant::now();
    let mut effects = Effects::default();
    let step = Fx::Move {
        who: SpawnSeq(1),
        from: (3, 0),
        to: (2, 0),
        how: Moved::Step,
    };
    effects.add(
        vec![step, strike(1, 0, (2, 0), (1, 0), Weight::Solid)],
        now,
        None,
    );
    assert_eq!(effects.playing[1].start, now + SLIDE);
}

#[test]
fn only_the_players_hurt_shakes_the_map() {
    let now = Instant::now();
    let hurt = |to_player| Fx::Damage {
        at: (0, 0),
        amount: 2,
        blocked: 0,
        to_player,
    };
    let mut effects = Effects::default();
    effects.add(vec![hurt(false)], now, None);
    assert_eq!(effects.shake(now + RISE / 10), Vec2::ZERO);
    effects.add(vec![hurt(true)], now, None);
    assert_ne!(effects.shake(now + RISE / 10), Vec2::ZERO);
    assert_eq!(effects.shake(now + RISE / 2), Vec2::ZERO, "settled");
    effects.finish();
    assert!(!effects.update(now));
}

#[test]
fn a_ring_leaves_at_contact_and_outlives_a_key() {
    let now = Instant::now();
    let mut effects = Effects::default();
    let blow = strike(1, 2, (0, 0), (1, 0), Weight::Light);
    let ring = Fx::Ripple {
        at: (1, 0),
        weight: Weight::Light,
    };
    effects.add(vec![blow, ring], now, None);
    let (at, start, weight, side) = effects.ripples[0];
    assert_eq!((at, start, weight), ((1, 0), now + CONTACT, Weight::Light));
    assert!((-1.0..=1.0).contains(&side));
    effects.finish();
    assert!(effects.update(now + CONTACT), "still spreading");
    assert!(!effects.update(now + Duration::from_secs(5)));
    effects.still = true;
    let ring = Fx::Ripple {
        at: (1, 0),
        weight: Weight::Light,
    };
    effects.add(vec![ring], now, None);
    assert!(effects.ripples.is_empty());
}

#[test]
fn an_opening_bursts_at_its_blows_contact_and_shakes_less_than_a_hurt() {
    let now = Instant::now();
    let opened = Fx::Opened {
        who: SpawnSeq(2),
        at: (1, 0),
    };
    let mut effects = Effects::default();
    let trip = strike(1, 2, (0, 0), (1, 0), Weight::Light);
    let timed = effects.add(vec![trip, opened.clone()], now, None);
    assert_eq!(effects.playing[1].start, now + CONTACT, "at the contact");
    let times = timed[1].times.expect("played");
    assert_eq!(times.end - times.start, OPENED);
    // A light blow holds no frame, so the motion clock is the frame clock.
    let jolt = effects.shake(now + CONTACT + OPENED / 10).length();
    assert!(jolt > 0.0);
    assert_eq!(
        effects.shake(now + CONTACT + OPENED / 2),
        Vec2::ZERO,
        "settled"
    );
    let hurt = Fx::Damage {
        at: (0, 0),
        amount: 2,
        blocked: 0,
        to_player: true,
    };
    let mut hurting = Effects::default();
    hurting.add(vec![hurt], now, None);
    // The same point of each jolt's own curve.
    let q = OPENED.mul_f32(OPEN_SHAKE / 10.0);
    let at = RISE.mul_f32(SHAKE / 10.0);
    assert!(
        effects.shake(now + CONTACT + q).length() < hurting.shake(now + at).length(),
        "lighter than the player's hurt"
    );

    let mut still = Effects {
        still: true,
        ..Effects::default()
    };
    let timed = still.add(vec![opened], now, None);
    assert_eq!(timed[0].times, None, "motion off: no burst");
    assert_eq!(still.shake(now), Vec2::ZERO);
}
