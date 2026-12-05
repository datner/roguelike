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
mod tests {
    use game::{Dir, Tick};

    use super::*;
    use crate::input::{AimInput, OverlayInput};
    use crate::tests::state;

    fn session() -> Session {
        Session::new(state(), "hero")
    }

    fn last_log(session: &Session) -> String {
        // Reads past a hint line, as `game`'s `testkit::last_log` does: the shipped hints
        // may follow what happened.
        session
            .state()
            .log
            .recent_with_kind(usize::MAX / 2)
            .find(|(_, _, kind)| *kind != game::LineKind::Hint)
            .map(|(line, ..)| line.clone())
            .unwrap_or_default()
    }

    /// The wanderer (who knows the arrow) carrying these, by blueprint.
    fn carrying(things: &[&str]) -> Session {
        let mut state = state();
        for thing in things {
            game::testing::give(&mut state, thing).unwrap();
        }
        Session::new(state, "hero")
    }

    fn carried(session: &Session, noun: &str) -> usize {
        game::inventory_view(session.state())
            .iter()
            .filter(|item| item.name == noun)
            .count()
    }

    /// Opens the inventory with the row named `noun` focused.
    fn focus_carried(session: &mut Session, noun: &str) {
        let row = game::inventory_view(session.state())
            .iter()
            .position(|item| item.name == noun)
            .expect("carried");
        session.handle(Input::Game(InputEvent::Inventory));
        session.handle(Input::List(OverlayInput::Focus(row)));
    }

