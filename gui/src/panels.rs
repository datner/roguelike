//! The panels around the map: the side column (character sheet, equipment) and the bottom strip (log and status), drawn from `front::text` and `Session::status_row` in the theme's ruled boxes.

use eframe::egui::{self, Color32, Frame, Margin, text::LayoutJob};
use front::input::Input;
use front::session::{Mode, Session};
use front::text::{self, Seg};
use game::input::InputEvent;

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
            Seg::Coloured(text, fg) => theme::append(&mut job, &text, color(fg)),
            Seg::Tone(text, tone) => theme::append(&mut job, &text, theme::tone(tone)),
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

// A page is the rows shown less the one that stays for the eye to hold.
const _: () = assert!(LOG_LINES == text::LOG_PAGE + 1);

/// The log box, and the inputs a wheel turned over it makes: one `LogBack` or
/// `LogForward` per three lines of scroll, at least one for any turn.
///
/// `age` is the seconds since the player's last input on the frontend clock
/// (`None`: no effects), which times the lift of the new lines.
pub fn bottom(ui: &mut egui::Ui, session: &Session, age: Option<f32>) -> Vec<Input> {
    let back = session.log_back();
    let rows = session.log_view(LOG_LINES);
    let heading = text::log_title(back, session.log_older(LOG_LINES));
    let shown = boxed(ui, title(&heading), None, |ui| {
        // Always five rows high, so the map doesn't jump.
        for at in 0..LOG_LINES {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), CELL.y),
                egui::Sense::hover(),
            );
            if let Some(row) = rows.get(at) {
                log_row(ui, rect, row, age);
            }
        }
        ui.min_rect()
    });
    let wheel = if ui.rect_contains_pointer(shown) {
        ui.input(|input| {
            input
                .events
                .iter()
                .map(|event| match event {
                    egui::Event::MouseWheel { unit, delta, .. } => match unit {
                        egui::MouseWheelUnit::Point => delta.y / CELL.y,
                        egui::MouseWheelUnit::Line => delta.y,
                        egui::MouseWheelUnit::Page => delta.y * LOG_LINES as f32,
                    },
                    _ => 0.0,
                })
                .sum()
        })
    } else {
        0.0
    };
    wheel_inputs(wheel)
}

/// How long a fresh line's lift takes to settle.
const LIFT: f32 = 0.4;
/// How long a fresh `Hurt` band takes to settle to its own colour.
const HURT_SETTLE: f32 = 0.6;

/// The width in cells `front` wraps the log to, for a window `window` pixels
/// wide: the strip less the side column, the frame's margins and the box's
/// border and padding.
pub fn log_cells(window: f32) -> usize {
    let strip = window - SIDE_WIDTH - 6.0 * CELL.x;
    theme::cells_in(strip).max(8) - text::GUTTER_CELLS
}

/// Seconds a fresh row has left of settling, as a fraction from 1 (new) to 0.
fn settling(age: Option<f32>, over: f32) -> f32 {
    age.map_or(0.0, |age| (1.0 - age / over).clamp(0.0, 1.0))
}

fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color32::from_rgb(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
    )
}

