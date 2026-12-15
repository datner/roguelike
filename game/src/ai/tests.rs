use super::*;
use crate::command::{Move, Wait};
use crate::entity::{Dead, Melee};
use crate::fov::{self, RADIUS};
use crate::input::PlayerAction;
use crate::spawn::Spawn;
use crate::state::tests::bare_state;
use crate::testkit::{last_log, see_everything, sure_hits, thing};
use crate::time::{Tick, take_turn};

/// Player at (1, 1) plus a scheduled goblin at `at`.
fn with_goblin(at: Position) -> (GameState, Entity) {
    let mut state = bare_state();
    let goblin = state.spawn(Spawn::blueprint("Goblin").with(at)).unwrap();
    (state, goblin)
}

fn position(state: &GameState, entity: Entity) -> Position {
    *state.world.get::<&Position>(entity).unwrap()
}

fn player_health(state: &GameState) -> i32 {
    state.world.get::<&Health>(state.player).unwrap().current
}

fn wait(state: &mut GameState) {
    take_turn(state, PlayerAction::Wait);
}

#[test]
fn a_goblin_that_loses_sight_goes_where_it_last_saw_you_then_forgets() {
    let (mut state, goblin) = with_goblin(Position { x: 6, y: 1 });
    see_everything(&mut state);
    state.run(notice(&state, goblin).unwrap());
    let quarry = state.world.get::<&Quarry>(goblin).unwrap().at;
    assert_eq!(quarry, (1, 1));
    // The player is gone from its sight: it walks to the spot.
    crate::testkit::see_nothing(&mut state);
    assert_eq!(notice(&state, goblin), None, "still worth chasing");
    assert_eq!(
        decide(&state, goblin),
        Command::from(Move {
            actor: goblin,
            dir: Dir::W
        })
    );
    *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 1, y: 1 };
    assert_eq!(
        notice(&state, goblin),
        Some(Command::Notice {
            actor: goblin,
            at: None
        })
    );
}

#[test]
fn a_hurt_goblin_backs_off_unless_cornered() {
    let (mut state, goblin) = with_goblin(Position { x: 2, y: 1 });
    see_everything(&mut state);
    state
        .world
        .insert_one(
            goblin,
            Morale {
                flee_below: 25,
                again_below: 13,
                calm: 1000,
            },
        )
        .unwrap();
    assert_ne!(
        decide(&state, goblin),
        Command::from(Move {
            actor: goblin,
            dir: Dir::E
        }),
        "unhurt, it fights"
    );
    state.world.get::<&mut Health>(goblin).unwrap().current = 1;
    let Command::Move(Move { dir, .. }, _) = decide(&state, goblin) else {
        panic!("it moves");
    };
    let (dx, _) = dir.delta();
    assert_eq!(dx, 1, "away from the player at (1, 1)");
    // Walls on every side but the player's: cornered, it fights.
    for (x, y) in [(3, 0), (3, 1), (3, 2), (2, 0), (2, 2), (1, 0), (1, 2)] {
        state.map.set(x, y, Tile::Wall);
    }
    assert_eq!(
        decide(&state, goblin),
        Command::from(Move {
            actor: goblin,
            dir: Dir::W
        })
    );
}

#[test]
fn a_fleeing_goblin_far_off_does_not_stop_a_run_but_an_adjacent_one_does() {
    let (mut state, goblin) = with_goblin(Position { x: 5, y: 1 });
    see_everything(&mut state);
    state
        .world
        .insert_one(
            goblin,
            Morale {
                flee_below: 25,
                again_below: 13,
                calm: 1000,
            },
        )
        .unwrap();
    state.world.get::<&mut Health>(goblin).unwrap().current = 1;
    let me = Position { x: 1, y: 1 };
    assert!(!threatens(&state, goblin, me));
    assert_eq!(crate::explore::visible_hostile(&state), None);
    assert!(
        threatens(&state, goblin, Position { x: 4, y: 1 }),
        "beside it"
    );
}

#[test]
fn a_roamer_patrols_to_the_far_end_and_back() {
    let (mut state, scout) = with_goblin(Position { x: 5, y: 5 });
    state.world.insert_one(scout, Roams).unwrap();
    // Out of the player's sight, so it has no one to hunt.
    crate::testkit::see_nothing(&mut state);
    let Some(Command::SetRoute { to, .. }) = route(&state, scout) else {
        panic!("it sets off");
    };
    let far = chebyshev(Position { x: 5, y: 5 }, Position { x: to.0, y: to.1 });
    assert!(far > 20, "the far end of the room, not {to:?}");
    assert_eq!(
        route(&state, scout),
        route(&state, scout),
        "the same from the same state"
    );
    state.run(Command::SetRoute { actor: scout, to });
    assert_eq!(route(&state, scout), None, "on its way");
    assert!(matches!(decide(&state, scout), Command::Move(..)));
    *state.world.get::<&mut Position>(scout).unwrap() = Position { x: to.0, y: to.1 };
    let Some(Command::SetRoute { to: back, .. }) = route(&state, scout) else {
        panic!("it turns around");
    };
    assert_ne!(back, to);
}

#[test]
fn a_roamer_that_sees_you_hunts_you() {
    let (mut state, scout) = with_goblin(Position { x: 5, y: 1 });
    state.world.insert_one(scout, Roams).unwrap();
    see_everything(&mut state);
    assert_eq!(route(&state, scout), None);
    assert_eq!(
        decide(&state, scout),
        Command::from(Move {
            actor: scout,
            dir: Dir::W
        })
    );
}

#[test]
fn in_tall_grass_you_are_seen_only_from_the_next_tile() {
    let (mut state, goblin) = with_goblin(Position { x: 3, y: 1 });
    see_everything(&mut state);
    state.map.set(1, 1, Tile::Grass);
    assert_eq!(nearest_enemy(&state, goblin, Position { x: 3, y: 1 }), None);
    *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 2, y: 1 };
    assert!(nearest_enemy(&state, goblin, Position { x: 2, y: 1 }).is_some());
}

#[test]
fn a_goblin_in_grass_is_not_drawn_beyond_the_next_tile() {
    let (mut state, _) = with_goblin(Position { x: 4, y: 1 });
    state.map.set(4, 1, Tile::Grass);
    state.run(Command::UpdateFov);
    let glyph_at = |state: &GameState, x| {
        let view = crate::state::render_view(state, state.map.width, state.map.height);
        let me = *state.world.get::<&Position>(state.player).unwrap();
        let camera = crate::camera::Camera::follow(
            (me.x, me.y),
            (state.map.width, state.map.height),
            (state.map.width, state.map.height),
        );
        let (sx, sy) = camera.world_to_screen((x, 1));
        view.get(sx, sy).map(|cell| cell.glyph)
    };
    assert_eq!(glyph_at(&state, 4), Some('"'));
    thing_moves(&mut state, (3, 1));
    assert_eq!(glyph_at(&state, 4), Some('g'));
}

fn thing_moves(state: &mut GameState, to: (i32, i32)) {
    let player = state.player;
    *state.world.get::<&mut Position>(player).unwrap() = Position { x: to.0, y: to.1 };
    state.run(Command::UpdateFov);
}

fn archer_at(at: Position) -> (GameState, Entity) {
    let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
    let mut state = crate::state::tests::bare_state_with(data);
    let archer = state
        .spawn(Spawn::blueprint("GoblinArcher").with(at))
        .unwrap();
    let quiver = crate::equipment::equipped(&state.world, archer)
        .into_iter()
        .map(|(item, _)| item)
        .find(|&item| state.world.satisfies::<&crate::entity::Quiver>(item))
        .unwrap();
    for _ in 0..4 {
        state
            .spawn(Spawn::blueprint("Arrow").carried_by(quiver))
            .unwrap();
    }
    see_everything(&mut state);
    (state, archer)
}

#[test]
fn an_archer_steps_away_from_your_elbow_and_shoots_from_afar() {
    let (state, archer) = archer_at(Position { x: 2, y: 1 });
    let Command::Move(Move { dir, .. }, _) = decide(&state, archer) else {
        panic!("it moves");
    };
    assert_eq!(dir.delta().0, 1, "away from the player at (1, 1)");
    let (state, archer) = archer_at(Position { x: 6, y: 1 });
    assert_eq!(
        decide(&state, archer),
        Command::from(crate::verbs::Draw(archer)),
        "it draws first"
    );
}

