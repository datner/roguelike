//! Effects on the map (ADR 0022), on the frame clock: a creature slides from tile to tile and the view eases after the player (docs/plans/motion.md), a missile glides from tile to tile, damage and what a blow did rise from the struck tile, a struck tile flashes in reverse video and a dying one red, and the map shakes when the player is hurt. Glyphs and text on the cell grid, so they keep the terminal look. Any input finishes them all.

use std::time::{Duration, Instant};

use eframe::egui::{Align2, Color32, FontId, Painter, Rect, Vec2, vec2};
use game::{Camera, Cell, Fx, GameState, Grid, Layers, Lit, Moved, Outcome, Rgb, SpawnSeq, tint};

use crate::map_view::{Layout, TILE, atlas_cell, color, fit, glyph, map_font, screen_tile};
use crate::sprites::Atlas;
use crate::theme::{BG, FG, TEXT};

/// How long the motions last (docs/plans/motion.md, Lengths), tuned by the
/// owner's play, not by the bench. A step: the glyph eases from tile to tile.
pub const SLIDE: Duration = Duration::from_millis(90);
/// A shove or a leap: the same, faster in and slow to stop.
pub const THROWN: Duration = Duration::from_millis(140);

/// Time a missile spends on each tile it crosses.
pub const STEP: Duration = Duration::from_millis(40);
/// How long damage and outcome words take to rise and fade.
pub const RISE: Duration = Duration::from_millis(800);
/// The start of a hit's rise during which the tile flashes.
const FLASH: f32 = 0.2;
pub const DEATH: Duration = Duration::from_millis(400);
/// The start of the player's damage during which the map shakes.
const SHAKE: f32 = 0.3;

/// A world tile.
type Tile = (i32, i32);

const HURT: Rgb = Rgb(230, 70, 70);
const DAMAGE: Rgb = Rgb(240, 200, 90);
const DYING: Rgb = Rgb(150, 20, 20);

struct Playing {
    fx: Fx,
    start: Instant,
    /// `duration(fx)`, or shorter: an auto run's step lasts its delay.
    length: Duration,
}

/// The effects playing, each from when it starts.
#[derive(Default)]
pub struct Effects {
    playing: Vec<Playing>,
    /// Motion off: moves are not played and every glyph stands on its tile.
    /// The key (F3) and `--still` that set it are the `motion` plan's slice 7.
    pub still: bool,
}

/// A frame's map: cells with the creatures at rest, the light, and the
/// creatures sliding (`Effects::place`).
pub type Placed = (Grid<Cell>, Grid<Option<Lit>>, Vec<Sliding>);

/// A creature drawn between tiles this frame: where, in screen tiles from the
/// view's corner, what it draws as, and the light where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Sliding {
    pub at: (f32, f32),
    pub cell: Cell,
    pub lit: Option<Lit>,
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
        // Not drawn yet (the `motion` plan's slice 3): `add` never queues it.
        Fx::Strike { .. } => Duration::ZERO,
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

