use hecs::Entity;

use super::chebyshev;
use crate::entity::{Dead, Health, Position, SpawnSeq};
use crate::fov;
use crate::map::Tile;
use crate::ranged::line;
use crate::side;
use crate::state::GameState;
use crate::state::Reads;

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
        .filter(|&(other, _, _)| other != actor && side::enemies(Reads::of(world), actor, other))
        .map(|(other, pos, seq)| (other, *pos, *seq))
        .collect();
    candidates
        .into_iter()
        .filter(|&(other, at, _)| perceives(&state.sight(), actor, me, other, at))
        .min_by_key(|&(_, at, seq)| (chebyshev(me, at), seq))
        .map(|(other, at, _)| (other, at))
}

/// Whether `actor`, standing at `me`, perceives `other` at `at`: sight is line
/// and light (ADR 0041). The two must be in line, and `at` within the actor's
/// dark sight, or lit and within the distance it makes a lit creature out
/// (`Eyes`). The player perceives what they see (`visible`).
///
/// In line: with the player, the actor's tile is in the player's line, which
/// is symmetric (Ford's FOV). Between two creatures, both are in the player's
/// line and the straight line between them is open: an approximation that
/// needs no view per actor, so creatures out of the player's line never fight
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
    if actor == sight.player {
        return flag(sight.visible, at);
    }
    let eyes = fov::eyes(Reads::of(sight.world), actor);
    in_line(sight, me, other, at)
        && (fov::within(me, at, eyes.dark)
            || flag(sight.lit, at) && fov::within(me, at, eyes.clear))
}

/// Whether `other` at `at` is in line of a creature at `me` (see `perceives`).
pub(super) fn in_line(
    sight: &crate::fov::Sight<'_>,
    me: Position,
    other: Entity,
    at: Position,
) -> bool {
    if other == sight.player {
        flag(sight.los, me)
    } else {
        flag(sight.los, me)
            && flag(sight.los, at)
            && line((me.x, me.y), (at.x, at.y))
                .into_iter()
                .all(|(x, y)| Tile::is_transparent(sight.map.get(x, y)))
    }
}

/// Whether the player sees `actor`'s tile: what a log line about it, or the
/// mourner's rule, asks. Not whether `actor` sees the player (`perceives`):
/// the two differ since sight is line and light (ADR 0041).
pub(crate) fn in_view(sight: &crate::fov::Sight<'_>, actor: Entity) -> bool {
    sight
        .world
        .get::<&Position>(actor)
        .is_ok_and(|pos| flag(sight.visible, *pos))
}

/// Whether `actor` perceives the player (`perceives`, from where it stands).
/// Not "the player sees it" (`in_view`): a goblin in the dark sees an unlit
/// player who does not see it (ADR 0041, superseding ADR 0007's shared view).
/// Perception itself goes through `perceives` (`nearest_enemy`); tests ask
/// this.
#[cfg(test)]
pub(crate) fn can_see_player(sight: &crate::fov::Sight<'_>, actor: Entity) -> bool {
    let Ok(me) = sight.world.get::<&Position>(actor).map(|p| *p) else {
        return false;
    };
    let Ok(at) = sight.world.get::<&Position>(sight.player).map(|p| *p) else {
        return false;
    };
    perceives(sight, actor, me, sight.player, at)
}

fn flag(grid: &crate::map::Grid<bool>, at: Position) -> bool {
    grid.get(at.x, at.y) == Some(&true)
}
