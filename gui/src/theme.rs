//! The terminal look: one monospace font on a grid of text cells (`CELL`), black background, boxes ruled in double-line box characters, the selected row in reverse video. Everything `gui` draws goes through these, so the window reads like a terminal.

use eframe::egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontFamily, FontId, Frame, Margin, Painter, Pos2, Rect,
    Sense, Shadow, Shape, Stroke, TextFormat, TextStyle, Ui, UiBuilder, Vec2, pos2,
    text::LayoutJob, vec2,
};
use front::text::Tone;
use game::LineClass;

/// One cell of text, in pixels: a terminal cell, taller than wide. Panels
/// and boxes are laid out on this grid; the map has its own square tiles
/// (`map_view::TILE`).
pub const CELL: Vec2 = vec2(10.0, 20.0);
/// Text size in points: a glyph of DejaVu Sans Mono fills one `CELL`.
pub const TEXT: f32 = 16.0;
/// A terminal's default foreground.
pub const FG: Color32 = Color32::from_gray(204);
/// `Modifier::BOLD` in most terminals: brighter.
pub const BRIGHT: Color32 = Color32::WHITE;
/// `Modifier::DIM`.
pub const DIM: Color32 = Color32::from_gray(120);
pub const BORDER: Color32 = Color32::from_gray(150);
pub const BG: Color32 = Color32::BLACK;
/// What the game says to you about what is about to happen, set apart from
/// what is merely there (the ochre of the mock shots, docs/look.md).
pub const MARKED: Color32 = Color32::from_rgb(181, 173, 157);
/// What a followed style changes in a technique's details: the cool sage
/// beside the ochre, so a bonus reads apart from a warning.
pub const STYLED: Color32 = Color32::from_rgb(143, 175, 150);

/// How the log draws a line of a class: its text, and a band behind the
/// row's text. The lines are the game speaking (look rule 8), so they may
/// carry colour; the rail and the box stay chrome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassStyle {
    pub text: Color32,
    pub band: Option<Color32>,
}

/// The `Hurt` band as a fresh line arrives: brighter than its own.
pub const HURT_ARRIVES: Color32 = Color32::from_rgb(132, 30, 26);

/// The palette of the log's classes. Every two classes differ by a band or by
/// 30 in text luma (`class_palette_tells_classes_apart`), so greyscale or a
/// colour-blind reader still tells them apart.
pub const fn class_style(class: LineClass) -> ClassStyle {
    let (text, band) = match class {
        LineClass::Plain => (FG, None),
        // Harm to the player: a dull red on the blood colour, dark.
        LineClass::Hurt => (
            Color32::from_rgb(214, 96, 84),
            Some(Color32::from_rgb(64, 12, 12)),
        ),
        LineClass::Struck => (Color32::from_gray(238), None),
        LineClass::Missed => (DIM, None),
        // An opening made: amber on the intent tint.
        LineClass::Opening => (
            Color32::from_rgb(236, 176, 64),
            Some(Color32::from_rgb(58, 40, 8)),
        ),
        LineClass::Status => (Color32::from_rgb(150, 165, 190), None),
        LineClass::Death => (BRIGHT, Some(Color32::from_rgb(72, 72, 72))),
        LineClass::Growth => (BRIGHT, Some(Color32::from_rgb(28, 54, 40))),
        LineClass::Hint => (DIM, Some(Color32::from_rgb(24, 24, 34))),
    };
    ClassStyle { text, band }
}

/// An inventory section's heading colour (plan `pack`): muted earth and
/// metal tones, each apart from the rest (`tones_tell_sections_apart`), and
/// New in the growth green, as the log marks what was gained.
pub const fn tone(tone: Tone) -> Color32 {
    match tone {
        Tone::New => Color32::from_rgb(120, 200, 140),
        Tone::Gear => Color32::from_rgb(140, 160, 190),
        Tone::Ammunition => Color32::from_rgb(196, 120, 84),
        Tone::Reading => Color32::from_rgb(212, 196, 150),
        Tone::Tools => Color32::from_rgb(160, 170, 100),
        Tone::Materials => Color32::from_rgb(190, 150, 120),
        Tone::Other => FG,
    }
}

