//! Effects on the map (ADR 0022), on the frame clock: a creature slides from tile to tile and the view eases after the player (docs/plans/motion.md), a striker leans in and the struck recoils, a heavy blow holding every motion for a moment at contact, a missile glides from tile to tile, damage and what a blow did rise from the struck tile, a struck tile flashes in reverse video, the dying recoil and sink through blood into the ground (the player's death closing the light), the map shakes when the player is hurt, and an opening made bursts (a lighter shake, streaks at the view's edges, a `!` rising from the creature into a hover that stays, bobbing, while it is open). Glyphs and text on the cell grid, so they keep the terminal look. Any input finishes them all.

mod draw;
mod plan;

use std::time::{Duration, Instant};

use eframe::egui::Color32;
#[cfg(test)]
use eframe::egui::Vec2;
use game::{Cell, Fx, Grid, Lit, Moved, Rgb, SpawnSeq, Weight};

use crate::{ground, ripple};

pub use draw::draw_sliding;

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
/// The longest a flight lasts, however far it goes: a long bolt at `STEP` a
/// tile was still flying well after the turn's steps (`SLIDE`) had ended.
pub const FLIGHT: Duration = Duration::from_millis(200);

/// The glyph a missile flies as: a line glyph (`- | / \`) turned along its
/// path, from its first tile to its last, so a lance shot upward reads as `|`;
/// any other glyph as it is. The map's y grows downward.
pub fn oriented(glyph: char, path: &[(i32, i32)]) -> char {
    if !matches!(glyph, '-' | '|' | '/' | '\\') {
        return glyph;
    }
    let (Some(&(x0, y0)), Some(&(x1, y1))) = (path.first(), path.last()) else {
        return glyph;
    };
    let (dx, dy) = (x1 - x0, y1 - y0);
    if dx == 0 && dy == 0 {
        glyph
    } else if dy.abs() * 2 <= dx.abs() {
        '-'
    } else if dx.abs() * 2 <= dy.abs() {
        '|'
    } else if (dx > 0) == (dy > 0) {
        '\\'
    } else {
        '/'
    }
}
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
    /// Rings playing: centre, when each leaves and its weight. On the frame
    /// clock and apart from `playing`, so no key cuts one and no held frame
    /// stops it.
    ripples: Vec<(Tile, Instant, Weight, f32)>,
    /// Rings so far, hashed into each one's last field, from -1 to 1: where
    /// its double goes. No RNG, so shots repeat.
    rung: u32,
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
        Fx::Flight(trail) => {
            (STEP * u32::try_from(trail.path.len()).unwrap_or(u32::MAX)).min(FLIGHT)
        }
        Fx::Damage { .. } | Fx::Outcome { .. } => RISE,
        Fx::Death { .. } => DEATH,
        Fx::Move {
            how: Moved::Step, ..
        } => SLIDE,
        Fx::Move { .. } => THROWN,
        // Heard, never shown; a sign is the notice's.
        Fx::Heard { .. } | Fx::Sign { .. } => Duration::ZERO,
        Fx::Opened { .. } => OPENED,
        Fx::Grew { .. } | Fx::Spark { .. } => GROWTH,
        Fx::Vanish { .. } => VANISH,
        Fx::Ripple { .. } => ripple::length(),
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
        self.ripples
            .retain(|&(_, start, ..)| now < start + ripple::length());
        !self.playing.is_empty() || !self.ripples.is_empty()
    }

    /// Drops the rings too, which `finish` leaves: the game they were in is
    /// gone.
    pub fn still_water(&mut self) {
        self.ripples.clear();
    }

    /// Whether a blow's held frame stands at `now`: a held key's repeats do
    /// not cut it, a fresh press does.
    pub fn holding(&self, now: Instant) -> bool {
        self.clock_at(now).1
    }
}

#[cfg(test)]
mod tests;
