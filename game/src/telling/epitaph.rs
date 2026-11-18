//! A ruin's epitaph (docs/plans/telling.md, slice 5): what someone at camp says of a life
//! whose ruin stands there. The teller is rolled once, when the ruin is built, from the world
//! seed, the life's seed and the gap; the ruin keeps the facts, the teller and the seed, and
//! the words are realised again each time it is looked at.

use rand::RngExt;
use rand_pcg::Pcg64;
use serde::{Deserialize, Serialize};

use super::facts::{CAMP_KNOWS, Facts, of_life};
use super::tell::{About, Know, Speaker, TICS, Telling, tell};
use super::words::{Occasion, Words};
use crate::blueprint::Blueprints;
use crate::dive::Place;
use crate::legacy::Record;
use crate::rng::stream;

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
    /// The epitaph of `record`'s ruin, `gap` (an index into the gaps, shortest first, named
    /// `ago`) after the life ended; `None` when the content has no tempers to tell it.
    /// A life that ended below is known only as camp knew it; one that ended at camp, wholly.
    #[must_use]
    pub fn roll(
        blueprints: &Blueprints,
        record: &Record,
        world: u64,
        gap: usize,
        ago: &str,
    ) -> Option<Self> {
        let words = blueprints.telling();
        if words.tempers.is_empty() {
            return None;
        }
        let gap_seed = u64::try_from(gap).unwrap_or(u64::MAX);
        let mixed = (u128::from(world) << 64) | u128::from(record.seed ^ gap_seed.rotate_left(32));
        let mut rng = Pcg64::new(mixed, stream::TELLING);
        let temper = &words.tempers[rng.random_range(0..words.tempers.len())];
        let mut ids: Vec<String> = temper.tics.iter().map(|tic| tic.id.clone()).collect();
        let mut tics = Vec::new();
        while tics.len() < TICS && !ids.is_empty() {
            tics.push(ids.remove(rng.random_range(0..ids.len())));
        }
        let (know, dungeon) = match &record.place {
            Place::Floor { dungeon, .. } => (
                Know::Only(CAMP_KNOWS.to_vec()),
                Some(
                    blueprints
                        .dungeon(dungeon)
                        .map_or_else(|| dungeon.clone(), |found| found.name.clone()),
                ),
            ),
            Place::Camp => (Know::All, None),
        };
        Some(Self {
            about: About {
                name: record.name.clone(),
                pronoun: record.pronoun,
                dungeon,
            },
            facts: of_life(blueprints, record, gap, ago),
            speaker: Speaker::person(&temper.name, know, tics),
            seed: rng.random_range(0..u64::MAX),
        })
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::legacy::{Ending, record};
    use crate::state::GameState;
    use crate::telling::facts::Key;
    use crate::telling::samples;
    use crate::telling::words::Temper;

    fn data() -> Blueprints {
        Blueprints::load(&crate::testkit::data()).unwrap()
    }

    /// A life that died below, with a rich death's facts, as the lineage keeps it.
    fn died_below() -> Record {
        let state = GameState::new_as(1, data(), Some("Wanderer")).unwrap();
        Record {
            place: Place::Floor {
                dungeon: "Caves".into(),
                phase: "Stillness".into(),
                dive: 1,
                floor: 3,
            },
            ending: Ending::Died {
                by: "the goblin's blow".into(),
            },
            facts: Some(samples::rich().facts),
            seed: 11,
            ..record(&state, "Ana")
        }
    }

    fn told(telling: &Telling) -> Vec<Key> {
        telling
            .lines
            .iter()
            .flat_map(super::super::tell::Line::facts)
            .collect()
    }

    #[test]
    fn an_epitaph_for_a_life_that_died_below_states_no_fact_from_below() {
        let blueprints = data();
        let life = died_below();
        let gaps = blueprints.legacy().gaps.clone();
        for world in 0..200 {
            let gap = usize::try_from(world).unwrap() % gaps.len();
            let epitaph = Epitaph::roll(&blueprints, &life, world, gap, &gaps[gap].name).unwrap();
            let telling = epitaph.tell(blueprints.telling());
            assert!(!telling.lines.is_empty(), "told nothing: {epitaph:?}");
            for key in told(&telling) {
                assert!(
                    CAMP_KNOWS.contains(&key),
                    "told {key:?}: {}",
                    telling.text()
                );
            }
            assert!(
                !telling.text().contains(['{', '}', '!']),
                "{}",
                telling.text()
            );
        }
    }

    #[test]
    fn a_life_that_ended_at_camp_is_known_wholly() {
        let blueprints = data();
        let life = Record {
            place: Place::Camp,
            ..died_below()
        };
        let epitaph = Epitaph::roll(&blueprints, &life, 3, 0, "a season").unwrap();
        assert_eq!(epitaph.speaker.know, Know::All);
        assert!(epitaph.facts.of(Key::NotBack).is_none());
        assert!(epitaph.facts.of(Key::Blow).is_some());
    }

    /// Tempers of the test's own, each leaning hard to one angle.
    fn leaning(words: &Words) -> Words {
        let temper = |name: &str, angle: &str| Temper {
            name: name.into(),
            angles: vec![(angle.into(), 1000)],
            tics: Vec::new(),
        };
        Words {
            tempers: vec![temper("a", "went-down"), temper("b", "what-they-had")],
            ..words.clone()
        }
    }

    #[test]
    fn two_tempers_given_the_same_record_choose_different_angles_more_often_than_not() {
        let blueprints = data();
        let words = leaning(blueprints.telling());
        let facts = of_life(&blueprints, &died_below(), 1, "years");
        let about = About {
            name: "Ana".into(),
            pronoun: crate::entity::Pronoun::She,
            dungeon: Some("the Caves".into()),
        };
        let know = || Know::Only(CAMP_KNOWS.to_vec());
        let (a, b) = (
            Speaker::person("a", know(), Vec::new()),
            Speaker::person("b", know(), Vec::new()),
        );
        let differ = (0..100)
            .filter(|&seed| {
                tell(&words, Occasion::Ruin, &about, &facts, &a, seed).angle
                    != tell(&words, Occasion::Ruin, &about, &facts, &b, seed).angle
            })
            .count();
        assert!(differ > 50, "the same angle {} times in 100", 100 - differ);
    }

    #[test]
    fn tics_obey_the_ornament_budget() {
        let blueprints = data();
        let words = blueprints.telling();
        let facts = of_life(&blueprints, &died_below(), 1, "years");
        let life = died_below();
        let mut used = 0;
        for temper in &words.tempers {
            let tics: Vec<String> = temper
                .tics
                .iter()
                .take(TICS)
                .map(|t| t.id.clone())
                .collect();
            let mut speaker = Speaker::person(&temper.name, Know::Only(CAMP_KNOWS.to_vec()), tics);
            let about = Epitaph::roll(&blueprints, &life, 0, 0, "a season")
                .unwrap()
                .about;
            for seed in 0..500 {
                let telling = tell(words, Occasion::Ruin, &about, &facts, &speaker, seed);
                if let Some(tic) = &telling.ornament {
                    used += 1;
                    assert!(speaker.tics.contains(tic), "{tic} is not {}'s", temper.name);
                    assert!(
                        !speaker.bar.iter().flatten().any(|barred| barred == tic),
                        "{tic} inside its bar"
                    );
                }
                speaker.used(&telling);
            }
        }
        assert!(used > 0, "no tic was ever used");
    }
}
