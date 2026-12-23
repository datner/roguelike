//! Health lives in `game-base` (docs/plans/base-lift.md); its tests stay here, where `testkit`,
//! `start` and the assembled game live.

pub use game_base::health::*;

#[cfg(test)]
mod tests {

    use super::*;
    use crate::base::resolve::Mutate;
    use crate::blueprint::Blueprints;
    use crate::command::DamageCause;
    use crate::damage::Damage;
    use crate::damage_type::DamageTypes;
    use crate::entity::{BaseHealth, Hardiness, Health, Skills, Wounds};
    use crate::skill;
    use crate::state::GameState;
    use crate::testkit::bare_state_with;

    fn data() -> Blueprints {
        crate::testkit::blueprints()
    }

    fn health(state: &GameState) -> (i32, i32) {
        let health = *state.part::<Health>(state.player()).unwrap();
        (health.current, health.max)
    }

    fn toughness_xp(state: &GameState) -> u32 {
        let core = state.blueprints.skills().core().unwrap();
        skill::xp(state.reads(), state.player(), core.toughness)
    }

    #[test]
    fn origins_start_at_their_own_health() {
        let blueprints = data();
        for origin in crate::origin::defs(&blueprints) {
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
            let state = crate::start::new_as(1, data(), Some(&origin.key)).unwrap();
            // A starting Toughness level raises the declared health too.
            let max = declared
                + from_toughness(
                    state.reads(),
                    state.blueprints.skills().core().map(|core| core.toughness),
                    state.player(),
                );
            assert_eq!(health(&state), (max, max), "{}", origin.key);
        }
    }

    #[test]
    fn a_blow_from_an_enemy_trains_toughness_and_a_fall_does_not() {
        let mut state = bare_state_with(data());
        let goblin = state
            .spawn(crate::spawn::Spawn::blueprint("Goblin").at(2, 1))
            .unwrap();
        let player = state.player();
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
        let owed = state.part::<Wounds>(player).unwrap().owed;
        assert!(owed > 0 && owed <= 8, "the fall is no wound: {owed}");
    }

    /// The player takes a blow of `types` for `amount` from a goblin.
    fn blow(state: &mut GameState, types: DamageTypes, amount: i32) {
        let goblin = state
            .spawn(crate::spawn::Spawn::blueprint("Goblin").at(2, 1))
            .unwrap();
        let player = state.player();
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
        skill::xp(state.reads(), state.player(), id)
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
        let player = state.player();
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
        let player = state.player();
        state.parts::<&mut Health>(player).unwrap().current = 10;
        let base = state.part::<BaseHealth>(player).unwrap().0;
        let per_level = state.part::<Hardiness>(player).unwrap().per_level;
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
