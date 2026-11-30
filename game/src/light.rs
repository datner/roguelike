//! Light as data: how strongly the player's held light reaches each tile in view, fading with distance. `render_view` bakes it into cell colours, as a terminal needs; a frontend that can blend draws it from `render_layers` instead.

use crate::camera::camera;
use crate::cell::{Cell, Rgb};
use crate::entity::{Health, Position, SpawnSeq};
use crate::fov;
use crate::map::Grid;
use crate::map::Tile;
use crate::phase::Palette;
use crate::state::{GameState, render_ground};
use std::collections::BTreeSet;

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
}

impl Flicker {
    /// The ruled bounds (docs/look.md, The flicker strip), each a scale on the
    /// lit values. The mock shots read these too, so they cannot drift.
    pub const REACH: (f32, f32) = (0.86, 1.12);
    pub const STRENGTH: (f32, f32) = (0.60, 1.40);

    /// The light at rest: the stopped clock, a terminal, a test.
    pub const REST: Flicker = Flicker {
        reach: 1.0,
        strength: 1.0,
        warmth: 0.0,
    };

    /// `self` held inside the bounds.
    pub fn clamped(self) -> Self {
        Self {
            reach: self.reach.clamp(Self::REACH.0, Self::REACH.1),
            strength: self.strength.clamp(Self::STRENGTH.0, Self::STRENGTH.1),
            warmth: self.warmth.clamp(-1.0, 1.0),
        }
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
        let body = wander + gusts(seconds);
        // The first moments ease out of rest, so the stopped clock's frame
        // and the running one's first frames meet.
        let ease = smooth((seconds / 0.3).min(1.0));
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
        }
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
/// radius, scaled by the flicker). Tiles out of view stay unlit, so
/// remembered ground never glows.
fn pool(state: &GameState, flicker: Flicker) -> impl Fn(i32, i32) -> Option<(Lit, f32)> + '_ {
    let tint = flicker.colour(&crate::phase::palette(state));
    let source = fov::held_light(&state.world, state.player).zip(
        state
            .world
            .get::<&Position>(state.player)
            .ok()
            .map(|pos| *pos),
    );
    // The phase's LightReach, the one place it is read.
    let farther = crate::phase::rule(state, state.player, |rule| match rule {
        crate::phase::Rule::LightReach(pct) => Some(pct),
        _ => None,
    });
    let source = source.map(|(mut light, at)| {
        light.radius = i32::try_from(crate::phase::grown(i64::from(light.radius), farther))
            .unwrap_or(light.radius);
        (light, at)
    });
    move |x, y| {
        let (light, at) = source?;
        let (dx, dy) = ((x - at.x) as f32, (y - at.y) as f32);
        let distance_sq = dx * dx + dy * dy;
        let reach = light.radius as f32 * flicker.reach;
        if state.visible.get(x, y) != Some(&true) || distance_sq > reach * reach {
            return None;
        }
        let left = fade(distance_sq, reach);
        let bp = light.tint_bp.min(10_000) as f32 * flicker.strength;
        let lit = Lit {
            tint,
            strength_bp: strength_bp(left, bp),
        };
        Some((lit, left))
    }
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
/// in view beyond the pool (the flicker drew it in) is shown as remembered
/// ground is; and a chasm is black and glyphless but for the `░` rim of the
/// tiles that border ground, which is all the light catches of it.
///
/// The creatures come apart from the ground (`Layers`) so a frontend can move
/// them over what is under them; `Layers::flat` puts them back.
pub fn render_layers(state: &GameState, width: i32, height: i32, flicker: Flicker) -> Layers {
    let mut cells = render_ground(state, width, height);
    let view = camera(state, width, height);
    let palette = crate::phase::palette(state);
    let pool = pool(state, flicker);
    let held = fov::held_light(&state.world, state.player).is_some();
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
                None if held && !stands && state.visible.get(wx, wy) == Some(&true) => {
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
            let visible = state.visible.get(wx, wy) == Some(&true);
            let rim = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                let (nx, ny) = (wx + dx, wy + dy);
                if visible {
                    ground(nx, ny) && pool(nx, ny).is_some()
                } else {
                    ground(nx, ny) && state.seen.get(nx, ny) == Some(&true)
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
    Layers {
        cells,
        light,
        creatures: crate::state::creatures(state, width, height),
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
    /// The player's `SpawnSeq`: the creature the camera follows, so a
    /// frontend knows which slide moves the view.
    pub player: Option<SpawnSeq>,
}

impl Layers {
    /// The cells with every creature drawn on its tile, and the light: the
    /// picture before anything moves. Where a creature stands only its glyph,
    /// colour and sprite replace the ground's; the ground's background stays.
    pub fn flat(self) -> (Grid<Cell>, Grid<Option<Lit>>) {
        let Self {
            mut cells,
            light,
            creatures,
            ..
        } = self;
        for creature in &creatures {
            if let Some(cell) = cells.get_mut(creature.screen.0, creature.screen.1) {
                creature.paint(cell);
            }
        }
        (cells, light)
    }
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
        state.visible.set(3, 1, false);
        assert_eq!(lit_by(&state)(3, 1), None, "out of view");

        let (cells, light) = render_layers(&state, 40, 20, Flicker::REST).flat();
        assert_eq!(cells.get(2, 1).unwrap().bg, Rgb(0, 0, 0), "unlit cells");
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
            Flicker::REST,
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
        assert_eq!(Flicker::at(-1.0), Flicker::REST);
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
}
