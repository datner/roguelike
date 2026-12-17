//! Draws the game's `Grid<Cell>` into the map panel. The single tile↔pixel mapping on the `gui` side; which world tiles are shown is `game`'s camera.

use eframe::egui::epaint::Vertex;
use eframe::egui::{
    Align2, Color32, FontId, Galley, Id, Mesh, Painter, Pos2, Rect, Shape, Vec2, vec2,
};
use std::time::Duration;

use game::{Camera, Cell, GameState, Grid, Lit, Mounted, Rgb, camera, tint};

use crate::ripple::{self, Wave};
use crate::sprites::Atlas;

/// One map tile in pixels: square, so the world keeps its proportions (a
/// 160×60 floor is wide, as it should be). Text keeps its own taller cell
/// (`theme::CELL`).
pub const TILE: Vec2 = vec2(18.0, 18.0);

/// The one conversion from `game`'s colours to egui's.
pub fn color(Rgb(r, g, b): Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Whole tiles that fit in `size`, at least one each way.
pub fn viewport_tiles(size: Vec2) -> (i32, i32) {
    let fit = |pixels: f32, tile: f32| ((pixels / tile).floor() as i32).max(1);
    (fit(size.x, TILE.x), fit(size.y, TILE.y))
}

/// Where a viewport of tiles sits on screen: centred in its panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    origin: Pos2,
    pub width: i32,
    pub height: i32,
}

impl Layout {
    pub fn new(panel: Rect) -> Self {
        let (width, height) = viewport_tiles(panel.size());
        let used = vec2(width as f32 * TILE.x, height as f32 * TILE.y);
        Self {
            origin: panel.center() - used / 2.0,
            width,
            height,
        }
    }

    /// The same tiles moved by `by` pixels, for a shake.
    pub fn shifted(self, by: Vec2) -> Self {
        Self {
            origin: self.origin + by,
            ..self
        }
    }

    /// The pixels of the whole view.
    pub fn rect(&self) -> Rect {
        Rect::from_min_size(
            self.origin,
            vec2(self.width as f32 * TILE.x, self.height as f32 * TILE.y),
        )
    }

    /// The view a tile wider on every side, each world tile on the same
    /// pixels: drawn while the view eases after a scroll, so the trailing
    /// edge it leaves is covered (clip to `rect` of the plain view).
    pub fn margined(self, state: &GameState) -> Self {
        self.margin(
            camera(state, self.width, self.height),
            camera(state, self.width + 2, self.height + 2),
        )
    }

    fn margin(self, view: Camera, wide: Camera) -> Self {
        let (dx, dy) = (view.origin.0 - wide.origin.0, view.origin.1 - wide.origin.1);
        Self {
            origin: self.origin - vec2(dx as f32 * TILE.x, dy as f32 * TILE.y),
            width: self.width + 2,
            height: self.height + 2,
        }
    }

    /// The pixels of screen tile `(x, y)`.
    pub fn tile_rect(&self, (x, y): (i32, i32)) -> Rect {
        Rect::from_min_size(
            self.origin + vec2(x as f32 * TILE.x, y as f32 * TILE.y),
            TILE,
        )
    }

    /// The pixels of a tile-sized spot at `(x, y)` screen tiles, between
    /// tiles: where a sliding creature is drawn.
    pub fn spot_rect(&self, (x, y): (f32, f32)) -> Rect {
        Rect::from_min_size(self.origin + vec2(x * TILE.x, y * TILE.y), TILE)
    }

    /// The screen tile under a pixel, if it is on the map.
    pub fn tile_at(&self, pos: Pos2) -> Option<(i32, i32)> {
        let local = pos - self.origin;
        let (x, y) = (
            (local.x / TILE.x).floor() as i32,
            (local.y / TILE.y).floor() as i32,
        );
        ((0..self.width).contains(&x) && (0..self.height).contains(&y)).then_some((x, y))
    }
}

/// The screen tile showing world tile `at`, if the map shows it.
pub fn screen_tile(state: &GameState, layout: &Layout, at: (i32, i32)) -> Option<(i32, i32)> {
    let (x, y) = camera(state, layout.width, layout.height).world_to_screen(at);
    ((0..layout.width).contains(&x) && (0..layout.height).contains(&y)).then_some((x, y))
}

