//! The 0.0 gate's capture and the frame time (docs/plans/motion.md, slice 7). Both drive the headless window on a stepped clock; neither runs in the default test run (`scripts/capture.sh`, and `cargo test -p gui --release frame_time -- --ignored --nocapture`).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use egui_kittest::Harness;

use super::*;
use crate::sound::air::mix_with_air;
use crate::sound::mix::wav;
use crate::sound::player::{Device, Play, Player, lengths};
use crate::sound::recipe::{Bank, RATE, STILL};
use crate::sound::{Cue, Sounding, Track};
use crate::testing::{harness, set_clock, setup, type_text};

/// The window's ear without a speaker: every cue the `Player` starts, with the
/// time the stepped clock showed (`now`, set by the capture before each frame),
/// so the capture hears what the window would, cap and merging included.
#[derive(Default)]
struct Collect {
    now: Rc<Cell<Duration>>,
    heard: Rc<RefCell<Vec<(u64, Sounding)>>>,
}

impl Device for Collect {
    fn play(&mut self, play: Play) -> Option<u64> {
        let mut heard = self.heard.borrow_mut();
        let id = heard.len() as u64;
        heard.push((
            id,
            Sounding {
                cue: play.cue,
                start: self.now.get(),
                level: play.level,
                pan: play.pan,
                pitch: play.pitch,
                track: play.track,
            },
        ));
        Some(id)
    }
    /// The cap's cut: the mixer cannot fade a sound out early, so it is dropped.
    fn stop(&mut self, id: u64) {
        self.heard.borrow_mut().retain(|(at, _)| *at != id);
    }
    fn mute(&mut self, _: bool) {}
    fn air(&mut self, _: Option<&str>) {}
    fn fade(&mut self, track: Track, to: f32, over: Duration) {
        println!(
            "{:>6.2} s  fade {track:?} to {to} over {over:?}",
            self.now.get().as_secs_f32()
        );
    }
}

/// Thirty seconds at 30 frames a second.
const FRAMES: u32 = 900;
const FPS: f64 = 30.0;
/// A key is due this often once the fight starts: the pace of a hand, slow
/// enough that every blow plays out before the next key cuts it.
const KEY_EVERY: u32 = 15;
/// The capture opens on the hero standing in the held light, the dust and the
/// water the only things moving.
const IDLE_FRAMES: u32 = 90;

/// The first floor, the hero on open ground with a goblin coming along
/// one line, saved and opened with every motion on and the dust
/// showing (`testing::harness` turns it off for the shots).
fn fight_window(name: &str, start: Instant) -> Harness<'static, App> {
    let setup = setup(name);
    let mut state = super::shots::first_floor(&setup);
    let (w, h) = (state.board.terrain.width, state.board.terrain.height);
    let terrain = state.board.terrain.clone();
    let open = |x: i32, y: i32| game::Tile::is_open(terrain.get(x, y));
    let clear = |(x, y): (i32, i32), (dx, dy): (i32, i32)| {
        (1..=REACH).all(|k| open(x + dx * k, y + dy * k))
    };
    let dirs = [
        (1, 0),
        (-1, 0),
        (0, -1),
        (0, 1),
        (1, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
    ];
    let (middle, lines) = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter_map(|at| {
            let mut found = dirs.into_iter().filter(|&dir| clear(at, dir));
            Some((at, [found.next()?, found.next()?]))
        })
        .min_by_key(|&((x, y), _)| (x - w / 2).abs() + (y - h / 2).abs())
        .expect("open ground with two lines");
    game::testing::put_player(&mut state, middle);
    for dir in &lines[..1] {
        assert!(game::testing::hostile_along(&mut state, "Goblin", *dir, REACH).is_some());
    }
    // A turn to see from the new tile.
    game::take_turn(&mut state, game::PlayerAction::Wait);
    std::fs::create_dir_all(&setup.saves_dir).unwrap();
    let save = front::saves::path(&setup.saves_dir, "hero").unwrap();
    std::fs::write(save, game::save::to_ron(&state).unwrap()).unwrap();
    let mut harness = harness(App::new(setup, Some("hero".into())));
    harness.state_mut().started = start;
    harness.state_mut().effects.no_weather = false;
    harness
}

/// How far off the goblins start: far enough to be seen coming.
const REACH: i32 = 7;

/// The hand on the keys: strike what is next to the hero, wait for what is
/// coming, explore when nothing is. Reads only what `game` draws.
fn fight_key(app: &App) -> &'static str {
    let Some(game) = app.game() else { return "." };
    let state = game.session.state();
    let layers = render_layers(state, 60, 30, Flicker::at(0.0));
    let Some(me) = layers
        .creatures
        .iter()
        .find(|creature| Some(creature.who) == layers.player)
        .map(|creature| creature.at)
    else {
        return ".";
    };
    let nearest = layers
        .creatures
        .iter()
        .filter(|creature| Some(creature.who) != layers.player)
        .map(|creature| creature.at)
        .min_by_key(|at| (at.0 - me.0).abs().max((at.1 - me.1).abs()));
    let Some(at) = nearest else { return "x" };
    let (dx, dy) = (at.0 - me.0, at.1 - me.1);
    // Wait for what is coming; follow what is close and drawing off.
    if dx.abs().max(dy.abs()) > 4 {
        return ".";
    }
    match (dx.signum(), dy.signum()) {
        (0, -1) => "k",
        (0, 1) => "j",
        (-1, 0) => "h",
        (1, 0) => "l",
        (-1, -1) => "y",
        (1, -1) => "u",
        (-1, 1) => "b",
        _ => "n",
    }
}

