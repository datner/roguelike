//! The stand-ins (docs/plans/sound.md, Every sound is a stand-in): each sound
//! a row of `gui/assets/sounds.ron`, its name and either `Synth(recipe)` or
//! `File("name.ogg")`. A recipe is noise and sines under envelopes, through
//! one-pole filters, with a pitch bend, an echo and a slow swell; `render`
//! turns it into frames, the same frames every time (the noise is a fixed-seed
//! xorshift, never an RNG), so a recipe is tested like any pure function.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::fmt;

use serde::Deserialize;

use super::Cue;

/// The sample rate everything is made and mixed at.
pub const RATE: u32 = 44_100;

/// The rows, embedded so no path is read at run time.
const SOUNDS: &str = include_str!("../../assets/sounds.ron");

/// The Stillness's air: its room tone's row (`data/phases.ron` names it).
pub const STILL: &str = "still";

/// One row: the sound's name (a cue's `name`, or an air's) and its source.
#[derive(Debug, Clone, Deserialize)]
pub struct Row(pub String, pub Source);

#[derive(Debug, Clone, Deserialize)]
pub enum Source {
    Synth(Recipe),
    /// A recording in `gui/assets/`; not loaded yet.
    File(String),
}

/// A sound made from parts laid over each other, in milliseconds and hertz.
#[derive(Debug, Clone, Deserialize)]
pub struct Recipe {
    /// Its whole length; every part is cut there, with a short fade.
    pub length: f32,
    pub parts: Vec<Part>,
    /// Its RMS over the whole length, in dB of full scale, low and high: the
    /// ruled range the tests hold it to.
    pub rms: (f32, f32),
    /// A slow breathing in level over the whole.
    #[serde(default)]
    pub swell: Option<Swell>,
    /// A cave's answer: the sound fed back on itself, darker each time.
    #[serde(default)]
    pub echo: Option<Echo>,
    /// Made to loop: the end is laid over the start, so it repeats without a
    /// seam. Its `swell`'s period must divide its length.
    #[serde(default)]
    pub looped: bool,
}

/// One layer. Each starts at `from`, rises over `attack`, holds for `hold`,
/// then falls 60 dB over `decay` (0: it holds to the end).
#[derive(Debug, Clone, Deserialize)]
pub enum Part {
    /// White noise between a high-pass at `high` and a low-pass at `low`,
    /// the low-pass bending to `to` over `glide` (default: the attack, hold
    /// and decay), each filter `poles` one-poles deep.
    Noise {
        #[serde(default)]
        from: f32,
        attack: f32,
        #[serde(default)]
        hold: f32,
        decay: f32,
        level: f32,
        low: f32,
        #[serde(default)]
        high: f32,
        #[serde(default)]
        to: Option<f32>,
        #[serde(default)]
        glide: Option<f32>,
        #[serde(default = "one")]
        poles: u8,
        #[serde(default = "one")]
        seed: u8,
    },
    /// A sine at `hz`, bending to `to` over `glide` (the default as above).
    Tone {
        #[serde(default)]
        from: f32,
        attack: f32,
        #[serde(default)]
        hold: f32,
        decay: f32,
        level: f32,
        hz: f32,
        #[serde(default)]
        to: Option<f32>,
        #[serde(default)]
        glide: Option<f32>,
    },
}

fn one() -> u8 {
    1
}

/// Level times `1 − depth × (1 − cos)/2` over `period` ms.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Swell {
    pub period: f32,
    pub depth: f32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Echo {
    /// ms between answers.
    pub delay: f32,
    /// What each answer keeps of the last, under 1.
    pub feedback: f32,
    /// The low-pass in the loop, in Hz.
    pub low: f32,
}

/// Stereo frames at a sample rate: what a sound is once made, what the
/// offline mixer writes and what the device is handed.
#[derive(Debug, Clone, PartialEq)]
pub struct Frames {
    pub rate: u32,
    pub frames: Vec<[f32; 2]>,
}

