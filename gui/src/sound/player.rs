//! The player: a turn's soundings queued and started as each falls due on the
//! frame clock (docs/plans/sound.md, Cues are timed by the motion plan), the
//! cap of `AT_ONCE` held across turns, and the mute. It asks a `Device` to
//! play; the one that opens `kira` is `sound::device`, so everything here is
//! tested with a recording stand-in and no audio at all.

use std::time::{Duration, Instant};

use game::GameState;

use super::{AT_ONCE, Cue, Ear, Sounding, Track, soundings};
use crate::fx::Timed;
use crate::sound::recipe::Bank;

/// One cue to start now, as the device is asked: the sounding without its
/// start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Play {
    pub cue: Cue,
    pub track: Track,
    /// Gain on its track (`Sounding::level`).
    pub level: f32,
    /// −1 left to 1 right.
    pub pan: f32,
    /// A playback rate near 1.
    pub pitch: f32,
}

/// Where sound goes out. Slice 4 plays the air through the same seam.
pub trait Device {
    /// Starts `play`; an id to `stop` it by, if the device can.
    fn play(&mut self, play: Play) -> Option<u64>;
    /// Ends a sounding early, quickly faded: the cap's quietest.
    fn stop(&mut self, id: u64);
    /// Silences or restores everything sounding.
    fn mute(&mut self, muted: bool);
}

/// What sounds when there is no device (a headless machine, every test and
/// shot): nothing, and the game runs (Decisions, No device is not an error).
pub struct Silent;

impl Device for Silent {
    fn play(&mut self, _: Play) -> Option<u64> {
        None
    }
    fn stop(&mut self, _: u64) {}
    fn mute(&mut self, _: bool) {}
}

struct Queued {
    /// `None`: due at the next `update` (`Player::finish`).
    at: Option<Instant>,
    sounding: Sounding,
}

/// A sounding the device was asked to start, until its cue has run out.
struct Live {
    end: Instant,
    level: f32,
    id: Option<u64>,
}

pub struct Player {
    /// `None`: no device, so nothing is queued at all.
    device: Option<Box<dyn Device>>,
    /// How long each cue sounds at pitch 1, by `Cue as usize`.
    lengths: Vec<Duration>,
    queue: Vec<Queued>,
    live: Vec<Live>,
    muted: bool,
}

impl Player {
    /// No device: hears nothing, costs nothing.
    pub fn silent() -> Player {
        Player {
            device: None,
            lengths: Vec::new(),
            queue: Vec::new(),
            live: Vec::new(),
            muted: false,
        }
    }

    /// Plays through `device`; `lengths` is each cue's length, by `Cue as
    /// usize` (`lengths(&bank)`).
    pub fn new(device: Box<dyn Device>, lengths: Vec<Duration>) -> Player {
        Player {
            device: Some(device),
            lengths,
            ..Player::silent()
        }
    }

    /// Whether a device is behind it.
    pub fn is_open(&self) -> bool {
        self.device.is_some()
    }

    pub fn muted(&self) -> bool {
        self.muted
    }

    /// Mutes (what waits is dropped and what sounds is silenced) or unmutes
    /// (the next turn sounds; nothing past is replayed).
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if muted {
            self.queue.clear();
        }
        if let Some(device) = &mut self.device {
            device.mute(muted);
        }
    }

    /// Queues what a turn sounds like (`soundings`) from `now`. `turn` is
    /// what `Effects::add` returned for `state`'s turn.
    pub fn hear_turn(&mut self, turn: &[Timed], state: &GameState, still: bool, now: Instant) {
        if self.device.is_none() || self.muted || turn.is_empty() {
            return;
        }
        if let Some(ear) = Ear::of(state) {
            self.hear(soundings(turn, &ear, &state.map, still), now);
        }
    }

    /// Queues `soundings`, each due its `start` after `now`.
    pub fn hear(&mut self, soundings: Vec<Sounding>, now: Instant) {
        if self.device.is_none() || self.muted {
            return;
        }
        self.queue
            .extend(soundings.into_iter().map(|sounding| Queued {
                at: Some(now + sounding.start),
                sounding,
            }));
    }

    /// Any input finishes the motion; what waits of a finished turn starts at
    /// once rather than being dropped, as motion off does.
    pub fn finish(&mut self) {
        for queued in &mut self.queue {
            queued.at = None;
        }
    }

    /// Starts what has fallen due by `now`, in order of its time.
    pub fn update(&mut self, now: Instant) {
        let Some(device) = &mut self.device else {
            return;
        };
        if self.queue.is_empty() {
            return;
        }
        let (mut due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.queue)
            .into_iter()
            .partition(|queued| queued.at.is_none_or(|at| at <= now));
        self.queue = waiting;
        // Stable, so what is due at once keeps the turn's order.
        due.sort_by_key(|queued| queued.at.unwrap_or(now));
        for Queued { sounding, .. } in due {
            self.live.retain(|live| live.end > now);
            if self.live.len() >= AT_ONCE {
                // A ninth drops the quietest of the nine: the new one if it is
                // not louder than all eight, else the quietest sounding.
                let Some((quietest, live)) = self
                    .live
                    .iter()
                    .enumerate()
                    .min_by(|a, b| a.1.level.total_cmp(&b.1.level))
                else {
                    continue;
                };
                if sounding.level <= live.level {
                    continue;
                }
                if let Some(id) = live.id {
                    device.stop(id);
                }
                self.live.swap_remove(quietest);
            }
            let id = device.play(Play {
                cue: sounding.cue,
                track: sounding.track,
                level: sounding.level,
                pan: sounding.pan,
                pitch: sounding.pitch,
            });
            let length = self
                .lengths
                .get(sounding.cue as usize)
                .copied()
                .unwrap_or_default();
            self.live.push(Live {
                end: now + length.div_f32(sounding.pitch.max(0.01)),
                level: sounding.level,
                id,
            });
        }
    }
}

