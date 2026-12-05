use super::Session;

/// The floor the player is on: where, and the numbers it is measured from.
#[derive(Debug)]
pub(super) struct Entered {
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
    /// Notes where the player stands after a key or a run's step: a floor
    /// left by stairs, or the character's death, closes the floor's line
    /// (`FloorLeft`). Health and the floor's keypresses are read as they stood
    /// at the last look, so the stairs' own turn counts to the floor it left.
    pub(super) fn track_floor(&mut self) {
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
}
