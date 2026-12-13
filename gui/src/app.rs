//! The window: the title menu, then a game's map, side column and bottom strip. Key presses go to `front`'s `Menu` or `Session`; this module paces auto runs and draws.

use std::time::{Duration, Instant};

use eframe::egui::{self, Sense, ViewportCommand};
use front::input::Input;
use front::menu::Menu;
use front::session::{Keys, Outcome};
use front::title::{self, Game, Next, Setup};
use game::{Flicker, render_layers};

use crate::fx::{Effects, draw_sliding};
use crate::input::{
    Press, map_cursor, map_game, map_list, map_menu, map_notice, map_scene, presses, repeating,
};
use crate::map_view::{self, Layout};
use crate::menu_view;
use crate::modes;
use crate::panels::{self, SIDE_WIDTH};
use crate::scene::{self, Stage};
use crate::sound::player::Player;
use crate::sprites::Atlas;
use crate::theme::BG;
use crate::{dust, embers};

/// Pause between auto-explore steps, so the walk is visible and
/// a key press can interrupt it.
const AUTO_STEP_DELAY: Duration = Duration::from_millis(25);
/// How often the window redraws for animated sprites.
const SPRITE_FRAME: Duration = Duration::from_millis(50);

/// How often the held light's flicker is redrawn: a few frames a second more
/// than it changes, so it moves smoothly and the window stays cheap.
const FLICKER_FRAME: Duration = Duration::from_millis(33);

pub struct App {
    setup: Setup,
    menu: Menu,
    game: Option<Game>,
    /// When the next auto-run step is due.
    next_step: Option<Instant>,
    /// Where the camp's scene is on this window's clock, while one plays.
    stage: Option<Stage>,
    /// Where the open notice is on this window's clock.
    voice: Option<modes::Voice>,
    /// The world tile the pointer was over last frame.
    hovered: Option<(i32, i32)>,
    /// The panel row last scrolled into view.
    scrolled: Option<usize>,
    pub(crate) effects: Effects,
    /// The sound (F4 mutes): silent until `set_sound`, so tests and shots
    /// never open a device.
    pub(crate) sound: Player,
    /// Whether the window has focus (egui's input); tests send no focus
    /// events and are focused. The air fades out while it is not.
    focused: bool,
    /// Sprites instead of glyphs (F2), and their atlas once loaded.
    sprites: bool,
    atlas: Option<Atlas>,
    /// The clock sprites animate on.
    started: Instant,
    /// Whether the last frame had a held light in view: it flickers, so the
    /// window keeps repainting while it does.
    lit_in_view: bool,
    /// The log's `Session::log_at_input` as of the last frame and when it last
    /// changed (the player's input): the lift of the new lines runs from it.
    log_mark: Option<(u64, Instant)>,
    /// Time the game in progress has been played, and the last frame: what
    /// calibrates the pacing targets (docs/plans/calibration.md). A gap
    /// longer than `IDLE` between frames counts as `IDLE`: the window away.
    played: Duration,
    last_frame: Option<Instant>,
}

/// The most a gap between frames adds to the time played.
const IDLE: Duration = Duration::from_secs(30);

/// Whether the window should stay open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Exit,
}

impl App {
    /// Opens on the title menu, or straight into `first`'s game.
    pub fn new(setup: Setup, first: Option<String>) -> Self {
        let mut menu = Menu::new(Vec::new());
        title::refresh(&mut menu, &setup);
        menu.set_origins(title::origins(&setup));
        menu.set_names(title::names(&setup), game::random_seed());
        let mut app = Self {
            setup,
            menu,
            game: None,
            next_step: None,
            stage: None,
            voice: None,
            hovered: None,
            scrolled: None,
            effects: Effects::default(),
            sound: Player::silent(),
            focused: true,
            sprites: false,
            atlas: None,
            started: Instant::now(),
            lit_in_view: false,
            log_mark: None,
            played: Duration::ZERO,
            last_frame: None,
        };
        if let Some(character) = first {
            app.play(&character, None, game::Pronoun::default());
        }
        app
    }

    /// Straight into `character`'s game, a new one starting as `origin`
    /// if they have no save.
    pub fn new_as(setup: Setup, character: &str, origin: Option<&str>) -> Self {
        let mut app = Self::new(setup, None);
        app.play(character, origin, game::Pronoun::default());
        app
    }

