//! Renders screens to PNGs for a human or an agent to look at, since nobody may run the window from here (`scripts/shots.sh`). Each shot is set up on its own, so any subset can be rendered, and cropped to the part of the window that changed: an image costs about width × height / 750 tokens to read.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use image::RgbaImage;

use crate::panels::{BOTTOM_HEIGHT, SIDE_WIDTH, STATUS_HEIGHT};
use crate::testing::{
    WINDOW, harness, harness_in_scene, press_key, set_clock, setup, type_text, window, window_as,
};

use super::*;

/// Every shot, in the order they render.
const SHOTS: [&str; 62] = [
    "menu",
    "origins",
    "play",
    "inventory",
    "equipment",
    "styles",
    "skills",
    "look",
    "help",
    "spells",
    "techniques",
    "aim",
    "effects",
    "sprites",
    "fx",
    "phases",
    "craft",
    "making",
    "floor",
    "talisman",
    "light",
    "sway",
    "castle",
    "death",
    "fallen",
    "ruins",
    "sleepers",
    "intents",
    "chasm",
    "terrain",
    "pit",
    "dark",
    "figure-pillars",
    "figure-pool",
    "figure-stairs",
    "barricade",
    "mirror-7",
    "mirror-9",
    "camp",
    "slide",
    "blow",
    "dying",
    "ground",
    "dust",
    "embers",
    "boulders",
    "slits",
    "sconce",
    "grow",
    "opening",
    "ripple",
    "first-arrival",
    "hint",
    "log-back",
    "log-colour",
    "smoke",
    "vanish",
    "scene-narrate",
    "scene-say",
    "scene-walk",
    "notice-idea",
    "notice-sign",
];

/// The camp's scene (a new lineage's first game), the map alone: a caption
/// typed out, his words over him, and him six steps into his walk with the
/// last caption under him.
fn scene_shot(name: &str) -> RgbaImage {
    let start = Instant::now();
    set_clock(Some(start));
    let app = App::new_as(setup(&format!("shot-{name}")), "Ash", None);
    let mut harness = harness_in_scene(app);
    harness.state_mut().started = start;
    // Long enough for the fade and any line to have played.
    let typed = Duration::from_secs(5);
    let mut at = start + typed;
    set_clock(Some(at));
    harness.step();
    let beats = match name {
        "scene-narrate" => 0,
        "scene-say" => 1,
        _ => 2,
    };
    for beat in 0..beats {
        press_key(&mut harness, egui::Key::Enter);
        // The walk is caught on the way; the other beats once typed.
        at += if name == "scene-walk" && beat + 1 == beats {
            crate::scene::STRIDE * 6
        } else {
            typed
        };
        set_clock(Some(at));
        harness.step();
    }
    let image = crop(&harness.render().unwrap(), region("map").unwrap());
    set_clock(None);
    image
}

/// A notice (docs/plans/notices.md), the map alone, typed out: the idea of Footwork over
/// the visitor, and the first sign's look over its tile.
fn notice_shot(name: &str) -> RgbaImage {
    let start = Instant::now();
    set_clock(Some(start));
    let app = crate::testing::past_scene(App::new_as(setup(&format!("shot-{name}")), "Ash", None));
    let mut harness = harness(app);
    harness.state_mut().started = start;
    harness.step();
    {
        let game = harness.state_mut().game_mut().unwrap();
        let state = game.session.look_state_mut();
        if name == "notice-idea" {
            game::testing::set_skill(state, "Poise", 2);
        } else {
            game::testing::lay_sign(state, (-1, 0), 3).unwrap();
        }
        game.session
            .handle(front::input::Input::Game(game::InputEvent::Wait));
    }
    // Long enough for the effects to play out and the words to type.
    let at = start + Duration::from_secs(10);
    set_clock(Some(at));
    harness.step();
    harness.step();
    assert!(
        harness.state().game().unwrap().session.notice().is_some(),
        "a notice opened"
    );
    // The words type from when it opened.
    set_clock(Some(at + Duration::from_secs(10)));
    harness.step();
    let image = crop(&harness.render().unwrap(), region("map").unwrap());
    set_clock(None);
    image
}

/// The `fx` sheet: this many frames, this far apart, from when the effects
/// start.
const FRAMES: u32 = 9;
const FRAME: Duration = Duration::from_millis(100);
/// How far `killed_scene` moves the clock a step, past auto-explore's delay.
const AUTO_STEP: Duration = Duration::from_millis(30);
/// Each frame: the map around the player, in pixels.
const AROUND: (f32, f32) = (300.0, 160.0);

/// The root `Ui`'s margin in the test window, around everything drawn.
const MARGIN: f32 = 8.0;

/// A part of the window, from the layout's own sizes.
fn region(name: &str) -> Option<(f32, f32, f32, f32)> {
    let (width, height) = (WINDOW.x, WINDOW.y);
    let side = width - SIDE_WIDTH - MARGIN;
    let bottom = height - BOTTOM_HEIGHT - STATUS_HEIGHT - MARGIN;
    match name {
        "all" => Some((0.0, 0.0, width, height)),
        "map" => Some((0.0, 0.0, side, bottom)),
        "side" => Some((side, 0.0, width - side, height)),
        "bottom" => Some((0.0, bottom, side, height - bottom)),
        _ => None,
    }
}

fn crop(image: &RgbaImage, (x, y, w, h): (f32, f32, f32, f32)) -> RgbaImage {
    image::imageops::crop_imm(image, x as u32, y as u32, w as u32, h as u32).to_image()
}

/// A crop of `(cw, ch)` round world tile `at` as the map draws it. The camera
/// clamps at a zone's edge, so on a zone taller or wider than the view (the
/// camp's site) the player is not the map's middle.
fn around_tile(
    harness: &Harness<'static, App>,
    at: (i32, i32),
    (cw, ch): (f32, f32),
) -> (f32, f32, f32, f32) {
    let (x, y, w, h) = region("map").unwrap();
    let state = harness.state().game().unwrap().session.state();
    let layout = crate::map_view::Layout::new(egui::Rect::from_min_size(
        egui::pos2(x, y),
        egui::vec2(w, h),
    ));
    let (sx, sy) = crate::map_view::screen_tile(state, &layout, at).unwrap();
    let tile = crate::map_view::TILE;
    let dx = (sx - layout.width / 2) as f32 * tile.x;
    let dy = (sy - layout.height / 2) as f32 * tile.y;
    let left = (x + (w - cw) / 2.0 + dx).clamp(x, x + w - cw);
    let top = (y + (h - ch) / 2.0 + dy).clamp(y, y + h - ch);
    (left, top, cw, ch)
}

/// The world tile the player stands on: where the look cursor starts.
fn player_tile(harness: &mut Harness<'static, App>) -> (i32, i32) {
    type_text(harness, ";");
    let front::session::Mode::Look(looking) = harness.state().game().unwrap().session.mode() else {
        panic!("looking");
    };
    let at = looking.cursor();
    type_text(harness, "q");
    at
}

/// Effects around `(x, y)`: the player hurt, a deflected blow, a death and
/// an arrow flying off north.
fn effects_around((x, y): (i32, i32)) -> Vec<game::Fx> {
    vec![
        game::Fx::Damage {
            at: (x, y),
            amount: 3,
            blocked: 0,
            to_player: true,
        },
        game::Fx::Outcome {
            at: (x + 3, y),
            kind: game::Outcome::Deflect,
        },
        game::Fx::Death {
            who: game::SpawnSeq(0),
            at: (x - 2, y),
            glyph: game::Cell {
                glyph: 'g',
                fg: game::Rgb(200, 200, 200),
                bg: game::Rgb(0, 0, 0),
                sprite: None,
            },
            from: None,
        },
        game::Fx::Flight(game::Trail {
            glyph: '|',
            fg: game::Rgb(200, 160, 90),
            path: (1..8).map(|dy| (x, y - dy)).collect(),
            look: game::FlightLook {
                halo: 16,
                wake: 4,
                wake_glyph: None,
                shine: 60,
            },
        }),
    ]
}

