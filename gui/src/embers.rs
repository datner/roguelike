//! Embers: small warm points that rise from every light and fade. Each is a
//! pure function of its flame's `SpawnSeq` and the motion clock, never of
//! `GameState.rngs` or the wall clock, so a stopped clock stops them and a
//! shot matches its reference. The numbers are draft ones (`fixed-lights`
//! slice 5), tuned by eye later.

use std::f32::consts::TAU;

use eframe::egui::{Color32, Painter};
use game::{Flame, Rgb};

use crate::map_view::{Layout, TILE, color};

/// A new ember is due every `PERIOD` seconds, each lives `LIFE`. Why a slot
/// grid: "alive at `t`" is a lookup over a few `n`, with no stored particles.
const PERIOD: f32 = 0.4;
const LIFE: f32 = 1.6;

/// How late into its period an ember may be born, in seconds.
const JITTER: f32 = 0.2;

/// Most embers alive at once over all flames (ADR 0020's "few dozen").
pub const CAP: usize = 36;

/// An ember to draw: where, in screen tiles (a tile's top-left is whole, so
/// the flame's centre is `+ 0.5`), its radius in tiles, its colour and alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ember {
    pub at: (f32, f32),
    pub radius: f32,
    pub tint: Rgb,
    pub alpha: f32,
}

/// Splitmix64 of the flame, its slot and which number is asked for, mapped to
/// `[0, 1)`.
fn hash(seq: u64, n: i64, k: u64) -> f32 {
    let mut z = seq
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((n as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(k.wrapping_mul(0x94D0_49BB_1331_11EB));
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u32 << 24) as f32
}

/// One ember's shape: sideways and upward from the flame's centre, in tiles,
/// its radius in tiles and its alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shape {
    side: f32,
    rise: f32,
    radius: f32,
    alpha: f32,
}

/// Ember `n` of flame `seq` at motion time `t` seconds, if it is alive.
fn shape(seq: u64, n: i64, t: f32) -> Option<Shape> {
    let born = n as f32 * PERIOD + hash(seq, n, 0) * JITTER;
    let age = t - born;
    if !(0.0..LIFE).contains(&age) {
        return None;
    }
    let u = age / LIFE;
    let start = (hash(seq, n, 1) - 0.5) * 0.4;
    let drift = 0.35 * (TAU * (0.8 * u + hash(seq, n, 2))).sin() * u;
    Some(Shape {
        side: start + drift,
        rise: 1.8 * u * (2.0 - u),
        radius: 0.07 - 0.04 * u,
        alpha: 0.9 * (u / 0.1).min(1.0) * (1.0 - u),
    })
}

/// The slots that may be alive at `t`.
fn slots(t: f32) -> std::ops::RangeInclusive<i64> {
    ((t - LIFE) / PERIOD).floor() as i64..=(t / PERIOD).floor() as i64
}

/// The embers one flame has alive at `t`, at tile `at`.
fn of_flame(flame: &Flame, t: f32) -> Vec<Ember> {
    let Rgb(r, g, b) = flame.tint;
    let up = |c: u8| (f32::from(c) + (255.0 - f32::from(c)) * 0.4).round() as u8;
    slots(t)
        .filter_map(|n| shape(flame.seq.0, n, t))
        .map(|s| Ember {
            at: (
                flame.at.0 as f32 + 0.5 + s.side,
                flame.at.1 as f32 + 0.5 - 0.1 - s.rise,
            ),
            radius: s.radius,
            tint: Rgb(up(r), up(g), up(b)),
            alpha: s.alpha,
        })
        .collect()
}