    /// Starts with every motion off (`--still`); F3 turns it back on.
    pub fn set_still(&mut self, still: bool) {
        self.effects.still = still;
    }

    /// Plays through `sound` (`sound::device::open`, called by `main` only).
    pub fn set_sound(&mut self, sound: Player) {
        self.sound = sound;
    }

    pub fn game(&self) -> Option<&Game> {
        self.game.as_ref()
    }

    /// The game, to set a look-only switch for a shot (`baseline`).
    #[cfg(test)]
    pub fn game_mut(&mut self) -> Option<&mut Game> {
        self.game.as_mut()
    }

    /// Straight to a dungeon's bottom in a throwaway game (`--bottom`).
    pub fn open_bottom(&mut self) {
        match title::bottom(&self.setup) {
            Ok(game) => {
                self.game = Some(game);
                (self.played, self.last_frame) = (Duration::ZERO, None);
            }
            Err(err) => self.menu.show(err),
        }
    }

    fn play(&mut self, character: &str, origin: Option<&str>, pronoun: game::Pronoun) {
        match title::start(&self.setup, character, origin, pronoun) {
            Ok(game) => {
                self.game = Some(game);
                (self.played, self.last_frame) = (Duration::ZERO, None);
            }
            Err(err) => self.menu.show(err),
        }
    }

    /// Saves and returns to the menu with what happened. Returns a failure,
    /// for a closing window to say where it can still be seen.
    fn leave_game(&mut self) -> Option<String> {
        let mut failed = None;
        if let Some(mut game) = self.game.take() {
            let message = match title::finish(&mut game, self.played.as_secs()) {
                Ok(message) => message,
                Err(message) => failed.insert(message).clone(),
            };
            self.menu.show(message);
            title::refresh(&mut self.menu, &self.setup);
        }
        self.next_step = None;
        self.stage = None;
        self.effects.finish();
        self.effects.still_water();
        self.sound.finish();
        failed
    }

    /// Feeds this frame's key presses to the menu or the game, then takes an
    /// auto-run step if one is due. Any key finishes the effects playing.
    pub fn update(&mut self, presses: &[Press], now: Instant) -> Flow {
        self.update_keys(presses, false, now)
    }

    /// `update`, told whether the presses are a held key's `repeat`s: those
    /// are dropped while a blow's held frame stands, so walking into a fight
    /// with a key held down still shows the blow, and during the camp's scene,
    /// so a held key does not run through his lines.
    pub fn update_keys(&mut self, presses: &[Press], repeat: bool, now: Instant) -> Flow {
        let in_scene = self
            .game
            .as_ref()
            .is_some_and(|game| game.session.scene().is_some());
        let presses = if repeat && (in_scene || self.effects.holding(now)) {
            &[]
        } else {
            presses
        };
        // A key during the player's death cuts it short and shows the account;
        // it is not also the key that leaves the account.
        let dying = self.effects.player_dying();
        if !presses.is_empty() {
            self.effects.finish();
            self.sound.finish();
        }
        let presses = if dying { &[] } else { presses };
        for &press in presses {
            if press == Press::F2 {
                self.sprites = !self.sprites;
                continue;
            }
            if press == Press::F3 {
                self.effects.still = !self.effects.still;
                continue;
            }
            if press == Press::F4 {
                self.sound.set_muted(!self.sound.muted());
                continue;
            }
            if self.press(press, now) == Flow::Exit {
                return Flow::Exit;
            }
        }
        if self.game.is_some() {
            if let Some(last) = self.last_frame {
                self.played += now.saturating_duration_since(last).min(IDLE);
            }
            self.last_frame = Some(now);
        }
        let mut running = false;
        if let Some(game) = &mut self.game {
            let session = &mut game.session;
            scene::tick(&mut self.stage, session, now, self.effects.still);
            running = session.auto().is_some();
            if running {
                let due = self.next_step.get_or_insert(now + AUTO_STEP_DELAY);
                if now >= *due {
                    session.auto_step();
                    *due = now + AUTO_STEP_DELAY;
                }
            } else {
                self.next_step = None;
            }
        }
        self.turn(now, running);
        // The floor is calm once the effects have played: a queued notice opens.
        let played = !self.effects.update(now);
        if let Some(game) = &mut self.game {
            if played {
                game.session.calm();
            }
            modes::Voice::follow(&mut self.voice, &game.session, now);
            title::checkpoint(game);
        }
        self.sound.update(now);
        let air = self
            .game
            .as_ref()
            .and_then(|game| game::air(game.session.state()));
        self.sound
            .air(air, self.effects.player_dying(), self.focused, now);
        Flow::Continue
    }

