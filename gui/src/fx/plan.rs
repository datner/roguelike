use std::time::{Duration, Instant};

use game::{Fx, Weight};

use super::{
    CONTACT, Effects, GROWTH_GAP, Hold, PLAYER_DEATH, Playing, TURN, Tile, Timed, Times, duration,
    free, held, hold, recoil, span,
};

impl Effects {
    /// Queues a turn's effects (`plan`), from `now` on the motion clock; a
    /// turn whose motions would take over `TURN` plays the creatures' blows
    /// together. Flights play one after another, as they flew; what came after
    /// a flight (its hit) starts when it lands. `pace` (an auto run's step
    /// delay) shortens each move to fit between the run's steps.
    ///
    /// Returns the turn's effects in stream order, each with when it plays
    /// on the frame clock from `now` (`Timed`), for the sound to start with
    /// its motion (docs/plans/sound.md, Cues are timed by the motion plan).
    pub fn add(&mut self, fx: Vec<Fx>, now: Instant, pace: Option<Duration>) -> Vec<Timed> {
        let frame = now;
        let now = self.clock(now);
        let mut turn = self.plan(&fx, now, pace, false);
        if span(&turn, now) > TURN {
            turn = self.plan(&fx, now, pace, true);
        }
        let (playing, holds) = turn;
        for new in holds {
            hold(&mut self.holds, new.at, new.length);
        }
        // `plan` keeps the stream's order and skips what it does not play,
        // and equal effects are skipped alike, so each planned one is the
        // next equal effect.
        let mut planned = playing.iter().peekable();
        let timed = fx
            .into_iter()
            .map(|fx| {
                let times = planned.next_if(|playing| playing.fx == fx).map(|playing| {
                    let (contact, enters) = match playing.fx {
                        Fx::Strike { .. } => (CONTACT, true),
                        _ => (Duration::ZERO, false),
                    };
                    Times {
                        start: self.on_frame(playing.start, frame, false),
                        contact: self.on_frame(playing.start + contact, frame, enters),
                        end: self.on_frame(playing.start + playing.length, frame, false),
                    }
                });
                Timed { fx, times }
            })
            .collect();
        // A ring leaves at its blow's contact and then plays on its own.
        let (rings, playing): (Vec<_>, Vec<_>) = playing
            .into_iter()
            .partition(|playing| matches!(playing.fx, Fx::Ripple { .. }));
        for ring in rings {
            let start = frame + self.on_frame(ring.start, frame, false);
            if let Fx::Ripple { at, weight } = ring.fx {
                self.rung = self.rung.wrapping_add(1);
                let hash = self.rung.wrapping_mul(2_654_435_761) >> 16;
                let side = hash as f32 / f32::from(u16::MAX) * 2.0 - 1.0;
                self.ripples.push((at, start, weight, side));
            }
        }
        self.playing.extend(playing);
        timed
    }

    /// How long after `frame` on the frame clock the motion clock reaches
    /// `at`: every held frame up to it passed, one standing at `at` too, so
    /// nothing timed by the motion clock starts inside a held frame. `enters`
    /// leaves out the one standing at `at`: a blow's contact is where its held
    /// frame begins, and its cue starts with the flash.
    fn on_frame(&self, at: Instant, frame: Instant, enters: bool) -> Duration {
        let held: Duration = self
            .holds
            .iter()
            .filter(|hold| if enters { hold.at < at } else { hold.at <= at })
            .map(|hold| hold.length)
            .sum();
        (at + held).saturating_duration_since(frame)
    }