/// The legacy shots (docs/plans/legacy.md), each set up on disk first: a
/// dead hero's panel, the title's Fallen list, and a camp with two ruins.
fn legacy_scene(name: &str) -> Option<Harness<'static, App>> {
    if !matches!(name, "death" | "fallen" | "ruins") {
        return None;
    }
    let setup = setup(&format!("shot-{name}"));
    let blueprints = game::assembly::content::load(&setup.data_dir).unwrap();
    let mut state = game::start::new(3, blueprints).unwrap();
    state.now = game::Tick(81_200);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    if name == "death" {
        state.fate.over = true;
        let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
        std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
        return Some(harness(App::new(setup, Some("hero".into()))));
    }
    for life in ["Bo", "Ana"] {
        front::saves::bury(&setup.saves_dir, life, &state).unwrap();
    }
    if name == "ruins" {
        return Some(harness(App::new(setup, Some("hero".into()))));
    }
    let mut harness = harness(App::new(setup, None));
    for _ in 0..3 {
        press_key(&mut harness, egui::Key::ArrowDown);
    }
    press_key(&mut harness, egui::Key::Enter);
    Some(harness)
}

/// A chasm's `░` rim in view, seen once (look, slice 3): down to the first
/// floor and exploring until the rim is on screen.
fn chasm_scene() -> Option<Harness<'static, App>> {
    // The rim is the shot, not the pool beside it: the ground stands still, so
    // the reference is the resting look wherever the run left the clock.
    let mut found = explore_until("shot-chasm", |app| {
        let Some(game) = app.game() else { return false };
        let (grid, _) = game::render_layers(
            game.session.state(),
            RIM_VIEW.0,
            RIM_VIEW.1,
            game::Flicker::at(0.0),
        )
        .flat();
        (0..RIM_VIEW.1)
            .any(|y| (0..RIM_VIEW.0).any(|x| grid.get(x, y).is_some_and(|c| c.glyph == '░')))
    })?;
    found.state_mut().effects.still = true;
    found.step();
    Some(found)
}

/// The four shapes of the dive's terrain (docs/plans/terrain-look.md), laid by
/// `game::testing::lay_shapes` in a walled arena with the hero in its middle,
/// so a viewer finds each in a known quarter whatever the generated floors
/// hold.
fn terrain_scene(pit: bool) -> Harness<'static, App> {
    let setup = setup(if pit { "shot-pit" } else { "shot-terrain" });
    let mut state = first_floor(&setup);
    let (w, h) = if pit {
        game::testing::PIT_ROOM
    } else {
        game::testing::SHAPES_ROOM
    };
    let at = (
        (state.board.terrain.width - w) / 2,
        (state.board.terrain.height - h) / 2,
    );
    let middle = if pit {
        game::testing::lay_pit(&mut state, at)
    } else {
        game::testing::lay_shapes(&mut state, at, 11)
    };
    game::testing::put_player(&mut state, middle);
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().effects.still = true;
    harness.step();
    harness
}

/// The player doused beside a lit goblin scout down a corridor
/// (docs/plans/darkness.md): the near dark drawn dim, the scout's torch a pool.
fn dark_scene() -> Harness<'static, App> {
    let setup = setup("shot-dark");
    let mut state = first_floor(&setup);
    let at = (
        state.board.terrain.width / 2,
        state.board.terrain.height / 2,
    );
    game::testing::lay_dark_hall(&mut state, at).expect("the scout stands");
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().effects.still = true;
    harness.step();
    harness
}

/// A figure shot's crop round the hero, in pixels: the widest hall and its
/// approach, with rock round them.
const FIGURE_VIEW: (f32, f32) = (560.0, 300.0);

/// A figure (docs/plans/strata.md) on the Caves' seventh floor, the hero in
/// its middle: a hall with pillars, a hall with a pool, the stairs at an
/// approach's end. Whether the rock reads as made for what it holds is judged
/// on these.
fn figure_scene(name: &str, kind: usize) -> Harness<'static, App> {
    let setup = setup(&format!("shot-{name}"));
    let mut state = first_floor(&setup);
    game::testing::lay_figure(&mut state, 7, kind).expect("the figure fits");
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().effects.still = true;
    harness.step();
    harness
}

/// One map tile of a `mirror_sheet`, in pixels.
const MIRROR_TILE: u32 = 6;

/// The Caves' floor `floor` whole (docs/plans/strata.md, the mirrored deep), all of it seen and
/// its creatures gone, as the game renders it (`render_view` over the whole floor), each tile a
/// `MIRROR_TILE` square of its glyph's colour (its ground's where it has no glyph): the floor at
/// once, so whether one half answers the other can be judged. 7 is faintly mirrored, 9 exactly.
fn mirror_sheet(floor: u32) -> RgbaImage {
    let setup = setup(&format!("shot-mirror-{floor}"));
    let mut state = first_floor(&setup);
    assert!(
        game::testing::mirrored_deep(&mut state, floor),
        "a cave floor"
    );
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    // A viewport the floor's size shows it whole whatever the player's place.
    let cells = game::render_view(&state, w, h);
    let mut image = RgbaImage::new(w as u32 * MIRROR_TILE, h as u32 * MIRROR_TILE);
    for y in 0..h {
        for x in 0..w {
            let Some(cell) = cells.get(x, y) else {
                continue;
            };
            let colour = if cell.glyph == ' ' { cell.bg } else { cell.fg };
            let game::Rgb(r, g, b) = colour;
            let (px, py) = (x as u32 * MIRROR_TILE, y as u32 * MIRROR_TILE);
            for dy in 0..MIRROR_TILE {
                for dx in 0..MIRROR_TILE {
                    image.put_pixel(px + dx, py + dy, image::Rgba([r, g, b, 255]));
                }
            }
        }
    }
    image
}

/// A barricade (docs/plans/strata.md) across a tunnel's mouth on the Caves' fifth floor, the
/// hero two tiles from it: stacked stone in a line across a way cut through rock.
fn barricade_scene() -> Harness<'static, App> {
    let setup = setup("shot-barricade");
    let mut state = first_floor(&setup);
    game::testing::lay_barricade(&mut state, 5).expect("a warren has a tunnel mouth");
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().effects.still = true;
    harness.step();
    harness
}

/// A smoke pot's patch (docs/plans/finds.md) a few tiles east of the hero on
/// the first floor: `▒` over the ground, nothing seen behind it.
fn smoke_scene() -> Harness<'static, App> {
    let setup = setup("shot-smoke");
    let mut state = first_floor(&setup);
    game::testing::lay_smoke(&mut state, 3);
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().effects.still = true;
    harness.step();
    harness
}

/// The cells `chasm_scene` looks for the rim in: the map view's size.
const RIM_VIEW: (i32, i32) = (100, 40);

/// Down to the first floor, then auto-explore (and wait, where it stops)
/// until `done`; `None` if that never happens. The clock moves on so
/// auto-explore's steps fall due.
fn explore_until(name: &str, done: impl Fn(&App) -> bool) -> Option<Harness<'static, App>> {
    let mut harness = window(name);
    type_text(&mut harness, &format!("kk{}k>", "l".repeat(22)));
    let start = harness.state().started;
    for k in 0..3000_u32 {
        if done(harness.state()) {
            // The scene is where the run got to, not the last step's slide.
            harness.state_mut().effects.finish();
            harness.step();
            return Some(harness);
        }
        set_clock(Some(start + AUTO_STEP * (k + 1)));
        if harness.state().game()?.session.auto().is_none() {
            type_text(&mut harness, if k % 2 == 0 { "x" } else { "." });
        } else {
            harness.step();
        }
    }
    None
}

