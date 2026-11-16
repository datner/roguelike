//! Mock shots (docs/plans/look.md): the look drawn from hand-written scenes in `docs/look/scenes/`, before the game can make it. A room scene is an ASCII map, a legend, a held light and a palette, drawn through `map_view::draw`; a page scene is rows of text on the text grid with colour tags, drawn like the panels draw text; a strip is one room at several flickers. The palette is a grade that lives here only until `game` has one (slice 2 of the plan). `scripts/mocks.sh` renders them to `docs/look/<scene>.png`.
//!
//! Scene files are lines of `key value...`; `//` starts a comment line; `include FILE` pastes a file of the same directory; `map` ... `end` holds the map rows verbatim; `text COL ROW` ... `end` holds rows of a page placed at that text cell. A `.base` file is a part another scene includes or draws (`map NAME col row` in a page draws room scene `NAME.scene`, or `NAME.base` when there is none).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Color32, FontId, Painter, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use game::{Cell, Grid, Lit, Rgb};
use image::RgbaImage;

use crate::map_view::{self, Layout, TILE};
use crate::theme;

type Colour = [f32; 3];

fn scenes_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/look/scenes")
}

fn rgb(text: &str) -> Colour {
    let parts: Vec<f32> = text
        .split(',')
        .map(|part| {
            part.trim()
                .parse()
                .unwrap_or_else(|_| panic!("colour {text:?}"))
        })
        .collect();
    assert_eq!(parts.len(), 3, "colour {text:?}");
    [parts[0], parts[1], parts[2]]
}

fn point(text: &str) -> (i32, i32) {
    let (x, y) = text
        .split_once(',')
        .unwrap_or_else(|| panic!("point {text:?}"));
    (x.parse().expect("x"), y.parse().expect("y"))
}

fn byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

fn to_rgb(c: Colour) -> Rgb {
    Rgb(byte(c[0]), byte(c[1]), byte(c[2]))
}