    /// A turn's effects on the motion clock from `now`, in the order the
    /// stream gives them: each blow waits for the moves and blows before it of
    /// both its creatures, and for the blow before it (`together`: only for
    /// the player's, so the creatures strike at once); a move waits for its
    /// creature's earlier moves and blows; what a blow did starts at its
    /// contact; flights play in turn and their hits when they land.
    fn plan(
        &self,
        fx: &[Fx],
        now: Instant,
        pace: Option<Duration>,
        together: bool,
    ) -> (Vec<Playing>, Vec<Hold>) {
        let mut flights = self
            .playing
            .iter()
            .filter(|playing| matches!(playing.fx, Fx::Flight(_)))
            .map(|playing| playing.start + duration(&playing.fx))
            .max()
            .map_or(now, |end| end.max(now));
        let mut new: Vec<Playing> = Vec::new();
        let mut holds = Vec::new();
        // Where in `new` the rises are, to start after the blows.
        let mut rises: Vec<usize> = Vec::new();
        // When the next blow in turn may start.
        let mut beat = now;
        // The last blow's struck tile, its contact and its weight.
        let mut contact: Option<(Tile, Instant, Weight)> = None;
        for fx in fx {
            let (start, length) = match *fx {
                Fx::Move { who, .. } => {
                    let length = pace.map_or(duration(fx), |pace| pace.min(duration(fx)));
                    if self.still || length.is_zero() {
                        continue;
                    }
                    let free = free([&self.playing, &new], who, true);
                    (free.map_or(now, |end| end.max(now)), length)
                }
                Fx::Strike {
                    who,
                    whom,
                    at,
                    weight,
                    ..
                } => {
                    if self.still {
                        continue;
                    }
                    let in_turn = !together || Some(who) == self.player;
                    let ready = [who, whom]
                        .into_iter()
                        .filter_map(|one| free([&self.playing, &new], one, in_turn))
                        .fold(beat, Instant::max);
                    if in_turn {
                        beat = ready + duration(fx);
                    }
                    hold(&mut holds, ready + CONTACT, held(weight));
                    contact = Some((at, ready + CONTACT, weight));
                    (ready, duration(fx))
                }
                // Heard, never shown; a sign is the notice's, not an effect's.
                Fx::Heard { .. } | Fx::Sign { .. } => continue,
                // At the contact of the blow that made it (a trip, a shove),
                // or when the turn's flights have landed (the lance's riders).
                // Motion off: no burst; the `!` (`hover`) is there at once.
                Fx::Opened { .. } => {
                    if self.still {
                        continue;
                    }
                    let start = contact.map_or(flights, |(_, contact, _)| contact);
                    (start, duration(fx))
                }
                // Placed after the loop, once the turn's blows are known.
                // When the turn's flights have landed (a pickup flies none: at
                // once). Motion off: the thing is simply gone.
                Fx::Vanish { .. } => {
                    if self.still {
                        continue;
                    }
                    (flights, duration(fx))
                }
                // As what the blow did: at its contact, or its flight's end.
                Fx::Ripple { at, .. } => {
                    if self.still {
                        continue;
                    }
                    let start = contact
                        .filter(|&(struck, ..)| struck == at)
                        .map_or(flights, |(_, contact, _)| contact);
                    (start, duration(fx))
                }
                Fx::Grew { .. } | Fx::Spark { .. } => {
                    rises.push(new.len());
                    (now, duration(fx))
                }
                Fx::Flight(_) => {
                    let start = flights;
                    flights += duration(fx);
                    (start, duration(fx))
                }
                Fx::Damage { at, .. } | Fx::Outcome { at, .. } => {
                    let start = contact
                        .filter(|&(struck, ..)| struck == at)
                        .map_or(flights, |(_, contact, _)| contact);
                    (start, duration(fx))
                }
                // The creature recoils, then sinks; the held frame is the
                // motion clock's, so it is not added here. Motion off: none.
                Fx::Death { at, who, .. } => {
                    if self.still {
                        continue;
                    }
                    let start = contact
                        .filter(|&(struck, ..)| struck == at)
                        .map_or(flights, |(_, contact, weight)| contact + recoil(weight).0);
                    let length = if Some(who) == self.player {
                        PLAYER_DEATH
                    } else {
                        duration(fx)
                    };
                    (start, length)
                }
            };
            new.push(Playing {
                fx: fx.clone(),
                start,
                length,
            });
        }
        // A rise plays after the turn's blows and what they did, so it never
        // covers a number; two in a turn, one after the other.
        let after = new
            .iter()
            .filter(|playing| {
                matches!(
                    playing.fx,
                    Fx::Strike { .. } | Fx::Damage { .. } | Fx::Outcome { .. }
                )
            })
            .map(|playing| playing.start + playing.length)
            .fold(now, Instant::max);
        for (nth, &at) in rises.iter().enumerate() {
            new[at].start = after + GROWTH_GAP * u32::try_from(nth).unwrap_or(u32::MAX);
        }
        (new, holds)
    }

    /// The motion clock at `now` on the frame clock, and whether a held frame
    /// stands then: the frame clock less every held frame passed, standing
    /// still through one.
    pub(super) fn clock_at(&self, now: Instant) -> (Instant, bool) {
        let mut held = Duration::ZERO;
        for hold in &self.holds {
            let begins = hold.at + held;
            if now < begins {
                break;
            }
            if now < begins + hold.length {
                return (hold.at, true);
            }
            held += hold.length;
        }
        (now.checked_sub(held).unwrap_or(now), false)
    }

    pub(super) fn clock(&self, now: Instant) -> Instant {
        self.clock_at(now).0
    }
}