/// The crafting shots (docs/plans/crafting.md): a hero with materials in the
/// pack, saved and opened, then the recipe list or its parts.
fn craft_scene(name: &str) -> Option<Harness<'static, App>> {
    if !matches!(name, "craft" | "making" | "hint" | "inventory") {
        return None;
    }
    let setup = setup(&format!("shot-{name}"));
    let blueprints = game::assembly::content::load(&setup.data_dir).unwrap();
    let mut state = game::start::new(3, blueprints).unwrap();
    let pack: &[&str] = if name == "inventory" {
        // A pack with a row in every section (docs/plans/pack.md): stacks,
        // gear to take apart, reading, a tool and materials.
        &[
            "Sapling",
            "CrudeBow",
            "Sapling",
            "Arrow",
            "Arrow",
            "EdgeManual",
            "KnottedRope",
            "Flint",
            "RatHide",
            "Sapling",
        ]
    } else {
        &["Sapling", "Flint", "GoblinBone", "RimeShard"]
    };
    for thing in pack {
        game::testing::give(&mut state, thing).unwrap();
    }
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    type_text(&mut harness, "m");
    if name == "inventory" {
        // An arrow made, so it is listed first under New, then the tab.
        press_key(&mut harness, egui::Key::Enter);
        press_key(&mut harness, egui::Key::Escape);
        type_text(&mut harness, "i");
    }
    if name == "hint" {
        // The first thing made: its line, then the bench's hint as the log's last.
        press_key(&mut harness, egui::Key::Enter);
    }
    if name == "making" {
        // The arrow's parts, the head turned past the flint to the goblin bone by
        // hand.
        press_key(&mut harness, egui::Key::Tab);
        type_text(&mut harness, "jll");
    }
    Some(harness)
}

/// The log scrolled back a page (docs/plans/log-scroll.md): twelve lines in a
/// saved game, `PageUp` once, so the title counts the lines before the five
/// shown.
fn log_scene(name: &str) -> Option<Harness<'static, App>> {
    if name != "log-back" && name != "log-colour" {
        return None;
    }
    let setup = setup(&format!("shot-{name}"));
    let blueprints = game::assembly::content::load(&setup.data_dir).unwrap();
    let mut state = game::start::new(3, blueprints).unwrap();
    for n in 1..=12 {
        state.log.push(format!("The goblin hits you, number {n}."));
    }
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    if name == "log-colour" {
        log_trigger(&mut harness);
    } else {
        press_key(&mut harness, egui::Key::PageUp);
    }
    Some(harness)
}

/// The trigger of docs/plans/log-colour.md as the bracket would have marked it
/// (a saved game keeps no marks): a stagger and its reeling, a hit that starts
/// a bleed, the bleed's tick, then a long plain line that wraps.
fn log_trigger(harness: &mut Harness<'static, App>) {
    use game::{LineClass, Mark, Rgb, Source};
    let Some(game) = harness.state_mut().game.as_mut() else {
        return;
    };
    let log = game.session.log_mut();
    let player = Some(('@', Rgb(220, 220, 220)));
    let goblin = Some(('g', Rgb(110, 190, 90)));
    let mark = |class, who, source, turn| Mark {
        class,
        who,
        source: Some(source),
        turn,
        count: 1,
        ..Mark::default()
    };
    log.push_marked(
        "The goblin brute staggers and starts reeling.",
        None,
        mark(LineClass::Opening, player, Source::Melee, 1),
    );
    log.push_marked(
        "The goblin brute's knife cuts you for 1. You're bleeding.",
        None,
        mark(LineClass::Hurt, goblin, Source::Melee, 2),
    );
    log.push_marked(
        "You bleed for 1.",
        None,
        mark(LineClass::Hurt, goblin, Source::Lasting, 2),
    );
    log.push(
        "The goblin brute shouts something long and rude across the whole camp, so that the line is too long to sit in the strip and wraps under its own text for the reader.",
    );
    harness.run();
}

/// The sleeping group (docs/plans/encounters.md): three goblins asleep in the
/// camp, the look cursor on the nearest, so the side panel says it is asleep and
/// the ground it hears across is marked.
fn sleeper_scene(name: &str) -> Option<Harness<'static, App>> {
    if name != "sleepers" {
        return None;
    }
    let setup = setup("shot-sleepers");
    let blueprints = game::assembly::content::load(&setup.data_dir).unwrap();
    let mut state = game::start::new(3, blueprints).unwrap();
    game::testing::sleeping_group(&mut state, "Goblin", 3, 5, 3);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    type_text(&mut harness, ";");
    Some(harness)
}

/// The camp (docs/plans/terrain-look.md, The new camp) with all of it seen, so
/// the ends the arrival can't see (both entrances, the far glades) draw as
/// remembered ground beside what is in view.
fn camp_scene() -> Harness<'static, App> {
    let setup = setup("shot-camp");
    let blueprints = game::assembly::content::load(&setup.data_dir).unwrap();
    let mut state = game::start::new(3, blueprints).unwrap();
    for y in 0..state.board.terrain.height {
        for x in 0..state.board.terrain.width {
            state.board.memory.seen.set(x, y, true);
        }
    }
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    harness(App::new(setup, Some("hero".into())))
}

/// The forecast on the map (docs/plans/intents.md): an archer along one line
/// and a shaman along another, awake and in view, so the ground each would
/// strike is tinted.
fn intents_scene(name: &str) -> Option<Harness<'static, App>> {
    if name != "intents" {
        return None;
    }
    let setup = setup("shot-intents");
    let blueprints = game::assembly::content::load(&setup.data_dir).unwrap();
    let mut state = game::start::new(3, blueprints).unwrap();
    // The archer on the row east, the shaman up a diagonal, so the two tinted
    // lines stay apart. Which diagonal is open depends on the camp's layout.
    let archer = game::testing::hostile_along(&mut state, "GoblinArcher", (1, 0), 6).is_some();
    let shaman = [(-1, -1), (-1, 1), (1, -1), (1, 1)]
        .into_iter()
        .any(|dir| game::testing::hostile_along(&mut state, "GoblinShaman", dir, 3).is_some());
    assert!(archer && shaman, "room for both");
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    Some(harness(App::new(setup, Some("hero".into()))))
}