fn luma(c: Colour) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn mix(a: Colour, b: Colour, t: f32) -> Colour {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// The file's lines with `include`s pasted in, comments and blanks kept out
/// (blank lines inside a `map` stay: a row may be empty).
fn read_lines(name: &str) -> Vec<String> {
    let path = scenes_dir().join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{path:?}: {err}"));
    let mut lines = Vec::new();
    let mut in_map = false;
    let mut in_text = false;
    for line in text.lines() {
        if in_map || in_text {
            lines.push(line.to_string());
            in_map = in_map && line != "end";
            in_text = in_text && line != "end";
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        if let Some(file) = trimmed.strip_prefix("include ") {
            lines.extend(read_lines(file.trim()));
            continue;
        }
        in_map = trimmed == "map";
        in_text = trimmed.starts_with("text ");
        lines.push(line.to_string());
    }
    lines
}

/// The palette: a grade over the game's colours, the colour of the held
/// light, and the dark. What slice 2 puts in `data/phases.ron`.
#[derive(Debug, Clone)]
struct Palette {
    /// How much of its colour a thing keeps (1 = all).
    sat: f32,
    /// What the rest leans to.
    tone: Colour,
    /// The colour of the held light.
    light: Colour,
    /// The held light at the deep end of its flicker, and at the pale end.
    light_deep: Colour,
    light_pale: Colour,
    /// The colour of the dark.
    dark: Colour,
    /// How much of a glyph's colour remembered ground keeps.
    remembered: f32,
    /// How much of its colour a lit glyph keeps at the rim of the light.
    dim: f32,
    /// How much brighter the world is drawn than the grade gives (1 = as is).
    gain: f32,
    /// How far the world's tones are pulled toward the middle (1 = not).
    contrast: f32,
    blood: Colour,
    intent: Colour,
}

impl Palette {
    fn load(name: &str) -> Self {
        let mut palette = Palette {
            sat: 1.0,
            tone: [255.0; 3],
            light: [255.0, 190.0, 120.0],
            light_deep: [255.0, 190.0, 120.0],
            light_pale: [255.0, 190.0, 120.0],
            dark: [0.0; 3],
            remembered: 0.4,
            dim: 0.45,
            gain: 1.0,
            contrast: 1.0,
            blood: [120.0, 34.0, 30.0],
            intent: [70.0, 50.0, 10.0],
        };
        for line in read_lines(&format!("{name}.palette")) {
            let (key, value) = line.split_once(' ').unwrap_or((&line, ""));
            match key {
                "sat" => palette.sat = value.parse().expect("sat"),
                "tone" => palette.tone = rgb(value),
                "light" => palette.light = rgb(value),
                "light_deep" => palette.light_deep = rgb(value),
                "light_pale" => palette.light_pale = rgb(value),
                "dark" => palette.dark = rgb(value),
                "remembered" => palette.remembered = value.parse().expect("remembered"),
                "dim" => palette.dim = value.parse().expect("dim"),
                "gain" => palette.gain = value.parse().expect("gain"),
                "contrast" => palette.contrast = value.parse().expect("contrast"),
                "blood" => palette.blood = rgb(value),
                "intent" => palette.intent = rgb(value),
                _ => panic!("palette key {key:?}"),
            }
        }
        palette
    }

    /// The grade: keep `sat` of the colour, lean the rest to `tone`, pull
    /// the tones toward the middle by `contrast`, lift black to `dark`.
    /// A world colour: the grade, then lifted by `gain` so the ground and the
    /// walls read against the black.
    fn world(&self, c: Colour) -> Colour {
        self.grade(c).map(|v| (v * self.gain).min(255.0))
    }

    fn grade(&self, c: Colour) -> Colour {
        let lum = luma(c);
        let tone_lum = luma(self.tone).max(1.0);
        [0, 1, 2].map(|i| {
            let grey = self.tone[i] * lum / tone_lum;
            let v = grey + (c[i] - grey) * self.sat;
            let v = (70.0 + (v - 70.0) * self.contrast).clamp(0.0, 255.0);
            self.dark[i] + v * (255.0 - self.dark[i]) / 255.0
        })
    }
}

struct Entry {
    glyph: char,
    fg: Colour,
    bg: Colour,
    opaque: bool,
    /// Ground the light does not light (a chasm): black behind its glyph.
    void: bool,
    /// The ground a creature stands on.
    on: Option<char>,
}

struct Room {
    palette: Palette,
    size: (i32, i32),
    at: (i32, i32),
    legend: BTreeMap<char, Entry>,
    rows: Vec<Vec<char>>,
    /// Light position, reach in tiles and strength in basis points.
    light: (i32, i32, f32, f32),
    trail: Vec<(i32, i32)>,
    intent: Vec<(i32, i32)>,
    struck: Vec<(i32, i32)>,
    blood: Vec<(i32, i32)>,
    /// One frame of the flicker: scales on the light's reach and strength,
    /// and its warmth from -1 (the deep amber) to 1 (the pale one).
    flicker: (f32, f32, f32),
}

impl Room {
    fn load(name: &str) -> Self {
        Self::from_file(&format!("{name}.scene"))
    }

    /// A room to draw inside a page: a scene, or a `.base` that is no shot of
    /// its own.
    fn part(name: &str) -> Self {
        let scene = format!("{name}.scene");
        if scenes_dir().join(&scene).exists() {
            Self::from_file(&scene)
        } else {
            Self::from_file(&format!("{name}.base"))
        }
    }

    fn from_file(file: &str) -> Self {
        let lines = read_lines(file);
        let mut room = Room {
            palette: Palette::load("ash"),
            size: (0, 0),
            at: (0, 0),
            legend: BTreeMap::new(),
            rows: Vec::new(),
            light: (0, 0, 0.0, 0.0),
            trail: Vec::new(),
            intent: Vec::new(),
            struck: Vec::new(),
            blood: Vec::new(),
            flicker: (1.0, 1.0, 0.0),
        };
        let mut lines = lines.into_iter();
        while let Some(line) = lines.next() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let points = |words: &[&str]| words.iter().map(|word| point(word)).collect();
            match words.as_slice() {
                ["kind", "room"] => {}
                ["palette", name] => room.palette = Palette::load(name),
                ["size", w, h] => room.size = (w.parse().expect("w"), h.parse().expect("h")),
                ["at", x, y] => room.at = (x.parse().expect("x"), y.parse().expect("y")),
                ["light", x, y, reach, bp] => {
                    room.light = (
                        x.parse().expect("x"),
                        y.parse().expect("y"),
                        reach.parse().expect("reach"),
                        bp.parse().expect("bp"),
                    );
                }
                ["trail", rest @ ..] => room.trail = points(rest),
                ["intent", rest @ ..] => room.intent = points(rest),
                ["struck", rest @ ..] => room.struck = points(rest),
                ["blood", rest @ ..] => room.blood = points(rest),
                ["legend", key, glyph, fg, bg, flags @ ..] => {
                    let entry = Entry {
                        glyph: glyph.chars().next().expect("glyph"),
                        fg: rgb(fg),
                        bg: rgb(bg),
                        opaque: flags.contains(&"opaque"),
                        void: flags.contains(&"void"),
                        on: flags
                            .iter()
                            .find_map(|flag| flag.strip_prefix("on="))
                            .and_then(|on| on.chars().next()),
                    };
                    room.legend.insert(key.chars().next().expect("key"), entry);
                }
                ["map"] => {
                    for row in lines.by_ref() {
                        if row == "end" {
                            break;
                        }
                        room.rows.push(row.chars().collect());
                    }
                }
                _ => panic!("room scene {file}: unknown line {line:?}"),
            }
        }
        room
    }

    fn tile(&self, x: i32, y: i32) -> char {
        let (mx, my) = (x - self.at.0, y - self.at.1);
        usize::try_from(my)
            .ok()
            .and_then(|my| self.rows.get(my))
            .and_then(|row| usize::try_from(mx).ok().and_then(|mx| row.get(mx)))
            .copied()
            .unwrap_or(' ')
    }

    fn opaque(&self, x: i32, y: i32) -> bool {
        self.legend.get(&self.tile(x, y)).is_some_and(|e| e.opaque)
    }

    /// Whether `to` can be seen from `from`: no opaque tile strictly between.
    fn sees(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let steps = dx.abs().max(dy.abs());
        (1..steps).all(|k| {
            let at = |d: i32, d0: i32| d0 + (d as f32 * k as f32 / steps as f32).round() as i32;
            !self.opaque(at(dx, from.0), at(dy, from.1))
        })
    }

    /// The room as the game hands a frontend: cells and the light on each.
    fn layers(&self) -> (Grid<Cell>, Grid<Option<Lit>>) {
        let palette = &self.palette;
        let (w, h) = self.size;
        let blank = Cell {
            glyph: ' ',
            fg: Rgb(0, 0, 0),
            bg: to_rgb(palette.dark),
            sprite: None,
        };
        let mut cells = Grid::new(w, h, blank);
        let mut light = Grid::new(w, h, None);
        let (lx, ly, reach, bp) = self.light;
        let (lx, ly) = (lx + self.at.0, ly + self.at.1);
        let reach = reach * self.flicker.0;
        let bp = bp * self.flicker.1;
        let warmth = self.flicker.2;
        let light_colour = if warmth < 0.0 {
            mix(palette.light, palette.light_deep, -warmth)
        } else {
            mix(palette.light, palette.light_pale, warmth)
        };
        // A void's rim: the tiles of a chasm beside ground, where the light
        // catches; the rest of it is black and glyphless, so it reads as a
        // drop and not as unlit floor.
        let rim = |x: i32, y: i32| {
            [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                self.legend
                    .get(&self.tile(x + dx, y + dy))
                    .is_some_and(|e| !e.void && !e.opaque)
            })
        };
        // Unlike `light::lit_by` (reach + 1), the strength is nil at the edge,
        // so the pool ends without a step.
        let reach_sq = reach * reach;
        let on = |list: &[(i32, i32)], x: i32, y: i32| {
            list.iter()
                .any(|&(px, py)| (px + self.at.0, py + self.at.1) == (x, y))
        };
        for y in 0..h {
            for x in 0..w {
                let Some(entry) = self.legend.get(&self.tile(x, y)) else {
                    continue;
                };
                let ground = entry.on.and_then(|ch| self.legend.get(&ch));
                // Black ground is the dark itself, never a graded grey.
                let bg = ground.map_or(entry.bg, |g| g.bg);
                let bg = if bg == [0.0; 3] {
                    palette.dark
                } else {
                    palette.world(bg)
                };
                let fg = palette.world(entry.fg);
                let (dx, dy) = ((x - lx) as f32, (y - ly) as f32);
                let dist_sq = dx * dx + dy * dy;
                let lit = dist_sq <= reach * reach && self.sees((lx, ly), (x, y));
                let remembered = !lit
                    && self.trail.iter().any(|&(tx, ty)| {
                        let (tx, ty) = (tx + self.at.0, ty + self.at.1);
                        let (ex, ey) = ((x - tx) as f32, (y - ty) as f32);
                        ex * ex + ey * ey <= 49.0 && self.sees((tx, ty), (x, y))
                    });
                if !lit && !remembered {
                    continue;
                }
                let edge = entry.void && rim(x, y);
                let mut cell = Cell {
                    glyph: if entry.void && !edge {
                        ' '
                    } else {
                        entry.glyph
                    },
                    fg: to_rgb(fg),
                    bg: to_rgb(bg),
                    sprite: None,
                };
                if lit {
                    let fade = (reach_sq - dist_sq).max(0.0) / reach_sq;
                    // A creature stands out of the falloff; ground and rock
                    // dim with it.
                    let dim = if entry.on.is_some() {
                        1.0
                    } else {
                        palette.dim + (1.0 - palette.dim) * fade
                    };
                    cell.fg = to_rgb(mix([0.0; 3], fg, dim));
                    // The light does not reach down into a void, only to its
                    // rim.
                    if !entry.void || edge {
                        light.set(
                            x,
                            y,
                            Some(Lit {
                                tint: to_rgb(light_colour),
                                strength_bp: (bp * fade.powf(1.5)) as u32,
                            }),
                        );
                    }
                    // The game speaking and what happened here, laid on after
                    // the grade, so they keep their colour.
                    if on(&self.intent, x, y) {
                        cell.bg = to_rgb(palette.intent);
                    }
                    if on(&self.blood, x, y) && entry.on.is_none() {
                        cell.fg = to_rgb(mix(palette.blood, [255.0; 3], 0.2));
                        cell.bg = to_rgb(mix([0.0; 3], palette.blood, 0.25));
                        cell.glyph = '.';
                    }
                    if on(&self.struck, x, y) {
                        cell.bg = to_rgb(mix(fg, [255.0; 3], 0.25));
                        cell.fg = Rgb(0, 0, 0);
                    }
                } else {
                    cell.fg = to_rgb(mix(palette.dark, fg, palette.remembered));
                    cell.bg = to_rgb(palette.dark);
                }
                cells.set(x, y, cell);
            }
        }
        (cells, light)
    }

    fn pixels(&self) -> egui::Vec2 {
        vec2(self.size.0 as f32 * TILE.x, self.size.1 as f32 * TILE.y)
    }

    fn paint(&self, painter: &Painter, origin: Pos2) {
        let rect = Rect::from_min_size(origin, self.pixels());
        let (cells, light) = self.layers();
        painter.rect_filled(rect, 0.0, to_color(self.palette.dark));
        map_view::draw(painter, &Layout::new(rect), &cells, &light, None);
    }
}

