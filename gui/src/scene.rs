//! The camp's scene on screen (docs/plans/first-scene.md): the camp fades in, the figure stands by the fire, each beat's text types out in a caption or over him, and he walks off. `front` owns which beat is on; the clock is this module's (ADR 0022). No flow rule is here beyond that clock: a key finishes what is playing, and the one input the window sends by itself is the `Continue` after his walk.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Rect, Ui, UiBuilder, pos2, vec2};
use front::input::{Input, SceneInput};
use front::session::Session;
use game::{Beat, Cell, GameState, Grid, Scene, camera};

use crate::fx::{Sliding, draw_sliding};
use crate::map_view::Layout;
use crate::theme::{self, BG, CELL, FG};

/// How long the camp takes to come up out of black as the scene opens; the
/// first line starts typing after it.
pub const FADE_IN: Duration = Duration::from_secs(1);
/// One character of a line typing out: a terminal's pace, 40 a second.
pub const LETTER: Duration = Duration::from_millis(25);
/// One tile of his walk: an unhurried step.
pub const STRIDE: Duration = Duration::from_millis(240);
/// How long the last caption stays once it has typed and he is gone, before
/// the window moves on: long enough to read its end.
pub const LINGER: Duration = Duration::from_millis(1500);
/// The tiles at the end of his walk over which he fades into the dark.
pub const FADE_TILES: f32 = 4.0;

/// The widest a caption's text runs, and the words over him, in cells.
const CAPTION_COLS: usize = 60;
const SPEECH_COLS: usize = 34;
/// A box's two sides and padding, in cells across and in rows down.
const FRAME: usize = 4;

/// Where the playing beat is on the window's clock.
#[derive(Debug, Clone, Copy)]
pub struct Stage {
    /// When the scene opened: the fade runs from it.
    opened: Instant,
    beat: usize,
    /// When this beat was first seen.
    began: Instant,
    /// When a key finished what was playing.
    cut: Option<Instant>,
}

/// What a frame shows of the playing beat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// How much black still lies over the camp, 1 to 0.
    pub veil: f32,
    /// The characters of the beat's text typed so far.
    pub typed: usize,
    /// The tiles he has walked along his path.
    pub walked: f32,
}

impl Stage {
    /// Keeps `stage` on the session's beat: opened with the scene, turned with
    /// its beat, dropped when the scene is over.
    fn follow(stage: &mut Option<Stage>, session: &Session, now: Instant) {
        let Some((_, beat)) = session.scene() else {
            *stage = None;
            return;
        };
        let opened = stage.map_or(now, |stage| stage.opened);
        if stage.is_none_or(|stage| stage.beat != beat) {
            *stage = Some(Stage {
                opened,
                beat,
                began: now,
                cut: None,
            });
        }
    }

    /// When this beat starts typing: with motion on, not before the fade ends.
    fn start(&self, still: bool) -> Instant {
        if still {
            self.began
        } else {
            self.began.max(self.opened + FADE_IN)
        }
    }

    /// How long the beat takes to play: its text typing and, as he leaves, his
    /// walk, whichever is longer.
    fn length(&self, scene: &Scene) -> Duration {
        let Some(beat) = scene.beats.get(self.beat) else {
            return Duration::ZERO;
        };
        let typing = LETTER * beat.text().chars().count() as u32;
        match beat {
            Beat::Leave(_) => typing.max(STRIDE * scene.path.len().saturating_sub(1) as u32),
            Beat::Narrate(_) | Beat::Say(_) => typing,
        }
    }

    /// Whether something is still moving, so a key finishes it. With motion
    /// off nothing ever is.
    fn playing(&self, scene: &Scene, now: Instant, still: bool) -> bool {
        !still && self.cut.is_none() && now < self.start(still) + self.length(scene)
    }

    /// Whether he is gone and the window moves on: `LINGER` after the walk, or
    /// after the key that cut it, so its caption can be read. With motion off
    /// the last beat lasts as long, with him standing.
    fn gone(&self, scene: &Scene, now: Instant, still: bool) -> bool {
        let done = self
            .cut
            .unwrap_or_else(|| self.start(still) + self.length(scene));
        matches!(scene.beats.get(self.beat), Some(Beat::Leave(_))) && now >= done + LINGER
    }

    pub fn moment(&self, scene: &Scene, now: Instant, still: bool) -> Moment {
        let length = scene
            .beats
            .get(self.beat)
            .map_or(0, |beat| beat.text().chars().count());
        let steps = scene.path.len().saturating_sub(1) as f32;
        let leaving = matches!(scene.beats.get(self.beat), Some(Beat::Leave(_)));
        let since = now.saturating_duration_since(self.start(still));
        let whole = still || self.cut.is_some();
        let veil = if whole {
            0.0
        } else {
            let up = now.saturating_duration_since(self.opened).as_secs_f32();
            (1.0 - up / FADE_IN.as_secs_f32()).clamp(0.0, 1.0)
        };
        let typed = if whole {
            length
        } else {
            ((since.as_millis() / LETTER.as_millis()) as usize).min(length)
        };
        let walked = match (leaving, still, self.cut.is_some()) {
            (false, ..) | (true, true, _) => 0.0,
            (true, false, true) => steps,
            (true, false, false) => (since.as_secs_f32() / STRIDE.as_secs_f32()).min(steps),
        };
        Moment {
            veil,
            typed,
            walked,
        }
    }
}

