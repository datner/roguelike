use std::time::{Duration, Instant};

use eframe::egui::{self, Event};

use super::*;
use crate::sound::player::tests::Recording;
use crate::testing::{mode, now, past_scene, setup, type_text, window};

#[test]
fn a_named_character_starts_straight_away_and_moves() {
    let mut app = past_scene(App::new(setup("moves"), Some("hero".into())));
    let before = now(&app);
    app.update(&[Press::Char('.')], Instant::now());
    assert!(now(&app) > before);
}

#[test]
fn quitting_saves_and_returns_to_the_menu() {
    let setup = setup("quits");
    let saves = setup.saves_dir.clone();
    let mut app = past_scene(App::new(setup, Some("hero".into())));
    app.update(&[Press::Char('q')], Instant::now());
    assert!(app.game().is_none());
    assert_eq!(front::saves::list(&saves).unwrap(), ["hero"]);
    // Esc on the menu closes the window.
    assert_eq!(app.update(&[Press::Esc], Instant::now()), Flow::Exit);
}

#[test]
fn auto_explore_steps_on_its_clock_and_any_key_stops_it() {
    let mut app = past_scene(App::new(setup("explores"), Some("hero".into())));
    let start = Instant::now();
    app.update(&[Press::Char('x')], start);
    let before = now(&app);
    app.update(&[], start);
    assert_eq!(now(&app), before, "not due yet");
    app.update(&[], start + AUTO_STEP_DELAY);
    assert!(now(&app) > before, "a step was taken");
    let stepped = now(&app);
    app.update(&[Press::Char('z')], start + AUTO_STEP_DELAY * 2);
    assert_eq!(now(&app), stepped, "an unmapped key only stops the run");
    assert!(app.game().unwrap().session.auto().is_none());
}

#[test]
fn a_shot_plays_its_flight_until_a_key_finishes_it() {
    let mut app = past_scene(App::new(setup("fx"), Some("hero".into())));
    let now = Instant::now();
    let aim_and_shoot = [
        Press::Char('f'),
        Press::Right,
        Press::Right,
        Press::Right,
        Press::Enter,
    ];
    app.update(&aim_and_shoot, now);
    assert!(app.effects.update(now), "the arrow is in flight");
    app.update(&[Press::Char('z')], now);
    assert!(!app.effects.update(now), "a key finished it");
}

fn listening() -> (App, Recording) {
    let device = Recording::default();
    let mut app = past_scene(App::new(setup("sound"), Some("hero".into())));
    app.set_sound(Player::new(
        Box::new(device.clone()),
        vec![Duration::from_secs(1); crate::sound::Cue::ALL.len()],
    ));
    (app, device)
}

/// Walks until a turn passes: the first of the four directions that is open.
fn walk(app: &mut App, now: Instant) {
    let before = crate::testing::now(app);
    for press in [Press::Right, Press::Left, Press::Down, Press::Up] {
        app.update(&[press], now);
        if crate::testing::now(app) != before {
            return;
        }
    }
    panic!("no direction open");
}

#[test]
fn a_new_window_opens_no_device_and_a_step_sounds_through_a_recording_one() {
    assert!(
        !past_scene(App::new(setup("nodevice"), Some("hero".into())))
            .sound
            .is_open()
    );
    let (mut app, device) = listening();
    let now = Instant::now();
    walk(&mut app, now);
    app.update(&[], now + Duration::from_secs(1));
    assert!(!device.played().is_empty(), "the step was heard");
}

#[test]
fn f4_mutes_and_unmutes_without_taking_a_turn() {
    let (mut app, device) = listening();
    let before = now(&app);
    app.update(&[Press::F4], Instant::now());
    assert!(app.sound.muted());
    assert_eq!(now(&app), before);
    let at = Instant::now();
    walk(&mut app, at);
    app.update(&[], at + Duration::from_secs(1));
    assert!(device.played().is_empty(), "muted: none");
    app.update(&[Press::F4], at);
    assert!(!app.sound.muted());
}

#[test]
fn f2_switches_sprites_without_taking_a_turn() {
    let mut app = past_scene(App::new(setup("sprites"), Some("hero".into())));
    let before = now(&app);
    app.update(&[Press::F2], Instant::now());
    assert!(app.sprites);
    assert_eq!(now(&app), before);
    app.update(&[Press::F2], Instant::now());
    assert!(!app.sprites);
}

