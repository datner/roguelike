//! The ring a blow sends out from a creature with `Ripples` (`Fx::Ripple`, docs/plans/ripple.md), shaped after opencode's `go-upsell-art.ts`: slow and faint, a soft crest and a long tail, coloured flat a terminal cell at a time, pushing the glyphs it crosses. A pure function of the distance and the time since the blow, so several add up. It is no light (the owner's ruling), so it is not shaded by any.

use std::time::Duration;

use eframe::egui::{Color32, Mesh, Painter, Rect, Vec2, vec2};
use game::Weight;

use crate::map_view::{Layout, TILE};

/// Pale and cool: nothing in the Stillness but the held light is warm.
const PALE: (u8, u8, u8) = (190, 205, 235);
/// The art's numbers, its cells read as half tiles: half the crest's width,
/// the tail behind it and how far a ring travels, in tiles.
const CREST: f32 = 1.9;
const TAIL: f32 = 4.75;
const REACH: f32 = 14.0;
const CREST_AMP: f32 = 0.55;
const TAIL_AMP: f32 = 0.16;
/// The ring's life.
const LIFE: Duration = Duration::from_millis(2400);
/// The farthest a solid blow's crest pushes a glyph, in tiles.
const PUSH: f32 = 0.3;
/// How far a point at level 1 goes toward `PALE`: the art's 0.7, shared among
/// its three rings.
const MIX: f32 = 0.7 / 3.0;
/// The most the waves brighten a point, however many cross it.
const CAP: f32 = 0.35;

fn strength(weight: Weight) -> f32 {
    match weight {
        Weight::Light => 0.8,
        Weight::Solid => 1.0,
        Weight::Heavy => 1.35,
    }
}

/// How long a blow's ring takes.
pub fn length() -> Duration {
    LIFE
}

/// The ring `dist` tiles from its centre, `gone` after it left: a cosine crest
/// and a fading tail, swelling and dying over its life.
fn ring(dist: f32, gone: Duration) -> f32 {
    let phase = gone.as_secs_f32() / LIFE.as_secs_f32();
    if phase >= 1.0 {
        return 0.0;
    }
    let delta = dist - phase * (REACH + TAIL);
    let crest = if delta.abs() < CREST {
        0.5 + 0.5 * (delta / CREST * std::f32::consts::PI).cos()
    } else {
        0.0
    };
    let tail = if delta < 0.0 && delta > -TAIL {
        (1.0 + delta / TAIL).powf(2.3)
    } else {
        0.0
    };
    let envelope = (phase * std::f32::consts::PI).sin().max(0.0);
    let ease = envelope * envelope * (3.0 - 2.0 * envelope);
    (crest * CREST_AMP + tail * TAIL_AMP) * ease
}

/// A blow's ring playing: its centre in screen tiles, how long since the
/// blow and its weight.
#[derive(Debug, Clone, Copy)]
pub struct Wave {
    pub centre: Vec2,
    pub gone: Duration,
    pub weight: Weight,
}

impl Wave {
    fn level(&self, dist: f32) -> f32 {
        let far = (1.0 - (dist / ((REACH + TAIL) * 0.85)).powi(2)).max(0.0);
        ring(dist, self.gone) * far * strength(self.weight)
    }
}

/// How far, in points, the waves push what is drawn on `tile` (screen tiles):
/// outward from each centre as its crest passes, never what stands on it.
pub fn push(waves: &[Wave], (x, y): (i32, i32)) -> Vec2 {
    let point = vec2(x as f32 + 0.5, y as f32 + 0.5);
    let mut pushed = Vec2::ZERO;
    for wave in waves {
        let away = point - wave.centre;
        let dist = away.length();
        if dist >= 0.5 {
            pushed += away / dist * (wave.level(dist) / CREST_AMP * PUSH);
        }
    }
    pushed * TILE
}

/// How far toward `PALE` the waves take `point` (screen tiles), up to `CAP`.
fn glow(waves: &[Wave], point: Vec2) -> f32 {
    let level: f32 = waves
        .iter()
        .map(|wave| wave.level((point - wave.centre).length()))
        .sum();
    (level * MIX).min(CAP)
}

/// Colours the ground the waves cross, flat over each half-tile column, the
/// shape of a terminal cell. Drawn over the backgrounds and under the glyphs.
pub fn draw(painter: &Painter, layout: &Layout, waves: &[Wave]) {
    if waves.is_empty() {
        return;
    }
    let mut mesh = Mesh::default();
    let origin = layout.tile_rect((0, 0)).min;
    let (r, g, b) = PALE;
    for y in 0..layout.height {
        for x in 0..layout.width * 2 {
            let alpha = glow(waves, vec2((x as f32 + 0.5) / 2.0, y as f32 + 0.5));
            let alpha = (alpha * 255.0).round() as u8;
            if alpha == 0 {
                continue;
            }
            let at = origin + vec2(x as f32 / 2.0, y as f32) * TILE;
            mesh.add_colored_rect(
                Rect::from_min_size(at, vec2(0.5, 1.0) * TILE),
                Color32::from_rgba_unmultiplied(r, g, b, alpha),
            );
        }
    }
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(weight: Weight, gone: Duration) -> Wave {
        Wave {
            centre: vec2(10.5, 10.5),
            gone,
            weight,
        }
    }

    #[test]
    fn glyphs_are_pushed_away_and_the_struck_stays() {
        let waves = [wave(Weight::Solid, Duration::from_millis(600))];
        assert_eq!(push(&waves, (10, 10)), Vec2::ZERO);
        let east = push(&waves, (15, 10));
        assert!(east.x > 0.0 && east.y == 0.0, "{east:?}");
        assert!(push(&waves, (5, 10)).x < 0.0);
    }

    #[test]
    fn a_ring_travels_out_and_ends() {
        let strongest = |ms| {
            let wave = wave(Weight::Solid, Duration::from_millis(ms));
            (0..200)
                .map(|step| step as f32 * 0.1)
                .max_by(|a, b| wave.level(*a).total_cmp(&wave.level(*b)))
                .unwrap_or_default()
        };
        assert!(strongest(400) < strongest(700));
        assert!(wave(Weight::Heavy, length()).level(7.0) == 0.0);
    }

    #[test]
    fn many_waves_brighten_no_more_than_the_cap() {
        let waves = [wave(Weight::Heavy, Duration::from_millis(1200)); 20];
        assert!(glow(&waves, vec2(18.5, 10.5)) <= CAP);
    }
}
