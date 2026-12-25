//! A game in progress as a frontend drives it: the state, which mode takes the keys (play, a list, a cursor), auto-explore runs, and the status line. The rules of the keyboard flows live here once, so every frontend behaves the same; frontends only map keys and draw.

mod cursor;
mod floors;
mod lists;
mod notice;
mod play;
mod status;

use std::collections::{BTreeSet, VecDeque};

use game::{Dir, Fx, GameState, InputEvent, explore_step, rest_step, take_fx, travel_step};

use crate::crafting::{Batch, Making, Recipes};
use crate::input::{Input, SceneInput};
use crate::overlay::Overlay;
use crate::targeting::{Aiming, Chooser, Looking};
use crate::text;
#[cfg(test)]
use crate::text::LOG_PAGE;
#[cfg(test)]
use game::{FireStep, fire_step};

use floors::Entered;
pub use floors::FloorLeft;
pub use notice::Notice;

/// The remains chooser's rows, in order (`Mode::ChooseRemains`): each choice and its words;
/// `None` leaves them.
pub const REMAINS_CHOICES: [Option<game::input::RemainsChoice>; 3] = [
    Some(game::input::RemainsChoice::Take),
    Some(game::input::RemainsChoice::Bury),
    None,
];

/// What takes the keys, and what is drawn over the map.
#[derive(Debug)]
pub enum Mode {
    Play,
    Overlay(Overlay),
    /// Picking what to throw.
    Choose(Chooser),
    /// Picking a spell to cast.
    ChooseSpell(Chooser),
    /// Picking a technique to perform.
    ChooseTechnique(Chooser),
    /// At a dungeon's entrance holding landings there: the floor to start on, and the
    /// dungeon's blueprint name (`game::fix::starts`).
    ChooseStart(Chooser, String),
    /// Standing on the last life's remains: take, bury or leave them (`game::remains`).
    ChooseRemains(Chooser),
    /// The recipe list (`m`).
    ChooseRecipe(Recipes),
    /// One recipe's slots, materials picked by hand.
    Making(Making),
    Aim(Aiming),
    /// Looking around (`;`).
    Look(Looking),
    /// The help screen: only how far it is scrolled. Its rows are the
    /// frontend's (it binds the keys), so no text lives here.
    Help {
        scroll: usize,
    },
    /// The camp's scene is playing over the map (ADR 0039).
    Scene(Playing),
    /// A notice is up over the map (ADR 0039, Notices): it takes the next key.
    Notice(Notice),
}

/// Which beat of the camp's scene is on. The session's alone: no rule reads
/// it and no save holds it, so a game that skips the scene is the same game.
/// Typing, walking and fading are the frontend's, on its own clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Playing {
    beat: usize,
}

/// Which of a frontend's key maps applies now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keys {
    /// `InputEvent`s: moving and opening modes.
    Game,
    /// `OverlayInput`s: a list is up.
    List,
    /// `AimInput`s: a cursor is on the map.
    Cursor,
    /// Any key: the game is over.
    Any,
    /// `SceneInput`s: a scene is playing.
    Scene,
    /// `NoticeInput`s: a notice is up.
    Notice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Continue,
    /// The player quit, or acknowledged their death: save and leave.
    Quit,
}

/// A run of turns the player started and any key stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auto {
    Explore,
    Rest,
    /// Walking to a known tile.
    Travel((i32, i32)),
    /// Making one a turn while the materials last (`Session::batch`).
    Craft,
}

