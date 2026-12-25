//! A framed box of words typing out over a tile of the map, shared by the camp's scene (his speech) and the notices (an idea's thought, a sign's look). Presentation only; the clock that decides how much is typed is the caller's.

use eframe::egui::{self, Rect, Ui, UiBuilder, pos2, vec2};

use crate::map_view::Layout;
use crate::theme::{self, BG, BRIGHT, CELL, FG};

/// A box's two sides and padding, in cells across and in rows down.
pub const FRAME: usize = 4;

/// A box's size in points round `rows`: as wide as the longest whole row, so
/// it does not grow while the text types.
pub fn sized(rows: &[String]) -> egui::Vec2 {
    let cols = rows.iter().map(|row| row.chars().count()).max();
    vec2(
        (cols.unwrap_or(0) + FRAME) as f32 * CELL.x,
        (rows.len() + FRAME) as f32 * CELL.y,
    )
}

/// The framed box at `rect` with the first `typed` characters of `rows`; the
/// first `bright` rows are drawn bright, as a box's name is.
pub fn typed_box(ui: &mut Ui, rect: Rect, rows: &[String], bright: usize, typed: usize) {
    ui.painter().rect_filled(rect, 0.0, BG);
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        theme::page(ui, None, |ui| {
            let mut left = typed;
            for (at, row) in rows.iter().enumerate() {
                let shown: String = row.chars().take(left).collect();
                left = left.saturating_sub(row.chars().count() + 1);
                // An empty row still takes its line.
                let shown = if shown.is_empty() { " " } else { &shown };
                let colour = if at < bright { BRIGHT } else { FG };
                ui.add(egui::Label::new(theme::line(shown, colour)).selectable(false));
            }
        });
    });
}

/// `rows` typed in a box over the screen tile `over`, with a tail pointing at
/// it: above it with a row for the tail, or below where there is no room
/// above; never off the map's sides. `map` is the map's panel.
pub fn said(
    ui: &mut Ui,
    terrain: Rect,
    layout: &Layout,
    over: (i32, i32),
    rows: &[String],
    bright: usize,
    typed: usize,
) {
    let size = sized(rows);
    let him = layout.tile_rect(over);
    let above = him.min.y - CELL.y - size.y >= terrain.min.y;
    let x = (him.center().x - size.x / 2.0)
        .min(terrain.max.x - size.x)
        .max(terrain.min.x);
    let y = if above {
        him.min.y - CELL.y - size.y
    } else {
        (him.max.y + CELL.y).min(terrain.max.y - size.y)
    };
    typed_box(
        ui,
        Rect::from_min_size(pos2(x, y), size),
        rows,
        bright,
        typed,
    );
    let (tail, y) = if above {
        ('▼', him.min.y - CELL.y)
    } else {
        ('▲', him.max.y)
    };
    let painter = ui.painter().clone();
    theme::rule_glyph(&painter, pos2(him.center().x - CELL.x / 2.0, y), tail, FG);
}
