//! A ruin's epitaph (docs/plans/telling.md): what someone at camp says of a life
//! whose ruin stands there. The teller is rolled once, when the ruin is built (by `legacy`,
//! which owns the record), from the world seed, the life's seed and the gap; the ruin keeps
//! the facts, the teller and the seed, and the words are realised again each time it is
//! looked at.

use super::tell::{Telling, tell as tell_with};
use super::words::{Occasion, Words};

pub use super::record::Epitaph;

/// Its words, as its teller says them.
#[must_use]
pub fn tell(epitaph: &Epitaph, words: &Words) -> Telling {
    tell_with(
        words,
        Occasion::Ruin,
        &epitaph.about,
        &epitaph.facts,
        &epitaph.speaker,
        epitaph.seed,
    )
}
