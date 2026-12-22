use hecs::Entity;

use crate::base::reasons as reason;
use crate::entity::{Area, Position, Shape};
use crate::map::Tile;
use crate::ranged;
use crate::side;
use crate::spell;
use crate::state::{GameState, Reads};

use super::ready::ready;
use super::{Ready, Refusal};

/// Where a technique aimed at a tile goes: whom it strikes and where its
/// performer ends up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Footprint {
    /// Who the blows fall on, in `SpawnSeq` order for an area.
    pub targets: Vec<Entity>,
    /// Where the performer stands when the blows land.
    pub stand: (i32, i32),
    /// The ground an area technique sweeps; empty for one blow.
    pub area: Vec<(i32, i32)>,
}

/// What `ready` aimed at `at` would strike from where `actor` stands, or why
/// it can't. One blow needs an enemy on `at`, in reach and view, on a
/// straight or diagonal line with open, empty ground between. An area is
/// aimed like a spell of its shape (ADR 0014) and must catch an enemy.
pub(crate) fn footprint(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    at: (i32, i32),
) -> Result<Footprint, Refusal> {
    let Some(from) = ranged::position(state, actor) else {
        return Err(Refusal::of(state, reason::NOWHERE));
    };
    if let Some(area) = ready.area {
        return swept(state, actor, ready, area, from, at);
    }
    if ready.loose {
        return loosed(state, actor, ready, from, at);
    }
    // Reach 0 is a technique done to oneself (Brace): it is aimed at the
    // performer's own tile and strikes no one.
    if ready.reach == 0 {
        return if from == at {
            Ok(Footprint {
                targets: Vec::new(),
                stand: from,
                area: Vec::new(),
            })
        } else {
            Err(Refusal::of(state, reason::OUT_OF_REACH))
        };
    }
    if from == at {
        return Err(Refusal::of(state, reason::AT_SELF));
    }
    let (dx, dy) = (at.0 - from.0, at.1 - from.1);
    if dx != 0 && dy != 0 && dx.abs() != dy.abs() {
        return Err(Refusal::of(state, reason::NOT_IN_LINE));
    }
    let distance = dx.abs().max(dy.abs());
    if distance > ready.reach {
        return Err(Refusal::of(state, reason::OUT_OF_REACH));
    }
    if !in_view(state, actor, at) {
        return Err(Refusal::of(state, reason::UNSEEN));
    }
    let step = (dx.signum(), dy.signum());
    let between = (1..distance).map(|k| (from.0 + step.0 * k, from.1 + step.1 * k));
    for tile in between {
        if !Tile::is_open(state.map.get(tile.0, tile.1)) || spell::occupied(state.reads(), tile) {
            return Err(Refusal::of(state, reason::IN_THE_WAY));
        }
    }
    let target = creature_at(state.reads(), at)
        .filter(|&target| side::enemies(state.reads(), actor, target))
        .ok_or_else(|| Refusal::of(state, reason::NO_ENEMY))?;
    let moves = ready
        .dash
        .map_or(0, |dash| dash.tiles.clamp(0, distance - 1));
    Ok(Footprint {
        targets: vec![target],
        stand: (from.0 + step.0 * moves, from.1 + step.1 * moves),
        area: Vec::new(),
    })
}

/// Whom the wielded weapon's shape strikes besides a one-creature
/// technique's target, from where the performer stands when the blow lands
/// (`footprint.stand`, after a dash): what `Perform`'s Do strikes through
/// `command::shaped_blow`, for the preview and the forecast. Nothing for an
/// area (its footprint is its shape), a shot or an unarmed blow (ADR 0028).
pub(crate) fn shaped(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    footprint: &Footprint,
) -> Vec<Entity> {
    match footprint.targets.as_slice() {
        [target] if ready.area.is_none() && !ready.loose && !ready.mods.unarmed => {
            crate::command::shaped_victims_from(state, actor, footprint.stand, *target)
        }
        _ => Vec::new(),
    }
}

/// The ground a performance of `ready` at `at` would strike, for a forecast
/// (`ai::intent`): a shot's line of flight from where it is loosed, an area's
/// tiles, else the struck creatures' tiles (as a wind-up marks them).
pub(crate) fn marked(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    footprint: &Footprint,
    at: (i32, i32),
) -> Vec<(i32, i32)> {
    if ready.loose
        && let Ok(shot) = fired(state, actor, ready, footprint.stand)
    {
        return ranged::flight(state, actor, footprint.stand, at, shot.range).path;
    }
    if !footprint.area.is_empty() {
        return footprint.area.clone();
    }
    footprint
        .targets
        .iter()
        .chain(&shaped(state, actor, ready, footprint))
        .filter_map(|&target| ranged::position(state, target))
        .collect()
}

