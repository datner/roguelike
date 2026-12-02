//! Effects on the map (ADR 0022), on the frame clock: a creature slides from tile to tile and the view eases after the player (docs/plans/motion.md), a striker leans in and the struck recoils, a heavy blow holding every motion for a moment at contact, a missile glides from tile to tile, damage and what a blow did rise from the struck tile, a struck tile flashes in reverse video, the dying recoil and sink through blood into the ground (the player's death closing the light), the map shakes when the player is hurt, and an opening made bursts (a lighter shake, streaks at the view's edges, a `!` rising from the creature into a hover that stays, bobbing, while it is open). Glyphs and text on the cell grid, so they keep the terminal look. Any input finishes them all.

use std::time::{Duration, Instant};

use eframe::egui::{Align2, Color32, FontId, Painter, Rect, Stroke, Vec2, vec2};
use game::{
    Camera, Cell, Fx, GameState, Grid, Layers, Lit, Moved, Outcome, Rgb, SpawnSeq, Tile as Terrain,
    Weight, camera, tint,
};

use crate::dust::{self, Mote};
use crate::embers::{self, Ember};
use crate::ground;
use crate::map_view::{Layout, TILE, atlas_cell, color, fit, glyph, map_font, screen_tile};
use crate::sprites::Atlas;
use crate::theme::{BG, FG, TEXT};

/// How long the motions last (docs/plans/motion.md, Lengths), tuned by the
/// owner's play, not by the bench. A step: the glyph eases from tile to tile.
pub const SLIDE: Duration = Duration::from_millis(90);
/// A shove or a leap: the same, faster in and slow to stop.
pub const THROWN: Duration = Duration::from_millis(140);
/// A lean: the striker moves a third of a tile toward the struck and back.
pub const LEAN: Duration = Duration::from_millis(120);
const LEAN_REACH: f32 = 1.0 / 3.0;
/// When, into the lean, the blow lands: the recoil, the held frame, the
/// flash, the rising numbers and the shake all start here.
pub const CONTACT: Duration = Duration::from_millis(50);
/// A recoil, from contact: the struck moves a fifth of a tile away and back.
pub const RECOIL: Duration = Duration::from_millis(110);
const RECOIL_REACH: f32 = 0.2;
/// A heavy blow's recoil: a quarter of a tile, slower.
pub const HEAVY_RECOIL: Duration = Duration::from_millis(160);
const HEAVY_RECOIL_REACH: f32 = 0.25;
/// A turn whose motions would take longer plays its creatures' blows
/// together instead of one after another.
pub const TURN: Duration = Duration::from_millis(600);

/// The held frame at a blow's contact, by its weight: every motion on the map
/// stops and the struck is in reverse video.
pub fn held(weight: Weight) -> Duration {
    match weight {
        Weight::Light => Duration::ZERO,
        Weight::Solid => Duration::from_millis(40),
        Weight::Heavy => Duration::from_millis(110),
    }
}

fn recoil(weight: Weight) -> (Duration, f32) {
    match weight {
        Weight::Heavy => (HEAVY_RECOIL, HEAVY_RECOIL_REACH),
        Weight::Light | Weight::Solid => (RECOIL, RECOIL_REACH),
    }
}

/// Time a missile spends on each tile it crosses.
pub const STEP: Duration = Duration::from_millis(40);
/// How long damage and outcome words take to rise and fade.
pub const RISE: Duration = Duration::from_millis(800);
/// A skill's rise over the visitor (`Fx::Grew`): slower than a number, so it
/// is read once the blows are over.
pub const GROWTH: Duration = Duration::from_millis(1200);
/// Between the starts of two rises in one turn.
pub const GROWTH_GAP: Duration = Duration::from_millis(300);
/// The start of a hit's rise during which the tile flashes.
const FLASH: f32 = 0.2;
/// A death, after the recoil: the glyph holds, then sinks through blood into
/// the ground beneath.
pub const DEATH: Duration = Duration::from_millis(450);
/// The player's death: the same, slower, the light closing before the account.
pub const PLAYER_DEATH: Duration = Duration::from_millis(1500);
/// A forfeited find (`Fx::Vanish`): its glyph fades out in its own colour
/// where it lay, a short beat, no sink (nothing died).
pub const VANISH: Duration = Duration::from_millis(400);
/// The start of a death during which the glyph holds still in its own colour.
const HOLD: f32 = 0.15;
/// How far down a tile the sinking glyph drifts.
const SINK: f32 = 0.15;
/// The start of the player's damage during which the map shakes.
const SHAKE: f32 = 0.3;
/// An opening made (`Fx::Opened`, plan `openings`): its burst of streaks
/// fades inside this, and its `!` rises over the first `OPEN_RISE` of it.
pub const OPENED: Duration = Duration::from_millis(500);
const OPEN_RISE: f32 = 0.5;
/// The start of an opening's burst during which the map shakes: shorter and,
/// by `OPEN_JOLT`, lighter than the player's hurt.
const OPEN_SHAKE: f32 = 0.3;
const OPEN_JOLT: f32 = 0.5;
/// The `!` over an open creature: how high above its tile's top it hovers and
/// how it bobs on the frame clock, in tiles and seconds.
const HOVER: f32 = 0.2;
const BOB: f32 = 0.08;
const BOB_PERIOD: f32 = 1.2;
/// Streaks on each edge of the view at an opening's burst.
const STREAKS: u32 = 7;
/// The intent tint's ochre (`game`'s `INTENT_BG`, 70, 50, 10) at three times
/// its brightness: the game speaking, laid on after the grade (look rule 8).
const OPENING: Color32 = Color32::from_rgb(210, 150, 30);

/// A world tile.
type Tile = (i32, i32);

/// One of a turn's effects and when it plays (`Effects::add`); `times` is
/// `None` for what is not played: a move or blow or death with motion off,
/// and what is heard.
#[derive(Debug, Clone, PartialEq)]
pub struct Timed {
    pub fx: Fx,
    pub times: Option<Times>,
}

/// When an effect plays, on the frame clock from the `now` its turn was added
/// at, held frames counted. A time at a held frame is its end, except a blow's
/// contact, which is where its held frame begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Times {
    pub start: Duration,
    /// A blow's contact; anything else's start.
    pub contact: Duration,
    /// When it is over: a flight's landing.
    pub end: Duration,
}

const HURT: Rgb = Rgb(230, 70, 70);
const DAMAGE: Rgb = Rgb(240, 200, 90);
/// The palette's blood (docs/look.md): dull, never a bright red.
const BLOOD: Rgb = Rgb(120, 34, 30);

