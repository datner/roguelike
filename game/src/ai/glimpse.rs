//! Glimpses (docs/plans/darkness.md, ADR 0041): a light a creature sees but
//! cannot make out. Nothing wakes by light and nothing shouts at it: a torch
//! draws the awake and curious, one by one, never the floor.

use hecs::Entity;

use super::{chebyshev, fellows, reach, sight};
use crate::entity::{Dead, Dozing, Glimpse, Health, Hostile, Position, Quarry, Reaction, SpawnSeq};
use crate::fov;
use crate::side;
use crate::state::GameState;
use crate::state::Reads;

/// How many creatures go to a glimpse at a time, the nearest by path (ties on
/// `SpawnSeq`); the rest keep to what they were doing. [Claude] draft
pub(super) const GLIMPSE_AT_ONCE: usize = 2;

/// What `actor`, at `me`, glimpses: its kind's `Reaction` and the nearest lit
/// tile it sees holding a creature it cannot make out. Only an awake hostile
/// with no quarry glimpses, and with `kin_lights` not while any creature of
/// its side holds a lit light (that light is its scout's). `None`: nothing.
pub(super) fn glimpsed(
    state: &GameState,
    actor: Entity,
    me: Position,
) -> Option<(Reaction, Position)> {
    let world = &state.world;
    let glimpse = *state.part::<Glimpse>(actor)?;
    if glimpse.react == Reaction::Ignore
        || !state.part::<Hostile>(actor).is_some()
        || state.part::<Dozing>(actor).is_some()
        || state.part::<Quarry>(actor).is_some()
    {
        return None;
    }
    if glimpse.kin_lights
        && fellows(state, actor)
            .into_iter()
            .any(|(kin, _)| fov::held(Reads::of(world), kin).is_some())
    {
        return None;
    }
    let sight = state.sight();
    let far = fov::eyes(Reads::of(world), actor).far;
    state
        .select::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, &at, _)| {
            other != actor
                && side::enemies(Reads::of(world), actor, other)
                && sight.lit.get(at.x, at.y) == Some(&true)
                && fov::within(me, at, far)
                && !fov::in_grass_beyond(sight.map, at, Some(me))
                && sight::in_line(&sight, me, other, at)
                && !sight::perceives(&sight, actor, me, other, at)
        })
        .map(|(_, &at, &seq)| (chebyshev(me, at), seq, at))
        .min_by_key(|&(distance, seq, _)| (distance, seq))
        .map(|(_, _, at)| (glimpse.react, at))
}

/// Whether `actor`, which glimpses a light at `to`, is among the
/// `GLIMPSE_AT_ONCE` creatures that go to look: those that `Approach`, nearest
/// by path to their light, ties on `SpawnSeq`.
pub(super) fn goes(state: &GameState, actor: Entity) -> bool {
    let mut going: Vec<(i32, SpawnSeq, Entity)> = state
        .select::<(Entity, &Position, &SpawnSeq)>()
        .with::<(&Hostile, &Health)>()
        .without::<&Dead>()
        .iter()
        .filter_map(|(who, &at, &seq)| {
            let (Reaction::Approach, to) = glimpsed(state, who, at)? else {
                return None;
            };
            let way = reach(state, who, at);
            // The lit tile holds a creature, which may not be walkable: count
            // to it or to the ground beside it.
            let steps = (-1..=1)
                .flat_map(|dy| (-1..=1).map(move |dx| (to.x + dx, to.y + dy)))
                .filter_map(|(x, y)| way.dist.get(x, y).copied())
                .filter(|&steps| steps >= 0)
                .min()?;
            Some((steps, seq, who))
        })
        .collect();
    going.sort_by_key(|&(steps, seq, _)| (steps, seq));
    going
        .into_iter()
        .take(GLIMPSE_AT_ONCE)
        .any(|(_, _, who)| who == actor)
}