/// Smoke from the content between the player and the archer: it does not
/// draw while the smoke lasts, and draws again once it has lasted out.
#[test]
fn an_archer_does_not_shoot_through_smoke_until_it_lasts_out() {
    let (mut state, archer) = archer_at(Position { x: 6, y: 1 });
    crate::fov::update(&mut state);
    assert_eq!(
        decide(&state, archer),
        Command::from(crate::verbs::Draw(archer)),
        "in the clear it draws"
    );
    let puff = state
        .spawn(Spawn::blueprint("Smoke").with(Position { x: 3, y: 1 }))
        .unwrap();
    crate::fov::update(&mut state);
    assert_ne!(
        decide(&state, archer),
        Command::from(crate::verbs::Draw(archer)),
        "behind smoke it does not"
    );
    let lasts = *state.world.get::<&crate::entity::Lasts>(puff).unwrap();
    state.now = lasts.end();
    state.run(crate::verbs::LastOut(puff).into());
    assert!(!state.world.contains(puff));
    crate::fov::update(&mut state);
    assert_eq!(
        decide(&state, archer),
        Command::from(crate::verbs::Draw(archer)),
        "once it lasts out it draws"
    );
}

/// Where an archer's `decide` steps to, if it steps.
fn step_of(state: &GameState, archer: Entity) -> Option<(i32, i32)> {
    let Command::Move(Move { dir, .. }, _) = decide(state, archer) else {
        return None;
    };
    let at = *state.world.get::<&Position>(archer).unwrap();
    Some((at.x + dir.delta().0, at.y + dir.delta().1))
}

#[test]
fn an_archer_in_the_open_steps_behind_a_boulder_then_draws() {
    let (mut state, archer) = archer_at(Position { x: 6, y: 2 });
    state.map.set(5, 1, Tile::Boulder);
    let player = (1, 1);
    assert!(!crate::ranged::in_cover(&state, player, (6, 2)));
    assert_eq!(kind_of(&state, archer), IntentKind::TakingCover);
    let to = step_of(&state, archer).expect("it steps");
    assert!(crate::ranged::in_cover(&state, player, to));
    *state.world.get::<&mut Position>(archer).unwrap() = Position { x: to.0, y: to.1 };
    assert_eq!(
        decide(&state, archer),
        Command::from(crate::verbs::Draw(archer))
    );
}

#[test]
fn an_archer_with_no_cover_beside_it_draws_where_it_stands_and_one_in_cover_stays() {
    let (state, archer) = archer_at(Position { x: 6, y: 2 });
    assert_eq!(
        decide(&state, archer),
        Command::from(crate::verbs::Draw(archer))
    );
    let (mut state, archer) = archer_at(Position { x: 6, y: 1 });
    state.map.set(5, 1, Tile::Boulder);
    assert_eq!(
        decide(&state, archer),
        Command::from(crate::verbs::Draw(archer))
    );
}

#[test]
fn an_archer_never_takes_cover_beside_an_enemy() {
    let (mut state, archer) = archer_at(Position { x: 3, y: 2 });
    state.map.set(2, 1, Tile::Boulder);
    if let Some(to) = step_of(&state, archer) {
        assert!(chebyshev(Position { x: to.0, y: to.1 }, Position { x: 1, y: 1 }) > 1);
    }
    state.map.set(2, 1, Tile::Floor);
    state.map.set(1, 2, Tile::Boulder);
    if let Some(to) = step_of(&state, archer) {
        assert!(chebyshev(Position { x: to.0, y: to.1 }, Position { x: 1, y: 1 }) > 1);
    }
}

#[test]
fn a_kiting_archer_draws_its_arrows_on_the_move() {
    let (mut state, archer) = archer_at(Position { x: 6, y: 1 });
    let snap = |state: &GameState| {
        crate::ranged::ready_fire(state, archer)
            .unwrap()
            .strike
            .snap
    };
    assert!(!snap(&state), "the first shot: it came in ready");
    state.run(Command::from(crate::verbs::Draw(archer)));
    let shot = decide(&state, archer);
    assert!(matches!(shot, Command::Perform(..)), "then it looses");
    state.run(shot);
    assert!(!snap(&state), "it stood to shoot again");
    state.now = state.now.after(100);
    state.run(Command::from(Move {
        actor: archer,
        dir: Dir::E,
    }));
    assert!(snap(&state), "a step after a shot: drawn on the move");
    state.now = state.now.after(crate::ranged::SETTLE + 1);
    assert!(!snap(&state), "settled again");
}

#[test]
fn an_archer_draws_then_looses_aimed_and_a_step_costs_it_the_draw() {
    let (mut state, archer) = archer_at(Position { x: 6, y: 1 });
    let aimed = |state: &GameState| {
        crate::ranged::ready_fire(state, archer)
            .unwrap()
            .strike
            .aimed
    };
    assert_eq!(
        decide(&state, archer),
        Command::from(crate::verbs::Draw(archer))
    );
    state.run(Command::from(crate::verbs::Draw(archer)));
    state.now = state.now.after(1);
    assert!(aimed(&state), "the draw holds");
    let shot = decide(&state, archer);
    assert!(matches!(shot, Command::Perform(..)), "it looses");
    state.run(shot);
    state.now = state.now.after(1);
    assert!(!aimed(&state), "the loose spent it");
    assert_eq!(
        decide(&state, archer),
        Command::from(crate::verbs::Draw(archer)),
        "so it draws again"
    );

    state.run(Command::from(crate::verbs::Draw(archer)));
    state.now = state.now.after(1);
    state.run(Command::from(Move {
        actor: archer,
        dir: Dir::E,
    }));
    state.now = state.now.after(1);
    assert!(!aimed(&state), "a step loses it");
    assert_eq!(
        decide(&state, archer),
        Command::from(crate::verbs::Draw(archer)),
        "it must draw again"
    );
}

#[test]
fn a_cornered_archer_fights() {
    let (mut state, archer) = archer_at(Position { x: 2, y: 1 });
    for (x, y) in [(3, 0), (3, 1), (3, 2), (2, 0), (2, 2), (1, 0), (1, 2)] {
        state.map.set(x, y, Tile::Wall);
    }
    assert!(
        !matches!(decide(&state, archer), Command::Move(Move { dir, .. }, _) if dir.delta().0 > 0)
    );
}

#[test]
fn a_placed_archer_has_arrows() {
    let data = crate::blueprint::Blueprints::load(&crate::testkit::data())
        .unwrap()
        .with_camp(None);
    let mut state = GameState::new(3, data).unwrap();
    // The Castle's goblins are thinned (docs/plans/dungeon-identity.md): the Caves keep the archer.
    let phase = state.phase.clone();
    crate::dive::go(&mut state, "Caves".into(), phase, 1, 3);
    let archers: Vec<_> = state
        .world
        .query::<(Entity, &crate::entity::Name)>()
        .iter()
        .filter(|(_, name)| name.0 == "goblin archer")
        .map(|(entity, _)| entity)
        .collect();
    assert!(
        !archers.is_empty(),
        "an archer on the third floor of the Caves"
    );
    for archer in archers {
        let arrows = crate::equipment::equipped(&state.world, archer)
            .into_iter()
            .filter_map(|(item, _)| {
                state
                    .world
                    .get::<&crate::entity::Inventory>(item)
                    .ok()
                    .map(|inv| inv.0.len())
            })
            .sum::<usize>();
        assert!((3..=8).contains(&arrows), "{arrows}");
    }
}

#[test]
fn an_adjacent_goblin_attacks() {
    let (mut state, goblin) = with_goblin(Position { x: 2, y: 2 });
    let player = state.player;
    sure_hits(&mut state, player);
    assert_eq!(
        decide(&state, goblin),
        Command::from(Move {
            actor: goblin,
            dir: Dir::NW
        })
    );
    wait(&mut state);
    assert_eq!(position(&state, goblin), Position { x: 2, y: 2 });
    assert!(player_health(&state) < 20);
}

#[test]
fn a_goblin_in_range_steps_closer() {
    let (mut state, goblin) = with_goblin(Position { x: 5, y: 1 });
    wait(&mut state);
    assert_eq!(position(&state, goblin), Position { x: 4, y: 1 });
    assert_eq!(player_health(&state), 20);
}

#[test]
fn a_goblin_at_the_edge_of_sight_steps_closer() {
    let (mut state, goblin) = with_goblin(Position {
        x: 1 + RADIUS,
        y: 1,
    });
    wait(&mut state);
    assert_eq!(position(&state, goblin), Position { x: RADIUS, y: 1 });
}

#[test]
fn a_goblin_out_of_range_waits() {
    let (mut state, goblin) = with_goblin(Position {
        x: 2 + RADIUS,
        y: 1,
    });
    assert_eq!(
        decide(&state, goblin),
        Command::from(Wait { actor: goblin })
    );
    wait(&mut state);
    assert_eq!(
        position(&state, goblin),
        Position {
            x: 2 + RADIUS,
            y: 1
        }
    );
    assert_eq!(state.now, Tick(100));
}