struct Playing {
    fx: Fx,
    /// On the motion clock (`Effects::clock`).
    start: Instant,
    /// `duration(fx)`, or shorter: an auto run's step lasts its delay.
    length: Duration,
}

/// A held frame: at `at` on the motion clock (a blow's contact) the motion
/// clock stands still for `length` of the frame clock.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hold {
    at: Instant,
    length: Duration,
}

/// The effects playing, each from when it starts. They play on the motion
/// clock, which is the frame clock stopped through every held frame, so a
/// heavy blow stops every motion on the map, words and missiles too.
#[derive(Default)]
pub struct Effects {
    playing: Vec<Playing>,
    /// In order of `at`, one per instant.
    holds: Vec<Hold>,
    /// Motion off: moves and blows are not played and every glyph stands on
    /// its tile. The key (F3) and `--still` that set it are the `motion`
    /// plan's slice 7.
    pub still: bool,
    /// No weather (`dust`), whatever the phase holds: tests and shots whose
    /// references predate it, until a strip asks for it.
    pub no_weather: bool,
    /// No embers (`embers`): tests and shots whose references predate them,
    /// until the `embers` strip asks for them.
    pub no_embers: bool,
    /// The player's `SpawnSeq` (`game::fx::player`): when a turn's motions
    /// would run over `TURN`, the player's blows still play in turn and the
    /// creatures' together after them.
    pub player: Option<SpawnSeq>,
    /// Tiles a move started on or ended on, from when it began on the motion
    /// clock: grass there stays leaned for `ground::LEAN`, longer than the
    /// move plays, so they outlive it.
    leaning: Vec<(Tile, Instant)>,
}

/// A frame's map: cells with the creatures at rest, the light, and the
/// creatures sliding (`Effects::place`).
pub type Placed = (Grid<Cell>, Grid<Option<Lit>>, Vec<Sliding>);

/// An open creature for `Effects::hover`: its `SpawnSeq`, world tile and view
/// cell.
pub type Open = (SpawnSeq, (i32, i32), (i32, i32));

/// A creature drawn between tiles this frame (sliding, leaning or recoiling):
/// where, in screen tiles from the view's corner, what it draws as, the light
/// where it is, the world tile it stands on and whether it is struck (drawn in
/// reverse video), so the flash and the rising words follow the glyph. A dying
/// creature is drawn from its death's glyph, its `alpha` falling as it sinks.
#[derive(Debug, Clone, PartialEq)]
pub struct Sliding {
    pub at: (f32, f32),
    pub cell: Cell,
    pub lit: Option<Lit>,
    pub tile: (i32, i32),
    pub flash: bool,
    pub alpha: f32,
}

pub fn duration(fx: &Fx) -> Duration {
    match fx {
        Fx::Flight(trail) => STEP * u32::try_from(trail.path.len()).unwrap_or(u32::MAX),
        Fx::Damage { .. } | Fx::Outcome { .. } => RISE,
        Fx::Death { .. } => DEATH,
        Fx::Move {
            how: Moved::Step, ..
        } => SLIDE,
        Fx::Move { .. } => THROWN,
        // Heard, never shown.
        Fx::Heard { .. } => Duration::ZERO,
        Fx::Opened { .. } => OPENED,
        Fx::Grew { .. } => GROWTH,
        Fx::Vanish { .. } => VANISH,
        // The lean, and the recoil from contact; the held frame is the motion
        // clock's, not the blow's.
        &Fx::Strike { weight, .. } => LEAN.max(CONTACT + recoil(weight).0),
    }
}

/// How far toward the struck the striker leans `gone` into its lean: out
/// fast to contact, then eased back.
fn lean(gone: Duration) -> f32 {
    if gone < CONTACT {
        let t = gone.as_secs_f32() / CONTACT.as_secs_f32();
        LEAN_REACH * (1.0 - (1.0 - t).powi(2))
    } else {
        let t = (gone - CONTACT).as_secs_f32() / (LEAN - CONTACT).as_secs_f32();
        LEAN_REACH * (1.0 - ease(Moved::Step, t))
    }
}

/// How far from the striker the struck is pushed `since` contact: knocked
/// out in the first third, then eased back.
fn recoiled(weight: Weight, since: Duration) -> f32 {
    let (length, reach) = recoil(weight);
    let t = (since.as_secs_f32() / length.as_secs_f32()).clamp(0.0, 1.0);
    const OUT: f32 = 0.3;
    if t < OUT {
        reach * (1.0 - (1.0 - t / OUT).powi(2))
    } else {
        reach * (1.0 - ease(Moved::Step, (t - OUT) / (1.0 - OUT)))
    }
}

/// The direction from `from` to `to`, a tile long along the longer axis.
fn toward(from: Tile, to: Tile) -> (f32, f32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = dx.abs().max(dy.abs()).max(1) as f32;
    (dx as f32 / long, dy as f32 / long)
}

/// Whether `fx` moves `who` or is a blow it gives or takes (`blows`).
fn involves(fx: &Fx, who: SpawnSeq, blows: bool) -> bool {
    match *fx {
        Fx::Move { who: mover, .. } => mover == who,
        Fx::Strike { who: by, whom, .. } => blows && (by == who || whom == who),
        _ => false,
    }
}

/// When `who` is done with what is queued for it in `lists`: its moves, and
/// its blows given and taken when `blows`.
fn free(lists: [&[Playing]; 2], who: SpawnSeq, blows: bool) -> Option<Instant> {
    lists
        .into_iter()
        .flatten()
        .filter(|playing| involves(&playing.fx, who, blows))
        .map(|playing| playing.start + playing.length)
        .max()
}

/// Adds a held frame, keeping `holds` in order; blows landing at one instant
/// hold once, for the longest.
fn hold(holds: &mut Vec<Hold>, at: Instant, length: Duration) {
    if length.is_zero() {
        return;
    }
    match holds.binary_search_by(|hold| hold.at.cmp(&at)) {
        Ok(same) => holds[same].length = holds[same].length.max(length),
        Err(place) => holds.insert(place, Hold { at, length }),
    }
}

/// How far along its tile a slide `t` of the way through its length is: a
/// step eases in and out, a shove or leap comes in fast and slows to a stop.
fn ease(how: Moved, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match how {
        Moved::Step => t * t * (3.0 - 2.0 * t),
        Moved::Shoved | Moved::Leapt => 1.0 - (1.0 - t).powi(3),
    }
}