/// Every ember alive at `t` for the flames inside a `width` × `height` view:
/// nearest the `near` tile first (then by `seq`), up to `CAP`; a far flame's
/// rest is dropped, not thinned.
pub fn emit(flames: &[Flame], (width, height): (i32, i32), near: (f32, f32), t: f32) -> Vec<Ember> {
    let mut seen: Vec<&Flame> = flames
        .iter()
        .filter(|f| (0..width).contains(&f.at.0) && (0..height).contains(&f.at.1))
        .collect();
    let distance = |f: &Flame| {
        let (dx, dy) = (f.at.0 as f32 + 0.5 - near.0, f.at.1 as f32 + 0.5 - near.1);
        dx * dx + dy * dy
    };
    seen.sort_by(|a, b| {
        distance(a)
            .total_cmp(&distance(b))
            .then(a.seq.0.cmp(&b.seq.0))
    });
    let mut out = Vec::new();
    for flame in seen {
        if out.len() >= CAP {
            break;
        }
        let room = CAP - out.len();
        out.extend(of_flame(flame, t).into_iter().take(room));
    }
    out
}

/// Paints `embers` over the map; creatures are drawn over them.
pub fn draw(painter: &Painter, layout: &Layout, embers: &[Ember]) {
    for ember in embers {
        let at = layout.spot_rect(ember.at).min;
        let c = color(ember.tint);
        let shade =
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (ember.alpha * 255.0) as u8);
        painter.circle_filled(at, (ember.radius * TILE.x).max(1.0), shade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::Effects;
    use std::time::Instant;

    fn flame(seq: u64, at: (i32, i32)) -> Flame {
        Flame {
            at,
            seq: game::SpawnSeq(seq),
            tint: Rgb(200, 120, 60),
        }
    }

    #[test]
    fn an_ember_is_a_function_of_seed_and_time() {
        assert_eq!(shape(7, 3, 1.9), shape(7, 3, 1.9));
        assert!(
            (0..8).any(|n| hash(7, n, 1) != hash(8, n, 1)),
            "another flame starts elsewhere"
        );
    }

    #[test]
    fn an_ember_stays_in_bounds() {
        for seq in 0..50 {
            for step in 0..=400 {
                let t = step as f32 * 0.05;
                for n in slots(t) {
                    let born = n as f32 * PERIOD + hash(seq, n, 0) * JITTER;
                    let Some(s) = shape(seq, n, t) else {
                        continue;
                    };
                    assert!(t >= born && t - born < LIFE, "alive only in its life");
                    // A hair of float slack at the ends of the ranges.
                    assert!((0.0..=1.8001).contains(&s.rise), "{s:?}");
                    assert!((-0.55..=0.55).contains(&s.side), "{s:?}");
                    assert!((0.0..=0.9).contains(&s.alpha), "{s:?}");
                    assert!((0.0299..=0.0701).contains(&s.radius), "{s:?}");
                }
            }
        }
    }

    #[test]
    fn a_flame_has_a_few_alive() {
        // The jitter lets a fifth overlap the four a period grid would give.
        for seq in 0..50 {
            for step in 0..=400 {
                let t = step as f32 * 0.05;
                let alive = of_flame(&flame(seq, (0, 0)), t).len();
                assert!(alive <= 5, "seq {seq} at {t}: {alive}");
            }
        }
    }

    #[test]
    fn embers_are_capped() {
        let flames: Vec<Flame> = (0..60).map(|i| flame(i, (i as i32 % 20, 0))).collect();
        let near = (0.5, 0.5);
        let out = emit(&flames, (20, 4), near, 10.0);
        assert!(out.len() <= CAP);
        let nearest = of_flame(&flames[0], 10.0);
        assert!(nearest.len() >= 3);
        for ember in &nearest {
            assert!(
                out.contains(ember),
                "the nearest flame's embers are all there"
            );
        }
    }

    #[test]
    fn no_embers_with_motion_off() {
        let mut effects = Effects::default();
        effects.still = true;
        let layout = Layout::new(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(400.0, 400.0),
        ));
        let now = Instant::now();
        let out = effects.embers(&[flame(1, (2, 2))], &layout, (2.5, 2.5), now, now);
        assert!(out.is_empty());
    }

    #[test]
    fn a_flame_out_of_view_has_none() {
        let out = emit(
            &[flame(1, (30, 2)), flame(2, (-1, 0))],
            (10, 10),
            (0.0, 0.0),
            10.0,
        );
        assert!(out.is_empty());
    }
}