/// The window showing `name`, from a fresh game (or the title menu), on a
/// stopped clock: animation shows its first moment, so a shot is the same
/// every run and can be compared with its reference.
fn scene(name: &str) -> Harness<'static, App> {
    let start = Instant::now();
    set_clock(Some(start));
    if name == "menu" {
        return harness(App::new(setup("shot-menu"), None));
    }
    if let Some(harness) = legacy_scene(name) {
        return harness;
    }
    if let Some(harness) = craft_scene(name) {
        return harness;
    }
    if name == "chasm" {
        return chasm_scene().expect("a chasm's rim comes into view");
    }
    if name == "camp" {
        return camp_scene();
    }
    if name == "smoke" {
        return smoke_scene();
    }
    if name == "terrain" || name == "pit" {
        return terrain_scene(name == "pit");
    }
    if name == "dark" {
        return dark_scene();
    }
    if let Some(kind) = ["figure-pillars", "figure-pool", "figure-stairs"]
        .iter()
        .position(|&shot| shot == name)
    {
        return figure_scene(name, kind);
    }
    if name == "barricade" {
        return barricade_scene();
    }
    if let Some(harness) = log_scene(name) {
        return harness;
    }
    if let Some(harness) = sleeper_scene(name) {
        return harness;
    }
    if let Some(harness) = intents_scene(name) {
        return harness;
    }
    if name == "origins" {
        // New game, a name, then the origin to start as.
        let mut harness = harness(App::new(setup("shot-origins"), None));
        press_key(&mut harness, egui::Key::Enter);
        type_text(&mut harness, "hero");
        press_key(&mut harness, egui::Key::Enter);
        return harness;
    }
    // Spells are the hedge mage's, the half-formed idea (Unarmed met, Archery
    // not) the pit fighter's; everything else starts as the default.
    let mut harness = match name {
        "spells" => window_as("shot-spells", "HedgeMage"),
        "styles" => window_as("shot-styles", "PitFighter"),
        "skills" => window_as("shot-skills", "PitFighter"),
        // The duelist's steady white light, not a torch's (docs/plans/darkness.md).
        "talisman" => window_as("shot-talisman", "Duelist"),
        _ => window(&format!("shot-{name}")),
    };
    harness.state_mut().started = start;
    match name {
        // The last idea focused on the Styles tab: its thought under its row
        // and in the details.
        "styles" => {
            type_text(&mut harness, "i");
            for _ in 0..3 {
                press_key(&mut harness, egui::Key::Tab);
            }
            type_text(&mut harness, &"j".repeat(20));
        }
        // The first skill focused on the Skills tab: its explanation and tag line.
        "skills" => {
            type_text(&mut harness, "i");
            for _ in 0..2 {
                press_key(&mut harness, egui::Key::Tab);
            }
        }
        // The bow in the right hand, its details under the list.
        "equipment" => {
            type_text(&mut harness, "i");
            press_key(&mut harness, egui::Key::Tab);
            type_text(&mut harness, "jjj");
        }
        "look" => type_text(&mut harness, ";"),
        "help" => type_text(&mut harness, "?"),
        "spells" => type_text(&mut harness, "c"),
        "techniques" => type_text(&mut harness, "a"),
        "aim" => type_text(&mut harness, "f"),
        "phases" => {
            type_text(&mut harness, "W");
            press_key(&mut harness, egui::Key::ArrowDown);
        }
        // Along the clearing's row 4 to the camp's entrance (data/camp.ron), then down.
        "floor" | "talisman" => type_text(&mut harness, &format!("kk{}k>", "l".repeat(22))),
        // The same, west to the castle's entrance.
        "castle" => type_text(&mut harness, &format!("kk{}kh>", "h".repeat(14))),
        "effects" => {
            // A tenth of the way into their rise.
            let fx = effects_around(player_tile(&mut harness));
            harness.state_mut().effects.add(fx, start, None);
            set_clock(Some(start + FRAME));
            harness.step();
        }
        "sprites" => {
            press_key(&mut harness, egui::Key::F2);
            assert!(harness.state().atlas.is_some(), "the atlas loaded");
        }
        _ => {}
    }
    harness
}

/// The `light` strip: the floor at four moments of the held light's flicker
/// (reach, strength and warmth all differ; the first is at rest), cropped round
/// the player. The times are picked from `Flicker::at`: at rest, the bottom
/// of a deep gutter, the top of a flare, a gutter half-way back.
const LIGHT_TIMES: [f32; 4] = [0.0, 37.71, 93.24, 117.73];
/// Each frame of the strip: the pool of the light, in pixels.
const POOL: (f32, f32) = (440.0, 330.0);

fn light_sheet() -> RgbaImage {
    let mut harness = scene("floor");
    let start = harness.state().started;
    let (x, y, w, h) = region("map").unwrap();
    let (cw, ch) = POOL;
    let around = (x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch);
    let frames: Vec<RgbaImage> = LIGHT_TIMES
        .iter()
        .map(|seconds| {
            set_clock(Some(start + Duration::from_secs_f32(*seconds)));
            harness.step();
            crop(&harness.render().unwrap(), around)
        })
        .collect();
    set_clock(None);
    side_by_side(&frames)
}

/// The `sway` strip (docs/plans/fixed-lights.md, slice 2): the held torch's
/// pool moving, half a second a frame, in a cave room (top: the `floor`
/// scene) and in a corridor cut through the first floor (bottom). The times
/// start a while in, past the ease out of rest.
const SWAY_TIMES: [f32; 6] = [20.0, 20.5, 21.0, 21.5, 22.0, 22.5];

fn sway_sheet() -> RgbaImage {
    let frames = sway_frames(&SWAY_TIMES);
    side_by_side(&frames)
}

/// The room above the corridor at each of `times` (seconds on the frame
/// clock), each cropped to `POOL` round the player.
fn sway_frames(times: &[f32]) -> Vec<RgbaImage> {
    let (x, y, w, h) = region("map").unwrap();
    let (cw, ch) = POOL;
    let around = (x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch);
    let shoot = |harness: &mut Harness<'static, App>| -> Vec<RgbaImage> {
        let start = harness.state().started;
        times
            .iter()
            .map(|seconds| {
                set_clock(Some(start + Duration::from_secs_f32(*seconds)));
                harness.step();
                crop(&harness.render().unwrap(), around)
            })
            .collect()
    };
    let room = shoot(&mut scene("floor"));
    let corridor = shoot(&mut corridor_window());
    set_clock(None);
    room.iter()
        .zip(&corridor)
        .map(|(top, bottom)| {
            let (fw, fh) = top.dimensions();
            let mut frame =
                RgbaImage::from_pixel(fw, fh * 2 + 2, image::Rgba([128, 128, 128, 255]));
            image::imageops::replace(&mut frame, top, 0, 0);
            image::imageops::replace(&mut frame, bottom, 0, i64::from(fh + 2));
            frame
        })
        .collect()
}

/// The first floor with a straight corridor, one tile wide and 19 long, cut
/// round the open ground nearest its middle, the hero in the middle of it.
fn corridor_window() -> Harness<'static, App> {
    let start = Instant::now();
    set_clock(Some(start));
    let setup = setup("shot-sway");
    let mut state = first_floor(&setup);
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    let (mx, my) = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| open(x, y))
        .min_by_key(|&(x, y)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("open ground");
    for y in my - 4..=my + 4 {
        for x in mx - 9..=mx + 9 {
            let tile = if y == my {
                game::Tile::Floor
            } else {
                game::Tile::Wall
            };
            state.board.terrain.set(x, y, tile);
        }
    }
    game::testing::put_player(&mut state, (mx, my));
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().started = start;
    harness
}

/// Not a shot: `SWAY_CLIP` frames of the `sway` strip, a tenth of a second
/// apart, written to `GUI_SCREENSHOTS` as `sway-NNNN.png` for a clip of the
/// moving pool (`ffmpeg -framerate 10 -i sway-%04d.png sway.gif`).
#[test]
#[ignore = "needs a GPU; frames for the owner to judge the flame's motion"]
fn sway_clip() {
    const SWAY_CLIP: usize = 60;
    let dir = out_dir();
    let times: Vec<f32> = (0..SWAY_CLIP).map(|k| 20.0 + k as f32 * 0.1).collect();
    for (k, frame) in sway_frames(&times).iter().enumerate() {
        save(&dir, &format!("sway-{k:04}"), frame);
    }
}

