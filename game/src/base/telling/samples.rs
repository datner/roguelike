//! Named fact sets the owner reads tellings of (`scripts/tell.sh`, `docs/telling/samples.md`)
//! and the tests tell. Each is a death as `facts::of_death` would gather it, weights by its
//! rules, so an angle's samples are what play would give.

use super::facts::{Fact, Facts, Family, SkillKind, Weighed, arrival, grounded};
use super::ledger::Pool;
use super::tell::About;
use crate::base::components::Pronoun;

/// A death to tell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    pub name: &'static str,
    pub about: About,
    pub facts: Facts,
}

fn facts(list: Vec<(Fact, u32)>) -> Facts {
    Facts(
        list.into_iter()
            .map(|(fact, weight)| Weighed { fact, weight })
            .collect(),
    )
}

fn ana() -> About {
    About {
        name: String::from("Ana"),
        pronoun: Pronoun::She,
        dungeon: Some(String::from("the Caves")),
    }
}

fn blow(by: &str, who: Option<&str>, weight: u32) -> (Fact, u32) {
    (
        Fact::Blow {
            by: by.to_string(),
            amount: 5,
            who: who.map(str::to_string),
            fall: by.starts_with("the fall"),
            bled: false,
        },
        weight,
    )
}

fn depth(floor: u32, deepest: bool) -> (Fact, u32) {
    (
        Fact::Depth {
            dungeon: String::from("Caves"),
            floor,
            deepest,
        },
        if deepest {
            super::facts::DEEPEST
        } else {
            (20 + 5 * floor).min(60)
        },
    )
}

fn skill(name: &str, level: u32, kind: SkillKind) -> (Fact, u32) {
    (
        Fact::Skill {
            name: name.to_string(),
            level,
            kind,
        },
        20 + 2 * level,
    )
}

/// The owner's: an archer, good at range, tired, killed at arm's length by one of two
/// goblins on the third floor of the Caves.
#[must_use]
pub fn tired_archer() -> Sample {
    Sample {
        name: "tired archer",
        about: ana(),
        facts: facts(vec![
            blow("the goblin's blow", Some("goblin"), 41),
            (Fact::Numbers(1), 50),
            (Fact::Spent(vec![Pool::Stamina]), 65),
            (
                Fact::OutOfReach {
                    skill: String::from("Archery"),
                },
                60,
            ),
            depth(3, false),
            skill("Archery", 5, SkillKind::Ranged),
            (Fact::Favoured, 60),
            (
                Fact::Worn {
                    fights: 0,
                    turns: 40,
                },
                50,
            ),
            (Fact::NoBigBlow, 50),
        ]),
    }
}

/// Nothing to tell but the blow.
#[must_use]
pub fn bare() -> Sample {
    Sample {
        name: "bare",
        about: ana(),
        facts: facts(vec![blow("the rat's bite", Some("rat"), 40)]),
    }
}

/// Deep, hurt and worn, among many, unlucky at the end, and stayed too long: many angles fit.
#[must_use]
pub fn rich() -> Sample {
    Sample {
        name: "rich",
        about: About {
            name: String::from("Oren"),
            pronoun: Pronoun::He,
            dungeon: Some(String::from("the Caves")),
        },
        facts: facts(vec![
            blow("the goblin brute's blow", Some("goblin brute"), 60),
            (Fact::Numbers(2), 70),
            (Fact::Spent(vec![Pool::Stamina, Pool::Rest]), 80),
            (Fact::JustWoken, 70),
            (Fact::BadLuck { missed: 3, of: 4 }, 55),
            depth(5, true),
            skill("Sword", 6, SkillKind::Melee),
            (Fact::Hurt { health: 8 }, 65),
            (
                Fact::Worn {
                    fights: 3,
                    turns: 12,
                },
                80,
            ),
            (Fact::NoBigBlow, 50),
            (Fact::Nearly, 70),
            (Fact::Stayed { turns: 4 }, 80),
            (Fact::Beyond, 80),
        ]),
    }
}

/// Asleep when it came: an unready death.
#[must_use]
pub fn sleeper() -> Sample {
    Sample {
        name: "sleeper",
        about: About {
            name: String::from("Tova"),
            pronoun: Pronoun::They,
            dungeon: Some(String::from("the Caves")),
        },
        facts: facts(vec![
            blow("the wolf's bite", Some("wolf"), 70),
            (Fact::Numbers(1), 50),
            (Fact::Asleep, 90),
            depth(2, false),
            skill("Dagger", 2, SkillKind::Melee),
            (Fact::Quick, 60),
        ]),
    }
}

