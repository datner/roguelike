//! The blueprint vocabulary core names: an id into the loaded set. The loader and
//! the tables stay in `blueprint`, which re-exports this.

use std::path::PathBuf;

use crate::base::entity::School;

/// Everything that can go wrong loading or resolving content.
#[derive(Debug)]
pub enum BlueprintError {
    Io(PathBuf, std::io::Error),
    Parse(PathBuf, Box<ron::error::SpannedError>),
    UnknownBlueprint(String),
    UnknownParent {
        child: String,
        parent: String,
    },
    UnknownEquipment {
        owner: String,
        item: String,
    },
    UnknownEffect {
        owner: String,
        effect: String,
    },
    UnknownSummon {
        owner: String,
        summon: String,
    },
    UnknownSpell {
        owner: String,
        spell: String,
    },
    UnknownTechnique {
        owner: String,
        technique: String,
    },
    NotAStyle {
        owner: String,
        item: String,
    },
    UnknownSkill {
        owner: String,
        skill: String,
    },
    /// `data/skills.ron` lists a skill twice.
    DuplicateSkill(String),
    /// `data/skills.ron` lacks a skill the code names (`skill::Core`).
    MissingSkill(String),
    TooManySkills,
    /// A discovery names a skill or proficiency blueprint that doesn't exist.
    UnknownInDiscovery {
        discovery: String,
        what: String,
    },
    EffectWithoutDuration {
        owner: String,
        effect: String,
    },
    /// Names along the cycle, starting and ending with the same blueprint.
    InheritanceCycle(Vec<String>),
    /// A recursive walk hit `MAX_DEPTH` or a resolution budget ran out.
    TooDeep(String),
    EquipmentCycle(Vec<String>),
    /// `item` can't be equipped, or `owner`'s `Body` has no free part for it.
    EquipmentDoesNotFit {
        owner: String,
        item: String,
    },
    /// Two of `owner`'s disciplines claim `school`; one must (ADR 0014).
    SchoolClaimedTwice {
        owner: String,
        school: School,
    },
    /// `owner` (a blueprint, or "terrain") names a sprite `tiles.ron` lacks.
    UnknownSprite {
        owner: String,
        sprite: String,
    },
    SpriteWithoutFrames(String),
    TooManySprites,
    BadDungeon {
        dungeon: String,
        why: String,
    },
    /// `data/vaults/<vault>.ron` breaks a rule (`vault::check`).
    BadVault {
        vault: String,
        why: String,
    },
    /// A new game needs a dungeon to start in.
    NoDungeon,
    BadCamp(String),
    /// `data/camp/` buildings or households break a rule (`camp::building::check`).
    BadSettlement(String),
    BadPhases(String),
    BadOrigins(String),
    BadLegacy(String),
    /// A reason listed twice, wordless, or the bracket's own missing.
    BadReasons(String),
    /// A hint listed twice or wordless (`hint::Hints::new`).
    BadHints(String),
    /// `data/rarity.ron` lists no rarity, one twice, odds 0, or odds not summing to 100
    /// (`rarity::Rarities::new`).
    BadRarity(String),
    /// A find-table entry that breaks a rule (`find::check`).
    BadFind(String),
    BadMeans(String),
    /// `data/damage.ron` is malformed.
    BadDamageType(String),
    /// A material, a yield or a property that doesn't add up.
    BadCraft(String),
    /// A thought missing, astray or reading wrong (`thought::resolve`).
    BadThoughts(String),
    /// An explanation missing, astray or empty (`explain::resolve`).
    BadExplanations(String),
    /// An angle, fragment or connective that doesn't add up (`telling::words`).
    BadTelling(String),
    /// A technique without the `Verb` its log needs.
    TechniqueWithoutVerb(String),
    /// A manual, a style's inventions or a discovery (`by`) hands out an
    /// ability, which only an origin gives (ADR 0025).
    AbilityHandedOut {
        by: String,
        ability: String,
    },
    /// A new game asked for an origin the content lacks.
    UnknownOrigin(String),
    /// Eyes that make out farther than they see a light, or see past the
    /// line `fov::FAR` follows (docs/plans/darkness.md).
    BadEyes(String),
    /// A content table that was not loaded, is not registered, or sits in a
    /// cycle of needs (`content::Content::require`, `content::Loader`).
    Missing(&'static str),
}

/// A blueprint's index in the `Blueprints` it was loaded into. Runtime-only:
/// ids depend on which files were loaded, so it has no serde derives and
/// anything persisted stores the blueprint's name instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlueprintId(pub u32);