#[test]
fn the_window_plays_from_typed_keys() {
    let mut harness = window("window");
    let before = now(harness.state());
    type_text(&mut harness, ".");
    assert!(now(harness.state()) > before);
}

#[test]
fn shift_tab_goes_back_a_tab_and_never_focuses_a_row() {
    let mut harness = window("back-tab");
    type_text(&mut harness, "i");
    for _ in 0..2 {
        crate::testing::press_key_with(&mut harness, egui::Key::Tab, egui::Modifiers::SHIFT);
    }
    let front::session::Mode::Overlay(panel) = harness.state().game().unwrap().session.mode()
    else {
        panic!("the panel is open");
    };
    assert_eq!(panel.tab(), front::overlay::Tab::Skills);
    assert_eq!(harness.ctx.memory(|m| m.focused()), None);
}

#[test]
fn every_mode_draws_over_the_map() {
    let mut harness = window("modes");
    for (open, shown) in [
        ("i", "Overlay"),
        ("q", "Play"),
        ("e", "Overlay"),
        ("q", "Play"),
        ("S", "Overlay"),
        ("q", "Play"),
        (";", "Look"),
        ("q", "Play"),
        ("a", "ChooseTechnique"),
        ("q", "Play"),
        ("f", "Aim"),
    ] {
        type_text(&mut harness, open);
        assert!(
            mode(&harness).starts_with(shown),
            "{open}: {}",
            mode(&harness)
        );
    }
}

#[test]
fn a_hedge_mage_opens_the_spell_list() {
    let mut harness = crate::testing::window_as("spells", "HedgeMage");
    type_text(&mut harness, "c");
    assert!(
        mode(&harness).starts_with("ChooseSpell"),
        "{}",
        mode(&harness)
    );
}

#[test]
fn hovering_the_map_moves_the_aim_cursor_and_a_click_shoots() {
    let mut harness = window("pointer");
    type_text(&mut harness, "f");
    let before = now(harness.state());
    // Where the map and the hero are is the content's business, so this assumes neither:
    // the map is somewhere around the middle of the window, so try the tiles around that
    // point. A tile the shot can't reach (a wall, out of sight) is refused and leaves the
    // aim up; the first one that fires proves hover and click reach the aim.
    let middle = egui::pos2((1360.0 - SIDE_WIDTH) / 2.0, 300.0);
    let tile = crate::map_view::TILE;
    let mut fired = false;
    'tiles: for dy in -4i32..=4 {
        for dx in -6i32..=6 {
            let at = middle + egui::vec2(dx as f32 * tile.x, dy as f32 * tile.y);
            harness.hover_at(at);
            harness.run();
            assert!(
                mode(&harness).starts_with("Aim"),
                "hovering keeps the aim up: {}",
                mode(&harness)
            );
            for pressed in [true, false] {
                harness.event(Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            harness.run();
            if now(harness.state()) > before {
                fired = true;
                break 'tiles;
            }
        }
    }
    assert!(fired, "a click on some tile near the middle fired");
    assert!(mode(&harness).starts_with("Play"));
}

#[test]
fn time_played_adds_up_frames_and_caps_an_idle_gap() {
    let setup = setup("plays");
    let saves = setup.saves_dir.clone();
    let mut app = past_scene(App::new(setup, Some("hero".into())));
    let start = Instant::now();
    app.update(&[], start);
    app.update(&[], start + std::time::Duration::from_secs(10));
    // Away from the window for an hour: counts as `IDLE`.
    app.update(&[], start + std::time::Duration::from_secs(3610));
    assert_eq!(app.played, std::time::Duration::from_secs(10) + IDLE);
    app.update(
        &[Press::Char('q')],
        start + std::time::Duration::from_secs(3610),
    );
    let text = std::fs::read_to_string(saves.join("playtime.csv")).unwrap();
    assert!(text.ends_with("hero,0,40\n"), "{text}");
}

/// ADR 0031's line: a full map view must stay under 8 ms a frame in a release
/// build (`cargo test --release -p gui frame_time -- --ignored --nocapture`).
/// The window is the harness's, 1360 × 920, a whole floor's pool in view; each
/// frame the clock moves, so the light flickers and nothing is cached.
#[test]
#[ignore = "timing: run in release through the command above"]
fn a_full_map_view_draws_in_under_eight_milliseconds() {
    use crate::testing::set_clock;
    use std::time::Duration;

    let mut harness = window("frame-time");
    type_text(&mut harness, &format!("kk{}k>", "l".repeat(22)));
    let start = harness.state().started;
    let frames = 100;
    let begun = Instant::now();
    for k in 0..frames {
        set_clock(Some(start + Duration::from_millis(33) * k));
        harness.step();
    }
    let each = begun.elapsed() / frames;
    set_clock(None);
    eprintln!("frame time: {each:?} over {frames} frames");
    assert!(each < Duration::from_millis(8), "{each:?} a frame");
}

/// The map as `show` composes it `after` the hero steps north (motion off
/// when `still`): the layers, the grid with what slides, and how far the view
/// is pushed.
fn frame_after_a_step(
    still: bool,
    after: std::time::Duration,
) -> (game::Layers, crate::fx::Placed, egui::Vec2) {
    let mut app = past_scene(App::new(setup("slides"), Some("hero".into())));
    app.effects.still = still;
    let start = Instant::now();
    app.update(&[Press::Char('k')], start);
    let layout = Layout::new(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(1000.0, 700.0),
    ));
    let state = app.game().unwrap().session.state();
    let layers = render_layers(state, layout.width, layout.height, Flicker::at(0.0));
    let lag = app.effects.view_lag(state, &layers, &layout, start + after);
    let placed = app
        .effects
        .place(layers.clone(), state, &layout, start + after);
    (layers, placed, lag)
}