#[test]
fn a_goblin_behind_a_wall_waits_until_it_is_in_view() {
    let (mut state, goblin) = with_goblin(Position { x: 5, y: 1 });
    state.map.set(3, 1, Tile::Wall);
    fov::update(&mut state);
    assert!(!can_see_player(&state.sight(), goblin));
    assert_eq!(
        decide(&state, goblin),
        Command::from(Wait { actor: goblin })
    );
    wait(&mut state);
    assert_eq!(position(&state, goblin), Position { x: 5, y: 1 });

    // Stepping out from behind the pillar brings the goblin into view
    // before it acts.
    take_turn(&mut state, PlayerAction::Move(Dir::SE));
    assert!(can_see_player(&state.sight(), goblin));
    assert_eq!(position(&state, goblin), Position { x: 4, y: 2 });
}

#[test]
fn a_blocked_goblin_steps_around_in_fixed_order() {
    let (mut state, goblin) = with_goblin(Position { x: 5, y: 1 });
    state.spawn(Spawn::blueprint("Rubble").at(4, 1)).unwrap();
    // W is blocked and N/NW are wall; SW is the only step that gets closer.
    assert_eq!(
        decide(&state, goblin),
        Command::from(Move {
            actor: goblin,
            dir: Dir::SW
        })
    );

    // From (5, 3) to (1, 1), W and NW both end 3 away; NW lines up
    // better (squared distance 10 vs 13)…
    let (mut state, goblin) = with_goblin(Position { x: 5, y: 3 });
    assert_eq!(
        decide(&state, goblin),
        Command::from(Move {
            actor: goblin,
            dir: Dir::NW
        })
    );
    // …and with NW blocked, W wins.
    state.spawn(Spawn::blueprint("Rubble").at(4, 2)).unwrap();
    assert_eq!(
        decide(&state, goblin),
        Command::from(Move {
            actor: goblin,
            dir: Dir::W
        })
    );
}

#[test]
fn non_hostile_actors_wait() {
    let (mut state, goblin) = with_goblin(Position { x: 2, y: 1 });
    state.world.remove_one::<Hostile>(goblin).unwrap();
    assert_eq!(
        decide(&state, goblin),
        Command::from(Wait { actor: goblin })
    );
}

#[test]
fn the_player_dying_ends_the_game() {
    let (mut state, goblin) = with_goblin(Position { x: 2, y: 1 });
    let player = state.player;
    sure_hits(&mut state, player);
    state
        .world
        .insert_one(goblin, Melee { min: 50, max: 50 })
        .unwrap();
    wait(&mut state);
    assert!(state.game_over);
    assert!(state.world.satisfies::<&Dead>(state.player));
    assert_eq!(last_log(&state), "You die.");

    let now = state.now;
    wait(&mut state);
    assert_eq!(state.now, now, "turns are ignored after game over");
}

fn wolf(state: &mut GameState, at: (i32, i32)) -> Entity {
    let player = state.player;
    thing("wolf")
        .at(at.0, at.1)
        .health(8)
        .summoned_by(player)
        .make(state)
}

fn goblin_at(state: &mut GameState, at: (i32, i32)) -> Entity {
    thing("goblin")
        .at(at.0, at.1)
        .health(8)
        .hostile()
        .make(state)
}

#[test]
fn a_hostile_never_bumps_into_its_own_side() {
    let mut state = bare_state();
    goblin_at(&mut state, (2, 1));
    let behind = goblin_at(&mut state, (3, 1));
    see_everything(&mut state);
    assert_ne!(
        decide(&state, behind),
        Command::from(Move {
            actor: behind,
            dir: Dir::W
        })
    );
}

#[test]
fn a_summon_goes_for_the_nearest_enemy() {
    let mut state = bare_state();
    let wolf = wolf(&mut state, (4, 1));
    goblin_at(&mut state, (5, 1));
    goblin_at(&mut state, (4, 6));
    see_everything(&mut state);
    assert_eq!(
        decide(&state, wolf),
        Command::from(Move {
            actor: wolf,
            dir: Dir::E
        })
    );
}

#[test]
fn a_hostile_goes_for_a_summon_nearer_than_the_player() {
    let mut state = bare_state();
    wolf(&mut state, (5, 1));
    let goblin = goblin_at(&mut state, (6, 1));
    see_everything(&mut state);
    assert_eq!(
        decide(&state, goblin),
        Command::from(Move {
            actor: goblin,
            dir: Dir::W
        })
    );
}

#[test]
fn out_of_the_players_sight_creatures_do_not_fight_and_summons_follow() {
    let mut state = bare_state();
    let wolf = wolf(&mut state, (4, 1));
    goblin_at(&mut state, (5, 1));
    see_everything(&mut state);
    crate::testkit::hide(&mut state, (5, 1));
    assert_eq!(
        decide(&state, wolf),
        Command::from(Move {
            actor: wolf,
            dir: Dir::W
        }),
        "back toward its owner"
    );
    let close = self::wolf(&mut state, (2, 2));
    assert_eq!(decide(&state, close), Command::from(Wait { actor: close }));
}

#[test]
fn the_player_trades_places_with_their_own_summon() {
    let mut state = bare_state();
    let wolf = wolf(&mut state, (2, 1));
    state.run(Command::from(Move {
        actor: state.player,
        dir: Dir::E,
    }));
    assert_eq!(position(&state, state.player), Position { x: 2, y: 1 });
    assert_eq!(position(&state, wolf), Position { x: 1, y: 1 });
    assert_eq!(state.world.get::<&Health>(wolf).unwrap().current, 8);
}

fn kind_of(state: &GameState, actor: Entity) -> IntentKind {
    intent(state, actor).expect("hostile").kind
}

fn data_state() -> GameState {
    let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
    crate::state::tests::bare_state_with(data)
}

fn at_data(state: &mut GameState, name: &str, at: (i32, i32)) -> Entity {
    let creature = state
        .spawn(Spawn::blueprint(name).with(Position { x: at.0, y: at.1 }))
        .unwrap();
    see_everything(state);
    creature
}

#[test]
fn a_sleeper_intends_to_be_asleep() {
    let (mut state, goblin) = with_goblin(Position { x: 6, y: 1 });
    state.world.insert_one(goblin, Dozing).unwrap();
    see_everything(&mut state);
    assert_eq!(kind_of(&state, goblin), IntentKind::Asleep);
}

#[test]
fn one_that_has_not_seen_you_says_so_and_a_searcher_and_a_roamer_do_not() {
    let (mut state, goblin) = with_goblin(Position { x: 6, y: 1 });
    crate::testkit::see_nothing(&mut state);
    assert_eq!(kind_of(&state, goblin), IntentKind::Unaware);
    state
        .world
        .insert_one(goblin, Quarry { at: (1, 1) })
        .unwrap();
    assert_eq!(kind_of(&state, goblin), IntentKind::Searching);
    state.world.remove_one::<Quarry>(goblin).unwrap();
    state
        .world
        .insert_one(goblin, Route { to: (30, 1) })
        .unwrap();
    assert_eq!(kind_of(&state, goblin), IntentKind::OnRound);
}

#[test]
fn one_that_sees_you_closes_in_or_strikes_when_adjacent() {
    let (mut state, goblin) = with_goblin(Position { x: 6, y: 1 });
    see_everything(&mut state);
    let closing = intent(&state, goblin).unwrap();
    assert_eq!(closing.kind, IntentKind::Closing);
    assert!(closing.tiles.is_empty(), "a move marks nothing");
    *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 2, y: 1 };
    let bump = intent(&state, goblin).unwrap();
    assert_eq!(bump.kind, IntentKind::Strikes);
    assert_eq!(bump.target, Some(Subject::you()));
    assert!(bump.tiles.is_empty(), "a bump marks nothing");
}

#[test]
fn a_shaken_one_is_fleeing_and_a_skirmisher_at_your_elbow_is_backing_off() {
    let (mut state, goblin) = with_goblin(Position { x: 2, y: 1 });
    see_everything(&mut state);
    state
        .world
        .insert_one(
            goblin,
            Morale {
                flee_below: 25,
                again_below: 13,
                calm: 1000,
            },
        )
        .unwrap();
    state.world.get::<&mut Health>(goblin).unwrap().current = 1;
    assert_eq!(kind_of(&state, goblin), IntentKind::Fleeing);
    let (state, archer) = archer_at(Position { x: 2, y: 1 });
    assert_eq!(kind_of(&state, archer), IntentKind::BackingOff);
}

fn bump_west(actor: Entity) -> Command {
    Command::from(Move { actor, dir: Dir::W })
}

#[test]
fn a_non_skittish_archer_at_your_elbow_bumps_instead_of_backing_off() {
    let (mut state, archer) = archer_at(Position { x: 2, y: 1 });
    state
        .world
        .remove_one::<crate::entity::Skittish>(archer)
        .unwrap();
    assert_eq!(kind_of(&state, archer), IntentKind::Strikes);
    assert_eq!(decide(&state, archer), bump_west(archer));
}

