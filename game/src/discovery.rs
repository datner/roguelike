//! Kept path: this module lives in `base` now (docs/plans/game-split.md).

pub use crate::base::discovery::*;

use crate::entity::Proficiency;
use crate::grammar::Subject;
use crate::holding;
use crate::state::GameState;
use crate::view;

/// One proficiency the player has, for the Styles tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProficiencyView {
    pub name: String,
    /// What it does; `None` for content with no explanations.
    pub explains: Option<String>,
    /// What it does in numbers, read from its parts, one per line.
    pub facts: Vec<String>,
}

/// The proficiencies the player has.
pub fn proficiencies(state: &GameState) -> Vec<ProficiencyView> {
    holding::attached(state.reads(), state.player())
        .into_iter()
        .filter(|&thing| {
            state
                .reads()
                .entity(thing)
                .is_some_and(|view| view.satisfies::<&Proficiency>())
        })
        .map(|thing| {
            let name = Subject::of(state.reads(), thing)
                .noun()
                .trim_start_matches("the ")
                .to_string();
            ProficiencyView {
                explains: crate::base::explain::explanation_of(&state.blueprints, &name)
                    .map(str::to_string),
                facts: view::facts(state, thing),
                name,
            }
        })
        .collect()
}