/// How strongly the light reaches the point `(fx, fy)` (in tiles, a tile's
/// centre at its middle): bilinear between the four nearest tile centres, dark
/// ones counting as none, so light fades smoothly across tile edges.
pub fn strength_at(light: &Grid<Option<Lit>>, fx: f32, fy: f32) -> f32 {
    let strength = |x, y| {
        light
            .get(x, y)
            .copied()
            .flatten()
            .map_or(0.0, |lit: Lit| lit.strength_bp as f32)
    };
    let (gx, gy) = (fx - 0.5, fy - 0.5);
    let (x0, y0) = (gx.floor(), gy.floor());
    let (tx, ty) = (gx - x0, gy - y0);
    let (x0, y0) = (x0 as i32, y0 as i32);
    let top = strength(x0, y0) * (1.0 - tx) + strength(x0 + 1, y0) * tx;
    let bottom = strength(x0, y0 + 1) * (1.0 - tx) + strength(x0 + 1, y0 + 1) * tx;
    top * (1.0 - ty) + bottom * ty
}

/// How far apart, in strength (of 10 000), the levels a lit half tile snaps
/// to are: wide enough that each step shows its edge.
const BAND: f32 = 1_400.0;

/// Adds the background of lit tile `(x, y)` to `mesh`: two flat halves, the
/// shape of terminal cells, each as lit as its middle, to the nearest `BAND`.
/// Only this tile's own area is covered, so an unlit tile (a wall) never
/// glows from behind.
fn add_lit_tile(
    mesh: &mut Mesh,
    rect: Rect,
    light: &Grid<Option<Lit>>,
    (x, y): (i32, i32),
    bg: Rgb,
    lit: Lit,
) {
    for half in 0..2 {
        let u = 0.25 + 0.5 * half as f32;
        let strength = strength_at(light, x as f32 + u, y as f32 + 0.5);
        let strength_bp = ((strength / BAND).round() * BAND).min(10_000.0) as u32;
        let size = vec2(rect.width() / 2.0, rect.height());
        let at = rect.min + vec2(size.x * half as f32, 0.0);
        mesh.add_colored_rect(
            Rect::from_min_size(at, size),
            color(tint(bg, Lit { strength_bp, ..lit })),
        );
    }
}

/// Paints the backgrounds, lit tiles blending into their neighbours'
/// light, then each glyph, or its sprite with `sprites` (the atlas and the
/// time into the game, for animation), in its tile's light.
pub fn draw(
    painter: &Painter,
    layout: &Layout,
    grid: &Grid<Cell>,
    light: &Grid<Option<Lit>>,
    sprites: Option<(&Atlas, Duration)>,
    waves: &[Wave],
) {
    let font = map_font();
    let mut mesh = Mesh::default();
    let mut glyphs = Vec::new();
    let mut images = Vec::new();
    for y in 0..layout.height {
        for x in 0..layout.width {
            let Some(cell) = grid.get(x, y) else {
                continue;
            };
            let rect = layout.tile_rect((x, y));
            let lit = light.get(x, y).copied().flatten();
            match lit {
                Some(lit) => add_lit_tile(&mut mesh, rect, light, (x, y), cell.bg, lit),
                None if cell.bg != Rgb(0, 0, 0) => mesh.add_colored_rect(rect, color(cell.bg)),
                None => {}
            }
            let sprite = sprites
                .zip(cell.sprite)
                .and_then(|((atlas, elapsed), sprite)| atlas.uv(sprite, elapsed));
            // The background stays put; what is drawn on it is pushed.
            let rect = rect.translate(ripple::push(waves, (x, y)));
            if let Some(uv) = sprite {
                let shade = lit.map_or(Rgb(255, 255, 255), |lit| tint(Rgb(255, 255, 255), lit));
                images.push((fit(rect, atlas_cell(sprites)), uv, color(shade)));
            } else if cell.glyph != ' ' {
                let fg = lit.map_or(cell.fg, |lit| tint(cell.fg, lit));
                glyphs.push((rect, cell.glyph, color(fg)));
            }
        }
    }
    painter.add(mesh);
    ripple::draw(painter, layout, waves);
    if let Some((atlas, _)) = sprites {
        for (rect, uv, shade) in images {
            painter.image(atlas.texture(), rect, uv, shade);
        }
    }
    for (rect, ch, fg) in glyphs {
        glyph(painter, rect, ch, fg, &font);
    }
}

/// How large a thing on a wall is drawn, of a tile: smaller than its wall,
/// so the wall still reads round it (docs/look.md, fixtures; a draft).
const MOUNTED_SCALE: f32 = 0.6;

