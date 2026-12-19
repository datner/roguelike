//! Health that grows (docs/plans/sturdiness.md): max health is the blueprint's base plus what
//! Toughness adds, and Toughness grows by being hurt in a fight. One place pays the skill off, as
//! ADR 0017 asks. Sturdiness stays a composite: armor, resistances and avoidance are their own
//! layers, grown elsewhere.

use hecs::Entity;

use crate::command::DamageCause;
use crate::entity::{BaseHealth, Hardiness, Health, Wounds};
use crate::skill;
use crate::state::GameState;

/// A new holder's base, and its max health for the Toughness it starts with.
pub(crate) fn start(state: &mut GameState, entity: Entity) {
    if !state.world.satisfies::<&Hardiness>(entity) {
        return;
    }
    if let Ok(max) = state.world.get::<&Health>(entity).map(|health| health.max) {
        state.give(entity, BaseHealth(max));
    }
    refresh(state, entity);
}

/// Max health from Toughness right now: `per_level` per level.
fn from_toughness(state: &GameState, entity: Entity) -> i32 {
    let Ok(per_level) = state.world.get::<&Hardiness>(entity).map(|h| h.per_level) else {
        return 0;
    };
    let level = state.blueprints.skills().core().map_or(0, |core| {
        skill::level(skill::xp(&state.world, entity, core.toughness))
    });
    per_level * i32::try_from(level).unwrap_or(0)
}

/// Max health brought up to date with Toughness. What it gains is healed:
/// growing tougher never leaves you hurt.
pub(crate) fn refresh(state: &mut GameState, entity: Entity) {
    let Ok(base) = state.world.get::<&BaseHealth>(entity).map(|base| base.0) else {
        return;
    };
    let max = base + from_toughness(state, entity);
    if let Ok(mut health) = state.world.get::<&mut Health>(entity) {
        let grown = max - health.max;
        health.max = max;
        health.current = (health.current + grown.max(0)).min(max);
    }
}

/// Takes `dealt` off `entity`'s health and returns what is left, `None` if it
/// has no health. Only the `Damage` Do calls it: this module is the one
/// writer of `Health` (the `health-owner` rule), so how much a creature has
/// can never drift from what grows and heals it.
pub(crate) fn take(state: &mut GameState, entity: Entity, dealt: i32) -> Option<i32> {
    let mut health = state.world.get::<&mut Health>(entity).ok()?;
    health.current -= dealt;
    Some(health.current)
}

/// Heals `entity` by up to `amount`, never past its max; returns how much it
/// healed.
pub(crate) fn heal(state: &mut GameState, entity: Entity, amount: i32) -> i32 {
    let Ok(mut health) = state.world.get::<&mut Health>(entity) else {
        return 0;
    };
    let healed = amount.clamp(0, (health.max - health.current).max(0));
    health.current += healed;
    healed
}

/// Heals `entity` in full.
pub(crate) fn fill(state: &mut GameState, entity: Entity) {
    if let Ok(mut health) = state.world.get::<&mut Health>(entity) {
        health.current = health.max;
    }
}

