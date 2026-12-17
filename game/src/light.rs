//! Light as data: every source's reach on each tile in view, blocked by walls, and the line and lit sets sight reads (ADR 0041). `render_view` bakes it into cell colours, as a terminal needs; a frontend that can blend draws it from `render_layers` instead.

use crate::camera::camera;
use crate::cell::{Cell, Rgb};
use crate::entity::{Health, Light, Position, SpawnSeq};
use crate::fov;
use crate::map::Grid;
use crate::map::Tile;
use crate::phase::Palette;
use crate::state::{GameState, render_ground};
use hecs::Entity;
use std::collections::{BTreeMap, BTreeSet};

/// Light on one tile: colours move `strength_bp` / 10 000 of the way toward
/// `tint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lit {
    pub tint: Rgb,
    pub strength_bp: u32,
}

/// A number in 0..1 from a whole number and a salt: the flicker's only
/// source of irregularity (no RNG, no clock: look only, and the same every
/// run).
fn hash(n: u32, salt: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x >> 8) as f32 / (1_u32 << 24) as f32
}

fn smooth(f: f32) -> f32 {
    f * f * (3.0 - 2.0 * f)
}

/// Smooth noise in -1..1 that turns about once per unit of `t`.
fn noise(t: f32, salt: u32) -> f32 {
    let whole = t.floor();
    let a = hash(whole as u32, salt) * 2.0 - 1.0;
    let b = hash(whole as u32 + 1, salt) * 2.0 - 1.0;
    a + (b - a) * smooth(t - whole)
}

/// Smooth noise in about -1..1 of three speeds at once (each next one about
/// twice as quick and half as strong), so it never settles into one rhythm.
fn octaves(t: f32, salt: u32) -> f32 {
    (noise(t, salt) + 0.5 * noise(t * 2.13, salt + 100) + 0.25 * noise(t * 4.37, salt + 200)) / 1.75
}

/// The flame's gutters (below zero) and flares (above) at `seconds`. Time is
/// cut into slots; a hash of each slot says whether one starts in it, when,
/// how deep and how fast it comes back, so no two are alike and their spacing
/// has no beat. A draught comes and goes over several seconds: gutters crowd
/// in it and are rare outside it.
fn gusts(seconds: f32) -> f32 {
    const SLOT: f32 = 0.35;
    let now = (seconds / SLOT).floor() as u32;
    let mut sum = 0.0;
    // A gutter's climb back outlasts its slot.
    for slot in now.saturating_sub(3)..=now {
        let start = slot as f32 * SLOT;
        let age = seconds - start - hash(slot, 2) * SLOT;
        if age < 0.0 {
            continue;
        }
        let draught = noise(start * 0.21, 7).max(0.0);
        let roll = hash(slot, 1);
        if roll < 0.06 + 0.5 * draught {
            let depth = 0.3 + 0.75 * hash(slot, 3);
            let fall = 0.03 + 0.04 * hash(slot, 4);
            let back = 0.07 + 0.20 * hash(slot, 5);
            let dip = |age: f32, depth: f32| {
                if age < 0.0 {
                    0.0
                } else if age < fall {
                    -depth * age / fall
                } else {
                    // Back up a little past rest, then settle.
                    let a = (age - fall) / back;
                    -depth * (-a).exp() + 0.25 * depth * a * (-1.2 * a).exp()
                }
            };
            sum += dip(age, depth);
            if hash(slot, 6) < 0.35 {
                sum += dip(age - 0.09 - 0.08 * hash(slot, 8), depth * 0.6);
            }
        } else if roll > 0.93 {
            let height = 0.35 + 0.7 * hash(slot, 3);
            let rise = 0.05;
            let fade = 0.12 + 0.15 * hash(slot, 5);
            sum += if age < rise {
                height * age / rise
            } else {
                height * (-(age - rise) / fade).exp()
            };
        }
    }
    sum
}

/// One moment of the held light's flicker: scales on how far it reaches and
/// how strongly it lights, and its warmth from -1 (the palette's deep end) to
/// 1 (its pale end). Look only: the frontend passes it in from its frame
/// clock, so what the character can see (the rule's radius, `fov`) never
/// moves with it, and it is never saved or drawn from `GameState.rngs`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flicker {
    pub reach: f32,
    pub strength: f32,
    pub warmth: f32,
    /// Where the flame's heart has swayed to, in tiles from its source: the
    /// pool's distances are measured from here, so the pool leans with it.
    pub sway: (f32, f32),
    /// The flame's lean, as the cosine and sine parts of how far the pool's
    /// edge reaches out on the side it leans to and pulls in on the other (a
    /// scale on the reach): the pool goes lopsided, so which tiles are lit
    /// moves, not only how brightly. Light is drawn per tile, so a lean of a
    /// fraction of a tile shows as nothing.
    pub lean: (f32, f32),
    /// The pool's lobes, one per `HARMONICS` entry, as the cosine and sine
    /// parts of how far its edge bulges (a scale on the reach) and toward
    /// what angle, so the pool is never a perfect disc and its shape drifts;
    /// at rest both are nil.
    pub lobes: [(f32, f32); 3],
    /// The clock this was made at, so `of` can shift it per source; `None`
    /// for the still frame.
    pub seconds: Option<f32>,
}

impl Flicker {
    /// This flame's own moment for the source `seq`: the same clock, shifted
    /// by a fixed offset of the source's `SpawnSeq`, so lights never pulse
    /// together. The still frame stays still.
    pub fn of(self, seq: u64) -> Self {
        match self.seconds {
            None => self,
            Some(seconds) => Self::at(seconds + (seq % 97) as f32 * 0.37),
        }
    }

    /// The ruled bounds (docs/look.md, The flicker strip), each a scale on the
    /// lit values. The mock shots read these too, so they cannot drift.
    pub const REACH: (f32, f32) = (0.86, 1.12);
    pub const STRENGTH: (f32, f32) = (0.60, 1.40);
    /// How far the heart may sway from its source, in tiles on each axis.
    pub const SWAY: f32 = 1.0;
    /// The most the lean may stretch the reach on one side and pull it in
    /// on the other.
    pub const LEAN: f32 = 0.35;
    /// The angular harmonics of the lobes: how many bulges each one puts
    /// round the pool. No first harmonic: a one-sided bulge is the lean's.
    pub const HARMONICS: [f32; 3] = [2.0, 3.0, 5.0];
    /// The most all the lobes together may bulge or pinch the reach.
    pub const LOBE: f32 = 0.2;

    /// The light at rest: the stopped clock, a terminal, a test.
    pub const REST: Flicker = Flicker {
        reach: 1.0,
        strength: 1.0,
        warmth: 0.0,
        sway: (0.0, 0.0),
        lean: (0.0, 0.0),
        lobes: [(0.0, 0.0); 3],
        seconds: None,
    };

    /// `self` held inside the bounds.
    pub fn clamped(self) -> Self {
        let total: f32 = self.lobes.iter().map(|(a, b)| a.hypot(*b)).sum();
        // A hair inside the bound, so clamping again changes nothing.
        let shrink = if total > Self::LOBE {
            0.999 * Self::LOBE / total
        } else {
            1.0
        };
        let leaning = self.lean.0.hypot(self.lean.1);
        let upright = if leaning > Self::LEAN {
            0.999 * Self::LEAN / leaning
        } else {
            1.0
        };
        Self {
            reach: self.reach.clamp(Self::REACH.0, Self::REACH.1),
            strength: self.strength.clamp(Self::STRENGTH.0, Self::STRENGTH.1),
            warmth: self.warmth.clamp(-1.0, 1.0),
            sway: (
                self.sway.0.clamp(-Self::SWAY, Self::SWAY),
                self.sway.1.clamp(-Self::SWAY, Self::SWAY),
            ),
            lean: (self.lean.0 * upright, self.lean.1 * upright),
            lobes: self.lobes.map(|(a, b)| (a * shrink, b * shrink)),
            seconds: self.seconds,
        }
    }