/// Plays a fight on the first floor by keys and writes each frame as
/// `<dir>/NNNN.png`; `scripts/capture.sh` joins them. A hand's pace: a key
/// every half second from the fourth second, waiting for the goblins to come,
/// striking when they are next to the hero, exploring when none is left.
#[test]
#[ignore = "needs a GPU; run through scripts/capture.sh"]
fn capture() {
    let dir = PathBuf::from(std::env::var("GUI_CAPTURE_DIR").expect("GUI_CAPTURE_DIR=<dir>"));
    std::fs::create_dir_all(&dir).unwrap();
    let start = Instant::now();
    set_clock(Some(start));
    let mut harness = fight_window("capture", start);
    let bank = Bank::new(RATE).unwrap();
    let device = Collect::default();
    let (clock, heard) = (device.now.clone(), device.heard.clone());
    harness
        .state_mut()
        .set_sound(Player::new(Box::new(device), lengths(&bank)));
    for frame in 0..FRAMES {
        let at = Duration::from_secs_f64(f64::from(frame) / FPS);
        clock.set(at);
        set_clock(Some(start + at));
        let auto = harness
            .state()
            .game()
            .is_some_and(|game| game.session.auto().is_some());
        if frame >= IDLE_FRAMES && frame % KEY_EVERY == 0 && !auto {
            let key = fight_key(harness.state());
            println!("frame {frame}: {key}");
            type_text(&mut harness, key);
        } else {
            harness.step();
        }
        let image = harness.render().unwrap();
        image.save(dir.join(format!("{frame:04}.png"))).unwrap();
    }
    set_clock(None);
    // The air's drips are laid by the mixer from the clip's zero, as the
    // player times them from the air's start (the first frame).
    let sounds: Vec<Sounding> = heard
        .borrow()
        .iter()
        .map(|(_, sounding)| *sounding)
        .filter(|sounding| sounding.cue != Cue::Drip)
        .collect();
    for sounding in &sounds {
        println!(
            "{:>6.2} s  {:<10} level {:.2} pan {:+.2}",
            sounding.start.as_secs_f32(),
            sounding.cue.name(),
            sounding.level,
            sounding.pan
        );
    }
    let length = Duration::from_secs_f64(f64::from(FRAMES) / FPS);
    let frames = mix_with_air(&sounds, &bank, STILL, length);
    println!(
        "drips: {:?}",
        crate::sound::air::drips(length)
            .iter()
            .map(|drip| drip.start.as_secs_f32())
            .collect::<Vec<_>>()
    );
    println!(
        "played drips: {:?}",
        heard
            .borrow()
            .iter()
            .filter(|(_, sounding)| sounding.cue == Cue::Drip)
            .map(|(_, sounding)| sounding.start.as_secs_f32())
            .collect::<Vec<_>>()
    );
    println!(
        "audio {:.3} s, peak {:.3}, rms {:.1} dB",
        frames.duration_ms() / 1000.0,
        frames.peak(),
        frames.rms_db()
    );
    std::fs::write(dir.join("capture.wav"), wav(&frames)).unwrap();
}

/// The CPU cost of building a frame on a full map view with every motion in
/// play: a slide with the view lagging (the map drawn twice, margined), water
/// and grass in view, dust on. The headless window has no GPU, so this is the
/// frame's shapes built, not tessellated or painted (ADR 0031's ~8 ms). Run in release.
#[test]
#[ignore = "timing; run in release, see the doc comment"]
fn frame_time() {
    for still in [false, true] {
        let start = Instant::now();
        set_clock(Some(start));
        let mut harness = fight_window("frame-time", start);
        harness.state_mut().effects.still = still;
        let mut times = Vec::new();
        for k in 0..400_u32 {
            let at = start + Duration::from_millis(u64::from(k) * 100);
            set_clock(Some(at));
            type_text(&mut harness, if k % 2 == 0 { "l" } else { "h" });
            // A heavy ring a frame, so several are spreading at once.
            let hero = harness
                .state()
                .game()
                .and_then(|game| game::fx::player_at(game.session.state()));
            if let Some(hero) = hero {
                let ring = game::Fx::Ripple {
                    at: hero,
                    weight: game::Weight::Heavy,
                };
                harness.state_mut().effects.add(vec![ring], at, None);
            }
            // Mid-slide: the creatures and the view in motion.
            set_clock(Some(at + Duration::from_millis(45)));
            let begun = Instant::now();
            harness.step();
            times.push(begun.elapsed());
        }
        set_clock(None);
        times.sort();
        let at = |p: usize| times[times.len() * p / 100 - usize::from(p == 100)];
        println!(
            "frame time, still {still}, over {} frames: median {:?}, p95 {:?}, max {:?}",
            times.len(),
            at(50),
            at(95),
            at(100)
        );
    }
}