/// Paints each thing on a wall (a sconce) over its wall's glyph, centred and
/// smaller, glyph or sprite, in its own vivid colour, never tinted by the
/// tile's light (it is the light; owner's ruling, docs/look.md). After the
/// ground, before the creatures.
pub fn draw_mounted(
    painter: &Painter,
    layout: &Layout,
    mounted: &[Mounted],
    sprites: Option<(&Atlas, Duration)>,
) {
    let font = FontId::monospace(TILE.y * MOUNTED_SCALE);
    for thing in mounted {
        let tile = layout.tile_rect(thing.at);
        let rect = Rect::from_center_size(tile.center(), tile.size() * MOUNTED_SCALE);
        let sprite = sprites
            .zip(thing.sprite)
            .and_then(|((atlas, elapsed), sprite)| Some((atlas, atlas.uv(sprite, elapsed)?)));
        if let Some((atlas, uv)) = sprite {
            painter.image(
                atlas.texture(),
                fit(rect, atlas_cell(sprites)),
                uv,
                color(Rgb(255, 255, 255)),
            );
        } else {
            glyph(painter, rect, thing.glyph, color(thing.fg), &font);
        }
    }
}

/// Glyphs on the map: as tall as a tile, so they fill it.
pub fn map_font() -> FontId {
    FontId::monospace(TILE.y)
}

/// The atlas's cell shape (width over height), 1 without sprites.
pub fn atlas_cell(sprites: Option<(&Atlas, Duration)>) -> f32 {
    sprites.map_or(1.0, |(atlas, _)| atlas.aspect())
}

/// A sprite of `aspect` (width over height) as large as fits in `tile`,
/// centred: the atlas keeps its shape on square tiles.
pub fn fit(tile: Rect, aspect: f32) -> Rect {
    let size = if aspect <= 1.0 {
        vec2(tile.height() * aspect, tile.height())
    } else {
        vec2(tile.width(), tile.width() / aspect)
    };
    Rect::from_center_size(tile.center(), size)
}

/// Whether `ch` is drawn stretched to fill its tile (docs/look.md, ground
/// look): the glyphs Unicode made to tile edge to edge, which the map's square
/// tile would otherwise leave gaps between. Letters, `#`, `■`, `☺` and Legacy
/// Computing's symbols (U+1FBB0 on) keep their shape and stay centred.
pub fn fills(ch: char) -> bool {
    matches!(ch,
        '\u{2500}'..='\u{259F}' // Box Drawing, Block Elements
        | '\u{25E2}'..='\u{25E5}' // ◢ ◣ ◤ ◥
        | '\u{1FB00}'..='\u{1FBAF}') // Legacy Computing, the tiling part
}

/// The full-tile triangles are Geometric Shapes drawn in a square from the
/// baseline up, not on the block cell, so they map from their own ink.
fn from_own_ink(ch: char) -> bool {
    matches!(ch, '\u{25E2}'..='\u{25E5}')
}

/// The bounds of a galley's glyph ink, in galley space.
fn ink(galley: &Galley) -> Option<Rect> {
    galley
        .rows
        .iter()
        .filter(|row| !row.visuals.mesh.vertices.is_empty())
        .map(|row| row.visuals.mesh_bounds.translate(row.pos.to_vec2()))
        .reduce(Rect::union)
}

/// The block cell at `font`: the ink of `█`, which is the whole cell by
/// definition. Measured once per font size and kept in the context, never per
/// tile.
fn block_cell(painter: &Painter, font: &FontId) -> Option<Rect> {
    let key = Id::NULL.with(("block-cell", font.size.to_bits()));
    if let Some(cell) = painter.ctx().data(|d| d.get_temp::<Rect>(key)) {
        return Some(cell);
    }
    let cell = ink(&painter.layout_no_wrap("█".into(), font.clone(), Color32::WHITE))?;
    painter.ctx().data_mut(|d| d.insert_temp(key, cell));
    Some(cell)
}