/// DejaVu Sans Mono for all text, as a terminal has one font; egui's own
/// fonts stay behind it. It also has what egui's lack (`☺` on the map,
/// `↑↓` in hints, the box characters). Licence beside the file in
/// `gui/assets`.
pub fn install_fonts(ctx: &egui::Context) {
    let first = |family| InsertFontFamily {
        family,
        priority: FontPriority::Highest,
    };
    ctx.add_font(FontInsert::new(
        "DejaVu Sans Mono",
        FontData::from_static(include_bytes!("../assets/DejaVuSansMono.ttf")),
        vec![
            first(FontFamily::Monospace),
            first(FontFamily::Proportional),
        ],
    ));
}

/// Fonts and the terminal style, for the light and dark themes alike.
pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.all_styles_mut(|style| {
        for (text_style, font) in &mut style.text_styles {
            *font = FontId::monospace(match text_style {
                TextStyle::Small => TEXT - 2.0,
                _ => TEXT,
            });
        }
        let spacing = &mut style.spacing;
        spacing.item_spacing = vec2(0.0, 0.0);
        spacing.button_padding = vec2(0.0, 0.0);
        spacing.interact_size.y = CELL.y;
        spacing.window_margin = Margin::ZERO;
        spacing.menu_margin = Margin::symmetric(CELL.x as i8, (CELL.y / 2.0) as i8);

        let visuals = &mut style.visuals;
        visuals.dark_mode = true;
        visuals.override_text_color = None;
        visuals.weak_text_color = Some(DIM);
        visuals.panel_fill = BG;
        visuals.window_fill = BG;
        visuals.extreme_bg_color = BG;
        visuals.faint_bg_color = BG;
        visuals.window_stroke = Stroke::new(1.0, BORDER);
        visuals.window_corner_radius = CornerRadius::ZERO;
        visuals.menu_corner_radius = CornerRadius::ZERO;
        visuals.window_shadow = Shadow::NONE;
        visuals.popup_shadow = Shadow::NONE;
        visuals.selection.bg_fill = FG;
        visuals.selection.stroke = Stroke::new(1.0, BG);
        let widgets = &mut visuals.widgets;
        for (state, fg, bg) in [
            (&mut widgets.noninteractive, FG, BG),
            (&mut widgets.inactive, FG, BG),
            (&mut widgets.hovered, BRIGHT, Color32::from_gray(50)),
            (&mut widgets.active, BRIGHT, Color32::from_gray(70)),
            (&mut widgets.open, BRIGHT, Color32::from_gray(50)),
        ] {
            state.fg_stroke = Stroke::new(1.0, fg);
            state.bg_fill = bg;
            state.weak_bg_fill = bg;
            state.bg_stroke = Stroke::NONE;
            state.corner_radius = CornerRadius::ZERO;
            state.expansion = 0.0;
        }
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, FG);
    });
}

/// One line of text in `colour`, a row of cells high.
pub fn line(text: &str, colour: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    append(&mut job, text, colour);
    job
}

/// Adds text to a line, keeping it a row of cells high.
pub fn append(job: &mut LayoutJob, text: &str, colour: Color32) {
    let format = TextFormat {
        line_height: Some(CELL.y),
        ..TextFormat::simple(FontId::monospace(TEXT), colour)
    };
    job.append(text, 0.0, format);
}

/// The size box characters are set at: the font's box glyphs are 1.16 em
/// tall, a row is `CELL.y`, so at this size a rule meets the one in the row
/// above and below it.
const RULE_TEXT: f32 = CELL.y / 1.16;

/// One box character alone on the cell whose top-left corner is `at`,
/// centred in it, so a rule runs unbroken across cells.
pub fn rule_glyph(painter: &Painter, at: Pos2, glyph: char, colour: Color32) {
    let galley = painter.layout_no_wrap(glyph.to_string(), FontId::monospace(RULE_TEXT), colour);
    let pos = pos2(at.x + (CELL.x - galley.size().x) / 2.0, at.y);
    painter.galley(pos, galley, colour);
}

/// `glyphs` painted along a row of `cells` cells from `at`, the first and
/// last being `ends`.
fn rule_row(painter: &Painter, at: Pos2, cells: usize, (left, fill, right): (char, char, char)) {
    for k in 0..cells {
        let glyph = match k {
            0 => left,
            k if k + 1 == cells => right,
            _ => fill,
        };
        rule_glyph(painter, at + vec2(k as f32 * CELL.x, 0.0), glyph, FG);
    }
}

