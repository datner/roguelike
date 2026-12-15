use game::{
    Dir, FireStep, GameState, InputEvent, PlayerAction, Shot, cycle_explore_items, fire_step,
    phases, spells, step_opportunists, step_warning, take_turn, techniques, throwables,
    wait_refusal,
};

use crate::crafting::Recipes;
use crate::overlay::{Overlay, Tab};
use crate::targeting::{Aiming, Chooser, Looking};
use crate::text;

use super::{Auto, Mode, Outcome, Session};

impl Session {
    /// `warned`: the step refused by the previous key, if it was one.
    pub(super) fn handle_game(&mut self, event: InputEvent, warned: Option<Dir>) -> Outcome {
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
            InputEvent::Light => take_turn(state, PlayerAction::Light),
            InputEvent::Ascend => take_turn(state, PlayerAction::Ascend),
            InputEvent::Explore => self.auto = Some(Auto::Explore),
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
}

pub(super) fn aim_or_play(state: &GameState, shot: Shot) -> Mode {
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