/// `target` took `dealt` from `cause`: hurt by an enemy, it trains Toughness
/// (stakes, so familiarity and novelty apply) and owes the wound for
/// Recovery to heal back. A fall is not a fight.
pub(crate) fn hurt(state: &mut GameState, target: Entity, cause: DamageCause, dealt: i32) {
    let source = match cause {
        DamageCause::Melee { attacker, .. } | DamageCause::Ranged { attacker, .. } => attacker,
        DamageCause::Spell { caster, .. } => caster,
        DamageCause::Effect { effect } => effect,
        DamageCause::Fall => return,
    };
    if dealt <= 0 || !state.world.satisfies::<&crate::entity::Learner>(target) {
        return;
    }
    if let Ok(mut wounds) = state.world.get::<&mut Wounds>(target) {
        wounds.owed += u32::try_from(dealt).unwrap_or(0);
    } else {
        let owed = u32::try_from(dealt).unwrap_or(0);
        state.give(target, Wounds { owed });
    }
    // Tempering: the blow's types name what answers them, and a bigger bite
    // of max health teaches more. Effect damage has no type; its effect's own
    // `Tempers` trained when it was given.
    let mut tempered: Vec<skill::SkillId> = {
        let book = state.blueprints.skills();
        cause
            .types()
            .iter()
            .flat_map(|kind| book.tempered_by(kind).iter().copied())
            .collect()
    };
    tempered.sort();
    tempered.dedup();
    if !tempered.is_empty() {
        let max = state
            .world
            .get::<&Health>(target)
            .map_or(1, |health| health.max)
            .max(1);
        let share = u32::try_from(i64::from(dealt) * 100 / i64::from(max)).unwrap_or(0);
        let xp = skill::BASE_XP * (10 + share) / 10;
        skill::train(state, target, &tempered, source, xp);
    }
    refresh(state, target);
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::blueprint::Blueprints;
    use crate::damage::Damage;
    use crate::damage_type::DamageTypes;
    use crate::entity::Skills;
    use crate::state::tests::bare_state_with;

    fn data() -> Blueprints {
        crate::testkit::blueprints()
    }

    fn health(state: &GameState) -> (i32, i32) {
        let health = *state.world.get::<&Health>(state.player).unwrap();
        (health.current, health.max)
    }

    fn toughness_xp(state: &GameState) -> u32 {
        let core = state.blueprints.skills().core().unwrap();
        skill::xp(&state.world, state.player, core.toughness)
    }

    #[test]
    fn origins_start_at_their_own_health() {
        let blueprints = data();
        for origin in blueprints.origins() {
            let declared = blueprints
                .get(&origin.blueprint)
                .unwrap()
                .components
                .iter()
                .find_map(|def| match def {
                    crate::blueprint::ComponentDef::Health(h) => Some(h.max),
                    _ => None,
                })
                .unwrap();
            let state = GameState::new_as(1, data(), Some(&origin.key)).unwrap();
            // A starting Toughness level raises the declared health too.
            let max = declared + from_toughness(&state, state.player);
            assert_eq!(health(&state), (max, max), "{}", origin.key);
        }
    }

    #[test]
    fn a_blow_from_an_enemy_trains_toughness_and_a_fall_does_not() {
        let mut state = bare_state_with(data());
        let goblin = state
            .spawn(crate::spawn::Spawn::blueprint("Goblin").at(2, 1))
            .unwrap();
        let player = state.player;
        state.run(
            Damage {
                target: player,
                amount: 2,
                cause: DamageCause::Fall,
            }
            .into(),
        );
        assert_eq!(toughness_xp(&state), 0);
        state.run(
            Damage {
                target: player,
                amount: 8,
                cause: DamageCause::Melee {
                    attacker: goblin,
                    types: DamageTypes::single(crate::damage_type::DamageTypeId::SLASHING),
                    graze: false,
                    opened: false,
                },
            }
            .into(),
        );
        assert!(toughness_xp(&state) > 0);
        let owed = state.world.get::<&Wounds>(player).unwrap().owed;
        assert!(owed > 0 && owed <= 8, "the fall is no wound: {owed}");
    }

    /// The player takes a blow of `types` for `amount` from a goblin.
    fn blow(state: &mut GameState, types: DamageTypes, amount: i32) {
        let goblin = state
            .spawn(crate::spawn::Spawn::blueprint("Goblin").at(2, 1))
            .unwrap();
        let player = state.player;
        state.run(
            Damage {
                target: player,
                amount,
                cause: DamageCause::Melee {
                    attacker: goblin,
                    types,
                    graze: false,
                    opened: false,
                },
            }
            .into(),
        );
    }

    fn xp_of(state: &GameState, name: &str) -> u32 {
        let id = state.blueprints.skills().id(name).unwrap();
        skill::xp(&state.world, state.player, id)
    }

    #[test]
    fn a_bigger_share_of_max_health_tempers_more_and_each_tempered_skill_trains() {
        let slashing = DamageTypes::single(crate::damage_type::DamageTypeId::SLASHING);
        let mut small = bare_state_with(data());
        blow(&mut small, slashing, 4);
        let mut big = bare_state_with(data());
        blow(&mut big, slashing, 12);
        assert!(toughness_xp(&big) > toughness_xp(&small));
        assert!(toughness_xp(&small) > 0);
        let fire = DamageTypes::of(&[
            crate::damage_type::DamageTypeId::SLASHING,
            crate::damage_type::DamageTypeId::FIRE,
        ]);
        let mut both = bare_state_with(data());
        blow(&mut both, fire, 5);
        assert!(toughness_xp(&both) > 0);
        assert!(xp_of(&both, "Embers attunement") > 0);
    }

    #[test]
    fn a_second_identical_harm_tempers_less() {
        let slashing = DamageTypes::single(crate::damage_type::DamageTypeId::SLASHING);
        let mut state = bare_state_with(data());
        blow(&mut state, slashing, 8);
        let first = toughness_xp(&state);
        blow(&mut state, slashing, 8);
        assert!(toughness_xp(&state) - first < first);
    }

    #[test]
    fn being_knocked_off_balance_trains_poise() {
        let mut state = bare_state_with(data());
        let player = state.player;
        let blueprint = state.blueprints.id("OffBalance").unwrap();
        assert_eq!(xp_of(&state, "Poise"), 0);
        state.run(
            crate::verbs::ApplyEffect {
                target: player,
                blueprint,
                giver: None,
            }
            .into(),
        );
        assert!(xp_of(&state, "Poise") > 0);
    }

    #[test]
    fn a_level_of_toughness_raises_max_health_and_heals_the_gain() {
        let mut state = bare_state_with(data());
        let player = state.player;
        state.world.get::<&mut Health>(player).unwrap().current = 10;
        let base = state.world.get::<&BaseHealth>(player).unwrap().0;
        let per_level = state.world.get::<&Hardiness>(player).unwrap().per_level;
        let core = state.blueprints.skills().core().unwrap();
        let mut skills = Skills::default();
        skills.set(core.toughness, skill::xp_for(3));
        state.give(player, skills);
        refresh(&mut state, player);
        assert_eq!(
            health(&state),
            (10 + 3 * per_level, base + 3 * per_level),
            "the gain is added to both"
        );
        let mut skills = Skills::default();
        skills.set(core.toughness, skill::xp_for(10));
        state.give(player, skills);
        refresh(&mut state, player);
        assert_eq!(
            health(&state).1,
            base + 10 * per_level,
            "a veteran at Toughness 10"
        );
    }
}