    fn inventory_hint(session: &Session) -> &'static str {
        let Mode::Overlay(overlay) = session.mode() else {
            panic!("no overlay");
        };
        let views = crate::overlay::Views::of(session.state());
        overlay.view(&views.contents()).hint
    }

    #[test]
    fn x_takes_a_thing_apart_from_the_inventory_every_time() {
        let mut session = carrying(&["CrudeBow", "RustyKnife", "RustyKnife"]);
        focus_carried(&mut session, "crude bow");
        assert!(inventory_hint(&session).contains("x take apart"));
        let Mode::Overlay(overlay) = session.mode() else {
            panic!("no overlay");
        };
        let views = crate::overlay::Views::of(session.state());
        let labels: Vec<_> = overlay
            .actions(&views.contents())
            .into_iter()
            .map(|(label, _)| label)
            .collect();
        assert_eq!(labels, ["Equip", "Take apart", "Drop"]);
        let before = session.state().now;
        session.handle(Input::List(OverlayInput::Salvage));
        assert!(session.state().now > before, "a turn is spent");
        assert_eq!(carried(&session, "crude bow"), 0);
        assert_eq!(carried(&session, "sapling"), 1);

        // The knife teaches once; the second is refused, in the voice, for free.
        for turn_spent in [true, false] {
            session.handle(Input::List(OverlayInput::Close));
            focus_carried(&mut session, "rusty knife");
            let before = session.state().now;
            session.handle(Input::List(OverlayInput::Salvage));
            assert_eq!(session.state().now > before, turn_spent);
        }
        assert_eq!(carried(&session, "rusty knife"), 1);
        assert_eq!(
            last_log(&session),
            "It is scrap already. Apart, it would be smaller scrap."
        );
    }

    #[test]
    fn m_lists_the_recipes_and_enter_makes_one_with_what_fits() {
        let mut session = carrying(&["Sapling", "Flint"]);
        session.handle(Input::Game(InputEvent::Craft));
        assert!(matches!(session.mode(), Mode::ChooseRecipe(_)));
        let before = session.state().now;
        session.handle(Input::List(OverlayInput::Select));
        assert!(session.state().now > before, "making takes time");
        assert!(
            last_log(&session).starts_with("You make "),
            "{}",
            last_log(&session)
        );
        assert_eq!(
            (carried(&session, "sapling"), carried(&session, "flint")),
            (0, 0)
        );
        assert!(
            matches!(session.mode(), Mode::ChooseRecipe(_)),
            "the list stays up"
        );
        // Nothing left to make it from: refused, the reason logged, no time.
        let before = session.state().now;
        session.handle(Input::List(OverlayInput::Select));
        assert_eq!(session.state().now, before);
        assert_eq!(
            last_log(&session),
            "You have nothing flexible for the shaft."
        );
    }

    #[test]
    fn a_slot_takes_the_material_picked_for_it() {
        let mut session = carrying(&["Sapling", "Flint", "GoblinBone"]);
        session.handle(Input::Game(InputEvent::Craft));
        session.handle(Input::List(OverlayInput::SwitchTab));
        assert!(matches!(session.mode(), Mode::Making(_)));
        // The head, then past "the first that fits" (flint) to the bone.
        session.handle(Input::List(OverlayInput::Down));
        session.handle(Input::List(OverlayInput::Right));
        session.handle(Input::List(OverlayInput::Right));
        let Mode::Making(making) = session.mode() else {
            panic!("the slots are up");
        };
        assert_eq!(
            making.picked(session.state())[1].as_deref(),
            Some("the goblin bone")
        );
        session.handle(Input::List(OverlayInput::Select));
        assert_eq!(
            (carried(&session, "flint"), carried(&session, "goblin bone")),
            (1, 0)
        );
        session.handle(Input::List(OverlayInput::Close));
        assert!(
            matches!(session.mode(), Mode::ChooseRecipe(_)),
            "back to the list"
        );
    }

    #[test]
    fn a_batch_makes_one_a_turn_until_the_materials_run_out() {
        let mut session = carrying(&["Sapling", "Sapling", "Sapling", "Flint", "Flint"]);
        session.handle(Input::Game(InputEvent::Craft));
        session.handle(Input::List(OverlayInput::Batch));
        assert_eq!(session.auto(), Some(Auto::Craft));
        while session.auto_step() {}
        assert_eq!(
            (carried(&session, "sapling"), carried(&session, "flint")),
            (1, 0)
        );
        assert_eq!(session.auto(), None);
    }

    #[test]
    fn m_knowing_no_recipe_says_so() {
        let mut session = Session::new(crate::tests::state_as("Duelist"), "hero");
        session.handle(Input::Game(InputEvent::Craft));
        assert!(matches!(session.mode(), Mode::Play));
        assert_eq!(last_log(&session), "You know no recipes.");
    }

    fn verbs(session: &Session) -> Vec<&'static str> {
        session.prompts().iter().map(|p| p.verb).collect()
    }

    #[test]
    fn at_camp_the_prompts_name_the_phase_and_help_and_on_an_entrance_enter() {
        let mut session = session();
        assert_eq!(
            session.prompts().first().map(|p| p.action),
            Some(Input::Game(InputEvent::WaitForPhase))
        );
        assert_eq!(verbs(&session).last(), Some(&"help"));
        // Round the tents to the caves' entrance (data/camp.ron); one step
        // short of it there is nothing to enter.
        for (dir, steps) in [(Dir::N, 2), (Dir::E, 22)] {
            for _ in 0..steps {
                session.handle(Input::Game(InputEvent::Move(dir)));
            }
        }
        assert!(!verbs(&session).contains(&"enter"));
        session.handle(Input::Game(InputEvent::Move(Dir::N)));
        let prompts = session.prompts();
        assert_eq!(prompts[0].action, Input::Game(InputEvent::Descend));
        assert_eq!(prompts[0].verb, "enter");
    }

    #[test]
    fn over_an_item_the_first_prompt_is_pick_up_and_on_a_floor_stairs_come_first() {
        let mut session = carrying(&["Flint"]);
        session.handle(Input::Game(InputEvent::Inventory));
        focus_carried(&mut session, "flint");
        session.handle(Input::List(OverlayInput::Drop));
        session.handle(Input::List(OverlayInput::Close));
        assert!(matches!(session.mode(), Mode::Play));
        assert_eq!(
            session.prompts().first().map(|p| p.action),
            Some(Input::Game(InputEvent::PickUp))
        );
        assert!(verbs(&session).len() <= crate::prompt::MOST);
    }

    #[test]
    fn with_a_cursor_up_the_prompts_are_the_cursors() {
        let mut session = session();
        session.handle(Input::Game(InputEvent::Look));
        if matches!(session.mode(), Mode::Look(_)) {
            assert!(
                session
                    .prompts()
                    .iter()
                    .all(|p| matches!(p.action, Input::Cursor(_)))
            );
        }
    }

    #[test]
    fn w_at_camp_lists_the_phases_and_picking_one_waits_for_it() {
        let mut session = session();
        assert_eq!(session.state().place, game::Place::Camp);
        session.handle(Input::Game(InputEvent::WaitForPhase));
        let Mode::ChoosePhase(chooser) = session.mode() else {
            panic!("the phase list is up");
        };
        assert_eq!(chooser.selected(), 0, "on the phase already chosen");
        let before = session.state().now;
        session.handle(Input::List(OverlayInput::Down));
        session.handle(Input::List(OverlayInput::Select));
        assert!(matches!(session.mode(), Mode::Play));
        assert_eq!(session.state().phase, "Embers");
        assert!(session.state().now > before, "waiting takes a turn");
    }

    #[test]
    fn a_dive_after_waiting_is_in_that_phase_and_the_status_names_its_lean() {
        let mut session = session();
        session.handle(Input::Game(InputEvent::WaitForPhase));
        session.handle(Input::List(OverlayInput::Down));
        session.handle(Input::List(OverlayInput::Select));
        // Round the tents to the caves' entrance (data/camp.ron), then down.
        let moves = [(Dir::N, 2), (Dir::E, 22), (Dir::N, 1)];
        for (dir, steps) in moves {
            for _ in 0..steps {
                session.handle(Input::Game(InputEvent::Move(dir)));
            }
        }
        session.handle(Input::Game(InputEvent::Descend));
        assert!(
            session.status().contains("the embers, leaning fire"),
            "{}",
            session.status()
        );
    }

    #[test]
    fn w_away_from_camp_says_why_not() {
        let blueprints = game::Blueprints::load(&crate::tests::data())
            .unwrap()
            .with_camp(None);
        let mut session = Session::new(GameState::new(3, blueprints).unwrap(), "hero");
        session.handle(Input::Game(InputEvent::WaitForPhase));
        assert!(matches!(session.mode(), Mode::Play));
        assert_eq!(last_log(&session), "You can only wait for a phase at camp.");
    }

    #[test]
    fn a_new_game_starts_with_a_bow_a_stocked_quiver_and_a_torch() {
        let state = state();
        assert_eq!(fire_step(&state), FireStep::Aim);
        let worn: Vec<(String, Option<String>)> = game::equipment_view(&state)
            .into_iter()
            .filter_map(|part| part.item)
            .map(|item| (item.name, item.note))
            .collect();
        assert_eq!(
            worn,
            [
                ("leather armor".to_string(), None),
                ("quiver".to_string(), Some("12/20".to_string())),
                ("short bow".to_string(), None),
                ("torch".to_string(), None)
            ]
        );
    }

    #[test]
    fn waiting_with_a_bow_and_a_hostile_in_view_draws_and_a_step_clears_it() {
        let mut session = session();
        session.handle(Input::Game(InputEvent::Wait));
        assert!(!session.status().contains("Drawn"), "no hostile: it waits");
        assert_ne!(last_log(&session), "You draw.");

        // West: east of the arrival are the workbench and the pool (camp.ron).
        let at = game::testing::hostile_along(&mut session.state, "Goblin", (-1, 0), 3);
        assert_eq!(at.map(|(x, _)| (x - 18).abs()), Some(3), "three tiles off");
        session.handle(Input::Game(InputEvent::Wait));
        assert_eq!(last_log(&session), "You draw.");
        assert!(session.status().contains("Drawn"), "{}", session.status());

        session.handle(Input::Game(InputEvent::Wait));
        let draws = session
            .state()
            .log
            .recent(20)
            .filter(|line| *line == "You draw.")
            .count();
        assert_eq!(draws, 1, "already drawn: it waits");
        assert!(session.status().contains("Drawn"));

        session.handle(Input::Game(InputEvent::Move(Dir::S)));
        assert!(!session.status().contains("Drawn"), "a step clears it");
    }

    /// A session with an opportunist goblin adjacent, and a step away from it
    /// (that walks, so it provokes) with the direction of the goblin. The
    /// frozen fixtures have no `Opportunist`, so the helper gives it.
    fn beside_an_opportunist() -> (Session, Dir, Dir) {
        for (away, toward) in [
            (Dir::W, Dir::E),
            (Dir::E, Dir::W),
            (Dir::N, Dir::S),
            (Dir::S, Dir::N),
        ] {
            let mut session = session();
            let (dx, dy) = toward.delta();
            if game::testing::opportunist_along(&mut session.state, "Goblin", (dx, dy), 1).is_some()
                && !game::step_opportunists(&session.state, away).is_empty()
            {
                return (session, away, toward);
            }
        }
        panic!("no open tile pair beside the player");
    }

    fn warnings(session: &Session) -> usize {
        session
            .state()
            .log
            .recent(50)
            .filter(|line| line.contains("free blow") || line.contains("provoke"))
            .count()
    }

    #[test]
    fn a_provoking_step_is_held_once_with_the_warning_and_the_same_key_goes() {
        let (mut session, away, _) = beside_an_opportunist();
        let at = |s: &Session| s.state().now;
        let before = at(&session);
        session.handle(Input::Game(InputEvent::Move(away)));
        assert_eq!(at(&session), before, "held: no turn passed");
        assert_eq!(warnings(&session), 1, "the warning is logged");
        assert!(session.told.0);
        session.handle(Input::Game(InputEvent::Move(away)));
        assert!(at(&session) > before, "the same key goes");
        assert_eq!(warnings(&session), 1, "and warns no more");
    }

    #[test]
    fn a_provoking_step_after_the_first_goes_straight_through_and_a_quiet_floor_clears_it() {
        let (mut session, away, _) = beside_an_opportunist();
        session.told = (true, false);
        let before = session.state().now;
        session.handle(Input::Game(InputEvent::Move(away)));
        assert!(session.state().now > before, "told already: it goes");
        assert_eq!(warnings(&session), 0);

        let mut quiet = Session::new(state(), "hero");
        quiet.told = (true, true);
        quiet.handle(Input::Game(InputEvent::Wait));
        assert_eq!(
            quiet.told,
            (false, false),
            "no hostile in view: a new fight"
        );
    }

    #[test]
    fn a_provoking_shot_is_held_once_with_the_cursor_up_then_fires() {
        let (mut session, _, toward) = beside_an_opportunist();
        session.handle(Input::Game(InputEvent::Fire));
        session.handle(Input::Cursor(AimInput::Move(toward)));
        let before = session.state().now;
        session.handle(Input::Cursor(AimInput::Confirm));
        assert_eq!(session.state().now, before, "held");
        assert!(
            matches!(session.mode(), Mode::Aim(_)),
            "the cursor stays up"
        );
        assert_eq!(warnings(&session), 1);
        assert!(session.told.1);
        session.handle(Input::Cursor(AimInput::Confirm));
        assert!(session.state().now > before, "the second confirm fires");
        assert!(matches!(session.mode(), Mode::Play));
    }

    #[test]
    fn modes_choose_the_key_map() {
        let mut session = session();
        assert_eq!(session.keys(), Keys::Game);
        session.handle(Input::Game(InputEvent::Inventory));
        assert_eq!(session.keys(), Keys::List);
        session.handle(Input::List(OverlayInput::Close));
        session.handle(Input::Game(InputEvent::Fire));
        assert_eq!(session.keys(), Keys::Cursor);
        session.handle(Input::Cursor(AimInput::Cancel));
        assert_eq!(session.keys(), Keys::Game);
    }

    #[test]
    fn moving_takes_a_turn_and_quit_asks_to_leave() {
        let mut session = session();
        let before = session.state().now;
        assert_eq!(
            session.handle(Input::Game(InputEvent::Wait)),
            Outcome::Continue
        );
        assert!(session.state().now > before);
        assert_eq!(session.handle(Input::Game(InputEvent::Quit)), Outcome::Quit);
    }

    #[test]
    fn a_shot_refused_keeps_the_cursor_up() {
        let mut session = session();
        session.handle(Input::Game(InputEvent::Fire));
        // Far out of range: refused, with the reason logged.
        for _ in 0..40 {
            session.handle(Input::Cursor(AimInput::Move(Dir::E)));
        }
        let before = session.state().now;
        session.handle(Input::Cursor(AimInput::Confirm));
        assert_eq!(session.state().now, before);
        assert!(matches!(session.mode(), Mode::Aim(_)));
    }

    #[test]
    fn a_shot_taken_puts_the_cursor_away() {
        let mut session = session();
        session.handle(Input::Game(InputEvent::Fire));
        session.handle(Input::Cursor(AimInput::Move(Dir::E)));
        let before = session.state().now;
        session.handle(Input::Cursor(AimInput::Confirm));
        assert!(session.state().now > before);
        assert!(matches!(session.mode(), Mode::Play));
        assert!(
            session
                .take_fx()
                .iter()
                .any(|fx| matches!(fx, Fx::Flight(_))),
            "the arrow flew"
        );
    }

    #[test]
    fn f_again_fires_and_does_not_throw() {
        let mut session = session();
        session.handle(Input::Game(InputEvent::Fire));
        session.handle(Input::Cursor(AimInput::Move(Dir::E)));
        let before = session.state().now;
        session.handle(Input::Cursor(AimInput::Fire));
        assert!(session.state().now > before);
        assert!(matches!(session.mode(), Mode::Play));
        assert!(
            session
                .take_fx()
                .iter()
                .any(|fx| matches!(fx, Fx::Flight(_))),
            "the arrow flew"
        );

        // Any other shot's cursor (here a technique's) ignores `f`.
        let mut other = Session::new(crate::tests::state(), "hero");
        other.handle(Input::Game(InputEvent::Techniques));
        other.handle(Input::List(OverlayInput::Select));
        assert!(matches!(other.mode(), Mode::Aim(_)));
        let before = other.state().now;
        other.handle(Input::Cursor(AimInput::Fire));
        assert_eq!(other.state().now, before);
        assert!(matches!(other.mode(), Mode::Aim(_)));
    }

    #[test]
    fn the_spell_list_opens_and_lists_what_can_be_cast() {
        let mut session = Session::new(crate::tests::state_as("HedgeMage"), "hero");
        session.handle(Input::Game(InputEvent::Cast));
        assert!(matches!(session.mode(), Mode::ChooseSpell(_)));
        session.handle(Input::List(OverlayInput::Select));
        assert!(matches!(session.mode(), Mode::Aim(_)));
        assert!(session.status().contains("Enter: cast"));
    }

    #[test]
    fn the_technique_list_opens_and_aims_what_can_be_performed() {
        let mut session = session();
        // Everyone starts knowing the trip, which needs nothing.
        session.handle(Input::Game(InputEvent::Techniques));
        assert!(matches!(session.mode(), Mode::ChooseTechnique(_)));
        session.handle(Input::List(OverlayInput::Select));
        assert!(matches!(session.mode(), Mode::Aim(_)));
        assert!(session.status().contains("Enter: perform"));
        session.handle(Input::Cursor(AimInput::Cancel));
        assert!(matches!(session.mode(), Mode::Play));
    }

    #[test]
    fn throwing_with_nothing_to_throw_says_so() {
        let mut session = session();
        // Depending on the starting kit: a list, a cursor, or the notice.
        session.handle(Input::Game(InputEvent::Throw));
        match session.mode() {
            Mode::Play => assert_eq!(last_log(&session), "You have nothing to throw."),
            Mode::Choose(_) | Mode::Aim(_) => {}
            other => panic!("unexpected mode {other:?}"),
        }
    }

    #[test]
    fn explore_runs_until_a_key_stops_it() {
        let mut session = session();
        session.handle(Input::Game(InputEvent::Explore));
        assert_eq!(session.auto(), Some(Auto::Explore));
        let before = session.state().now;
        session.auto_step();
        assert!(session.state().now > before);
        // A key stops the run and does nothing else.
        let stopped_at = session.state().now;
        assert_eq!(
            session.handle(Input::Game(InputEvent::Wait)),
            Outcome::Continue
        );
        assert_eq!(session.auto(), None);
        assert_eq!(session.state().now, stopped_at);
    }

    #[test]
    fn enter_while_looking_walks_to_the_looked_at_tile() {
        let mut session = session();
        let start = game::look_targets(session.state())[0];
        session.handle(Input::Game(InputEvent::Look));
        // One tile east, if it is open ground: the generated start may
        // have walls around.
        let to = (start.0 + 1, start.1);
        session.handle(Input::Cursor(AimInput::Set(to)));
        session.handle(Input::Cursor(AimInput::Confirm));
        assert!(matches!(session.mode(), Mode::Play));
        assert_eq!(session.auto(), Some(Auto::Travel(to)));
        while session.auto_step() {}
        let you_are_there = game::look_targets(session.state()).contains(&to);
        let refused = last_log(&session) == "You know no way there.";
        assert!(you_are_there || refused, "{}", last_log(&session));
    }

    #[test]
    fn a_click_to_travel_only_counts_while_playing() {
        let mut session = session();
        session.handle(Input::Game(InputEvent::Inventory));
        session.handle(Input::TravelTo((1, 1)));
        assert_eq!(session.auto(), None);
        session.handle(Input::List(OverlayInput::Close));
        session.handle(Input::TravelTo((1, 1)));
        assert_eq!(session.auto(), Some(Auto::Travel((1, 1))));
    }

    /// Practises until some skill rises; the skills that did, as the log names them.
    fn practise_to_a_rise(session: &mut Session) -> Vec<String> {
        session.handle(Input::Game(InputEvent::Practice));
        for _ in 0..400 {
            let more = session.auto_step();
            let risen: Vec<String> = session
                .take_fx()
                .into_iter()
                .filter_map(|fx| match fx {
                    Fx::Grew { skill, .. } => Some(skill),
                    _ => None,
                })
                .collect();
            if !risen.is_empty() {
                session.stop_auto();
                return risen;
            }
            assert!(more, "practice ran dry before a rise");
        }
        panic!("no rise in 400 turns");
    }

    /// The skills tab's rows, flat, for the open overlay.
    fn skill_rows(session: &Session) -> Vec<String> {
        let Mode::Overlay(overlay) = session.mode() else {
            panic!("no overlay");
        };
        let views = crate::overlay::Views::of(session.state());
        overlay
            .view(&views.contents())
            .lines
            .iter()
            .map(|line| crate::text::flat(&line.row))
            .collect()
    }

    #[test]
    fn a_rises_line_is_bright_and_a_blows_is_plain() {
        let mut session = session();
        practise_to_a_rise(&mut session);
        let rows = log_text(session.state(), 6, false, 0);
        let growth: Vec<_> = rows
            .iter()
            .filter(|row| matches!(row[..], [crate::text::Seg::Bright(ref l)] if l.contains("skill rises")))
            .collect();
        assert!(!growth.is_empty(), "the rise is bright");
        session.state.log.push("You hit the goblin.");
        let rows = log_text(session.state(), 1, false, 0);
        assert!(matches!(rows[0][..], [crate::text::Seg::Plain(_)]));
    }

    #[test]
    fn the_skills_tab_marks_what_rose_once() {
        let mut session = session();
        let first = practise_to_a_rise(&mut session);
        session.handle(Input::Game(InputEvent::Skills));
        let rows = skill_rows(&session);
        let marked: Vec<&String> = rows.iter().filter(|r| r.contains("risen")).collect();
        assert!(!marked.is_empty(), "{rows:?} {first:?}");
        // Only what rose: a weightless tag (the short bow) rises in the log
        // but has no row.
        for row in &marked {
            assert!(
                first.iter().any(|skill| row.to_lowercase().contains(skill)),
                "{row} not in {first:?}"
            );
        }

        // Shown once: closed and opened again, nothing is marked.
        session.handle(Input::List(OverlayInput::Close));
        session.handle(Input::Game(InputEvent::Skills));
        assert!(skill_rows(&session).iter().all(|r| !r.contains("risen")));
        session.handle(Input::List(OverlayInput::Close));

        // A later rise of another skill marks only that one.
        let next = practise_to_a_rise(&mut session);
        session.handle(Input::Game(InputEvent::Skills));
        let marked = skill_rows(&session)
            .into_iter()
            .filter(|r| r.contains("risen"))
            .count();
        assert!(marked > 0 && marked <= next.len());
    }

    #[test]
    fn the_overlay_takes_turns_and_closes() {
        let mut session = session();
        session.handle(Input::Game(InputEvent::Equipment));
        assert!(matches!(session.mode(), Mode::Overlay(_)));
        session.handle(Input::List(OverlayInput::Close));
        assert!(matches!(session.mode(), Mode::Play));
    }

    #[test]
    fn resting_unhurt_says_so_and_spends_no_time() {
        let mut session = session();
        let before = session.state().now;
        session.handle(Input::Game(InputEvent::Rest));
        assert_eq!(session.auto(), Some(Auto::Rest));
        assert!(!session.auto_step(), "nothing to heal");
        assert_eq!(session.auto(), None);
        assert_eq!(session.state().now, before);
        assert_eq!(last_log(&session), "You are rested.");
    }

    #[test]
    fn on_a_floor_the_status_shows_the_rest_budget() {
        let data = crate::tests::data();
        let blueprints = game::Blueprints::load(&data).unwrap().with_camp(None);
        let state = GameState::new(3, blueprints).unwrap();
        // 125% of the player's 22 health.
        let status = Session::new(state, "hero").status();
        assert!(status.contains("    Rest 27    Turn 0"), "{status}");
    }

    #[test]
    fn help_opens_scrolls_within_its_rows_and_closes_without_a_turn() {
        let mut session = session();
        session.set_help_extent(2);
        let now = session.state().now;
        session.handle(Input::Game(InputEvent::Help));
        assert!(matches!(session.mode(), Mode::Help { scroll: 0 }));
        assert_eq!(session.keys(), Keys::List);
        session.handle(Input::List(OverlayInput::Up));
        for _ in 0..5 {
            session.handle(Input::List(OverlayInput::Down));
        }
        assert!(matches!(session.mode(), Mode::Help { scroll: 2 }));
        session.handle(Input::List(OverlayInput::Select));
        assert!(matches!(session.mode(), Mode::Help { .. }));
        session.handle(Input::List(OverlayInput::Close));
        assert!(matches!(session.mode(), Mode::Play));
        assert_eq!(session.state().now, now);
    }

    #[test]
    fn why_shows_the_whys_until_the_next_key() {
        let mut state = state();
        state.log.push_with(
            "You miss the goblin.",
            "40% to hit: accuracy 1 against dodge 4 40",
        );
        let mut session = Session::new(state, "hero");
        session.handle(Input::Game(InputEvent::Why));
        assert!(session.showing_why());
        let rows: Vec<String> = log_text(session.state(), 5, session.showing_why(), 0)
            .iter()
            .map(|row| crate::text::flat(row))
            .collect();
        assert_eq!(
            rows[rows.len() - 2..],
            [
                "You miss the goblin.".to_string(),
                "  40% to hit: accuracy 1 against dodge 4 40".to_string()
            ],
            "the why under its line"
        );
        session.handle(Input::Game(InputEvent::Wait));
        assert!(!session.showing_why());
    }

    /// A session whose log holds `n` lines "line 0" ..., the newest last.
    fn logged(n: usize) -> Session {
        let mut state = state();
        state.log = Default::default();
        for i in 0..n {
            state.log.push(format!("line {i}"));
        }
        Session::new(state, "hero")
    }

    /// The text of the log's last `rows` rows, railless, at the default width.
    fn log_text(state: &GameState, rows: usize, why: bool, back: usize) -> Vec<crate::text::Row> {
        crate::text::log_rows(state, rows, crate::text::LOG_WIDTH, why, back, u64::MAX)
            .into_iter()
            .map(|row| row.text)
            .collect()
    }

    fn log_rows(session: &Session, why: bool) -> Vec<String> {
        log_text(session.state(), 5, why, session.log_back())
            .iter()
            .map(|row| crate::text::flat(row))
            .collect()
    }

    #[test]
    fn page_up_scrolls_back_a_page_and_clamps_at_the_oldest() {
        let mut session = logged(20);
        assert_eq!(log_rows(&session, false)[4], "line 19");
        session.handle(Input::Game(InputEvent::LogBack));
        assert_eq!(session.log_back(), LOG_PAGE);
        let rows = log_rows(&session, false);
        assert_eq!((rows[0].as_str(), rows[4].as_str()), ("line 11", "line 15"));
        assert_eq!(session.log_older(5), 11);
        for _ in 0..10 {
            session.handle(Input::Game(InputEvent::LogBack));
        }
        let rows = log_rows(&session, false);
        assert_eq!((rows[0].as_str(), rows[4].as_str()), ("line 0", "line 4"));
        assert_eq!(session.log_older(5), 0);
        assert_eq!(session.state().now, logged(20).state().now, "no turn");
    }

    #[test]
    fn page_down_returns_and_stops_at_the_newest() {
        let mut session = logged(20);
        session.handle(Input::Game(InputEvent::LogBack));
        session.handle(Input::Game(InputEvent::LogBack));
        session.handle(Input::Game(InputEvent::LogForward));
        assert_eq!(session.log_back(), LOG_PAGE);
        session.handle(Input::Game(InputEvent::LogForward));
        session.handle(Input::Game(InputEvent::LogForward));
        assert_eq!(session.log_back(), 0);
        assert_eq!(log_rows(&session, false)[4], "line 19");
    }

    #[test]
    fn another_key_or_a_new_line_snaps_to_the_newest() {
        let mut session = logged(20);
        session.handle(Input::Game(InputEvent::LogBack));
        session.handle(Input::Game(InputEvent::Why));
        assert_eq!(session.log_back(), 0);
        session.handle(Input::Game(InputEvent::LogBack));
        session.state.log.push("a new line");
        session.handle(Input::Game(InputEvent::LogBack));
        assert_eq!(
            session.log_back(),
            0,
            "the new line snapped it, then the key did not move it past"
        );
    }

    #[test]
    fn scrolled_back_counts_why_rows_and_the_title_says_how_many_are_older() {
        let mut state = state();
        state.log = Default::default();
        for i in 0..12 {
            state
                .log
                .push_with(format!("line {i}"), format!("because {i}"));
        }
        let mut session = Session::new(state, "hero");
        session.handle(Input::Game(InputEvent::LogBack));
        // Now the why shows: the box holds 2 lines and a half, so the older count follows.
        session.why = true;
        let rows = log_rows(&session, true);
        assert_eq!(rows.len(), 4, "a line that does not fit whole is left off");
        let older = session.log_older(5);
        assert_eq!(older, 12 - LOG_PAGE - 2);
        assert_eq!(crate::text::log_title(0, 0), "Log");
        assert_eq!(
            crate::text::log_title(session.log_back(), older),
            format!("Log  \u{2191} {older} older")
        );
    }

    /// A row as the owner reads it: the three lanes, then the text.
    fn drawn(row: &crate::text::LogRow) -> String {
        use crate::text::Rail;
        let lanes: String = row
            .rail
            .iter()
            .map(|lane| match lane {
                Rail::Blank => ' ',
                Rail::Shape(shape) => *shape,
                Rail::Actor(glyph, _) => *glyph,
            })
            .collect();
        format!("{lanes} {}", crate::text::flat(&row.text))
    }

    fn marked_log(lines: &[(&str, Option<&str>, game::Mark)]) -> Session {
        let mut state = state();
        state.log = Default::default();
        for (text, why, mark) in lines {
            state.log.push_marked(*text, *why, *mark);
        }
        Session::new(state, "hero")
    }

    fn mark(class: game::LineClass, parent: Option<u64>, glyph: Option<char>) -> game::Mark {
        game::Mark {
            class,
            parent,
            glyph: glyph.map(|glyph| (glyph, game::Rgb(200, 200, 200))),
            ..Default::default()
        }
    }

    /// The trigger of docs/plans/log-colour.md.
    fn trigger() -> Session {
        use game::LineClass::*;
        let tick = game::Mark {
            lasting: Some(4),
            ..mark(Hurt, None, None)
        };
        marked_log(&[
            (
                "The goblin brute staggers.",
                None,
                mark(Opening, None, Some('@')),
            ),
            ("It starts reeling.", None, mark(Opening, Some(1), None)),
            ("You take 1 damage.", None, mark(Hurt, None, Some('g'))),
            ("You start bleeding.", None, mark(Status, Some(3), None)),
            ("You take 1 damage.", None, tick),
        ])
    }

    #[test]
    fn the_rail_draws_the_trigger_rows() {
        let session = trigger();
        let rows: Vec<String> = session.log_view(5).iter().map(drawn).collect();
        assert_eq!(
            rows,
            [
                " @  The goblin brute staggers.",
                " \u{2514}  It starts reeling.",
                " g  You take 1 damage.",
                "\u{256d}\u{2514}  You start bleeding.",
                "\u{2524}\u{2022}  You take 1 damage.",
            ]
        );
    }

    #[test]
    fn a_parent_above_the_window_enters_from_the_top() {
        let mut session = trigger();
        session.log_back = 3;
        let rows = session.log_view(1);
        // "It starts reeling." alone: its chain began above, so it is a child, not a root.
        assert_eq!(drawn(&rows[0]), " \u{2514}  It starts reeling.");
        assert!(
            rows.iter().all(|row| !row.fresh),
            "scrolled back: nothing fresh"
        );
    }

    #[test]
    fn a_child_below_the_window_leaves_through_its_bottom() {
        let mut session = trigger();
        session.log_back = 4;
        session.set_log_width(crate::text::RAIL_CELLS + 14);
        let rows: Vec<String> = session.log_view(5).iter().map(drawn).collect();
        assert_eq!(
            rows,
            [" @  The goblin", " \u{2502}  brute", " \u{2502}  staggers."]
        );
    }

    #[test]
    fn a_line_longer_than_the_box_shows_its_last_rows() {
        let mut session = logged(0);
        session.state.log.push("aaaa bbbb cccc dddd eeee ffff");
        session.set_log_width(crate::text::RAIL_CELLS + 10);
        let rows = session.log_view(2);
        let text: Vec<String> = rows
            .iter()
            .map(|row| crate::text::flat(&row.text))
            .collect();
        assert_eq!(text, ["cccc dddd", "eeee ffff"]);
        assert_eq!(session.log_older(2), 0, "the line is shown, in part");
    }

    #[test]
    fn page_up_over_wrapped_lines_skips_none() {
        let mut state = state();
        state.log = Default::default();
        for i in 0..9 {
            state.log.push(format!("line {i} xxxxxxxxxxxx"));
        }
        let mut session = Session::new(state, "hero");
        session.set_log_width(crate::text::RAIL_CELLS + 14);
        let mut seen = std::collections::BTreeSet::new();
        loop {
            for row in session.log_view(crate::text::LOG_ROWS) {
                if let Some(head) = crate::text::flat(&row.text).strip_prefix("line ") {
                    seen.insert(head.chars().next().unwrap_or('?'));
                }
            }
            let before = session.log_back();
            session.handle(Input::Game(InputEvent::LogBack));
            if session.log_back() == before {
                break;
            }
        }
        assert_eq!(seen.len(), 9, "{seen:?}");
    }

    #[test]
    fn a_why_row_carries_the_lanes_that_pass_through_and_no_node() {
        use game::LineClass::Plain;
        let mut session = marked_log(&[
            ("A.", None, mark(Plain, None, Some('@'))),
            ("B.", Some("because"), mark(Plain, Some(1), None)),
            ("C.", None, mark(Plain, Some(1), None)),
        ]);
        session.why = true;
        let rows: Vec<String> = session.log_view(5).iter().map(drawn).collect();
        assert_eq!(
            rows,
            [
                " @  A.",
                " \u{251c}  B.",
                " \u{2502}    because",
                " \u{2514}  C."
            ]
        );
    }

    #[test]
    fn lines_new_since_the_last_input_are_fresh_until_scrolled_back() {
        let mut session = logged(6);
        assert!(session.log_view(5).iter().all(|row| !row.fresh));
        session.state.log.push("new");
        let rows = session.log_view(5);
        assert_eq!(
            rows.iter().map(|row| row.fresh).collect::<Vec<_>>(),
            [false, false, false, false, true]
        );
    }

    #[test]
    fn a_short_log_never_scrolls() {
        let mut session = logged(3);
        session.handle(Input::Game(InputEvent::LogBack));
        assert_eq!(session.log_back(), 0);
        let mut session = logged(5);
        session.handle(Input::Game(InputEvent::LogBack));
        assert_eq!(session.log_back(), 0);
    }

    #[test]
    fn keypresses_count_turns_and_run_starts_but_not_steps_or_panels() {
        let mut session = session();
        session.handle(Input::Game(InputEvent::Wait));
        assert_eq!(session.keypresses(), 1);
        session.handle(Input::Game(InputEvent::Inventory));
        session.handle(Input::List(crate::input::OverlayInput::Close));
        session.handle(Input::Game(InputEvent::Why));
        assert_eq!(session.keypresses(), 1, "a panel and a look at the log");
        session.handle(Input::Game(InputEvent::Explore));
        assert_eq!(session.keypresses(), 2, "a run's start");
        session.auto_step();
        session.auto_step();
        assert_eq!(session.keypresses(), 2, "its steps");
    }

    #[test]
    fn status_shows_the_place_and_turn_and_announces_game_over() {
        let mut state = state();
        state.now = Tick(250);
        assert_eq!(Session::new(state, "hero").status(), "Camp    Turn 2");
        let mut state = crate::tests::state();
        state.now = Tick(700);
        // What the frontend reads of a death; how dying works is `game`'s.
        state.game_over = true;
        let mut session = Session::new(state, "hero");
        assert_eq!(session.status(), "hero is dead. Any key: title.");
        let account = session.death_panel().unwrap();
        assert_eq!(account.heading, "hero is dead.");
        assert_eq!(account.told, "", "no death was recorded");
        assert_eq!(session.keys(), Keys::Any);
        assert_eq!(session.handle(Input::Any), Outcome::Quit);
    }

    /// A camp with a sleeping group of three goblins, hearing three tiles,
    /// at least four away to the west: beside the way a run takes to the
    /// unseen west end of camp (data/camp.ron).
    fn camp_with_sleepers() -> (Session, Vec<(i32, i32)>) {
        let mut state = state();
        let group = sleepers_west(&mut state);
        assert_eq!(group.len(), 3, "room for the group");

        (Session::new(state, "hero"), group)
    }

    fn sleepers_west(state: &mut GameState) -> Vec<(i32, i32)> {
        game::testing::sleeping_group_toward(state, "Goblin", 3, 4, 3, (-1, 0))
    }

    fn lines(session: &Session) -> Vec<String> {
        session.state().log.recent(200).cloned().collect()
    }

    #[test]
    fn explore_passes_a_sleeping_group_and_stops_once_one_wakes() {
        let (mut session, group) = camp_with_sleepers();
        let here = |session: &Session| game::look_targets(session.state()).last().copied().unwrap();
        session.handle(Input::Game(InputEvent::Explore));
        let mut passed = false;
        let mut stops = 0;
        for _ in 0..80 {
            if !session.auto_step() {
                // Each sleeper first seen stops the run once; `x` goes on.
                let asleep = lines(&session)
                    .iter()
                    .filter(|line| *line == "The goblin is asleep.")
                    .count();
                if asleep > stops {
                    stops = asleep;
                    session.handle(Input::Game(InputEvent::Explore));
                    continue;
                }
                break;
            }
            let me = here(&session);
            for &(x, y) in &group {
                assert!(
                    (me.0 - x).abs().max((me.1 - y).abs()) > 3,
                    "{me:?} heard {x},{y}"
                );
            }
            passed |= group.iter().all(|&(x, _)| me.0 < x);
        }
        assert!(passed, "it walked past all of them");
        assert!(stops >= 1, "a sleeper first seen stopped the run");
        assert!(
            lines(&session)
                .iter()
                .all(|line| !line.ends_with("is in view.")),
            "sleepers in view stop no run: {:?}",
            lines(&session)
        );
        assert!(
            lines(&session)
                .iter()
                .all(|line| line != "The goblin wakes."),
            "a run never wakes one"
        );
        // The same group, woken: now a run stops for them.
        let mut state = state();
        sleepers_west(&mut state);
        game::testing::wake_all(&mut state);
        let mut session = Session::new(state, "hero");
        session.handle(Input::Game(InputEvent::Explore));
        assert!(!session.auto_step(), "a woken goblin stops it");
        assert_eq!(last_log(&session), "The goblin is in view.");
    }

    #[test]
    fn travel_into_a_sleepers_hearing_says_it_sleeps_in_the_way() {
        let (mut session, group) = camp_with_sleepers();
        session.handle(Input::TravelTo(group[0]));
        session.auto_step();
        let said = last_log(&session);
        assert!(
            said == "The goblin sleeps in the way." || said == "You know no way there.",
            "{said}"
        );
    }

    #[test]
    fn looking_at_a_sleeper_says_it_is_asleep() {
        let (mut session, group) = camp_with_sleepers();
        session.handle(Input::Game(InputEvent::Look));
        session.handle(Input::Cursor(AimInput::Set(group[0])));
        assert!(
            session.status().contains("(asleep)"),
            "{}",
            session.status()
        );
    }

    /// Every line the player is shown so far: the log, the status line and
    /// the death panel. Key hints are not among them.
    fn shown(session: &Session) -> Vec<String> {
        let mut shown = lines(session);
        shown.push(session.status());
        if let Some(account) = session.death_panel() {
            shown.extend([account.heading, account.told, account.life, account.camp]);
            shown.extend(account.origin);
        }
        shown
    }

    /// The roadmap's 0.1 gate in miniature: a lineage's first character is told what it needs,
    /// held to the first dive, shown each hint once, and freed by coming home.
    #[test]
    fn a_first_life_needs_no_wiki() {
        // The fixtures' camp fixes nothing (so the shots and flows of other tests are free):
        // fix the first dive here, as the shipped camp does.
        let blueprints = game::Blueprints::load(&crate::tests::data()).unwrap();
        let mut camp = blueprints.camp().cloned().unwrap();
        camp.first_dive = Some(game::camp::FirstDive {
            phase: "Stillness".into(),
            dungeon: "Caves".into(),
        });
        let blueprints = blueprints.with_camp(Some(camp));
        let state = GameState::new_in_lineage(3, blueprints, None, &[]).unwrap();
        let mut session = Session::new(state, "hero");
        let lines = |session: &Session| -> Vec<String> {
            session
                .state()
                .log
                .recent(usize::MAX / 2)
                .cloned()
                .collect()
        };
        assert!(
            lines(&session)
                .iter()
                .any(|line| line.contains("Someone is leaving camp")),
            "the first arrival lines are logged"
        );
        let walk = |session: &mut Session, legs: &[(Dir, usize)]| {
            for &(dir, steps) in legs {
                for _ in 0..steps {
                    session.handle(Input::Game(InputEvent::Move(dir)));
                }
            }
        };
        let to_castle = [(Dir::N, 2), (Dir::W, 14), (Dir::N, 1), (Dir::W, 1)];

        // The other entrance is refused, with a reason.
        session.handle(Input::Game(InputEvent::WaitForPhase));
        session.handle(Input::List(OverlayInput::Select));
        walk(&mut session, &to_castle);
        let before = lines(&session).len();
        session.handle(Input::Game(InputEvent::Descend));
        assert!(session.status().starts_with("Camp"), "{}", session.status());
        assert!(lines(&session).len() > before, "a refusal is a reason");

        // The fixed entrance's dive starts, and each hint shows at most once over it.
        walk(
            &mut session,
            &[(Dir::E, 1), (Dir::S, 1), (Dir::E, 36), (Dir::N, 1)],
        );
        session.handle(Input::Game(InputEvent::Descend));
        assert!(
            !session.status().starts_with("Camp"),
            "{}",
            session.status()
        );
        for _ in 0..30 {
            session.handle(Input::Game(InputEvent::Wait));
        }
        let hints: Vec<String> = session
            .state()
            .log
            .recent_with_kind(usize::MAX / 2)
            .filter(|(_, _, kind)| *kind == game::LineKind::Hint)
            .map(|(line, ..)| line.clone())
            .collect();
        let mut once = hints.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), hints.len(), "{hints:?}");

        // Home again, nothing is refused.
        // The first floor is no landing, so it has no stairs up (a rope hangs only in the
        // shipped vault): make the arrival tile one.
        let at = game::fx::player_at(session.state()).expect("the player is on the floor");
        session.state.map.set(at.0, at.1, game::Tile::StairsUp);
        session.handle(Input::Game(InputEvent::Ascend));
        assert!(
            session.status().starts_with("Camp"),
            "{} / {:?}",
            session.status(),
            lines(&session).first()
        );
        // Home is the arrival again; from there to the castle's entrance.
        session.handle(Input::Game(InputEvent::WaitForPhase));
        session.handle(Input::List(OverlayInput::Select));
        walk(&mut session, &to_castle);
        session.handle(Input::Game(InputEvent::Descend));
        assert!(
            !session.status().starts_with("Camp"),
            "{}",
            session.status()
        );
    }

    /// The voice (docs/bible.md, the checklist in docs/plans/setting.md): no
    /// line a player reads has an exclamation mark or asks them a question.
    /// A property over real play, so it pins no wording; the names' capitals
    /// are `game`'s test over the shipped `data/`, as this loads the frozen
    /// `fixtures/data/`.
    #[test]
    fn from_a_new_character_to_a_death_on_a_caves_floor_no_line_has_a_bang_or_a_question() {
        let mut session = session();
        let seen = std::cell::RefCell::new(Vec::<String>::new());
        let press = |session: &mut Session, input: Input| {
            session.handle(input);
            seen.borrow_mut().extend(shown(session));
        };
        press(&mut session, Input::Game(InputEvent::Inventory));
        press(&mut session, Input::List(OverlayInput::Close));
        press(&mut session, Input::Game(InputEvent::WaitForPhase));
        press(&mut session, Input::List(OverlayInput::Select));
        // Round the tents to the caves' entrance (data/camp.ron), then down.
        for (dir, steps) in [(Dir::N, 2), (Dir::E, 22), (Dir::N, 1)] {
            for _ in 0..steps {
                press(&mut session, Input::Game(InputEvent::Move(dir)));
            }
        }
        press(&mut session, Input::Game(InputEvent::Descend));
        assert!(
            !session.status().starts_with("Camp"),
            "on a floor: {}",
            session.status()
        );
        press(&mut session, Input::Game(InputEvent::Explore));
        for _ in 0..10 {
            if !session.auto_step() {
                break;
            }
            seen.borrow_mut().extend(shown(&session));
        }
        session.stop_auto();
        // A pack wakes beside them, and they do nothing until they are dead.
        game::testing::sleeping_group(&mut session.state, "Goblin", 3, 2, 6);
        game::testing::wake_all(&mut session.state);
        for _ in 0..400 {
            if session.state().game_over {
                break;
            }
            press(&mut session, Input::Game(InputEvent::Wait));
        }
        assert!(session.state().game_over, "the pack kills them");
        assert!(
            session.status().starts_with("hero is dead. "),
            "{}",
            session.status()
        );
        // Nobody is in their mind now: the name and the third person.
        let account = session.death_panel().unwrap();
        for text in [&account.heading, &account.told, &account.life] {
            assert!(!text.to_lowercase().contains("you"), "{text}");
        }
        // Lowercased: the name opens a sentence as often as not.
        assert!(
            account.told.to_lowercase().contains("hero"),
            "{}",
            account.told
        );
        assert_eq!(session.death_panel().unwrap().told, account.told);
        press(&mut session, Input::Any);
        for line in seen.borrow().iter() {
            assert!(
                !line.contains('!') && !line.contains('?'),
                "a line breaks the voice: {line:?}"
            );
        }
    }

    fn on_floor(depth: u32) -> game::Place {
        game::Place::Floor {
            dungeon: "Caves".into(),
            phase: "Dusk".into(),
            dive: 1,
            floor: depth,
        }
    }

    #[test]
    fn leaving_a_floor_by_stairs_writes_its_line_with_its_keypresses() {
        let mut state = crate::tests::state();
        state.place = on_floor(1);
        let mut session = Session::new(state, "hero");
        assert!(
            session.take_floors().is_empty(),
            "a floor in play has no line"
        );
        session.keypresses = 12;
        session.state.place = on_floor(2);
        session.track_floor();
        let floors = session.take_floors();
        assert_eq!(floors.len(), 1);
        assert_eq!(floors[0].depth, 1);
        assert_eq!(floors[0].keypresses, 12);
        assert_eq!(floors[0].died_to, None);
        assert!(session.take_floors().is_empty());
        // The next floor counts from its arrival.
        session.keypresses = 15;
        session.state.place = on_floor(3);
        session.track_floor();
        let floors = session.take_floors();
        assert_eq!((floors[0].depth, floors[0].keypresses), (2, 3));
    }

    #[test]
    fn dying_on_a_floor_writes_its_line_with_what_killed() {
        let mut state = crate::tests::state();
        state.place = on_floor(2);
        let mut session = Session::new(state, "hero");
        session.state.game_over = true;
        session.track_floor();
        let floors = session.take_floors();
        assert_eq!(floors.len(), 1);
        assert_eq!(floors[0].depth, 2);
        assert!(floors[0].died_to.is_some());
        session.track_floor();
        assert!(session.take_floors().is_empty(), "one line a death");
    }

    #[test]
    fn floors_csv_has_a_header_once_and_a_line_a_floor() {
        let dir = std::env::temp_dir().join(format!("roguelike-floors-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let floor = |depth, died_to: Option<&str>| FloorLeft {
            character: "hero".into(),
            origin: "Wanderer".into(),
            dungeon: "Caves".into(),
            phase: "Dusk".into(),
            depth,
            keypresses: 40,
            hp_lost: 7,
            max_hp: 20,
            died_to: died_to.map(String::from),
        };
        crate::saves::record_floors(&dir, &[floor(1, None)]).unwrap();
        crate::saves::record_floors(&dir, &[floor(2, Some("the rat, bleeding"))]).unwrap();
        let text = std::fs::read_to_string(dir.join("floors.csv")).unwrap();
        assert_eq!(
            text,
            "character,origin,dungeon,phase,depth,keypresses,hp_lost,max_hp,died_to\n\
             hero,Wanderer,Caves,Dusk,1,40,7,20,\n\
             hero,Wanderer,Caves,Dusk,2,40,7,20,the rat  bleeding\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
