//! Hints (docs/plans/first-hour.md): a log line shown once, the first time the thing it
//! explains happens. A hint is data (`data/hints.ron`: a key, a trigger, the text); the triggers
//! are a closed list here, and each is fired from where the game already decides the thing, a
//! verb's Do or a command's applier, never from a handler (they never mutate) or a view.
//! The keys seen are saved with the character and written into their `Record`, so a lineage's
//! next character starts having seen what the last one did.

use serde::Deserialize;

use crate::base::blueprint::BlueprintError;
use crate::base::resolve::{Mutate, Resolve};
use crate::base::state::{GameState, LineKind};

/// What a hint explains the first time it happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Trigger {
    /// A hostile creature in view.
    HostileSeen,
    /// A sleeper in view.
    SleeperSeen,
    /// A tile a wind-up will strike, in view.
    Telegraph,
    /// More than one enemy beside the player.
    Outnumbered,
    /// A turn of the rest budget spent.
    RestSpent,
    /// Arrived on a floor with a way back to camp.
    WayLanding,
    /// Something discovered.
    Discovery,
    /// A proficiency gained.
    Proficiency,
    /// A style taken up.
    StyleFollowed,
    /// What is in hand stopped meeting a followed style, or a style was taken up unmet.
    StyleUnmet,
    /// An opening made on a creature.
    Opening,
    /// Picked up something camp would keep: a material.
    ItemToBank,
    /// Came home to camp.
    ArrivalHome,
    /// Made something at the workbench.
    Workbench,
    /// The first sign (the `FirstSign` vault's thing) in view.
    FirstSign,
}

/// One entry of `data/hints.ron`.
#[derive(Debug, Clone, Deserialize)]
pub struct Hint {
    pub key: String,
    pub trigger: Trigger,
    pub text: String,
}

/// The hints a content set has, in file order.
#[derive(Debug, Clone, Default)]
pub struct Hints(Vec<Hint>);

/// What to tell a newcomer the first time a thing happens
/// (`data/hints.ron`); none for content without.
pub fn hints(blueprints: &crate::base::blueprints::Blueprints) -> &Hints {
    static NONE: Hints = Hints(Vec::new());
    blueprints.table::<Hints>().unwrap_or(&NONE)
}

/// `blueprints` with `hints` as their table.
pub fn with_hints(
    mut blueprints: crate::base::blueprints::Blueprints,
    hints: Hints,
) -> crate::base::blueprints::Blueprints {
    blueprints.insert_table(hints);
    blueprints
}

/// The assembly's load step for hints (already checked by `Hints::new`).
pub fn install(
    blueprints: &mut crate::base::blueprints::Blueprints,
    content: &crate::content::Content,
) -> Result<(), BlueprintError> {
    blueprints.insert_table(content.require::<Hints>()?.clone());
    Ok(())
}

/// `hints.ron`; content without one has no hints.
impl crate::content::Table for Hints {
    const NAME: &'static str = "hints";

    fn needs() -> Vec<std::any::TypeId> {
        crate::content::after_damage_types()
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        match crate::content::optional::<Vec<Hint>>(src, "hints.ron")? {
            Some(list) => Self::new(list),
            None => Ok(Self::default()),
        }
    }
}

impl Hints {
    /// Keys unique, texts not empty; a trigger the code lacks already failed the parse.
    pub fn new(list: Vec<Hint>) -> Result<Self, BlueprintError> {
        for (at, hint) in list.iter().enumerate() {
            if list[..at].iter().any(|other| other.key == hint.key) {
                return Err(BlueprintError::BadHints(format!(
                    "{:?} is listed twice",
                    hint.key
                )));
            }
            if hint.text.trim().is_empty() {
                return Err(BlueprintError::BadHints(format!(
                    "{:?} says nothing",
                    hint.key
                )));
            }
        }
        Ok(Self(list))
    }

    pub fn all(&self) -> &[Hint] {
        &self.0
    }
}

/// Whether a hint for `trigger` is still unseen: a caller whose check costs a scan asks first,
/// so a seen hint costs nothing per turn.
pub fn pending(state: &GameState, trigger: Trigger) -> bool {
    crate::base::hint::hints(&state.blueprints)
        .all()
        .iter()
        .any(|hint| hint.trigger == trigger && !state.kept().hints.contains(&hint.key))
}

/// Logs each unseen hint of `trigger` and records its key. Only a verb's Do or a command's
/// applier calls it.
pub fn fire(state: &mut GameState, trigger: Trigger) {
    let fresh = fresh(state, trigger);
    let beside = state.beside();
    keep(beside.log, beside.kept, fresh);
}

/// `fire` for a caller holding the mutation capability: the same two steps, narrow.
pub fn fire_in(r: &mut Resolve<'_>, trigger: Trigger) {
    let fresh = fresh(r.state(), trigger);
    let beside = r.beside();
    keep(beside.log, beside.kept, fresh);
}

/// The (key, text) of each hint of `trigger` not yet seen, in blueprint order.
pub fn fresh(state: &GameState, trigger: Trigger) -> Vec<(String, String)> {
    crate::base::hint::hints(&state.blueprints)
        .all()
        .iter()
        .filter(|hint| hint.trigger == trigger && !state.kept().hints.contains(&hint.key))
        .map(|hint| (hint.key.clone(), hint.text.clone()))
        .collect()
}

/// Logs `fresh` (from `fresh`) and records each key as seen: the half of `fire` that writes, so
/// an applier holding `Beside` can call it.
pub fn keep(
    log: &mut crate::base::state::MessageLog,
    kept: &mut crate::base::state::Kept,
    fresh: Vec<(String, String)>,
) {
    for (key, text) in fresh {
        log.push_kind(text, LineKind::Hint);
        kept.hints.insert(key);
    }
}
