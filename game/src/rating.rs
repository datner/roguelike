//! A creature's rating: one number for how much it takes to face it, read from
//! what it is and wears, never written (docs/plans/sparks.md, Decisions).
//! `isqrt(offence × defence)`: a square root keeps a pair's sum meaningful.
//! Techniques, spells and ranged attacks add nothing yet; the bench's Ratings
//! table shows where that misleads.

use hecs::{Entity, World};

use crate::blueprint::{Blueprints, ComponentDef};
use crate::damage_type::DamageTypeId;
use crate::entity::{Dozing, Health, Hostile, Position, Speed};
use crate::state::GameState;
use crate::view::total_armor;

/// What a creature without a `Speed` acts at: the standard turn.
const STANDARD_SPEED: u64 = 100;

/// `creature`'s rating from what its world holds: its blow (as `combat::strike`
/// makes it, so a weapon and the skill level count), its `Speed`, its current
/// `Health`, and the armour it wears against slashing, summed as `Damage`'s
/// `Taken` sums it (`view::total_armor`). A creature with no blow or no health
/// rates 0.
fn of(world: &World, blueprints: &Blueprints, creature: Entity) -> u32 {
    let Some(dice) = crate::combat::strike(world, blueprints.skills(), creature) else {
        return 0;
    };
    let health = world
        .get::<&Health>(creature)
        .map_or(0, |health| u64::try_from(health.current).unwrap_or(0));
    let speed = world
        .get::<&Speed>(creature)
        .map_or(STANDARD_SPEED, |speed| u64::from(speed.0));
    let armor = u64::try_from(total_armor(world, creature).of(DamageTypeId::SLASHING)).unwrap_or(0);
    let blow = u64::try_from(dice.min + dice.max).unwrap_or(0);
    // Mean blow in tenths, scaled by speed (per 100) and the level's tenths.
    let offence = blow * 5 * speed * (10 + u64::from(dice.level));
    let defence = health * (10 + armor);
    // offence carries ×1000 (tenths, speed percent, level tenths) and defence ×10.
    u32::try_from((offence * defence / 10_000).isqrt()).unwrap_or(u32::MAX)
}

/// `creature`'s rating now, at its current health.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "read by the spark meter; tests read it now")
)]
pub(crate) fn rating(state: &GameState, creature: Entity) -> u32 {
    of(&state.world, &state.blueprints, creature)
}

/// What `viewer` faces: the ratings of every awake hostile on a tile the
/// player sees, summed (ADR 0007: the view is the player's grid). The viewer
/// itself is never counted.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "read by the spark meter; tests read it now")
)]
pub(crate) fn faced(state: &GameState, viewer: Entity) -> u32 {
    let mut query = state
        .world
        .query::<(Entity, &Position)>()
        .with::<&Hostile>()
        .without::<&Dozing>();
    query
        .iter()
        .filter(|&(creature, pos)| {
            creature != viewer && state.memory.visible.get(pos.x, pos.y) == Some(&true)
        })
        .map(|(creature, _)| rating(state, creature))
        .fold(0, u32::saturating_add)
}

/// Every hostile blueprint's rating, built as the spawner builds it (its
/// equipment worn), in name order, for the bench. Dolls are the bench's own
/// fixtures, not creatures, and are left out.
pub fn ratings(state: &GameState) -> Vec<(String, u32)> {
    let mut scratch = World::new();
    let mut out = Vec::new();
    for (id, blueprint) in state.blueprints.all() {
        let hostile = blueprint.components.contains(&ComponentDef::Hostile);
        if !hostile || blueprint.name.ends_with("Doll") {
            continue;
        }
        let Ok(creature) = state.blueprints.spawn_id(&mut scratch, id) else {
            continue;
        };
        let rating = of(&scratch, &state.blueprints, creature);
        out.push((blueprint.name.clone(), rating));
        scratch.clear();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spawn::Spawn;

    fn state() -> GameState {
        let blueprints = Blueprints::load(&crate::testkit::data()).unwrap();
        GameState::new(1, blueprints).unwrap()
    }

    fn spawn(state: &mut GameState, name: &str, at: (i32, i32)) -> Entity {
        state.spawn(Spawn::blueprint(name).at(at.0, at.1)).unwrap()
    }

    #[test]
    fn a_goblin_rates_above_a_rat_and_below_a_brute() {
        let mut state = state();
        let rat = spawn(&mut state, "Rat", (1, 1));
        let goblin = spawn(&mut state, "Goblin", (2, 1));
        let brute = spawn(&mut state, "GoblinBrute", (3, 1));
        let (rat, goblin, brute) = (
            rating(&state, rat),
            rating(&state, goblin),
            rating(&state, brute),
        );
        assert!(rat < goblin, "rat {rat} goblin {goblin}");
        assert!(goblin < brute, "goblin {goblin} brute {brute}");
    }

    #[test]
    fn two_goblins_in_view_face_more_than_one() {
        let mut state = state();
        let viewer = state.player;
        crate::testkit::see_everything(&mut state);
        spawn(&mut state, "Goblin", (1, 1));
        let one = faced(&state, viewer);
        spawn(&mut state, "Goblin", (2, 1));
        let two = faced(&state, viewer);
        assert!(one > 0 && two > one, "one {one} two {two}");
    }

    #[test]
    fn a_hurt_viewer_rates_below_itself_at_full_health() {
        let mut state = state();
        let player = state.player;
        let full = rating(&state, player);
        let Health { current, max } = *state.world.get::<&Health>(player).unwrap();
        state.give(
            player,
            Health {
                current: current / 2,
                max,
            },
        );
        assert!(rating(&state, player) < full);
    }

    #[test]
    fn every_hostile_blueprint_has_a_rating() {
        let ratings = ratings(&state());
        assert!(ratings.iter().any(|(name, _)| name == "Goblin"));
    }
}