    /// The scale the lean and the lobes put on the reach toward `angle`
    /// (radians).
    pub fn lobe(self, angle: f32) -> f32 {
        1.0 + self.lean.0 * angle.cos()
            + self.lean.1 * angle.sin()
            + Self::HARMONICS
                .iter()
                .zip(self.lobes)
                .map(|(k, (a, b))| a * (k * angle).cos() + b * (k * angle).sin())
                .sum::<f32>()
    }

    /// How much of the strength's swing reaches a tile `t` of the way out
    /// (0 at the heart, 1 at the edge): little at the heart, all at the rim,
    /// as a flame's core burns steady while its fringe comes and goes.
    pub fn swing_at(t: f32) -> f32 {
        0.2 + 0.8 * t.clamp(0.0, 1.0)
    }

    /// The flicker `seconds` into the frontend's clock: a flame, not a
    /// dimmer. It burns near rest with a small quick shiver, gutters at
    /// irregular moments (a fast drop, an uneven climb back, sometimes
    /// twice), flares now and then, and is restless while a draught passes
    /// and calm between. Summed waves, however unrelated, read as a lamp
    /// being turned up and down (the owner's ruling, docs/look.md). A pure
    /// function of the time, at rest at zero, so a stopped clock draws one
    /// fixed frame; its irregularity is a hash of the time, never an RNG.
    pub fn at(seconds: f32) -> Self {
        let seconds = seconds.max(0.0);
        let shiver = 0.08 * noise(seconds * 11.0, 11) + 0.05 * noise(seconds * 23.0, 12);
        let wander = 0.12 * noise(seconds * 0.6, 13);
        let gust = gusts(seconds);
        let body = wander + gust;
        // The first moments ease out of rest, so the stopped clock's frame
        // and the running one's first frames meet.
        let ease = smooth((seconds / 0.3).min(1.0));
        // The lean: one direction for the whole flame, a draught's, wandering
        // over seconds, never one wave per axis (two unrelated axes read as
        // a wobble). How far it goes over is restless noise of several
        // speeds, more while a draught passes; a gutter is the flame blown
        // over, so it leans hard as it dims and stands back up as it climbs;
        // a flare stands it upright.
        let draught = noise(seconds * 0.21, 7).max(0.0);
        // The blow-over follows a gutter, and the standing up a flare, through
        // the last 0.6 s, so the flame bends and does not hop: a gutter's own
        // fall and a flare's rise take a twentieth (the measure's `hop`).
        let (blown, lifted) = (0..12)
            .map(|k| gusts(seconds - k as f32 * 0.05))
            .fold((0.0, 0.0), |(down, up), g| {
                (down + (-g).max(0.0) / 12.0, up + g.max(0.0) / 12.0)
            });
        let toward = std::f32::consts::TAU * 1.5 * noise(seconds * 0.08, 61)
            + 0.6 * octaves(seconds * 0.45, 62);
        let over = (0.06 + 0.08 * octaves(seconds * 0.5, 63) + 0.10 * draught + 0.3 * blown
            - 0.1 * lifted)
            .max(0.0)
            * ease;
        let lean = (over * toward.cos(), over * toward.sin());
        let scale = |v: f32, (low, high): (f32, f32)| {
            let v = (v * ease).clamp(-1.0, 1.0);
            if v < 0.0 {
                1.0 + v * (1.0 - low)
            } else {
                1.0 + v * (high - 1.0)
            }
        };
        Self {
            // The pool's edge follows the flame's body, not its shiver: an
            // edge that trembles reads as noise, not as fire.
            reach: scale(0.85 * body, Self::REACH),
            strength: scale(body + shiver, Self::STRENGTH),
            // A guttering flame goes deep, a flare pale.
            warmth: ((1.3 * body + 0.15 * noise(seconds * 5.0, 14)) * ease).clamp(-1.0, 1.0),
            // The heart goes over with the lean: a tile at the most.
            sway: (lean.0 * 3.0, lean.1 * 3.0),
            lean,
            // Each lobe's size and angle drift, its angle wandering round
            // rather than spinning at a fixed rate: tongues of the flame.
            lobes: [0_u32, 1, 2].map(|k| {
                let size = 0.06 + 0.04 * octaves(seconds * 0.6, 31 + k);
                let angle = std::f32::consts::TAU * noise(seconds * 0.15, 41 + k)
                    + 1.2 * octaves(seconds * 0.8, 51 + k);
                (size * ease * angle.cos(), size * ease * angle.sin())
            }),
            seconds: Some(seconds),
        }
        .clamped()
    }

    /// The light's colour at this warmth: along the line from the palette's
    /// deep end through its resting colour to its pale end.
    pub fn colour(self, palette: &Palette) -> Rgb {
        let (to, by) = if self.warmth < 0.0 {
            (palette.light_deep, -self.warmth)
        } else {
            (palette.light_pale, self.warmth)
        };
        let Rgb(fr, fg, fb) = palette.light;
        let Rgb(tr, tg, tb) = to;
        let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * by).round() as u8;
        Rgb(mix(fr, tr), mix(fg, tg), mix(fb, tb))
    }
}

/// How much of the light is left at `dist_sq` (squared tiles) from a source
/// reaching `reach` tiles: 1 at the source, 0 at the reach, so the pool ends
/// without a step. Drawing only; what is lit is `fov`'s and the radius's.
pub fn fade(dist_sq: f32, reach: f32) -> f32 {
    let reach_sq = reach * reach;
    if reach_sq <= 0.0 {
        return 0.0;
    }
    ((reach_sq - dist_sq) / reach_sq).clamp(0.0, 1.0)
}

/// The strength in basis points of a light of `tint_bp` where `fade` is left:
/// the 1.5th power of the linear falloff, which the look rules (docs/look.md).
pub fn strength_bp(fade: f32, tint_bp: f32) -> u32 {
    (tint_bp * fade.powf(1.5)).clamp(0.0, 10_000.0) as u32
}

/// The light at rest, if any, the player's held light casts on world tile
/// `(x, y)`.
#[cfg(test)]
pub(crate) fn lit_by(state: &GameState) -> impl Fn(i32, i32) -> Option<Lit> + '_ {
    let pool = pool(state, Flicker::REST);
    move |x, y| pool(x, y).map(|(lit, _)| lit)
}

