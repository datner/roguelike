//! Draws the title menu (`front::menu`): the title as lettering in a ruled box with the menu under it and, below, one visitor in a small pool of light; the other screens (new game and its origin, load, save management) in the same box, titled.

use eframe::egui::{self, Align2, Frame, Painter, Pos2, Rect, vec2};
use front::menu::{Body, Menu, Row};
use game::{Cell, Flicker, Grid, Lit, Rgb};

use crate::map_view::{self, Layout, TILE};
use crate::theme::CELL;
use crate::theme::{self, BG, BRIGHT, DIM, FG, boxed, title};

/// 56 text cells.
const WIDTH: f32 = 56.0 * CELL.x;

/// "THOSE WHO CAME" in double-line box characters (figlet "Calvin S"), the
/// letterforms of docs/look/scenes/title.scene.
const LETTERING: [&str; 3] = [
    "╔╦╗╦ ╦╔═╗╔═╗╔═╗   ╦ ╦╦ ╦╔═╗   ╔═╗╔═╗╔╦╗╔═╗",
    " ║ ╠═╣║ ║╚═╗║╣    ║║║╠═╣║ ║   ║  ╠═╣║║║║╣ ",
    " ╩ ╩ ╩╚═╝╚═╝╚═╝   ╚╩╝╩ ╩╚═╝   ╚═╝╩ ╩╩ ╩╚═╝",
];

/// The pool of light: tiles across and down, where the visitor stands in it,
/// how far it reaches and how strong it is at the visitor's feet, in basis
/// points (the title scene's `light`).
const POOL: (i32, i32) = (22, 13);
const VISITOR: (i32, i32) = (11, 6);
const REACH: f32 = 5.0;
const STRENGTH_BP: f32 = 2600.0;
/// The held light's colour in the Stillness (`data/phases.ron`), the phase a
/// world starts in; the title is not in any world, so it is set here.
const LIGHT: Rgb = Rgb(255, 190, 120);

/// `seconds` is the frame clock: the light flickers on it, as in the game.
pub fn draw(ui: &mut egui::Ui, menu: &Menu, seconds: f32) {
    let view = menu.view();
    let main = matches!(view.body, Body::List(_)) && view.title == "Those Who Came";
    let shown = egui::Window::new("menu")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .frame(Frame::new().fill(BG))
        .anchor(Align2::CENTER_TOP, vec2(0.0, 2.0 * CELL.y))
        .fixed_size([WIDTH, 0.0])
        .show(ui.ctx(), |ui| {
            let contents = |ui: &mut egui::Ui| {
                match view.body {
                    Body::List(rows) => draw_rows(ui, rows),
                    Body::Choice { rows, details } => {
                        draw_rows(ui, rows);
                        for line in details {
                            ui.label(theme::line(&line, FG));
                        }
                    }
                    Body::Text(lines) => {
                        for line in lines {
                            ui.label(theme::line(&line, FG));
                        }
                    }
                    Body::Field { prompt, text } => {
                        ui.label(theme::line(&prompt, FG));
                        ui.label(theme::line(&format!("> {text}_"), FG));
                    }
                }
                if let Some(message) = view.message {
                    ui.add_space(CELL.y);
                    ui.label(theme::line(&message, FG));
                }
            };
            if main {
                theme::page(ui, Some(view.hint), |ui| {
                    theme::lettering(ui, &LETTERING, BRIGHT);
                    ui.add_space(CELL.y);
                    theme::divider(ui);
                    ui.add_space(CELL.y);
                    contents(ui);
                });
            } else {
                boxed(ui, title(view.title), Some(view.hint), contents);
            }
        });
    if let (true, Some(shown)) = (main, shown) {
        let below = shown.response.rect.center_bottom() + vec2(0.0, 8.5 * CELL.y);
        pool(ui.painter(), below, seconds);
    }
}

fn draw_rows(ui: &mut egui::Ui, rows: Vec<Row>) {
    let cells = theme::cells_in(ui.available_width());
    for row in rows {
        let text = format!("  {}", row.text);
        let colour = if row.disabled { DIM } else { FG };
        ui.label(if row.selected {
            // Reverse video runs the width of the box, not the text.
            theme::reversed(&format!("{text:<cells$}"))
        } else {
            theme::line(&text, colour)
        });
    }
}

/// A visitor standing at `visitor` in a small pool of light in the black: the
/// map's own drawing (`map_view::draw`) over a few tiles of ground, lit the
/// way the held light is, flickering on the frame clock.
fn pool(painter: &Painter, visitor: Pos2, seconds: f32) {
    let flicker = Flicker::at(seconds);
    let reach = REACH * flicker.reach;
    let (width, height) = POOL;
    let mut grid = Grid::new(width, height, blank());
    let mut light: Grid<Option<Lit>> = Grid::new(width, height, None);
    let ground = Rgb(110, 110, 110);
    for y in 0..height {
        for x in 0..width {
            let (dx, dy) = ((x - VISITOR.0) as f32, (y - VISITOR.1) as f32);
            let dist_sq = dx * dx + dy * dy;
            if dist_sq > reach * reach {
                continue;
            }
            let fade = game::fade(dist_sq, reach);
            let glyph = match (x, y) {
                VISITOR => '☺',
                (13, 4) | (14, 4) | (7, 9) => '"',
                // Every other tile of ground, as the mock's pool has it.
                (x, y) if (x + y) % 2 == 0 && dx.abs() + dy.abs() > 0.0 => '.',
                _ => ' ',
            };
            let shade = 0.35 + 0.65 * fade;
            let fg = if (x, y) == VISITOR {
                Rgb(230, 230, 230)
            } else {
                Rgb(
                    (f32::from(ground.0) * shade) as u8,
                    (f32::from(ground.1) * shade) as u8,
                    (f32::from(ground.2) * shade) as u8,
                )
            };
            grid.set(
                x,
                y,
                Cell {
                    glyph,
                    fg,
                    bg: Rgb(0, 0, 0),
                    sprite: None,
                },
            );
            light.set(
                x,
                y,
                Some(Lit {
                    tint: LIGHT,
                    strength_bp: game::strength_bp(fade, STRENGTH_BP * flicker.strength),
                }),
            );
        }
    }
    let size = vec2(width as f32 * TILE.x, height as f32 * TILE.y);
    let origin = visitor
        - vec2(
            (VISITOR.0 as f32 + 0.5) * TILE.x,
            (VISITOR.1 as f32 + 0.5) * TILE.y,
        );
    let layout = Layout::new(Rect::from_min_size(origin, size));
    map_view::draw(painter, &layout, &grid, &light, None, &[]);
}

/// A tile with nothing on it.
fn blank() -> Cell {
    Cell {
        glyph: ' ',
        fg: Rgb(0, 0, 0),
        bg: Rgb(0, 0, 0),
        sprite: None,
    }
}
