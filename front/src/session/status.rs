use crate::targeting;

use super::{Mode, Session};

impl Session {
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
