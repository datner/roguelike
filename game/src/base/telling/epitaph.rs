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
    tell_on(epitaph, words, Occasion::Ruin, epitaph.seed)
}

/// Its words on another occasion and seed: remains below keep an epitaph too, told by the
/// narrator on `Occasion::Remains` (`remains.rs`).
#[must_use]
pub fn tell_on(epitaph: &Epitaph, words: &Words, occasion: Occasion, seed: u64) -> Telling {
    tell_with(
        words,
        occasion,
        &epitaph.about,
        &epitaph.facts,
        &epitaph.speaker,
        seed,
    )
}