#[test]
fn a_skittish_archer_steps_away_and_gives_the_free_blow() {
    let (state, archer) = archer_at(Position { x: 2, y: 1 });
    let intent = intent(&state, archer).unwrap();
    assert_eq!(intent.kind, IntentKind::BackingOff);
    assert!(intent.provokes);
}

#[test]
fn a_fleeing_goblin_steps_away_though_not_skittish() {
    let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
    let mut state = crate::state::tests::bare_state_with(data);
    let goblin = state
        .spawn(Spawn::blueprint("Goblin").with(Position { x: 2, y: 1 }))
        .unwrap();
    see_everything(&mut state);
    state
        .world
        .insert_one(
            goblin,
            Morale {
                flee_below: 25,
                again_below: 13,
                calm: 1000,
            },
        )
        .unwrap();
    state.world.get::<&mut Health>(goblin).unwrap().current = 1;
    assert!(!state.world.satisfies::<&crate::entity::Skittish>(goblin));
    let intent = intent(&state, goblin).unwrap();
    assert_eq!(intent.kind, IntentKind::Fleeing);
    assert!(intent.provokes);
}

#[test]
fn a_non_skittish_archer_beside_an_off_balance_foe_steps_away() {
    let (mut state, archer) = archer_at(Position { x: 2, y: 1 });
    state
        .world
        .remove_one::<crate::entity::Skittish>(archer)
        .unwrap();
    let player = state.player;
    crate::effect::unbalance(&mut state, player);
    crate::command::apply_commands(&mut state);
    assert_eq!(kind_of(&state, archer), IntentKind::BackingOff);
}

#[test]
fn a_goblin_at_your_elbow_shoves_you() {
    let mut state = data_state();
    let goblin = at_data(&mut state, "Goblin", (2, 1));
    let shove = intent(&state, goblin).unwrap();
    assert_eq!(shove.kind, IntentKind::Technique);
    assert_eq!(shove.target, Some(Subject::you()));
    assert!(shove.name.is_some());
    assert_eq!(shove.tiles, vec![(1, 1)], "your tile");
}

#[test]
fn an_archers_forecast_marks_its_line_of_fire() {
    let (mut state, archer) = archer_at(Position { x: 6, y: 1 });
    let draw = intent(&state, archer).unwrap();
    assert_eq!(draw.kind, IntentKind::Drawing, "undrawn: it draws on you");
    assert_eq!(draw.target, Some(Subject::you()));
    state.run(Command::from(crate::verbs::Draw(archer)));
    state.now = state.now.after(1);
    let shot = intent(&state, archer).unwrap();
    assert_eq!(shot.kind, IntentKind::Technique);
    assert_eq!(
        shot.tiles, draw.tiles,
        "the draw marks the line the shot flies"
    );
    assert_eq!(shot.target, Some(Subject::you()));
    assert_eq!(shot.tiles.last(), Some(&(1, 1)), "ends on you");
    assert!(
        shot.tiles
            .iter()
            .all(|&(x, y)| y == 1 && (1..6).contains(&x))
    );
    assert_eq!(shot.tiles.len(), 5);
}

#[test]
fn a_shamans_forecast_marks_its_bolt() {
    let mut state = data_state();
    let shaman = at_data(&mut state, "GoblinShaman", (6, 1));
    let cast = intent(&state, shaman).unwrap();
    assert_eq!(cast.kind, IntentKind::Spell);
    assert_eq!(cast.target, Some(Subject::you()));
    assert!(cast.name.is_some());
    assert!(cast.tiles.contains(&(1, 1)), "{:?}", cast.tiles);
}

#[test]
fn a_brute_winds_up_and_then_says_so() {
    let mut state = data_state();
    let brute = at_data(&mut state, "GoblinBrute", (2, 1));
    assert_eq!(kind_of(&state, brute), IntentKind::Technique);
    let command = decide(&state, brute);
    state.run(command);
    let winding = intent(&state, brute).unwrap();
    assert_eq!(winding.kind, IntentKind::WindingUp);
    assert!(winding.name.is_some());
}

#[test]
fn what_a_forecast_reads_leaves_the_state_alone() {
    let mut state = data_state();
    at_data(&mut state, "GoblinShaman", (6, 1));
    at_data(&mut state, "GoblinArcher", (5, 3));
    let rngs = state.rngs.clone();
    let saved = crate::save::to_ron(&state).unwrap();
    assert_eq!(intents(&state).len(), 2);
    assert_eq!(state.rngs, rngs);
    assert_eq!(crate::save::to_ron(&state).unwrap(), saved);
}

#[test]
fn intents_list_the_hostiles_in_view_nearest_first_and_no_summons() {
    let mut state = bare_state();
    let far = goblin_at(&mut state, (9, 1));
    let near = goblin_at(&mut state, (4, 1));
    let hidden = goblin_at(&mut state, (6, 6));
    wolf(&mut state, (2, 2));
    see_everything(&mut state);
    crate::testkit::hide(&mut state, (6, 6));
    let listed = intents(&state);
    let at: Vec<_> = listed.iter().map(|sighted| sighted.at).collect();
    assert_eq!(at, vec![(4, 1), (9, 1)]);
    assert!(sighted(&state).iter().all(|&(entity, _)| entity != hidden));
    assert_eq!(sighted(&state)[0].0, near);
    assert_eq!(sighted(&state)[1].0, far);
}

fn put_player(state: &mut GameState, at: (i32, i32)) {
    let player = state.player;
    *state.world.get::<&mut Position>(player).unwrap() = Position { x: at.0, y: at.1 };
    see_everything(state);
}

/// A corridor along row 10 from x = 9 to 13.
fn corridor(state: &mut GameState) {
    for x in 9..=13 {
        state.map.set(x, 9, Tile::Wall);
        state.map.set(x, 11, Tile::Wall);
    }
}

#[test]
fn on_open_floor_a_goblin_bumps_and_beside_a_chasm_it_shoves() {
    let mut state = data_state();
    put_player(&mut state, (10, 10));
    let goblin = at_data(&mut state, "Goblin", (11, 10));
    assert_eq!(kind_of(&state, goblin), IntentKind::Strikes);
    assert_eq!(intent(&state, goblin).unwrap().verb, None);
    state.map.set(8, 10, Tile::Chasm);
    let shove = intent(&state, goblin).unwrap();
    assert_eq!(shove.kind, IntentKind::Technique);
    assert_eq!(shove.verb.as_deref(), Some("shoves"));
}

#[test]
fn with_your_back_to_a_wall_it_shoves_only_where_that_pays() {
    let mut state = data_state();
    put_player(&mut state, (2, 10));
    let goblin = at_data(&mut state, "Goblin", (3, 10));
    // Stopped two tiles off, alone: nothing spends the opening.
    assert_eq!(kind_of(&state, goblin), IntentKind::Strikes);
    // An ally beside the landing spends it.
    at_data(&mut state, "Goblin", (1, 9));
    assert_eq!(kind_of(&state, goblin), IntentKind::Technique);
    // Stopped where it stands, still beside you: a shove stuns.
    let mut state = data_state();
    put_player(&mut state, (1, 10));
    let goblin = at_data(&mut state, "Goblin", (2, 10));
    assert_eq!(kind_of(&state, goblin), IntentKind::Technique);
}

#[test]
fn a_player_in_a_corridor_is_shoved_out_unless_they_hold_a_ready_bow() {
    let mut state = data_state();
    corridor(&mut state);
    put_player(&mut state, (10, 10));
    let goblin = at_data(&mut state, "Goblin", (11, 10));
    assert_eq!(
        kind_of(&state, goblin),
        IntentKind::Strikes,
        "no one behind"
    );
    at_data(&mut state, "Goblin", (12, 10));
    let player = state.player;
    // The origin's kit may hold a bow: this foe has none.
    while let Some((launcher, _)) = crate::ammo::wielded_launcher(&state.world, player) {
        state.world.despawn(launcher).unwrap();
    }
    assert!(!ranged_foe(&state, player));
    assert_eq!(kind_of(&state, goblin), IntentKind::Technique);
    thing("bow")
        .item()
        .launcher(
            8,
            crate::entity::AmmoKind::Arrow,
            crate::entity::Stat::Agility,
        )
        .equipped_on(player, 3)
        .make(&mut state);
    let quiver = thing("quiver")
        .item()
        .quiver(crate::entity::AmmoKind::Arrow, 10)
        .equipped_on(player, 2)
        .make(&mut state);
    let arrow = thing("arrow")
        .item()
        .ammo(crate::entity::AmmoKind::Arrow)
        .make(&mut state);
    holding::stow(&mut state.world, quiver, arrow);
    assert!(ranged_foe(&state, player));
    assert_eq!(kind_of(&state, goblin), IntentKind::Strikes);
}

