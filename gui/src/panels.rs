//! The panels around the map: the side column (character sheet, equipment) and the bottom strip (log and status), drawn from `front::text` and `Session::status_row` in the theme's ruled boxes.

use eframe::egui::{self, Color32, Frame, Margin, text::LayoutJob};
use front::session::{Mode, Session};
use front::text::{self, Seg};

use crate::map_view::color;
use crate::theme::CELL;
use crate::theme::{self, BRIGHT, DIM, FG, MARKED, STYLED, boxed, title};

/// Width of the side column: its boxes are 34 cells wide, then a margin of 2.
pub const SIDE_WIDTH: f32 = 36.0 * CELL.x;
/// Log lines shown under the map, newest last.
const LOG_LINES: usize = 5;
/// The log box (a border, a blank row, the lines, a blank row, a border) and
/// the blank row under it.
pub const BOTTOM_HEIGHT: f32 = (LOG_LINES + 5) as f32 * CELL.y;
/// The hairline, the status line and a blank row under it.
pub const STATUS_HEIGHT: f32 = 3.0 * CELL.y;

/// The side column's frame: a blank row above its first box, 2 cells to the
/// window's edge.
pub fn side_frame() -> Frame {
    Frame::new().fill(theme::BG).inner_margin(Margin {
        right: (2.0 * CELL.x) as i8,
        top: CELL.y as i8,
        ..Margin::ZERO
    })
}

/// The log's frame: 2 cells from the window's left edge, 4 from the side
/// column.
pub fn bottom_frame() -> Frame {
    Frame::new().fill(theme::BG).inner_margin(Margin {
        left: (2.0 * CELL.x) as i8,
        right: (4.0 * CELL.x) as i8,
        ..Margin::ZERO
    })
}

/// `front`'s text as one laid-out line: quiet text dim, glyphs in their
/// colour, the rest in `base`.
pub fn job(row: Vec<Seg>, base: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for seg in row {
        match seg {
            Seg::Plain(text) => theme::append(&mut job, &text, base),
            Seg::Quiet(text) => theme::append(&mut job, &text, DIM),
            Seg::Bright(text) => theme::append(&mut job, &text, BRIGHT),
            Seg::Marked(text) => theme::append(&mut job, &text, MARKED),
            Seg::Styled(text) => theme::append(&mut job, &text, STYLED),
            Seg::Glyph(glyph, fg) => theme::append(&mut job, &glyph.to_string(), color(fg)),
        }
    }
    job
}

fn rows(ui: &mut egui::Ui, rows: Vec<Vec<Seg>>) {
    for row in rows {
        ui.label(job(row, FG));
    }
}

pub fn side(ui: &mut egui::Ui, session: &Session) {
    let state = session.state();
    boxed(ui, title("Where"), None, |ui| {
        rows(ui, text::whereabouts(state));
    });
    boxed(ui, title(session.character()), None, |ui| {
        rows(ui, text::character(state));
    });
    let looking = match session.mode() {
        Mode::Look(looking) => Some(text::inspection(state, looking.cursor())),
        _ => None,
    };
    // A box costs its rows, four for its rules and blank rows, and one more
    // under it. The Look box, when open, keeps its own rows: the equipment
    // gives way to it if both cannot fit, and the list of hostiles takes
    // what is left.
    let left = |ui: &egui::Ui| (ui.available_height() / CELL.y).floor() as usize;
    let kept = looking.as_ref().map_or(0, |rows| rows.len() + 5);
    let worn = text::equipment(state);
    if looking.is_none() || left(ui) >= kept + worn.len() + 5 {
        boxed(ui, title("Equipment"), None, |ui| {
            rows(ui, worn);
        });
    }
    // A long row wraps onto a second line, so ask for fewer rows until the
    // lines fit.
    let room = left(ui).saturating_sub(5 + kept);
    let across = theme::cells_in(ui.available_width())
        .saturating_sub(4)
        .max(1);
    let lines = |rows: &[Vec<Seg>]| -> usize {
        rows.iter()
            .map(|row| text::flat(row).chars().count().div_ceil(across).max(1))
            .sum()
    };
    let mut sighted = text::in_sight(state, room);
    for fewer in (0..room).rev() {
        if lines(&sighted) <= room {
            break;
        }
        sighted = text::in_sight(state, fewer);
    }
    if !sighted.is_empty() {
        boxed(ui, title("In sight"), None, |ui| {
            rows(ui, sighted);
        });
    }
    if let Some(looking) = looking {
        boxed(ui, title("Looking at"), None, |ui| {
            rows(ui, looking);
        });
    }
}

pub fn bottom(ui: &mut egui::Ui, session: &Session) {
    let mut lines = text::log(session.state(), LOG_LINES, session.showing_why());
    // Always five rows high, so the map doesn't jump.
    lines.resize(LOG_LINES, Vec::new());
    boxed(ui, title("Log"), None, |ui| {
        for line in lines {
            // An empty row still takes a line's height.
            let line = if line.is_empty() {
                theme::line("", FG)
            } else {
                job(line, FG)
            };
            ui.add(egui::Label::new(line).truncate());
        }
    });
}

/// The status line under a hairline across the whole window.
pub fn status(ui: &mut egui::Ui, session: &Session) {
    theme::hairline(ui);
    ui.horizontal(|ui| {
        ui.add_space(CELL.x);
        ui.add(egui::Label::new(job(session.status_row(), FG)).truncate());
    });
}