/// The held light's pool: for world tile `(x, y)` the light on it and how
/// much of the falloff is left, for tiles in view within its reach (the
/// radius, scaled by the flicker). Each flame moves its light: distance is
/// measured from its swayed heart, the reach toward each tile is scaled by
/// its lobes, and the strength's swing is weighted by how far out the tile
/// is (`Flicker::swing_at`). Tiles out of view stay unlit, so remembered
/// ground never glows.
fn pool(state: &GameState, flicker: Flicker) -> impl Fn(i32, i32) -> Option<(Lit, f32)> + '_ {
    let colours = crate::phase::palette(state);
    let mut lit: BTreeMap<(i32, i32), Mix> = BTreeMap::new();
    for source in sources(state) {
        let own = if source.steady {
            Flicker::REST
        } else if source.held_by_player {
            flicker
        } else {
            flicker.of(source.seq.0)
        };
        // The player's held flame takes the phase's colour; any other light,
        // and a steady one, shines in its own (a blue flame is blue).
        let tint = if source.held_by_player && !source.steady {
            own.colour(&colours)
        } else {
            source.light.tint
        };
        let reach = source.light.radius as f32 * own.reach;
        let bp = source.light.tint_bp.min(10_000) as f32;
        // Every tile the swayed, lobed pool could touch; each is then
        // measured from the swayed heart against the reach toward it.
        let (sx, sy) = own.sway;
        let span = reach * (1.0 + Flicker::LEAN + Flicker::LOBE) + sx.abs().max(sy.abs()) * 1.5;
        // The player's own light is the player's view; any other is its own
        // view, cut to what the player sees.
        let tiles = if source.held_by_player {
            within(source.at, span, |x, y| {
                state.memory.visible.get(x, y) == Some(&true)
            })
        } else {
            let seen = fov::compute(&state.map, (source.at.x, source.at.y), span.ceil() as i32);
            within(source.at, span, |x, y| {
                seen.get(x, y) == Some(&true) && state.memory.visible.get(x, y) == Some(&true)
            })
        };
        for ((x, y), _) in tiles {
            let (dx, dy) = ((x - source.at.x) as f32 - sx, (y - source.at.y) as f32 - sy);
            let distance_sq = dx * dx + dy * dy;
            let here_reach = reach * own.lobe(dy.atan2(dx));
            if distance_sq > here_reach * here_reach {
                continue;
            }
            let tile = (x, y);
            let left = fade(distance_sq, here_reach);
            let out = distance_sq.sqrt() / here_reach.max(f32::EPSILON);
            let strength = 1.0 + (own.strength - 1.0) * Flicker::swing_at(out);
            let here = Lit {
                tint,
                strength_bp: strength_bp(left, bp * strength),
            };
            lit.entry(tile)
                .and_modify(|mix| mix.add(here, left))
                .or_insert_with(|| Mix::new(here, left));
        }
    }
    move |x, y| lit.get(&(x, y)).map(Mix::lit)
}

/// The lights on one tile, blended: each takes its share of the dark still
/// left, so two never pass full, and the tint is theirs weighted by strength.
/// The falloff left is the most any of them leaves. One light alone is itself.
struct Mix {
    first: Lit,
    dark_bp: u32,
    weight: u32,
    channels: [u32; 3],
    left: f32,
}

impl Mix {
    fn new(lit: Lit, left: f32) -> Mix {
        let mut mix = Mix {
            first: lit,
            dark_bp: 10_000,
            weight: 0,
            channels: [0; 3],
            left,
        };
        mix.add(lit, left);
        mix
    }

    fn add(&mut self, lit: Lit, left: f32) {
        let bp = lit.strength_bp.min(10_000);
        let Rgb(r, g, b) = lit.tint;
        self.dark_bp = self.dark_bp * (10_000 - bp) / 10_000;
        self.weight += bp;
        for (sum, channel) in self.channels.iter_mut().zip([r, g, b]) {
            *sum += u32::from(channel) * bp;
        }
        self.left = self.left.max(left);
    }

    fn lit(&self) -> (Lit, f32) {
        let [r, g, b] = self.channels.map(|sum| {
            sum.checked_div(self.weight)
                .map(|channel| channel.min(255) as u8)
        });
        let tint = match (r, g, b) {
            (Some(r), Some(g), Some(b)) => Rgb(r, g, b),
            _ => self.first.tint,
        };
        let lit = Lit {
            tint,
            strength_bp: 10_000 - self.dark_bp,
        };
        (lit, self.left)
    }
}

/// One thing that shines: where, how, and whether it is the player's own
/// held light (the only one that widens sight and takes the phase's reach).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Source {
    pub light: Light,
    pub at: Position,
    pub seq: SpawnSeq,
    pub held_by_player: bool,
    /// It burns `Steady`: no flicker, no sway, its own colour, no embers.
    pub steady: bool,
}

/// Every light in the world, by `SpawnSeq`: whatever has a `Position` and a
/// `Light` (an item on the floor, a fixture), then the creatures holding one.
/// A light in a pack has no `Position` and shines on nothing; a `Doused`
/// one shines on nothing anywhere.
pub(crate) fn sources(state: &GameState) -> Vec<Source> {
    let mut found: Vec<Source> = state
        .world
        .query::<(&Position, &Light, &SpawnSeq, Option<&crate::entity::Steady>)>()
        .without::<&crate::entity::Doused>()
        .iter()
        .map(|(at, light, seq, steady)| Source {
            light: *light,
            at: *at,
            seq: *seq,
            held_by_player: false,
            steady: steady.is_some(),
        })
        .collect();
    let holders: Vec<(Entity, Position, SpawnSeq)> = state
        .world
        .query::<(Entity, &Position, &Health, &SpawnSeq)>()
        .iter()
        .map(|(who, at, _, seq)| (who, *at, *seq))
        .collect();
    // The phase's LightReach, the one place it is read.
    let farther = crate::phase::rule(state, state.player, |rule| match rule {
        crate::phase::Rule::LightReach(pct) => Some(pct),
        _ => None,
    });
    for (who, at, seq) in holders {
        let Some((mut light, steady)) = fov::held(&state.world, who) else {
            continue;
        };
        let held_by_player = who == state.player;
        if held_by_player {
            light.radius = i32::try_from(crate::phase::grown(i64::from(light.radius), farther))
                .unwrap_or(light.radius);
        }
        found.push(Source {
            light,
            at,
            seq,
            held_by_player,
            steady,
        });
    }
    found.sort_by_key(|source| source.seq.0);
    found
}

/// `Command::Douse` applier: puts out `actor`'s held light, or lights it
/// again (the `Doused` marker on the item). `reject_input` has checked there
/// is one.
pub(crate) fn douse(state: &mut GameState, actor: Entity) {
    let Some(item) = fov::light_item(&state.world, actor) else {
        return;
    };
    let doused = state.world.satisfies::<&crate::entity::Doused>(item);
    if doused {
        state.forget::<crate::entity::Doused>(item);
    } else {
        state.give(item, crate::entity::Doused);
    }
    if actor == state.player {
        let who = crate::grammar::Subject::of(&state.world, actor);
        let what = crate::grammar::Subject::of(&state.world, item);
        let verb = if doused { "light" } else { "douse" };
        state.log.push(who.sentence(verb, what.noun()));
    }
}

/// The tiles `source` reaches at rest and the falloff left on each, blocked by
/// walls. The simulation's answer: no flicker, and not cut to the player's
/// view, so a rule that reads who is lit (docs/plans/fixed-lights.md) can ask
/// it for any source: `fov::update` reads it for the lit set (ADR 0041).
pub(crate) fn lit_tiles(state: &GameState, source: &Source) -> Vec<((i32, i32), f32)> {
    let reach = source.light.radius as f32;
    let seen = fov::compute(&state.map, (source.at.x, source.at.y), source.light.radius);
    within(source.at, reach, |x, y| seen.get(x, y) == Some(&true))
        .into_iter()
        .map(|(tile, distance_sq)| (tile, fade(distance_sq, reach)))
        .collect()
}