#[test]
fn at_half_a_step_the_glyph_is_between_its_tiles_over_ground() {
    let (layers, (grid, _, sliding), _) = frame_after_a_step(false, crate::fx::SLIDE / 2);
    let hero = layers
        .creatures
        .iter()
        .find(|creature| Some(creature.who) == layers.player)
        .unwrap();
    let slid = sliding
        .iter()
        .find(|slid| slid.cell == hero.cell)
        .expect("the hero slides");
    let (x, y) = hero.screen;
    assert_eq!(
        slid.at,
        (x as f32, y as f32 + 0.5),
        "halfway from the tile south"
    );
    for tile in [(x, y), (x, y + 1)] {
        assert_eq!(
            grid.get(tile.0, tile.1),
            layers.cells.get(tile.0, tile.1),
            "ground under {tile:?}"
        );
    }
}

#[test]
fn a_key_during_a_slide_resolves_its_turn_that_frame() {
    let mut app = past_scene(App::new(setup("slide-key"), Some("hero".into())));
    let start = Instant::now();
    app.update(&[Press::Char('k')], start);
    let stepped = now(&app);
    let half = start + crate::fx::SLIDE / 2;
    assert!(app.effects.update(half), "the step slides");
    app.update(&[Press::Char('.')], half);
    assert!(now(&app) > stepped, "the turn resolved at once");
    assert!(!app.effects.update(half), "the slide finished");
}

#[test]
fn a_held_keys_repeat_does_not_cut_a_heavy_blows_hold_and_a_fresh_press_does() {
    use crate::fx::{CONTACT, held};
    let mut app = past_scene(App::new(setup("held-key"), Some("hero".into())));
    let start = Instant::now();
    let blow = game::Fx::Strike {
        who: game::SpawnSeq(900),
        whom: game::SpawnSeq(901),
        from: (0, 0),
        at: (1, 0),
        weight: game::Weight::Heavy,
    };
    app.effects.add(vec![blow], start, None);
    let mid = start + CONTACT + held(game::Weight::Heavy) / 2;
    assert!(app.effects.holding(mid));
    let before = now(&app);
    app.update_keys(&[Press::Char('.')], true, mid);
    assert_eq!(now(&app), before, "the repeat waits out the hold");
    assert!(app.effects.holding(mid), "still held");
    app.update_keys(&[Press::Char('.')], false, mid);
    assert!(now(&app) > before, "a fresh press takes its turn");
    assert!(!app.effects.holding(mid), "and cuts the hold");
}

#[test]
fn a_repeat_is_told_from_a_fresh_press() {
    let key = |repeat| Event::Key {
        key: egui::Key::ArrowUp,
        physical_key: None,
        pressed: true,
        repeat,
        modifiers: egui::Modifiers::NONE,
    };
    assert!(crate::input::repeating(&[key(true)]));
    assert!(!crate::input::repeating(&[key(true), key(false)]));
    assert!(!crate::input::repeating(&[]));
}

