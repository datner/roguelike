//! The sheet and the fight, as WAVs to play (docs/plans/sound.md, slice 2):
//! `scripts/hear.sh` runs `hear` in release, which writes `cues.wav` (every
//! cue in `Cue::ALL`'s order, then the room tone alone) and `fight.wav` (a
//! short fight on the fixture floor through `sound::soundings`, the room tone
//! under it) through the offline mixer, and prints each sound's numbers.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use game::{Dir, Flicker, PlayerAction, render_layers};

use crate::fx::Effects;
use crate::sound::air::{drips, mix_with_air};
use crate::sound::mix::{mix, wav};
use crate::sound::recipe::{Bank, Frames, RATE, STILL};
use crate::sound::{Cue, Ear, Sounding, Track, soundings};
use crate::testing::setup;

/// The gap after one cue ends before the next starts, and the least from one
/// start to the next.
const GAP: Duration = Duration::from_millis(500);
const APART: Duration = Duration::from_secs(1);
/// The room tone alone, after the cues.
const AIR_ALONE: Duration = Duration::from_secs(10);
/// The fight's turns, and the least a turn lasts: a hand's pace.
const TURNS: usize = 40;
const PACE: Duration = Duration::from_millis(500);
/// How far off the goblins start.
const REACH: i32 = 6;

fn line(name: &str, frames: &Frames) -> String {
    format!(
        "{name:<11} {:>6.0} ms  peak {:.3}  rms {:>6.1} dB  {:>6.0} crossings/s",
        frames.duration_ms(),
        frames.peak(),
        frames.rms_db(),
        frames.crossings()
    )
}

fn write(dir: &std::path::Path, name: &str, frames: &Frames) {
    assert!(frames.peak() < 1.0, "{name} clips: peak {}", frames.peak());
    std::fs::write(dir.join(name), wav(frames)).unwrap();
    println!(
        "{name}: {:.1} s, peak {:.3}, rms {:.1} dB",
        frames.duration_ms() / 1000.0,
        frames.peak(),
        frames.rms_db()
    );
}

/// Every cue on its own, a second apart or more, then the air alone.
fn sheet(bank: &Bank) -> Frames {
    let mut start = Duration::ZERO;
    let mut sheet = Vec::new();
    for cue in Cue::ALL {
        let track = if cue == Cue::Heard {
            Track::Heard
        } else {
            Track::Events
        };
        println!("{:>6.2} s  {}", start.as_secs_f32(), cue.name());
        sheet.push(Sounding {
            cue,
            start,
            level: 1.0,
            pan: 0.0,
            pitch: 1.0,
            track,
        });
        let length = Duration::from_secs_f32(bank.cue(cue).duration_ms() / 1000.0);
        start += APART.max(length + GAP);
    }
    let mut events = mix(&sheet, bank, None, start);
    println!(
        "{:>6.2} s  {STILL} (the room tone, alone)",
        start.as_secs_f32()
    );
    let air = mix(&[], bank, bank.air(STILL), AIR_ALONE);
    events.frames.extend(air.frames);
    events
}

/// The nearest creature to the visitor, from what `game` draws.
fn towards_nearest(state: &game::GameState) -> Option<(i32, i32)> {
    let layers = render_layers(state, 60, 30, Flicker::at(0.0));
    let me = layers
        .creatures
        .iter()
        .find(|creature| Some(creature.who) == layers.player)?
        .at;
    let at = layers
        .creatures
        .iter()
        .filter(|creature| Some(creature.who) != layers.player)
        .map(|creature| creature.at)
        .min_by_key(|at| (at.0 - me.0).abs().max((at.1 - me.1).abs()))?;
    Some((at.0 - me.0, at.1 - me.1))
}

/// Two goblins coming along two lines; the hero waits, then strikes.
fn fight(bank: &Bank) -> Frames {
    let setup = setup("hear");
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
    for dir in lines {
        assert!(game::testing::hostile_along(&mut state, "Goblin", dir, REACH).is_some());
    }
    game::take_turn(&mut state, PlayerAction::Wait);
    game::fx::take_fx(&mut state);
    let base = Instant::now();
    let mut clock = Duration::from_millis(500);
    let mut effects = Effects::default();
    let mut all = Vec::new();
    for turn in 0..TURNS {
        let Some(ear) = Ear::of(&state) else { break };
        let action = match towards_nearest(&state) {
            Some((dx, dy)) if dx.abs().max(dy.abs()) <= 1 => {
                let dir = match (dx.signum(), dy.signum()) {
                    (0, -1) => Dir::N,
                    (0, 1) => Dir::S,
                    (-1, 0) => Dir::W,
                    (1, 0) => Dir::E,
                    (-1, -1) => Dir::NW,
                    (1, -1) => Dir::NE,
                    (-1, 1) => Dir::SW,
                    _ => Dir::SE,
                };
                PlayerAction::Move(dir)
            }
            // Wait for what is coming.
            _ => PlayerAction::Wait,
        };
        game::take_turn(&mut state, action);
        effects.player = game::fx::player(&state);
        let timed = effects.add(game::fx::take_fx(&mut state), base + clock, None);
        let heard = soundings(&timed, &ear, &state.board.terrain, false);
        let last = timed
            .iter()
            .filter_map(|timed| timed.times.as_ref().map(|times| times.end))
            .max()
            .unwrap_or_default();
        for sounding in &heard {
            println!(
                "turn {turn:>2} {:>6.2} s  {:<10} level {:.2} pan {:+.2}",
                (clock + sounding.start).as_secs_f32(),
                sounding.cue.name(),
                sounding.level,
                sounding.pan
            );
        }
        let over = heard.iter().any(|sounding| sounding.cue == Cue::End);
        all.extend(heard.into_iter().map(|sounding| Sounding {
            start: clock + sounding.start,
            ..sounding
        }));
        effects.update(base + clock + last + Duration::from_secs(2));
        clock += PACE.max(last + Duration::from_millis(150));
        if over {
            break;
        }
    }
    let length = clock + Duration::from_secs(2);
    println!(
        "the drips of the air: {:?}",
        drips(length)
            .iter()
            .map(|drip| drip.start.as_secs_f32())
            .collect::<Vec<_>>()
    );
    mix_with_air(&all, bank, STILL, length)
}

/// Writes the two WAVs to `GUI_HEAR_DIR`; `scripts/hear.sh` runs it.
#[test]
#[ignore = "writes WAVs; run through scripts/hear.sh"]
fn hear() {
    let dir = PathBuf::from(std::env::var("GUI_HEAR_DIR").expect("GUI_HEAR_DIR=<dir>"));
    std::fs::create_dir_all(&dir).unwrap();
    let bank = Bank::new(RATE).unwrap();
    for cue in Cue::ALL {
        println!("{}", line(cue.name(), bank.cue(cue)));
    }
    if let Some(air) = bank.air(STILL) {
        println!("{}", line(STILL, air));
    }
    write(&dir, "cues.wav", &sheet(&bank));
    write(&dir, "fight.wav", &fight(&bank));
}
