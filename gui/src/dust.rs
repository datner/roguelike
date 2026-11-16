//! Dust: motes that hang in the Stillness's held light and nowhere else
//! (motion, "One weather"). Each is a function of its world tile and the frame
//! clock, never of `GameState.rngs`; it must stay faint, between glyphs, and
//! never hide one. `game` only says how many (`game::Weather`).

use std::f32::consts::TAU;

use eframe::egui::{Color32, Painter};
use game::{Cell, Grid, Lit, Rgb, Weather};

use crate::map_view::{Layout, color, strength_at};

/// How bright a mote is where the light is at its strongest.
const FAINT: f32 = 0.8;

/// A mote's radius in points.
const RADIUS: f32 = 1.8;

/// How far a mote wanders from its home in its tile, in tiles.
const ORBIT: f32 = 0.4;

/// How near the visitor a mote is turned aside, in tiles, and how far at most.
const NEAR: f32 = 2.5;
const TURN: f32 = 0.5;

/// The glyphs a mote may hang over: bare ground and the things that are ground.
/// Over anything else (a creature, an item, a wall) it would hide a glyph.
const GROUND: [char; 8] = [' ', '.', '·', ',', '"', '\'', '~', '≈'];

/// A mote to draw: where, in screen tiles (a tile's top-left is whole), and
/// the colour the held light gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mote {
    pub at: (f32, f32),
    pub tint: Rgb,
    pub alpha: f32,
}

/// A tile's numbers from its world position: whether it holds a mote
/// (`0..10_000`), where it hangs (each `0.4..0.6` of the tile) and its place in
/// its orbit (`0..1`).
fn hash((x, y): (i32, i32)) -> (u32, (f32, f32), f32) {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    let unit = |bits: u32| (bits & 0xFF) as f32 / 255.0;
    (
        h % 10_000,
        (0.4 + 0.2 * unit(h >> 8), 0.4 + 0.2 * unit(h >> 16)),
        unit(h >> 24),
    )
}

/// Where in its tile the mote of world tile `at` hangs at `seconds`, in tiles,
/// if it has one: a slow ellipse round its home, a tile's length of path in
/// `drift` seconds. It never leaves its tile, so which tile holds it never
/// changes.
fn mote(at: (i32, i32), seconds: f32, weather: Weather) -> Option<(f32, f32)> {
    let (roll, (hx, hy), phase) = hash(at);
    if roll >= weather.density.saturating_mul(100) {
        return None;
    }
    let period = (TAU * ORBIT * weather.drift.max(1) as f32).max(1.0);
    let angle = TAU * (seconds / period + phase);
    Some((hx + ORBIT * 0.75 * angle.cos(), hy + ORBIT * angle.sin()))
}

/// `at` turned aside by the visitor passing at `visitor`: swirled round it,
/// most where it is nearest, so a mote the visitor walks by curls away.
fn turned(at: (f32, f32), visitor: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (at.0 - visitor.0, at.1 - visitor.1);
    let near = (dx * dx + dy * dy).sqrt();
    if near >= NEAR || near < 0.01 {
        return at;
    }
    let weight = (1.0 - near / NEAR).powi(2) * TURN / near;
    (at.0 - dy * weight, at.1 + dx * weight)
}

/// The motes of a frame, at `seconds` on the motion clock: those of world
/// tiles whose light reaches (`light`) and whose glyph is bare ground (`cells`),
/// each as bright as the light is strong where it hangs. `origin` is the world
/// tile at the screen's top-left; `visitor` is the player's drawn centre in
/// screen tiles. No weather, no motes.
pub fn motes(
    cells: &Grid<Cell>,
    light: &Grid<Option<Lit>>,
    origin: (i32, i32),
    seconds: f32,
    weather: Option<Weather>,
    visitor: Option<(f32, f32)>,
) -> Vec<Mote> {
    let Some(weather) = weather else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for y in 0..light.height {
        for x in 0..light.width {
            if light.get(x, y).copied().flatten().is_none()
                || !cells
                    .get(x, y)
                    .is_some_and(|cell| GROUND.contains(&cell.glyph))
            {
                continue;
            }
            let Some((fx, fy)) = mote((x + origin.0, y + origin.1), seconds, weather) else {
                continue;
            };
            let mut at = (x as f32 + fx, y as f32 + fy);
            if let Some(visitor) = visitor {
                at = turned(at, visitor);
            }
            // Turned aside it may hang over another tile: that one must be
            // lit and bare too, or the mote would show where the light does not.
            let (tx, ty) = (at.0.floor() as i32, at.1.floor() as i32);
            let Some(lit) = light.get(tx, ty).copied().flatten() else {
                continue;
            };
            if !cells
                .get(tx, ty)
                .is_some_and(|cell| GROUND.contains(&cell.glyph))
            {
                continue;
            }
            let strength = (strength_at(light, at.0, at.1) / 10_000.0).clamp(0.0, 1.0);
            if strength > 0.02 {
                out.push(Mote {
                    at,
                    tint: lit.tint,
                    alpha: FAINT * strength,
                });
            }
        }
    }
    out
}