/// The mesh of fill glyph `ch` with its cell mapped onto `rect`: the glyph's
/// own outline, scaled in x and y separately (egui's `TSTransform` scales
/// uniformly only), so it is still the one typeface. `None` when the font
/// cannot lay it out.
pub fn fill_mesh(
    painter: &Painter,
    rect: Rect,
    ch: char,
    fg: Color32,
    font: &FontId,
) -> Option<Mesh> {
    let galley = painter.layout_no_wrap(ch.to_string(), font.clone(), fg);
    let cell = if from_own_ink(ch) {
        ink(&galley)?
    } else {
        block_cell(painter, font)?
    };
    if cell.width() <= 0.0 || cell.height() <= 0.0 {
        return None;
    }
    let scale = rect.size() / cell.size();
    let atlas = painter.fonts(|f| f.font_image_size());
    let inv = vec2(1.0 / atlas[0] as f32, 1.0 / atlas[1] as f32);
    let mut mesh = Mesh::default();
    for row in &galley.rows {
        let base = mesh.vertices.len() as u32;
        mesh.indices
            .extend(row.visuals.mesh.indices.iter().map(|i| i + base));
        for v in &row.visuals.mesh.vertices {
            let at = row.pos.to_vec2() + v.pos.to_vec2() - cell.min.to_vec2();
            mesh.vertices.push(Vertex {
                pos: rect.min + vec2(at.x * scale.x, at.y * scale.y),
                uv: (v.uv.to_vec2() * inv).to_pos2(),
                color: if v.color == Color32::PLACEHOLDER {
                    fg
                } else {
                    v.color
                },
            });
        }
    }
    Some(mesh)
}

/// A glyph centred in its tile, or a fill glyph stretched to the whole tile.
pub fn glyph(painter: &Painter, rect: Rect, glyph: char, fg: Color32, font: &FontId) {
    if fills(glyph)
        && let Some(mesh) = fill_mesh(painter, rect, glyph, fg, font)
    {
        painter.add(Shape::mesh(mesh));
        return;
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        font.clone(),
        fg,
    );
}

#[cfg(test)]
mod tests {
    use eframe::egui::pos2;

    use super::*;

    #[test]
    fn light_is_interpolated_between_tile_centres_and_dark_counts_as_none() {
        let lit = |strength_bp| {
            Some(Lit {
                tint: Rgb(255, 0, 0),
                strength_bp,
            })
        };
        let mut light = Grid::new(3, 2, None);
        light.set(0, 0, lit(400));
        light.set(1, 0, lit(800));
        assert_eq!(strength_at(&light, 0.5, 0.5), 400.0, "at a centre");
        assert_eq!(strength_at(&light, 1.0, 0.5), 600.0, "between two");
        assert_eq!(
            strength_at(&light, 1.0, 1.0),
            300.0,
            "a corner averages four"
        );
        assert_eq!(strength_at(&light, 2.5, 1.5), 0.0, "dark");
    }