#[test]
fn a_shove_onto_a_tile_its_brutes_telegraph_covers_is_taken() {
    let mut state = data_state();
    put_player(&mut state, (10, 10));
    let goblin = at_data(&mut state, "Goblin", (11, 10));
    let brute = at_data(&mut state, "GoblinBrute", (13, 9));
    assert_eq!(kind_of(&state, goblin), IntentKind::Strikes);
    let technique = technique::known(&state.world, goblin)[0];
    let timed = crate::entity::Timed {
        start: state.now,
        duration: 1000,
    };
    state
        .spawn(
            Spawn::blueprint("Telegraph")
                .with(timed)
                .with(crate::entity::EffectTarget(brute))
                .with(Telegraph {
                    technique,
                    tiles: vec![(8, 10)],
                })
                .attached_to(brute),
        )
        .unwrap();
    assert_eq!(kind_of(&state, goblin), IntentKind::Technique);
}

/// A handed hostile under the mourner's rule.
fn mourner(state: &mut GameState, at: (i32, i32), range: i32) -> Entity {
    thing("mourner")
        .at(at.0, at.1)
        .health(8)
        .speed(100)
        .hostile()
        .hands()
        .with(crate::entity::Unwatched { range })
        .make(state)
}

/// A wall down x = 4 with a closed door at (4, 1): the player, at (1, 5),
/// cannot see the door's far side even once it stands open.
fn walled_off(state: &mut GameState) {
    put_player(state, (1, 5));
    for y in 0..state.map.height {
        state.map.set(4, y, Tile::Wall);
    }
    state.map.set(4, 1, Tile::Door);
    fov::update(state);
}

#[test]
fn a_mourner_in_view_does_not_move_and_says_why() {
    let mut state = bare_state();
    let mourner = mourner(&mut state, (4, 1), 10);
    fov::update(&mut state);
    assert_eq!(kind_of(&state, mourner), IntentKind::Watched);
    for _ in 0..10 {
        wait(&mut state);
    }
    assert_eq!(position(&state, mourner), Position { x: 4, y: 1 });
    let look = crate::lore::inspect(&state, (4, 1)).unwrap();
    assert!(
        look.lines
            .contains(&"It does not move while you watch it.".to_string())
    );
}

#[test]
fn a_mourner_behind_a_closed_door_opens_it_and_closes_in() {
    let mut state = bare_state();
    let mourner = mourner(&mut state, (6, 1), 10);
    walled_off(&mut state);
    assert!(!can_see_player(&state.sight(), mourner));
    let start = gap(&state, mourner, (1, 5));
    for _ in 0..6 {
        wait(&mut state);
    }
    assert_eq!(state.map.get(4, 1), Some(&Tile::DoorOpen));
    assert!(gap(&state, mourner, (1, 5)) < start);
}

#[test]
fn a_mourner_beyond_its_range_waits() {
    let mut state = bare_state();
    let mourner = mourner(&mut state, (6, 1), 3);
    walled_off(&mut state);
    assert_eq!(
        decide(&state, mourner),
        Command::from(Wait { actor: mourner })
    );
    for _ in 0..6 {
        wait(&mut state);
    }
    assert_eq!(position(&state, mourner), Position { x: 6, y: 1 });
    assert_eq!(state.map.get(4, 1), Some(&Tile::Door));
}

#[test]
fn smoke_between_a_mourner_and_you_lets_it_step() {
    let mut state = data_state();
    let mourner = mourner(&mut state, (6, 1), 10);
    fov::update(&mut state);
    assert_eq!(kind_of(&state, mourner), IntentKind::Watched);
    state
        .spawn(Spawn::blueprint("Smoke").with(Position { x: 3, y: 1 }))
        .unwrap();
    fov::update(&mut state);
    assert!(!can_see_player(&state.sight(), mourner));
    act(&mut state, mourner);
    assert!(gap(&state, mourner, (1, 1)) < 5);
}

#[test]
fn a_mourners_hunt_is_the_same_game_from_the_same_seed() {
    let run = || {
        let mut state = crate::state::tests::bare_state_seeded(7);
        let mourner = mourner(&mut state, (7, 2), 12);
        walled_off(&mut state);
        for _ in 0..12 {
            wait(&mut state);
        }
        (
            position(&state, mourner),
            position(&state, state.player),
            player_health(&state),
            state.now,
            state.map.get(4, 1).copied(),
        )
    };
    assert_eq!(run(), run());
}

/// One turn of `actor` as the scheduler plays it.
fn act(state: &mut GameState, actor: Entity) {
    let command = crate::time::next_command(state, actor);
    state.run(command);
}

/// A goblin with a nerve of the test's own, east of the player, hurt past
/// breaking.
fn shaken_goblin(state: &mut GameState) -> Entity {
    put_player(state, (6, 10));
    let goblin = at_data(state, "Goblin", (9, 10));
    let nerve = Morale {
        flee_below: 50,
        again_below: 20,
        calm: 300,
    };
    state.world.insert_one(goblin, nerve).unwrap();
    state.world.get::<&mut Health>(goblin).unwrap().max = 10;
    state.world.get::<&mut Health>(goblin).unwrap().current = 4;
    goblin
}

fn gap(state: &GameState, goblin: Entity, to: (i32, i32)) -> i32 {
    chebyshev(position(state, goblin), Position { x: to.0, y: to.1 })
}

#[test]
fn a_fleer_that_loses_sight_keeps_running_and_says_so() {
    let mut state = data_state();
    let goblin = shaken_goblin(&mut state);
    act(&mut state, goblin);
    assert!(state.world.satisfies::<&Fleeing>(goblin));
    assert_eq!(state.log.recent(1).next().unwrap(), "The goblin runs.");
    // A door shuts, grass closes in: it perceives no one now.
    crate::testkit::see_nothing(&mut state);
    let mut last = gap(&state, goblin, (6, 10));
    for _ in 0..3 {
        assert_eq!(kind_of(&state, goblin), IntentKind::Fleeing);
        act(&mut state, goblin);
        let now = gap(&state, goblin, (6, 10));
        assert!(now > last, "it never steps back toward where it saw you");
        last = now;
    }
}

#[test]
fn a_fleer_steadies_unseen_and_walks_back_to_its_quarry() {
    let mut state = data_state();
    let goblin = shaken_goblin(&mut state);
    act(&mut state, goblin);
    crate::testkit::see_nothing(&mut state);
    let calm = state.world.get::<&Morale>(goblin).unwrap().calm;
    state.now = state.now.after(calm - 1);
    act(&mut state, goblin);
    assert!(state.world.satisfies::<&Fleeing>(goblin), "not yet");
    state.now = state.now.after(1);
    act(&mut state, goblin);
    assert!(!state.world.satisfies::<&Fleeing>(goblin));
    assert!(state.world.satisfies::<&Steadied>(goblin));
    assert_eq!(kind_of(&state, goblin), IntentKind::Searching);
    // Hurt only to 40%, past `flee_below` but not past `again_below`.
    act(&mut state, goblin);
    assert!(!state.world.satisfies::<&Fleeing>(goblin));
}

#[test]
fn a_steadying_in_view_is_logged() {
    let mut state = data_state();
    let goblin = shaken_goblin(&mut state);
    act(&mut state, goblin);
    state.run(Command::Steady(goblin));
    assert_eq!(state.log.recent(1).next().unwrap(), "The goblin steadies.");
}

#[test]
fn being_seen_restamps_the_chase() {
    let mut state = data_state();
    let goblin = shaken_goblin(&mut state);
    act(&mut state, goblin);
    state.now = state.now.after(100);
    see_everything(&mut state);
    act(&mut state, goblin);
    assert_eq!(
        state.world.get::<&Fleeing>(goblin).unwrap().chased,
        state.now
    );
}

#[test]
fn a_steadied_goblin_breaks_again_only_below_again_below() {
    let mut state = data_state();
    let goblin = shaken_goblin(&mut state);
    act(&mut state, goblin);
    crate::testkit::see_nothing(&mut state);
    state.now = state.now.after(300);
    act(&mut state, goblin);
    assert!(state.world.satisfies::<&Steadied>(goblin));
    see_everything(&mut state);
    act(&mut state, goblin);
    assert!(
        !state.world.satisfies::<&Fleeing>(goblin),
        "4 of 10 is not below 20%"
    );
    state.world.get::<&mut Health>(goblin).unwrap().current = 1;
    act(&mut state, goblin);
    assert!(state.world.satisfies::<&Fleeing>(goblin));
}

/// A shaken goblin in the west edge of the open floor, the player `gap`
/// tiles from it.
fn cornered_goblin(state: &mut GameState, gap: i32) -> Entity {
    put_player(state, (1 + gap, 10));
    let goblin = at_data(state, "Goblin", (1, 10));
    state.world.get::<&mut Health>(goblin).unwrap().current = 1;
    goblin
}

