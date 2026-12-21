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
