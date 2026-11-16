//! The living ground: water that swaps its glyph and breathes, grass that
//! leans. Each is a function of the tile and the frame clock, never of
//! `GameState.rngs`, and must stay quiet: nothing here may draw the eye from a
//! creature (motion, "The living ground").

use std::f32::consts::TAU;
use std::time::Duration;

use game::Rgb;

/// How long grass stays leaned after something steps onto it or off it.
pub const LEAN: Duration = Duration::from_millis(300);

/// Water's breath: its colour swings this far below the palette's.
const BREATH: f32 = 0.1;

/// A tile's two numbers from its world position, never its screen position,
/// so a scroll does not make a pool jump: its period in seconds (4 to 7) and
/// its offset in a cycle (0 to 1).
fn pace((x, y): (i32, i32)) -> (f32, f32) {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    let unit = |bits: u32| (bits & 0xFFFF) as f32 / 65536.0;
    (4.0 + 3.0 * unit(h), unit(h >> 16))
}

/// The glyph water wears and the colour of its breath on world tile `at`, at
/// `seconds` on the frame clock. The peak is the palette's own look.
pub fn water(at: (i32, i32), seconds: f32, fg: Rgb) -> (char, Rgb) {
    let (period, offset) = pace(at);
    let wave = (TAU * (seconds / period + offset)).sin();
    let glyph = if wave < 0.0 { '≈' } else { '~' };
    let scale = 1.0 - BREATH * (1.0 - wave) / 2.0;
    let dim = |c: u8| (f32::from(c) * scale).round() as u8;
    (glyph, Rgb(dim(fg.0), dim(fg.1), dim(fg.2)))
}

/// The glyph grass wears `since` the start of a step on or off it: leaned for
/// `LEAN`, then upright.
pub fn grass(since: Duration) -> char {
    if since < LEAN { '\'' } else { '"' }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbouring_water_is_out_of_step() {
        let fg = Rgb(60, 110, 200);
        let looks: Vec<_> = (0..8).map(|x| water((x, 3), 1.7, fg)).collect();
        assert!(looks.iter().any(|look| *look != looks[0]), "{looks:?}");
        let (a, b) = (water((4, 3), 0.0, fg), water((5, 3), 0.0, fg));
        let swept = |at| {
            (0..70)
                .map(|s| water(at, s as f32 / 10.0, fg).0)
                .collect::<Vec<_>>()
        };
        assert_ne!(swept((4, 3)), swept((5, 3)), "{a:?} {b:?}");
    }

    #[test]
    fn water_is_never_brighter_than_the_palette_and_never_much_dimmer() {
        let fg = Rgb(60, 110, 200);
        for s in 0..200 {
            let (_, Rgb(r, g, b)) = water((2, 2), s as f32 / 10.0, fg);
            assert!(r <= fg.0 && g <= fg.1 && b <= fg.2);
            assert!(f32::from(b) >= f32::from(fg.2) * 0.89);
        }
    }

    #[test]
    fn grass_leans_for_a_moment_then_stands() {
        assert_eq!(grass(Duration::ZERO), '\'');
        assert_eq!(grass(LEAN), '"');
    }
}
