use hecs::Entity;

use super::chebyshev;
use crate::entity::{Dead, Health, Position, SpawnSeq};
use crate::fov;
use crate::map::Tile;
use crate::ranged::line;
use crate::side;
use crate::state::GameState;

/// Where the nearest living enemy `actor` perceives stands.
pub(super) fn nearest_enemy(
    state: &GameState,
    actor: Entity,
    me: Position,
) -> Option<(Entity, Position)> {
    let world = &state.world;
    let candidates: Vec<(Entity, Position, SpawnSeq)> = world
        .query::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, _, _)| other != actor && side::enemies(world, actor, other))
        .map(|(other, pos, seq)| (other, *pos, *seq))
        .collect();
    candidates
        .into_iter()
        .filter(|&(other, at, _)| perceives(&state.sight(), actor, me, other, at))
        .min_by_key(|&(_, at, seq)| (chebyshev(me, at), seq))
        .map(|(other, at, _)| (other, at))
}

/// Whether `actor`, standing at `me`, perceives `other` at `at`. The player
/// is perceived through the player's view (`can_see_player`). Anyone else
/// only when both are in the player's view, within sight radius of each
/// other, with open ground on the line between: an approximation that needs
/// no view per actor, so creatures out of the player's sight never fight
/// each other (ADR 0015).
pub(crate) fn perceives(
    sight: &crate::fov::Sight<'_>,
    actor: Entity,
    me: Position,
    other: Entity,
    at: Position,
) -> bool {
    if crate::fov::in_grass_beyond(sight.map, at, Some(me)) {
        return false;
    }
    if other == sight.player {
        return can_see_player(sight, actor);
    }
    let shown = |pos: Position| sight.visible.get(pos.x, pos.y) == Some(&true);
    let (dx, dy) = (at.x - me.x, at.y - me.y);
    shown(me)
        && shown(at)
        && dx * dx + dy * dy <= fov::RADIUS * fov::RADIUS
        && line((me.x, me.y), (at.x, at.y))
            .into_iter()
            .all(|(x, y)| Tile::is_transparent(sight.map.get(x, y)))
}

/// Whether `actor` perceives the player.
///
/// Assumption: an actor sees the player iff the actor's tile is in the
/// player's visible set (`GameState::visible`). That is only sound while
/// all three hold:
/// - FOV is symmetric (`fov` — Ford's shadowcasting), so "the player sees
///   me" equals "I see the player";
/// - lighting is uniform (no darkness makes one side unseen);
/// - every actor's sight radius equals the player's (`fov::RADIUS`). A
///   held light stretches the player's view past it; the player is then
///   lit, so being seen from as far as they see is the point, not a bug.
///
/// Break any of them and this needs the actor's own view. ADR 0007.
pub(crate) fn can_see_player(sight: &crate::fov::Sight<'_>, actor: Entity) -> bool {
    sight
        .world
        .get::<&Position>(actor)
        .is_ok_and(|pos| sight.visible.get(pos.x, pos.y) == Some(&true))
}