pub struct Session {
    state: GameState,
    character: String,
    mode: Mode,
    auto: Option<Auto>,
    /// The log shows its whys until the next key (`/`).
    why: bool,
    /// Lines the log is scrolled back from the newest (docs/plans/log-scroll.md);
    /// the session's, never saved, and 0 on any other key or new line.
    log_back: usize,
    /// `MessageLog::pushed` as last seen, to tell a new line.
    log_seen: u64,
    /// `pushed` when the player last pressed a key (a scroll key aside): the
    /// lines above it are fresh and the log draws them lifted.
    log_input: u64,
    /// The log strip's width in cells, told by the frontend each frame.
    log_width: usize,
    /// Inputs that took a turn or started a run (docs/plans/calibration.md).
    keypresses: u64,
    /// The step just refused with a warning (`game::step_warning`): pressed
    /// again next, it goes.
    warned: Option<Dir>,
    /// Whether the free-blow warning for a step and for a shot was shown in
    /// this fight (docs/plans/opportunity.md); a fight ends when no hostile is
    /// in view.
    told: (bool, bool),
    /// The batch `Auto::Craft` makes.
    batch: Option<Batch>,
    /// Skills (as the log names them) that rose since the Skills tab was last
    /// shown; handed to the overlay when it shows that tab. Not saved.
    grown: BTreeSet<String>,
    /// Ideas (by name) that formed since the Styles tab was last shown; handed
    /// to the overlay as `grown` is. Not saved.
    new_ideas: BTreeSet<String>,
    /// Every idea (by name) this session has known: those it started with,
    /// then each one that formed. One not in it is new and queues a notice.
    ideas_seen: BTreeSet<String>,
    /// Every carried thing the Inventory tab has listed, and what was
    /// carried when the session began; one not in it is listed under New.
    /// Not saved: a loaded game shows nothing as new.
    pack_seen: BTreeSet<game::ItemRef>,
    /// Notices queued and not yet opened, oldest first (`notice::calm`).
    notices: VecDeque<Notice>,
    /// How far the help screen can scroll, as the frontend last said.
    help_extent: usize,
    /// The floor being played, as first seen (a game resumed mid-floor counts
    /// from the resume).
    entered: Option<Entered>,
    /// Floors left and not yet handed to `take_floors`.
    floors_left: Vec<FloorLeft>,
}

impl Session {
    pub fn new(state: GameState, character: impl Into<String>) -> Self {
        let log_seen = state.log.pushed();
        let ideas_seen = game::ideas(&state)
            .into_iter()
            .map(|idea| idea.name)
            .collect();
        let pack_seen = game::inventory_view(&state)
            .into_iter()
            .map(|item| item.item)
            .collect();
        let mut session = Self {
            state,
            character: character.into(),
            mode: Mode::Play,
            auto: None,
            why: false,
            log_back: 0,
            log_seen,
            log_input: log_seen,
            log_width: text::LOG_WIDTH,
            keypresses: 0,
            warned: None,
            told: (false, false),
            batch: None,
            grown: BTreeSet::new(),
            new_ideas: BTreeSet::new(),
            ideas_seen,
            pack_seen,
            notices: VecDeque::new(),
            help_extent: 0,
            entered: None,
            floors_left: Vec::new(),
        };
        session.track_floor();
        session
    }

    /// What a person pressed that counted (docs/plans/calibration.md): an
    /// input that took a turn or started a run is one; a run's own steps,
    /// menus and panels are none. The pacing targets' unit.
    pub fn keypresses(&self) -> u64 {
        self.keypresses
    }

    /// Whether the log shows why its lines happened (`/`, until the next key).
    pub fn showing_why(&self) -> bool {
        self.why
    }

    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// The state to set a look-only switch on (`GameState.baseline`, for a
    /// shot); never a way to play, which is `submit`. A test seam: `gui`'s
    /// shots turn it on with front's `testing` feature.
    #[cfg(any(test, feature = "testing"))]
    pub fn look_state_mut(&mut self) -> &mut GameState {
        &mut self.state
    }

    /// A line in the game's log from outside the game, such as a save that
    /// failed.
    pub(crate) fn log(&mut self, message: String) {
        self.state.log.push(message);
    }

    pub fn character(&self) -> &str {
        &self.character
    }

    /// How many rows the help screen can scroll past its first screenful;
    /// the frontend, which owns the rows, says it before each key.
    pub fn set_help_extent(&mut self, extent: usize) {
        self.help_extent = extent;
        if let Mode::Help { scroll } = &mut self.mode {
            *scroll = (*scroll).min(extent);
        }
    }

    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    /// What the death panel says once the character is dead
    /// (docs/plans/legacy.md): the life as the lineage will keep it.
    pub fn death_panel(&self) -> Option<crate::text::Account> {
        if !self.state.fate.over {
            return None;
        }
        let record = game::legacy::record(&self.state, &self.character);
        let life = game::summary(&self.state.blueprints, &record);
        Some(crate::text::account(
            &self.character,
            game::death(&self.state),
            &life,
        ))
    }

