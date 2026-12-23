//! Kept path: this module lives in `game-base` now; its tests stay here, where the test kit is.

pub use game_base::phase::*;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::base::blueprint::BlueprintError;
    use crate::base::damage_type::{DamageTypeId, DamageTypes};
    use crate::base::dive::Place;
    use crate::base::state::GameState;
    use crate::cell::Rgb;
    use crate::testkit::Kit;
    use game_base::phase::check;
    use hecs::Entity;

    #[test]
    fn the_baseline_palette_changes_no_colour() {
        let baseline = Palette::BASELINE;
        for colour in [
            Rgb(0, 0, 0),
            Rgb(255, 150, 50),
            Rgb(12, 200, 90),
            Rgb(255, 255, 255),
        ] {
            assert_eq!(Palette::world(&baseline, colour), colour);
            assert_eq!(baseline.grade(colour), colour);
        }
        assert_eq!(baseline, Palette::default());
    }

    /// Phases for tests: a still one, where the world starts, and embers.
    pub(crate) fn test_phases() -> Vec<Phase> {
        let phase = |key: &str, name: &str, wait: &str| Phase {
            key: key.into(),
            name: name.into(),
            wait: wait.into(),
            element: None,
            lean: 0,
            opposite: None,
            rules: Vec::new(),
            attunement: None,
            palette: Palette::default(),
            weather: None,
            air: None,
        };
        vec![
            phase("Still", "the stillness", "The air settles."),
            Phase {
                element: Some(DamageTypeId::FIRE),
                lean: 50,
                rules: vec![
                    Rule::LightReach(50),
                    Rule::StaminaRecovery(100),
                    Rule::RangedFalloff(10),
                    Rule::MoveCost(50),
                ],
                ..phase("Embers", "the embers", "Heat rises from below.")
            },
        ]
    }

    fn at_camp() -> GameState {
        let blueprints = crate::base::camp::with_camp(
            crate::testkit::test_blueprints(),
            Some(crate::base::camp::tests::test_camp()),
        );
        crate::start::new(9, blueprints).unwrap()
    }

    #[test]
    fn the_wheel_turns_along_the_phases_and_wraps_and_says_the_air() {
        let mut state = at_camp();
        assert_eq!(state.phase, "Still", "the world starts in the first phase");
        assert_eq!(
            turn(&mut state, 1).as_deref(),
            Some("Heat rises from below.")
        );
        assert_eq!(state.phase, "Embers");
        assert_eq!(
            phases(&state).iter().map(|p| p.chosen).collect::<Vec<_>>(),
            [false, true]
        );
        assert_eq!(turn(&mut state, 3).as_deref(), Some("The air settles."));
        assert_eq!(state.phase, "Still", "past the last it wraps to the first");
        assert_eq!(turn(&mut state, 0), None, "no places, no turn");
        assert_eq!(turn(&mut state, 2), None, "a whole round comes back");
    }

    /// The data's phases, read under the game's own damage types (their
    /// elements are names).
    fn shipped(data: &std::path::Path) -> Vec<Phase> {
        crate::testkit::table::<Phases>(data).unwrap().0
    }

    #[test]
    fn the_shipped_phases_load() {
        let data = crate::testkit::data();
        let phases = shipped(&data);
        let keys: Vec<&str> = phases.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(keys, ["Stillness", "Embers", "Rime", "Tempest", "Mire"]);
        assert_eq!(phases[0].element, None, "the stillness leans nowhere");
    }

    #[test]
    fn weather_is_the_current_phases_and_a_phase_without_has_none() {
        let dust = Weather {
            kind: WeatherKind::Dust,
            density: 3,
            drift: 7,
        };
        let mut phases = test_phases();
        phases[0].weather = Some(dust);
        let blueprints = crate::base::camp::with_camp(
            crate::base::phase::with_phases(crate::testkit::test_blueprints(), phases).unwrap(),
            Some(crate::base::camp::tests::test_camp()),
        );
        let mut state = crate::start::new(9, blueprints).unwrap();
        assert_eq!(weather(&state), Some(dust));
        turn(&mut state, 1);
        assert_eq!(weather(&state), None);
    }

    #[test]
    fn air_is_the_current_phases_and_a_phase_without_has_none() {
        let mut phases = test_phases();
        phases[0].air = Some("room".into());
        let blueprints = crate::base::camp::with_camp(
            crate::base::phase::with_phases(crate::testkit::test_blueprints(), phases).unwrap(),
            Some(crate::base::camp::tests::test_camp()),
        );
        let mut state = crate::start::new(9, blueprints).unwrap();
        assert_eq!(air(&state), Some("room"));
        turn(&mut state, 1);
        assert_eq!(air(&state), None);
    }

    #[test]
    fn only_the_stillness_in_content_has_an_air() {
        let phases = shipped(&crate::testkit::data());
        assert!(phases[0].air.is_some(), "the first phase has an air");
        assert!(phases[1..].iter().all(|phase| phase.air.is_none()));
    }

    #[test]
    fn the_stillness_in_content_holds_dust() {
        let phases = shipped(&crate::testkit::data());
        let weather = phases[0].weather.expect("the first phase has weather");
        assert_eq!(weather.kind, WeatherKind::Dust);
        assert!(phases[1..].iter().all(|phase| phase.weather.is_none()));
    }

    #[test]
    fn an_opposite_must_exist_and_name_its_phase_back() {
        let mut phases = test_phases();
        phases[1].opposite = Some("Rime".into());
        assert!(check(&phases).is_err(), "no such phase");
        phases[1].opposite = Some("Still".into());
        assert!(
            check(&phases).is_err(),
            "the stillness doesn't name it back"
        );
        phases[0].opposite = Some("Embers".into());
        assert!(check(&phases).is_ok());
    }

    #[test]
    fn the_lean_strengthens_its_element_only_and_only_in_its_phase() {
        let mut state = crate::testkit::bare_state();
        let fire = DamageTypes::single(DamageTypeId::FIRE);
        let cold = DamageTypes::single(DamageTypeId::COLD);
        assert_eq!(
            leaned(&state, 10, fire),
            10,
            "the stillness changes nothing"
        );
        state.phase = "Embers".into();
        state.place = Place::Camp;
        assert_eq!(leaned(&state, 10, fire), 15);
        assert_eq!(leaned(&state, 10, cold), 10);
        assert_eq!(leaned(&state, 10, DamageTypes::default()), 10);
        state.place = Place::Floor {
            dungeon: "Test".into(),
            phase: "Still".into(),
            dive: 1,
            floor: 1,
        };
        assert_eq!(leaned(&state, 10, fire), 10, "a dive keeps its own phase");
    }

    /// A bare state in the test embers, which bend every rule.
    fn in_embers() -> GameState {
        let mut state = crate::testkit::bare_state();
        set_floor_phase(&mut state, "Embers");
        state
    }

    /// The bare state's floor in `phase`: a dive's own phase is what holds.
    pub(crate) fn set_floor_phase(state: &mut GameState, key: &str) {
        if let Place::Floor { phase, .. } = &mut state.place {
            *phase = key.into();
        }
    }

    #[test]
    fn move_cost_makes_a_step_dearer_only_in_its_phase() {
        use crate::base::entity::Energy;
        for (mut state, cost) in [
            (crate::testkit::bare_state(), crate::cost::MOVE),
            (in_embers(), crate::cost::MOVE * 3 / 2),
        ] {
            let player = state.player();
            state.give(player, Energy(0));
            state.run(crate::command::Command::from(crate::command::Move {
                actor: player,
                dir: crate::input::Dir::E,
            }));
            assert_eq!(state.part::<Energy>(player).unwrap().0, -cost);
        }
    }

    #[test]
    fn stamina_recovery_slows_stamina_only_in_its_phase() {
        use crate::base::entity::{Pool, Stamina};
        let pool = Stamina(Pool {
            value: 0,
            max: 10,
            as_of: crate::base::time::Tick::default(),
            regen_ticks: 100,
            growth: Vec::new(),
        });
        for (mut state, ticks) in [(crate::testkit::bare_state(), 100), (in_embers(), 200)] {
            let player = state.player();
            state.give(player, pool.clone());
            let (_, rates) = crate::base::technique::stamina(&state, player).unwrap();
            assert_eq!(rates.regen_ticks, ticks);
        }
    }

    #[test]
    fn light_reach_carries_a_held_light_farther_only_in_its_phase() {
        use crate::base::entity::Light;
        let lit_at_edge = |mut state: GameState| {
            let player = state.player();
            crate::testkit::thing("torch")
                .item()
                .with(Light {
                    radius: 2,
                    tint: crate::cell::Rgb(255, 150, 50),
                    tint_bp: 5_000,
                })
                .equipped_on(player, 0)
                .make(&mut state);
            crate::testkit::see_everything(&mut state);
            // Three tiles east of the player at (1, 1): past a radius of 2.
            crate::light::lit_by(&state)(4, 1).is_some()
        };
        assert!(!lit_at_edge(crate::testkit::bare_state()));
        assert!(lit_at_edge(in_embers()));
    }

    /// A learner on a floor of the shipped data in `phase`, and a goblin.
    fn attuning_in(phase: &str) -> (GameState, Entity) {
        let data = crate::testkit::blueprints();
        let mut state = crate::testkit::bare_state_with(data);
        set_floor_phase(&mut state, phase);
        let player = state.player();
        state.give(player, crate::base::entity::Learner);
        let goblin = state
            .spawn(crate::base::spawn::Spawn::blueprint("Goblin").at(3, 1))
            .unwrap();
        (state, goblin)
    }

    fn level_of(state: &GameState, who: Entity, skill: &str) -> u32 {
        let id = state.blueprints.skills().id(skill).unwrap();
        crate::base::skill_book::level(crate::base::skill_book::xp(state.reads(), who, id))
    }

    #[test]
    fn a_use_with_stakes_on_a_dive_trains_its_phases_attunement_and_camp_none() {
        let (mut state, goblin) = attuning_in("Rime");
        let player = state.player();
        let xp = |state: &GameState| {
            let id = state.blueprints.skills().id("Rime attunement").unwrap();
            crate::base::skill_book::xp(state.reads(), player, id)
        };
        crate::base::skill_book::train(&mut state, player, &[], goblin, 10);
        assert!(xp(&state) > 0);
        assert_eq!(level_of(&state, player, "Mire attunement"), 0);
        let before = xp(&state);
        state.place = Place::Camp;
        state.phase = "Rime".into();
        crate::base::skill_book::train(&mut state, player, &[], goblin, 10);
        assert_eq!(xp(&state), before, "camp is in no phase yet");
    }

    #[test]
    fn attunement_softens_a_hardship_for_the_attuned_only_and_never_the_lean() {
        let (mut state, goblin) = attuning_in("Mire");
        let player = state.player();
        let mud = |state: &GameState, who| {
            rule(state, who, |r| match r {
                Rule::MoveCost(pct) => Some(pct),
                _ => None,
            })
        };
        assert_eq!(mud(&state, player), 25);
        let id = state.blueprints.skills().id("Mire attunement").unwrap();
        let attuned = vec![(id, crate::base::skill_book::xp_for(10))];
        crate::base::skill_book::gain(&mut state, player, &attuned);
        assert_eq!(
            mud(&state, player),
            12,
            "half of 25, rounded down: 10 levels"
        );
        assert_eq!(mud(&state, goblin), 25, "the goblin is not attuned");
        let acid = DamageTypes::single(DamageTypeId::ACID);
        assert_eq!(leaned(&state, 10, acid), 15, "the lean is everyone's");
    }

    #[test]
    fn a_style_thriving_in_the_dives_phase_gains_more() {
        let brawling_xp = |phase: &str| {
            let (mut state, goblin) = attuning_in(phase);
            let player = state.player();
            state
                .spawn(crate::base::spawn::Spawn::blueprint("Brawling").attached_to(player))
                .unwrap();
            let book = state.blueprints.skills();
            let used = [book.id("Melee").unwrap(), book.id("Unarmed").unwrap()];
            crate::base::skill_book::train(&mut state, player, &used, goblin, 10);
            let id = state.blueprints.skills().id("Brawling").unwrap();
            crate::base::skill_book::xp(state.reads(), player, id)
        };
        assert_eq!(brawling_xp("Stillness"), 10);
        assert_eq!(brawling_xp("Embers"), 15, "brawling thrives in the embers");
    }

    #[test]
    fn a_phase_discovery_inspires_only_in_its_phase_with_stakes() {
        let hardened = |phase: &str| {
            let (mut state, goblin) = attuning_in(phase);
            let player = state.player();
            let book = state.blueprints.skills();
            let ready = vec![
                (
                    book.id("Toughness").unwrap(),
                    crate::base::skill_book::xp_for(3),
                ),
                (
                    book.id("Embers attunement").unwrap(),
                    crate::base::skill_book::xp_for(2),
                ),
            ];
            crate::base::skill_book::gain(&mut state, player, &ready);
            let idea = crate::base::discovery::ideas(&state)
                .into_iter()
                .find(|idea| idea.name == "Ember-hardened")
                .unwrap();
            let embers = crate::base::phase::list(&state.blueprints)
                .iter()
                .find(|p| p.key == "Embers")
                .map(|p| p.name.clone())
                .unwrap();
            assert_eq!(idea.phase, Some((embers, phase == "Embers")));
            crate::base::skill_book::train(&mut state, player, &[], goblin, 10);
            crate::discovery::proficiencies(&state)
                .iter()
                .any(|p| p.name == "ember-hardened")
        };
        assert!(!hardened("Mire"));
        assert!(hardened("Embers"));
    }

    #[test]
    fn a_phase_naming_an_unknown_attunement_fails_to_load() {
        let mut phases = test_phases();
        phases[1].attunement = Some("Lava attunement".into());
        let loaded = crate::base::phase::with_phases(crate::testkit::test_blueprints(), phases);
        assert!(matches!(loaded, Err(BlueprintError::BadPhases(why)) if why.contains("Lava")));
    }

    /// The bottom of the chosen phase is named only as the lineage knows it: the guardian once
    /// met, the relic once brought home. Reads the shipped data's first pair, pins no names.
    #[test]
    fn a_bottom_names_its_guardian_once_met_and_its_relic_once_home() {
        let blueprints = crate::testkit::blueprints();
        let mut state = crate::start::bare(9, blueprints).unwrap();
        let key = state.phase.clone();
        let dungeon_key = crate::base::dungeon::first(&state.blueprints)
            .unwrap()
            .to_string();
        let dungeon = crate::base::dungeon::dungeon(&state.blueprints, &dungeon_key)
            .unwrap()
            .clone();
        let guardian = dungeon.bottom_guardians(&key)[0].to_string();
        let relic = dungeon.bottom_relics(&key)[0].to_string();
        let chosen = |state: &GameState| phases(state).into_iter().find(|p| p.chosen).unwrap();
        assert_eq!(chosen(&state).guardian, None);
        assert_eq!(chosen(&state).relic, None);
        state.kept_mut().met_guardians.insert(guardian.clone());
        let named = state.blueprints.get(&guardian).unwrap().noun().unwrap();
        assert_eq!(chosen(&state).guardian.as_deref(), Some(named));
        assert_eq!(
            chosen(&state).relic,
            None,
            "meeting a guardian names no relic"
        );
        state.kept_mut().brought_home.push(relic);
        assert!(chosen(&state).relic.is_some());
    }

    /// Folk names take "the" and a capital (docs/bible.md); pins no wording.
    #[test]
    fn shipped_phase_and_dungeon_names_are_folk_names() {
        let blueprints = crate::testkit::blueprints();
        let folk = |name: &str| {
            name.strip_prefix("the ")
                .and_then(|rest| rest.chars().next())
                .is_some_and(char::is_uppercase)
        };
        for phase in crate::base::phase::list(&blueprints) {
            assert!(folk(&phase.name), "phase {:?}", phase.name);
        }
        for (key, dungeon) in crate::base::dungeon::all(&blueprints) {
            assert!(folk(&dungeon.name), "dungeon {key}: {:?}", dungeon.name);
        }
    }

    #[test]
    fn a_deepening_palette_loses_colour_down_a_dive_and_camp_is_its_top() {
        let mut phases = test_phases();
        phases[0].palette = Palette {
            sat: 0,
            sat_at_top: Some(100),
            ..Palette::default()
        };
        let blueprints =
            crate::base::phase::with_phases(crate::testkit::test_blueprints(), phases).unwrap();
        let mut state = crate::testkit::bare_state_with(blueprints);
        assert_eq!(palette(&state).sat, 100, "camp is the top");
        let floors = crate::base::dungeon::tests::test_dungeon().floors;
        assert!(floors > 1);
        let mut at = |floor| {
            state.place = Place::Floor {
                dungeon: "Test".into(),
                phase: "Still".into(),
                dive: 1,
                floor,
            };
            palette(&state).sat
        };
        assert_eq!(at(1), 100, "the top keeps its colour");
        assert_eq!(at(floors), 0, "the bottom is ash");
        let mut last = 100;
        for floor in 2..floors {
            let now = at(floor);
            assert!(now <= last, "floor {floor}: {now} after {last}");
            last = now;
        }
    }
}
