//! Kept path: hints live in `game-base` now (docs/plans/base-lift.md); the test helpers and
//! tests stay here, since they need `testkit`.

pub use game_base::hint::*;

#[cfg(test)]
use crate::base::state::{GameState, LineKind};

/// Hints of a test's own, one per trigger given, so a test never pins the shipped words: the
/// key is the trigger's name.
#[cfg(test)]
pub(crate) fn own(triggers: &[Trigger]) -> Hints {
    Hints::new(
        triggers
            .iter()
            .map(|&trigger| Hint {
                key: format!("{trigger:?}"),
                trigger,
                text: format!("A hint about {trigger:?}."),
            })
            .collect(),
    )
    .unwrap_or_default()
}

/// Gives `state` the test's own hints for `triggers`.
#[cfg(test)]
pub(crate) fn teach(state: &mut GameState, triggers: &[Trigger]) {
    state.blueprints = crate::base::hint::with_hints(state.blueprints.clone(), own(triggers));
}

/// How many times the test's own hint for `trigger` is in the log.
#[cfg(test)]
pub(crate) fn shown(state: &GameState, trigger: Trigger) -> usize {
    let text = format!("A hint about {trigger:?}.");
    state
        .log
        .recent_with_kind(10_000)
        .filter(|(line, _, kind)| **line == text && *kind == LineKind::Hint)
        .count()
}

#[cfg(test)]
mod tests {
    use crate::testkit::Kit;
    use hecs::Entity;

    use super::*;
    use crate::base::command::Command;
    use crate::entity::{Dozing, Material, Telegraph};
    use crate::testkit::{bare_state, bare_state_with};
    use crate::testkit::{blank, thing};

    const ALL: [Trigger; 15] = [
        Trigger::HostileSeen,
        Trigger::SleeperSeen,
        Trigger::Telegraph,
        Trigger::Outnumbered,
        Trigger::RestSpent,
        Trigger::WayLanding,
        Trigger::Discovery,
        Trigger::Proficiency,
        Trigger::StyleFollowed,
        Trigger::StyleUnmet,
        Trigger::Opening,
        Trigger::ItemToBank,
        Trigger::ArrivalHome,
        Trigger::Workbench,
        Trigger::FirstSign,
    ];

    fn goblin(state: &mut GameState, at: (i32, i32)) -> Entity {
        thing("goblin")
            .health(5)
            .melee(1, 1)
            .hostile()
            .at(at.0, at.1)
            .make(state)
    }

    fn look(state: &mut GameState) {
        state.run(Command::UpdateFov);
    }

    #[test]
    fn the_first_sign_coming_into_view_fires_once() {
        let mut state = bare_state();
        teach(&mut state, &[Trigger::FirstSign]);
        look(&mut state);
        assert_eq!(shown(&state, Trigger::FirstSign), 0);
        *state.vaults_mut() = vec![crate::vault::Placed {
            key: crate::vault::FIRST_DIVE[1].into(),
            footprint: vec![(3, 1)],
            things: vec![(
                (3, 1),
                crate::vault::Thing {
                    blueprint: Some("Bone".into()),
                    ..Default::default()
                },
            )],
        }];
        crate::fx::take_fx(&mut state);
        look(&mut state);
        look(&mut state);
        assert_eq!(shown(&state, Trigger::FirstSign), 1);
        let signs: Vec<_> = crate::fx::take_fx(&mut state)
            .into_iter()
            .filter(|fx| matches!(fx, crate::fx::Fx::Sign { .. }))
            .collect();
        assert_eq!(signs, vec![crate::fx::Fx::Sign { at: (3, 1) }]);
    }

    #[test]
    fn a_hint_is_shown_once() {
        let mut state = bare_state();
        teach(&mut state, &[Trigger::Workbench]);
        fire(&mut state, Trigger::Workbench);
        fire(&mut state, Trigger::Workbench);
        assert_eq!(shown(&state, Trigger::Workbench), 1);
        assert!(state.kept().hints.contains("Workbench"));
    }