/// A shot's footprint: aimed within reach and view, stepping back first if it
/// dashes away (open, empty ground behind), then flying as a plain shot does
/// from there (`ranged::flight`): whoever is first in line must be an enemy.
pub(crate) fn loosed(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    from: (i32, i32),
    at: (i32, i32),
) -> Result<Footprint, Refusal> {
    if from == at {
        return Err(Refusal::of(state, reason::AT_SELF));
    }
    if ranged::distance(from, at) > ready.reach {
        return Err(Refusal::of(state, reason::OUT_OF_REACH));
    }
    if !in_view(state, actor, at) {
        return Err(Refusal::of(state, reason::UNSEEN));
    }
    let mut stand = from;
    if let Some(dash) = ready.dash.filter(|dash| dash.away) {
        let back = ((from.0 - at.0).signum(), (from.1 - at.1).signum());
        for _ in 0..dash.tiles {
            let next = (stand.0 + back.0, stand.1 + back.1);
            if !Tile::is_open(state.map.get(next.0, next.1)) || spell::occupied(state.reads(), next)
            {
                return Err(Refusal::of(state, reason::NO_ROOM_BEHIND));
            }
            stand = next;
        }
    }
    let shot = fired(state, actor, ready, stand)?;
    let flight = ranged::flight(state, actor, stand, at, shot.range);
    let target = flight
        .hit
        .filter(|&target| side::enemies(state.reads(), actor, target))
        .ok_or_else(|| Refusal::of(state, reason::NO_ENEMY))?;
    Ok(Footprint {
        targets: vec![target],
        stand,
        area: Vec::new(),
    })
}

/// The shot a `Loose` technique fires from `stand`: the launcher's next
/// arrow (`ranged::ready_fire_from`, so point blank is judged there), surer
/// and harder by its mods. Its damage is scaled here, since the shot rolls
/// it itself; `ready.strike` stays unscaled, as a blow's does.
pub(crate) fn fired(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    stand: (i32, i32),
) -> Result<ranged::Ready, Refusal> {
    let mut shot = ranged::ready_fire_from(state, actor, Some(stand)).map_err(Refusal::Shot)?;
    let (low, high) = shot.strike.range();
    shot.strike.accuracy += ready.mods.accuracy;
    shot.strike.min = ready.mods.scale(low);
    shot.strike.max = ready.mods.scale(high);
    shot.strike.bonus = 0;
    Ok(shot)
}

fn in_view(state: &GameState, actor: Entity, at: (i32, i32)) -> bool {
    actor != state.player()
        || state
            .memory
            .visible
            .get(at.0, at.1)
            .copied()
            .unwrap_or(false)
}

/// An area technique's footprint: the shape's ground (`spell::cover`, so a
/// spell and a technique of one shape catch the same creatures), aimed as a
/// spell of that shape is, catching at least one enemy.
fn swept(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    area: Area,
    from: (i32, i32),
    at: (i32, i32),
) -> Result<Footprint, Refusal> {
    match area.shape {
        Shape::Nova { .. } => {}
        Shape::Cone | Shape::Beam if from == at => {
            return Err(Refusal::of(state, reason::AT_SELF));
        }
        Shape::Cone | Shape::Beam => {}
        Shape::Burst { .. } => {
            if ranged::distance(from, at) > ready.reach {
                return Err(Refusal::of(state, reason::OUT_OF_REACH));
            }
            if !in_view(state, actor, at) {
                return Err(Refusal::of(state, reason::UNSEEN));
            }
        }
    }
    let spell::Cover {
        tiles, mut caught, ..
    } = spell::cover(state, actor, area, from, at, ready.reach);
    // A blow never falls on its own performer.
    caught.retain(|&target| target != actor);
    if !caught
        .iter()
        .any(|&target| side::enemies(state.reads(), actor, target))
    {
        return Err(Refusal::of(state, reason::NO_ENEMY));
    }
    Ok(Footprint {
        targets: caught,
        stand: from,
        area: tiles,
    })
}

/// The living creature standing on `at`, if any.
pub(crate) fn creature_at(reads: Reads<'_>, at: (i32, i32)) -> Option<Entity> {
    reads
        .select::<(Entity, &Position, &crate::entity::Health)>()
        .without::<&crate::entity::Dead>()
        .iter()
        .find(|&(_, pos, _)| (pos.x, pos.y) == at)
        .map(|(entity, _, _)| entity)
}

/// Why `Perform` can't go: readiness first, then where it is aimed.
/// `Refusal::words` words it for the refused input, from the same world.
pub(crate) fn refusal(
    state: &GameState,
    actor: Entity,
    technique: Entity,
    at: (i32, i32),
) -> Option<Refusal> {
    match ready(state, actor, technique) {
        Err(refusal) => Some(refusal),
        Ok(ready) => footprint(state, actor, &ready, at).err(),
    }
}