/// The fade every one-shot ends on, so a cut never clicks.
const TAIL: f32 = 8.0;
/// How much of a loop's end is laid over its start.
const SEAM: f32 = 500.0;
/// Below hearing: what the last step takes out, so nothing sits off zero.
const DC: f32 = 20.0;

impl Recipe {
    /// The recipe made at `rate`: mono, the same in both channels (the
    /// mixer places it).
    pub fn render(&self, rate: u32) -> Frames {
        let rate_f = rate as f32;
        let samples = |ms: f32| (ms * rate_f / 1000.0).round() as usize;
        let length = samples(self.length);
        let made = if self.looped {
            length + samples(SEAM)
        } else {
            length
        };
        let mut out = vec![0.0f32; made];
        for (index, part) in self.parts.iter().enumerate() {
            part.add(&mut out, rate_f, index);
        }
        if let Some(swell) = self.swell {
            for (i, sample) in out.iter_mut().enumerate() {
                let t = i as f32 * 1000.0 / rate_f;
                let phase = (t / swell.period).fract();
                *sample *= 1.0 - swell.depth * (1.0 - (TAU * phase).cos()) / 2.0;
            }
        }
        if let Some(echo) = self.echo {
            let delay = samples(echo.delay).max(1);
            let a = coefficient(echo.low, rate_f);
            let mut dark = 0.0;
            for i in delay..out.len() {
                dark += a * (out[i - delay] - dark);
                out[i] += echo.feedback * dark;
            }
        }
        if self.looped {
            // The tail past the length continues the sound; laid over the
            // start with an equal-power fade, the last frame runs on into
            // the first.
            let seam = made - length;
            for i in 0..seam {
                let theta = i as f32 / seam as f32 * FRAC_PI_2;
                out[i] = out[i] * theta.sin() + out[length + i] * theta.cos();
            }
            out.truncate(length);
        } else {
            let mut low = 0.0;
            let a = coefficient(DC, rate_f);
            for sample in &mut out {
                low += a * (*sample - low);
                *sample -= low;
            }
            let tail = samples(TAIL).min(length);
            for (k, sample) in out[length - tail..].iter_mut().enumerate() {
                *sample *= 1.0 - (k + 1) as f32 / tail as f32;
            }
        }
        Frames {
            rate,
            frames: out.into_iter().map(|s| [s, s]).collect(),
        }
    }
}

impl Part {
    fn add(&self, out: &mut [f32], rate: f32, index: usize) {
        let (from, attack, hold, decay, level, glide) = match *self {
            Part::Noise {
                from,
                attack,
                hold,
                decay,
                level,
                glide,
                ..
            }
            | Part::Tone {
                from,
                attack,
                hold,
                decay,
                level,
                glide,
                ..
            } => (from, attack, hold, decay, level, glide),
        };
        let glide = glide.unwrap_or(attack + hold + decay).max(1.0);
        let envelope = |t: f32| {
            if t < attack {
                t / attack
            } else if decay <= 0.0 || t < attack + hold {
                1.0
            } else {
                10f32.powf(-3.0 * (t - attack - hold) / decay)
            }
        };
        let bend = |t: f32, start: f32, to: Option<f32>| {
            to.map_or(start, |to| start * (to / start).powf((t / glide).min(1.0)))
        };
        let first = (from * rate / 1000.0).round() as usize;
        match *self {
            Part::Noise {
                low,
                high,
                to,
                poles,
                seed,
                ..
            } => {
                let mut noise = Noise::new(u32::from(seed) * 0x9E37 + index as u32 * 0x85EB + 1);
                let poles = usize::from(poles.clamp(1, 4));
                let (mut lows, mut highs) = ([0.0f32; 4], [0.0f32; 4]);
                for (i, sample) in out.iter_mut().skip(first).enumerate() {
                    let t = i as f32 * 1000.0 / rate;
                    let a = coefficient(bend(t, low, to), rate);
                    let mut x = noise.next();
                    for y in &mut lows[..poles] {
                        *y += a * (x - *y);
                        x = *y;
                    }
                    if high > 0.0 {
                        let b = coefficient(high, rate);
                        for y in &mut highs[..poles] {
                            *y += b * (x - *y);
                            x -= *y;
                        }
                    }
                    *sample += level * envelope(t) * x;
                }
            }
            Part::Tone { hz, to, .. } => {
                let mut phase = 0.0f32;
                for (i, sample) in out.iter_mut().skip(first).enumerate() {
                    let t = i as f32 * 1000.0 / rate;
                    *sample += level * envelope(t) * (TAU * phase).sin();
                    phase = (phase + bend(t, hz, to) / rate).fract();
                }
            }
        }
    }
}