fn desperate_in_the_odds(state: &GameState, goblin: Entity) -> bool {
    let strike = crate::combat::strike(&state.world, state.blueprints.skills(), goblin).unwrap();
    let (_, reasons) = crate::combat::odds_explained(state, &strike, goblin, state.player);
    reasons.iter().any(|r| r.what == "desperate" && r.bp > 0)
}

#[test]
fn a_cornered_fleer_turns_on_the_enemy_at_its_elbow() {
    let mut state = data_state();
    let goblin = cornered_goblin(&mut state, 1);
    assert!(!desperate_in_the_odds(&state, goblin));
    // Forecast before it acts: it fights, it does not flee.
    assert_ne!(kind_of(&state, goblin), IntentKind::Fleeing);
    act(&mut state, goblin);
    assert!(!state.world.satisfies::<&Fleeing>(goblin));
    assert!(state.world.satisfies::<&Steadied>(goblin));
    assert!(desperate_in_the_odds(&state, goblin));
    assert!(
        state
            .log
            .recent(8)
            .any(|line| line == "The goblin turns on you."),
        "{:?}",
        state.log.recent(8).collect::<Vec<_>>()
    );
}

/// The shaken goblin of `shaken_goblin`, with the player moved far off to
/// the west so there is room for kin between them.
fn far_shaken_goblin(state: &mut GameState) -> Entity {
    let goblin = shaken_goblin(state);
    put_player(state, (2, 10));
    goblin
}

fn toward(state: &GameState, goblin: Entity) -> Option<(i32, i32)> {
    state.world.get::<&Fleeing>(goblin).unwrap().toward
}

#[test]
fn a_fleer_runs_to_its_kin_and_on_arrival_the_kin_hunt_the_quarry() {
    let mut state = data_state();
    let goblin = far_shaken_goblin(&mut state);
    let ally = at_data(&mut state, "Goblin", (14, 10));
    state.world.insert_one(ally, Roams).unwrap();
    state
        .world
        .insert_one(ally, Route { to: (30, 10) })
        .unwrap();
    assert_eq!(kind_of(&state, goblin), IntentKind::Rallying);
    act(&mut state, goblin);
    assert_eq!(toward(&state, goblin), Some((14, 10)));
    for _ in 0..8 {
        if !state.world.satisfies::<&Fleeing>(goblin) {
            break;
        }
        if gap(&state, goblin, (14, 10)) > 2 {
            assert_eq!(kind_of(&state, goblin), IntentKind::Rallying);
        }
        act(&mut state, goblin);
    }
    assert!(!state.world.satisfies::<&Fleeing>(goblin), "it arrived");
    assert!(state.world.satisfies::<&Steadied>(goblin));
    // Within 2 when it rallied; steadied, it set off back for its quarry in the same act.
    assert!(gap(&state, goblin, (14, 10)) <= 3);
    let quarry = state.world.get::<&Quarry>(ally).map(|q| q.at);
    assert_eq!(quarry, Ok((2, 10)), "the ally is handed the quarry");
    assert_ne!(
        kind_of(&state, ally),
        IntentKind::OnRound,
        "it leaves its route"
    );
}

#[test]
fn a_dozer_the_alarm_wakes_is_handed_the_quarry() {
    let mut state = data_state();
    let goblin = far_shaken_goblin(&mut state);
    *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 12, y: 10 };
    let sleeper = at_data(&mut state, "Goblin", (14, 10));
    state.world.insert_one(sleeper, Dozing).unwrap();
    state
        .world
        .insert_one(
            goblin,
            Fleeing {
                chased: state.now,
                toward: None,
            },
        )
        .unwrap();
    state.run(Command::Rally(goblin));
    assert!(!state.world.satisfies::<&Dozing>(sleeper), "it woke");
    assert_eq!(
        state.world.get::<&Quarry>(sleeper).map(|q| q.at),
        Ok((2, 10))
    );
}

#[test]
fn a_dead_a_fleeing_and_a_hunting_ally_are_not_handed_the_quarry() {
    let mut state = data_state();
    let goblin = far_shaken_goblin(&mut state);
    *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 12, y: 10 };
    let dead = at_data(&mut state, "Goblin", (13, 10));
    state.world.insert_one(dead, Dead).unwrap();
    let fleer = at_data(&mut state, "Goblin", (14, 10));
    let flight = Fleeing {
        chased: state.now,
        toward: None,
    };
    state.world.insert_one(fleer, flight).unwrap();
    let hunter = at_data(&mut state, "Goblin", (15, 10));
    state
        .world
        .insert_one(hunter, Quarry { at: (30, 10) })
        .unwrap();
    let flight = Fleeing {
        chased: state.now,
        toward: None,
    };
    state.world.insert_one(goblin, flight).unwrap();
    state.run(Command::Rally(goblin));
    assert!(!state.world.satisfies::<&Quarry>(dead));
    assert!(!state.world.satisfies::<&Quarry>(fleer));
    assert_eq!(
        state.world.get::<&Quarry>(hunter).map(|q| q.at),
        Ok((30, 10)),
        "its own quarry stands"
    );
}

#[test]
fn kin_beyond_the_threat_are_not_run_to_and_with_none_it_flees_plainly() {
    let mut state = data_state();
    let goblin = shaken_goblin(&mut state);
    // The player stands 3 tiles off; this one is 7 from the fleer.
    at_data(&mut state, "Goblin", (16, 10));
    act(&mut state, goblin);
    assert_eq!(toward(&state, goblin), None);
    assert_eq!(kind_of(&state, goblin), IntentKind::Fleeing);
    // One that does not rally never picks, kin near or not.
    let mut state = data_state();
    let goblin = shaken_goblin(&mut state);
    at_data(&mut state, "Goblin", (11, 10));
    state.world.remove_one::<Rallies>(goblin).unwrap();
    act(&mut state, goblin);
    assert_eq!(toward(&state, goblin), None);
}

#[test]
fn a_fleer_never_rallies_by_a_step_that_ends_beside_an_enemy() {
    let mut state = data_state();
    let goblin = far_shaken_goblin(&mut state);
    at_data(&mut state, "Goblin", (14, 10));
    let now = state.now;
    let flight = Fleeing {
        chased: now,
        toward: Some((14, 10)),
    };
    state.world.insert_one(goblin, flight).unwrap();
    assert_eq!(kind_of(&state, goblin), IntentKind::Rallying);
    // The player stands by the way: the step toward the kin would end beside them.
    put_player(&mut state, (10, 11));
    assert_eq!(kind_of(&state, goblin), IntentKind::Fleeing);
}

#[test]
fn the_same_state_picks_the_same_kin() {
    let pick = || {
        let mut state = data_state();
        let goblin = far_shaken_goblin(&mut state);
        at_data(&mut state, "Goblin", (14, 12));
        at_data(&mut state, "Goblin", (14, 8));
        act(&mut state, goblin);
        toward(&state, goblin)
    };
    assert!(pick().is_some());
    assert_eq!(pick(), pick());
}

#[test]
fn a_dozer_wakes_for_a_fleeing_ally_within_its_hearing() {
    let mut state = data_state();
    let goblin = far_shaken_goblin(&mut state);
    let sleeper = at_data(&mut state, "Goblin", (12, 10));
    act(&mut state, goblin);
    // It dozes off after the first sighting's alarm, so only the flight can stir it.
    state.world.insert_one(sleeper, Dozing).unwrap();
    assert!(state.world.satisfies::<&Fleeing>(goblin));
    let hears = state
        .world
        .get::<&crate::entity::Sleeps>(sleeper)
        .unwrap()
        .hears;
    assert!(gap(&state, goblin, (12, 10)) <= hears);
    assert!(crate::sleep::stir(&state, sleeper).is_some());
}

#[test]
fn a_fleer_with_a_way_out_keeps_running_and_one_cornered_with_no_one_at_its_elbow_waits() {
    let mut state = data_state();
    let goblin = shaken_goblin(&mut state);
    act(&mut state, goblin);
    assert!(state.world.satisfies::<&Fleeing>(goblin));
    assert!(!desperate_in_the_odds(&state, goblin));

    let mut state = data_state();
    let goblin = cornered_goblin(&mut state, 2);
    let there = position(&state, goblin);
    act(&mut state, goblin);
    assert!(state.world.satisfies::<&Fleeing>(goblin));
    assert_eq!(position(&state, goblin), there);
    assert_eq!(kind_of(&state, goblin), IntentKind::Waiting);
}

/// A wall down x = 10 with one closed door at (10, 5).
fn wall_with_a_door(state: &mut GameState) {
    for y in 1..19 {
        state.map.set(10, y, Tile::Wall);
    }
    state.map.set(10, 5, Tile::Door);
}

fn handless(state: &mut GameState, at: (i32, i32)) -> Entity {
    thing("rat").at(at.0, at.1).health(5).hostile().make(state)
}