/// A page of text rows on the text grid, with colour tags: `{b}` bright,
/// `{d}` dim, `{a}` the held light's colour, `{o}` the intent ochre, `{r}`
/// blood, `{R}` reverse video, `{/}` back to plain.
struct Page {
    palette: Palette,
    size: (usize, usize),
    /// A room scene drawn at a text cell: its name, column and row.
    maps: Vec<(String, f32, f32)>,
    /// Blocks of rows with the text cell of their top-left corner.
    blocks: Vec<Block>,
}

struct Block {
    col: usize,
    row: usize,
    rows: Vec<String>,
}

impl Page {
    fn load(name: &str) -> Self {
        let mut page = Page {
            palette: Palette::load("ash"),
            size: (0, 0),
            maps: Vec::new(),
            blocks: Vec::new(),
        };
        let mut lines = read_lines(&format!("{name}.scene")).into_iter();
        while let Some(line) = lines.next() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["kind", "page"] => {}
                ["palette", name] => page.palette = Palette::load(name),
                ["size", w, h] => page.size = (w.parse().expect("w"), h.parse().expect("h")),
                ["map", scene, col, row] => page.maps.push((
                    (*scene).to_string(),
                    col.parse().expect("col"),
                    row.parse().expect("row"),
                )),
                ["text", col, row] => page.blocks.push(Block {
                    col: col.parse().expect("col"),
                    row: row.parse().expect("row"),
                    rows: lines.by_ref().take_while(|row| row != "end").collect(),
                }),
                _ => panic!("page scene {name}: unknown line {line:?}"),
            }
        }
        page
    }

    fn pixels(&self) -> egui::Vec2 {
        vec2(
            self.size.0 as f32 * theme::CELL.x,
            self.size.1 as f32 * theme::CELL.y,
        )
    }

    /// The row's characters, each with its colour and whether it is reversed.
    fn cells(&self, row: &str) -> Vec<(char, Color32, bool)> {
        let palette = &self.palette;
        let grey = |level: f32| to_color(palette.grade([level; 3]));
        let (plain, dim, bright) = (grey(204.0), grey(120.0), grey(255.0));
        let mut cells = Vec::new();
        let (mut colour, mut reverse) = (plain, false);
        for (k, piece) in row.split('{').enumerate() {
            let text = if k == 0 {
                piece
            } else {
                let (tag, text) = piece.split_once('}').expect("a tag closes");
                reverse = tag == "R";
                colour = match tag {
                    "b" => bright,
                    "d" => dim,
                    "a" => to_color(palette.light),
                    "o" => to_color(mix(palette.intent, [255.0; 3], 0.6)),
                    "r" => to_color(mix(palette.blood, [255.0; 3], 0.25)),
                    _ => plain,
                };
                text
            };
            cells.extend(text.chars().map(|ch| (ch, colour, reverse)));
        }
        cells
    }

    /// A row: text in runs, as the panels lay it out, and each box character
    /// alone on its cell, a little larger so the rules meet between rows
    /// (the font's box glyphs are 1.16 em tall; a row is 20 px).
    fn paint_row(&self, painter: &Painter, (col0, row0): (usize, usize), row: &str) {
        let y = row0 as f32 * theme::CELL.y;
        let plain = to_color(self.palette.grade([204.0; 3]));
        let cells = self.cells(row);
        let is_box = |ch: char| ('\u{2500}'..='\u{257f}').contains(&ch);
        let mut col = 0;
        while col < cells.len() {
            let x = (col0 + col) as f32 * theme::CELL.x;
            let (ch, colour, _) = cells[col];
            if is_box(ch) {
                let font = FontId::monospace(theme::CELL.y / 1.16);
                let galley = painter.layout_no_wrap(ch.to_string(), font, colour);
                let at = pos2(x + (theme::CELL.x - galley.size().x) / 2.0, y);
                painter.galley(at, galley, colour);
                col += 1;
                continue;
            }
            let end = cells[col..]
                .iter()
                .position(|&(ch, ..)| is_box(ch))
                .map_or(cells.len(), |len| col + len);
            let mut job = LayoutJob::default();
            for &(ch, colour, reverse) in &cells[col..end] {
                let text = ch.to_string();
                if reverse {
                    let format = TextFormat {
                        line_height: Some(theme::CELL.y),
                        background: plain,
                        ..TextFormat::simple(FontId::monospace(theme::TEXT), Color32::BLACK)
                    };
                    job.append(&text, 0.0, format);
                } else {
                    theme::append(&mut job, &text, colour);
                }
            }
            painter.galley(pos2(x, y), painter.layout_job(job), Color32::WHITE);
            col = end;
        }
    }

    fn paint(&self, painter: &Painter) {
        painter.rect_filled(
            Rect::from_min_size(Pos2::ZERO, self.pixels()),
            0.0,
            to_color(self.palette.dark),
        );
        for (scene, col, row) in &self.maps {
            let origin = pos2(col * theme::CELL.x, row * theme::CELL.y);
            Room::part(scene).paint(painter, origin);
        }
        for block in &self.blocks {
            for (k, row) in block.rows.iter().enumerate() {
                self.paint_row(painter, (block.col, block.row + k), row);
            }
        }
    }
}

