use game::take_turn;

use crate::targeting::{AimAction, LookAction};
use crate::text;

use super::{Auto, Mode, Session};

impl Session {
    pub(super) fn handle_cursor(&mut self, input: crate::input::AimInput) {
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
                        if state.now != before || state.fate.over {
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
            | Mode::ChooseStart(..)
            | Mode::ChooseRemains(_)
            | Mode::ChooseRecipe(_)
            | Mode::Making(_)
            | Mode::Help { .. }
            | Mode::Scene(_)
            | Mode::Notice(_) => {}
        }
    }
}
