//! The innkeeper's word on how the camp stands, said as the player comes home
//! (docs/plans/prosperity.md, The player reads the camp, never a number).

use rand::RngExt;
use rand_pcg::Pcg64;

use crate::base::components::{Name, Pronoun};
use crate::base::state::GameState;
use crate::base::telling::{About, Facts, Know, Occasion, Speaker, Telling, Words, say, telling};
use crate::rng::stream;

/// Tells `facts` as this world's keeper would. Her temper is rolled from the world seed alone, so
/// she is the same person every time the player comes home; `homecoming` tells one telling from
/// the next. She has no tics: a temper's are worded for the dead.
#[must_use]
pub fn tell(words: &Words, about: &About, facts: &Facts, world: u64, homecoming: u64) -> Telling {
    let mut rng = Pcg64::new(u128::from(world), stream::TELLING);
    let speaker = if words.tempers.is_empty() {
        Speaker::narrator()
    } else {
        let temper = &words.tempers[rng.random_range(0..words.tempers.len())];
        Speaker::person(&temper.name, Know::All, Vec::new())
    };
    let seed = rng.random_range(0..u64::MAX) ^ homecoming;
    say(words, Occasion::Homecoming, about, facts, &speaker, seed)
}

/// Her line for the log, quoted and marked as hers; `None` with no inn to keep, or in content
/// without her words.
pub(crate) fn line(state: &GameState) -> Option<String> {
    let facts = crate::base::prosperity::standing(state)?;
    let player = state.player();
    let about = About {
        name: state
            .part::<Name>(player)
            .map_or_else(String::new, |name| name.0.clone()),
        pronoun: state
            .part::<Pronoun>(player)
            .map_or_else(Pronoun::default, |pronoun| *pronoun),
        dungeon: None,
    };
    let words = telling(&state.blueprints);
    let text = tell(words, &about, &facts, state.seed, state.now.0).text();
    let said = text.strip_suffix('.').unwrap_or(&text);
    (!said.is_empty()).then(|| format!("\"{said},\" the innkeeper says."))
}