/// A one-pole filter's step at cutoff `hz`.
pub fn coefficient(hz: f32, rate: f32) -> f32 {
    1.0 - (-TAU * hz / rate).exp()
}

/// xorshift32: the same noise for the same seed, every run.
struct Noise(u32);

impl Noise {
    fn new(seed: u32) -> Noise {
        Noise(seed.max(1))
    }

    /// Uniform in −1 to 1.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

impl Frames {
    pub fn duration_ms(&self) -> f32 {
        self.frames.len() as f32 * 1000.0 / self.rate as f32
    }

    /// The largest sample, either channel.
    pub fn peak(&self) -> f32 {
        self.samples().fold(0.0, |peak, s| peak.max(s.abs()))
    }

    pub fn mean(&self) -> f32 {
        let n = self.frames.len() * 2;
        self.samples().sum::<f32>() / n.max(1) as f32
    }

    /// RMS in dB of full scale, over the whole length.
    pub fn rms_db(&self) -> f32 {
        let n = (self.frames.len() * 2).max(1) as f32;
        let power = self.samples().map(|s| s * s).sum::<f32>() / n;
        10.0 * power.max(1e-12).log10()
    }

    /// Zero crossings a second, each 10 ms window weighted by its energy:
    /// where the sound's energy lies, not its quiet tail's.
    pub fn crossings(&self) -> f32 {
        let window = (self.rate / 100).max(1) as usize;
        let (mut weighted, mut energy) = (0.0f64, 0.0f64);
        let left: Vec<f32> = self.frames.iter().map(|f| f[0]).collect();
        for chunk in left.chunks(window) {
            let power: f64 = chunk.iter().map(|&s| f64::from(s * s)).sum();
            let crosses = chunk
                .windows(2)
                .filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0))
                .count();
            let per_second = crosses as f64 * f64::from(self.rate) / chunk.len() as f64;
            weighted += per_second * power;
            energy += power;
        }
        (weighted / energy.max(1e-12)) as f32
    }

    fn samples(&self) -> impl Iterator<Item = f32> + '_ {
        self.frames.iter().flat_map(|frame| frame.iter().copied())
    }
}

#[derive(Debug)]
pub enum SoundError {
    Parse(ron::error::SpannedError),
    /// A `File` row: recordings are not loaded yet.
    NotLoaded(String),
    /// A cue or air with no row.
    Missing(String),
}

impl fmt::Display for SoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SoundError::Parse(err) => write!(f, "gui/assets/sounds.ron: {err}"),
            SoundError::NotLoaded(file) => write!(f, "{file}: recorded files are not loaded yet"),
            SoundError::Missing(name) => write!(f, "no row for {name} in gui/assets/sounds.ron"),
        }
    }
}

impl std::error::Error for SoundError {}

/// The rows of `gui/assets/sounds.ron`, in its order.
pub fn rows() -> Result<Vec<Row>, SoundError> {
    ron::from_str(SOUNDS).map_err(SoundError::Parse)
}

/// Every sound, made: a cue's by `Cue::ALL`'s order, an air's by name.
#[derive(Debug, Clone)]
pub struct Bank {
    rate: u32,
    cues: Vec<Frames>,
    airs: Vec<(String, Frames)>,
}

