use std::time::{Duration, Instant};

use eframe::egui::{Align2, Color32, FontId, Painter, Rect, Stroke, Vec2, vec2};
use game::{
    Camera, Cell, Fx, GameState, Grid, Layers, Lit, Moved, Outcome, Rgb, SpawnSeq, Tile as Terrain,
    Trail, camera, tint,
};

use super::{
    BOB, BOB_PERIOD, CONTACT, Effects, FLASH, HOLD, HOVER, LEAN, OPEN_JOLT, OPEN_RISE, OPEN_SHAKE,
    OPENING, Open, Placed, Playing, SHAKE, SINK, STREAKS, Sliding, Tile, dim, ease, flight_at,
    lean, progress, recoiled, sink, toward,
};
use crate::dust::{self, Mote};
use crate::embers::{self, Ember};
use crate::ground;
use crate::map_view::{Layout, TILE, atlas_cell, color, fit, glyph, map_font, screen_tile};
use crate::ripple::Wave;
use crate::sprites::Atlas;
use crate::theme::{BG, FG, TEXT};

/// A flight's wake (`FlightLook::wake`): how many tiles apart its copies are
/// and how solid the nearest is.
const WAKE_GAP: f32 = 0.45;
const WAKE_ALPHA: f32 = 0.7;
/// A flight's halo, outer ring first: reach as a share of its radius and how
/// much of its colour each adds; the rings stack into a soft falloff.
const HALO: [(f32, f32); 3] = [(1.0, 0.06), (0.62, 0.08), (0.35, 0.12)];

const HURT: Rgb = Rgb(230, 70, 70);
const DAMAGE: Rgb = Rgb(240, 200, 90);

/// The double of a struck thing that ripples: how long it lasts, how far off
/// it starts in tiles and how solid.
const GHOST: Duration = Duration::from_millis(500);
const GHOST_OFF: f32 = 0.3;
const GHOST_ALPHA: f32 = 0.45;
/// How much bigger than the original the double is drawn.
const GHOST_SCALE: f32 = 1.5;
/// The double's tile, off the map: no word or mark follows it, and
/// `draw_sliding` knows it by this.
const DOUBLE: Tile = (i32::MIN, i32::MIN);
/// The most its way turns from straight away from the visitor, either side.
const GHOST_SPREAD: f32 = 80.0 * std::f32::consts::PI / 180.0;

impl Effects {
    /// How far toward what it strikes, or away from what struck it, `who`
    /// standing on `at` is pushed at `clock` on the motion clock, in tiles;
    /// `None` when no blow moves it. Blows whose tiles are not where it stands
    /// are stale and show nothing.
    pub(super) fn blown(&self, who: SpawnSeq, at: Tile, clock: Instant) -> Option<(f32, f32)> {
        let mut pushed = None;
        for playing in &self.playing {
            let Fx::Strike {
                who: by,
                whom,
                from,
                at: struck,
                weight,
            } = playing.fx
            else {
                continue;
            };
            let Some(gone) = clock.checked_duration_since(playing.start) else {
                continue;
            };
            if gone >= playing.length {
                continue;
            }
            let (dx, dy) = toward(from, struck);
            let mut push = |by: f32| {
                let (x, y) = pushed.get_or_insert((0.0, 0.0));
                *x += dx * by;
                *y += dy * by;
            };
            if by == who && from == at && gone < LEAN {
                push(lean(gone));
            }
            // What ripples stands fast: it doubles instead (`ghost`).
            if whom == who && struck == at && !self.ripples.iter().any(|&(tile, ..)| tile == at) {
                push(
                    gone.checked_sub(CONTACT)
                        .map_or(0.0, |since| recoiled(weight, since)),
                );
            }
        }
        pushed
    }

    /// The faint double of what ripples on `at`, from its blow's contact: how
    /// far off it in tiles, somewhere on the side away from `hero`, sliding
    /// back as it fades, and its alpha. The latest blow's, when several are
    /// still ringing.
    fn ghost(&self, hero: Tile, at: Tile, now: Instant) -> Option<(f32, f32, f32)> {
        let (gone, side) = self
            .ripples
            .iter()
            .filter(|&&(tile, ..)| tile == at)
            .filter_map(|&(_, start, _, side)| Some((now.checked_duration_since(start)?, side)))
            .min_by_key(|&(gone, _)| gone)?;
        if gone >= GHOST {
            return None;
        }
        let left = 1.0 - gone.as_secs_f32() / GHOST.as_secs_f32();
        let (dx, dy) = ((at.0 - hero.0) as f32, (at.1 - hero.1) as f32);
        let way = dy.atan2(dx) + side * GHOST_SPREAD;
        let far = GHOST_OFF * left;
        Some((way.cos() * far, way.sin() * far, GHOST_ALPHA * left))
    }