/// The tiles within `reach` of `at` that `open` admits, each with its squared
/// distance.
fn within(at: Position, reach: f32, open: impl Fn(i32, i32) -> bool) -> Vec<((i32, i32), f32)> {
    let span = reach.ceil() as i32;
    let mut tiles = Vec::new();
    for y in at.y - span..=at.y + span {
        for x in at.x - span..=at.x + span {
            let (dx, dy) = ((x - at.x) as f32, (y - at.y) as f32);
            let distance_sq = dx * dx + dy * dy;
            if distance_sq <= reach * reach && open(x, y) {
                tiles.push(((x, y), distance_sq));
            }
        }
    }
    tiles
}

/// `colour` under `lit`.
pub fn tint(Rgb(r, g, b): Rgb, lit: Lit) -> Rgb {
    let Rgb(tr, tg, tb) = lit.tint;
    let bp = lit.strength_bp.min(10_000) as i32;
    let mix = |c: u8, t: u8| (c as i32 + (t as i32 - c as i32) * bp / 10_000) as u8;
    Rgb(mix(r, tr), mix(g, tg), mix(b, tb))
}

/// `render_view`'s cells before light, and the light on each, for a
/// frontend that draws light itself, the held light flickering as `flicker`.
///
/// What the light does to the look besides tinting (docs/look.md): a glyph
/// dims toward the pool's rim, to the palette's `dim` of its colour; ground
/// in view and not lit (seen by dark sight alone) is drawn as remembered
/// ground is, its creature and item too; and a chasm is black and glyphless but for the `░` rim of the
/// tiles that border ground, which is all the light catches of it.
///
/// The creatures come apart from the ground (`Layers`) so a frontend can move
/// them over what is under them; `Layers::flat` puts them back.
pub fn render_layers(state: &GameState, width: i32, height: i32, flicker: Flicker) -> Layers {
    let mut cells = render_ground(state, width, height);
    let view = camera(state, width, height);
    let palette = crate::phase::palette(state);
    let pool = pool(state, flicker);
    // A creature stands out of the falloff; ground and rock dim with it.
    let creatures: BTreeSet<(i32, i32)> = state
        .world
        .query::<(&Position, &Health)>()
        .iter()
        .map(|(pos, _)| (pos.x, pos.y))
        .collect();
    let dim = f32::from(u16::try_from(palette.dim).unwrap_or(100)) / 100.0;
    let mut light = Grid::new(view.width, view.height, None);
    for y in 0..view.height {
        for x in 0..view.width {
            let (wx, wy) = view.screen_to_world((x, y));
            let Some(cell) = cells.get_mut(x, y) else {
                continue;
            };
            let stands = creatures.contains(&(wx, wy));
            match pool(wx, wy) {
                Some((lit, fade)) => {
                    if !stands {
                        cell.fg = shade(cell.fg, dim + (1.0 - dim) * fade);
                    }
                    light.set(x, y, Some(lit));
                }
                None if state.memory.visible.get(wx, wy) == Some(&true) => {
                    cell.fg = palette.remember(cell.fg);
                }
                None => {}
            }
        }
    }
    let ground = |x: i32, y: i32| Tile::is_open(state.map.get(x, y));
    for y in 0..view.height {
        for x in 0..view.width {
            let (wx, wy) = view.screen_to_world((x, y));
            if state.map.get(wx, wy) != Some(&Tile::Chasm) {
                continue;
            }
            let visible = state.memory.visible.get(wx, wy) == Some(&true);
            let rim = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                let (nx, ny) = (wx + dx, wy + dy);
                if visible {
                    ground(nx, ny) && pool(nx, ny).is_some()
                } else {
                    ground(nx, ny) && state.memory.seen.get(nx, ny) == Some(&true)
                }
            });
            let Some(cell) = cells.get_mut(x, y) else {
                continue;
            };
            // Only the bare terrain (`surface` leaves its inside blank): a
            // thing hovering over it keeps its glyph.
            if !matches!(cell.glyph, ':' | ' ') {
                continue;
            }
            if rim {
                cell.glyph = '░';
            } else {
                cell.glyph = ' ';
                // A creature over the dark keeps the light it is drawn in.
                if !creatures.contains(&(wx, wy)) {
                    light.set(x, y, None);
                }
            }
            cell.sprite = None;
        }
    }
    // A creature on a tile in view that no light reaches is seen by dark
    // sight: drawn at the remembered dim, in its own colour.
    let mut seen = crate::state::creatures(state, width, height);
    for creature in &mut seen {
        if pool(creature.at.0, creature.at.1).is_none() {
            creature.cell.fg = palette.remember(creature.cell.fg);
        }
    }
    Layers {
        cells,
        light,
        creatures: seen,
        mounted: crate::state::mounted(state, width, height),
        flames: flames(state, &view, flicker.colour(&palette)),
        player: state
            .world
            .get::<&SpawnSeq>(state.player)
            .ok()
            .map(|who| *who),
    }
}

/// What `render_layers` draws, in layers: the ground without creatures, the
/// light on each cell, and the creatures in view.
#[derive(Debug, Clone)]
pub struct Layers {
    pub cells: Grid<Cell>,
    pub light: Grid<Option<Lit>>,
    pub creatures: Vec<Creature>,
    /// The things on a wall in view (a sconce), drawn over their wall, which
    /// `cells` keeps as it is.
    pub mounted: Vec<Mounted>,
    /// Every light source in view, for a frontend that sheds embers from
    /// them; `flat` ignores them.
    pub flames: Vec<Flame>,
    /// The player's `SpawnSeq`: the creature the camera follows, so a
    /// frontend knows which slide moves the view.
    pub player: Option<SpawnSeq>,
}

impl Layers {
    /// The cells with every creature drawn on its tile, and the light: the
    /// picture before anything moves. Where a creature stands only its glyph,
    /// colour and sprite replace the ground's; the ground's background stays.
    /// A wall with a thing on it keeps its glyph in the thing's colour, not
    /// dimmed by the falloff, so one glyph a cell still marks the fixture.
    pub fn flat(self) -> (Grid<Cell>, Grid<Option<Lit>>) {
        let Self {
            mut cells,
            light,
            creatures,
            mounted,
            ..
        } = self;
        for thing in &mounted {
            if let Some(cell) = cells.get_mut(thing.at.0, thing.at.1) {
                cell.fg = thing.fg;
            }
        }
        for creature in &creatures {
            if let Some(cell) = cells.get_mut(creature.screen.0, creature.screen.1) {
                creature.paint(cell);
            }
        }
        (cells, light)
    }
}

/// A light source in view: where it burns and the colour its pool is shaded
/// in. Read-side only; a frontend sheds embers from it (`seq` seeds them).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flame {
    /// The cell of the view it burns in.
    pub at: (i32, i32),
    pub seq: SpawnSeq,
    pub tint: Rgb,
}

/// Every light source whose tile is in view, in `SpawnSeq` order. The
/// player's held light takes the phase's colour (`held_tint`), any other
/// shines in its own.
fn flames(state: &GameState, view: &crate::Camera, held_tint: Rgb) -> Vec<Flame> {
    sources(state)
        .into_iter()
        .filter(|source| {
            !source.steady && state.memory.visible.get(source.at.x, source.at.y) == Some(&true)
        })
        .filter_map(|source| {
            let at = view.world_to_screen((source.at.x, source.at.y));
            ((0..view.width).contains(&at.0) && (0..view.height).contains(&at.1)).then_some(Flame {
                at,
                seq: source.seq,
                tint: if source.held_by_player {
                    held_tint
                } else {
                    source.light.tint
                },
            })
        })
        .collect()
}