fn to_color(c: Colour) -> Color32 {
    map_view::color(to_rgb(c))
}

/// One painted frame in a headless window, as a PNG's pixels. The fonts
/// apply from the second frame, as in `testing::harness`.
fn render(size: egui::Vec2, paint: impl Fn(&Painter)) -> RgbaImage {
    let mut fonts_installed = false;
    let mut harness = Harness::builder().with_size(size).build_ui(move |ui| {
        if !fonts_installed {
            theme::apply(ui.ctx());
            fonts_installed = true;
            ui.ctx().request_repaint();
            return;
        }
        let mut painter = ui.painter().clone();
        painter.set_clip_rect(Rect::EVERYTHING);
        paint(&painter);
    });
    harness.run();
    harness.render().expect("a render")
}

fn crop(image: &RgbaImage, (x, y, w, h): (u32, u32, u32, u32)) -> RgbaImage {
    image::imageops::crop_imm(image, x, y, w, h).to_image()
}

/// The strip: the room at each flicker, cropped round the held light.
fn strip(name: &str) -> RgbaImage {
    let mut of = String::new();
    let mut around = (300, 200);
    // How many pixels above the light the crop is centred.
    let mut up = 0.0;
    let mut frames = Vec::new();
    for line in read_lines(&format!("{name}.scene")) {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["kind", "strip"] => {}
            ["of", scene] => of = (*scene).to_string(),
            ["crop", w, h, lift] => {
                around = (w.parse().expect("w"), h.parse().expect("h"));
                up = lift.parse().expect("lift");
            }
            ["frame", reach, strength, warmth] => frames.push((
                reach.parse().expect("reach"),
                strength.parse().expect("strength"),
                warmth.parse().expect("warmth"),
            )),
            _ => panic!("strip scene {name}: unknown line {line:?}"),
        }
    }
    let images: Vec<RgbaImage> = frames
        .into_iter()
        .map(|flicker| {
            let mut room = Room::load(&of);
            room.flicker = flicker;
            let image = render(room.pixels(), |painter| room.paint(painter, Pos2::ZERO));
            let (lx, ly, ..) = room.light;
            let centre = (
                (lx + room.at.0) as f32 * TILE.x + TILE.x / 2.0,
                (ly + room.at.1) as f32 * TILE.y + TILE.y / 2.0,
            );
            let x = (centre.0 - around.0 as f32 / 2.0).max(0.0) as u32;
            let y = (centre.1 - up - around.1 as f32 / 2.0).max(0.0) as u32;
            crop(&image, (x, y, around.0, around.1))
        })
        .collect();
    const GAP: u32 = 2;
    let (w, h) = images.first().map_or((0, 0), RgbaImage::dimensions);
    let count = u32::try_from(images.len()).expect("a few frames");
    let mut sheet = RgbaImage::from_pixel(
        count * w + count.saturating_sub(1) * GAP,
        h,
        image::Rgba([60, 60, 60, 255]),
    );
    for (k, image) in (0..).zip(&images) {
        image::imageops::replace(&mut sheet, image, i64::from(k * (w + GAP)), 0);
    }
    sheet
}