    pub fn keys(&self) -> Keys {
        if self.state.fate.over {
            return Keys::Any;
        }
        match self.mode {
            Mode::Play => Keys::Game,
            Mode::Overlay(_)
            | Mode::Choose(_)
            | Mode::ChooseSpell(_)
            | Mode::ChooseTechnique(_)
            | Mode::ChooseStart(..)
            | Mode::ChooseRemains(_)
            | Mode::ChooseRecipe(_)
            | Mode::Making(_)
            | Mode::Help { .. } => Keys::List,
            Mode::Aim(_) | Mode::Look(_) => Keys::Cursor,
            Mode::Scene(_) => Keys::Scene,
            Mode::Notice(_) => Keys::Notice,
        }
    }

    /// The run in progress, if any. A frontend calls `auto_step` at its own
    /// pace while this is set, so the walk is visible.
    pub fn auto(&self) -> Option<Auto> {
        self.auto
    }

    /// One turn of the run in progress; `false` once it is over.
    pub fn auto_step(&mut self) -> bool {
        let going = match self.auto {
            Some(Auto::Explore) => explore_step(&mut self.state),
            Some(Auto::Rest) => rest_step(&mut self.state),
            Some(Auto::Travel(to)) => travel_step(&mut self.state, to),
            Some(Auto::Craft) => self.batch_step(),
            None => false,
        };
        if !going || self.state.fate.over {
            self.auto = None;
        }
        self.queue_ideas();
        self.track_floor();
        self.snap_log();
        self.auto.is_some()
    }

    /// A new line puts the log back at the newest: the player is acting, and
    /// a log that stayed scrolled while the world moved would hide danger.
    fn snap_log(&mut self) {
        let pushed = self.state.log.pushed();
        if pushed != self.log_seen {
            self.log_seen = pushed;
            self.log_back = 0;
        }
    }

    /// Lines the log is scrolled back from the newest (0 is the newest).
    pub fn log_back(&self) -> usize {
        self.log_back
    }

    /// How many log lines lie before the first one `text::log` shows for
    /// `rows` rows, for the box's title.
    pub fn log_older(&self, rows: usize) -> usize {
        text::log_older(&self.state, rows, self.log_width, self.why, self.left_off())
    }

    /// How many of the newest lines the log strip leaves off: those it is
    /// scrolled back past, or those a playing scene has not said yet (the
    /// game logged them all at its start).
    fn left_off(&self) -> usize {
        self.unsaid().unwrap_or(self.log_back)
    }

    /// While a scene plays, its beats after the current one. Their lines are
    /// the log's newest: arriving logs them last.
    fn unsaid(&self) -> Option<usize> {
        self.scene()
            .map(|(scene, beat)| scene.beats.len().saturating_sub(beat + 1))
    }

    /// While a scene plays, how many of the log's first lines are played:
    /// those before it, and its beats up to and including the current one.
    pub fn log_played(&self) -> Option<usize> {
        self.unsaid()
            .map(|unsaid| self.state.log.len().saturating_sub(unsaid))
    }

    /// The scene playing and its current beat: what a frontend draws.
    pub fn scene(&self) -> Option<(&game::Scene, usize)> {
        let Mode::Scene(playing) = self.mode else {
            return None;
        };
        let scene = game::camp::camp(&self.state.blueprints)?.scene()?;
        Some((scene, playing.beat))
    }

    /// Starts at the camp scene's first beat, if it has one: for a lineage's
    /// first character, arriving (`title::start`).
    pub(crate) fn open_scene(&mut self) {
        let camp = game::camp::camp(&self.state.blueprints);
        if camp.and_then(|camp| camp.scene()).is_some() {
            self.mode = Mode::Scene(Playing { beat: 0 });
        }
    }

    /// After the last beat, `Leave`, comes play.
    fn handle_scene(&mut self, input: SceneInput) {
        let Some((scene, beat)) = self.scene() else {
            return;
        };
        let next = beat + 1;
        self.mode = match input {
            SceneInput::Continue if next < scene.beats.len() => Mode::Scene(Playing { beat: next }),
            SceneInput::Continue | SceneInput::Skip => Mode::Play,
        };
    }

    /// The frontend tells the log strip's width in cells (rail included), so
    /// lines wrap and a page counts the lines it shows.
    pub fn set_log_width(&mut self, width: usize) {
        self.log_width = width;
    }