/// The effects around the player every `FRAME`, left to right with a thin
/// gap: one image shows how they move, rise and fade.
fn fx_sheet() -> RgbaImage {
    let start = Instant::now();
    set_clock(Some(start));
    let mut harness = window("shot-fx");
    // The light flickers from `started` on the frame clock: leave it at real
    // construction time and every run draws another flicker frame.
    harness.state_mut().started = start;
    let at = player_tile(&mut harness);
    harness
        .state_mut()
        .effects
        .add(effects_around(at), start, None);
    let around = around_tile(&harness, at, AROUND);
    let frames: Vec<RgbaImage> = (0..FRAMES)
        .map(|k| {
            set_clock(Some(start + FRAME * k));
            harness.step();
            crop(&harness.render().unwrap(), around)
        })
        .collect();
    set_clock(None);
    side_by_side(&frames)
}

/// The `slide` strip: on the first floor, out in the open where the view
/// scrolls, the hero steps east while a goblin closes in; five frames across
/// the step's slide, the last at rest.
fn slide_sheet() -> RgbaImage {
    let start = Instant::now();
    set_clock(Some(start));
    let setup = setup("shot-slide");
    let mut state = first_floor(&setup);
    // The open tile nearest the floor's middle with open ground east of it.
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    // Six open tiles along `dir`: a goblin there is still walking, not
    // striking, when the hero steps.
    let clear =
        |(x, y): (i32, i32), (dx, dy): (i32, i32)| (1..=6).all(|k| open(x + dx * k, y + dy * k));
    let dirs = [(0, -1), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1)];
    let (middle, dir) = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| (-1..=2).all(|dx| open(x + dx, y)))
        .filter_map(|at| Some((at, dirs.into_iter().find(|&dir| clear(at, dir))?)))
        .min_by_key(|&((x, y), _)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("open ground");
    game::testing::put_player(&mut state, middle);
    let goblin = game::testing::hostile_along(&mut state, "Goblin", dir, 6);
    assert!(goblin.is_some(), "room for the goblin");
    // A turn to see from the new tile.
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().started = start;
    type_text(&mut harness, "l");
    let (x, y, w, h) = region("map").unwrap();
    // Tall enough for the goblin six tiles off.
    let (cw, ch) = (AROUND.0, 300.0);
    let around = (x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch);
    let frames: Vec<RgbaImage> = (0..5_u32)
        .map(|k| {
            set_clock(Some(start + crate::fx::SLIDE * k / 4));
            harness.step();
            crop(&harness.render().unwrap(), around)
        })
        .collect();
    set_clock(None);
    side_by_side(&frames)
}

/// A game on seed 3, walked out of camp and down to the first floor.
pub(super) fn first_floor(setup: &front::title::Setup) -> game::GameState {
    let blueprints = game::assembly::content::load(&setup.data_dir).unwrap();
    let mut state = game::start::new(3, blueprints).unwrap();
    // Along the clearing's row 4 to the Caves' entrance (data/camp.ron), then down.
    let path = [(game::Dir::N, 2), (game::Dir::E, 22), (game::Dir::N, 1)];
    for (dir, times) in path {
        for _ in 0..times {
            game::take_turn(&mut state, game::PlayerAction::Move(dir));
        }
    }
    game::take_turn(&mut state, game::PlayerAction::Descend);
    state
}

/// The `blow` strip: on the first floor the hero strikes a goblin east of
/// them with a heavy blow, fed by hand (a heavy blow is rare to drive to on
/// the fixture floor): before, the lean, the contact held (the goblin in
/// reverse video, its number up), the recoil, and after. `dying`: the blow
/// kills the goblin, the `dying` strip: the contact held, the recoil, the
/// glyph sinking through blood, and the bare ground. The goblin is left out of
/// the saved game, as it is gone from the grid once dead.
fn strike_sheet(dying: bool) -> RgbaImage {
    use crate::fx::{CONTACT, DEATH, HEAVY_RECOIL, held};
    let start = Instant::now();
    set_clock(Some(start));
    let setup = setup(if dying { "shot-dying" } else { "shot-blow" });
    let mut state = first_floor(&setup);
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    let middle = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| (-2..=3).all(|dx| (-1..=1).all(|dy| open(x + dx, y + dy))))
        .min_by_key(|&(x, y)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("open ground");
    game::testing::put_player(&mut state, middle);
    // A turn to see from the new tile, before the goblin is there to strike.
    game::take_turn(&mut state, game::PlayerAction::Wait);
    let save = |state: &game::GameState| {
        std::fs::create_dir_all(&setup.saves_dir).unwrap();
        let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
        std::fs::write(save, game::save::to_ron(state).unwrap()).unwrap();
    };
    if dying {
        save(&state);
    }
    let goblin = game::testing::hostile_along(&mut state, "Goblin", (1, 0), 1).unwrap();
    let layers = render_layers(&state, 40, 30, Flicker::at(0.0));
    let cell = layers
        .creatures
        .iter()
        .find(|creature| creature.at == goblin)
        .expect("in view")
        .cell;
    let seq = |at| {
        let creature = layers.creatures.iter().find(|creature| creature.at == at);
        creature.expect("in view").who
    };
    let mut blow = vec![
        game::Fx::Strike {
            who: seq(middle),
            whom: seq(goblin),
            from: middle,
            at: goblin,
            weight: game::Weight::Heavy,
        },
        game::Fx::Damage {
            at: goblin,
            amount: 9,
            blocked: 0,
            to_player: false,
        },
    ];
    if dying {
        blow.push(game::Fx::Death {
            who: seq(goblin),
            at: goblin,
            glyph: cell,
            from: Some(middle),
        });
    } else {
        save(&state);
    }
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().started = start;
    harness.state_mut().effects.add(blow, start, None);
    let hold = held(game::Weight::Heavy);
    // The sinking starts when the recoil is over (the held frame is on the
    // frame clock, so it is added here).
    let sinks = CONTACT + hold + HEAVY_RECOIL;
    let times = if dying {
        [
            CONTACT + hold / 2,
            CONTACT + hold + HEAVY_RECOIL * 3 / 10,
            sinks + DEATH * 3 / 10,
            sinks + DEATH * 3 / 5,
            sinks + DEATH + Duration::from_millis(10),
        ]
    } else {
        [
            Duration::ZERO,
            CONTACT * 3 / 5,
            CONTACT + hold / 2,
            CONTACT + hold + HEAVY_RECOIL * 3 / 10,
            Duration::from_millis(600),
        ]
    };
    let (x, y, w, h) = region("map").unwrap();
    let (cw, ch) = AROUND;
    let around = (x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch);
    let frames: Vec<RgbaImage> = times
        .iter()
        .map(|&at| {
            set_clock(Some(start + at));
            harness.step();
            crop(&harness.render().unwrap(), around)
        })
        .collect();
    set_clock(None);
    side_by_side(&frames)
}