/// Each cue's length in `bank`, by `Cue as usize`.
pub fn lengths(bank: &Bank) -> Vec<Duration> {
    Cue::ALL
        .iter()
        .map(|&cue| {
            Duration::from_secs_f64(
                bank.cue(cue).frames.len() as f64 / f64::from(bank.cue(cue).rate.max(1)),
            )
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    pub enum Note {
        Play(Play),
        Stop(u64),
        Mute(bool),
    }

    /// A device that notes what it was asked.
    #[derive(Clone, Default)]
    pub struct Recording(pub Rc<RefCell<Vec<Note>>>);

    impl Device for Recording {
        fn play(&mut self, play: Play) -> Option<u64> {
            let mut notes = self.0.borrow_mut();
            notes.push(Note::Play(play));
            Some(notes.len() as u64)
        }
        fn stop(&mut self, id: u64) {
            self.0.borrow_mut().push(Note::Stop(id));
        }
        fn mute(&mut self, muted: bool) {
            self.0.borrow_mut().push(Note::Mute(muted));
        }
    }

    impl Recording {
        pub fn played(&self) -> Vec<Play> {
            self.0
                .borrow()
                .iter()
                .filter_map(|note| match note {
                    Note::Play(play) => Some(*play),
                    _ => None,
                })
                .collect()
        }
    }

    fn sounding(cue: Cue, ms: u64, level: f32) -> Sounding {
        Sounding {
            cue,
            start: Duration::from_millis(ms),
            level,
            pan: 0.0,
            pitch: 1.0,
            track: Track::Events,
        }
    }

    fn player(device: &Recording) -> Player {
        Player::new(
            Box::new(device.clone()),
            vec![Duration::from_secs(1); Cue::ALL.len()],
        )
    }

    fn cues(played: &[Play]) -> Vec<Cue> {
        played.iter().map(|play| play.cue).collect()
    }

    #[test]
    fn a_turns_soundings_reach_the_device_in_order_as_each_falls_due() {
        let device = Recording::default();
        let mut player = player(&device);
        let now = Instant::now();
        player.hear(
            vec![
                sounding(Cue::Step, 0, 1.0),
                sounding(Cue::BlowSolid, 200, 1.0),
                sounding(Cue::Death, 200, 0.5),
            ],
            now,
        );
        player.update(now);
        assert_eq!(cues(&device.played()), [Cue::Step]);
        player.update(now + Duration::from_millis(199));
        assert_eq!(device.played().len(), 1, "not before its time");
        player.update(now + Duration::from_millis(210));
        assert_eq!(
            cues(&device.played()),
            [Cue::Step, Cue::BlowSolid, Cue::Death]
        );
    }

    #[test]
    fn muted_none_reach_the_device_and_unmuting_replays_nothing() {
        let device = Recording::default();
        let mut player = player(&device);
        let now = Instant::now();
        player.hear(vec![sounding(Cue::Step, 100, 1.0)], now);
        player.set_muted(true);
        player.hear(vec![sounding(Cue::Step, 0, 1.0)], now);
        player.update(now + Duration::from_secs(1));
        assert!(device.played().is_empty());
        player.set_muted(false);
        player.update(now + Duration::from_secs(2));
        assert!(device.played().is_empty());
        player.hear(vec![sounding(Cue::Step, 0, 1.0)], now);
        player.update(now + Duration::from_secs(2));
        assert_eq!(device.played().len(), 1);
    }

    #[test]
    fn finishing_starts_what_waits_at_once() {
        let device = Recording::default();
        let mut player = player(&device);
        let now = Instant::now();
        player.hear(
            vec![sounding(Cue::Step, 300, 1.0), sounding(Cue::Miss, 600, 1.0)],
            now,
        );
        player.finish();
        player.update(now);
        assert_eq!(cues(&device.played()), [Cue::Step, Cue::Miss]);
    }

    #[test]
    fn the_cap_holds_across_turns() {
        let device = Recording::default();
        let mut player = player(&device);
        let now = Instant::now();
        // Eight turns of one sounding each, a tenth of a second apart, all
        // still sounding (a second long) when the ninth comes.
        for n in 0..8u64 {
            let at = now + Duration::from_millis(100 * n);
            player.hear(vec![sounding(Cue::Step, 0, 0.5 + n as f32 / 100.0)], at);
            player.update(at);
        }
        let later = now + Duration::from_millis(800);
        // A quieter ninth is dropped.
        player.hear(vec![sounding(Cue::Step, 0, 0.1)], later);
        player.update(later);
        assert_eq!(device.played().len(), 8);
        // A louder one stops the quietest (the first, id 1) and plays.
        player.hear(vec![sounding(Cue::Step, 0, 0.9)], later);
        player.update(later);
        assert_eq!(device.played().len(), 9);
        assert!(device.0.borrow().contains(&Note::Stop(1)));
        // Once the first has run out there is room again.
        let after = now + Duration::from_millis(1_150);
        player.hear(vec![sounding(Cue::Step, 0, 0.1)], after);
        player.update(after);
        assert_eq!(device.played().len(), 10);
    }

    #[test]
    fn a_player_with_no_device_queues_nothing() {
        let mut player = Player::silent();
        let now = Instant::now();
        player.hear(vec![sounding(Cue::Step, 0, 1.0)], now);
        player.update(now);
        assert!(!player.is_open());
        assert!(player.queue.is_empty());
    }
}