    /// Plays what this frame left behind: its effects and sounds, queued from
    /// one place whichever input made them. A run's step slides for no longer
    /// than the run waits between steps (`running`), so the auto step's pace
    /// is decided here and nowhere else.
    fn turn(&mut self, now: Instant, running: bool) {
        let Some(game) = &mut self.game else {
            return;
        };
        let session = &mut game.session;
        let pace = running.then_some(AUTO_STEP_DELAY);
        self.effects.player = game::fx::player(session.state());
        let cues = self.effects.add(session.take_fx(), now, pace);
        self.sound
            .hear_turn(&cues, session.state(), self.effects.still, running, now);
    }

    /// Hands the pointer's inputs to the session as `press` hands keys, then
    /// plays the turn they made.
    pub(crate) fn hear(&mut self, inputs: Vec<Input>, now: Instant) {
        if !inputs.is_empty() {
            self.effects.finish();
            self.sound.finish();
        }
        let mut quit = false;
        for input in inputs {
            let still = self.effects.still;
            let Some(game) = &mut self.game else {
                break;
            };
            let Some(input) = scene::hear(&mut self.stage, &game.session, input, now, still) else {
                continue;
            };
            let Some(input) = modes::Voice::hear(&mut self.voice, &game.session, input, now, still)
            else {
                continue;
            };
            quit |= game.session.handle(input) == Outcome::Quit;
        }
        self.turn(now, false);
        if quit {
            self.leave_game();
        }
    }

    fn press(&mut self, press: Press, now: Instant) -> Flow {
        let Some(game) = &mut self.game else {
            let Some(input) = map_menu(press, self.menu.typing()) else {
                return Flow::Continue;
            };
            let Some(action) = self.menu.handle(input) else {
                return Flow::Continue;
            };
            return match title::perform(&mut self.menu, &self.setup, action) {
                Some(Next::Quit) => Flow::Exit,
                Some(Next::Play {
                    character,
                    origin,
                    pronoun,
                }) => {
                    self.play(&character, origin.as_deref(), pronoun);
                    Flow::Continue
                }
                None => Flow::Continue,
            };
        };
        let session = &mut game.session;
        session.set_help_extent(crate::help::extent());
        let input = match session.keys() {
            Keys::Game => map_game(press).map(Input::Game),
            Keys::List => map_list(press).map(Input::List),
            Keys::Cursor => map_cursor(press).map(Input::Cursor),
            Keys::Any => Some(Input::Any),
            Keys::Scene => Some(Input::Scene(map_scene(press))),
            Keys::Notice => Some(Input::Notice(map_notice(press))),
        };
        // During a run any key only stops it, mapped or not.
        let input = match (input, session.auto()) {
            (Some(input), _) => input,
            (None, Some(_)) => Input::Any,
            (None, None) => return Flow::Continue,
        };
        let still = self.effects.still;
        let Some(input) = scene::hear(&mut self.stage, session, input, now, still) else {
            return Flow::Continue;
        };
        let Some(input) = modes::Voice::hear(&mut self.voice, session, input, now, still) else {
            return Flow::Continue;
        };
        if session.handle(input) == Outcome::Quit {
            self.leave_game();
        }
        Flow::Continue
    }