/// Fell into the chasm while running from three goblins.
#[must_use]
pub fn faller() -> Sample {
    Sample {
        name: "faller",
        about: About {
            name: String::from("Bek"),
            pronoun: Pronoun::He,
            dungeon: Some(String::from("the Caves")),
        },
        facts: facts(vec![
            blow("the fall into the chasm", None, 90),
            (Fact::Fled, 60),
            (Fact::OwnDoing, 80),
            depth(4, true),
            skill("Pyromancy", 3, SkillKind::Spell),
        ]),
    }
}

/// Bled out from a cut a goblin gave, on the second floor.
#[must_use]
pub fn bleeder() -> Sample {
    Sample {
        name: "bleeder",
        about: About {
            name: String::from("Ilse"),
            pronoun: Pronoun::She,
            dungeon: Some(String::from("the Caves")),
        },
        facts: facts(vec![
            (
                Fact::Blow {
                    by: String::from("the bleeding"),
                    amount: 2,
                    who: Some(String::from("goblin")),
                    fall: false,
                    bled: true,
                },
                60,
            ),
            (Fact::Numbers(1), 50),
            depth(2, false),
            skill("Dagger", 3, SkillKind::Melee),
            (Fact::Hurt { health: 4 }, 60),
        ]),
    }
}

/// A ruin at camp, years after the life ended below: the death's facts (the tired archer's)
/// and what camp knew, weighed as `facts::of_life` weighs them. A person at camp knows only
/// `facts::CAMP_KNOWS` of it.
#[must_use]
pub fn ruin() -> Sample {
    let mut list = tired_archer().facts.0;
    list.extend(
        facts(vec![
            (
                Fact::WentDown {
                    dungeon: String::from("Caves"),
                },
                60,
            ),
            (Fact::NotBack, 70),
            (Fact::Hearsay, 30),
            (
                Fact::Origin {
                    name: String::from("Wanderer"),
                },
                40,
            ),
            (
                Fact::Carried {
                    item: String::from("short bow"),
                },
                50,
            ),
            (
                Fact::Ago {
                    gap: String::from("years"),
                },
                60,
            ),
        ])
        .0,
    );
    Sample {
        name: "ruin",
        about: ana(),
        facts: Facts(list),
    }
}

/// Every named set, in the order the samples print them.
#[must_use]
pub fn all() -> Vec<Sample> {
    vec![
        tired_archer(),
        bare(),
        rich(),
        sleeper(),
        faller(),
        bleeder(),
    ]
}

/// A floor to arrive at: its families, weighed by `facts::arrival` as play weighs them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    pub name: &'static str,
    pub facts: Facts,
}

fn family(name: &str, count: usize, dozing: usize, new: bool, known: bool) -> Family {
    Family {
        name: name.to_string(),
        count,
        dozing,
        new,
        known,
    }
}

/// The floors the samples arrive at: the plan's Caves floor (goblins asleep but for a scout,
/// rats asleep), all asleep, crowded, and a floor below where a new family lives.
#[must_use]
pub fn arrivals() -> Vec<Arrival> {
    vec![
        Arrival {
            name: "a scout awake",
            facts: grounded(
                arrival(&[
                    family("Goblin", 5, 4, false, true),
                    family("Rat", 3, 3, false, true),
                ]),
                &[("water", 4), ("grass", 7)],
            ),
        },
        Arrival {
            name: "the warren",
            facts: grounded(
                arrival(&[
                    family("Goblin", 6, 4, false, true),
                    family("GoblinBrute", 1, 1, true, true),
                ]),
                &[("barricade", 3), ("fire", 1), ("tunnel", 1)],
            ),
        },
        Arrival {
            name: "the deep, broken",
            facts: grounded(
                arrival(&[family("CaveApe", 1, 1, true, false)]),
                &[("chasm", 9), ("water", 12)],
            ),
        },
        Arrival {
            name: "all asleep",
            facts: arrival(&[
                family("Goblin", 4, 4, false, true),
                family("Rat", 2, 2, false, true),
            ]),
        },
        Arrival {
            name: "crowded",
            facts: arrival(&[
                family("Goblin", 7, 5, false, true),
                family("Rat", 4, 0, false, true),
                family("GoblinBrute", 1, 1, false, true),
            ]),
        },
        Arrival {
            name: "a newcomer, unseen",
            facts: arrival(&[
                family("Goblin", 6, 6, false, true),
                family("GoblinShaman", 2, 1, true, false),
            ]),
        },
        Arrival {
            name: "one sleeper",
            facts: arrival(&[family("Rat", 1, 1, false, true)]),
        },
    ]
}