/// A thing on a wall in view (a sconce, a mounted torch): the view's cell of
/// its wall and what it draws as. A frontend draws it over the wall's glyph,
/// smaller, in its own colour, not the tile's light (docs/look.md, Rulings).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mounted {
    /// The cell of the view its wall is in.
    pub at: (i32, i32),
    pub glyph: char,
    /// The phase's grade already laid on (`Palette::world`), as the ground's.
    pub fg: Rgb,
    pub sprite: Option<crate::tiles::SpriteId>,
}

/// A creature in view: where it stands, what it draws as, and which it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Creature {
    /// The world tile.
    pub at: (i32, i32),
    /// The cell of the view it stands in.
    pub screen: (i32, i32),
    /// The creature's `SpawnSeq`, so a frontend can follow one across effects.
    pub who: SpawnSeq,
    pub cell: Cell,
    /// Reeling (an active `OffBalance`), not winding up: the telegraph shows
    /// that. A frontend hangs a `!` over it while this holds (ADR 0036).
    pub open: bool,
}

impl Creature {
    /// Draws the creature onto `ground`: glyph, colour and sprite, never the
    /// background, which stays the ground's.
    pub fn paint(&self, ground: &mut Cell) {
        ground.glyph = self.cell.glyph;
        ground.fg = self.cell.fg;
        ground.sprite = self.cell.sprite;
    }
}

