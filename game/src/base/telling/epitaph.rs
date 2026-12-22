//! A ruin's epitaph (docs/plans/telling.md): what someone at camp says of a life
//! whose ruin stands there. The teller is rolled once, when the ruin is built (by `legacy`,
//! which owns the record), from the world seed, the life's seed and the gap; the ruin keeps
//! the facts, the teller and the seed, and the words are realised again each time it is
//! looked at.

use serde::{Deserialize, Serialize};

use super::facts::Facts;
use super::tell::{About, Speaker, Telling, tell};
use super::words::{Occasion, Words};

/// Saved part on a ruin: who tells of the life it was, and what they tell it from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Epitaph {
    pub about: About,
    /// Everything the record and camp hold of the life; the teller's `know` passes only what
    /// they could know.
    pub facts: Facts,
    pub speaker: Speaker,
    pub seed: u64,
}

impl Epitaph {
    /// Its words, as its teller says them.
    #[must_use]
    pub fn tell(&self, words: &Words) -> Telling {
        tell(
            words,
            Occasion::Ruin,
            &self.about,
            &self.facts,
            &self.speaker,
            self.seed,
        )
    }
}
