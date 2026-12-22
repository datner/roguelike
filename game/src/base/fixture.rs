//! Test fixtures that core alone can build, behind the `testing` feature so `game`'s tests use them too (docs/plans/core-lift.md, Where test support lives). Fixtures that need a start, phases or dungeons live in `game`'s testkit.

use crate::base::blueprints::ComponentDef;
use crate::base::entity::{Body, BodyPart, PartKind, Position};
use crate::base::state::GameState;

/// Head, body, two hands: enough anatomy for the test items.
pub fn test_body() -> ComponentDef {
    let part = |kind, name: &str| BodyPart {
        kind,
        name: name.to_string(),
    };
    ComponentDef::Body(Body(vec![
        part(PartKind::Head, "head"),
        part(PartKind::Body, "body"),
        part(PartKind::Hand, "right hand"),
        part(PartKind::Hand, "left hand"),
    ]))
}

pub fn player_position(state: &GameState) -> Position {
    *state.part::<Position>(state.player).unwrap()
}
