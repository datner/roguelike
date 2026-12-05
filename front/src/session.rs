//! A game in progress as a frontend drives it: the state, which mode takes the keys (play, a list, a cursor), auto-explore and practice runs, and the status line. The rules of the keyboard flows live here once, so every frontend behaves the same; frontends only map keys and draw.

use std::collections::BTreeSet;

use game::{
    Dir, FireStep, Fx, GameState, InputEvent, PlayerAction, Shot, cycle_explore_items,
    explore_step, fire_step, phases, practice_step, rest_step, spells, step_opportunists,
    step_warning, take_fx, take_turn, techniques, throwables, travel_step, wait_refusal,
};

use crate::crafting::{Batch, CraftAction, Making, Recipes, batch_action};
use crate::input::{Input, OverlayInput, SceneInput};
use crate::overlay::{Overlay, OverlayAction, Tab, Views};
use crate::targeting::{self, AimAction, Aiming, Chooser, ChooserAction, LookAction, Looking};
use crate::text;
#[cfg(test)]
use crate::text::LOG_PAGE;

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
    /// At camp: picking the phase to wait for.
    ChoosePhase(Chooser),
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
    Practice,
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
    /// How far the help screen can scroll, as the frontend last said.
    help_extent: usize,
    /// The floor being played, as first seen (a game resumed mid-floor counts
    /// from the resume).
    entered: Option<Entered>,
    /// Floors left and not yet handed to `take_floors`.
    floors_left: Vec<FloorLeft>,
}

/// The floor the player is on: where, and the numbers it is measured from.
#[derive(Debug)]
struct Entered {
    dungeon: String,
    phase: String,
    depth: u32,
    /// `Session::keypresses` on arrival.
    keypresses: u64,
    hp_in: u32,
    /// Health and ceiling at the last look.
    last_hp: u32,
    max_hp: u32,
}

/// One floor left, a line of the owner's `floors.csv` (docs/plans/bot-bracket.md):
/// what calibrates the competent bot tier against the owner's own play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloorLeft {
    pub character: String,
    /// The origin's key; empty for a character made without one.
    pub origin: String,
    pub dungeon: String,
    pub phase: String,
    pub depth: u32,
    pub keypresses: u64,
    pub hp_lost: u32,
    pub max_hp: u32,
    /// What killed the character; `None` when the floor was left by stairs.
    pub died_to: Option<String>,
}