/// `colour` with `keep` of it left, the rest black.
fn shade(Rgb(r, g, b): Rgb, keep: f32) -> Rgb {
    let by = |c: u8| (f32::from(c) * keep).round().clamp(0.0, 255.0) as u8;
    Rgb(by(r), by(g), by(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::Light;
    use crate::input::PlayerAction;
    use crate::state::tests::bare_state;
    use crate::testkit::thing;

    /// The player at (1, 1) holding a torch of radius 11, after a turn.
    fn with_torch() -> (GameState, Entity) {
        let mut state = bare_state();
        let player = state.player;
        let torch = thing("torch")
            .item()
            .equipped_on(player, 4)
            .make(&mut state);
        let light = Light {
            radius: 11,
            tint: Rgb(255, 150, 50),
            tint_bp: 2_000,
        };
        state.world.insert_one(torch, light).unwrap();
        crate::time::take_turn(&mut state, PlayerAction::Wait);
        (state, torch)
    }

    fn seen(state: &GameState) -> Vec<(i32, i32)> {
        (0..60)
            .flat_map(|y| (0..60).map(move |x| (x, y)))
            .filter(|&(x, y)| state.memory.visible.get(x, y) == Some(&true))
            .collect()
    }

    #[test]
    fn a_doused_torch_leaves_only_dark_sight_and_lit_again_restores_it() {
        let (mut state, torch) = with_torch();
        let lit = seen(&state);
        crate::time::take_turn(&mut state, PlayerAction::Light);
        assert!(state.world.satisfies::<&crate::entity::Doused>(torch));
        assert_eq!(crate::testkit::last_log(&state), "You douse the torch.");
        assert!(sources(&state).is_empty(), "no light is left");
        let dark = fov::eyes(&state.world, state.player).dark;
        let me = Position { x: 1, y: 1 };
        let doused = seen(&state);
        assert!(!doused.is_empty());
        assert!(
            doused
                .iter()
                .all(|&(x, y)| fov::within(me, Position { x, y }, dark)),
            "only the player's dark sight: {doused:?}"
        );
        assert!(doused.len() < lit.len());

        crate::time::take_turn(&mut state, PlayerAction::Light);
        assert!(!state.world.satisfies::<&crate::entity::Doused>(torch));
        assert_eq!(crate::testkit::last_log(&state), "You light the torch.");
        assert_eq!(seen(&state), lit);
    }

    #[test]
    fn a_doused_torch_still_sees_by_other_lights() {
        let (mut state, _) = with_torch();
        let lamp = thing("lamp").at(6, 1).make(&mut state);
        state
            .world
            .insert_one(
                lamp,
                Light {
                    radius: 2,
                    tint: Rgb(255, 255, 255),
                    tint_bp: 1_000,
                },
            )
            .unwrap();
        crate::time::take_turn(&mut state, PlayerAction::Light);
        let dark = fov::eyes(&state.world, state.player).dark;
        let me = Position { x: 1, y: 1 };
        let lit = lit_by(&state);
        let doused = seen(&state);
        assert!(doused.contains(&(6, 1)), "the lamp's tile is seen");
        assert!(
            doused
                .iter()
                .all(|&(x, y)| { fov::within(me, Position { x, y }, dark) || lit(x, y).is_some() })
        );
    }

    #[test]
    fn dousing_and_lighting_each_cost_one_action() {
        let (mut state, _) = with_torch();
        let player = state.player;
        for _ in 0..2 {
            state.give(player, crate::entity::Energy(0));
            state.run(crate::command::Command::from(crate::verbs::Douse(player)));
            assert_eq!(
                state.world.get::<&crate::entity::Energy>(player).unwrap().0,
                -crate::cost::LIGHT
            );
        }
    }

    #[test]
    fn with_no_light_held_dousing_is_refused_for_free() {
        let mut state = bare_state();
        crate::time::take_turn(&mut state, PlayerAction::Wait);
        let now = state.now;
        crate::time::take_turn(&mut state, PlayerAction::Light);
        assert_eq!(crate::testkit::last_log(&state), "You hold no light.");
        assert_eq!(state.now, now);
    }

    #[test]
    fn a_doused_torch_dropped_lights_nothing() {
        let (mut state, torch) = with_torch();
        crate::time::take_turn(&mut state, PlayerAction::Light);
        let item = crate::view::ItemRef::of(&state.world, torch).unwrap();
        crate::time::take_turn(&mut state, PlayerAction::Unequip(item));
        let item = crate::view::ItemRef::of(&state.world, torch).unwrap();
        crate::time::take_turn(&mut state, PlayerAction::Drop(item));
        assert!(state.world.get::<&Position>(torch).is_ok(), "on the floor");
        assert!(state.world.satisfies::<&crate::entity::Doused>(torch));
        assert!(sources(&state).is_empty());
    }

    #[test]
    fn creatures_come_apart_from_the_ground_and_flat_puts_them_back() {
        let mut state = bare_state();
        crate::time::take_turn(&mut state, PlayerAction::Wait);
        let layers = render_layers(&state, 40, 20, Flicker::REST);
        let player = layers
            .creatures
            .iter()
            .find(|creature| creature.at == (1, 1))
            .expect("the player is in view");
        let who = *state.world.get::<&SpawnSeq>(state.player).unwrap();
        assert_eq!(player.who, who);
        let ground = *layers.cells.get(player.screen.0, player.screen.1).unwrap();
        assert!(
            matches!(ground.glyph, '.' | '·'),
            "the ground beneath, not the creature"
        );
        let (flat, _) = layers.clone().flat();
        let drawn = *flat.get(player.screen.0, player.screen.1).unwrap();
        assert_eq!(drawn.glyph, player.cell.glyph);
        assert_eq!(drawn.bg, ground.bg, "the ground's background stays");
    }

    #[test]
    fn a_held_light_fades_with_distance_and_stops_at_the_view() {
        let mut state = bare_state();
        let player = state.player;
        let torch = thing("torch")
            .item()
            .equipped_on(player, 4)
            .make(&mut state);
        let tint = Rgb(255, 150, 50);
        let light = Light {
            radius: 3,
            tint,
            tint_bp: 1_600,
        };
        state.world.insert_one(torch, light).unwrap();
        crate::time::take_turn(&mut state, PlayerAction::Wait);

        // The player stands at (1, 1); the pool is 3 tiles, nil at its edge.
        let expect = |d: f32| strength_bp(fade(d * d, 3.0), 1_600.0);
        {
            let lit = lit_by(&state);
            let strength = |x, y| lit(x, y).map(|lit| lit.strength_bp);
            assert_eq!(strength(1, 1), Some(1_600));
            assert_eq!(strength(2, 1), Some(expect(1.0)));
            assert_eq!(strength(3, 1), Some(expect(2.0)));
            assert_eq!(strength(4, 1), Some(0), "nil at the edge");
            assert_eq!(strength(5, 1), None, "beyond the radius");
            assert!(strength(2, 1) > strength(3, 1));
        }
        state.memory.visible.set(3, 1, false);
        assert_eq!(lit_by(&state)(3, 1), None, "out of view");

        let (cells, light) = render_layers(&state, 40, 20, Flicker::REST).flat();
        // Light is an overlay: the ground under it keeps the colour it has
        // with no light at all.
        let ground = crate::state::render_ground(&state, 40, 20);
        assert_eq!(
            cells.get(2, 1).unwrap().bg,
            ground.get(2, 1).unwrap().bg,
            "unlit cells"
        );
        assert_eq!(
            *light.get(2, 1).unwrap(),
            Some(Lit {
                tint,
                strength_bp: expect(1.0)
            })
        );
    }

    #[test]
    fn a_flicker_is_the_same_for_the_same_clock_and_stays_in_its_bounds() {
        assert_eq!(
            Flicker::at(0.0),
            Flicker {
                seconds: Some(0.0),
                ..Flicker::REST
            },
            "a stopped clock is at rest"
        );
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for step in 0..60_000 {
            let seconds = step as f32 * 0.01;
            let flicker = Flicker::at(seconds);
            assert_eq!(flicker, Flicker::at(seconds));
            assert_eq!(flicker, flicker.clamped(), "inside the ruled bounds");
            low = low.min(flicker.strength);
            high = high.max(flicker.strength);
        }
        assert!(
            low < 0.65 && high > 1.35,
            "it is seen to flicker: {low} {high}"
        );
    }

    #[test]
    fn a_flicker_is_a_flame_not_a_dimmer() {
        // Ten minutes at 30 frames a second: it burns near rest most of the
        // time, and its gutters come at uneven gaps.
        let frames = 600 * 30;
        let (mut near_rest, mut gutters, mut down) = (0, Vec::new(), false);
        for frame in 0..frames {
            let seconds = frame as f32 / 30.0;
            let strength = Flicker::at(seconds).strength;
            if (strength - 1.0).abs() < 0.1 {
                near_rest += 1;
            }
            if strength < 0.84 && !down {
                gutters.push(seconds);
                down = true;
            } else if strength > 0.92 {
                down = false;
            }
        }
        assert!(near_rest * 10 > frames * 7, "mostly steady: {near_rest}");
        let gaps: Vec<f32> = gutters.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(gaps.len() > 100, "it gutters often enough to be seen");
        let short = gaps.iter().filter(|gap| **gap < 0.5).count();
        let long = gaps.iter().filter(|gap| **gap > 5.0).count();
        assert!(
            short > 10 && long > 10,
            "gutters crowd and then leave it alone: {short} {long}"
        );
    }

    #[test]
    fn a_gutter_falls_faster_than_it_climbs_back() {
        let (mut fall, mut climb) = (0.0_f32, 0.0_f32);
        for frame in 0..600 * 60 {
            let seconds = frame as f32 / 60.0;
            let step = Flicker::at(seconds + 1.0 / 60.0).strength - Flicker::at(seconds).strength;
            fall = fall.min(step);
            climb = climb.max(step);
        }
        assert!(-fall > climb, "{fall} {climb}");
    }

    #[test]
    fn a_flicker_leaves_rest_gently() {
        let first = Flicker::at(1.0 / 60.0);
        assert!((first.strength - 1.0).abs() < 0.02);
        assert_eq!(
            Flicker::at(-1.0),
            Flicker {
                seconds: Some(0.0),
                ..Flicker::REST
            }
        );
    }

    #[test]
    fn warmth_runs_from_the_deep_end_through_rest_to_the_pale_one() {
        let palette = Palette {
            light: Rgb(200, 100, 50),
            light_deep: Rgb(100, 0, 0),
            light_pale: Rgb(250, 200, 150),
            ..Palette::default()
        };
        let at = |warmth| {
            Flicker {
                warmth,
                ..Flicker::REST
            }
            .colour(&palette)
        };
        assert_eq!(at(-1.0), palette.light_deep);
        assert_eq!(at(0.0), palette.light);
        assert_eq!(at(1.0), palette.light_pale);
    }

    #[test]
    fn a_chasm_is_black_but_for_the_rim_where_it_meets_lit_ground() {
        let mut state = bare_state();
        let player = state.player;
        let torch = thing("torch")
            .item()
            .equipped_on(player, 4)
            .make(&mut state);
        let light = Light {
            radius: 5,
            tint: Rgb(255, 150, 50),
            tint_bp: 2_000,
        };
        state.world.insert_one(torch, light).unwrap();
        crate::testkit::see_everything(&mut state);
        for (x, y) in (3..=5).flat_map(|x| (1..=3).map(move |y| (x, y))) {
            state.map.set(x, y, Tile::Chasm);
        }
        let (cells, light) = render_layers(&state, 40, 20, Flicker::REST).flat();
        let at = |x, y| {
            (
                cells.get(x, y).unwrap().glyph,
                light.get(x, y).copied().flatten(),
            )
        };
        assert_eq!(at(3, 2).0, '░', "beside ground: the rim");
        assert!(at(3, 2).1.is_some(), "the light catches it");
        assert_eq!(at(4, 2), (' ', None), "deeper in: black, nothing there");
    }

    fn lamp(radius: i32, tint_bp: u32) -> Light {
        Light {
            radius,
            tint: Rgb(255, 150, 50),
            tint_bp,
        }
    }

    #[test]
    fn a_creature_holding_a_torch_lights_the_ground_round_it() {
        let mut state = bare_state();
        let holder = thing("goblin").health(5).at(5, 1).make(&mut state);
        let torch = thing("torch")
            .item()
            .equipped_on(holder, 4)
            .make(&mut state);
        state.world.insert_one(torch, lamp(3, 1_600)).unwrap();
        crate::testkit::see_everything(&mut state);
        let lit = lit_by(&state);
        assert!(lit(6, 1).is_some(), "beside the creature");
        assert!(lit(15, 10).is_none(), "far from both");
    }

    #[test]
    fn a_light_on_the_floor_lights_round_it() {
        let mut state = bare_state();
        let floor = thing("lamp").item().at(5, 5).make(&mut state);
        state.world.insert_one(floor, lamp(3, 1_600)).unwrap();
        crate::testkit::see_everything(&mut state);
        assert!(lit_by(&state)(6, 5).is_some());
    }

    /// A fixture with a light at `(x, y)`: no `Item`, no `Health`.
    fn sconce(state: &mut GameState, x: i32, y: i32) {
        let fixture = thing("sconce")
            .look('*', Rgb(255, 200, 90))
            .at(x, y)
            .make(state);
        state.world.insert_one(fixture, lamp(3, 1_600)).unwrap();
    }

    fn brightness(Rgb(r, g, b): Rgb) -> u32 {
        u32::from(r) + u32::from(g) + u32::from(b)
    }

    #[test]
    fn a_wall_fixture_keeps_the_wall_glyph() {
        let mut state = bare_state();
        crate::testkit::see_everything(&mut state);
        let before = crate::state::render_view(&state, 40, 20);
        sconce(&mut state, 5, 0);
        let layers = render_layers(&state, 40, 20, Flicker::REST);
        let [mounted] = layers.mounted.as_slice() else {
            panic!("one thing on a wall: {:?}", layers.mounted);
        };
        assert_eq!(mounted.glyph, '*');
        assert!(
            lit_by(&state)(5, 1).is_some(),
            "its light on the floor below it"
        );
        let (x, y) = mounted.at;
        let view = crate::state::render_view(&state, 40, 20);
        let wall = *view.get(x, y).unwrap();
        assert_eq!(
            wall.glyph,
            before.get(x, y).unwrap().glyph,
            "the wall's glyph"
        );
        assert_ne!(wall.glyph, '*');
        let beside = *view.get(x + 1, y).unwrap();
        assert!(
            brightness(wall.fg) > brightness(beside.fg),
            "the sconce's wall {:?} stands out from the wall beside it {:?}",
            wall.fg,
            beside.fg
        );
    }

    #[test]
    fn a_floor_fixture_replaces_the_floor_glyph() {
        let mut state = bare_state();
        crate::testkit::see_everything(&mut state);
        sconce(&mut state, 5, 5);
        let layers = render_layers(&state, 40, 20, Flicker::REST);
        assert!(layers.mounted.is_empty(), "on the floor, not on a wall");
        let camera = crate::camera::camera(&state, 40, 20);
        let (x, y) = camera.world_to_screen((5, 5));
        assert_eq!(
            crate::state::render_view(&state, 40, 20)
                .get(x, y)
                .unwrap()
                .glyph,
            '*'
        );
    }

    #[test]
    fn a_mounted_fixture_out_of_view_is_not_listed() {
        let mut state = bare_state();
        crate::testkit::see_everything(&mut state);
        sconce(&mut state, 5, 0);
        state.memory.visible.set(5, 0, false);
        assert!(
            render_layers(&state, 40, 20, Flicker::REST)
                .mounted
                .is_empty()
        );
    }

    #[test]
    fn a_light_does_not_shine_through_a_wall() {
        let mut state = bare_state();
        let floor = thing("lamp").item().at(5, 5).make(&mut state);
        state.world.insert_one(floor, lamp(5, 1_600)).unwrap();
        state.map.set(7, 5, Tile::Wall);
        crate::testkit::see_everything(&mut state);
        let lit = lit_by(&state);
        assert!(lit(6, 5).is_some(), "before the wall");
        assert!(lit(9, 5).is_none(), "behind it");
    }

    #[test]
    fn overlapping_pools_blend() {
        let strength_at_6_5 = |lamps: &[(i32, u32)]| {
            let mut state = bare_state();
            for &(x, bp) in lamps {
                let floor = thing("lamp").item().at(x, 5).make(&mut state);
                state.world.insert_one(floor, lamp(4, bp)).unwrap();
            }
            crate::testkit::see_everything(&mut state);
            lit_by(&state)(6, 5).map(|lit| lit.strength_bp)
        };
        let strong = strength_at_6_5(&[(5, 1_600)]);
        assert!(strong.is_some());
        let both = strength_at_6_5(&[(5, 1_600), (7, 800)]);
        assert!(both > strong && both <= Some(10_000));
        assert_eq!(strength_at_6_5(&[(7, 800), (5, 1_600)]), both);
    }

    #[test]
    fn lights_do_not_widen_sight() {
        let seen = |with_torch: bool| {
            let mut state = bare_state();
            if with_torch {
                let holder = thing("goblin").health(5).at(35, 10).make(&mut state);
                let torch = thing("torch")
                    .item()
                    .equipped_on(holder, 4)
                    .make(&mut state);
                state.world.insert_one(torch, lamp(6, 1_600)).unwrap();
            }
            crate::time::take_turn(&mut state, PlayerAction::Wait);
            let mut tiles = Vec::new();
            for y in 0..state.memory.visible.height {
                for x in 0..state.memory.visible.width {
                    tiles.push(state.memory.visible.get(x, y).copied());
                }
            }
            tiles
        };
        assert_eq!(seen(true), seen(false));
    }

    #[test]
    fn lit_tiles_ignore_the_players_view() {
        let mut state = bare_state();
        let floor = thing("lamp").item().at(30, 10).make(&mut state);
        state.world.insert_one(floor, lamp(3, 1_600)).unwrap();
        state.memory.visible.set(30, 10, false);
        let all = sources(&state);
        let source = all
            .iter()
            .find(|source| source.at == Position { x: 30, y: 10 })
            .unwrap();
        let tiles = lit_tiles(&state, source);
        assert!(tiles.iter().any(|&(tile, _)| tile == (30, 10)));
        assert!(tiles.iter().any(|&(tile, _)| tile == (31, 10)));
        assert!(
            lit_by(&state)(31, 10).is_none(),
            "the pool shows only in view"
        );
    }

    #[test]
    fn the_first_signs_blue_flame_shines_blue_on_the_ground_round_it() {
        let blueprints = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::tests::bare_state_with(blueprints);
        let flame = state
            .spawn(crate::spawn::Spawn::blueprint("BlueFlame").at(20, 10))
            .unwrap();
        let blue = state.world.get::<&Light>(flame).unwrap().tint;
        crate::testkit::see_everything(&mut state);
        let palette = crate::phase::palette(&state);
        assert_ne!(blue, palette.light, "its own colour, not the phase's");
        let lit = lit_by(&state)(21, 10).expect("the ground beside it is lit");
        assert_eq!(lit.tint, blue);
        let all = sources(&state);
        let source = all
            .iter()
            .find(|source| source.at == Position { x: 20, y: 10 })
            .expect("the flame is a source");
        assert!(
            lit_tiles(&state, source)
                .iter()
                .any(|&(tile, _)| tile == (21, 10))
        );
    }

    #[test]
    fn each_light_flickers_on_its_own() {
        assert_ne!(Flicker::at(1.0).of(1), Flicker::at(1.0).of(2));
        assert_eq!(Flicker::REST.of(5), Flicker::REST);
    }

    /// The strength of a floor lamp's pool at `tiles`, the lamp at (20, 10)
    /// in the hand-built room, everything seen.
    fn lamp_strengths(radius: i32, flicker: Flicker, tiles: &[(i32, i32)]) -> Vec<Option<u32>> {
        let mut state = bare_state();
        let floor = thing("lamp").item().at(20, 10).make(&mut state);
        state.world.insert_one(floor, lamp(radius, 4_000)).unwrap();
        crate::testkit::see_everything(&mut state);
        let lit = pool(&state, flicker);
        tiles
            .iter()
            .map(|&(x, y)| lit(x, y).map(|(lit, _)| lit.strength_bp))
            .collect()
    }

    /// The square of tiles `span` round the lamp, row by row.
    fn round_lamp(span: i32) -> Vec<(i32, i32)> {
        (10 - span..=10 + span)
            .flat_map(|y| (20 - span..=20 + span).map(move |x| (x, y)))
            .collect()
    }

    #[test]
    fn rest_is_still() {
        // At rest the pool is the plain disc it was before the flame moved.
        let tiles = round_lamp(8);
        let expected: Vec<Option<u32>> = tiles
            .iter()
            .map(|&(x, y)| {
                let distance_sq = ((x - 20) * (x - 20) + (y - 10) * (y - 10)) as f32;
                (distance_sq <= 36.0).then(|| strength_bp(fade(distance_sq, 6.0), 4_000.0))
            })
            .collect();
        assert_eq!(lamp_strengths(6, Flicker::REST, &tiles), expected);
        assert_eq!(Flicker::REST.clamped(), Flicker::REST);
    }

    #[test]
    fn the_pool_sways() {
        // The left half's strength less the right half's, over a minute: the
        // pool must lean both ways.
        let tiles = round_lamp(8);
        let lean = |flicker| -> i64 {
            tiles
                .iter()
                .zip(lamp_strengths(6, flicker, &tiles))
                .map(|(&(x, _), bp)| (x - 20).signum() as i64 * -i64::from(bp.unwrap_or(0)))
                .sum()
        };
        let leans: Vec<i64> = (1..60).map(|s| lean(Flicker::at(s as f32))).collect();
        assert!(
            leans.iter().any(|l| *l > 0) && leans.iter().any(|l| *l < 0),
            "{leans:?}"
        );
    }

    #[test]
    fn the_heart_is_steadier_than_the_rim() {
        // A tile beside the lamp and one at three quarters of its reach, over
        // two minutes: each one's swing as a share of its brightest.
        let tiles = [(21, 10), (26, 10)];
        let (mut low, mut high) = ([u32::MAX; 2], [0_u32; 2]);
        for step in 0..480 {
            let flicker = Flicker::at(step as f32 * 0.25);
            for (k, bp) in lamp_strengths(8, flicker, &tiles).into_iter().enumerate() {
                let bp = bp.unwrap_or(0);
                low[k] = low[k].min(bp);
                high[k] = high[k].max(bp);
            }
        }
        let range = |k: usize| (high[k] - low[k]) as f32 / high[k] as f32;
        assert!(range(0) < range(1), "heart {} rim {}", range(0), range(1));
    }

    /// Not a check: how alive a torch's pool is, printed for the owner's
    /// ruling (docs/plans/fixed-lights.md). A torch (reach 11, the
    /// game's own) on the floor of the hand-built room, sixty seconds at ten
    /// frames a second. `shape` counts tiles a frame whose light moves by a
    /// visible step (`VISIBLE` basis points, about five levels of red on dark
    /// ground) once the whole pool's brightening and dimming is taken out:
    /// the pool changing shape, not a dimmer. `hop` is the most the centre
    /// moves in one frame (a hop reads as a kick, not a gust). `lean` is how far the pool's
    /// brightness-weighted centre strays from where it rests, `lopsided` how
    /// much of its light sits to one side.
    #[test]
    #[ignore = "a measure, printed for the owner"]
    fn how_alive() {
        const VISIBLE: f64 = 250.0;
        let mut state = bare_state();
        let floor = thing("lamp").item().at(20, 10).make(&mut state);
        state.world.insert_one(floor, lamp(11, 4_200)).unwrap();
        crate::testkit::see_everything(&mut state);
        let tiles: Vec<(i32, i32)> = (0..20).flat_map(|y| (0..40).map(move |x| (x, y))).collect();
        let shine = |flicker: Flicker| -> Vec<f64> {
            let lit = pool(&state, flicker);
            tiles
                .iter()
                .map(|&(x, y)| lit(x, y).map_or(0.0, |(lit, _)| f64::from(lit.strength_bp)))
                .collect()
        };
        let centre = |f: &[f64]| {
            let total: f64 = f.iter().sum();
            let (mut cx, mut cy) = (0.0, 0.0);
            for (&(x, y), v) in tiles.iter().zip(f) {
                cx += f64::from(x - 20) * v;
                cy += f64::from(y - 10) * v;
            }
            (cx / total, cy / total)
        };
        let lopsided = |f: &[f64]| {
            let (mut vx, mut vy, mut all) = (0.0, 0.0, 0.0);
            for (&(x, y), v) in tiles.iter().zip(f) {
                let (dx, dy) = (f64::from(x - 20), f64::from(y - 10));
                vx += dx * v;
                vy += dy * v;
                all += dx.hypot(dy) * v;
            }
            vx.hypot(vy) / all
        };
        let rest = shine(Flicker::REST);
        let rest_total: f64 = rest.iter().sum();
        let (rx, ry) = centre(&rest);
        let frames: Vec<Vec<f64>> = (0..600)
            .map(|k| shine(Flicker::at(20.0 + k as f32 * 0.1)))
            .collect();
        let even = |f: &[f64]| -> Vec<f64> {
            let total: f64 = f.iter().sum();
            f.iter().map(|v| v * rest_total / total).collect()
        };
        let n = frames.len() as f64;
        let (mut lean_sq, mut lean_max, mut drift, mut shape, mut raw, mut edge) =
            (0.0, 0.0_f64, 0.0, 0.0, 0.0, 0.0);
        let mut sided: Vec<f64> = Vec::new();
        let mut hop = 0.0_f64;
        for (k, f) in frames.iter().enumerate() {
            let (cx, cy) = centre(f);
            let lean = (cx - rx).hypot(cy - ry);
            lean_sq += lean * lean;
            lean_max = lean_max.max(lean);
            sided.push(lopsided(f));
            if k == 0 {
                continue;
            }
            let before = &frames[k - 1];
            let (bx, by) = centre(before);
            drift += (cx - bx).hypot(cy - by);
            hop = hop.max((cx - bx).hypot(cy - by));
            let (now_even, before_even) = (even(f), even(before));
            shape += now_even
                .iter()
                .zip(&before_even)
                .filter(|(a, b)| (*a - *b).abs() >= VISIBLE)
                .count() as f64;
            raw += f
                .iter()
                .zip(before)
                .filter(|(a, b)| (*a - *b).abs() >= VISIBLE)
                .count() as f64;
            edge += f
                .iter()
                .zip(before)
                .filter(|(a, b)| (**a > 0.0) != (**b > 0.0))
                .count() as f64;
        }
        sided.sort_by(f64::total_cmp);
        println!(
            "alive: lean rms {:.2} max {:.2} tiles; drift {:.3} tiles/frame, hop {hop:.2} at most; shape {:.1} tiles/frame; raw {:.1} tiles/frame; edge {:.1} tiles/frame; lopsided rest {:.3} median {:.3} p95 {:.3}",
            (lean_sq / n).sqrt(),
            lean_max,
            drift / (n - 1.0),
            shape / (n - 1.0),
            raw / (n - 1.0),
            edge / (n - 1.0),
            lopsided(&rest),
            sided[sided.len() / 2],
            sided[sided.len() * 95 / 100],
        );
    }

    #[test]
    fn the_flicker_is_a_function_of_time() {
        let tiles = round_lamp(8);
        let at = |seconds| lamp_strengths(6, Flicker::at(seconds), &tiles);
        assert_eq!(at(7.3), at(7.3), "same seconds, same source: same pool");
        assert_ne!(at(7.3), at(19.1), "and it does move");
    }
}