/// An input on its way to the session: a `Continue` while something is still
/// playing finishes it and goes no further.
pub fn hear(
    stage: &mut Option<Stage>,
    session: &Session,
    input: Input,
    now: Instant,
    still: bool,
) -> Option<Input> {
    if input != Input::Scene(SceneInput::Continue) {
        return Some(input);
    }
    Stage::follow(stage, session, now);
    if let (Some(stage), Some((scene, _))) = (stage.as_mut(), session.scene())
        && stage.playing(scene, now, still)
    {
        stage.cut = Some(now);
        return None;
    }
    Some(input)
}

/// Once a frame: follows the session's beat, and moves it on when his walk has
/// played.
pub fn tick(stage: &mut Option<Stage>, session: &mut Session, now: Instant, still: bool) {
    Stage::follow(stage, session, now);
    let gone = matches!(
        (stage.as_ref(), session.scene()),
        (Some(stage), Some((scene, _))) if stage.gone(scene, now, still)
    );
    if gone {
        session.handle(Input::Scene(SceneInput::Continue));
        Stage::follow(stage, session, now);
    }
}

/// Where he is `walked` tiles along `path`, as world coordinates between tiles.
fn along(path: &[(i32, i32)], walked: f32) -> Option<(f32, f32)> {
    let step = walked.floor() as usize;
    let &(x, y) = path.get(step).or_else(|| path.last())?;
    let &(nx, ny) = path.get(step + 1).unwrap_or(&(x, y));
    let t = walked.fract();
    Some((
        x as f32 + (nx - x) as f32 * t,
        y as f32 + (ny - y) as f32 * t,
    ))
}

/// `text` in rows of at most `cols` characters, broken at spaces.
fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match rows.last_mut() {
            Some(row) if row.chars().count() + 1 + word.chars().count() <= cols => {
                row.push(' ');
                row.push_str(word);
            }
            _ => rows.push(word.to_owned()),
        }
    }
    rows
}

/// A box's size in points round `rows`: as wide as the longest whole row, so
/// it does not grow while the text types.
fn sized(rows: &[String]) -> egui::Vec2 {
    let cols = rows.iter().map(|row| row.chars().count()).max();
    vec2(
        (cols.unwrap_or(0) + FRAME) as f32 * CELL.x,
        (rows.len() + FRAME) as f32 * CELL.y,
    )
}

/// The framed box at `rect` with the first `typed` characters of `rows`.
fn typed_box(ui: &mut Ui, rect: Rect, rows: &[String], typed: usize) {
    ui.painter().rect_filled(rect, 0.0, BG);
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        theme::page(ui, None, |ui| {
            let mut left = typed;
            for row in rows {
                let shown: String = row.chars().take(left).collect();
                left = left.saturating_sub(row.chars().count() + 1);
                // An empty row still takes its line.
                let shown = if shown.is_empty() { " " } else { &shown };
                ui.add(egui::Label::new(theme::line(shown, FG)).selectable(false));
            }
        });
    });
}

/// Paints him onto his tile while he has not stepped off it, replacing the
/// ground's glyph as the map draws a resting creature. Call before the map is
/// drawn.
pub fn stand(
    grid: &mut Grid<Cell>,
    layout: &Layout,
    state: &GameState,
    scene: &Scene,
    moment: Moment,
) {
    if moment.walked > 0.0 {
        return;
    }
    let (x, y) = camera(state, layout.width, layout.height).world_to_screen(scene.stands);
    let figure = game::figure_cell(state, &scene.figure);
    if let Some(ground) = grid.get_mut(x, y) {
        ground.glyph = figure.glyph;
        ground.fg = figure.fg;
        ground.sprite = figure.sprite;
    }
}

