//! The player: a turn's soundings queued and started as each falls due on the
//! frame clock (docs/plans/sound.md, Cues are timed by the motion plan), the
//! cap of `AT_ONCE` held across turns, and the mute. It asks a `Device` to
//! play; the one that opens `kira` is `sound::device`, so everything here is
//! tested with a recording stand-in and no audio at all.

use std::time::{Duration, Instant};

use game::GameState;

use super::air::{DEATH_FADE, Drip, FOCUS_FADE, LEVEL as DRIP_LEVEL, next_drip};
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

/// Where sound goes out. The air goes through the same seam.
pub trait Device {
    /// Starts `play`; an id to `stop` it by, if the device can.
    fn play(&mut self, play: Play) -> Option<u64>;
    /// Ends a sounding early, quickly faded: the cap's quietest.
    fn stop(&mut self, id: u64);
    /// Silences or restores everything sounding.
    fn mute(&mut self, muted: bool);
    /// Loops the room tone of the air `name` on the air track, ending the one
    /// looping; `None` ends it and loops none.
    fn air(&mut self, name: Option<&str>);
    /// Moves a track's level to `to` (1 is its own level, 0 silence) over `over`.
    fn fade(&mut self, track: Track, to: f32, over: Duration);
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
    fn air(&mut self, _: Option<&str>) {}
    fn fade(&mut self, _: Track, _: f32, _: Duration) {}
}

struct Queued {
    /// `None`: due at the next `update` (`Player::finish`).
    at: Option<Instant>,
    sounding: Sounding,
    /// Its footfall keeps the gait: true for an auto turn's, false for a keyed turn's.
    gait: bool,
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
    /// The air looping, and when it started: its drips are timed from there.
    air: Option<String>,
    air_since: Instant,
    drip: Option<Drip>,
    /// The air track has been asked to fall silent.
    faded: bool,
    /// When the last footfall started, by `walker`.
    footfall: [Option<Instant>; 2],
}

/// The least time between two footfalls of the visitor, or of the others. An
/// auto run takes a step every 25 ms, and a footfall for each is a buzz; a
/// run is heard as quick steps, and the rest are not played.
pub const GAIT: Duration = Duration::from_millis(170);