/// One log row in `rect`: the gutter (who in its colour, how as a quiet
/// mark), then the text in its class's colour on its band. A rule row is a
/// hairline, an `old` row recedes, a chip sits at the right. A fresh row is lifted by
/// a faint light that settles, and a fresh `Hurt` band arrives brighter.
fn log_row(ui: &egui::Ui, rect: egui::Rect, row: &text::LogRow, age: Option<f32>) {
    let painter = ui.painter();
    let style = theme::class_style(row.class);
    if row.rule {
        let stroke = egui::Stroke::new(1.0, theme::BORDER.gamma_multiply(0.4));
        painter.hline(rect.min.x..=rect.max.x, rect.center().y, stroke);
        return;
    }
    // Earlier turns recede: text and band both lose contrast.
    let recede = |colour: Color32| {
        if row.old {
            mix(theme::BG, colour, 0.55)
        } else {
            colour
        }
    };
    let after_rail = rect.min.x + text::GUTTER_CELLS as f32 * CELL.x;
    let text_rect = egui::Rect::from_min_max(egui::pos2(after_rail, rect.min.y), rect.max);
    let fresh = |over| if row.fresh { settling(age, over) } else { 0.0 };
    if let Some(band) = style.band {
        let band = if row.class == game::LineClass::Hurt {
            mix(band, theme::HURT_ARRIVES, fresh(HURT_SETTLE))
        } else {
            band
        };
        painter.rect_filled(text_rect, 0.0, recede(band));
    }
    let lift = fresh(LIFT);
    if lift > 0.0 {
        painter.rect_filled(rect, 0.0, Color32::from_white_alpha((28.0 * lift) as u8));
    }
    let who = row.who.map_or(Seg::Plain(" ".into()), |(glyph, rgb)| {
        Seg::Glyph(glyph, rgb)
    });
    let how = row.how.map_or(Seg::Plain(" ".into()), |source| {
        Seg::Quiet(theme::source_mark(source).to_string())
    });
    // The gutter is chrome: only the who glyph carries a colour.
    let gutter = job(vec![who, how, Seg::Plain(" ".into())], FG);
    painter.galley(rect.min, painter.layout_job(gutter), FG);
    let ink = recede(style.text);
    let galley = painter.layout_job(job(row.text.clone(), ink));
    painter.galley(text_rect.min, galley, ink);
    if let Some(chip) = &row.chip {
        let hurt = recede(theme::class_style(game::LineClass::Hurt).text);
        let width = chip.chars().count() as f32 * CELL.x;
        let at = egui::pos2(rect.max.x - width, rect.min.y);
        let galley = painter.layout_job(job(vec![Seg::Plain(chip.clone())], hurt));
        painter.galley(at, galley, hurt);
    }
}

/// Wheel travel in lines (positive scrolls the content down, back in time) as
/// log inputs.
fn wheel_inputs(delta: f32) -> Vec<Input> {
    let steps = (delta.abs() / 3.0).round().max(1.0) as usize;
    let input = match delta {
        d if d > 0.0 => InputEvent::LogBack,
        d if d < 0.0 => InputEvent::LogForward,
        _ => return Vec::new(),
    };
    vec![Input::Game(input); steps]
}

/// The status line under a hairline across the whole window.
pub fn status(ui: &mut egui::Ui, session: &Session) {
    theme::hairline(ui);
    let row = session.status_row();
    let left = text::flat(&row).chars().count();
    let width = ui.available_width();
    let prompts = fitted_prompts(session, left, width);
    ui.horizontal(|ui| {
        ui.add_space(CELL.x);
        if prompts.is_empty() {
            ui.add(egui::Label::new(job(row, FG)).truncate());
            return;
        }
        // A cell at each edge.
        let gap = theme::cells_in(width).saturating_sub(left + prompts.chars().count() + 2);
        ui.add(egui::Label::new(job(row, FG)).extend());
        ui.add_space(gap as f32 * CELL.x);
        ui.label(theme::line(&prompts, DIM));
    });
}

/// The prompts as `key verb` joined by gaps, dropped from the end until they
/// fit beside the status text in `width` (a cell each side, two between).
fn fitted_prompts(session: &Session, status: usize, width: f32) -> String {
    let mut parts: Vec<String> = session
        .prompts()
        .iter()
        .filter_map(|prompt| {
            let key = crate::input::key_of(prompt.action)?;
            Some(format!("{key} {}", prompt.verb))
        })
        .collect();
    let room = theme::cells_in(width).saturating_sub(status + 4);
    let length = |parts: &[String]| {
        parts.iter().map(|part| part.chars().count()).sum::<usize>()
            + 3 * parts.len().saturating_sub(1)
    };
    while !parts.is_empty() && length(&parts) > room {
        parts.pop();
    }
    parts.join("   ")
}

#[cfg(test)]
mod wheel_tests {
    use super::*;

    #[test]
    fn three_lines_of_wheel_make_one_input_each_way() {
        assert_eq!(wheel_inputs(3.0), [Input::Game(InputEvent::LogBack)]);
        assert_eq!(wheel_inputs(-6.0), [Input::Game(InputEvent::LogForward); 2]);
        assert_eq!(wheel_inputs(1.0), [Input::Game(InputEvent::LogBack)]);
        assert!(wheel_inputs(0.0).is_empty());
    }
}
