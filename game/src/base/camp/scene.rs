//! The camp's scene and the first dive's fix (docs/plans/first-scene.md): the one-armed man a
//! lineage's first character arrives to, and where that character's first dive must go.

use serde::Deserialize;

use crate::base::blueprint::BlueprintError;
use crate::base::components::Appearance;
use crate::map::{Terrain, Tile};
use crate::vault;

/// What a lineage's first dive is fixed to, until its character first comes
/// home: the phase waited for (a key in `data/phases.ron`) and the dungeon
/// entered (one of the camp's entrances).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FirstDive {
    pub phase: String,
    pub dungeon: String,
}

/// A scene (docs/glossary.md): one figure on the camp's map and the beats he
/// plays. Presentation only: no rule reads it and nothing in it is an entity,
/// so a game that skips it is the same game (docs/plans/first-scene.md).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    /// His look, written as a blueprint writes its `Appearance`.
    pub figure: Appearance,
    pub stands: (i32, i32),
    pub leaves_to: (i32, i32),
    /// Fixed lines, not a telling, since one of them is wrong on purpose
    /// (docs/gdd.md, The first dive). Exactly one `Leave`, and it is last.
    pub beats: Vec<Beat>,
    /// His walk from `stands` to `leaves_to`, both included: computed at load,
    /// so data names two tiles and never a route that the layout can outgrow.
    #[serde(skip)]
    pub path: Vec<(i32, i32)>,
}

/// One step of a `Scene`, with the text it shows and logs.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum Beat {
    /// A caption.
    Narrate(String),
    /// The figure's words.
    Say(String),
    /// A caption while the figure walks out.
    Leave(String),
}

impl Beat {
    pub fn text(&self) -> &str {
        match self {
            Self::Narrate(text) | Self::Say(text) | Self::Leave(text) => text,
        }
    }
}

/// The fix on `state`'s first dive, while it holds: the camp has one, and this character is a
/// lineage's first and has not yet come home.
pub(crate) fn fix(state: &crate::base::state::GameState) -> Option<&FirstDive> {
    if !state.kept().first_dive_fixed {
        return None;
    }
    crate::base::camp::camp(&state.blueprints)?
        .first_dive
        .as_ref()
}

/// The words of the game's own reason `name`, from `data/reasons.ron`.
pub(crate) fn words(state: &crate::base::state::GameState, name: &str) -> String {
    let reasons = state.blueprints.reasons();
    reasons.words(reasons.own(name), "", "")
}

/// `scene` checked against the camp's `map`, with its figure's walk: the
/// shortest, stepping as the player does (eight ways, a fixed neighbour order
/// breaking ties).
pub(super) fn staged(mut scene: Scene, terrain: &Terrain) -> Result<Scene, BlueprintError> {
    let bad = |why: String| BlueprintError::BadCamp(why);
    let leaves = scene
        .beats
        .iter()
        .filter(|beat| matches!(beat, Beat::Leave(_)))
        .count();
    if leaves != 1 || !matches!(scene.beats.last(), Some(Beat::Leave(_))) {
        return Err(bad(
            "first_arrival's beats need exactly one Leave, and it must be last".into(),
        ));
    }
    for (name, (x, y)) in [("stands", scene.stands), ("leaves_to", scene.leaves_to)] {
        if !Tile::is_open(terrain.get(x, y)) {
            return Err(bad(format!(
                "first_arrival's {name} {:?} is not a tile one can stand on",
                (x, y)
            )));
        }
    }
    let mut path = vault::shortest(terrain, scene.stands, scene.leaves_to)
        .ok_or_else(|| bad("first_arrival has no path from stands to leaves_to".into()))?;
    path.reverse();
    scene.path = path;
    Ok(scene)
}