    /// Whether the creature on `at` is struck at `clock`: a hit's flash.
    pub(super) fn flashing(&self, at: Tile, clock: Instant) -> bool {
        self.playing.iter().any(|playing| {
            matches!(playing.fx, Fx::Damage { at: hit, .. } if hit == at)
                && progress(playing.start, playing.length, clock).is_some_and(|t| t < FLASH)
        })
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

    /// Where `who`, standing on `at`, is in its slide at `now` on the motion
    /// clock: the tiles it
    /// is between and how far along, or `None` at rest. A move still to come
    /// holds it on its first tile. Slides that do not end on `at` are stale
    /// (the floor changed under them) and show nothing.
    pub(super) fn slide(&self, who: SpawnSeq, at: Tile, now: Instant) -> Option<(Tile, Tile, f32)> {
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

    /// Wakes the ground in `cells`, before creatures are painted on it: water
    /// swaps and breathes on the motion clock `seconds` after `started`, and
    /// grass leans where a move playing now starts or ends. Both read the
    /// world tile under each cell and only tiles in view, so a scroll moves
    /// nothing. With motion off the ground is still.
    pub fn ground(
        &self,
        cells: &mut Grid<Cell>,
        state: &GameState,
        layout: &Layout,
        started: Instant,
        now: Instant,
    ) {
        if self.still {
            return;
        }
        let clock = self.clock(now);
        let seconds = clock.saturating_duration_since(started).as_secs_f32();
        let view = camera(state, layout.width, layout.height);
        for y in 0..layout.height {
            for x in 0..layout.width {
                let at = view.screen_to_world((x, y));
                let Some(cell) = cells.get_mut(x, y) else {
                    continue;
                };
                match state.board.terrain.get(at.0, at.1) {
                    Some(Terrain::DeepWater) if cell.glyph == '~' => {
                        (cell.glyph, cell.fg) = ground::water(at, seconds, cell.fg);
                    }
                    Some(Terrain::Grass) if cell.glyph == '"' => {
                        if let Some(since) = self.stepped_on(at, clock) {
                            cell.glyph = ground::grass(since);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// The embers to draw over the ground this frame (`embers::emit`) on the
    /// motion clock, so a held frame stops them too: none with motion off or
    /// `no_embers`. `near` is the player's tile centre in screen tiles, which
    /// the cap's order measures from.
    pub fn embers(
        &self,
        flames: &[game::Flame],
        layout: &Layout,
        near: (f32, f32),
        started: Instant,
        now: Instant,
    ) -> Vec<Ember> {
        if self.still || self.no_embers {
            return Vec::new();
        }
        let seconds = self
            .clock(now)
            .saturating_duration_since(started)
            .as_secs_f32();
        embers::emit(flames, (layout.width, layout.height), near, seconds)
    }

    /// The dust to draw over the ground this frame (`dust::motes`) on the
    /// motion clock, so a held frame stops it too: none with motion off or in a
    /// phase without weather. `visitor` is the player's drawn centre in screen
    /// tiles, which turns the motes near it.
    pub fn dust(
        &self,
        (cells, light): (&Grid<Cell>, &Grid<Option<Lit>>),
        state: &GameState,
        layout: &Layout,
        visitor: Option<(f32, f32)>,
        started: Instant,
        now: Instant,
    ) -> Vec<Mote> {
        if self.still || self.no_weather {
            return Vec::new();
        }
        let seconds = self
            .clock(now)
            .saturating_duration_since(started)
            .as_secs_f32();
        let origin = camera(state, layout.width, layout.height).screen_to_world((0, 0));
        dust::motes(cells, light, origin, seconds, game::weather(state), visitor)
    }

    /// The rings to draw this frame, centred on their tiles in screen tiles
    /// (which may be out of view): none with motion off.
    pub fn waves(&self, state: &GameState, layout: &Layout, now: Instant) -> Vec<Wave> {
        if self.still {
            return Vec::new();
        }
        let view = camera(state, layout.width, layout.height);
        self.ripples
            .iter()
            .filter_map(|&(at, start, weight, _)| {
                let gone = now.checked_duration_since(start)?;
                let (x, y) = view.world_to_screen(at);
                Some(Wave {
                    centre: vec2(x as f32 + 0.5, y as f32 + 0.5),
                    gone,
                    weight,
                })
            })
            .collect()
    }

    /// How long since the latest move playing at `clock` that starts or ends
    /// on `at` began, if one has.
    fn stepped_on(&self, at: Tile, clock: Instant) -> Option<Duration> {
        let playing = self.playing.iter().filter_map(|playing| match playing.fx {
            Fx::Move { from, to, .. } if from == at || to == at => Some(playing.start),
            _ => None,
        });
        let gone = self
            .leaning
            .iter()
            .filter(|&&(tile, _)| tile == at)
            .map(|&(_, start)| start);
        playing
            .chain(gone)
            .filter_map(|start| clock.checked_duration_since(start))
            .min()
    }

    /// The frame's cells and light with each creature at rest painted on its
    /// tile (a struck one in reverse video), and the creatures sliding,
    /// leaning or recoiling, to draw over the ground beneath.
    pub fn place(
        &self,
        layers: Layers,
        state: &GameState,
        layout: &Layout,
        now: Instant,
    ) -> Placed {
        let Layers {
            mut cells,
            mut light,
            creatures,
            ..
        } = layers;
        let clock = self.clock(now);
        let mut sliding = Vec::new();
        self.close_light(&mut light, clock);
        for creature in &creatures {
            let slide = self.slide(creature.who, creature.at, clock);
            let blown = self.blown(creature.who, creature.at, clock);
            let flash = self.flashing(creature.at, clock);
            if slide.is_none() && blown.is_none() {
                if let Some(cell) = cells.get_mut(creature.screen.0, creature.screen.1) {
                    creature.paint(cell);
                    if flash {
                        cell.bg = cell.fg;
                        cell.fg = Rgb(0, 0, 0);
                    }
                }
                continue;
            }
            let (from, to, along) = slide.unwrap_or((creature.at, creature.at, 0.0));
            let (bx, by) = blown.unwrap_or((0.0, 0.0));
            let off = |from: i32, to: i32, at: i32| (from - at) as f32 + (to - from) as f32 * along;
            let at = (
                creature.screen.0 as f32 + off(from.0, to.0, creature.at.0) + bx,
                creature.screen.1 as f32 + off(from.1, to.1, creature.at.1) + by,
            );
            let lit = light
                .get(at.0.round() as i32, at.1.round() as i32)
                .copied()
                .flatten();
            sliding.push(Sliding {
                at,
                cell: creature.cell,
                lit,
                tile: creature.at,
                flash,
                alpha: 1.0,
            });
        }
        let hero = game::fx::player_at(state);
        for creature in &creatures {
            let Some((dx, dy, alpha)) = hero.and_then(|hero| self.ghost(hero, creature.at, now))
            else {
                continue;
            };
            let (x, y) = creature.screen;
            sliding.push(Sliding {
                at: (x as f32 + dx, y as f32 + dy),
                cell: creature.cell,
                lit: light.get(x, y).copied().flatten(),
                tile: DOUBLE,
                flash: false,
                alpha,
            });
        }
        for playing in &self.playing {
            let Fx::Death { who, at, glyph, .. } = &playing.fx else {
                continue;
            };
            let Some((x, y)) = screen_tile(state, layout, *at) else {
                continue;
            };
            let end = playing.start + playing.length;
            if clock >= end {
                continue;
            }
            // Gone from the grid already; it recoils with the blow that killed it.
            let (bx, by) = self.blown(*who, *at, clock).unwrap_or((0.0, 0.0));
            let (fg, alpha, drift) = match progress(playing.start, playing.length, clock) {
                Some(t) if t >= HOLD => {
                    let u = (t - HOLD) / (1.0 - HOLD);
                    let (fg, alpha) = sink(glyph.fg, u);
                    (fg, alpha, SINK * u)
                }
                _ => (glyph.fg, 1.0, 0.0),
            };
            let at_tile = (x as f32 + bx, y as f32 + by + drift);
            let lit = light
                .get(at_tile.0.round() as i32, at_tile.1.round() as i32)
                .copied()
                .flatten();
            sliding.push(Sliding {
                at: at_tile,
                cell: Cell { fg, ..*glyph },
                lit,
                tile: *at,
                flash: self.flashing(*at, clock),
                alpha,
            });
        }
        // A forfeited find: gone from the grid already, its glyph fades where
        // it lay, in its own colour.
        for playing in &self.playing {
            let Fx::Vanish { at, glyph } = &playing.fx else {
                continue;
            };
            let Some((x, y)) = screen_tile(state, layout, *at) else {
                continue;
            };
            let Some(t) = progress(playing.start, playing.length, clock) else {
                continue;
            };
            let at_tile = (x as f32, y as f32);
            sliding.push(Sliding {
                at: at_tile,
                cell: *glyph,
                lit: light.get(x, y).copied().flatten(),
                tile: *at,
                flash: false,
                alpha: 1.0 - t,
            });
        }
        (cells, light, sliding)
    }

    /// Whether the player's death is playing: the light is closing and the
    /// account waits for it.
    pub fn player_dying(&self) -> bool {
        self.playing
            .iter()
            .any(|playing| matches!(playing.fx, Fx::Death { who, .. } if Some(who) == self.player))
    }

    /// Closes the light over the player's death: every tile's light moves to
    /// black, so the map goes dark round the glyph and nothing glows.
    fn close_light(&self, light: &mut Grid<Option<Lit>>, clock: Instant) {
        let Some(shut) = self.playing.iter().find_map(|playing| match playing.fx {
            Fx::Death { who, .. } if Some(who) == self.player => {
                progress(playing.start, playing.length, clock).map(|t| t * t * (3.0 - 2.0 * t))
            }
            _ => None,
        }) else {
            return;
        };
        let to_bp = |bp: u32| (bp as f32 + (10_000.0 - bp as f32) * shut) as u32;
        for y in 0..light.height {
            for x in 0..light.width {
                let Some(slot) = light.get_mut(x, y) else {
                    continue;
                };
                *slot = Some(match *slot {
                    Some(lit) => Lit {
                        tint: dim(lit.tint, shut),
                        strength_bp: to_bp(lit.strength_bp),
                    },
                    None => Lit {
                        tint: Rgb(0, 0, 0),
                        strength_bp: to_bp(0),
                    },
                });
            }
        }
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
            me.and_then(|me| Some((me, self.slide(me.who, me.at, self.clock(now))?)))
        else {
            return Vec2::ZERO;
        };
        let zone = (state.board.terrain.width, state.board.terrain.height);
        let origin = |at| Camera::follow(at, zone, (layout.width, layout.height)).origin;
        let (start, end, here) = (origin(from), origin(to), origin(me.at));
        let eased = |a: i32, b: i32| a as f32 + (b - a) as f32 * along;
        vec2(
            (here.0 as f32 - eased(start.0, end.0)) * TILE.x,
            (here.1 as f32 - eased(start.1, end.1)) * TILE.y,
        )
    }

    /// What is showing at `now` on the frame clock, and how far along.
    fn showing(&self, now: Instant) -> impl Iterator<Item = (&Fx, f32)> {
        let clock = self.clock(now);
        self.playing.iter().filter_map(move |playing| {
            progress(playing.start, playing.length, clock).map(|t| (&playing.fx, t))
        })
    }

    /// How far the map is pushed this frame: a short, fading jolt while the
    /// player is hurt, and a lighter one as an opening is made. The strongest
    /// showing wins.
    pub fn shake(&self, now: Instant) -> Vec2 {
        self.showing(now)
            .filter_map(|(fx, t)| match fx {
                Fx::Damage {
                    to_player: true, ..
                } if t < SHAKE => Some((t / SHAKE, 1.0)),
                Fx::Opened { .. } if t < OPEN_SHAKE => Some((t / OPEN_SHAKE, OPEN_JOLT)),
                _ => None,
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(Vec2::ZERO, |(q, jolt)| {
                let fade = jolt * (1.0 - q);
                vec2(3.0 * fade * (q * 40.0).sin(), 2.0 * fade * (q * 53.0).cos())
            })
    }

    /// The `!` over each open creature (`light::Creature.open`), hovering
    /// above its glyph and bobbing on the frame clock (`started` to `now`),
    /// still with motion off. `open` is each one's `SpawnSeq`, world tile and
    /// view cell, read before `place`; one sliding is followed (`sliding`).
    /// One whose opening is being made is left to its rise (`draw`), drawn
    /// from the blow's contact.
    pub fn hover(
        &self,
        painter: &Painter,
        layout: &Layout,
        open: &[Open],
        sliding: &[Sliding],
        started: Instant,
        now: Instant,
    ) {
        let bob = if self.still {
            0.0
        } else {
            let phase = (now - started).as_secs_f32() / BOB_PERIOD;
            BOB * (phase * std::f32::consts::TAU).sin()
        };
        let clock = self.clock(now);
        for &(who, tile, screen) in open {
            // Its opening's burst still to come (the state is already open
            // as the turn's blows play) or rising.
            let rising = self.playing.iter().any(|playing| {
                matches!(playing.fx, Fx::Opened { who: one, .. } if one == who)
                    && clock < playing.start + playing.length
            });
            if rising {
                continue;
            }
            let rect = sliding
                .iter()
                .find(|creature| creature.tile == tile)
                .map_or_else(
                    || layout.tile_rect(screen),
                    |creature| layout.spot_rect(creature.at),
                );
            mark(painter, rect, HOVER + bob, 1.0);
        }
    }

    /// Missiles and rising words, over the drawn map; the words over a struck
    /// creature rise from where it is drawn (`sliding`), not from its tile.
    pub fn draw(
        &self,
        painter: &Painter,
        state: &GameState,
        layout: &Layout,
        sliding: &[Sliding],
        now: Instant,
    ) {
        let rect_of = |at| {
            sliding
                .iter()
                .find(|creature| creature.tile == at)
                .map(|creature| layout.spot_rect(creature.at))
                .or_else(|| screen_tile(state, layout, at).map(|tile| layout.tile_rect(tile)))
        };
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
                    flight(painter, trail, t, rect, &rect_of);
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
                Fx::Grew { at, skill, level } => {
                    rise(
                        painter,
                        rect_of(*at),
                        2.5,
                        &format!("{skill} {level}"),
                        FG,
                        t,
                    );
                }
                &Fx::Spark { at } => rise(painter, rect_of(at), 2.5, "*", FG, t),
                &Fx::Opened { who, at } => {
                    streaks(painter, who, t);
                    // From the glyph up into its hover, slowing as it comes.
                    let u = 1.0 - (1.0 - (t / OPEN_RISE).min(1.0)).powi(2);
                    if let Some(rect) = rect_of(at) {
                        mark(painter, rect, -0.5 + (HOVER + 0.5) * u, 1.0);
                    }
                }
                Fx::Death { .. }
                | Fx::Move { .. }
                | Fx::Strike { .. }
                | Fx::Heard { .. }
                | Fx::Vanish { .. }
                | Fx::Ripple { .. }
                // The notice shows it (`Mode::Notice`).
                | Fx::Sign { .. } => {}
            }
        }
    }
}

/// The creatures between tiles, over the drawn ground: as the map draws a
/// creature on its tile, glyph or sprite, tinted by the light where it is; a
/// struck one as its glyph in reverse video.
pub fn draw_sliding(
    painter: &Painter,
    layout: &Layout,
    sliding: &[Sliding],
    sprites: Option<(&Atlas, Duration)>,
) {
    for creature in sliding {
        let scale = if creature.tile == DOUBLE {
            GHOST_SCALE
        } else {
            1.0
        };
        let mut font = map_font();
        font.size *= scale;
        let rect = layout.spot_rect(creature.at);
        let rect = Rect::from_center_size(rect.center(), rect.size() * scale);
        if creature.flash {
            // Struck: reverse video, as a struck tile at rest.
            let fg = creature
                .lit
                .map_or(creature.cell.fg, |lit| tint(creature.cell.fg, lit));
            painter.rect_filled(rect, 0.0, color(fg));
            glyph(painter, rect, creature.cell.glyph, Color32::BLACK, &font);
            continue;
        }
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
                color(shade).gamma_multiply(creature.alpha),
            );
        } else if creature.cell.glyph != ' ' {
            let fg = creature
                .lit
                .map_or(creature.cell.fg, |lit| tint(creature.cell.fg, lit));
            glyph(
                painter,
                rect,
                creature.cell.glyph,
                color(fg).gamma_multiply(creature.alpha),
                &font,
            );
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

/// A missile `t` of the way along its flight, at `rect`, drawn as its
/// `FlightLook` says, each piece only when asked for: a wake of fading
/// copies behind it, a halo of its own light (look rule 4: light is the
/// actor), and a core that flickers toward white. Bare, it is its glyph on
/// black, as every missile was.
fn flight(
    painter: &Painter,
    trail: &Trail,
    t: f32,
    rect: Rect,
    rect_of: &impl Fn(Tile) -> Option<Rect>,
) {
    let Trail {
        glyph,
        fg,
        path,
        look,
    } = trail;
    let glyph = super::oriented(*glyph, path);
    let tiles = path.len().max(1) as f32;
    let wake = usize::from(look.wake);
    let wake_glyph = look.wake_glyph.unwrap_or(glyph);
    for ghost in (1..=wake).rev() {
        let back = t - WAKE_GAP * ghost as f32 / tiles;
        if back < 0.0 {
            continue;
        }
        let Some((from, to, frac)) = flight_at(path, back) else {
            continue;
        };
        let (Some(from), Some(to)) = (rect_of(from), rect_of(to)) else {
            continue;
        };
        let fade = 1.0 - ghost as f32 / (wake + 1) as f32;
        painter.text(
            from.center().lerp(to.center(), frac),
            Align2::CENTER_CENTER,
            wake_glyph,
            map_font(),
            color(*fg).gamma_multiply(fade * fade * WAKE_ALPHA),
        );
    }
    let Rgb(r, g, b) = *fg;
    if look.halo == 0 {
        painter.rect_filled(rect, 0.0, BG);
    } else {
        // Half-black, so the glyph reads but the halo shows round it.
        painter.rect_filled(rect, 0.0, BG.gamma_multiply(0.6));
        let radius = f32::from(look.halo) / 10.0;
        // Alpha 0 is egui's additive blend: the halo brightens what is under it.
        for (reach, strength) in HALO {
            let lit = |c: u8| (f32::from(c) * strength) as u8;
            painter.circle_filled(
                rect.center(),
                TILE.y * radius * reach,
                Color32::from_rgba_premultiplied(lit(r), lit(g), lit(b), 0),
            );
        }
    }
    // Two flickers a tile: fast enough to read as shine, never as a blink.
    let wave = 0.5 + 0.5 * (t * tiles * std::f32::consts::TAU / 2.0).sin();
    let toward = f32::from(look.shine.min(100)) / 100.0 * wave;
    let white = |c: u8| (f32::from(c) + (255.0 - f32::from(c)) * toward) as u8;
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        map_font(),
        Color32::from_rgb(white(r), white(g), white(b)),
    );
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

/// The `!` of an opening, centred over `tile` and `lift` tiles above its top
/// (−0.5: on the glyph), in the intent ochre.
fn mark(painter: &Painter, tile: Rect, lift: f32, alpha: f32) {
    let centre = tile.center_top() - vec2(0.0, TILE.y * lift);
    painter.text(
        centre,
        Align2::CENTER_CENTER,
        '!',
        FontId::monospace(TILE.y),
        OPENING.gamma_multiply(alpha),
    );
}

/// An opening's burst at the edges of the view (the painter's clip): thin
/// lines from each edge inward, fading over `t`, laid out by a hash of `who`
/// so two openings differ and a shot is the same every run. Thin lines only
/// (look rule 9), never over the panels (the chrome keeps no colour).
fn streaks(painter: &Painter, who: SpawnSeq, t: f32) {
    let fade = 1.0 - t;
    if fade <= 0.0 {
        return;
    }
    let view = painter.clip_rect().shrink(3.0);
    let short = view.width().min(view.height());
    let stroke = Stroke::new(1.5, OPENING.gamma_multiply(fade));
    // The four edges: a corner each starts from, the way along it and the way in.
    let edges = [
        (view.left_top(), vec2(1.0, 0.0), vec2(0.0, 1.0)),
        (view.left_bottom(), vec2(1.0, 0.0), vec2(0.0, -1.0)),
        (view.left_top(), vec2(0.0, 1.0), vec2(1.0, 0.0)),
        (view.right_top(), vec2(0.0, 1.0), vec2(-1.0, 0.0)),
    ];
    for (edge, (corner, along, inward)) in (0u64..).zip(edges) {
        let span = if along.x > 0.0 {
            view.width()
        } else {
            view.height()
        };
        for k in 0..STREAKS {
            let roll = hash(who, edge, u64::from(k));
            let jitter = (roll & 0xff) as f32 / 255.0 - 0.5;
            let reach = 0.04 + 0.06 * ((roll >> 8) & 0xff) as f32 / 255.0;
            let along_by = (k as f32 + 0.5 + 0.6 * jitter) / STREAKS as f32 * span;
            // Drawn inward from the edge, drawing back toward it as it fades.
            let from = corner + along * along_by;
            let to = from + inward * short * reach * (0.6 + 0.4 * fade);
            painter.line_segment([from, to], stroke);
        }
    }
}

/// A fixed mix of three numbers: look only, never an RNG.
fn hash(who: SpawnSeq, edge: u64, k: u64) -> u64 {
    crate::hash::mix(
        who.0
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(edge << 32)
            .wrapping_add(k),
    )
}