fn handed(state: &mut GameState, at: (i32, i32)) -> Entity {
    thing("goblin")
        .at(at.0, at.1)
        .health(5)
        .hostile()
        .hands()
        .make(state)
}

#[test]
fn a_handless_hunter_forgets_a_quarry_behind_a_closed_door_and_a_handed_one_opens_it() {
    let mut state = bare_state();
    wall_with_a_door(&mut state);
    let rat = handless(&mut state, (11, 5));
    let goblin = handed(&mut state, (11, 6));
    crate::testkit::see_nothing(&mut state);
    for creature in [rat, goblin] {
        state
            .world
            .insert_one(creature, Quarry { at: (3, 5) })
            .unwrap();
    }
    assert_eq!(
        notice(&state, rat),
        Some(Command::Notice {
            actor: rat,
            at: None
        }),
        "no way on: it forgets"
    );
    assert_eq!(notice(&state, goblin), None);
    assert_eq!(
        decide(&state, goblin),
        Command::from(Move {
            actor: goblin,
            dir: Dir::NW
        })
    );
}

#[test]
fn a_roamers_route_never_crosses_a_closed_door_unless_it_has_hands() {
    let mut state = bare_state();
    wall_with_a_door(&mut state);
    let rat = handless(&mut state, (12, 5));
    let goblin = handed(&mut state, (12, 5));
    state.world.insert_one(rat, Roams).unwrap();
    let Some(Command::SetRoute { to, .. }) = route(&state, rat) else {
        panic!("it sets off");
    };
    assert!(to.0 > 10, "stays on its side");
    assert!(path_step(&state, rat, Position { x: 11, y: 5 }, (3, 5)).is_none());
    assert!(path_step(&state, goblin, Position { x: 11, y: 5 }, (3, 5)).is_some());
}

#[test]
fn a_fleer_runs_through_an_open_door_but_not_a_closed_one_without_hands() {
    let mut state = bare_state();
    wall_with_a_door(&mut state);
    let rat = handless(&mut state, (11, 5));
    let from = Position { x: 11, y: 5 };
    let threat = Position { x: 12, y: 5 };
    assert_eq!(step_away(&state, rat, from, threat), None);
    state.map.set(10, 5, Tile::DoorOpen);
    assert_eq!(step_away(&state, rat, from, threat), Some(Dir::W));
}

#[test]
fn a_goblin_about_to_open_a_door_says_so() {
    let mut state = bare_state();
    wall_with_a_door(&mut state);
    *state.world.get::<&mut Position>(state.player).unwrap() = Position { x: 9, y: 5 };
    let goblin = handed(&mut state, (11, 5));
    see_everything(&mut state);
    assert_eq!(kind_of(&state, goblin), IntentKind::OpensDoor);
    state.map.set(10, 5, Tile::DoorOpen);
    assert_eq!(kind_of(&state, goblin), IntentKind::Closing);
}

/// The door at (10, 5), the player at (9, 5) beside it, a data goblin at
/// (11, 5) beside it on the other side; the door hides each from the other.
fn doorway() -> (GameState, Entity) {
    let mut state = data_state();
    wall_with_a_door(&mut state);
    *state.world.get::<&mut Position>(state.player).unwrap() = Position { x: 9, y: 5 };
    let goblin = at_data(&mut state, "Goblin", (11, 5));
    crate::testkit::hide(&mut state, (11, 5));
    (state, goblin)
}

fn reeling(state: &GameState, who: Entity) -> bool {
    !crate::effect::openings(&state.world, who, state.now).is_empty()
}

#[test]
fn a_goblin_opening_onto_the_player_waiting_beside_the_door_is_caught() {
    let (mut state, goblin) = doorway();
    state.run(Command::from(Move {
        actor: goblin,
        dir: Dir::W,
    }));
    assert_eq!(state.map.get(10, 5), Some(&Tile::DoorOpen));
    assert!(reeling(&state, goblin));
    assert!(!reeling(&state, state.player));
}

#[test]
fn the_player_opening_onto_an_awake_goblin_is_caught_and_a_lunge_spends_it() {
    let (mut state, goblin) = doorway();
    let player = state.player;
    state.run(Command::from(Move {
        actor: player,
        dir: Dir::E,
    }));
    assert!(reeling(&state, player));
    assert!(
        state
            .log
            .recent(10)
            .any(|line| line == "You are caught in the doorway.")
    );
    assert!(!reeling(&state, goblin));
    // It is the opening every other one is: a spender ends it.
    let spent = crate::effect::openings(&state.world, player, state.now);
    assert_eq!(spent.len(), 1);
}

#[test]
fn a_dozer_beside_the_door_or_an_enemy_already_seen_is_no_ambush() {
    let (mut state, goblin) = doorway();
    state.world.insert_one(goblin, Dozing).unwrap();
    let player = state.player;
    state.run(Command::from(Move {
        actor: player,
        dir: Dir::E,
    }));
    assert!(!reeling(&state, player), "a dozer does not count");

    let (mut state, goblin) = doorway();
    state.memory.visible.set(11, 5, true);
    state.memory.los.set(11, 5, true);
    let player = state.player;
    state.run(Command::from(Move {
        actor: player,
        dir: Dir::E,
    }));
    assert!(!reeling(&state, player), "seen already");
    state.map.set(10, 5, Tile::Door);
    state.run(Command::from(Move {
        actor: goblin,
        dir: Dir::W,
    }));
    assert!(
        !reeling(&state, goblin),
        "it sees you through the open side"
    );
}

#[test]
fn the_player_still_opens_doors() {
    let state = bare_state();
    assert!(opens_doors(&state.world, state.player));
}

/// A goblin that holds the ground within `radius` of `home`, standing at `at`.
fn holder(at: (i32, i32), home: (i32, i32), radius: i32) -> (GameState, Entity) {
    let (mut state, goblin) = with_goblin(Position { x: at.0, y: at.1 });
    state.give(goblin, crate::entity::Holds { radius });
    state.give(
        goblin,
        crate::entity::Home {
            x: home.0,
            y: home.1,
        },
    );
    (state, goblin)
}

#[test]
fn a_holder_stops_chasing_at_its_radius_and_walks_home() {
    let (mut state, goblin) = holder((4, 1), (5, 1), 2);
    thing_moves(&mut state, (7, 1));
    see_everything(&mut state);
    assert_eq!(kind_of(&state, goblin), IntentKind::Closing);
    state.run(notice(&state, goblin).unwrap());
    assert!(state.world.satisfies::<&Quarry>(goblin));
    // The chase has led it to the edge of its ground and the player stands
    // beyond: the foe is absent and the memory of it goes.
    *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 7, y: 1 };
    thing_moves(&mut state, (9, 1));
    see_everything(&mut state);
    assert_eq!(
        notice(&state, goblin),
        Some(Command::Notice {
            actor: goblin,
            at: None
        })
    );
    state.run(notice(&state, goblin).unwrap());
    assert_eq!(kind_of(&state, goblin), IntentKind::Returning);
    assert_eq!(
        decide(&state, goblin),
        Command::from(Move {
            actor: goblin,
            dir: Dir::W
        })
    );
    // Home at last, it waits.
    *state.world.get::<&mut Position>(goblin).unwrap() = Position { x: 5, y: 1 };
    assert_eq!(
        decide(&state, goblin),
        Command::from(Wait { actor: goblin })
    );
}

#[test]
fn a_holder_with_you_inside_its_ground_bumps_as_before() {
    let (mut state, goblin) = holder((2, 2), (3, 3), 3);
    let player = state.player;
    sure_hits(&mut state, player);
    assert_eq!(
        decide(&state, goblin),
        Command::from(Move {
            actor: goblin,
            dir: Dir::NW
        })
    );
}

/// Darkness (docs/plans/darkness.md, ADR 0041): the data player with no light in a long
/// dark hall, the room's interior wall gone, so only distance and light decide.
fn dark_hall() -> GameState {
    let mut state = data_state();
    for y in 3..6 {
        state.map.set(8, y, Tile::Floor);
    }
    for (item, _) in crate::equipment::equipped(&state.world, state.player) {
        let _ = state.world.remove_one::<crate::entity::Light>(item);
    }
    fov::update(&mut state);
    state
}

fn eyes_of(state: &GameState, who: Entity) -> crate::entity::Eyes {
    *state.world.get::<&crate::entity::Eyes>(who).unwrap()
}

fn put(state: &mut GameState, who: Entity, x: i32) {
    *state.world.get::<&mut Position>(who).unwrap() = Position { x, y: 1 };
    fov::update(state);
}

