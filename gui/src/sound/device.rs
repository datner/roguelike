//! The one place that touches `kira` (docs/plans/sound.md, The crate is
//! `kira`): three mixer tracks at `mix::level_db`'s levels, the heard
//! low-passed at `HEARD_LOW`, and every cue's frames made once into a
//! `StaticSoundData`. Opening can fail (no audio device); then `open` hands
//! back the silent player and the game runs. Tests and shots never call it.

use kira::effect::filter::{FilterBuilder, FilterMode};
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle, StaticSoundSettings};
use kira::track::{TrackBuilder, TrackHandle};
use kira::{
    AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Frame, Panning, PlaybackRate,
    Tween,
};

use super::mix::{HEARD_LOW, level_db};
use super::player::{Device, Play, Player, lengths};
use super::recipe::{Bank, Frames, RATE};
use super::{Cue, Track};

/// A cue stopped for the cap fades over this, so the cut never clicks.
const STOP: std::time::Duration = std::time::Duration::from_millis(30);

/// One air's room tone gives way to the next over this.
const AIR_SWITCH: std::time::Duration = std::time::Duration::from_millis(300);

/// The offline mixer's pan is constant-power with the centre 3 dB down a
/// side; `kira`'s `Frame::panned` keeps the centre at 0 dB (it scales by
/// √2), so the live path takes 3 dB off every sound.
const CENTRE_DB: f32 = -3.010_3;

/// What a sounding's linear `level` is to `kira`: decibels on its track, less
/// the pan's centre.
pub fn volume(level: f32) -> Decibels {
    Decibels(20.0 * level.max(1e-5).log10() + CENTRE_DB)
}

/// The pan `kira` needs to give the offline mixer's gains. `kira` pans by
/// `√(1 − m)` and `√m` with `m = (pan + 1) / 2`; the mixer by the cosine and
/// sine of `m` a quarter turn; the two meet at `sin(pan · π/2)`.
pub fn panning(pan: f32) -> Panning {
    Panning((pan.clamp(-1.0, 1.0) * std::f32::consts::FRAC_PI_2).sin())
}

pub struct Kira {
    // Held so the output stays open; every sound plays on a track.
    _manager: AudioManager<DefaultBackend>,
    /// Air, events, heard.
    tracks: [TrackHandle; 3],
    /// By `Cue as usize`.
    data: Vec<StaticSoundData>,
    live: Vec<(u64, StaticSoundHandle)>,
    next: u64,
    /// Each air's room tone, made to loop, by its row's name.
    airs: Vec<(String, StaticSoundData)>,
    /// The room tone looping now.
    looping: Option<StaticSoundHandle>,
}

fn sound(frames: &Frames) -> StaticSoundData {
    StaticSoundData {
        sample_rate: frames.rate,
        frames: frames
            .frames
            .iter()
            .map(|&[left, right]| Frame::new(left, right))
            .collect(),
        settings: StaticSoundSettings::new(),
        slice: None,
    }
}

impl Kira {
    /// `None` when no audio device opens (or a track cannot be made).
    pub fn open(bank: &Bank) -> Option<Kira> {
        let mut manager =
            AudioManager::<DefaultBackend>::new(AudioManagerSettings::default()).ok()?;
        let mut track = |which: Track| {
            let mut builder = TrackBuilder::new().volume(Decibels(level_db(which)));
            if which == Track::Heard {
                builder.add_effect(
                    FilterBuilder::new()
                        .mode(FilterMode::LowPass)
                        .cutoff(f64::from(HEARD_LOW)),
                );
            }
            manager.add_sub_track(builder).ok()
        };
        let tracks = [
            track(Track::Air)?,
            track(Track::Events)?,
            track(Track::Heard)?,
        ];
        let data = Cue::ALL.iter().map(|&cue| sound(bank.cue(cue))).collect();
        let airs = bank
            .air_names()
            .filter_map(|name| Some((name.to_owned(), sound(bank.air(name)?))))
            .collect();
        Some(Kira {
            _manager: manager,
            tracks,
            data,
            live: Vec::new(),
            next: 0,
            airs,
            looping: None,
        })
    }
}

impl Device for Kira {
    fn play(&mut self, play: Play) -> Option<u64> {
        use kira::sound::PlaybackState::Stopped;
        let data = self
            .data
            .get(play.cue as usize)?
            .volume(volume(play.level))
            .panning(panning(play.pan))
            .playback_rate(PlaybackRate(f64::from(play.pitch)));
        let track = match play.track {
            Track::Air => 0,
            Track::Events => 1,
            Track::Heard => 2,
        };
        let handle = self.tracks[track].play(data).ok()?;
        self.live.retain(|(_, live)| live.state() != Stopped);
        self.next += 1;
        self.live.push((self.next, handle));
        Some(self.next)
    }

    fn stop(&mut self, id: u64) {
        if let Some(at) = self.live.iter().position(|(live, _)| *live == id) {
            let (_, mut handle) = self.live.swap_remove(at);
            handle.stop(Tween {
                duration: STOP,
                ..Tween::default()
            });
        }
    }

    fn air(&mut self, name: Option<&str>) {
        if let Some(mut old) = self.looping.take() {
            old.stop(Tween {
                duration: AIR_SWITCH,
                ..Tween::default()
            });
        }
        let Some(name) = name else {
            return;
        };
        let Some((_, data)) = self.airs.iter().find(|(row, _)| row == name) else {
            return;
        };
        // The recipe made it seamless (its end runs on into its start), so
        // the whole sound is the loop.
        let data = data.loop_region(..).volume(volume(1.0));
        self.looping = self.tracks[0].play(data).ok();
    }

    fn fade(&mut self, track: Track, to: f32, over: std::time::Duration) {
        let which = match track {
            Track::Air => 0,
            Track::Events => 1,
            Track::Heard => 2,
        };
        let level = if to <= 0.0 {
            Decibels::SILENCE
        } else {
            Decibels(level_db(track) + 20.0 * to.log10())
        };
        self.tracks[which].set_volume(
            level,
            Tween {
                duration: over,
                ..Tween::default()
            },
        );
    }

    fn mute(&mut self, muted: bool) {
        let volume = if muted {
            Decibels::SILENCE
        } else {
            Decibels::IDENTITY
        };
        self._manager
            .main_track()
            .set_volume(volume, Tween::default());
    }
}

/// The window's player: through `kira` if a device opens and the stand-ins
/// are made, else the silent one. `muted` is `--mute`.
pub fn open(muted: bool) -> Player {
    let mut player = match Bank::new(RATE) {
        Ok(bank) => match Kira::open(&bank) {
            Some(kira) => Player::new(Box::new(kira), lengths(&bank)),
            None => Player::silent(),
        },
        Err(err) => {
            eprintln!("No sound: {err}");
            Player::silent()
        }
    };
    player.set_muted(muted);
    player
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the live path does to a frame of 1 (`volume`, `panning`, then
    /// `kira`'s own pan) against the offline mixer's gains.
    #[test]
    fn the_live_path_gives_the_offline_mixers_gains() {
        for pan in [-0.6, -0.3, 0.0, 0.25, 0.6] {
            let level = 0.5f32;
            let live = Frame::new(1.0, 1.0).panned(panning(pan));
            let gain = volume(level).as_amplitude();
            let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
            let (left, right) = (level * theta.cos(), level * theta.sin());
            assert!((live.left * gain - left).abs() < 1e-4, "{pan} left");
            assert!((live.right * gain - right).abs() < 1e-4, "{pan} right");
        }
    }
}