    #[test]
    fn a_hint_reads_as_a_hint_line() {
        let mut state = bare_state();
        teach(&mut state, &[Trigger::Workbench]);
        fire(&mut state, Trigger::Workbench);
        let kind = state.log.recent_with_kind(1).next().map(|line| line.2);
        assert_eq!(kind, Some(LineKind::Hint));
    }

    #[test]
    fn a_hostile_coming_into_view_fires_once() {
        let mut state = bare_state();
        teach(&mut state, &[Trigger::HostileSeen]);
        look(&mut state);
        assert_eq!(shown(&state, Trigger::HostileSeen), 0);
        goblin(&mut state, (3, 1));
        look(&mut state);
        look(&mut state);
        assert_eq!(shown(&state, Trigger::HostileSeen), 1);
    }

    #[test]
    fn a_sleeper_coming_into_view_fires() {
        let mut state = bare_state();
        teach(&mut state, &[Trigger::SleeperSeen]);
        let sleeper = goblin(&mut state, (3, 1));
        state.give(sleeper, Dozing);
        look(&mut state);
        assert_eq!(shown(&state, Trigger::SleeperSeen), 1);
    }

    #[test]
    fn marked_ground_in_view_fires() {
        let mut state = bare_state();
        teach(&mut state, &[Trigger::Telegraph]);
        let player = state.player();
        blank()
            .with(Telegraph {
                technique: player,
                tiles: vec![(3, 1)],
            })
            .make(&mut state);
        look(&mut state);
        assert_eq!(shown(&state, Trigger::Telegraph), 1);
    }

    #[test]
    fn two_foes_at_your_side_fire_being_outnumbered() {
        let mut state = bare_state();
        teach(&mut state, &[Trigger::Outnumbered]);
        goblin(&mut state, (2, 1));
        look(&mut state);
        assert_eq!(shown(&state, Trigger::Outnumbered), 0);
        goblin(&mut state, (2, 2));
        look(&mut state);
        assert_eq!(shown(&state, Trigger::Outnumbered), 1);
    }

    #[test]
    fn an_opening_made_on_a_creature_fires_and_one_on_you_does_not() {
        let mut state = bare_state();
        teach(&mut state, &[Trigger::Opening]);
        let player = state.player();
        crate::effect::unbalance(&mut state, player);
        assert_eq!(shown(&state, Trigger::Opening), 0);
        let foe = goblin(&mut state, (3, 1));
        crate::effect::unbalance(&mut state, foe);
        assert_eq!(shown(&state, Trigger::Opening), 1);
    }

    #[test]
    fn picking_up_a_material_fires() {
        let mut state = bare_state();
        teach(&mut state, &[Trigger::ItemToBank]);
        let player = state.player();
        thing("scrap").item().at(1, 1).make(&mut state);
        state.run(crate::verbs::PickUp(player).into());
        assert_eq!(shown(&state, Trigger::ItemToBank), 0, "not a material");
        thing("ore")
            .item()
            .with(Material(vec![]))
            .with(crate::entity::Stock("chunk".into()))
            .at(1, 1)
            .make(&mut state);
        state.run(crate::verbs::PickUp(player).into());
        assert_eq!(shown(&state, Trigger::ItemToBank), 1);
    }

    #[test]
    fn a_discovery_fires_and_a_proficiency_only_when_one_is_gained() {
        let data = crate::testkit::blueprints();
        let mut state = bare_state_with(data);
        teach(&mut state, &[Trigger::Discovery, Trigger::Proficiency]);
        let player = state.player();
        let mut needs: Vec<_> = crate::base::discovery::discoveries(&state.blueprints)
            .iter()
            .flat_map(|d| d.requires.clone())
            .collect();
        needs.sort_by_key(|&(_, level)| level);
        let mut skills = crate::entity::Skills::default();
        for (skill, level) in needs {
            skills.set(skill, crate::skill::xp_for(level));
        }
        state.give_all(player, (crate::entity::Learner, skills));
        crate::discovery::inspire(&mut state, player);
        assert_eq!(shown(&state, Trigger::Discovery), 1);
        let gained = !crate::discovery::proficiencies(&state).is_empty();
        assert_eq!(shown(&state, Trigger::Proficiency), usize::from(gained));
    }

