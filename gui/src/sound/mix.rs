//! The offline mixer (docs/plans/sound.md, Checked by numbers, judged by
//! ear): soundings rendered to frames with the levels the device gets, by
//! plain addition, a constant-power pan and a one-pole low-pass on the heard,
//! and written as a WAV by hand. `scripts/hear.sh` plays through it; so will
//! the capture.

use std::f32::consts::FRAC_PI_4;
use std::time::Duration;

use super::recipe::{Bank, Frames, coefficient};
use super::{Sounding, Track};

/// A track's level under the main one, in dB (the plan's Levels).
pub fn level_db(track: Track) -> f32 {
    match track {
        Track::Air => -30.0,
        Track::Events => -12.0,
        Track::Heard => -22.0,
    }
}

/// The heard are low-passed here: far, and through stone.
pub const HEARD_LOW: f32 = 900.0;

fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// `soundings` (starts from the mix's start) from `bank` over `length`, at
/// the bank's rate, with `air`'s room tone looped under them on the air
/// track. Each sounding is played at its pitch (a playback rate, as the
/// device plays it), its level on its track, placed by its pan.
pub fn mix(soundings: &[Sounding], bank: &Bank, air: Option<&Frames>, length: Duration) -> Frames {
    let rate = bank.rate();
    let total = (length.as_secs_f64() * f64::from(rate)).round() as usize;
    // Air, events, heard.
    let mut tracks = [
        vec![[0.0f32; 2]; total],
        vec![[0.0f32; 2]; total],
        vec![[0.0f32; 2]; total],
    ];
    for sounding in soundings {
        let source = &bank.cue(sounding.cue).frames;
        let first = (sounding.start.as_secs_f64() * f64::from(rate)).round() as usize;
        let theta = (sounding.pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
        let sides = [theta.cos(), theta.sin()];
        let track = &mut tracks[track_index(sounding.track)];
        let step = f64::from(sounding.pitch.max(0.01));
        for (i, out) in track.iter_mut().enumerate().skip(first) {
            let at = (i - first) as f64 * step;
            let whole = at as usize;
            let Some(next) = source.get(whole + 1) else {
                break;
            };
            let part = (at - whole as f64) as f32;
            for side in 0..2 {
                let sample = source[whole][side] * (1.0 - part) + next[side] * part;
                out[side] += sample * sounding.level * sides[side];
            }
        }
    }
    if let Some(air) = air.filter(|air| !air.frames.is_empty()) {
        for (out, frame) in tracks[0].iter_mut().zip(air.frames.iter().cycle()) {
            *out = [out[0] + frame[0], out[1] + frame[1]];
        }
    }
    let a = coefficient(HEARD_LOW, rate as f32);
    let mut low = [0.0f32; 2];
    for frame in &mut tracks[2] {
        for (sample, low) in frame.iter_mut().zip(&mut low) {
            *low += a * (*sample - *low);
            *sample = *low;
        }
    }
    let gains = [Track::Air, Track::Events, Track::Heard].map(|track| gain(level_db(track)));
    let frames = (0..total)
        .map(|i| {
            let mut frame = [0.0f32; 2];
            for (track, g) in tracks.iter().zip(gains) {
                frame[0] += track[i][0] * g;
                frame[1] += track[i][1] * g;
            }
            frame
        })
        .collect();
    Frames { rate, frames }
}

fn track_index(track: Track) -> usize {
    match track {
        Track::Air => 0,
        Track::Events => 1,
        Track::Heard => 2,
    }
}

/// `frames` as a 16-bit PCM stereo WAV: the 44-byte header, then the
/// samples, clamped to full scale.
pub fn wav(frames: &Frames) -> Vec<u8> {
    let data = (frames.frames.len() * 4) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    // PCM, two channels.
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&frames.rate.to_le_bytes());
    out.extend_from_slice(&(frames.rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for frame in &frames.frames {
        for sample in frame {
            let pcm = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
            out.extend_from_slice(&pcm.to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::Cue;
    use super::super::recipe::{RATE, STILL};
    use super::*;

    fn sounding(cue: Cue, start_ms: u64, pan: f32, track: Track) -> Sounding {
        Sounding {
            cue,
            start: Duration::from_millis(start_ms),
            level: 1.0,
            pan,
            pitch: 1.0,
            track,
        }
    }

    #[test]
    fn the_header_is_44_bytes_and_says_stereo_16_bit() {
        let frames = Frames {
            rate: RATE,
            frames: vec![[0.5, -0.5]; 10],
        };
        let bytes = wav(&frames);
        assert_eq!(bytes.len(), 44 + 40);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        assert_eq!(u16::from_le_bytes([bytes[22], bytes[23]]), 2);
        assert_eq!(
            u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]),
            RATE
        );
        assert_eq!(u16::from_le_bytes([bytes[34], bytes[35]]), 16);
        assert_eq!(i16::from_le_bytes([bytes[44], bytes[45]]), 16384);
    }

    /// A sounding starts at its start, on its side, at its track's level.
    #[test]
    fn a_sounding_is_placed_in_time_and_side() {
        let bank = Bank::new(RATE).unwrap();
        let mixed = mix(
            &[sounding(Cue::BlowSolid, 500, 0.6, Track::Events)],
            &bank,
            None,
            Duration::from_secs(1),
        );
        let half = RATE as usize / 2;
        assert!(mixed.frames[..half].iter().all(|f| *f == [0.0, 0.0]));
        let (left, right) = mixed.frames[half..]
            .iter()
            .fold((0.0f32, 0.0f32), |(l, r), f| {
                (l.max(f[0].abs()), r.max(f[1].abs()))
            });
        assert!(right > left * 2.0, "left {left} right {right}");
        assert!(right < gain(-12.0) * bank.cue(Cue::BlowSolid).peak() + 1e-6);
    }

    /// The heard is quieter and darker than the same blow close by.
    #[test]
    fn the_heard_is_low_passed_and_quieter() {
        let bank = Bank::new(RATE).unwrap();
        let near = mix(
            &[sounding(Cue::BlowSolid, 0, 0.0, Track::Events)],
            &bank,
            None,
            Duration::from_secs(1),
        );
        let far = mix(
            &[sounding(Cue::Heard, 0, 0.0, Track::Heard)],
            &bank,
            None,
            Duration::from_secs(1),
        );
        assert!(far.rms_db() < near.rms_db() - 8.0);
        assert!(far.crossings() < near.crossings());
    }

    /// Every cue at once at the visitor's tile, over the air: still under
    /// full scale.
    #[test]
    fn the_worst_turn_never_clips() {
        let bank = Bank::new(RATE).unwrap();
        let mut loudest = Cue::ALL;
        loudest.sort_by(|a, b| bank.cue(*b).peak().total_cmp(&bank.cue(*a).peak()));
        let all: Vec<Sounding> = loudest[..super::super::AT_ONCE]
            .iter()
            .map(|&cue| sounding(cue, 0, 0.0, Track::Events))
            .collect();
        let mixed = mix(&all, &bank, bank.air(STILL), Duration::from_secs(2));
        assert!(mixed.peak() < 1.0, "peak {}", mixed.peak());
    }
}