#[test]
fn in_the_dark_a_goblin_sees_the_player_who_does_not_see_it() {
    let mut state = dark_hall();
    let goblin = state
        .spawn(Spawn::blueprint("Goblin").with(Position { x: 1, y: 1 }))
        .unwrap();
    let (mine, its) = (eyes_of(&state, state.player), eyes_of(&state, goblin));
    assert!(its.dark > mine.dark, "the content's premise");
    put(&mut state, goblin, 1 + its.dark);
    assert!(can_see_player(&state.sight(), goblin));
    assert!(!in_view(&state.sight(), goblin));
    put(&mut state, goblin, 2 + its.dark);
    assert!(!can_see_player(&state.sight(), goblin));
}

#[test]
fn from_the_dark_the_player_sees_a_torch_bearer_that_does_not_see_them() {
    let mut state = dark_hall();
    let scout = state
        .spawn(Spawn::blueprint("GoblinScout").with(Position { x: 1, y: 1 }))
        .unwrap();
    let mine = eyes_of(&state, state.player);
    // Beyond its torch's pool: the player stands in the dark.
    let reach = crate::fov::held_light(&state.world, scout).unwrap().radius;
    let x = 2 + reach.max(eyes_of(&state, scout).dark);
    assert!(x - 1 <= mine.far, "within the player's far sight");
    put(&mut state, scout, x);
    assert!(
        state.memory.lit.get(x, 1) == Some(&true),
        "its torch lights it"
    );
    assert!(in_view(&state.sight(), scout));
    assert!(!can_see_player(&state.sight(), scout));
}

#[test]
fn a_lit_player_is_made_out_within_clear_and_not_beyond() {
    let mut state = dark_hall();
    let goblin = state
        .spawn(Spawn::blueprint("Goblin").with(Position { x: 1, y: 1 }))
        .unwrap();
    state.lit_everywhere = true;
    let its = eyes_of(&state, goblin);
    put(&mut state, goblin, 1 + its.clear);
    assert!(can_see_player(&state.sight(), goblin));
    put(&mut state, goblin, 2 + its.clear);
    assert!(!can_see_player(&state.sight(), goblin));
}

#[test]
fn out_of_line_nobody_sees_anybody_lit_or_near() {
    let mut state = dark_hall();
    let goblin = state
        .spawn(Spawn::blueprint("Goblin").with(Position { x: 3, y: 1 }))
        .unwrap();
    state.lit_everywhere = true;
    state.map.set(2, 1, Tile::Door);
    fov::update(&mut state);
    assert!(!can_see_player(&state.sight(), goblin));
    assert!(!in_view(&state.sight(), goblin));
}

#[test]
fn two_creatures_in_line_see_each_other_by_dark_sight() {
    let mut state = dark_hall();
    let wolf = wolf(&mut state, (2, 1));
    let goblin = state
        .spawn(Spawn::blueprint("Goblin").with(Position { x: 4, y: 1 }))
        .unwrap();
    fov::update(&mut state);
    let (me, at) = (Position { x: 4, y: 1 }, Position { x: 2, y: 1 });
    assert!(perceives(&state.sight(), goblin, me, wolf, at));
    let far = Position {
        x: 5 + eyes_of(&state, goblin).dark,
        y: 1,
    };
    *state.world.get::<&mut Position>(goblin).unwrap() = far;
    fov::update(&mut state);
    assert!(
        !perceives(&state.sight(), goblin, far, wolf, at),
        "unlit, too far"
    );
}

#[test]
fn with_no_light_the_player_sees_only_their_dark_sight_and_lit_tiles() {
    let state = dark_hall();
    let dark = eyes_of(&state, state.player).dark;
    let shown = |x: i32| state.memory.visible.get(x, 1) == Some(&true);
    assert!(shown(1 + dark));
    assert!(!shown(2 + dark));
    assert_eq!(
        state.memory.lit,
        Grid::new(state.map.width, state.map.height, false),
        "no light anywhere"
    );
}

#[test]
fn the_duelists_talisman_lights_steady_and_white_with_the_off_hand_free() {
    let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
    let mut state = GameState::new_as(7, data, Some("Duelist")).unwrap();
    let (light, steady) = crate::fov::held(&state.world, state.player).expect("a light");
    assert!(steady, "no flame: it never flickers");
    let crate::Rgb(r, g, b) = light.tint;
    assert!(
        r >= g && g >= b,
        "warm-to-neutral, never blue: {:?}",
        light.tint
    );
    assert!(b >= 180, "white, not orange: {:?}", light.tint);
    let hands_free = crate::equipment::equipped(&state.world, state.player)
        .into_iter()
        .filter(|(item, _)| state.world.satisfies::<&crate::entity::Light>(*item))
        .all(|(item, _)| {
            state
                .world
                .get::<&crate::entity::Equippable>(item)
                .unwrap()
                .part
                != crate::entity::PartKind::Hand
        });
    assert!(hands_free, "the light is worn, not held");
    fov::update(&mut state);
    let at = *state.world.get::<&Position>(state.player).unwrap();
    assert!(state.memory.lit.get(at.x, at.y) == Some(&true));
}

#[test]
fn a_save_keeps_the_line_and_the_lit_tiles() {
    let mut state = dark_hall();
    state
        .spawn(Spawn::blueprint("GoblinScout").with(Position { x: 6, y: 1 }))
        .unwrap();
    fov::update(&mut state);
    let text = crate::save::to_ron(&state).unwrap();
    let loaded = crate::save::from_ron(&text, state.blueprints.clone()).unwrap();
    assert!(loaded.memory.los == state.memory.los);
    assert!(loaded.memory.lit == state.memory.lit);
}

/// A lit player in the dark hall and `who` spawned at `x`, between `clear`
/// and `far` of them: a creature glimpses a light it cannot make out.
fn glimpser(state: &mut GameState, blueprint: &str, x: i32) -> Entity {
    let who = state
        .spawn(Spawn::blueprint(blueprint).with(Position { x: 1, y: 1 }))
        .unwrap();
    state.lit_everywhere = true;
    put(state, who, x);
    who
}

fn moves(state: &GameState, who: Entity, dir: Dir) -> bool {
    decide(state, who) == Command::from(Move { actor: who, dir })
}

#[test]
fn a_goblin_beyond_clear_walks_to_a_lit_player_and_wakes_no_one() {
    let mut state = dark_hall();
    let goblin = glimpser(&mut state, "Goblin", 13);
    let its = eyes_of(&state, goblin);
    assert!(13 - 1 > its.clear && 13 - 1 <= its.far);
    assert!(!can_see_player(&state.sight(), goblin));
    assert!(moves(&state, goblin, Dir::W));
    assert_eq!(notice(&state, goblin), None, "no quarry, so no alarm");
    assert_eq!(intent(&state, goblin).unwrap().kind, IntentKind::Looking);
}

#[test]
fn a_goblin_does_not_go_while_a_lit_scout_of_its_side_is_on_the_floor() {
    let mut state = dark_hall();
    let goblin = glimpser(&mut state, "Goblin", 13);
    let scout = state
        .spawn(Spawn::blueprint("GoblinScout").with(Position { x: 1, y: 1 }))
        .unwrap();
    put(&mut state, scout, 18);
    assert!(!moves(&state, goblin, Dir::W));
}

#[test]
fn within_clear_a_goblin_perceives_the_player_whatever_its_kin_carry() {
    let mut state = dark_hall();
    let goblin = glimpser(&mut state, "Goblin", 1 + 11);
    let scout = state
        .spawn(Spawn::blueprint("GoblinScout").with(Position { x: 1, y: 1 }))
        .unwrap();
    put(&mut state, scout, 18);
    assert!(can_see_player(&state.sight(), goblin));
    assert!(moves(&state, goblin, Dir::W));
}

#[test]
fn a_rat_keeps_from_a_light() {
    let mut state = dark_hall();
    let rat = glimpser(&mut state, "Rat", 13);
    assert_eq!(intent(&state, rat).unwrap().kind, IntentKind::Shunning);
    let Command::Move(Move { dir, .. }, _) = decide(&state, rat) else {
        panic!("it steps");
    };
    assert!(dir.delta().0 > 0, "away from the light, not toward it");
}

#[test]
fn at_most_glimpse_at_once_go_to_look() {
    let mut state = dark_hall();
    let all: Vec<Entity> = (13..16)
        .map(|x| glimpser(&mut state, "Goblin", x))
        .collect();
    // Asked of who goes, not whose step is free: they queue in the hall.
    let going = all
        .iter()
        .filter(|&&who| super::glimpse::goes(&state, who))
        .count();
    assert_eq!(going, super::glimpse::GLIMPSE_AT_ONCE);
}

#[test]
fn a_holder_struck_from_beyond_its_ground_does_not_leave_it() {
    let (mut state, goblin) = holder((8, 1), (8, 1), 2);
    see_everything(&mut state);
    state.world.get::<&mut Health>(goblin).unwrap().current -= 1;
    assert_eq!(
        decide(&state, goblin),
        Command::from(Wait { actor: goblin })
    );
    assert_eq!(notice(&state, goblin), None);
}