#[test]
fn with_motion_off_the_frame_is_the_still_one() {
    let (layers, (grid, light, sliding), lag) = frame_after_a_step(true, std::time::Duration::ZERO);
    let (flat, flat_light) = layers.flat();
    assert!(sliding.is_empty());
    assert_eq!(lag, egui::Vec2::ZERO);
    assert_eq!(grid, flat);
    assert_eq!(light, flat_light);
}

/// An app on the fixture hero with a goblin's death queued on the tile east
/// of the hero (`player`: the death is the hero's), and the frame it draws on.
fn dying_app(player: bool) -> (App, Instant, game::Layers, Layout) {
    let mut app = past_scene(App::new(setup("dying"), Some("hero".into())));
    let start = Instant::now();
    let layout = Layout::new(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(1000.0, 700.0),
    ));
    let state = app.game().unwrap().session.state();
    let layers = render_layers(state, layout.width, layout.height, Flicker::at(0.0));
    let hero = layers.player.unwrap();
    let at = layers
        .creatures
        .iter()
        .find(|creature| creature.who == hero)
        .unwrap()
        .at;
    app.effects.player = player.then_some(hero);
    let death = game::Fx::Death {
        who: if player { hero } else { game::SpawnSeq(900) },
        at: (at.0 + 1, at.1),
        glyph: game::Cell {
            glyph: 'g',
            fg: game::Rgb(200, 200, 200),
            bg: game::Rgb(0, 0, 0),
            sprite: None,
        },
        from: None,
    };
    app.effects.add(vec![death], start, None);
    (app, start, layers, layout)
}

#[test]
fn no_frame_of_a_death_draws_outside_blood_and_the_glyphs_own_colour() {
    let (app, start, layers, layout) = dying_app(false);
    let state = app.game().unwrap().session.state();
    let blood = game::Rgb(120, 34, 30);
    let mut seen = 0;
    for ms in (0..450).step_by(5) {
        let at = start + std::time::Duration::from_millis(ms);
        let (.., sliding) = app.effects.place(layers.clone(), state, &layout, at);
        let Some(dying) = sliding.iter().find(|slid| slid.cell.glyph == 'g') else {
            continue;
        };
        seen += 1;
        let fg = dying.cell.fg;
        for (c, own, b) in [
            (fg.0, 200, blood.0),
            (fg.1, 200, blood.1),
            (fg.2, 200, blood.2),
        ] {
            assert!((b.min(own)..=b.max(own)).contains(&c), "{ms} ms: {fg:?}");
        }
        assert!(dying.alpha <= 1.0);
    }
    assert!(seen > 80, "it shows through the whole sinking");
    let (.., after) = app.effects.place(
        layers,
        state,
        &layout,
        start + crate::fx::DEATH + std::time::Duration::from_millis(1),
    );
    assert!(after.iter().all(|slid| slid.cell.glyph != 'g'), "gone");
}

#[test]
fn the_players_death_closes_the_light_and_a_key_goes_straight_to_the_account() {
    let (mut app, start, layers, layout) = dying_app(true);
    let near_end = start + crate::fx::PLAYER_DEATH * 99 / 100;
    let state = app.game().unwrap().session.state();
    let (_, light, _) = app.effects.place(layers.clone(), state, &layout, near_end);
    let tiles: Vec<_> = (0..light.height)
        .flat_map(|y| (0..light.width).map(move |x| (x, y)))
        .filter_map(|(x, y)| light.get(x, y).copied().flatten())
        .collect();
    assert!(!tiles.is_empty() && tiles.iter().all(|lit| lit.strength_bp > 9_000));
    assert!(app.effects.player_dying());
    let before = now(&app);
    let half = start + crate::fx::PLAYER_DEATH / 2;
    app.update(&[Press::Char('.')], half);
    assert!(!app.effects.player_dying(), "the key cut the death");
    assert_eq!(now(&app), before, "and was not also a turn");
    assert!(app.game().is_some());
}

#[test]
fn with_motion_off_a_death_is_not_played() {
    let mut app = past_scene(App::new(setup("dying-still"), Some("hero".into())));
    app.effects.still = true;
    app.effects.player = Some(game::SpawnSeq(1));
    app.effects.add(
        vec![game::Fx::Death {
            who: game::SpawnSeq(1),
            at: (0, 0),
            glyph: game::Cell {
                glyph: 'g',
                fg: game::Rgb(1, 1, 1),
                bg: game::Rgb(0, 0, 0),
                sprite: None,
            },
            from: None,
        }],
        Instant::now(),
        None,
    );
    assert!(!app.effects.player_dying(), "the account shows at once");
}

