//! Light as data: every source's reach on each tile in view, blocked by walls, and the line and lit sets sight reads (ADR 0041). `render_view` bakes it into cell colours, as a terminal needs; a frontend that can blend draws it from `render_layers` instead. The drawing half stays in `game` (docs/plans/base-lift.md).

use crate::base::resolve::{Mutate, Resolve};
use crate::cell::Rgb;
use crate::entity::{Health, Light, Position, SpawnSeq};
use crate::fov;
use crate::phase::Palette;
use crate::state::GameState;
use hecs::Entity;
use std::collections::BTreeMap;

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

/// The held light's pool: for world tile `(x, y)` the light on it and how
/// much of the falloff is left, for tiles in view within its reach (the
/// radius, scaled by the flicker). Each flame moves its light: distance is
/// measured from its swayed heart, the reach toward each tile is scaled by
/// its lobes, and the strength's swing is weighted by how far out the tile
/// is (`Flicker::swing_at`). Tiles out of view stay unlit, so remembered
/// ground never glows.
pub fn pool(state: &GameState, flicker: Flicker) -> impl Fn(i32, i32) -> Option<(Lit, f32)> + '_ {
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
                state.ground.memory.visible.get(x, y) == Some(&true)
            })
        } else {
            let seen = fov::compute(
                &state.ground.map,
                (source.at.x, source.at.y),
                span.ceil() as i32,
            );
            within(source.at, span, |x, y| {
                seen.get(x, y) == Some(&true)
                    && state.ground.memory.visible.get(x, y) == Some(&true)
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
pub struct Source {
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
pub fn sources(state: &GameState) -> Vec<Source> {
    let mut found: Vec<Source> = state
        .select::<(&Position, &Light, &SpawnSeq, Option<&crate::entity::Steady>)>()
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
        .select::<(Entity, &Position, &Health, &SpawnSeq)>()
        .iter()
        .map(|(who, at, _, seq)| (who, *at, *seq))
        .collect();
    // The phase's LightReach, the one place it is read.
    let farther = crate::phase::rule(state, state.player(), |rule| match rule {
        crate::phase::Rule::LightReach(pct) => Some(pct),
        _ => None,
    });
    for (who, at, seq) in holders {
        let Some((mut light, steady)) = fov::held(state.reads(), who) else {
            continue;
        };
        let held_by_player = who == state.player();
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

// `Douse`'s rules: a turn each, the cost the verb's own.
game_core::rules_with_act!(DouseRules for crate::verbs::Douse, |verb, r, _action| {
    douse(r, verb.0);
});

/// `Command::Douse` applier: puts out `actor`'s held light, or lights it
/// again (the `Doused` marker on the item). `reject_input` has checked there
/// is one.
pub fn douse(r: &mut Resolve<'_>, actor: Entity) {
    let Some(item) = fov::light_item(r.reads(), actor) else {
        return;
    };
    let doused = r
        .reads()
        .entity(item)
        .is_some_and(|view| view.has::<crate::entity::Doused>());
    if doused {
        r.forget::<crate::entity::Doused>(item);
    } else {
        r.give(item, crate::entity::Doused);
    }
    if actor == r.state().player() {
        let who = crate::grammar::Subject::of(r.reads(), actor);
        let what = crate::grammar::Subject::of(r.reads(), item);
        let verb = if doused { "light" } else { "douse" };
        let line = who.sentence(verb, what.noun());
        r.beside().log.push(line);
    }
}

/// The tiles `source` reaches at rest and the falloff left on each, blocked by
/// walls. The simulation's answer: no flicker, and not cut to the player's
/// view, so a rule that reads who is lit (docs/plans/fixed-lights.md) can ask
/// it for any source: `fov::update` reads it for the lit set (ADR 0041).
pub fn lit_tiles(state: &GameState, source: &Source) -> Vec<((i32, i32), f32)> {
    let reach = source.light.radius as f32;
    let seen = fov::compute(
        &state.ground.map,
        (source.at.x, source.at.y),
        source.light.radius,
    );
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