fn kind(name: &str) -> String {
    read_lines(&format!("{name}.scene"))
        .iter()
        .find_map(|line| line.strip_prefix("kind ").map(str::to_string))
        .unwrap_or_else(|| panic!("scene {name} has no kind"))
}

fn scene_image(name: &str) -> RgbaImage {
    match kind(name).as_str() {
        "room" => {
            let room = Room::load(name);
            render(room.pixels(), |painter| room.paint(painter, Pos2::ZERO))
        }
        "page" => {
            let page = Page::load(name);
            render(page.pixels(), |painter| page.paint(painter))
        }
        "strip" => strip(name),
        other => panic!("scene {name}: kind {other:?}"),
    }
}

/// Every scene's name, in order.
fn scene_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(scenes_dir())
        .expect("the scenes directory")
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".scene").map(str::to_string)
        })
        .collect();
    names.sort();
    names
}

/// Renders the scenes `GUI_MOCK_SCENES` names (comma-separated; all by
/// default) into `GUI_MOCKS`. Needs a GPU, so it only runs when asked.
#[test]
#[ignore = "needs a GPU; run through scripts/mocks.sh"]
fn mocks() {
    let dir = PathBuf::from(std::env::var("GUI_MOCKS").expect("GUI_MOCKS=<dir>"));
    std::fs::create_dir_all(&dir).expect("the output directory");
    let chosen = match std::env::var("GUI_MOCK_SCENES") {
        Ok(names) if !names.is_empty() => names.split(',').map(str::to_string).collect(),
        _ => scene_names(),
    };
    for name in chosen {
        scene_image(&name)
            .save(dir.join(format!("{name}.png")))
            .expect("a PNG");
    }
}