/// The `opening` strip: on the first floor the hero trips a goblin east of
/// them (fed by hand: a light blow and `Fx::Opened`, the goblin saved open):
/// before, the burst (the map jolted, the `!` leaving the glyph), the `!`
/// rising, hovering, and spent (the same moment from a save where the goblin
/// is not open). Under it, the whole map at the burst, for the streaks at the
/// view's edges.
fn opening_sheet() -> RgbaImage {
    use crate::fx::{CONTACT, OPENED};
    let start = Instant::now();
    set_clock(Some(start));
    let scene = |name: &str, open: bool| {
        let setup = setup(name);
        let mut state = first_floor(&setup);
        let (w, h) = (state.board.terrain.width, state.board.terrain.height);
        let terrain = state.board.terrain.clone();
        let ground = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
        let middle = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| (-2..=3).all(|dx| (-1..=1).all(|dy| ground(x + dx, y + dy))))
            .min_by_key(|&(x, y)| (x - w / 2).abs() + (y - h / 2).abs())
            .expect("open ground");
        game::testing::put_player(&mut state, middle);
        // A turn to see from the new tile, before the goblin is there.
        game::take_turn(&mut state, game::PlayerAction::Wait);
        let goblin = game::testing::hostile_along(&mut state, "Goblin", (1, 0), 1).unwrap();
        if open {
            assert!(game::testing::unbalance(&mut state, goblin));
        }
        let layers = render_layers(&state, 40, 30, Flicker::at(0.0));
        let seq = |at| {
            let creature = layers.creatures.iter().find(|creature| creature.at == at);
            creature.expect("in view").who
        };
        let reeling = layers.creatures.iter().any(|creature| creature.open);
        assert_eq!(reeling, open, "the goblin is open in the save");
        let trip = vec![
            game::Fx::Strike {
                who: seq(middle),
                whom: seq(goblin),
                from: middle,
                at: goblin,
                weight: game::Weight::Light,
            },
            game::Fx::Opened {
                who: seq(goblin),
                at: goblin,
            },
        ];
        std::fs::create_dir_all(&setup.saves_dir).unwrap();
        let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
        std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
        let mut harness = harness(App::new(setup, Some("hero".into())));
        harness.state_mut().started = start;
        if open {
            harness.state_mut().effects.add(trip, start, None);
        }
        harness
    };
    let mut open = scene("shot-opening", true);
    let mut spent = scene("shot-opening-spent", false);
    let (x, y, w, h) = region("map").unwrap();
    let (cw, ch) = AROUND;
    let around = (x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch);
    let burst = CONTACT + Duration::from_millis(40);
    let hovering = CONTACT + OPENED + Duration::from_millis(300);
    let at = |harness: &mut Harness<'static, App>, when: Duration| {
        set_clock(Some(start + when));
        harness.step();
        harness.render().unwrap()
    };
    let before = crop(&at(&mut open, Duration::ZERO), around);
    let whole = at(&mut open, burst);
    let frames = [
        before,
        crop(&whole, around),
        crop(&at(&mut open, CONTACT + Duration::from_millis(100)), around),
        crop(&at(&mut open, hovering), around),
        crop(&at(&mut spent, hovering), around),
    ];
    set_clock(None);
    let strip = side_by_side(&frames);
    let map = crop(&whole, (x + MARGIN, y + MARGIN, w - MARGIN, h - MARGIN));
    // The gap grey, as `side_by_side`'s.
    let mut sheet = RgbaImage::from_pixel(
        strip.width().max(map.width()),
        strip.height() + 2 + map.height(),
        image::Rgba([128, 128, 128, 255]),
    );
    image::imageops::replace(&mut sheet, &strip, 0, 0);
    image::imageops::replace(&mut sheet, &map, 0, i64::from(strip.height() + 2));
    sheet
}

/// The `ripple` strip: a heavy blow's ring (fed by hand) leaving a goblin
/// east of the hero on the first floor, at 0.3, 0.7, 1.2 and 1.8 s.
fn ripple_sheet() -> RgbaImage {
    let start = Instant::now();
    set_clock(Some(start));
    let setup = setup("shot-ripple");
    let mut state = first_floor(&setup);
    let goblin = game::testing::hostile_along(&mut state, "Goblin", (1, 0), 2)
        .or_else(|| game::testing::hostile_along(&mut state, "Goblin", (-1, 0), 2))
        .expect("room beside the hero");
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().started = start;
    let ring = game::Fx::Ripple {
        at: goblin,
        weight: game::Weight::Heavy,
    };
    harness.state_mut().effects.add(vec![ring], start, None);
    let (x, y, w, h) = region("map").unwrap();
    let (cw, ch) = AROUND;
    let around = (x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch);
    let frames = [300, 700, 1200, 1800].map(|ms| {
        set_clock(Some(start + Duration::from_millis(ms)));
        harness.step();
        crop(&harness.render().unwrap(), around)
    });
    set_clock(None);
    side_by_side(&frames)
}

/// The `grow` strip: on the first floor a goblin's blow at the hero is
/// dodged, which raises Dodge (fed by hand): the blow at its contact, then the
/// rise "dodge 4" over the hero at 0.2, 0.6 and 1.0 s of its 1.2.
fn grow_sheet() -> RgbaImage {
    use crate::fx::CONTACT;
    let start = Instant::now();
    set_clock(Some(start));
    let setup = setup("shot-grow");
    let mut state = first_floor(&setup);
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    let middle = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| (-2..=3).all(|dx| (-1..=1).all(|dy| open(x + dx, y + dy))))
        .min_by_key(|&(x, y)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("open ground");
    game::testing::put_player(&mut state, middle);
    // A turn to see from the new tile, before the goblin is there to strike.
    game::take_turn(&mut state, game::PlayerAction::Wait);
    let goblin = game::testing::hostile_along(&mut state, "Goblin", (1, 0), 1).unwrap();
    let layers = render_layers(&state, 40, 30, Flicker::at(0.0));
    let seq = |at| {
        let creature = layers.creatures.iter().find(|creature| creature.at == at);
        creature.expect("in view").who
    };
    let turn = vec![
        game::Fx::Strike {
            who: seq(goblin),
            whom: seq(middle),
            from: goblin,
            at: middle,
            weight: game::Weight::Light,
        },
        game::Fx::Grew {
            at: middle,
            skill: "dodge".to_string(),
            level: 4,
        },
        game::Fx::Outcome {
            at: middle,
            kind: game::Outcome::Dodge,
        },
    ];
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().started = start;
    let timed = harness.state_mut().effects.add(turn, start, None);
    let rises = timed[1].times.as_ref().expect("the rise is planned").start;
    let ms = Duration::from_millis;
    let times = [
        CONTACT + ms(40),
        rises + ms(200),
        rises + ms(600),
        rises + ms(1000),
    ];
    let (x, y, w, h) = region("map").unwrap();
    let (cw, ch) = AROUND;
    let around = (x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch);
    let frames: Vec<RgbaImage> = times
        .iter()
        .map(|&at| {
            set_clock(Some(start + at));
            harness.step();
            crop(&harness.render().unwrap(), around)
        })
        .collect();
    set_clock(None);
    side_by_side(&frames)
}

/// The `vanish` strip: on the first floor two forfeited finds beside the hero
/// (fed by hand) fade out in their own colours, at 0, 0.1, 0.2 and 0.3 s of
/// their 0.4.
fn vanish_sheet() -> RgbaImage {
    let start = Instant::now();
    set_clock(Some(start));
    let setup = setup("shot-vanish");
    let mut state = first_floor(&setup);
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    let middle = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| (-2..=2).all(|dx| (-1..=1).all(|dy| open(x + dx, y + dy))))
        .min_by_key(|&(x, y)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("open ground");
    game::testing::put_player(&mut state, middle);
    game::take_turn(&mut state, game::PlayerAction::Wait);
    let lying = |glyph, fg| game::Cell {
        glyph,
        fg,
        bg: game::Rgb(0, 0, 0),
        sprite: None,
    };
    let turn = vec![
        game::Fx::Vanish {
            at: (middle.0 - 1, middle.1 - 1),
            glyph: lying('/', game::Rgb(200, 200, 210)),
        },
        game::Fx::Vanish {
            at: (middle.0 + 1, middle.1 - 1),
            glyph: lying('!', game::Rgb(230, 120, 40)),
        },
    ];
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().started = start;
    harness.state_mut().effects.add(turn, start, None);
    let ms = Duration::from_millis;
    let times = [ms(0), ms(100), ms(200), ms(300)];
    let (x, y, w, h) = region("map").unwrap();
    let (cw, ch) = AROUND;
    let around = (x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch);
    let frames: Vec<RgbaImage> = times
        .iter()
        .map(|&at| {
            set_clock(Some(start + at));
            harness.step();
            crop(&harness.render().unwrap(), around)
        })
        .collect();
    set_clock(None);
    side_by_side(&frames)
}