/// `colour` `by` of the way to black.
fn dim(Rgb(r, g, b): Rgb, by: f32) -> Rgb {
    let keep = |c: u8| (f32::from(c) * (1.0 - by)).round() as u8;
    Rgb(keep(r), keep(g), keep(b))
}

/// The colour and opacity of a glyph `u` of the way through its sinking: its
/// own colour through the palette's blood in the first half, then the blood
/// fading into the ground beneath. Never brighter than either.
fn sink(own: Rgb, u: f32) -> (Rgb, f32) {
    let mix =
        |a: u8, b: u8, t: f32| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    let u = u.clamp(0.0, 1.0);
    if u < 0.5 {
        let t = u * 2.0;
        (
            Rgb(
                mix(own.0, BLOOD.0, t),
                mix(own.1, BLOOD.1, t),
                mix(own.2, BLOOD.2, t),
            ),
            1.0,
        )
    } else {
        (BLOOD, 2.0 * (1.0 - u))
    }
}

/// How far along something started at `start` is at `now`, from 0 to 1;
/// `None` before it starts and once it is over.
pub fn progress(start: Instant, duration: Duration, now: Instant) -> Option<f32> {
    let elapsed = now.checked_duration_since(start)?;
    (elapsed < duration).then(|| elapsed.as_secs_f32() / duration.as_secs_f32())
}

/// Where a missile `t` of the way along `path` is: between two tiles, and how
/// far from the first. It glides only between neighbouring tiles; an area,
/// listed nearest the centre first, appears tile by tile.
pub fn flight_at(path: &[Tile], t: f32) -> Option<(Tile, Tile, f32)> {
    let last = path.len().checked_sub(1)?;
    let along = (t.clamp(0.0, 1.0) * path.len() as f32).min(last as f32);
    let index = along.floor() as usize;
    let from = path[index];
    let to = path[(index + 1).min(last)];
    let neighbours = (from.0 - to.0).abs() <= 1 && (from.1 - to.1).abs() <= 1;
    Some(if neighbours {
        (from, to, along.fract())
    } else {
        (from, from, 0.0)
    })
}