/// How many whole cells fit in `width` pixels.
pub fn cells_in(width: f32) -> usize {
    (width / CELL.x).floor().max(0.0) as usize
}

/// A box with its title set into the top rule and, if any, a dim hint set
/// into the bottom one: a double frame of box characters, a cell of padding
/// each side and a blank row inside above and below, then a blank row before
/// whatever follows. `title` lays out its own widgets (plain text, or
/// clickable tabs); the rule is cleared behind them.
pub fn boxed<R>(
    ui: &mut Ui,
    title: impl FnOnce(&mut Ui),
    hint: Option<&str>,
    contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    framed(ui, Some(Box::new(title)), hint, contents)
}

/// `boxed` with a plain top rule, for a screen that is a page of its own.
pub fn page<R>(ui: &mut Ui, hint: Option<&str>, contents: impl FnOnce(&mut Ui) -> R) -> R {
    framed(ui, None, hint, contents)
}

/// What `framed` sets into its top rule.
type Title<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

fn framed<R>(
    ui: &mut Ui,
    title: Option<Title<'_>>,
    hint: Option<&str>,
    contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    // Border and padding on each side: two cells, and two rows above and below.
    let cols = cells_in(ui.available_width()).max(8);
    ui.data_mut(|data| data.insert_temp(dividers_id(), Vec::<f32>::new()));
    let inner = Frame::new()
        .inner_margin(Margin::symmetric(
            (2.0 * CELL.x) as i8,
            (2.0 * CELL.y) as i8,
        ))
        .show(ui, |ui| {
            ui.set_width((cols - 4) as f32 * CELL.x);
            contents(ui)
        });
    let rect = inner.response.rect;
    let rows = ((rect.height() / CELL.y).round() as usize).max(4);
    let painter = ui.painter().clone();
    rule_row(&painter, rect.min, cols, ('╔', '═', '╗'));
    let bottom = rect.min + vec2(0.0, (rows - 1) as f32 * CELL.y);
    rule_row(&painter, bottom, cols, ('╚', '═', '╝'));
    // A divider's own ends take the place of the sides on its row; both
    // drawn would blend twice and look bolder.
    let dividers: Vec<f32> = ui
        .data(|data| data.get_temp(dividers_id()))
        .unwrap_or_default();
    for row in 1..rows - 1 {
        let y = rect.min.y + row as f32 * CELL.y;
        if dividers.iter().any(|&at| (at - y).abs() < 1.0) {
            continue;
        }
        rule_glyph(&painter, pos2(rect.min.x, y), '║', FG);
        rule_glyph(
            &painter,
            pos2(rect.min.x + (cols - 1) as f32 * CELL.x, y),
            '║',
            FG,
        );
    }
    if let Some(title) = title {
        cartouche(ui, rect.min, cols, title);
    }
    if let Some(hint) = hint {
        cartouche(ui, bottom, cols, |ui| {
            ui.label(line(hint, DIM));
        });
    }
    ui.add_space(CELL.y);
    inner.inner
}

/// A label set into a rule: `╔══╡ Title ╞═══`. `row` is the rule's top-left;
/// the label is laid out where the rule is, which is cleared behind it.
fn cartouche(ui: &mut Ui, row: Pos2, cols: usize, label: impl FnOnce(&mut Ui)) {
    // After the corner and two rule cells, the stop and a space.
    let room = cols.saturating_sub(5 + 3) as f32 * CELL.x;
    let clear = ui.painter().add(Shape::Noop);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                row + vec2(5.0 * CELL.x, 0.0),
                vec2(room, CELL.y),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    label(&mut child);
    let used = (child.min_rect().width() / CELL.x)
        .ceil()
        .min(room / CELL.x);
    let span = Rect::from_min_size(
        row + vec2(3.0 * CELL.x, 0.0),
        vec2((used + 4.0) * CELL.x, CELL.y),
    );
    ui.painter().set(clear, Shape::rect_filled(span, 0.0, BG));
    rule_glyph(ui.painter(), span.min, '╡', FG);
    rule_glyph(
        ui.painter(),
        span.min + vec2((used + 3.0) * CELL.x, 0.0),
        '╞',
        FG,
    );
}

/// A box's title: bright text.
pub fn title(text: &str) -> impl FnOnce(&mut Ui) + '_ {
    move |ui: &mut Ui| {
        ui.label(line(text, BRIGHT));
    }
}