    #[test]
    fn a_lineages_next_character_starts_having_seen_what_the_last_one_did() {
        let data = crate::testkit::blueprints();
        let blueprints = crate::base::hint::with_hints(data, own(&[Trigger::ArrivalHome]));
        let mut first = crate::start::new_in_lineage(1, blueprints.clone(), None, &[]).unwrap();
        fire(&mut first, Trigger::ArrivalHome);
        let record = crate::legacy::record(&first, "Ana");
        assert_eq!(record.hints, ["ArrivalHome"]);

        let mut second = crate::start::new_in_lineage(
            2,
            blueprints.clone(),
            None,
            std::slice::from_ref(&record),
        )
        .unwrap();
        fire(&mut second, Trigger::ArrivalHome);
        assert_eq!(shown(&second, Trigger::ArrivalHome), 0);

        let mut stranger = crate::start::new_in_lineage(3, blueprints, None, &[]).unwrap();
        fire(&mut stranger, Trigger::ArrivalHome);
        assert_eq!(shown(&stranger, Trigger::ArrivalHome), 1);
    }

    #[test]
    fn a_lineage_file_from_before_hints_still_loads() {
        let state = bare_state();
        let record = crate::legacy::record(&state, "Ana");
        let lineage = crate::legacy::Lineage {
            records: vec![record.clone()],
            ..Default::default()
        };
        let text = crate::legacy::to_ron(&lineage).unwrap();
        let old: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("hints:"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_ne!(old, text, "the file names its hints");
        assert_eq!(crate::legacy::from_ron(&old).unwrap().records, [record]);
    }

    #[test]
    fn the_hints_seen_survive_a_save_and_load() {
        let data = crate::testkit::blueprints();
        let blueprints = crate::base::hint::with_hints(data, own(&[Trigger::Workbench]));
        let mut state = bare_state_with(blueprints.clone());
        fire(&mut state, Trigger::Workbench);
        let text = crate::save::to_ron(&state).unwrap();
        let mut loaded = crate::save::from_ron(&text, blueprints).unwrap();
        assert_eq!(loaded.kept().hints, state.kept().hints);
        let lines = loaded.log.recent(10_000).count();
        fire(&mut loaded, Trigger::Workbench);
        assert_eq!(loaded.log.recent(10_000).count(), lines, "shown again");
    }

    #[test]
    fn a_hint_listed_twice_or_wordless_fails_to_load() {
        let hint = |key: &str, text: &str| Hint {
            key: key.into(),
            trigger: Trigger::Workbench,
            text: text.into(),
        };
        assert!(Hints::new(vec![hint("a", "One."), hint("a", "Two.")]).is_err());
        assert!(Hints::new(vec![hint("a", " ")]).is_err());
        assert!(Hints::new(vec![hint("a", "One."), hint("b", "Two.")]).is_ok());
    }

    #[test]
    fn the_shipped_hints_cover_every_trigger_in_one_sentence() {
        let data = crate::testkit::blueprints();
        for trigger in ALL {
            assert!(
                crate::base::hint::hints(&data)
                    .all()
                    .iter()
                    .any(|hint| hint.trigger == trigger),
                "no hint for {trigger:?}"
            );
        }
        for hint in crate::base::hint::hints(&data).all() {
            assert!(hint.text.ends_with('.'), "{:?} is not a sentence", hint.key);
            assert_eq!(hint.text.matches('.').count(), 1, "{:?} runs on", hint.key);
        }
    }
}
