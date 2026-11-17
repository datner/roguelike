//! The drips of a phase's air (docs/plans/sound.md, The air is the phase's):
//! one falls somewhere at irregular gaps of 6 to 25 s, far, to a hashed side.
//! A pure function of the seconds since the air started, so the live player
//! and the offline mix hear the same ones and no RNG is drawn.

use std::time::Duration;

use super::mix::mix;
use super::recipe::{Bank, Frames};
use super::{Cue, PAN, Sounding, Track};

/// The least and the most a gap between two drips lasts, in ms.
pub const GAP_MIN: u64 = 6_000;
pub const GAP_MAX: u64 = 25_000;
/// A drip is far: its gain on the air track.
pub const LEVEL: f32 = 0.5;
/// The air fades out over this with the visitor's death (`fx::PLAYER_DEATH`).
pub const DEATH_FADE: Duration = Duration::from_millis(1500);
/// And over this when the window loses focus, and back in.
pub const FOCUS_FADE: Duration = Duration::from_millis(300);

/// One drip: when it falls, from the air's start, and where.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drip {
    pub at: Duration,
    /// −1 left to 1 right, never the middle and never in one ear only.
    pub pan: f32,
}

/// SplitMix64: a hash of the drip's index, so the same gaps fall every time.
fn hash(index: u64) -> u64 {
    let mut z = index.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The first drip that falls after `since` seconds of the air (zero: the
/// first drip of all). Gap `k` and side `k` are hashes of `k`.
pub fn next_drip(since: Duration) -> Drip {
    let mut at = Duration::ZERO;
    for index in 0u64.. {
        let h = hash(index);
        at += Duration::from_millis(GAP_MIN + h % (GAP_MAX - GAP_MIN + 1));
        if at > since {
            let side = if h >> 63 == 0 { -1.0 } else { 1.0 };
            let reach = ((h >> 20) % 1000) as f32 / 1000.0;
            return Drip {
                at,
                pan: side * PAN * (0.4 + 0.6 * reach),
            };
        }
    }
    unreachable!("the gaps are never zero, so a later drip always comes")
}

/// Every drip that falls within `length` of the air's start, as soundings for
/// the offline mix (`mix::mix` lays them with the room tone).
pub fn drips(length: Duration) -> Vec<Sounding> {
    let mut out = Vec::new();
    let mut drip = next_drip(Duration::ZERO);
    while drip.at < length {
        out.push(Sounding {
            cue: Cue::Drip,
            start: drip.at,
            level: LEVEL,
            pan: drip.pan,
            pitch: 1.0,
            track: Track::Air,
        });
        drip = next_drip(drip.at);
    }
    out
}

/// The offline mix of `soundings` with the air `name` under them: its room
/// tone, and its drips falling from the start. An air the bank does not have
/// is silence, as in the window.
pub fn mix_with_air(soundings: &[Sounding], bank: &Bank, name: &str, length: Duration) -> Frames {
    let Some(tone) = bank.air(name) else {
        return mix(soundings, bank, None, length);
    };
    let mut all = soundings.to_vec();
    all.extend(drips(length));
    mix(&all, bank, Some(tone), length)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::recipe::{RATE, STILL};

    #[test]
    fn drips_fall_six_to_twenty_five_seconds_apart_never_two_at_once() {
        let mut last = Duration::ZERO;
        let mut sides = [0; 2];
        for _ in 0..2000 {
            let drip = next_drip(last);
            let gap = drip.at - last;
            assert!(gap >= Duration::from_millis(GAP_MIN), "{gap:?}");
            assert!(gap <= Duration::from_millis(GAP_MAX), "{gap:?}");
            assert!(drip.pan.abs() <= PAN && drip.pan != 0.0);
            sides[usize::from(drip.pan > 0.0)] += 1;
            last = drip.at;
        }
        assert!(sides.iter().all(|&n| n > 500), "both sides: {sides:?}");
    }

    #[test]
    fn the_next_drip_is_the_first_after_the_time_asked() {
        let first = next_drip(Duration::ZERO);
        let second = next_drip(first.at);
        assert_eq!(next_drip(first.at - Duration::from_millis(1)), first);
        assert_eq!(next_drip(first.at + Duration::from_millis(1)), second);
        assert_eq!(next_drip(second.at - Duration::from_secs(1)), second);
    }

    #[test]
    fn the_offline_drips_are_the_same_ones() {
        let all = drips(Duration::from_secs(300));
        assert!(all.len() >= 12, "{} drips in 300 s", all.len());
        let mut at = Duration::ZERO;
        for sounding in &all {
            let drip = next_drip(at);
            assert_eq!((sounding.start, sounding.pan), (drip.at, drip.pan));
            assert_eq!((sounding.cue, sounding.track), (Cue::Drip, Track::Air));
            at = drip.at;
        }
        assert!(drips(Duration::from_secs(5)).is_empty());
    }

    #[test]
    fn the_mix_with_air_has_the_drips_the_mix_without_has_not() {
        let bank = Bank::new(RATE).unwrap();
        let length = Duration::from_secs(40);
        let with = mix_with_air(&[], &bank, STILL, length);
        let bare = mix(&[], &bank, bank.air(STILL), length);
        assert_ne!(with.frames, bare.frames, "a drip falls in 40 s");
        let at = next_drip(Duration::ZERO).at;
        let first = (at.as_secs_f32() * RATE as f32) as usize;
        assert_eq!(&with.frames[..first], &bare.frames[..first]);
        assert_eq!(
            mix_with_air(&[], &bank, "none", length).frames.len(),
            bare.frames.len()
        );
    }

    #[test]
    fn the_loops_first_and_last_frames_meet() {
        let bank = Bank::new(RATE).unwrap();
        let tone = &bank.air(STILL).unwrap().frames;
        let step = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).abs();
        let inside = tone
            .windows(2)
            .map(|pair| step(pair[0], pair[1]))
            .fold(0.0, f32::max);
        let seam = step(tone[tone.len() - 1], tone[0]);
        assert!(
            seam <= inside,
            "the step across the seam {seam} is larger than any inside, {inside}"
        );
    }
}