impl Bank {
    /// Makes every row at `rate`. Fails on a `File` row or a cue with none.
    pub fn new(rate: u32) -> Result<Bank, SoundError> {
        let mut made = Vec::new();
        for Row(name, source) in rows()? {
            match source {
                Source::Synth(recipe) => made.push((name, recipe.render(rate))),
                Source::File(file) => return Err(SoundError::NotLoaded(file)),
            }
        }
        let mut cues = Vec::with_capacity(Cue::ALL.len());
        for cue in Cue::ALL {
            let at = made
                .iter()
                .position(|(name, _)| name == cue.name())
                .ok_or_else(|| SoundError::Missing(cue.name().into()))?;
            cues.push(made.remove(at).1);
        }
        Ok(Bank {
            rate,
            cues,
            airs: made,
        })
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn cue(&self, cue: Cue) -> &Frames {
        &self.cues[cue as usize]
    }

    /// The name of every air's row.
    pub fn air_names(&self) -> impl Iterator<Item = &str> {
        self.airs.iter().map(|(name, _)| name.as_str())
    }

    /// An air's room tone, by its row's name.
    pub fn air(&self, name: &str) -> Option<&Frames> {
        self.airs
            .iter()
            .find(|(row, _)| row == name)
            .map(|(_, frames)| frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(name: &str) -> Recipe {
        rows()
            .unwrap()
            .into_iter()
            .find_map(|Row(row, source)| match source {
                Source::Synth(recipe) if row == name => Some(recipe),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no Synth row {name}"))
    }

    #[test]
    fn every_cue_and_the_air_has_a_row() {
        let bank = Bank::new(RATE).unwrap();
        for cue in Cue::ALL {
            assert!(!bank.cue(cue).frames.is_empty(), "{}", cue.name());
        }
        assert!(bank.air(STILL).is_some());
    }

    #[test]
    fn a_file_row_parses_and_is_not_loaded() {
        let rows: Vec<Row> = ron::from_str(r#"[("step", File("step.ogg"))]"#).unwrap();
        assert!(matches!(&rows[0].1, Source::File(file) if file == "step.ogg"));
    }

    /// Length, peak, no offset, and the level its row rules.
    #[test]
    fn every_recipe_keeps_its_row() {
        for Row(name, source) in rows().unwrap() {
            let Source::Synth(recipe) = source else {
                continue;
            };
            let made = recipe.render(RATE);
            let want = (recipe.length * RATE as f32 / 1000.0).round() as usize;
            assert_eq!(made.frames.len(), want, "{name}: length");
            assert!(made.peak() < 1.0, "{name}: peak {}", made.peak());
            assert!(made.peak() > 0.0, "{name}: silent");
            assert!(made.mean().abs() < 0.002, "{name}: mean {}", made.mean());
            let (low, high) = recipe.rms;
            let rms = made.rms_db();
            assert!(
                (low..=high).contains(&rms),
                "{name}: RMS {rms:.1} dB outside {low}..{high}"
            );
        }
    }

    #[test]
    fn a_recipe_is_the_same_every_time() {
        let step = recipe("step");
        assert_eq!(step.render(RATE), step.render(RATE));
    }

    /// The heavier the blow, the louder and the lower.
    #[test]
    fn blows_rise_in_level_and_fall_in_pitch_by_weight() {
        let blows =
            ["blow-light", "blow-solid", "blow-heavy"].map(|name| recipe(name).render(RATE));
        for pair in blows.windows(2) {
            assert!(pair[0].peak() < pair[1].peak());
            assert!(pair[0].crossings() > pair[1].crossings());
        }
    }

    /// The room tone's last frame runs on into its first.
    #[test]
    fn the_room_tone_loops_without_a_seam() {
        let tone = recipe(STILL);
        assert!(tone.looped);
        let made = tone.render(RATE);
        let step = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs();
        let largest = made
            .frames
            .windows(2)
            .map(|pair| step(pair[0], pair[1]))
            .fold(0.0, f32::max);
        let seam = step(made.frames[made.frames.len() - 1], made.frames[0]);
        assert!(
            seam <= largest,
            "seam {seam} over the largest step {largest}"
        );
    }
}