impl Session {
    pub fn new(state: GameState, character: impl Into<String>) -> Self {
        let log_seen = state.log.pushed();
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
        if !self.state.game_over {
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
        if self.state.game_over {
            return Keys::Any;
        }
        match self.mode {
            Mode::Play => Keys::Game,
            Mode::Overlay(_)
            | Mode::Choose(_)
            | Mode::ChooseSpell(_)
            | Mode::ChooseTechnique(_)
            | Mode::ChoosePhase(_)
            | Mode::ChooseRecipe(_)
            | Mode::Making(_)
            | Mode::Help { .. } => Keys::List,
            Mode::Aim(_) | Mode::Look(_) => Keys::Cursor,
            Mode::Scene(_) => Keys::Scene,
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
            Some(Auto::Practice) => practice_step(&mut self.state),
            Some(Auto::Rest) => rest_step(&mut self.state),
            Some(Auto::Travel(to)) => travel_step(&mut self.state, to),
            Some(Auto::Craft) => self.batch_step(),
            None => false,
        };
        if !going || self.state.game_over {
            self.auto = None;
        }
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
        let scene = self.state.blueprints.camp()?.scene()?;
        Some((scene, playing.beat))
    }

    /// Starts at the camp scene's first beat, if it has one: for a lineage's
    /// first character, arriving (`title::start`).
    pub(crate) fn open_scene(&mut self) {
        let camp = self.state.blueprints.camp();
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
    /// frontend to animate. The world has already moved on.
    pub fn take_fx(&mut self) -> Vec<Fx> {
        let fx = take_fx(&mut self.state);
        for effect in &fx {
            if let Fx::Grew { skill, .. } = effect {
                self.grown.insert(skill.clone());
            }
        }
        fx
    }

    /// Any input during a run only stops it.
    pub fn handle(&mut self, input: Input) -> Outcome {
        let outcome = self.handle_input(input);
        self.track_floor();
        self.snap_log();
        outcome
    }

    /// Notes where the player stands after a key or a run's step: a floor
    /// left by stairs, or the character's death, closes the floor's line
    /// (`FloorLeft`). Health and the floor's keypresses are read as they stood
    /// at the last look, so the stairs' own turn counts to the floor it left.
    fn track_floor(&mut self) {
        let sheet = game::character_sheet(&self.state);
        let here = match &self.state.place {
            game::Place::Floor {
                dungeon,
                phase,
                floor,
                ..
            } => Some((dungeon.clone(), phase.clone(), *floor)),
            game::Place::Camp => None,
        };
        let died = self.state.game_over;
        let same = self
            .entered
            .as_ref()
            .map(|e| (&e.dungeon, &e.phase, e.depth))
            == here.as_ref().map(|(d, p, f)| (d, p, *f));
        if let Some(entered) = self.entered.take_if(|_| died || !same) {
            let died_to = died
                .then(|| game::death(&self.state).map(|death| death.killer.clone()))
                .flatten()
                .or_else(|| died.then(|| "unknown".to_string()));
            let origin = game::legacy::record(&self.state, &self.character)
                .origin
                .unwrap_or_default();
            let hp_left = if died { 0 } else { entered.last_hp };
            self.floors_left.push(FloorLeft {
                character: self.character.clone(),
                origin,
                dungeon: entered.dungeon,
                phase: entered.phase,
                depth: entered.depth,
                keypresses: self.keypresses - entered.keypresses,
                hp_lost: entered.hp_in.saturating_sub(hp_left),
                max_hp: entered.max_hp,
                died_to,
            });
        }
        if died {
            return;
        }
        let hp = u32::try_from(sheet.health).unwrap_or(0);
        let max_hp = u32::try_from(sheet.max_health).unwrap_or(0);
        match (&mut self.entered, here) {
            (Some(entered), _) => {
                entered.last_hp = hp;
                entered.max_hp = max_hp;
            }
            (None, Some((dungeon, phase, depth))) => {
                self.entered = Some(Entered {
                    dungeon,
                    phase,
                    depth,
                    keypresses: self.keypresses,
                    hp_in: hp,
                    last_hp: hp,
                    max_hp,
                });
            }
            (None, None) => {}
        }
    }

    /// The floors left since the last call, for the frontend's `floors.csv`
    /// (`saves::record_floors`). A floor still being played is not among them.
    pub fn take_floors(&mut self) -> Vec<FloorLeft> {
        std::mem::take(&mut self.floors_left)
    }

    fn handle_input(&mut self, input: Input) -> Outcome {
        // A scene hears its own two inputs only; nothing reaches the game.
        if matches!(self.mode, Mode::Scene(_)) {
            if let Input::Scene(input) = input {
                self.handle_scene(input);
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
        if self.state.game_over {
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
            Input::Any | Input::Scene(_) => Outcome::Continue,
        };
        if let Mode::Overlay(overlay) = &mut self.mode {
            overlay.take_grown(&mut self.grown);
        }
        if self.state.now != before || self.auto.is_some() {
            self.keypresses += 1;
        }
        if self.state.game_over {
            self.mode = Mode::Play;
        }
        outcome
    }

    /// `warned`: the step refused by the previous key, if it was one.
    fn handle_game(&mut self, event: InputEvent, warned: Option<Dir>) -> Outcome {
        if !matches!(self.mode, Mode::Play) {
            return Outcome::Continue;
        }
        let state = &mut self.state;
        match event {
            InputEvent::Quit => return Outcome::Quit,
            // A step into a coming blow is refused once, with the warning.
            InputEvent::Move(dir) => match step_warning(state, dir) {
                Some(warning) if warned != Some(dir) => {
                    state.log.push(warning);
                    self.warned = Some(dir);
                }
                _ => {
                    let blows = step_opportunists(state, dir);
                    if blows.is_empty() || self.told.0 {
                        take_turn(state, PlayerAction::Move(dir));
                    } else {
                        // Once a fight: the same key again goes, and so does
                        // every later provoking step.
                        self.told.0 = true;
                        state.log.push(text::provoke_warning(&blows, true));
                    }
                }
            },
            InputEvent::Wait => take_turn(state, PlayerAction::Wait),
            InputEvent::PickUp => take_turn(state, PlayerAction::PickUp),
            InputEvent::Descend => take_turn(state, PlayerAction::Descend),
            InputEvent::Close => take_turn(state, PlayerAction::Close),
            InputEvent::Sprint => take_turn(state, PlayerAction::Sprint),
            InputEvent::Ascend => take_turn(state, PlayerAction::Ascend),
            InputEvent::Explore => self.auto = Some(Auto::Explore),
            InputEvent::Practice => self.auto = Some(Auto::Practice),
            InputEvent::Why => {}
            InputEvent::LogBack => {
                self.log_back = text::log_page_back(state, self.log_width, self.why, self.log_back);
            }
            InputEvent::LogForward => {
                self.log_back =
                    text::log_page_forward(state, self.log_width, self.why, self.log_back);
            }
            InputEvent::Help => self.mode = Mode::Help { scroll: 0 },
            InputEvent::Rest => self.auto = Some(Auto::Rest),
            InputEvent::Look => {
                if let Some(looking) = Looking::new(state) {
                    self.mode = Mode::Look(looking);
                }
            }
            InputEvent::CycleExploreItems => cycle_explore_items(state),
            InputEvent::Inventory => self.mode = Mode::Overlay(Overlay::new(Tab::Inventory)),
            InputEvent::Equipment => self.mode = Mode::Overlay(Overlay::new(Tab::Equipment)),
            InputEvent::Skills => self.mode = Mode::Overlay(Overlay::new(Tab::Skills)),
            InputEvent::Styles => self.mode = Mode::Overlay(Overlay::new(Tab::Styles)),
            InputEvent::Throw => self.mode = start_throw(state),
            InputEvent::Fire => self.mode = start_fire(state),
            InputEvent::Cast => self.mode = start_cast(state),
            InputEvent::Techniques => self.mode = start_techniques(state),
            InputEvent::WaitForPhase => self.mode = start_waiting(state),
            InputEvent::Craft => self.mode = start_crafting(state),
        }
        Outcome::Continue
    }

    fn handle_list(&mut self, input: OverlayInput) {
        let state = &mut self.state;
        match &mut self.mode {
            Mode::Overlay(overlay) => {
                let views = Views::of(state);
                match overlay.handle(input, &views.contents()) {
                    Some(OverlayAction::Close) => self.mode = Mode::Play,
                    Some(OverlayAction::Act(action)) => take_turn(state, action),
                    None => {}
                }
            }
            Mode::Choose(chooser) => {
                let items: Vec<_> = throwables(state).iter().map(|i| i.item).collect();
                match chooser.handle(input, &items) {
                    Some(ChooserAction::Cancel) => self.mode = Mode::Play,
                    Some(ChooserAction::Pick(item)) => {
                        self.mode = aim_or_play(state, Shot::Throw(item));
                    }
                    None => {}
                }
            }
            Mode::ChooseSpell(chooser) => {
                let listed = spells(state);
                let refs: Vec<_> = listed.iter().map(|spell| spell.spell).collect();
                match chooser.handle(input, &refs) {
                    Some(ChooserAction::Cancel) => self.mode = Mode::Play,
                    Some(ChooserAction::Pick(spell)) => {
                        // A spell that can't be cast keeps the list up,
                        // with the reason in the log.
                        if let Some(aiming) = Aiming::new(state, Shot::Cast(spell)) {
                            self.mode = Mode::Aim(aiming);
                        } else if let Some(why) = listed
                            .into_iter()
                            .find(|listed| listed.spell == spell)
                            .and_then(|listed| listed.preview.blocked)
                        {
                            state.log.push(why);
                        }
                    }
                    None => {}
                }
            }
            Mode::ChooseTechnique(chooser) => {
                let listed = techniques(state);
                let refs: Vec<_> = listed.iter().map(|listed| listed.technique).collect();
                match chooser.handle(input, &refs) {
                    Some(ChooserAction::Cancel) => self.mode = Mode::Play,
                    Some(ChooserAction::Pick(technique)) => {
                        // As with spells: one that can't be performed keeps
                        // the list up, with the reason in the log.
                        if let Some(aiming) = Aiming::new(state, Shot::Technique(technique)) {
                            self.mode = Mode::Aim(aiming);
                        } else if let Some(why) = listed
                            .into_iter()
                            .find(|listed| listed.technique == technique)
                            .and_then(|listed| listed.blocked)
                        {
                            state.log.push(why);
                        }
                    }
                    None => {}
                }
            }
            Mode::ChoosePhase(chooser) => {
                let indices: Vec<u32> = (0..).take(phases(state).len()).collect();
                match chooser.handle(input, &indices) {
                    Some(ChooserAction::Cancel) => self.mode = Mode::Play,
                    Some(ChooserAction::Pick(phase)) => {
                        let refused = usize::try_from(phase)
                            .ok()
                            .and_then(|i| phases(state).into_iter().nth(i))
                            .and_then(|view| view.refused);
                        // A refused phase keeps the list up, its reason logged.
                        match refused {
                            Some(why) => state.log.push(why),
                            None => {
                                take_turn(state, PlayerAction::WaitForPhase(phase));
                                self.mode = Mode::Play;
                            }
                        }
                    }
                    None => {}
                }
            }
            Mode::ChooseRecipe(list) => {
                let action = list.handle(input, state);
                self.craft(action);
            }
            Mode::Making(making) => {
                let action = making.handle(input, state);
                self.craft(action);
            }
            Mode::Help { scroll } => match input {
                OverlayInput::Up => *scroll = scroll.saturating_sub(1),
                OverlayInput::Down => *scroll = (*scroll + 1).min(self.help_extent),
                OverlayInput::Close => self.mode = Mode::Play,
                _ => {}
            },
            Mode::Play | Mode::Aim(_) | Mode::Look(_) | Mode::Scene(_) => {}
        }
    }

    /// Does what the recipe list or a recipe's slots asked. A craft that
    /// can't go ahead keeps them up, the reason in the log.
    fn craft(&mut self, action: Option<CraftAction>) {
        match action {
            None => {}
            Some(CraftAction::Close) => self.mode = Mode::Play,
            Some(CraftAction::Back) => self.mode = Mode::ChooseRecipe(Recipes::default()),
            Some(CraftAction::Open(making)) => self.mode = Mode::Making(making),
            Some(CraftAction::Make(action)) => take_turn(&mut self.state, action),
            Some(CraftAction::Batch(batch)) => {
                self.batch = Some(batch);
                self.auto = Some(Auto::Craft);
                self.mode = Mode::Play;
            }
        }
    }

    /// One craft of the batch; false once it can't go on (a kept kind ran
    /// out, or the craft was refused, its reason in the log).
    fn batch_step(&mut self) -> bool {
        let Some(batch) = &self.batch else {
            return false;
        };
        let Some(action) = batch_action(&self.state, batch) else {
            self.state.log.push("You have run out of what you picked.");
            return false;
        };
        let before = self.state.now;
        take_turn(&mut self.state, action);
        self.state.now != before
    }

    fn handle_cursor(&mut self, input: crate::input::AimInput) {
        let state = &mut self.state;
        match &mut self.mode {
            Mode::Look(looking) => match looking.handle(input, state) {
                Some(LookAction::Done) => self.mode = Mode::Play,
                Some(LookAction::Travel(to)) => {
                    self.mode = Mode::Play;
                    self.auto = Some(Auto::Travel(to));
                }
                None => {}
            },
            Mode::Aim(aiming) => match aiming.handle(input, state) {
                Some(AimAction::Cancel) => self.mode = Mode::Play,
                Some(AimAction::Take(action)) => {
                    // A shot that gives free blows is held once a fight, the
                    // cursor kept up, with the warning in the log.
                    let blows = if self.told.1 {
                        Vec::new()
                    } else {
                        game::aim(state, aiming.shot(), aiming.cursor())
                            .map(|shot| shot.provokes)
                            .unwrap_or_default()
                    };
                    if blows.is_empty() {
                        // A refused throw (out of range, unseen) keeps the cursor
                        // up, with the reason in the log, so it can be nudged.
                        let before = state.now;
                        take_turn(state, action);
                        if state.now != before || state.game_over {
                            self.mode = Mode::Play;
                        }
                    } else {
                        self.told.1 = true;
                        state.log.push(text::provoke_warning(&blows, false));
                    }
                }
                None => {}
            },
            Mode::Play
            | Mode::Overlay(_)
            | Mode::Choose(_)
            | Mode::ChooseSpell(_)
            | Mode::ChooseTechnique(_)
            | Mode::ChoosePhase(_)
            | Mode::ChooseRecipe(_)
            | Mode::Making(_)
            | Mode::Help { .. }
            | Mode::Scene(_) => {}
        }
    }

    /// The status line: what an aimed shot would do, what is under the look
    /// cursor, the death notice, or the seed and turn.
    pub fn status(&self) -> String {
        crate::text::flat(&self.status_row())
    }

    /// The keys worth naming now, as actions; the frontend finds each one's key.
    pub fn prompts(&self) -> Vec<crate::prompt::Prompt> {
        crate::prompt::prompts(
            &self.mode,
            &game::underfoot(&self.state),
            self.state.game_over,
        )
    }

    /// `status` as a row, its labels quiet.
    pub fn status_row(&self) -> crate::text::Row {
        let state = &self.state;
        let said = |text: String| vec![crate::text::Seg::Plain(text)];
        match &self.mode {
            Mode::Aim(aiming) => said(targeting::status(state, aiming)),
            Mode::Look(looking) => said(targeting::look_status(state, looking)),
            _ if state.game_over => said(format!("{} is dead. Any key: title.", self.character)),
            _ => crate::text::status(state),
        }
    }
}

fn aim_or_play(state: &GameState, shot: Shot) -> Mode {
    Aiming::new(state, shot).map_or(Mode::Play, Mode::Aim)
}

/// Pressing fire: aim if an arrow is ready, nock one first (a turn) if only
/// the pack has them, otherwise say why not.
fn start_fire(state: &mut GameState) -> Mode {
    match fire_step(state) {
        FireStep::Aim => aim_or_play(state, Shot::Fire),
        FireStep::Nock(arrow) => {
            take_turn(state, PlayerAction::Nock(arrow));
            Mode::Play
        }
        FireStep::Cannot(why) => {
            state.log.push(why);
            Mode::Play
        }
    }
}

/// Straight to aiming with the only throwable; a list if there are several;
/// a log line if there is none.
fn start_throw(state: &mut GameState) -> Mode {
    let mut options = throwables(state);
    match options.len() {
        0 => {
            state.log.push("You have nothing to throw.");
            Mode::Play
        }
        1 => aim_or_play(state, Shot::Throw(options.remove(0).item)),
        _ => Mode::Choose(Chooser::default()),
    }
}

/// The spell list, even for one spell, since it shows what each costs or why
/// it can't be cast; a log line if the player knows none.
fn start_cast(state: &mut GameState) -> Mode {
    if spells(state).is_empty() {
        state.log.push("You know no spells.");
        return Mode::Play;
    }
    Mode::ChooseSpell(Chooser::default())
}

/// The technique list, like the spell list; a log line if the player knows
/// none.
fn start_techniques(state: &mut GameState) -> Mode {
    if techniques(state).is_empty() {
        state.log.push("You know no techniques.");
        return Mode::Play;
    }
    Mode::ChooseTechnique(Chooser::default())
}

/// The recipe list; a log line if the player knows none.
fn start_crafting(state: &mut GameState) -> Mode {
    if game::recipes(state).is_empty() {
        state.log.push("You know no recipes.");
        return Mode::Play;
    }
    Mode::ChooseRecipe(Recipes::default())
}

/// The phase list at camp, starting on the phase already chosen; elsewhere
/// a log line saying why not.
fn start_waiting(state: &mut GameState) -> Mode {
    if let Some(why) = wait_refusal(state) {
        state.log.push(why);
        return Mode::Play;
    }
    let mut chooser = Chooser::default();
    let chosen = phases(state).iter().position(|phase| phase.chosen);
    let indices: Vec<u32> = (0..).take(phases(state).len()).collect();
    chooser.handle(
        crate::input::OverlayInput::Focus(chosen.unwrap_or(0)),
        &indices,
    );
    Mode::ChoosePhase(chooser)
}

#[cfg(test)]
mod tests;