/// Paints `motes` over the ground; creatures are drawn over them.
pub fn draw(painter: &Painter, layout: &Layout, motes: &[Mote]) {
    for mote in motes {
        let at = layout.spot_rect(mote.at).min;
        let c = color(mote.tint);
        let shade =
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (mote.alpha * 255.0) as u8);
        painter.circle_filled(at, RADIUS, shade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::WeatherKind;

    fn weather(density: u32) -> Weather {
        Weather {
            kind: WeatherKind::Dust,
            density,
            drift: 10,
        }
    }

    fn ground(width: i32, height: i32) -> Grid<Cell> {
        Grid::new(
            width,
            height,
            Cell {
                glyph: '.',
                fg: Rgb(90, 90, 90),
                bg: Rgb(0, 0, 0),
                sprite: None,
            },
        )
    }

    /// Light on the tiles `lit` says, at full strength.
    fn lit_where(width: i32, height: i32, lit: impl Fn(i32, i32) -> bool) -> Grid<Option<Lit>> {
        let mut light = Grid::new(width, height, None);
        for y in 0..height {
            for x in 0..width {
                if lit(x, y)
                    && let Some(slot) = light.get_mut(x, y)
                {
                    *slot = Some(Lit {
                        tint: Rgb(255, 190, 120),
                        strength_bp: 10_000,
                    });
                }
            }
        }
        light
    }

    #[test]
    fn no_mote_is_drawn_where_the_light_does_not_reach() {
        let cells = ground(60, 40);
        let light = lit_where(60, 40, |x, y| (x - 30).pow(2) + (y - 20).pow(2) <= 36);
        for s in 0..40 {
            let found = motes(&cells, &light, (5, -3), s as f32, Some(weather(20)), None);
            assert!(!found.is_empty());
            for mote in found {
                let tile = (mote.at.0.floor() as i32, mote.at.1.floor() as i32);
                assert!(
                    light.get(tile.0, tile.1).copied().flatten().is_some(),
                    "{mote:?}"
                );
            }
        }
    }

    #[test]
    fn the_count_follows_the_density() {
        let cells = ground(80, 50);
        let light = lit_where(80, 50, |_, _| true);
        let count =
            |density| motes(&cells, &light, (0, 0), 3.0, Some(weather(density)), None).len() as i32;
        // Edge tiles fade to nothing in the interpolation, so allow for them.
        let sparse = count(5);
        let thick = count(20);
        assert_eq!(count(0), 0);
        // 5 in a hundred of 4000 lit tiles is 200.
        assert!((140..=260).contains(&sparse), "{sparse}");
        assert!(thick > sparse * 2, "{sparse} {thick}");
    }

    #[test]
    fn a_phase_without_weather_draws_none() {
        let cells = ground(20, 20);
        let light = lit_where(20, 20, |_, _| true);
        assert!(motes(&cells, &light, (0, 0), 1.0, None, None).is_empty());
    }

    #[test]
    fn a_mote_never_hangs_over_a_glyph() {
        let mut cells = ground(20, 20);
        for y in 0..20 {
            for x in 0..20 {
                if let Some(cell) = cells.get_mut(x, y) {
                    cell.glyph = 'g';
                }
            }
        }
        let light = lit_where(20, 20, |_, _| true);
        assert!(motes(&cells, &light, (0, 0), 1.0, Some(weather(50)), None).is_empty());
    }

    #[test]
    fn a_mote_stays_in_its_tile_and_drifts_slowly() {
        let w = weather(100);
        let (a, b) = (mote((4, 4), 0.0, w).unwrap(), mote((4, 4), 1.0, w).unwrap());
        for s in 0..300 {
            let (x, y) = mote((4, 4), s as f32 / 3.0, w).unwrap();
            assert!(
                (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y),
                "{x} {y}"
            );
        }
        let moved = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
        assert!(moved < 0.2, "{moved} tiles in a second");
    }

    #[test]
    fn the_visitor_turns_a_near_mote_and_leaves_a_far_one() {
        assert_eq!(turned((10.0, 10.0), (3.0, 3.0)), (10.0, 10.0));
        let near = turned((4.0, 3.0), (3.0, 3.0));
        assert_ne!(near, (4.0, 3.0));
    }
}
