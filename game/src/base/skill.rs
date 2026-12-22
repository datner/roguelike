//! The skill vocabulary the closed lists name: a skill's id and its domain. The book that
//! hands the ids out and every rule over them stay in `skill`, which re-exports these.

use serde::{Deserialize, Serialize};

/// How a missile leaves its shooter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Launch {
    Thrown,
    /// From this launcher.
    Fired(hecs::Entity),
}

/// A skill's index in the `SkillBook` it was loaded into. Runtime-only, like
/// `BlueprintId`: anything persisted stores the skill's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SkillId(pub(crate) u16);

/// What area of life a skill belongs to. A style fills one slot per domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Domain {
    Martial,
    Defence,
    Magic,
    Lore,
    /// Being at home in a phase (docs/plans/phases.md).
    Attunement,
    /// Making things (docs/plans/crafting.md): never counts toward a fight.
    Craft,
}

/// What a discovery or a spark needs, as written in RON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Requirement {
    /// A skill, by name, at least at this level.
    Skill(String, u32),
    /// Being on a dive in this phase, by key (docs/plans/phases.md): the
    /// moment of inspiration must happen there.
    Phase(String),
}

/// What a spark gives, as written in RON: discovery's grants, plus a lump of
/// xp, kept apart from `Grant` so discoveries' RON stays as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SparkGrant {
    Proficiency(String),
    Style(String),
    Technique(String),
    Recipe(String),
    /// Xp into skills, by name. Never held, so it is always there to give.
    Xp(std::collections::BTreeMap<String, u32>),
}

/// One spark entry: `(grant, requires)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SparkEntry(pub SparkGrant, pub Vec<Requirement>);