#[test]
fn every_scene_reads() {
    let names = scene_names();
    assert!(!names.is_empty());
    for name in names {
        match kind(&name).as_str() {
            "room" => {
                let (cells, light) = Room::load(&name).layers();
                let lit = (0..cells.height)
                    .flat_map(|y| (0..cells.width).map(move |x| (x, y)))
                    .filter(|&(x, y)| light.get(x, y).copied().flatten().is_some())
                    .count();
                assert!(lit > 0, "{name} has light");
            }
            "page" => {
                let page = Page::load(&name);
                for row in page.blocks.iter().flat_map(|block| &block.rows) {
                    assert!(row.chars().count() < 400, "{name}: a row");
                    page.cells(row);
                }
            }
            "strip" => {}
            other => panic!("{name}: kind {other:?}"),
        }
    }
}

#[test]
fn the_grade_keeps_what_the_palette_says() {
    let palette = Palette {
        sat: 0.0,
        tone: [255.0; 3],
        light: [255.0; 3],
        light_deep: [255.0; 3],
        light_pale: [255.0; 3],
        dark: [0.0; 3],
        remembered: 0.4,
        dim: 0.45,
        gain: 1.0,
        contrast: 1.0,
        blood: [0.0; 3],
        intent: [0.0; 3],
    };
    let [r, g, b] = palette.grade([60.0, 110.0, 200.0]);
    assert!(
        (r - g).abs() < 0.01 && (g - b).abs() < 0.01,
        "no saturation is grey"
    );
    let identity = Palette {
        sat: 1.0,
        ..palette
    };
    assert_eq!(identity.grade([60.0, 110.0, 200.0]), [60.0, 110.0, 200.0]);
}