    /// Draws the menu or the game, and returns whatever the pointer did to the
    /// map and windows, as the same inputs keys send, for `hear` to hand over.
    pub fn show(&mut self, ui: &mut egui::Ui, now: Instant) -> Vec<Input> {
        let Some(game) = &mut self.game else {
            let seconds = (now - self.started).as_secs_f32();
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(BG))
                .show(ui, |ui| menu_view::draw(ui, &self.menu, seconds));
            return Vec::new();
        };
        // A dead character is no longer in a place: the account is a page of
        // its own, over nothing.
        // It waits for the player's death to play.
        if let Some(account) = game
            .session
            .death_panel()
            .filter(|_| !self.effects.player_dying())
        {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(BG))
                .show(ui, |ui| modes::death(ui, &account));
            self.lit_in_view = false;
            return Vec::new();
        }
        if self.sprites && self.atlas.is_none() {
            match Atlas::load(ui.ctx(), game.session.state().blueprints.tiles()) {
                Ok(atlas) => self.atlas = Some(atlas),
                Err(err) => {
                    eprintln!("No sprites: {err}");
                    self.sprites = false;
                }
            }
        }
        game.session
            .set_log_width(panels::log_cells(ui.available_width()));
        // The lift runs from the frame the player's last input was first seen;
        // a log first seen has none to play.
        let seen = game.session.log_at_input();
        let settled = now - std::time::Duration::from_secs(10);
        let mark = match self.log_mark {
            Some((was, at)) if was == seen => at,
            Some(_) => now,
            None => settled,
        };
        self.log_mark = Some((seen, mark));
        let age = (!self.effects.still).then(|| (now - mark).as_secs_f32());
        if age.is_some_and(|age| age < 0.7) {
            ui.ctx().request_repaint_after(FLICKER_FRAME);
        }
        let session = &game.session;
        let stage = self.stage;
        let voice = self.voice;
        let motion = self.effects.still;
        // The scene moves on this clock, and ends on it.
        if session.scene().is_some() {
            ui.ctx().request_repaint_after(FLICKER_FRAME);
        }
        let hovered = &mut self.hovered;
        let effects = &self.effects;
        let started = self.started;
        let mut lit_in_view = false;
        let sprites = self
            .atlas
            .as_ref()
            .filter(|_| self.sprites)
            .map(|atlas| (atlas, now - self.started));
        let mut inputs = Vec::new();
        egui::Panel::bottom("status")
            .frame(egui::Frame::new().fill(BG))
            .show_separator_line(false)
            .resizable(false)
            .exact_size(panels::STATUS_HEIGHT)
            .show(ui, |ui| panels::status(ui, session));
        egui::Panel::right("side")
            .frame(panels::side_frame())
            .show_separator_line(false)
            .resizable(false)
            .exact_size(SIDE_WIDTH)
            .show(ui, |ui| panels::side(ui, session));
        egui::Panel::bottom("log")
            .frame(panels::bottom_frame())
            .show_separator_line(false)
            .resizable(false)
            .exact_size(panels::BOTTOM_HEIGHT)
            .show(ui, |ui| inputs.extend(panels::bottom(ui, session, age)));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let response = ui.interact(rect, ui.scope_id().with("map"), Sense::CLICK);
                let layout = Layout::new(rect);
                let state = session.state();
                // The held light flickers on the frame clock, so a stopped clock is one
                // fixed frame; it is never the game's (look, slice 3).
                let flicker = Flicker::at((now - started).as_secs_f32());
                let layers = render_layers(state, layout.width, layout.height, flicker);
                let lag = effects.view_lag(state, &layers, &layout, now);
                // Eased after a scroll, the view would leave up to a tile of
                // the panel bare at its trailing edge: draw a tile of margin
                // round it, clipped to the view.
                let (layout, layers, painter) = if lag == egui::Vec2::ZERO {
                    (layout, layers, ui.painter().clone())
                } else {
                    let wide = layout.margined(state);
                    let layers = render_layers(state, wide.width, wide.height, flicker);
                    (wide, layers, ui.painter().with_clip_rect(layout.rect()))
                };
                let layout = layout.shifted(effects.shake(now) + lag);
                let visitor = layers.player.and_then(|player| {
                    let at = layers.creatures.iter().find(|c| c.who == player)?;
                    Some((at.at, at.screen))
                });
                let visitor_tile = visitor.map(|(_, screen)| screen);
                let open: Vec<_> = layers
                    .creatures
                    .iter()
                    .filter(|c| c.open)
                    .map(|c| (c.who, c.at, c.screen))
                    .collect();
                let mounted = layers.mounted.clone();
                let flames = layers.flames.clone();
                let (mut grid, light, sliding) = effects.place(layers, state, &layout, now);
                effects.ground(&mut grid, state, &layout, started, now);
                let playing = session
                    .scene()
                    .zip(stage)
                    .map(|(playing, stage)| (playing, stage.moment(playing.0, now, effects.still)));
                if let Some(((figure, _), moment)) = playing {
                    scene::stand(&mut grid, &layout, state, figure, moment);
                }
                // Where the visitor is drawn, not the tile it stands on, while it slides.
                let visitor = visitor.map(|(tile, screen)| {
                    let (x, y) = sliding
                        .iter()
                        .find(|s| s.tile == tile)
                        .map_or((screen.0 as f32, screen.1 as f32), |s| s.at);
                    (x + 0.5, y + 0.5)
                });
                let motes = effects.dust((&grid, &light), state, &layout, visitor, started, now);
                let embers =
                    effects.embers(&flames, &layout, visitor.unwrap_or_default(), started, now);
                lit_in_view = (0..layout.height).any(|y| {
                    (0..layout.width).any(|x| light.get(x, y).is_some_and(Option::is_some))
                });
                modes::mark(&mut grid, &layout, session);
                let waves = effects.waves(session.state(), &layout, now);
                map_view::draw(&painter, &layout, &grid, &light, sprites, &waves);
                map_view::draw_mounted(&painter, &layout, &mounted, sprites);
                dust::draw(&painter, &layout, &motes);
                embers::draw(&painter, &layout, &embers);
                draw_sliding(&painter, &layout, &sliding, sprites);
                modes::sleepers(&painter, state, &layout);
                effects.hover(&painter, &layout, &open, &sliding, started, now);
                effects.draw(&painter, state, &layout, &sliding, now);
                if let Some((playing, moment)) = playing {
                    scene::draw(ui, rect, &layout, state, &light, playing, moment);
                }
                if let (Some(open), Some(voice)) = (session.notice(), voice) {
                    modes::notice(
                        ui,
                        rect,
                        &layout,
                        state,
                        visitor_tile,
                        (open, voice),
                        (now, motion),
                    );
                    ui.ctx().request_repaint_after(FLICKER_FRAME);
                }
                let at = modes::pointed(session.state(), &layout, response.hover_pos());
                let moved = if at == *hovered { None } else { at };
                *hovered = at;
                inputs.extend(modes::map_pointer(session, moved, &response, at));
                modes::hover_tooltip(&response, session, at);
            });
        inputs.extend(modes::windows(ui, session, &mut self.scrolled));
        if self.effects.player_dying() && !inputs.is_empty() {
            // A click cuts the death short like a key and goes no further.
            self.effects.finish();
            inputs.clear();
        }
        self.lit_in_view = lit_in_view;
        inputs
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let events = ui.input(|input| input.events.clone());
        let now = Instant::now();
        self.focused = ui.input(|input| input.focused);
        if self.update_keys(&presses(&events), repeating(&events), now) == Flow::Exit {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        let inputs = self.show(ui, now);
        self.hear(inputs, now);
        if self.effects.update(now) {
            ui.ctx().request_repaint();
        } else if self.sprites && self.game.is_some() {
            // Animated sprites turn on the clock, not on input.
            ui.ctx().request_repaint_after(SPRITE_FRAME);
        } else if (self.game.is_none() || self.lit_in_view) && ui.input(|input| input.focused) {
            // The held light flickers on the clock, not on input; an unfocused
            // window idles.
            ui.ctx().request_repaint_after(FLICKER_FRAME);
        }
        if self
            .game
            .as_ref()
            .is_some_and(|game| game.session.auto().is_some())
        {
            ui.ctx().request_repaint_after(AUTO_STEP_DELAY);
        }
    }

    /// Closing the window mid-game saves it, like quitting. The menu that
    /// would show a failure is closing too, so it goes to stderr.
    fn on_exit(&mut self) {
        if let Some(failed) = self.leave_game() {
            eprintln!("{failed}");
        }
    }
}

#[cfg(test)]
mod capture;
#[cfg(test)]
mod hear;
#[cfg(test)]
mod mocks;
#[cfg(test)]
mod shots;
#[cfg(test)]
mod tests;