/// A game with two grass tiles then two pool tiles east of the hero, seen,
/// and the cells it draws in a 1000 × 700 view: the ground `Effects::ground`
/// wakes. The tiles are the hero's `(x + 1..=4, y)`.
fn ground_scene() -> (game::GameState, Layout, game::Layers, (i32, i32)) {
    let setup = setup("ground");
    let blueprints = game::assembly::content::load(&setup.data_dir).unwrap();
    let mut state = game::start::new(3, blueprints).unwrap();
    let layout = Layout::new(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(1000.0, 700.0),
    ));
    let layers = render_layers(&state, layout.width, layout.height, Flicker::at(0.0));
    let hero = layers
        .creatures
        .iter()
        .find(|creature| Some(creature.who) == layers.player)
        .unwrap()
        .at;
    for (dx, tile) in [
        (1, game::Tile::Grass),
        (2, game::Tile::Grass),
        (3, game::Tile::DeepWater),
        (4, game::Tile::DeepWater),
    ] {
        state.board.terrain.set(hero.0 + dx, hero.1, tile);
    }
    game::take_turn(&mut state, game::PlayerAction::Wait);
    let layers = render_layers(&state, layout.width, layout.height, Flicker::at(0.0));
    (state, layout, layers, hero)
}

fn screen_of(layers: &game::Layers, hero: (i32, i32), dx: i32) -> (i32, i32) {
    let me = layers.creatures.iter().find(|c| c.at == hero).unwrap();
    (me.screen.0 + dx, me.screen.1)
}

#[test]
fn two_pool_tiles_side_by_side_are_out_of_step() {
    let (state, layout, layers, hero) = ground_scene();
    let (a, b) = (screen_of(&layers, hero, 3), screen_of(&layers, hero, 4));
    let start = Instant::now();
    let effects = crate::fx::Effects::default();
    let mut differ = false;
    for tenth in 0..70 {
        let mut cells = layers.cells.clone();
        let now = start + std::time::Duration::from_millis(100 * tenth);
        effects.ground(&mut cells, &state, &layout, start, now);
        differ |= cells.get(a.0, a.1) != cells.get(b.0, b.1);
    }
    assert!(differ, "the pool never moves as one");
}

#[test]
fn with_motion_off_the_ground_is_still() {
    let (state, layout, layers, _) = ground_scene();
    let start = Instant::now();
    let mut effects = crate::fx::Effects::default();
    effects.still = true;
    let mut cells = layers.cells.clone();
    effects.ground(
        &mut cells,
        &state,
        &layout,
        start,
        start + std::time::Duration::from_millis(3300),
    );
    assert_eq!(cells, layers.cells);
}

#[test]
fn grass_leans_where_a_move_starts_or_ends_in_view_and_stands_again() {
    use crate::ground::LEAN;
    let (state, layout, layers, hero) = ground_scene();
    let start = Instant::now();
    let mut effects = crate::fx::Effects::default();
    let (near, far) = (screen_of(&layers, hero, 1), screen_of(&layers, hero, 2));
    let mover = game::SpawnSeq(900);
    // Off the view altogether too: no tile there to lean.
    let moves = vec![game::Fx::Move {
        who: mover,
        from: (hero.0 + 1, hero.1),
        to: (hero.0 + 500, hero.1),
        how: game::Moved::Step,
    }];
    effects.add(moves, start, None);
    let at = |effects: &crate::fx::Effects, after| {
        let mut cells = layers.cells.clone();
        effects.ground(&mut cells, &state, &layout, start, start + after);
        (
            cells.get(near.0, near.1).unwrap().glyph,
            cells.get(far.0, far.1).unwrap().glyph,
        )
    };
    let upright = at(&effects, std::time::Duration::from_secs(60));
    assert_eq!(upright, ('"', '"'), "{upright:?}");
    assert_eq!(at(&effects, crate::fx::SLIDE / 2), ('\'', '"'));
    // The move is over and gone from `playing`; the lean outlasts it.
    let over = start + crate::fx::SLIDE * 2;
    effects.update(over);
    assert_eq!(at(&effects, crate::fx::SLIDE * 2), ('\'', '"'));
    let later = LEAN + crate::fx::SLIDE;
    effects.update(start + later);
    assert_eq!(at(&effects, later), ('"', '"'));
}
