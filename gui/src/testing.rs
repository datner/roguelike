//! Test helpers: a game set up from the real data, and the app in a headless window (`egui_kittest`), fed key and pointer events like eframe does.

use std::cell::Cell;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use eframe::egui::{self, Event};
use egui_kittest::Harness;
use front::input::{Input, SceneInput};
use front::title::Setup;
use game::Tick;

use crate::app::App;
use crate::input::presses;

thread_local! {
    /// The time the window's frames see, when a test sets one.
    static CLOCK: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Freezes the window's clock at `at` (or lets it run with `None`), so a
/// test can render an animation at chosen moments. Per test thread.
pub fn set_clock(at: Option<Instant>) {
    CLOCK.with(|clock| clock.set(at));
}

fn clock() -> Instant {
    CLOCK.with(Cell::get).unwrap_or_else(Instant::now)
}

/// The test window's size: `main`'s default window.
pub const WINDOW: egui::Vec2 = egui::vec2(1360.0, 920.0);

/// A fresh saves directory per call, under the system temp dir. A counter
/// is in the name because the shots build the same scene (`floor`) from
/// several threads at once, and a shared directory made them wipe and
/// autosave over each other, so a shot drew another's state.
pub fn setup(name: &str) -> Setup {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, Ordering::Relaxed);
    let saves_dir = std::env::temp_dir().join(format!(
        "roguelike-gui-{}-{name}-{call}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&saves_dir);
    Setup {
        // Frozen content, so balance never moves a shot (`scripts/fixtures.sh`).
        data_dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/data"),
        saves_dir,
        seed: Some(3),
    }
}

pub fn now(app: &App) -> Tick {
    app.game().unwrap().session.state().now
}

/// The app in a headless window, fed key and pointer events like eframe
/// does. Fonts added in one pass apply from the next, as `main` adds
/// them before the first. The harness panics on a glyph no font has, so
/// every test through it also checks what it drew can be drawn.
pub fn window(name: &str) -> Harness<'static, App> {
    harness(App::new(setup(name), Some("hero".into())))
}

/// `window`, the hero starting as `origin` (`data/origins.ron`).
pub fn window_as(name: &str, origin: &str) -> Harness<'static, App> {
    harness(App::new_as(setup(name), "hero", Some(origin)))
}

/// `app` with the camp's scene skipped, as Esc would: a test's hero is a
/// lineage's first, so a new game opens on the scene, and a test about play
/// starts in play (the scene's flow is `front`'s tests).
pub fn past_scene(mut app: App) -> App {
    if let Some(game) = app.game_mut()
        && game.session.scene().is_some()
    {
        game.session.handle(Input::Scene(SceneInput::Skip));
    }
    app
}

/// Skips the camp's scene (`past_scene`), so shots and window tests open
/// in play as they did before it.
pub fn harness(app: App) -> Harness<'static, App> {
    harness_in_scene(past_scene(app))
}

/// `harness` without the skip: a new lineage's game stays on its scene.
pub fn harness_in_scene(mut app: App) -> Harness<'static, App> {
    // The shots predate dust; the `dust` strip turns it back on.
    app.effects.no_weather = true;
    // Likewise embers; the `embers` strip turns them back on.
    app.effects.no_embers = true;
    let mut fonts_installed = false;
    let mut harness = Harness::builder().with_size(WINDOW).build_ui_state(
        move |ui, app: &mut App| {
            if !fonts_installed {
                crate::theme::apply(ui.ctx());
                fonts_installed = true;
                ui.ctx().request_repaint();
                return;
            }
            let events = ui.input(|input| input.events.clone());
            let now = clock();
            app.update(&presses(&events), now);
            let inputs = app.show(ui, now);
            app.hear(inputs, now);
        },
        app,
    );
    harness.run();
    harness
}

pub fn type_text(harness: &mut Harness<'static, App>, text: &str) {
    harness.event(Event::Text(text.into()));
    harness.run();
}

/// A named key pressed and handled, as eframe sends it.
pub fn press_key(harness: &mut Harness<'static, App>, key: egui::Key) {
    press_key_with(harness, key, egui::Modifiers::NONE);
}

pub fn press_key_with(
    harness: &mut Harness<'static, App>,
    key: egui::Key,
    modifiers: egui::Modifiers,
) {
    harness.event(Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    });
    harness.run();
}

pub fn mode(harness: &Harness<'static, App>) -> String {
    format!("{:?}", harness.state().game().unwrap().session.mode())
}