/// Where the box being laid out keeps the rows of its dividers.
fn dividers_id() -> egui::Id {
    egui::Id::NULL.with("theme dividers")
}

/// A rule across a box from border to border, to divide it: `╟────╢`. Takes
/// one row of the box's contents.
pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), CELL.y), Sense::hover());
    ui.data_mut(|data| {
        let mut rows: Vec<f32> = data.get_temp(dividers_id()).unwrap_or_default();
        rows.push(rect.min.y);
        data.insert_temp(dividers_id(), rows);
    });
    let cells = cells_in(rect.width()) + 4;
    rule_row(
        ui.painter(),
        rect.min - vec2(2.0 * CELL.x, 0.0),
        cells,
        ('╟', '─', '╢'),
    );
}

/// A dim hairline of `╌` across the width that is left.
pub fn hairline(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), CELL.y), Sense::hover());
    for k in 0..cells_in(rect.width()) {
        rule_glyph(
            ui.painter(),
            rect.min + vec2(k as f32 * CELL.x, 0.0),
            '╌',
            DIM,
        );
    }
}

/// `rows` of box characters (a title set as lettering), each cell painted
/// alone so the strokes join, centred in the width that is left.
pub fn lettering(ui: &mut Ui, rows: &[&str], colour: Color32) {
    let width = rows
        .iter()
        .map(|row| row.chars().count())
        .max()
        .unwrap_or(0);
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), rows.len() as f32 * CELL.y),
        Sense::hover(),
    );
    let left = rect.min.x + ((rect.width() / CELL.x - width as f32) / 2.0).floor() * CELL.x;
    for (y, row) in rows.iter().enumerate() {
        for (x, glyph) in row.chars().enumerate().filter(|&(_, glyph)| glyph != ' ') {
            rule_glyph(
                ui.painter(),
                pos2(left + x as f32 * CELL.x, rect.min.y + y as f32 * CELL.y),
                glyph,
                colour,
            );
        }
    }
}

/// A row the pointer can pick. Never focusable: egui would move its own
/// focus on Tab and the arrows and click it on Enter, a second selection
/// beside the one `front` keeps.
pub fn pick(ui: &mut Ui, selected: bool, text: LayoutJob) -> egui::Response {
    ui.add(egui::Button::selectable(selected, text).sense(egui::Sense::CLICK))
}

/// One line in reverse video, the selected row's mark.
pub fn reversed(text: &str) -> LayoutJob {
    let mut job = line(text, BG);
    for section in &mut job.sections {
        section.format.background = FG;
    }
    job
}

#[cfg(test)]
mod palette_tests {
    use super::*;

    fn luma(c: Color32) -> f32 {
        0.299 * f32::from(c.r()) + 0.587 * f32::from(c.g()) + 0.114 * f32::from(c.b())
    }

    fn apart(a: Color32, b: Color32) -> u32 {
        [(a.r(), b.r()), (a.g(), b.g()), (a.b(), b.b())]
            .iter()
            .map(|&(x, y)| u32::from(x.abs_diff(y)))
            .sum()
    }

    #[test]
    fn class_palette_tells_classes_apart() {
        use LineClass::*;
        let all = [
            Plain, Hurt, Struck, Missed, Opening, Status, Death, Growth, Hint,
        ];
        for (i, &a) in all.iter().enumerate() {
            for &b in &all[i + 1..] {
                let (a_style, b_style) = (class_style(a), class_style(b));
                let banded = match (a_style.band, b_style.band) {
                    (None, None) => false,
                    (Some(x), Some(y)) => apart(x, y) >= 30,
                    _ => true,
                };
                let lumas = (luma(a_style.text) - luma(b_style.text)).abs();
                assert!(
                    banded || lumas >= 30.0,
                    "{a:?} and {b:?} differ by neither a band nor 30 in luma ({lumas})"
                );
            }
        }
    }

    #[test]
    fn tones_tell_sections_apart() {
        use Tone::*;
        let all = [New, Gear, Ammunition, Reading, Tools, Materials, Other];
        for (i, &a) in all.iter().enumerate() {
            let c = tone(a);
            assert!(
                c.r().max(c.g()).max(c.b()) <= 220,
                "{a:?} is not muted: {c:?}"
            );
            for &b in &all[i + 1..] {
                let gap = apart(c, tone(b));
                assert!(gap >= 40, "{a:?} and {b:?} are {gap} apart");
            }
        }
    }
}
