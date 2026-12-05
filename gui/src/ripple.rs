//! The ring a blow sends out from a creature with `Ripples` (`Fx::Ripple`, docs/plans/ripple.md): a pale crest and its tail brighten the ground they cross and push its glyphs outward. A pure function of the distance and the time since the blow, so several add up. It is no light (the owner's ruling), so it is not shaded by any.

use std::time::Duration;

use eframe::egui::{Color32, Mesh, Painter, Pos2, Vec2, vec2};
use game::Weight;

use crate::map_view::{Layout, TILE};

/// Pale and cool: nothing in the Stillness but the held light is warm.
const PALE: (u8, u8, u8) = (190, 205, 235);
/// Half the crest's width, and the tail behind it, in tiles.
const CREST: f32 = 1.1;
const TAIL: f32 = 2.6;
const CREST_AMP: f32 = 0.85;
const TAIL_AMP: f32 = 0.3;
/// The most the waves brighten a point, however many cross it.
const CAP: f32 = 0.6;
/// The second ring of a heavy blow: how long after the first, and how strong.
const ECHO: Duration = Duration::from_millis(160);
const ECHO_AMP: f32 = 0.6;

/// How far a ring reaches in tiles, how long it takes, and the farthest it
/// pushes a glyph, in tiles.
fn shape(weight: Weight) -> (f32, Duration, f32) {
    match weight {
        Weight::Light => (5.0, Duration::from_millis(500), 1.0 / 6.0),
        Weight::Solid => (6.0, Duration::from_millis(600), 1.0 / 4.0),
        Weight::Heavy => (6.5, Duration::from_millis(600), 1.0 / 3.0),
    }
}

/// How long all of a blow's rings take.
pub fn length(weight: Weight) -> Duration {
    let (_, ring, _) = shape(weight);
    match weight {
        Weight::Heavy => ring + ECHO,
        Weight::Light | Weight::Solid => ring,
    }
}

/// One ring `dist` tiles from its centre, `gone` after it left, from 0 to 1:
/// a cosine crest and a fading tail, swelling and dying over its life and
/// weaker the farther it is.
fn ring(weight: Weight, dist: f32, gone: Duration) -> f32 {
    let (reach, life, _) = shape(weight);
    let phase = gone.as_secs_f32() / life.as_secs_f32();
    if phase >= 1.0 {
        return 0.0;
    }
    // The crest starts on the creature and ends past the reach.
    let delta = dist - phase * (reach + CREST);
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
    let swell = (phase * std::f32::consts::PI).sin();
    // Not squared twice as in the art it is from: a blow's ring has to be
    // seen as it leaves.
    let swell = swell.max(0.0).sqrt();
    let far = (1.0 - (dist / (reach + CREST)).powi(2)).max(0.0);
    (crest * CREST_AMP + tail * TAIL_AMP) * swell * far
}

/// A ring playing: its centre in screen tiles, how long since its blow and
/// the blow's weight.
#[derive(Debug, Clone, Copy)]
pub struct Wave {
    pub centre: Vec2,
    pub gone: Duration,
    pub weight: Weight,
}

impl Wave {
    fn level(&self, dist: f32) -> f32 {
        let first = ring(self.weight, dist, self.gone);
        let echo = (self.weight == Weight::Heavy)
            .then(|| self.gone.checked_sub(ECHO))
            .flatten()
            .map_or(0.0, |gone| ring(self.weight, dist, gone) * ECHO_AMP);
        first + echo
    }
}

/// How bright the waves make `point` (screen tiles), from 0 to `CAP`.
fn glow(waves: &[Wave], point: Vec2) -> f32 {
    waves
        .iter()
        .map(|wave| wave.level((point - wave.centre).length()))
        .sum::<f32>()
        .min(CAP)
}

/// How far, in points, the waves push what is drawn on `tile` (screen tiles):
/// outward from each centre, never what stands on it.
pub fn push(waves: &[Wave], (x, y): (i32, i32)) -> Vec2 {
    let point = vec2(x as f32 + 0.5, y as f32 + 0.5);
    let mut pushed = Vec2::ZERO;
    for wave in waves {
        let away = point - wave.centre;
        let dist = away.length();
        if dist < 0.5 {
            continue;
        }
        let (.., most) = shape(wave.weight);
        pushed += away / dist * (wave.level(dist).min(1.0) * most);
    }
    pushed * TILE
}

/// Brightens the ground the waves cross, shaded smoothly between the corners
/// of half tiles. Drawn over the backgrounds and under the glyphs.
pub fn draw(painter: &Painter, layout: &Layout, waves: &[Wave]) {
    if waves.is_empty() {
        return;
    }
    let mut mesh = Mesh::default();
    let origin = layout.tile_rect((0, 0)).min;
    let corner = |x: i32, y: i32| -> (Pos2, Color32) {
        let point = vec2(x as f32, y as f32) / 2.0;
        let alpha = (glow(waves, point) * 255.0).round() as u8;
        let (r, g, b) = PALE;
        (
            origin + point * TILE,
            Color32::from_rgba_unmultiplied(r, g, b, alpha),
        )
    };
    for y in 0..layout.height * 2 {
        for x in 0..layout.width * 2 {
            let corners =
                [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)].map(|(x, y)| corner(x, y));
            if corners.iter().all(|(_, colour)| colour.a() == 0) {
                continue;
            }
            let first = mesh.vertices.len() as u32;
            for (at, colour) in corners {
                mesh.colored_vertex(at, colour);
            }
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first, first + 2, first + 3);
        }
    }
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(weight: Weight, ms: u64) -> Wave {
        Wave {
            centre: vec2(10.5, 10.5),
            gone: Duration::from_millis(ms),
            weight,
        }
    }

    #[test]
    fn a_ring_travels_out_and_ends() {
        let strongest = |ms| {
            (0..80)
                .map(|step| step as f32 * 0.1)
                .max_by(|a, b| {
                    let at = |d| wave(Weight::Solid, ms).level(d);
                    at(*a).total_cmp(&at(*b))
                })
                .unwrap_or_default()
        };
        assert!(strongest(100) < strongest(300));
        let over = u64::try_from(length(Weight::Heavy).as_millis()).unwrap_or_default();
        assert!(wave(Weight::Heavy, over).level(3.0) == 0.0);
    }

    #[test]
    fn glyphs_are_pushed_away_and_the_struck_stays() {
        let waves = [wave(Weight::Solid, 200)];
        assert_eq!(push(&waves, (10, 10)), Vec2::ZERO);
        let east = push(&waves, (12, 10));
        assert!(east.x > 0.0 && east.y == 0.0, "{east:?}");
        assert!(push(&waves, (8, 10)).x < 0.0);
    }

    #[test]
    fn many_waves_brighten_no_more_than_the_cap() {
        let waves = [wave(Weight::Heavy, 200); 5];
        assert!(glow(&waves, vec2(12.5, 10.5)) <= CAP);
    }
}