    /// Mid-scroll the view is pushed by up to a tile (`fx::Effects::view_lag`):
    /// the margined view, pushed as far, still paints every pixel of the
    /// plain one, near the zone's edges and in its middle.
    #[test]
    fn mid_scroll_the_margin_leaves_no_cell_of_the_view_unpainted() {
        let plain = Layout::new(Rect::from_min_size(pos2(5.0, 7.0), TILE * 12.5));
        let view = (plain.width, plain.height);
        for zone in [8, 13, 14, 30] {
            for focus in 0..zone {
                for step in [-1, 1] {
                    let follow =
                        |at: i32, view: (i32, i32)| Camera::follow((at, at), (zone, zone), view);
                    let (start, here) = (follow(focus - step, view), follow(focus, view));
                    let wide = plain.margin(here, follow(focus, (view.0 + 2, view.1 + 2)));
                    for along in [0.0, 0.25, 0.5, 0.75, 1.0] {
                        let eased =
                            start.origin.0 as f32 + (here.origin.0 - start.origin.0) as f32 * along;
                        let lag = (here.origin.0 as f32 - eased) * TILE.x;
                        let drawn = wide.shifted(vec2(lag, lag * TILE.y / TILE.x)).rect();
                        assert!(
                            drawn.expand(0.01).contains_rect(plain.rect()),
                            "zone {zone}, focus {focus}, step {step}, {along}: {drawn:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_wall_between_two_lit_tiles_does_not_glow_from_behind() {
        let lit = Lit {
            tint: Rgb(255, 150, 50),
            strength_bp: 4_000,
        };
        let mut light = Grid::new(3, 1, None);
        light.set(0, 0, Some(lit));
        light.set(2, 0, Some(lit));
        let panel = Rect::from_min_size(pos2(0.0, 0.0), vec2(TILE.x * 3.0, TILE.y));
        let layout = Layout::new(panel);
        let mut mesh = Mesh::default();
        for x in [0, 2] {
            let rect = layout.tile_rect((x, 0));
            add_lit_tile(&mut mesh, rect, &light, (x, 0), Rgb(0, 0, 0), lit);
        }
        let wall = layout.tile_rect((1, 0));
        assert!(!mesh.vertices.is_empty());
        assert!(
            mesh.vertices
                .iter()
                .all(|v| v.pos.x <= wall.min.x || v.pos.x >= wall.max.x),
            "no vertex inside the unlit tile"
        );
    }

    /// The bounding box of `ch`'s mesh drawn in a tile at `(10, 20)`, or `None`
    /// when `ch` is not a fill glyph and `glyph` draws it as text.
    fn drawn_bounds(chars: &[char]) -> Vec<Option<Rect>> {
        use std::{cell::RefCell, rc::Rc};
        let tile = Rect::from_min_size(pos2(10.0, 20.0), TILE);
        let out = Rc::new(RefCell::new(Vec::new()));
        let sink = out.clone();
        let chars = chars.to_vec();
        let mut fonts_installed = false;
        let mut harness = egui_kittest::Harness::builder()
            .with_size(vec2(100.0, 100.0))
            .build_ui(move |ui| {
                if !fonts_installed {
                    crate::theme::apply(ui.ctx());
                    fonts_installed = true;
                    ui.ctx().request_repaint();
                    return;
                }
                let painter = ui.painter().clone();
                let font = map_font();
                *sink.borrow_mut() = chars
                    .iter()
                    .map(|&ch| {
                        let mesh = fills(ch)
                            .then(|| fill_mesh(&painter, tile, ch, Color32::WHITE, &font))
                            .flatten()?;
                        Some(Rect::from_points(
                            &mesh.vertices.iter().map(|v| v.pos).collect::<Vec<_>>(),
                        ))
                    })
                    .collect();
            });
        harness.run();
        out.take()
    }

    #[test]
    fn fill_glyphs_are_stretched_to_their_tile_and_others_are_not() {
        let tile = Rect::from_min_size(pos2(10.0, 20.0), TILE);
        let chars = ['█', '◢', '◣', '◤', '◥', '═', '║', '.', '#'];
        let bounds = drawn_bounds(&chars);
        for (ch, rect) in chars.iter().zip(&bounds).take(5) {
            let rect = rect.unwrap_or_else(|| panic!("{ch} has no mesh"));
            for (a, b) in [
                (rect.min.x, tile.min.x),
                (rect.min.y, tile.min.y),
                (rect.max.x, tile.max.x),
                (rect.max.y, tile.max.y),
            ] {
                assert!((a - b).abs() <= 0.5, "{ch}: {rect:?} is not {tile:?}");
            }
        }
        let line = bounds[5].expect("═ has a mesh");
        assert!(line.min.x <= tile.min.x + 0.5 && line.max.x >= tile.max.x - 0.5);
        assert!(line.height() < TILE.y / 3.0, "═ is a line: {line:?}");
        let upright = bounds[6].expect("║ has a mesh");
        assert!(upright.min.y <= tile.min.y + 0.5 && upright.max.y >= tile.max.y - 0.5);
        assert!(!fills('.') && !fills('#'));
        assert_eq!((bounds[7], bounds[8]), (None, None));
    }

    #[test]
    fn a_sprite_keeps_its_shape_in_a_square_tile() {
        let tile = Rect::from_min_size(pos2(0.0, 0.0), vec2(18.0, 18.0));
        let tall = fit(tile, 0.5);
        assert_eq!(tall.size(), vec2(9.0, 18.0));
        assert_eq!(tall.center(), tile.center());
        assert_eq!(fit(tile, 2.0).size(), vec2(18.0, 9.0));
    }

    #[test]
    fn whole_tiles_fit_and_never_none() {
        assert_eq!(viewport_tiles(vec2(TILE.x * 10.5, TILE.y * 3.9)), (10, 3));
        assert_eq!(viewport_tiles(vec2(1.0, 1.0)), (1, 1));
    }

    #[test]
    fn pixels_and_tiles_agree_both_ways() {
        let panel = Rect::from_min_size(pos2(100.0, 50.0), vec2(TILE.x * 4.0, TILE.y * 2.0));
        let layout = Layout::new(panel);
        assert_eq!((layout.width, layout.height), (4, 2));
        let rect = layout.tile_rect((3, 1));
        assert_eq!(rect.min, pos2(100.0 + TILE.x * 3.0, 50.0 + TILE.y));
        assert_eq!(layout.tile_at(rect.center()), Some((3, 1)));
        assert_eq!(layout.tile_at(pos2(99.0, 60.0)), None);
    }
}