fn side_by_side(frames: &[RgbaImage]) -> RgbaImage {
    const GAP: u32 = 2;
    let (w, h) = frames.first().map_or((0, 0), RgbaImage::dimensions);
    let count = u32::try_from(frames.len()).unwrap();
    let mut sheet = RgbaImage::from_pixel(
        count * w + count.saturating_sub(1) * GAP,
        h,
        image::Rgba([128, 128, 128, 255]),
    );
    for (k, frame) in (0..).zip(frames) {
        image::imageops::replace(&mut sheet, frame, i64::from(k * (w + GAP)), 0);
    }
    sheet
}

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(std::env::var("GUI_SCREENSHOTS").expect("GUI_SCREENSHOTS=<dir>"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `GUI_SHOTS` (comma-separated), or every shot.
fn chosen() -> Vec<&'static str> {
    match std::env::var("GUI_SHOTS") {
        Ok(names) if !names.is_empty() => names
            .split(',')
            .map(|name| {
                *SHOTS
                    .iter()
                    .find(|shot| **shot == name)
                    .unwrap_or_else(|| panic!("no shot {name:?}; shots: {SHOTS:?}"))
            })
            .collect(),
        _ => SHOTS.to_vec(),
    }
}

fn save(dir: &Path, name: &str, image: &RgbaImage) {
    image.save(dir.join(format!("{name}.png"))).unwrap();
}

/// Renders the shots `GUI_SHOTS` names (all by default) into
/// `GUI_SCREENSHOTS`, cropped to `GUI_CROP` (`map`, `side`, `bottom`; the
/// whole window by default). `fx` is a strip of frames of the effects
/// animating, cropped around the player.
/// With `GUI_CHECK=1` each is also compared with its reference in
/// `gui/tests/snapshots/` (whole window; `fx` as is). Needs a GPU, so it only runs when asked.
#[test]
#[ignore = "needs a GPU; run through scripts/shots.sh"]
fn screenshots() {
    let dir = out_dir();
    let crop_to = std::env::var("GUI_CROP").unwrap_or_else(|_| "all".into());
    let region = region(&crop_to).unwrap_or_else(|| panic!("no region {crop_to:?}"));
    let check = std::env::var("GUI_CHECK").is_ok_and(|value| value == "1");
    // Why threads: each shot builds its own window from a fresh game, and the
    // frozen clock is per thread (`set_clock`), so shots are independent;
    // one after another they took 25 s.
    let names = chosen();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut failed: Vec<String> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(names.len()))
            .map(|_| {
                scope.spawn(|| {
                    let mut failed = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&name) = names.get(i) else { break };
                        if let Err(err) = shoot(&dir, name, region, check) {
                            failed.push(err);
                        }
                    }
                    failed
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect()
    });
    failed.sort();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Renders one shot, saves it, and compares it with its reference if `check`.
fn shoot(dir: &Path, name: &str, region: (f32, f32, f32, f32), check: bool) -> Result<(), String> {
    {
        let image = match name {
            "fx" => fx_sheet(),
            "light" => light_sheet(),
            "sway" => sway_sheet(),
            "slide" => slide_sheet(),
            "blow" => strike_sheet(false),
            "dying" => strike_sheet(true),
            "ground" => ground_sheet(),
            "dust" => dust_sheet(),
            "embers" => embers_sheet(),
            "boulders" => boulders_sheet(),
            "slits" => slits_sheet(),
            "sconce" => sconce_sheet(),
            "grow" => grow_sheet(),
            "vanish" => vanish_sheet(),
            "opening" => opening_sheet(),
            "mirror-7" => mirror_sheet(7),
            "mirror-9" => mirror_sheet(9),
            "ripple" => ripple_sheet(),
            "scene-narrate" | "scene-say" | "scene-walk" => scene_shot(name),
            "notice-idea" | "notice-sign" => notice_shot(name),
            // Cropped to the figure round the hero in the map's middle.
            "barricade" | "dark" => {
                let (x, y, w, h) = self::region("map").unwrap();
                let (cw, ch) = (320.0, 200.0);
                crop(
                    &scene(name).render().unwrap(),
                    (x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch),
                )
            }
            "figure-pillars" | "figure-pool" | "figure-stairs" => {
                let (x, y, w, h) = self::region("map").unwrap();
                let (cw, ch) = FIGURE_VIEW;
                crop(
                    &scene(name).render().unwrap(),
                    (x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch),
                )
            }
            _ => crop(&scene(name).render().unwrap(), region),
        };
        save(dir, name, &image);
        if check && let Err(err) = compare(name, &image) {
            return Err(format!("{name}: {err}"));
        }
    }
    Ok(())
}

/// Where the reference shots live, beside their diffs on a mismatch.
fn references() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots")
}

/// `image` against its reference (`UPDATE_SNAPSHOTS=1` rewrites a
/// mismatching one). On a mismatch `<name>.diff.png` shows what changed.
fn compare(name: &str, image: &RgbaImage) -> Result<(), String> {
    let options = egui_kittest::SnapshotOptions::new().output_path(references());
    egui_kittest::try_image_snapshot_options(image, name, &options).map_err(|err| err.to_string())
}

/// The `embers` strip: the hero with the held torch in the open, three frames
/// at 6.0, 6.7 and 7.4 s on the stopped clock (the flame already shedding
/// steadily; at 0 s none is born yet), each cropped to 5 × 4 tiles with the
/// hero's tile at the bottom centre.
fn embers_sheet() -> RgbaImage {
    let start = Instant::now();
    set_clock(Some(start));
    let setup = setup("shot-embers");
    let mut state = first_floor(&setup);
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    let middle = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| (-4..=5).all(|dx| (-4..=3).all(|dy| open(x + dx, y + dy))))
        .min_by_key(|&(x, y)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("open ground");
    game::testing::put_player(&mut state, middle);
    // The baseline palette, so the embers show their light's own tint; the
    // phase stays the Embers one.
    state.phase = "Embers".into();
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().started = start;
    harness.state_mut().effects.no_embers = false;
    harness
        .state_mut()
        .game_mut()
        .unwrap()
        .session
        .look_state_mut()
        .baseline = true;
    let (x, y, w, h) = region("map").unwrap();
    let around = (
        x + w / 2.0 - 2.0 * 18.0,
        y + h / 2.0 - 3.0 * 18.0,
        5.0 * 18.0,
        4.0 * 18.0,
    );
    let mut frames = Vec::new();
    for at in [6000, 6700, 7400].map(Duration::from_millis) {
        set_clock(Some(start + at));
        harness.step();
        frames.push(crop(&harness.render().unwrap(), around));
    }
    set_clock(None);
    side_by_side(&frames)
}

/// The `dust` strip: the hero in the open on the first floor, in the
/// Stillness, the map around the pool of their light. Five frames: at 0, 4 and
/// 8 s (the motes drifting, none outside the light), then the hero steps east
/// at 8 s: mid step and just after, the motes near them turning aside.
fn dust_sheet() -> RgbaImage {
    let start = Instant::now();
    set_clock(Some(start));
    let setup = setup("shot-dust");
    let mut state = first_floor(&setup);
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    let middle = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| (-4..=5).all(|dx| (-3..=3).all(|dy| open(x + dx, y + dy))))
        .min_by_key(|&(x, y)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("open ground");
    game::testing::put_player(&mut state, middle);
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().started = start;
    harness.state_mut().effects.no_weather = false;
    let (x, y, w, h) = region("map").unwrap();
    let around = (
        x + w / 2.0 - 6.0 * 18.0,
        y + h / 2.0 - 4.0 * 18.0,
        13.0 * 18.0,
        9.0 * 18.0,
    );
    let mut frames = Vec::new();
    let stepped = Duration::from_secs(8);
    for at in [0, 4000, 8000, 8045, 8300].map(Duration::from_millis) {
        set_clock(Some(start + at));
        harness.step();
        frames.push(crop(&harness.render().unwrap(), around));
        if at == stepped {
            type_text(&mut harness, "l");
        }
    }
    set_clock(None);
    side_by_side(&frames)
}