impl Effects {
    /// Queues new effects. Flights play one after another, as they flew;
    /// what came after a flight (its hit) starts when it lands. A creature's
    /// moves play one after another too, from `now`; `pace` (an auto run's
    /// step delay) shortens each to fit between the run's steps.
    pub fn add(&mut self, fx: Vec<Fx>, now: Instant, pace: Option<Duration>) {
        let mut start = self
            .playing
            .iter()
            .filter(|playing| matches!(playing.fx, Fx::Flight(_)))
            .map(|playing| playing.start + duration(&playing.fx))
            .max()
            .map_or(now, |end| end.max(now));
        for fx in fx {
            if let Fx::Move { who, .. } = fx {
                let length = pace.map_or(duration(&fx), |pace| pace.min(duration(&fx)));
                if self.still || length.is_zero() {
                    continue;
                }
                let begins = self
                    .moves(who)
                    .map(|(playing, ..)| playing.start + playing.length)
                    .max()
                    .map_or(now, |end| end.max(now));
                self.playing.push(Playing {
                    fx,
                    start: begins,
                    length,
                });
                continue;
            }
            if let Fx::Strike { .. } = fx {
                continue;
            }
            let begins = start;
            if let Fx::Flight(_) = fx {
                start += duration(&fx);
            }
            let length = duration(&fx);
            self.playing.push(Playing {
                fx,
                start: begins,
                length,
            });
        }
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

    /// Where `who`, standing on `at`, is in its slide at `now`: the tiles it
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

    /// The frame's cells and light with each creature at rest painted on its
    /// tile, and the creatures sliding, to draw over the ground beneath.
    pub fn place(&self, layers: Layers, now: Instant) -> Placed {
        let Layers {
            mut cells,
            light,
            creatures,
            ..
        } = layers;
        let mut sliding = Vec::new();
        for creature in &creatures {
            let Some((from, to, along)) = self.slide(creature.who, creature.at, now) else {
                if let Some(cell) = cells.get_mut(creature.screen.0, creature.screen.1) {
                    creature.paint(cell);
                }
                continue;
            };
            let off = |from: i32, to: i32, at: i32| (from - at) as f32 + (to - from) as f32 * along;
            let at = (
                creature.screen.0 as f32 + off(from.0, to.0, creature.at.0),
                creature.screen.1 as f32 + off(from.1, to.1, creature.at.1),
            );
            let lit = light
                .get(at.0.round() as i32, at.1.round() as i32)
                .copied()
                .flatten();
            sliding.push(Sliding {
                at,
                cell: creature.cell,
                lit,
            });
        }
        (cells, light, sliding)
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
            me.and_then(|me| Some((me, self.slide(me.who, me.at, now)?)))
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
    }

    /// Drops what has ended; whether anything is left to play.
    pub fn update(&mut self, now: Instant) -> bool {
        self.playing
            .retain(|playing| now < playing.start + playing.length);
        !self.playing.is_empty()
    }

    /// What is showing at `now`, and how far along.
    fn showing(&self, now: Instant) -> impl Iterator<Item = (&Fx, f32)> {
        self.playing.iter().filter_map(move |playing| {
            progress(playing.start, playing.length, now).map(|t| (&playing.fx, t))
        })
    }

    /// How far the map is pushed this frame: a short, fading jolt while the
    /// player is hurt.
    pub fn shake(&self, now: Instant) -> Vec2 {
        self.showing(now)
            .filter_map(|(fx, t)| match fx {
                Fx::Damage {
                    to_player: true, ..
                } if t < SHAKE => Some(t / SHAKE),
                _ => None,
            })
            .map(|q| {
                let fade = 1.0 - q;
                vec2(3.0 * fade * (q * 40.0).sin(), 2.0 * fade * (q * 53.0).cos())
            })
            .next()
            .unwrap_or(Vec2::ZERO)
    }

    /// Flashes on the map's cells, before they are drawn: a struck tile in
    /// reverse video, a dying one red.
    pub fn mark(&self, grid: &mut Grid<Cell>, state: &GameState, layout: &Layout, now: Instant) {
        for (fx, t) in self.showing(now) {
            let (at, flash) = match *fx {
                Fx::Damage { at, .. } if t < FLASH => (at, None),
                Fx::Death { at, .. } => (at, Some(DYING)),
                _ => continue,
            };
            let Some((x, y)) = screen_tile(state, layout, at) else {
                continue;
            };
            let Some(cell) = grid.get_mut(x, y) else {
                continue;
            };
            match flash {
                Some(bg) => cell.bg = bg,
                None => {
                    cell.bg = cell.fg;
                    cell.fg = Rgb(0, 0, 0);
                }
            }
        }
    }

    /// Missiles and rising words, over the drawn map.
    pub fn draw(&self, painter: &Painter, state: &GameState, layout: &Layout, now: Instant) {
        let rect_of = |at| screen_tile(state, layout, at).map(|tile| layout.tile_rect(tile));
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
                Fx::Death { .. } | Fx::Move { .. } | Fx::Strike { .. } => {}
            }
        }
    }
}

/// The creatures between tiles, over the drawn ground: as the map draws a
/// creature on its tile, glyph or sprite, tinted by the light where it is.
pub fn draw_sliding(
    painter: &Painter,
    layout: &Layout,
    sliding: &[Sliding],
    sprites: Option<(&Atlas, Duration)>,
) {
    let font = map_font();
    for creature in sliding {
        let rect = layout.spot_rect(creature.at);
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
                color(shade),
            );
        } else if creature.cell.glyph != ' ' {
            let fg = creature
                .lit
                .map_or(creature.cell.fg, |lit| tint(creature.cell.fg, lit));
            glyph(painter, rect, creature.cell.glyph, color(fg), &font);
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
}