/// The playing beat over the drawn map: his walk, the fade, and the beat's
/// box. `map` is the map's panel.
pub fn draw(
    ui: &mut Ui,
    map: Rect,
    layout: &Layout,
    state: &GameState,
    light: &game::Grid<Option<game::Lit>>,
    (scene, beat): (&Scene, usize),
    moment: Moment,
) {
    let Some(beat) = scene.beats.get(beat) else {
        return;
    };
    let view = camera(state, layout.width, layout.height);
    let screen = |at| view.world_to_screen(at);
    let painter = ui.painter().clone();
    let steps = scene.path.len().saturating_sub(1) as f32;
    let alpha = match beat {
        Beat::Leave(_) if moment.walked > 0.0 => {
            ((steps - moment.walked) / FADE_TILES).clamp(0.0, 1.0)
        }
        _ => 1.0,
    };
    if moment.walked > 0.0
        && let Some((x, y)) = along(&scene.path, moment.walked)
    {
        let tile = (x.round() as i32, y.round() as i32);
        let (sx, sy) = screen(tile);
        let at = (sx as f32 + x - tile.0 as f32, sy as f32 + y - tile.1 as f32);
        let figure = Sliding {
            at,
            cell: game::figure_cell(state, &scene.figure),
            lit: light.get(sx, sy).copied().flatten(),
            tile,
            flash: false,
            alpha,
        };
        draw_sliding(&painter, layout, &[figure], None);
    }
    if moment.veil > 0.0 {
        let black = Color32::from_black_alpha((moment.veil * 255.0) as u8);
        painter.rect_filled(map, 0.0, black);
    }
    // Nothing is said until the first character: no empty box over the fade.
    if moment.typed == 0 {
        return;
    }
    let room = theme::cells_in(map.width()).saturating_sub(FRAME + 2);
    match beat {
        Beat::Narrate(text) | Beat::Leave(text) => {
            let rows = wrap(text, CAPTION_COLS.min(room));
            let size = sized(&rows);
            let min = pos2(
                map.center().x - size.x / 2.0,
                map.max.y - size.y - CELL.y / 2.0,
            );
            typed_box(ui, Rect::from_min_size(min, size), &rows, moment.typed);
        }
        Beat::Say(text) => {
            let rows = wrap(text, SPEECH_COLS.min(room));
            let size = sized(&rows);
            let him = layout.tile_rect(screen(scene.stands));
            // Above him with a row for the tail, or below where there is no
            // room above; never off the map's sides.
            let above = him.min.y - CELL.y - size.y >= map.min.y;
            let x = (him.center().x - size.x / 2.0)
                .min(map.max.x - size.x)
                .max(map.min.x);
            let y = if above {
                him.min.y - CELL.y - size.y
            } else {
                (him.max.y + CELL.y).min(map.max.y - size.y)
            };
            typed_box(
                ui,
                Rect::from_min_size(pos2(x, y), size),
                &rows,
                moment.typed,
            );
            let (tail, y) = if above {
                ('▼', him.min.y - CELL.y)
            } else {
                ('▲', him.max.y)
            };
            theme::rule_glyph(&painter, pos2(him.center().x - CELL.x / 2.0, y), tail, FG);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::input::Press;
    use crate::testing::setup;

    fn beat(app: &App) -> Option<usize> {
        app.game()?.session.scene().map(|(_, beat)| beat)
    }

    #[test]
    fn a_key_finishes_the_line_and_the_next_moves_on() {
        let mut app = App::new_as(setup("scene-keys"), "Ash", None);
        let start = Instant::now();
        app.update(&[], start);
        let key = [Press::Char(' ')];
        app.update(&key, start + Duration::from_millis(100));
        assert_eq!(beat(&app), Some(0), "the first key finishes the line");
        app.update(&key, start + Duration::from_millis(200));
        assert_eq!(beat(&app), Some(1));
        app.update(&[Press::Esc], start + Duration::from_millis(300));
        assert_eq!(beat(&app), None);
    }

    #[test]
    fn a_held_keys_repeats_do_not_run_through_the_scene() {
        let mut app = App::new_as(setup("scene-repeat"), "Ash", None);
        let start = Instant::now();
        app.update(&[], start);
        for step in 1..5 {
            let at = start + Duration::from_millis(100 * step);
            app.update_keys(&[Press::Enter], true, at);
        }
        assert_eq!(beat(&app), Some(0));
    }

    #[test]
    fn a_key_during_his_walk_leaves_the_caption_to_be_read() {
        let mut app = App::new_as(setup("scene-cut"), "Ash", None);
        let mut now = Instant::now();
        app.update(&[], now);
        while !matches!(
            app.game().and_then(|game| game.session.scene()),
            Some((scene, at)) if matches!(scene.beats.get(at), Some(Beat::Leave(_)))
        ) {
            now += Duration::from_secs(60);
            app.update(&[Press::Enter], now);
        }
        app.update(&[Press::Enter], now + STRIDE);
        app.update(&[], now + STRIDE * 2);
        assert!(beat(&app).is_some(), "the cut caption still shows");
        app.update(&[], now + STRIDE + LINGER);
        assert_eq!(beat(&app), None);
    }

    #[test]
    fn the_window_moves_on_by_itself_only_after_his_walk() {
        let mut app = App::new_as(setup("scene-walk"), "Ash", None);
        let mut now = Instant::now();
        app.update(&[], now);
        let minute = Duration::from_secs(60);
        // A line that has typed waits for a key, however long.
        now += minute;
        app.update(&[], now);
        assert_eq!(beat(&app), Some(0));
        while !matches!(
            app.game().and_then(|game| game.session.scene()),
            Some((scene, at)) if matches!(scene.beats.get(at), Some(Beat::Leave(_)))
        ) {
            now += minute;
            app.update(&[Press::Enter], now);
        }
        app.update(&[], now + STRIDE);
        assert!(beat(&app).is_some(), "he is still walking");
        app.update(&[], now + minute);
        assert_eq!(beat(&app), None);
    }

    #[test]
    fn a_wrapped_row_fits_and_keeps_its_words() {
        let rows = wrap("one two three four", 9);
        assert_eq!(rows, ["one two", "three", "four"]);
    }
}