/// How long a turn's motions (moves and blows, with their held frames) take
/// from `now`.
fn span((playing, holds): &(Vec<Playing>, Vec<Hold>), now: Instant) -> Duration {
    let end = playing
        .iter()
        .filter(|playing| matches!(playing.fx, Fx::Move { .. } | Fx::Strike { .. }))
        .map(|playing| playing.start + playing.length)
        .max()
        .map_or(Duration::ZERO, |end| end.saturating_duration_since(now));
    end + holds.iter().map(|hold| hold.length).sum::<Duration>()
}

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
                // Heard, never shown.
                Fx::Heard { .. } => continue,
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
                Fx::Grew { .. } => {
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
    fn clock_at(&self, now: Instant) -> (Instant, bool) {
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

    fn clock(&self, now: Instant) -> Instant {
        self.clock_at(now).0
    }

    /// Whether a blow's held frame stands at `now`: a held key's repeats do
    /// not cut it, a fresh press does.
    pub fn holding(&self, now: Instant) -> bool {
        self.clock_at(now).1
    }

    /// How far toward what it strikes, or away from what struck it, `who`
    /// standing on `at` is pushed at `clock` on the motion clock, in tiles;
    /// `None` when no blow moves it. Blows whose tiles are not where it stands
    /// are stale and show nothing.
    fn blown(&self, who: SpawnSeq, at: Tile, clock: Instant) -> Option<(f32, f32)> {
        let mut pushed = None;
        for playing in &self.playing {
            let Fx::Strike {
                who: by,
                whom,
                from,
                at: struck,
                weight,
            } = playing.fx
            else {
                continue;
            };
            let Some(gone) = clock.checked_duration_since(playing.start) else {
                continue;
            };
            if gone >= playing.length {
                continue;
            }
            let (dx, dy) = toward(from, struck);
            let mut push = |by: f32| {
                let (x, y) = pushed.get_or_insert((0.0, 0.0));
                *x += dx * by;
                *y += dy * by;
            };
            if by == who && from == at && gone < LEAN {
                push(lean(gone));
            }
            if whom == who && struck == at {
                push(
                    gone.checked_sub(CONTACT)
                        .map_or(0.0, |since| recoiled(weight, since)),
                );
            }
        }
        pushed
    }

    /// Whether the creature on `at` is struck at `clock`: a hit's flash.
    fn flashing(&self, at: Tile, clock: Instant) -> bool {
        self.playing.iter().any(|playing| {
            matches!(playing.fx, Fx::Damage { at: hit, .. } if hit == at)
                && progress(playing.start, playing.length, clock).is_some_and(|t| t < FLASH)
        })
    }

    /// `who`'s moves queued, in the order they play.
    fn moves(&self, who: SpawnSeq) -> impl Iterator<Item = (&Playing, Tile, Tile, Moved)> {
        self.playing
            .iter()
            .filter_map(move |playing| match playing.fx {
                Fx::Move {
                    who: mover,
                    from,
                    to,
                    how,
                } if mover == who => Some((playing, from, to, how)),
                _ => None,
            })
    }

    /// Where `who`, standing on `at`, is in its slide at `now` on the motion
    /// clock: the tiles it
    /// is between and how far along, or `None` at rest. A move still to come
    /// holds it on its first tile. Slides that do not end on `at` are stale
    /// (the floor changed under them) and show nothing.
    fn slide(&self, who: SpawnSeq, at: Tile, now: Instant) -> Option<(Tile, Tile, f32)> {
        let (_, _, end, _) = self.moves(who).last()?;
        if end != at {
            return None;
        }
        let (playing, from, to, how) = self
            .moves(who)
            .find(|(playing, ..)| now < playing.start + playing.length)?;
        let t = now
            .checked_duration_since(playing.start)
            .map_or(0.0, |gone| {
                gone.as_secs_f32() / playing.length.as_secs_f32()
            });
        Some((from, to, ease(how, t)))
    }

    /// Wakes the ground in `cells`, before creatures are painted on it: water
    /// swaps and breathes on the motion clock `seconds` after `started`, and
    /// grass leans where a move playing now starts or ends. Both read the
    /// world tile under each cell and only tiles in view, so a scroll moves
    /// nothing. With motion off the ground is still.
    pub fn ground(
        &self,
        cells: &mut Grid<Cell>,
        state: &GameState,
        layout: &Layout,
        started: Instant,
        now: Instant,
    ) {
        if self.still {
            return;
        }
        let clock = self.clock(now);
        let seconds = clock.saturating_duration_since(started).as_secs_f32();
        let view = camera(state, layout.width, layout.height);
        for y in 0..layout.height {
            for x in 0..layout.width {
                let at = view.screen_to_world((x, y));
                let Some(cell) = cells.get_mut(x, y) else {
                    continue;
                };
                match state.map.get(at.0, at.1) {
                    Some(Terrain::DeepWater) if cell.glyph == '~' => {
                        (cell.glyph, cell.fg) = ground::water(at, seconds, cell.fg);
                    }
                    Some(Terrain::Grass) if cell.glyph == '"' => {
                        if let Some(since) = self.stepped_on(at, clock) {
                            cell.glyph = ground::grass(since);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// The embers to draw over the ground this frame (`embers::emit`) on the
    /// motion clock, so a held frame stops them too: none with motion off or
    /// `no_embers`. `near` is the player's tile centre in screen tiles, which
    /// the cap's order measures from.
    pub fn embers(
        &self,
        flames: &[game::Flame],
        layout: &Layout,
        near: (f32, f32),
        started: Instant,
        now: Instant,
    ) -> Vec<Ember> {
        if self.still || self.no_embers {
            return Vec::new();
        }
        let seconds = self
            .clock(now)
            .saturating_duration_since(started)
            .as_secs_f32();
        embers::emit(flames, (layout.width, layout.height), near, seconds)
    }

    /// The dust to draw over the ground this frame (`dust::motes`) on the
    /// motion clock, so a held frame stops it too: none with motion off or in a
    /// phase without weather. `visitor` is the player's drawn centre in screen
    /// tiles, which turns the motes near it.
    pub fn dust(
        &self,
        (cells, light): (&Grid<Cell>, &Grid<Option<Lit>>),
        state: &GameState,
        layout: &Layout,
        visitor: Option<(f32, f32)>,
        started: Instant,
        now: Instant,
    ) -> Vec<Mote> {
        if self.still || self.no_weather {
            return Vec::new();
        }
        let seconds = self
            .clock(now)
            .saturating_duration_since(started)
            .as_secs_f32();
        let origin = camera(state, layout.width, layout.height).screen_to_world((0, 0));
        dust::motes(cells, light, origin, seconds, game::weather(state), visitor)
    }

    /// How long since the latest move playing at `clock` that starts or ends
    /// on `at` began, if one has.
    fn stepped_on(&self, at: Tile, clock: Instant) -> Option<Duration> {
        let playing = self.playing.iter().filter_map(|playing| match playing.fx {
            Fx::Move { from, to, .. } if from == at || to == at => Some(playing.start),
            _ => None,
        });
        let gone = self
            .leaning
            .iter()
            .filter(|&&(tile, _)| tile == at)
            .map(|&(_, start)| start);
        playing
            .chain(gone)
            .filter_map(|start| clock.checked_duration_since(start))
            .min()
    }

    /// The frame's cells and light with each creature at rest painted on its
    /// tile (a struck one in reverse video), and the creatures sliding,
    /// leaning or recoiling, to draw over the ground beneath.
    pub fn place(
        &self,
        layers: Layers,
        state: &GameState,
        layout: &Layout,
        now: Instant,
    ) -> Placed {
        let Layers {
            mut cells,
            mut light,
            creatures,
            ..
        } = layers;
        let clock = self.clock(now);
        let mut sliding = Vec::new();
        self.close_light(&mut light, clock);
        for creature in &creatures {
            let slide = self.slide(creature.who, creature.at, clock);
            let blown = self.blown(creature.who, creature.at, clock);
            let flash = self.flashing(creature.at, clock);
            if slide.is_none() && blown.is_none() {
                if let Some(cell) = cells.get_mut(creature.screen.0, creature.screen.1) {
                    creature.paint(cell);
                    if flash {
                        cell.bg = cell.fg;
                        cell.fg = Rgb(0, 0, 0);
                    }
                }
                continue;
            }
            let (from, to, along) = slide.unwrap_or((creature.at, creature.at, 0.0));
            let (bx, by) = blown.unwrap_or((0.0, 0.0));
            let off = |from: i32, to: i32, at: i32| (from - at) as f32 + (to - from) as f32 * along;
            let at = (
                creature.screen.0 as f32 + off(from.0, to.0, creature.at.0) + bx,
                creature.screen.1 as f32 + off(from.1, to.1, creature.at.1) + by,
            );
            let lit = light
                .get(at.0.round() as i32, at.1.round() as i32)
                .copied()
                .flatten();
            sliding.push(Sliding {
                at,
                cell: creature.cell,
                lit,
                tile: creature.at,
                flash,
                alpha: 1.0,
            });
        }
        for playing in &self.playing {
            let Fx::Death { who, at, glyph, .. } = &playing.fx else {
                continue;
            };
            let Some((x, y)) = screen_tile(state, layout, *at) else {
                continue;
            };
            let end = playing.start + playing.length;
            if clock >= end {
                continue;
            }
            // Gone from the grid already; it recoils with the blow that killed it.
            let (bx, by) = self.blown(*who, *at, clock).unwrap_or((0.0, 0.0));
            let (fg, alpha, drift) = match progress(playing.start, playing.length, clock) {
                Some(t) if t >= HOLD => {
                    let u = (t - HOLD) / (1.0 - HOLD);
                    let (fg, alpha) = sink(glyph.fg, u);
                    (fg, alpha, SINK * u)
                }
                _ => (glyph.fg, 1.0, 0.0),
            };
            let at_tile = (x as f32 + bx, y as f32 + by + drift);
            let lit = light
                .get(at_tile.0.round() as i32, at_tile.1.round() as i32)
                .copied()
                .flatten();
            sliding.push(Sliding {
                at: at_tile,
                cell: Cell { fg, ..*glyph },
                lit,
                tile: *at,
                flash: self.flashing(*at, clock),
                alpha,
            });
        }
        // A forfeited find: gone from the grid already, its glyph fades where
        // it lay, in its own colour.
        for playing in &self.playing {
            let Fx::Vanish { at, glyph } = &playing.fx else {
                continue;
            };
            let Some((x, y)) = screen_tile(state, layout, *at) else {
                continue;
            };
            let Some(t) = progress(playing.start, playing.length, clock) else {
                continue;
            };
            let at_tile = (x as f32, y as f32);
            sliding.push(Sliding {
                at: at_tile,
                cell: *glyph,
                lit: light.get(x, y).copied().flatten(),
                tile: *at,
                flash: false,
                alpha: 1.0 - t,
            });
        }
        (cells, light, sliding)
    }

    /// Whether the player's death is playing: the light is closing and the
    /// account waits for it.
    pub fn player_dying(&self) -> bool {
        self.playing
            .iter()
            .any(|playing| matches!(playing.fx, Fx::Death { who, .. } if Some(who) == self.player))
    }

    /// Closes the light over the player's death: every tile's light moves to
    /// black, so the map goes dark round the glyph and nothing glows.
    fn close_light(&self, light: &mut Grid<Option<Lit>>, clock: Instant) {
        let Some(shut) = self.playing.iter().find_map(|playing| match playing.fx {
            Fx::Death { who, .. } if Some(who) == self.player => {
                progress(playing.start, playing.length, clock).map(|t| t * t * (3.0 - 2.0 * t))
            }
            _ => None,
        }) else {
            return;
        };
        let to_bp = |bp: u32| (bp as f32 + (10_000.0 - bp as f32) * shut) as u32;
        for y in 0..light.height {
            for x in 0..light.width {
                let Some(slot) = light.get_mut(x, y) else {
                    continue;
                };
                *slot = Some(match *slot {
                    Some(lit) => Lit {
                        tint: dim(lit.tint, shut),
                        strength_bp: to_bp(lit.strength_bp),
                    },
                    None => Lit {
                        tint: Rgb(0, 0, 0),
                        strength_bp: to_bp(0),
                    },
                });
            }
        }
    }

    /// How far the map is pushed this frame, in pixels, while the player's
    /// slide eases the camera from where it followed them to where it follows
    /// them now: every tile glides with the scroll instead of jumping a cell.
    pub fn view_lag(
        &self,
        state: &GameState,
        layers: &Layers,
        layout: &Layout,
        now: Instant,
    ) -> Vec2 {
        let me = layers
            .player
            .and_then(|who| layers.creatures.iter().find(|creature| creature.who == who));
        let Some((me, (from, to, along))) =
            me.and_then(|me| Some((me, self.slide(me.who, me.at, self.clock(now))?)))
        else {
            return Vec2::ZERO;
        };
        let zone = (state.map.width, state.map.height);
        let origin = |at| Camera::follow(at, zone, (layout.width, layout.height)).origin;
        let (start, end, here) = (origin(from), origin(to), origin(me.at));
        let eased = |a: i32, b: i32| a as f32 + (b - a) as f32 * along;
        vec2(
            (here.0 as f32 - eased(start.0, end.0)) * TILE.x,
            (here.1 as f32 - eased(start.1, end.1)) * TILE.y,
        )
    }

    pub fn finish(&mut self) {
        self.playing.clear();
        self.holds.clear();
    }

    /// Drops what has ended; whether anything is left to play. The held
    /// frames go with the last of it, as the motion clock is only read while
    /// something plays.
    pub fn update(&mut self, now: Instant) -> bool {
        let clock = self.clock(now);
        for playing in &self.playing {
            if let Fx::Move { from, to, .. } = playing.fx
                && clock >= playing.start + playing.length
                && !self.still
            {
                self.leaning.push((from, playing.start));
                self.leaning.push((to, playing.start));
            }
        }
        self.leaning
            .retain(|&(_, start)| clock < start + ground::LEAN);
        self.playing
            .retain(|playing| clock < playing.start + playing.length);
        if self.playing.is_empty() {
            self.holds.clear();
        }
        !self.playing.is_empty()
    }

    /// What is showing at `now` on the frame clock, and how far along.
    fn showing(&self, now: Instant) -> impl Iterator<Item = (&Fx, f32)> {
        let clock = self.clock(now);
        self.playing.iter().filter_map(move |playing| {
            progress(playing.start, playing.length, clock).map(|t| (&playing.fx, t))
        })
    }

    /// How far the map is pushed this frame: a short, fading jolt while the
    /// player is hurt, and a lighter one as an opening is made. The strongest
    /// showing wins.
    pub fn shake(&self, now: Instant) -> Vec2 {
        self.showing(now)
            .filter_map(|(fx, t)| match fx {
                Fx::Damage {
                    to_player: true, ..
                } if t < SHAKE => Some((t / SHAKE, 1.0)),
                Fx::Opened { .. } if t < OPEN_SHAKE => Some((t / OPEN_SHAKE, OPEN_JOLT)),
                _ => None,
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(Vec2::ZERO, |(q, jolt)| {
                let fade = jolt * (1.0 - q);
                vec2(3.0 * fade * (q * 40.0).sin(), 2.0 * fade * (q * 53.0).cos())
            })
    }

    /// The `!` over each open creature (`light::Creature.open`), hovering
    /// above its glyph and bobbing on the frame clock (`started` to `now`),
    /// still with motion off. `open` is each one's `SpawnSeq`, world tile and
    /// view cell, read before `place`; one sliding is followed (`sliding`).
    /// One whose opening is being made is left to its rise (`draw`), drawn
    /// from the blow's contact.
    pub fn hover(
        &self,
        painter: &Painter,
        layout: &Layout,
        open: &[Open],
        sliding: &[Sliding],
        started: Instant,
        now: Instant,
    ) {
        let bob = if self.still {
            0.0
        } else {
            let phase = (now - started).as_secs_f32() / BOB_PERIOD;
            BOB * (phase * std::f32::consts::TAU).sin()
        };
        let clock = self.clock(now);
        for &(who, tile, screen) in open {
            // Its opening's burst still to come (the state is already open
            // as the turn's blows play) or rising.
            let rising = self.playing.iter().any(|playing| {
                matches!(playing.fx, Fx::Opened { who: one, .. } if one == who)
                    && clock < playing.start + playing.length
            });
            if rising {
                continue;
            }
            let rect = sliding
                .iter()
                .find(|creature| creature.tile == tile)
                .map_or_else(
                    || layout.tile_rect(screen),
                    |creature| layout.spot_rect(creature.at),
                );
            mark(painter, rect, HOVER + bob, 1.0);
        }
    }

    /// Missiles and rising words, over the drawn map; the words over a struck
    /// creature rise from where it is drawn (`sliding`), not from its tile.
    pub fn draw(
        &self,
        painter: &Painter,
        state: &GameState,
        layout: &Layout,
        sliding: &[Sliding],
        now: Instant,
    ) {
        let rect_of = |at| {
            sliding
                .iter()
                .find(|creature| creature.tile == at)
                .map(|creature| layout.spot_rect(creature.at))
                .or_else(|| screen_tile(state, layout, at).map(|tile| layout.tile_rect(tile)))
        };
        for (fx, t) in self.showing(now) {
            match fx {
                Fx::Flight(trail) => {
                    let Some((from, to, frac)) = flight_at(&trail.path, t) else {
                        continue;
                    };
                    let (Some(from), Some(to)) = (rect_of(from), rect_of(to)) else {
                        continue;
                    };
                    let rect = Rect::from_min_size(from.min.lerp(to.min, frac), TILE);
                    painter.rect_filled(rect, 0.0, BG);
                    painter.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        trail.glyph,
                        map_font(),
                        color(trail.fg),
                    );
                }
                &Fx::Damage {
                    at,
                    amount,
                    to_player,
                    ..
                } => {
                    let colour = if to_player { HURT } else { DAMAGE };
                    rise(
                        painter,
                        rect_of(at),
                        0.5,
                        &amount.to_string(),
                        color(colour),
                        t,
                    );
                }
                &Fx::Outcome { at, kind } => {
                    // A row above the damage, which a graze also deals.
                    rise(painter, rect_of(at), 1.5, word(kind), FG, t);
                }
                Fx::Grew { at, skill, level } => {
                    rise(
                        painter,
                        rect_of(*at),
                        2.5,
                        &format!("{skill} {level}"),
                        FG,
                        t,
                    );
                }
                &Fx::Opened { who, at } => {
                    streaks(painter, who, t);
                    // From the glyph up into its hover, slowing as it comes.
                    let u = 1.0 - (1.0 - (t / OPEN_RISE).min(1.0)).powi(2);
                    if let Some(rect) = rect_of(at) {
                        mark(painter, rect, -0.5 + (HOVER + 0.5) * u, 1.0);
                    }
                }
                Fx::Death { .. }
                | Fx::Move { .. }
                | Fx::Strike { .. }
                | Fx::Heard { .. }
                | Fx::Vanish { .. } => {}
            }
        }
    }
}

/// The creatures between tiles, over the drawn ground: as the map draws a
/// creature on its tile, glyph or sprite, tinted by the light where it is; a
/// struck one as its glyph in reverse video.
pub fn draw_sliding(
    painter: &Painter,
    layout: &Layout,
    sliding: &[Sliding],
    sprites: Option<(&Atlas, Duration)>,
) {
    let font = map_font();
    for creature in sliding {
        let rect = layout.spot_rect(creature.at);
        if creature.flash {
            // Struck: reverse video, as a struck tile at rest.
            let fg = creature
                .lit
                .map_or(creature.cell.fg, |lit| tint(creature.cell.fg, lit));
            painter.rect_filled(rect, 0.0, color(fg));
            glyph(painter, rect, creature.cell.glyph, Color32::BLACK, &font);
            continue;
        }
        let sprite = sprites
            .zip(creature.cell.sprite)
            .and_then(|((atlas, elapsed), sprite)| Some((atlas, atlas.uv(sprite, elapsed)?)));
        if let Some((atlas, uv)) = sprite {
            let shade = creature
                .lit
                .map_or(Rgb(255, 255, 255), |lit| tint(Rgb(255, 255, 255), lit));
            painter.image(
                atlas.texture(),
                fit(rect, atlas_cell(sprites)),
                uv,
                color(shade).gamma_multiply(creature.alpha),
            );
        } else if creature.cell.glyph != ' ' {
            let fg = creature
                .lit
                .map_or(creature.cell.fg, |lit| tint(creature.cell.fg, lit));
            glyph(
                painter,
                rect,
                creature.cell.glyph,
                color(fg).gamma_multiply(creature.alpha),
                &font,
            );
        }
    }
}

fn word(kind: Outcome) -> &'static str {
    match kind {
        Outcome::Miss => "miss",
        Outcome::Graze => "graze",
        Outcome::Dodge => "dodge",
        Outcome::Deflect => "deflect",
        Outcome::Absorbed => "absorbed",
    }
}

/// Text rising a row from `lift` rows above `tile` and fading, on a black
/// backing so it reads over the map.
fn rise(painter: &Painter, tile: Option<Rect>, lift: f32, text: &str, colour: Color32, t: f32) {
    let Some(tile) = tile else {
        return;
    };
    let fade = 1.0 - t * t;
    let centre = tile.center() - vec2(0.0, TILE.y * (lift + t));
    let galley = painter.layout_no_wrap(text.into(), FontId::monospace(TEXT), colour);
    let rect = Align2::CENTER_CENTER.anchor_size(centre, galley.size());
    painter.rect_filled(rect, 0.0, BG.gamma_multiply(fade));
    painter.galley(rect.min, galley, colour.gamma_multiply(fade));
}

/// The `!` of an opening, centred over `tile` and `lift` tiles above its top
/// (−0.5: on the glyph), in the intent ochre.
fn mark(painter: &Painter, tile: Rect, lift: f32, alpha: f32) {
    let centre = tile.center_top() - vec2(0.0, TILE.y * lift);
    painter.text(
        centre,
        Align2::CENTER_CENTER,
        '!',
        FontId::monospace(TILE.y),
        OPENING.gamma_multiply(alpha),
    );
}

/// An opening's burst at the edges of the view (the painter's clip): thin
/// lines from each edge inward, fading over `t`, laid out by a hash of `who`
/// so two openings differ and a shot is the same every run. Thin lines only
/// (look rule 9), never over the panels (the chrome keeps no colour).
fn streaks(painter: &Painter, who: SpawnSeq, t: f32) {
    let fade = 1.0 - t;
    if fade <= 0.0 {
        return;
    }
    let view = painter.clip_rect().shrink(3.0);
    let short = view.width().min(view.height());
    let stroke = Stroke::new(1.5, OPENING.gamma_multiply(fade));
    // The four edges: a corner each starts from, the way along it and the way in.
    let edges = [
        (view.left_top(), vec2(1.0, 0.0), vec2(0.0, 1.0)),
        (view.left_bottom(), vec2(1.0, 0.0), vec2(0.0, -1.0)),
        (view.left_top(), vec2(0.0, 1.0), vec2(1.0, 0.0)),
        (view.right_top(), vec2(0.0, 1.0), vec2(-1.0, 0.0)),
    ];
    for (edge, (corner, along, inward)) in (0u64..).zip(edges) {
        let span = if along.x > 0.0 {
            view.width()
        } else {
            view.height()
        };
        for k in 0..STREAKS {
            let roll = hash(who, edge, u64::from(k));
            let jitter = (roll & 0xff) as f32 / 255.0 - 0.5;
            let reach = 0.04 + 0.06 * ((roll >> 8) & 0xff) as f32 / 255.0;
            let along_by = (k as f32 + 0.5 + 0.6 * jitter) / STREAKS as f32 * span;
            // Drawn inward from the edge, drawing back toward it as it fades.
            let from = corner + along * along_by;
            let to = from + inward * short * reach * (0.6 + 0.4 * fade);
            painter.line_segment([from, to], stroke);
        }
    }
}

/// A fixed mix of three numbers (splitmix64's finaliser): look only, never an
/// RNG.
fn hash(who: SpawnSeq, edge: u64, k: u64) -> u64 {
    let mut z = who
        .0
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(edge << 32)
        .wrapping_add(k);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use game::Trail;

    use super::*;

    fn gone() -> Cell {
        Cell {
            glyph: 'g',
            fg: Rgb(200, 200, 200),
            bg: Rgb(0, 0, 0),
            sprite: None,
        }
    }

    fn flight(len: i32) -> Fx {
        Fx::Flight(Trail {
            glyph: '|',
            fg: Rgb(1, 1, 1),
            path: (1..=len).map(|x| (x, 0)).collect(),
        })
    }

    #[test]
    fn progress_runs_from_start_to_end() {
        let start = Instant::now();
        let second = Duration::from_secs(1);
        assert_eq!(progress(start + second, second, start), None, "not yet");
        assert_eq!(progress(start, second, start), Some(0.0));
        assert_eq!(progress(start, second, start + second / 2), Some(0.5));
        assert_eq!(progress(start, second, start + second), None, "over");
    }

    #[test]
    fn a_missile_glides_between_neighbours_and_jumps_across_an_area() {
        let line = [(1, 0), (2, 0), (3, 0), (4, 0)];
        assert_eq!(flight_at(&line, 0.0), Some(((1, 0), (2, 0), 0.0)));
        assert_eq!(flight_at(&line, 0.375), Some(((2, 0), (3, 0), 0.5)));
        assert_eq!(flight_at(&line, 1.0), Some(((4, 0), (4, 0), 0.0)));
        let area = [(5, 5), (7, 5)];
        assert_eq!(flight_at(&area, 0.25), Some(((5, 5), (5, 5), 0.0)));
        assert_eq!(flight_at(&[], 0.5), None);
    }

    #[test]
    fn flights_play_in_turn_and_their_hits_wait_for_them() {
        let now = Instant::now();
        let mut effects = Effects::default();
        let death = Fx::Death {
            who: game::SpawnSeq(0),
            at: (3, 0),
            glyph: gone(),
            from: None,
        };
        effects.add(vec![flight(3), flight(2), death], now, None);
        let starts: Vec<Instant> = effects.playing.iter().map(|p| p.start).collect();
        assert_eq!(starts, [now, now + STEP * 3, now + STEP * 5]);

        // Effects added mid-flight wait for it too.
        effects.add(
            vec![Fx::Death {
                who: game::SpawnSeq(0),
                at: (0, 0),
                glyph: gone(),
                from: None,
            }],
            now + STEP,
            None,
        );
        assert_eq!(effects.playing[3].start, now + STEP * 5);

        assert!(effects.update(now + STEP * 5));
        assert!(!effects.update(now + STEP * 5 + DEATH));
    }

    fn strike(who: u64, whom: u64, from: Tile, at: Tile, weight: Weight) -> Fx {
        Fx::Strike {
            who: SpawnSeq(who),
            whom: SpawnSeq(whom),
            from,
            at,
            weight,
        }
    }

    fn hit(at: Tile) -> Fx {
        Fx::Damage {
            at,
            amount: 5,
            blocked: 0,
            to_player: false,
        }
    }

    fn grew(skill: &str, level: u32) -> Fx {
        Fx::Grew {
            at: (0, 0),
            skill: skill.to_string(),
            level,
        }
    }

    #[test]
    fn a_rise_plays_after_the_last_blows_outcome_and_two_are_a_gap_apart() {
        let now = Instant::now();
        let mut effects = Effects::default();
        // The rise is pushed during the blow, before its outcome.
        effects.add(
            vec![
                strike(1, 2, (0, 0), (1, 0), Weight::Solid),
                grew("dodge", 3),
                hit((1, 0)),
                grew("poise", 2),
            ],
            now,
            None,
        );
        let start = |i: usize| effects.playing[i].start;
        let outcome_end = start(2) + effects.playing[2].length;
        assert!(
            start(1) >= outcome_end,
            "after the number it must not cover"
        );
        assert!(start(1) >= start(0) + effects.playing[0].length);
        assert_eq!(start(3), start(1) + GROWTH_GAP);
        assert_eq!(effects.playing[1].length, GROWTH);
    }

    #[test]
    fn a_rise_alone_starts_at_once() {
        let now = Instant::now();
        let mut effects = Effects::default();
        effects.add(vec![grew("dodge", 3)], now, None);
        assert_eq!(effects.playing[0].start, now);
    }

    #[test]
    fn contact_falls_at_the_leans_fifty_ms() {
        let now = Instant::now();
        let mut effects = Effects::default();
        let blow = strike(1, 2, (0, 0), (1, 0), Weight::Heavy);
        effects.add(vec![blow, hit((1, 0))], now, None);
        assert_eq!(
            effects.playing[1].start,
            now + CONTACT,
            "the hit rises at contact"
        );
        assert!(!effects.holding(now + CONTACT / 2));
        assert!(effects.holding(now + CONTACT));
        let contact = effects.clock(now + CONTACT);
        assert_eq!(
            effects.blown(SpawnSeq(1), (0, 0), contact),
            Some((LEAN_REACH, 0.0)),
            "the lean is at its reach"
        );
        assert_eq!(
            effects.blown(SpawnSeq(2), (1, 0), contact),
            Some((0.0, 0.0)),
            "the recoil starts there"
        );
        assert!(effects.flashing((1, 0), contact));
        let (_, reach) = recoil(Weight::Heavy);
        let after = effects.clock(now + CONTACT + held(Weight::Heavy) + HEAVY_RECOIL / 3);
        let (away, _) = effects.blown(SpawnSeq(2), (1, 0), after).unwrap();
        assert!(away > reach * 0.9, "knocked away from the striker: {away}");
    }

    #[test]
    fn a_death_starts_when_the_recoil_is_over_and_the_players_lasts_longer() {
        let now = Instant::now();
        let mut effects = Effects {
            player: Some(SpawnSeq(2)),
            ..Effects::default()
        };
        let blow = strike(1, 2, (0, 0), (1, 0), Weight::Heavy);
        let death = |who| Fx::Death {
            who: SpawnSeq(who),
            at: (1, 0),
            glyph: gone(),
            from: Some((0, 0)),
        };
        effects.add(vec![blow, death(2)], now, None);
        let dying = &effects.playing[1];
        assert_eq!(dying.start, now + CONTACT + HEAVY_RECOIL);
        assert_eq!(dying.length, PLAYER_DEATH);
        assert!(effects.player_dying());
        effects.finish();
        assert!(!effects.player_dying());
    }

    #[test]
    fn a_death_in_a_flight_waits_for_it_and_lasts_the_sinking() {
        let now = Instant::now();
        let mut effects = Effects::default();
        let death = Fx::Death {
            who: SpawnSeq(5),
            at: (3, 0),
            glyph: gone(),
            from: None,
        };
        effects.add(vec![flight(3), death], now, None);
        assert_eq!(effects.playing[1].length, DEATH);
        assert!(!effects.player_dying());
    }

    #[test]
    fn a_heavy_blow_stops_every_other_motion_for_its_hold() {
        let now = Instant::now();
        let mut effects = Effects::default();
        let walker = Fx::Move {
            who: SpawnSeq(3),
            from: (5, 5),
            to: (6, 5),
            how: Moved::Step,
        };
        let blow = strike(1, 2, (0, 0), (1, 0), Weight::Heavy);
        effects.add(vec![walker, blow], now, None);
        let along = |at: Instant| {
            let clock = effects.clock(at);
            effects.slide(SpawnSeq(3), (6, 5), clock).map(|(.., t)| t)
        };
        let hold = held(Weight::Heavy);
        let at_contact = along(now + CONTACT);
        assert!(at_contact.is_some_and(|t| t > 0.0), "the walk is under way");
        assert_eq!(along(now + CONTACT + hold / 2), at_contact, "held");
        assert_eq!(
            along(now + CONTACT + hold - Duration::from_millis(1)),
            at_contact
        );
        assert!(along(now + CONTACT + hold + Duration::from_millis(10)) > at_contact);
        // A light blow holds nothing.
        let mut light = Effects::default();
        light.add(vec![strike(1, 2, (0, 0), (1, 0), Weight::Light)], now, None);
        assert!(!light.holding(now + CONTACT));
    }

    #[test]
    fn a_turns_blows_play_in_turn_and_five_are_over_inside_600_ms() {
        let now = Instant::now();
        let mut effects = Effects {
            player: Some(SpawnSeq(0)),
            ..Effects::default()
        };
        effects.add(
            vec![
                strike(0, 1, (0, 0), (1, 0), Weight::Light),
                strike(1, 0, (1, 0), (0, 0), Weight::Light),
            ],
            now,
            None,
        );
        let light = duration(&strike(0, 1, (0, 0), (1, 0), Weight::Light));
        assert_eq!(effects.playing[1].start, now + light, "one after the other");

        for weight in [Weight::Light, Weight::Heavy] {
            let mut effects = Effects {
                player: Some(SpawnSeq(0)),
                ..Effects::default()
            };
            let around = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];
            let blows = (1..)
                .zip(around)
                .map(|(who, from)| strike(who, 0, from, (0, 0), weight));
            effects.add(blows.collect(), now, None);
            assert!(effects.update(now + Duration::from_millis(100)));
            assert!(
                !effects.update(now + TURN),
                "{weight:?}: over inside {TURN:?}"
            );
        }
    }

    #[test]
    fn a_creature_steps_before_it_strikes() {
        let now = Instant::now();
        let mut effects = Effects::default();
        let step = Fx::Move {
            who: SpawnSeq(1),
            from: (3, 0),
            to: (2, 0),
            how: Moved::Step,
        };
        effects.add(
            vec![step, strike(1, 0, (2, 0), (1, 0), Weight::Solid)],
            now,
            None,
        );
        assert_eq!(effects.playing[1].start, now + SLIDE);
    }

    #[test]
    fn only_the_players_hurt_shakes_the_map() {
        let now = Instant::now();
        let hurt = |to_player| Fx::Damage {
            at: (0, 0),
            amount: 2,
            blocked: 0,
            to_player,
        };
        let mut effects = Effects::default();
        effects.add(vec![hurt(false)], now, None);
        assert_eq!(effects.shake(now + RISE / 10), Vec2::ZERO);
        effects.add(vec![hurt(true)], now, None);
        assert_ne!(effects.shake(now + RISE / 10), Vec2::ZERO);
        assert_eq!(effects.shake(now + RISE / 2), Vec2::ZERO, "settled");
        effects.finish();
        assert!(!effects.update(now));
    }

    #[test]
    fn an_opening_bursts_at_its_blows_contact_and_shakes_less_than_a_hurt() {
        let now = Instant::now();
        let opened = Fx::Opened {
            who: SpawnSeq(2),
            at: (1, 0),
        };
        let mut effects = Effects::default();
        let trip = strike(1, 2, (0, 0), (1, 0), Weight::Light);
        let timed = effects.add(vec![trip, opened.clone()], now, None);
        assert_eq!(effects.playing[1].start, now + CONTACT, "at the contact");
        let times = timed[1].times.expect("played");
        assert_eq!(times.end - times.start, OPENED);
        // A light blow holds no frame, so the motion clock is the frame clock.
        let jolt = effects.shake(now + CONTACT + OPENED / 10).length();
        assert!(jolt > 0.0);
        assert_eq!(
            effects.shake(now + CONTACT + OPENED / 2),
            Vec2::ZERO,
            "settled"
        );
        let hurt = Fx::Damage {
            at: (0, 0),
            amount: 2,
            blocked: 0,
            to_player: true,
        };
        let mut hurting = Effects::default();
        hurting.add(vec![hurt], now, None);
        // The same point of each jolt's own curve.
        let q = OPENED.mul_f32(OPEN_SHAKE / 10.0);
        let at = RISE.mul_f32(SHAKE / 10.0);
        assert!(
            effects.shake(now + CONTACT + q).length() < hurting.shake(now + at).length(),
            "lighter than the player's hurt"
        );

        let mut still = Effects {
            still: true,
            ..Effects::default()
        };
        let timed = still.add(vec![opened], now, None);
        assert_eq!(timed[0].times, None, "motion off: no burst");
        assert_eq!(still.shake(now), Vec2::ZERO);
    }
}