/// Whose footfall `cue` is: 0 the visitor's, 1 anyone else's; `None` for a
/// cue that is not a footfall.
fn walker(cue: Cue) -> Option<usize> {
    match cue {
        Cue::Step | Cue::StepWet | Cue::StepGrass => Some(0),
        Cue::Shift => Some(1),
        _ => None,
    }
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
            air: None,
            air_since: Instant::now(),
            drip: None,
            faded: false,
            footfall: [None; 2],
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
    /// `gait` is true for an auto turn (a run's steps keep the gait) and false
    /// for a keyed one, whose every footfall is played.
    pub fn hear_turn(
        &mut self,
        turn: &[Timed],
        state: &GameState,
        still: bool,
        gait: bool,
        now: Instant,
    ) {
        if self.device.is_none() || self.muted || turn.is_empty() {
            return;
        }
        if let Some(ear) = Ear::of(state) {
            self.hear(
                soundings(turn, &ear, &state.board.terrain, still),
                gait,
                now,
            );
        }
    }

    /// Queues `soundings`, each due its `start` after `now`; their footfalls
    /// keep the gait only when `gait`.
    pub fn hear(&mut self, soundings: Vec<Sounding>, gait: bool, now: Instant) {
        if self.device.is_none() || self.muted {
            return;
        }
        self.queue
            .extend(soundings.into_iter().map(|sounding| Queued {
                at: Some(now + sounding.start),
                sounding,
                gait,
            }));
    }

    /// Any input finishes the motion; what waits of a finished turn starts at
    /// once rather than being dropped, as motion off does.
    pub fn finish(&mut self) {
        for queued in &mut self.queue {
            queued.at = None;
        }
    }

    /// Keeps the air: loops the one `name` says (`game::air`; `None` for a
    /// phase without any or no game), switching only when the name changes,
    /// fades its track out while the visitor `dying` (1.5 s) or the window is
    /// not `focused` (0.3 s) and back in, and lets fall the drips due by
    /// `now`. Drips are not played while faded out or muted: the air is not
    /// motion, so they fall with `still` too.
    pub fn air(&mut self, name: Option<&str>, dying: bool, focused: bool, now: Instant) {
        let Some(device) = &mut self.device else {
            return;
        };
        if self.air.as_deref() != name {
            device.air(name);
            self.air = name.map(str::to_owned);
            self.air_since = now;
            self.drip = name.map(|_| next_drip(Duration::ZERO));
        }
        let silent = dying || !focused;
        if silent != self.faded {
            let over = if dying { DEATH_FADE } else { FOCUS_FADE };
            device.fade(Track::Air, if silent { 0.0 } else { 1.0 }, over);
            self.faded = silent;
        }
        let Some(drip) = self.drip else {
            return;
        };
        let since = now.saturating_duration_since(self.air_since);
        if since < drip.at {
            return;
        }
        if !silent && !self.muted {
            device.play(Play {
                cue: Cue::Drip,
                track: Track::Air,
                level: DRIP_LEVEL,
                pan: drip.pan,
                pitch: 1.0,
            });
        }
        self.drip = Some(next_drip(since));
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
        for Queued { sounding, gait, .. } in due {
            if let Some(walker) = walker(sounding.cue) {
                let last = &mut self.footfall[walker];
                if gait && last.is_some_and(|last| now.saturating_duration_since(last) < GAIT) {
                    continue;
                }
                *last = Some(now);
            }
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
        Air(Option<String>),
        Fade(Track, f32, Duration),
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
        fn air(&mut self, name: Option<&str>) {
            self.0.borrow_mut().push(Note::Air(name.map(str::to_owned)));
        }
        fn fade(&mut self, track: Track, to: f32, over: Duration) {
            self.0.borrow_mut().push(Note::Fade(track, to, over));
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
            true,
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
    fn a_run_is_heard_as_steps_not_a_buzz() {
        let device = Recording::default();
        let mut player = player(&device);
        let now = Instant::now();
        // An auto run: a step every 25 ms for a second, someone else moving
        // each time, and one blow in the middle of it.
        for step in 0..40 {
            let at = now + Duration::from_millis(25 * step);
            let wet = if step % 2 == 0 {
                Cue::Step
            } else {
                Cue::StepWet
            };
            player.hear(
                vec![sounding(wet, 0, 1.0), sounding(Cue::Shift, 0, 0.5)],
                true,
                at,
            );
            if step == 20 {
                player.hear(vec![sounding(Cue::BlowLight, 0, 1.0)], true, at);
            }
            player.update(at);
        }
        let played = cues(&device.played());
        let steps = played
            .iter()
            .filter(|cue| matches!(cue, Cue::Step | Cue::StepWet))
            .count();
        let shifts = played.iter().filter(|cue| **cue == Cue::Shift).count();
        assert_eq!(steps, 6, "one footfall per gait");
        // The others' are quieter, so the cap of eight may drop some too.
        assert!((1..=6).contains(&shifts), "{shifts}");
        assert!(
            played.contains(&Cue::BlowLight),
            "a blow is never held back"
        );
    }

    #[test]
    fn a_keyed_walk_is_heard_step_for_step() {
        let device = Recording::default();
        // Short cues, so the cap of eight sounding at once is not what limits it.
        let mut player = Player::new(
            Box::new(device.clone()),
            vec![Duration::from_millis(10); Cue::ALL.len()],
        );
        let now = Instant::now();
        for step in 0..40 {
            let at = now + Duration::from_millis(25 * step);
            player.hear(vec![sounding(Cue::Step, 0, 1.0)], false, at);
            player.update(at);
        }
        assert_eq!(cues(&device.played()).len(), 40, "every keyed step plays");
    }

    #[test]
    fn muted_none_reach_the_device_and_unmuting_replays_nothing() {
        let device = Recording::default();
        let mut player = player(&device);
        let now = Instant::now();
        player.hear(vec![sounding(Cue::Step, 100, 1.0)], true, now);
        player.set_muted(true);
        player.hear(vec![sounding(Cue::Step, 0, 1.0)], true, now);
        player.update(now + Duration::from_secs(1));
        assert!(device.played().is_empty());
        player.set_muted(false);
        player.update(now + Duration::from_secs(2));
        assert!(device.played().is_empty());
        player.hear(vec![sounding(Cue::Step, 0, 1.0)], true, now);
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
            true,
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
            player.hear(
                vec![sounding(Cue::Turned, 0, 0.5 + n as f32 / 100.0)],
                true,
                at,
            );
            player.update(at);
        }
        let later = now + Duration::from_millis(800);
        // A quieter ninth is dropped.
        player.hear(vec![sounding(Cue::Turned, 0, 0.1)], true, later);
        player.update(later);
        assert_eq!(device.played().len(), 8);
        // A louder one stops the quietest (the first, id 1) and plays.
        player.hear(vec![sounding(Cue::Turned, 0, 0.9)], true, later);
        player.update(later);
        assert_eq!(device.played().len(), 9);
        assert!(device.0.borrow().contains(&Note::Stop(1)));
        // Once the first has run out there is room again.
        let after = now + Duration::from_millis(1_150);
        player.hear(vec![sounding(Cue::Turned, 0, 0.1)], true, after);
        player.update(after);
        assert_eq!(device.played().len(), 10);
    }

    #[test]
    fn a_player_with_no_device_queues_nothing() {
        let mut player = Player::silent();
        let now = Instant::now();
        player.hear(vec![sounding(Cue::Step, 0, 1.0)], true, now);
        player.update(now);
        assert!(!player.is_open());
        assert!(player.queue.is_empty());
    }

    fn drips_heard(device: &Recording) -> usize {
        device
            .played()
            .iter()
            .filter(|play| play.cue == Cue::Drip && play.track == Track::Air)
            .count()
    }

    /// Frames of 100 ms from `from` to `to` seconds after `start`.
    fn run(player: &mut Player, start: Instant, from: u64, to: u64, dying: bool, focused: bool) {
        for tenth in from * 10..to * 10 {
            let now = start + Duration::from_millis(tenth * 100);
            player.air(Some("still"), dying, focused, now);
        }
    }

    #[test]
    fn the_air_loops_once_and_switches_only_when_its_name_changes() {
        let device = Recording::default();
        let mut player = player(&device);
        let now = Instant::now();
        player.air(Some("still"), false, true, now);
        player.air(Some("still"), false, true, now + Duration::from_secs(1));
        player.air(None, false, true, now + Duration::from_secs(2));
        player.air(None, false, true, now + Duration::from_secs(3));
        let notes = device.0.borrow().clone();
        assert_eq!(
            notes,
            [Note::Air(Some("still".into())), Note::Air(None)],
            "nothing is asked of the device but the start and the stop"
        );
    }

    #[test]
    fn a_phase_without_air_plays_none() {
        let device = Recording::default();
        let mut player = player(&device);
        let now = Instant::now();
        for second in 0..600 {
            player.air(None, false, true, now + Duration::from_secs(second));
        }
        assert!(device.0.borrow().is_empty());
    }

    #[test]
    fn drips_fall_where_the_pure_function_puts_them() {
        let device = Recording::default();
        let mut player = player(&device);
        let now = Instant::now();
        run(&mut player, now, 0, 300, false, true);
        let falls: Vec<_> = device.played().iter().map(|play| play.pan).collect();
        let mut at = Duration::ZERO;
        let mut want = Vec::new();
        loop {
            let drip = next_drip(at);
            if drip.at >= Duration::from_secs(300) {
                break;
            }
            want.push(drip.pan);
            at = drip.at;
        }
        assert!(want.len() >= 12);
        assert_eq!(falls, want);
        assert!(
            device
                .played()
                .iter()
                .all(|play| play.cue == Cue::Drip && play.level == DRIP_LEVEL)
        );
    }

    #[test]
    fn the_air_fades_out_with_the_death_and_the_focus_and_back_in() {
        let device = Recording::default();
        let mut player = player(&device);
        let now = Instant::now();
        player.air(Some("still"), false, true, now);
        player.air(Some("still"), true, true, now + Duration::from_secs(1));
        player.air(Some("still"), true, true, now + Duration::from_secs(2));
        let fades = |device: &Recording| -> Vec<Note> {
            device
                .0
                .borrow()
                .iter()
                .filter(|note| matches!(note, Note::Fade(..)))
                .cloned()
                .collect()
        };
        assert_eq!(
            fades(&device),
            [Note::Fade(Track::Air, 0.0, Duration::from_millis(1500))]
        );
        let other = Recording::default();
        let mut player = self::player(&other);
        player.air(Some("still"), false, false, now);
        player.air(Some("still"), false, true, now + Duration::from_secs(1));
        assert_eq!(
            fades(&other),
            [
                Note::Fade(Track::Air, 0.0, Duration::from_millis(300)),
                Note::Fade(Track::Air, 1.0, Duration::from_millis(300)),
            ]
        );
    }

    #[test]
    fn no_drip_falls_while_the_air_is_faded_out_or_muted_and_they_return() {
        let device = Recording::default();
        let mut player = player(&device);
        let now = Instant::now();
        run(&mut player, now, 0, 100, true, true);
        assert_eq!(drips_heard(&device), 0, "dying");
        run(&mut player, now, 100, 200, false, false);
        assert_eq!(drips_heard(&device), 0, "window not focused");
        player.set_muted(true);
        run(&mut player, now, 200, 300, false, true);
        assert_eq!(drips_heard(&device), 0, "muted");
        player.set_muted(false);
        run(&mut player, now, 300, 400, false, true);
        assert!(drips_heard(&device) >= 3, "back in, they fall again");
    }
}