/// The `ground` strip: on the first floor, a pool of twelve tiles north-east
/// of the hero and a patch of grass west, both laid by hand (the fixture floor
/// has neither where the hero can be put). Six frames: the pool at 0, 2 and 4 s
/// (its tiles out of step), then the hero steps west off the grass at 4 s: mid
/// step, the grass they left leaned, and upright again.
fn ground_sheet() -> RgbaImage {
    let start = Instant::now();
    set_clock(Some(start));
    let setup = setup("shot-ground");
    let mut state = first_floor(&setup);
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    let middle = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| (-4..=5).all(|dx| (-3..=1).all(|dy| open(x + dx, y + dy))))
        .min_by_key(|&(x, y)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("open ground");
    for dx in 2..=5 {
        for dy in -3..=-1 {
            state
                .board
                .terrain
                .set(middle.0 + dx, middle.1 + dy, game::Tile::DeepWater);
        }
    }
    for dx in -2..=0 {
        for dy in 0..=1 {
            state
                .board
                .terrain
                .set(middle.0 + dx, middle.1 + dy, game::Tile::Grass);
        }
    }
    game::testing::put_player(&mut state, middle);
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().started = start;
    let (x, y, w, h) = region("map").unwrap();
    // The hero stands at the middle of the map; a tile is 18 px.
    let around = (
        x + w / 2.0 - 4.0 * 18.0,
        y + h / 2.0 - 4.0 * 18.0,
        10.0 * 18.0,
        7.0 * 18.0,
    );
    let mut frames = Vec::new();
    let stepped = Duration::from_secs(4);
    let times = [0, 2000, 4000, 4045, 4200, 4500].map(Duration::from_millis);
    for at in times {
        set_clock(Some(start + at));
        if at == stepped {
            harness.step();
            frames.push(crop(&harness.render().unwrap(), around));
            type_text(&mut harness, "h");
            continue;
        }
        harness.step();
        frames.push(crop(&harness.render().unwrap(), around));
    }
    set_clock(None);
    side_by_side(&frames)
}

/// The `sconce` shot: on the castle's first floor (`Masonry` walls), a wall
/// sconce mounted by hand in a straight run of wall north of the hero (the
/// frozen fixture data has no fixture), so the sconce is judged over its wall
/// and its light on the floor below it (docs/plans/fixed-lights.md, slice 4).
fn sconce_sheet() -> RgbaImage {
    set_clock(Some(Instant::now()));
    let setup = setup("shot-sconce");
    let blueprints = game::assembly::content::load(&setup.data_dir).unwrap();
    let mut state = game::start::new(3, blueprints).unwrap();
    // Along the clearing's row 4 to the castle's entrance (data/camp.ron), then down.
    let path = [
        (game::Dir::N, 2),
        (game::Dir::W, 14),
        (game::Dir::N, 1),
        (game::Dir::W, 1),
    ];
    for (dir, times) in path {
        for _ in 0..times {
            game::take_turn(&mut state, game::PlayerAction::Move(dir));
        }
    }
    game::take_turn(&mut state, game::PlayerAction::Descend);
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    let wall = |x: i32, y: i32| terrain.get(x, y) == Some(&game::Tile::Wall);
    let sconce = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            (-3..=3).all(|dx| wall(x + dx, y) && (1..=3).all(|dy| open(x + dx, y + dy)))
        })
        .min_by_key(|&(x, y)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("a straight wall over open floor");
    game::testing::mount_sconce(&mut state, sconce);
    // The hero's torch is put out: the pool in the shot is the sconce's alone.
    game::testing::snuff_held_lights(&mut state);
    game::testing::put_player(&mut state, (sconce.0, sconce.1 + 3));
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness
        .state_mut()
        .game_mut()
        .unwrap()
        .session
        .look_state_mut()
        .baseline = true;
    harness.step();
    let (x, y, w, h) = region("map").unwrap();
    // The hero stands at the middle of the map, the sconce three tiles north;
    // a tile is 18 px. The crop takes the sconce's whole pool (radius 6).
    let around = (
        x + w / 2.0 - 7.5 * 18.0,
        y + h / 2.0 - 7.5 * 18.0,
        15.0 * 18.0,
        10.0 * 18.0,
    );
    let image = crop(&harness.render().unwrap(), around);
    set_clock(None);
    image
}

/// The `slits` shot: a wall with one arrow slit, a goblin seen through it
/// (docs/plans/dungeon-identity.md).
fn slits_sheet() -> RgbaImage {
    set_clock(Some(Instant::now()));
    let setup = setup("shot-slits");
    let mut state = first_floor(&setup);
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    let middle = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| (-3..=5).all(|dx| (-2..=2).all(|dy| open(x + dx, y + dy))))
        .min_by_key(|&(x, y)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("open ground");
    // A goblin four tiles east, then a wall between with one slit in it.
    game::testing::put_player(&mut state, middle);
    game::testing::hostile_along(&mut state, "Goblin", (1, 0), 4).expect("room for a goblin");
    for dy in -2..=2 {
        let tile = if dy == 0 {
            game::Tile::Slit
        } else {
            game::Tile::Wall
        };
        state.board.terrain.set(middle.0 + 2, middle.1 + dy, tile);
    }
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.step();
    let (x, y, w, h) = region("map").unwrap();
    // The hero stands at the middle of the map; a tile is 18 px.
    let around = (
        x + w / 2.0 - 2.0 * 18.0,
        y + h / 2.0 - 3.0 * 18.0,
        9.0 * 18.0,
        6.0 * 18.0,
    );
    let image = crop(&harness.render().unwrap(), around);
    set_clock(None);
    image
}

/// The `boulders` shot: on the first floor, two boulders east of the hero and
/// two rubble tiles west, laid by hand (the frozen fixture floor has none), so
/// the boulder is judged beside the rubble it is drawn after.
fn boulders_sheet() -> RgbaImage {
    set_clock(Some(Instant::now()));
    let setup = setup("shot-boulders");
    let mut state = first_floor(&setup);
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    let middle = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| (-3..=3).all(|dx| (-2..=2).all(|dy| open(x + dx, y + dy))))
        .min_by_key(|&(x, y)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("open ground");
    for (dx, dy) in [(2, 0), (3, -1)] {
        state
            .board
            .terrain
            .set(middle.0 + dx, middle.1 + dy, game::Tile::Boulder);
    }
    for (dx, dy) in [(-2, 0), (-3, -1)] {
        state
            .board
            .terrain
            .set(middle.0 + dx, middle.1 + dy, game::Tile::Rubble);
    }
    game::testing::put_player(&mut state, middle);
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.step();
    let (x, y, w, h) = region("map").unwrap();
    // The hero stands at the middle of the map; a tile is 18 px.
    let around = (
        x + w / 2.0 - 4.0 * 18.0,
        y + h / 2.0 - 3.0 * 18.0,
        9.0 * 18.0,
        6.0 * 18.0,
    );
    let image = crop(&harness.render().unwrap(), around);
    set_clock(None);
    image
}