    /// The log, for a frontend's shots to lay a thread the bracket would have
    /// marked (a saved game keeps no marks). Nothing in play calls it: a test
    /// seam, like `look_state_mut`.
    #[cfg(any(test, feature = "testing"))]
    pub fn log_mut(&mut self) -> &mut game::MessageLog {
        &mut self.state.log
    }

    /// How many lines the log had pushed at the player's last input: it
    /// changes at each input, so a frontend times its lift of the new lines
    /// from the frame it sees this change.
    pub fn log_at_input(&self) -> u64 {
        self.log_input
    }

    /// The log's last `rows` rows as drawn: rail, class, freshness and text.
    pub fn log_view(&self, rows: usize) -> Vec<text::LogRow> {
        text::log_rows(
            &self.state,
            rows,
            self.log_width,
            self.why,
            self.left_off(),
            self.log_input,
        )
    }

    pub fn stop_auto(&mut self) {
        self.auto = None;
    }

    /// The effects since the last call (flights, damage, deaths), for the
    /// frontend to animate. The world has already moved on. A sign seen
    /// queues its notice here, as every effect passes through once.
    pub fn take_fx(&mut self) -> Vec<Fx> {
        let fx = take_fx(&mut self.state);
        for effect in &fx {
            match effect {
                Fx::Grew { skill, .. } => {
                    self.grown.insert(skill.clone());
                }
                &Fx::Sign { at } => self.queue_sign(at),
                _ => {}
            }
        }
        fx
    }

    /// The notice up, if one is: what a frontend draws.
    pub fn notice(&self) -> Option<&Notice> {
        match &self.mode {
            Mode::Notice(notice) => Some(notice),
            _ => None,
        }
    }

    /// Any input during a run only stops it.
    pub fn handle(&mut self, input: Input) -> Outcome {
        let outcome = self.handle_input(input);
        self.queue_ideas();
        self.track_floor();
        self.snap_log();
        outcome
    }

    fn handle_input(&mut self, input: Input) -> Outcome {
        // A scene hears its own two inputs only; nothing reaches the game.
        if matches!(self.mode, Mode::Scene(_)) {
            if let Input::Scene(input) = input {
                self.handle_scene(input);
            }
            return Outcome::Continue;
        }
        // So does a notice: every key is consumed (ADR 0039, Notices).
        if matches!(self.mode, Mode::Notice(_)) {
            if let Input::Notice(input) = input {
                self.handle_notice(input);
            }
            return Outcome::Continue;
        }
        // `/` shows the whys; any other key puts them away again.
        self.why = input == Input::Game(InputEvent::Why);
        // Only the two scroll keys leave the log where it is.
        if !matches!(
            input,
            Input::Game(InputEvent::LogBack | InputEvent::LogForward)
        ) {
            self.log_back = 0;
            self.log_input = self.state.log.pushed();
        }
        // A warning holds for the very next key only.
        let warned = self.warned.take();
        if game::intents(&self.state).is_empty() {
            self.told = (false, false);
        }
        if self.auto.take().is_some() {
            return Outcome::Continue;
        }
        let before = self.state.now;
        if self.state.fate.over {
            return Outcome::Quit;
        }
        let outcome = match input {
            Input::Game(event) => self.handle_game(event, warned),
            Input::List(input) => {
                self.handle_list(input);
                Outcome::Continue
            }
            Input::Cursor(input) => {
                self.handle_cursor(input);
                Outcome::Continue
            }
            Input::TravelTo(to) => {
                if matches!(self.mode, Mode::Play) {
                    self.auto = Some(Auto::Travel(to));
                }
                Outcome::Continue
            }
            Input::Any | Input::Scene(_) | Input::Notice(_) => Outcome::Continue,
        };
        if let Mode::Overlay(overlay) = &mut self.mode {
            overlay.take_grown(&mut self.grown);
            overlay.take_new_ideas(&mut self.new_ideas);
            overlay.take_new_items(&game::inventory_view(&self.state), &mut self.pack_seen);
        }
        if self.state.now != before || self.auto.is_some() {
            self.keypresses += 1;
        }
        if self.state.fate.over {
            self.mode = Mode::Play;
        }
        outcome
    }
}

#[cfg(test)]
mod tests;
