//! Kept path: this module lives in `game-base` now; its tests stay here, where the test kit is.

pub use game_base::dungeon::*;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::assembly::tests::zone::test_cave;
    use crate::base::blueprint::BlueprintError;
    use crate::base::blueprints::Blueprints;
    use crate::base::resolve::Mutate;
    use crate::input::Dir;
    use crate::map::Tile;
    use crate::testkit::Kit;
    use std::collections::BTreeMap;

    /// A dungeon for tests: goblins on every floor, one more each floor down.
    pub(crate) fn test_dungeon() -> Dungeon {
        Dungeon {
            name: "the test caves".into(),
            arrival: "Goblins prowl these caves.".into(),
            generator: Generator::Cave(test_cave()),
            // Every floor a landing, so tests can climb back from any;
            // depth's own tests set theirs (docs/plans/depth.md).
            floors: 9,
            landing_every: 1,
            chasms: 0.into(),
            grass: 0.into(),
            water: 0.into(),
            rubble: 0.into(),
            boulders: 0.into(),
            figures: 0.into(),
            approach_stairs: 0,
            barricades: 0.into(),
            vaults: 0.into(),

            fixtures: Vec::new(),

            walls: Default::default(),
            hold: None,
            encounters: vec![
                Encounter {
                    // None on the bottom, so a guardian there changes its kinds.
                    count: Amount::Curve(vec![(1, 6), (8, 13), (9, 0)]),
                    ..Encounter::of(&[("Goblin", 1)], 6)
                },
                every_second_floor(),
            ],
            items: vec![Scatter {
                count: 5.into(),
                phases: Vec::new(),
                blueprint: None,
                bottom: false,
            }],
            spacing: 0,
        }
    }

    /// A shaman on every even floor, so each floor's kinds differ from the one above's (the
    /// load check). Never on the first floor, which tests read as goblins only.
    pub(crate) fn every_second_floor() -> Encounter {
        Encounter {
            count: Amount::Curve(vec![
                (1, 0),
                (2, 1),
                (3, 0),
                (4, 1),
                (5, 0),
                (6, 1),
                (7, 0),
                (8, 1),
                (9, 0),
            ]),
            ..Encounter::of(&[("GoblinShaman", 1)], 1)
        }
    }

    #[test]
    fn every_floor_of_the_caves_changes_its_kinds() {
        let blueprints = crate::testkit::blueprints();
        let caves = crate::base::dungeon::dungeon(&blueprints, "Caves").expect("the caves ship");
        check_floors_change(caves, &blueprints).unwrap();
    }

    #[test]
    fn a_dungeon_whose_floors_repeat_fails_the_check() {
        let dungeon = Dungeon {
            encounters: vec![Encounter::of(&[("Goblin", 1)], 2)],
            items: vec![],
            ..test_dungeon()
        };
        assert!(matches!(
            load(dungeon),
            Err(BlueprintError::BadDungeon { why, .. }) if why.contains("same kinds")
        ));
    }

    #[test]
    fn deeper_floors_hold_more() {
        let goblins = Encounter {
            count: Amount::Curve(vec![(1, 6), (3, 10)]),
            ..Encounter::of(&[("Goblin", 1)], 6)
        };
        assert_eq!(goblins.on_floor(1), 6);
        assert_eq!(goblins.on_floor(3), 10);
    }

    #[test]
    fn deeper_kinds_start_on_their_floor_and_grow_from_it() {
        let brutes = Encounter {
            count: Amount::Curve(vec![(4, 1), (6, 3)]),
            ..Encounter::of(&[("GoblinBrute", 1)], 1)
        };
        assert_eq!(brutes.on_floor(3), 0);
        assert_eq!(brutes.on_floor(4), 1);
        assert_eq!(brutes.on_floor(6), 3);
    }

    #[test]
    fn a_flat_amount_is_the_same_on_every_floor() {
        let amount = Amount::Flat(4);
        assert!((0..20).all(|floor| amount.at(floor) == 4));
    }

    #[test]
    fn a_curve_is_zero_before_its_first_point_and_its_last_after() {
        let amount = Amount::Curve(vec![(3, 2), (5, 6)]);
        assert_eq!(amount.at(1), 0);
        assert_eq!(amount.at(2), 0);
        assert_eq!(amount.at(3), 2);
        assert_eq!(amount.at(4), 4);
        assert_eq!(amount.at(5), 6);
        assert_eq!(amount.at(40), 6);
    }

    #[test]
    fn a_curve_rounds_halves_up_between_points() {
        let falling = Amount::Curve(vec![(1, 2), (3, 1)]);
        assert_eq!(falling.at(2), 2);
        let rising = Amount::Curve(vec![(1, 1), (3, 2)]);
        assert_eq!(rising.at(2), 2);
        let thirds = Amount::Curve(vec![(1, 0), (4, 1)]);
        assert_eq!((thirds.at(2), thirds.at(3)), (0, 1));
    }

    #[test]
    fn a_curve_out_of_order_fails_the_check() {
        assert!(Amount::Curve(vec![(3, 1), (2, 1)]).check().is_err());
        assert!(Amount::Curve(vec![(2, 1), (2, 2)]).check().is_err());
        assert!(Amount::Curve(Vec::new()).check().is_err());
        assert!(Amount::Curve(vec![(1, 2), (5, 0)]).check().is_ok());
    }

    #[test]
    fn the_shipped_dungeons_load() {
        let data = crate::testkit::data();
        let blueprints = crate::testkit::load(&data).unwrap();
        let caves = crate::base::dungeon::dungeon(&blueprints, "Caves").expect("the caves ship");
        assert!(!caves.name.is_empty());
        assert!(!caves.encounters.is_empty());
        let castle =
            crate::base::dungeon::dungeon(&blueprints, "Castle").expect("the castle ships");
        assert!(matches!(castle.generator, Generator::Rooms(_)));
    }

    #[test]
    fn a_dungeon_naming_an_unknown_creature_fails_at_load() {
        let mut dungeon = test_dungeon();
        dungeon.encounters[0].members[0].blueprint = "Dragon".into();
        let loaded = crate::base::dungeon::with_dungeons(
            crate::testkit::test_blueprints(),
            BTreeMap::from([("Lair".to_string(), dungeon)]),
        );
        assert!(matches!(
            loaded,
            Err(BlueprintError::BadDungeon { dungeon, why }) if dungeon == "Lair" && why.contains("Dragon")
        ));
        let mut dungeon = test_dungeon();
        dungeon.items[0].blueprint = Some("Grail".into());
        let loaded = crate::base::dungeon::with_dungeons(
            crate::testkit::test_blueprints(),
            BTreeMap::from([("Lair".to_string(), dungeon)]),
        );
        assert!(
            matches!(loaded, Err(BlueprintError::BadDungeon { why, .. }) if why.contains("Grail"))
        );
    }

    /// `test_dungeon` plus a bottom guardian and relic in each of `Still` and `Embers`.
    fn with_bottoms(dungeon: Dungeon) -> Dungeon {
        let mut dungeon = dungeon;
        for phase in ["Still", "Embers"] {
            dungeon.encounters.push(Encounter {
                bottom: true,
                phases: vec![phase.into()],
                ..Encounter::of(&[("GoblinShaman", 1)], 1)
            });
            dungeon.items.push(Scatter {
                count: 1.into(),
                phases: vec![phase.into()],
                blueprint: Some("Shiv".into()),
                bottom: true,
            });
        }
        dungeon
    }

    fn load(dungeon: Dungeon) -> Result<Blueprints, BlueprintError> {
        crate::base::dungeon::with_dungeons(
            crate::testkit::test_blueprints(),
            BTreeMap::from([("Lair".to_string(), dungeon)]),
        )
    }

    fn count_named(state: &crate::base::state::GameState, noun: &str) -> usize {
        state
            .select::<&crate::base::components::Name>()
            .iter()
            .filter(|name| name.0 == noun)
            .count()
    }

    #[test]
    fn bottom_entry_stands_only_on_the_bottom_floor() {
        for floors in [1, 2] {
            let dungeon = with_bottoms(Dungeon {
                floors,
                encounters: vec![],
                items: vec![],
                ..test_dungeon()
            });
            let blueprints = crate::base::dungeon::with_dungeons(
                crate::testkit::test_blueprints(),
                BTreeMap::from([("Test".to_string(), dungeon)]),
            )
            .unwrap();
            let state = crate::start::new(5, blueprints).unwrap();
            let on_bottom = floors == 1;
            assert_eq!(
                count_named(&state, "goblin shaman"),
                usize::from(on_bottom),
                "floors {floors}"
            );
            assert_eq!(
                count_named(&state, "shiv"),
                usize::from(on_bottom),
                "floors {floors}"
            );
        }
    }

    #[test]
    fn bottom_entry_stands_on_checks_phase_and_floor() {
        let dungeon = Dungeon {
            floors: 3,
            ..test_dungeon()
        };

        let encounter = Encounter {
            bottom: true,
            phases: vec!["Embers".into()],
            ..Encounter::of(&[("Goblin", 1)], 1)
        };
        let scatter = Scatter {
            count: 1.into(),
            phases: vec!["Embers".into()],
            blueprint: Some("Shiv".into()),
            bottom: true,
        };
        assert!(encounter.stands_on(&dungeon, "Embers", 3));
        assert!(!encounter.stands_on(&dungeon, "Embers", 2));
        assert!(!encounter.stands_on(&dungeon, "Still", 3));
        assert!(scatter.stands_on(&dungeon, "Embers", 3));
        assert!(!scatter.stands_on(&dungeon, "Embers", 2));
        assert!(!scatter.stands_on(&dungeon, "Still", 3));
        assert!(Encounter::of(&[("Goblin", 1)], 1).stands_on(&dungeon, "Still", 2));
    }

    #[test]
    fn bottom_entry_names_follow_the_phase() {
        let mut dungeon = test_dungeon();
        dungeon.encounters.push(Encounter {
            bottom: true,
            phases: vec!["Still".into()],
            ..Encounter::of(&[("GoblinShaman", 1)], 1)
        });
        dungeon.encounters.push(Encounter {
            bottom: true,
            phases: vec!["Embers".into()],
            ..Encounter::of(&[("Goblin", 1)], 1)
        });
        dungeon.items = vec![
            Scatter {
                count: 1.into(),
                phases: vec!["Still".into()],
                blueprint: Some("Shiv".into()),
                bottom: true,
            },
            Scatter {
                count: 1.into(),
                phases: Vec::new(),
                blueprint: Some("Bone".into()),
                bottom: true,
            },
        ];
        assert_eq!(dungeon.bottom_guardians("Still"), vec!["GoblinShaman"]);
        assert_eq!(dungeon.bottom_guardians("Embers"), vec!["Goblin"]);
        assert_eq!(dungeon.bottom_relics("Still"), vec!["Shiv", "Bone"]);
        assert_eq!(dungeon.bottom_relics("Embers"), vec!["Bone"]);
    }

    /// A relic turns up only where a `bottom` scatter puts it: never among the items an
    /// unnamed scatter picks from, which the find table lists exactly (`find::tests`).
    #[test]
    fn shipped_relics_are_never_scattered_at_random() {
        let blueprints = crate::testkit::blueprints();
        let items = blueprints.items();
        let mut seen = 0;
        for (_, dungeon) in crate::base::dungeon::all(&blueprints) {
            for phase in crate::base::phase::list(&blueprints) {
                for name in dungeon.bottom_relics(&phase.key) {
                    seen += 1;
                    let id = blueprints.id(name).expect("relic is a blueprint");
                    assert!(!items.contains(&id), "{name} can be scattered at random");
                }
            }
        }
        assert!(seen > 0, "the shipped dungeons name relics");
    }

    #[test]
    fn bottom_entry_dungeon_with_every_phase_covered_loads() {
        assert!(load(with_bottoms(test_dungeon())).is_ok());
    }

    #[test]
    fn bottom_entry_load_fails_without_a_guardian_in_a_phase() {
        let mut dungeon = with_bottoms(test_dungeon());
        dungeon
            .encounters
            .retain(|e| !(e.bottom && e.in_phase("Embers")));
        assert!(matches!(
            load(dungeon),
            Err(BlueprintError::BadDungeon { why, .. })
                if why.contains("Embers") && why.contains("guardian")
        ));
    }

    #[test]
    fn bottom_entry_load_fails_with_two_guardians_in_a_phase() {
        let mut dungeon = with_bottoms(test_dungeon());
        dungeon.encounters.push(Encounter {
            bottom: true,
            ..Encounter::of(&[("Goblin", 1)], 1)
        });
        assert!(matches!(
            load(dungeon),
            Err(BlueprintError::BadDungeon { why, .. }) if why.contains("guardian")
        ));
    }

    #[test]
    fn bottom_entry_load_fails_without_a_relic_in_a_phase() {
        let mut dungeon = with_bottoms(test_dungeon());
        dungeon.items.retain(|s| !(s.bottom && s.in_phase("Still")));
        assert!(matches!(
            load(dungeon),
            Err(BlueprintError::BadDungeon { why, .. })
                if why.contains("Still") && why.contains("relic")
        ));
    }

    #[test]
    fn bottom_entry_load_fails_when_a_guardian_is_no_creature() {
        let mut dungeon = with_bottoms(test_dungeon());
        let first = dungeon.encounters.iter_mut().find(|e| e.bottom).unwrap();
        first.members[0].blueprint = "Shiv".into();
        assert!(matches!(
            load(dungeon),
            Err(BlueprintError::BadDungeon { why, .. }) if why.contains("creature")
        ));
    }

    #[test]
    fn bottom_entry_load_fails_when_a_relic_is_no_item() {
        let mut dungeon = with_bottoms(test_dungeon());
        let first = dungeon.items.iter_mut().find(|s| s.bottom).unwrap();
        first.blueprint = Some("Goblin".into());
        assert!(matches!(
            load(dungeon),
            Err(BlueprintError::BadDungeon { why, .. }) if why.contains("item")
        ));
    }

    #[test]
    fn bottom_entry_load_fails_when_a_relic_names_no_blueprint() {
        let mut dungeon = with_bottoms(test_dungeon());
        let first = dungeon.items.iter_mut().find(|s| s.bottom).unwrap();
        first.blueprint = None;
        assert!(matches!(
            load(dungeon),
            Err(BlueprintError::BadDungeon { why, .. }) if why.contains("must name")
        ));
    }

    /// The first floor of the caves in `phase`, from camp, by its stairs.
    fn caves_in(phase: &str) -> crate::base::state::GameState {
        use crate::base::entity::Position;
        let data = crate::testkit::blueprints();
        let mut state = crate::start::new(5, data).unwrap();
        state.phase = phase.into();
        let camp = crate::base::camp::camp(&state.blueprints).unwrap();
        let (x, y) = camp.entrances.iter().find(|(_, d)| d == "Caves").unwrap().0;
        let player = state.player();
        *state.parts::<&mut Position>(player).unwrap() = Position { x, y };
        state.run(crate::base::command::Command::from(
            crate::base::verbs::Descend(player),
        ));
        state
    }

    /// A new game on a dungeon of exactly `encounters`.
    fn game_with(seed: u64, mut encounters: Vec<Encounter>) -> crate::base::state::GameState {
        encounters.push(every_second_floor());
        let dungeon = Dungeon {
            encounters,
            items: Vec::new(),
            ..test_dungeon()
        };
        let blueprints = crate::base::dungeon::with_dungeons(
            crate::testkit::test_blueprints(),
            BTreeMap::from([("Test".to_string(), dungeon)]),
        )
        .unwrap();
        crate::start::new(seed, blueprints).unwrap()
    }

    fn goblin_tiles(state: &crate::base::state::GameState) -> Vec<(i32, i32)> {
        let mut found: Vec<_> = state
            .select::<(
                &crate::base::components::Name,
                &crate::base::entity::Position,
                &crate::base::entity::SpawnSeq,
            )>()
            .iter()
            .filter(|(name, ..)| name.0 == "goblin")
            .map(|(_, at, seq)| (*seq, (at.x, at.y)))
            .collect();
        found.sort();
        found.into_iter().map(|(_, at)| at).collect()
    }

    #[test]
    fn a_group_is_placed_the_same_for_the_same_seed_within_the_radius() {
        let pack = || vec![Encounter::of(&[("Goblin", 3)], 2)];
        for seed in 0..5 {
            let a = goblin_tiles(&game_with(seed, pack()));
            assert_eq!(a, goblin_tiles(&game_with(seed, pack())), "seed {seed}");
            assert_eq!(a.len(), 6, "seed {seed}");
            for group in a.chunks(3) {
                for at in group {
                    // Walking distance is never less than this.
                    let apart = (at.0 - group[0].0).abs().max((at.1 - group[0].1).abs());
                    assert!(
                        apart <= crate::base::state::GROUP_RADIUS,
                        "seed {seed}: {at:?} far from {:?}",
                        group[0]
                    );
                }
            }
        }
    }

    #[test]
    fn members_take_the_nearest_free_tiles_in_list_order() {
        let map = crate::assembly::tests::map::room();
        let found = gather(&map, (20, 10), |at| at != (21, 10), 4, 4);
        assert_eq!(found[0], (20, 10), "the anchor leads");
        let steps = |at: (i32, i32)| (at.0 - 20).abs().max((at.1 - 10).abs());
        assert!(
            found
                .windows(2)
                .all(|pair| steps(pair[0]) <= steps(pair[1]))
        );
        assert!(!found.contains(&(21, 10)), "an occupied tile is skipped");
        assert_eq!(found.len(), 4);
        assert_eq!(found, gather(&map, (20, 10), |at| at != (21, 10), 4, 4));
    }

    #[test]
    fn a_group_too_big_for_its_room_drops_the_rest() {
        let mut map = crate::assembly::tests::map::room();
        for x in 0..map.width {
            for y in 0..map.height {
                map.set(x, y, Tile::Wall);
            }
        }
        for x in 20..23 {
            map.set(x, 10, Tile::Floor);
        }
        assert_eq!(gather(&map, (20, 10), |_| true, 9, 4).len(), 3);
        // Nothing past the radius, either.
        assert_eq!(gather(&map, (20, 10), |_| true, 9, 1).len(), 2);
    }

    #[test]
    fn each_spot_allows_its_own_ground() {
        let mut map = crate::assembly::tests::map::room();
        assert!(Spot::Grass.candidates(&map).is_empty());
        assert!(Spot::Door.candidates(&map).is_empty());
        assert!(Spot::Edge.candidates(&map).is_empty());
        map.set(20, 10, Tile::Grass);
        assert_eq!(Spot::Grass.candidates(&map), vec![(20, 10)]);
        map.set(30, 10, Tile::Door);
        let beside = Spot::Door.candidates(&map);
        assert!(beside.contains(&(29, 10)) && beside.contains(&(31, 11)));
        assert!(!beside.contains(&(30, 10)), "not the door itself");
        assert!(!beside.contains(&(27, 10)));
        map.set(10, 15, Tile::Chasm);
        let edge = Spot::Edge.candidates(&map);
        assert!(edge.contains(&(10, 14)) && edge.contains(&(11, 16)));
        assert!(!edge.contains(&(10, 13)));
        // Open is every floor tile, and a spot never names a wall.
        assert!(
            Spot::Open
                .candidates(&map)
                .iter()
                .all(|&(x, y)| map.get(x, y) == Some(&Tile::Floor))
        );
    }

    #[test]
    fn spot_wall_is_a_wall_beside_open_ground() {
        let mut map = crate::assembly::tests::map::room();
        let wall = Spot::Wall.candidates(&map);
        assert!(
            wall.contains(&(5, 0)) && wall.contains(&(0, 5)),
            "the room's rim"
        );
        assert!(
            !wall.contains(&(0, 0)),
            "a corner is seen only across a diagonal"
        );
        assert!(
            wall.iter()
                .all(|&(x, y)| map.get(x, y) == Some(&Tile::Wall))
        );
        // A wall deep in rock has no open neighbour.

        for x in 0..map.width {
            for y in 0..map.height {
                map.set(x, y, Tile::Wall);
            }
        }
        map.set(10, 10, Tile::Floor);
        let beside = Spot::Wall.candidates(&map);
        assert_eq!(beside.len(), 4, "only the four orthogonal neighbours");
        assert!(!beside.contains(&(11, 11)));
    }

    #[test]
    fn spot_clear_has_floor_all_round() {
        let mut map = crate::assembly::tests::map::room();
        map.set(20, 10, Tile::Grass);
        map.set(30, 10, Tile::Door);
        let clear = Spot::Clear.candidates(&map);
        assert!(clear.contains(&(10, 10)));
        assert!(!clear.contains(&(1, 1)), "beside the wall");
        assert!(!clear.contains(&(21, 11)), "grass touches it");
        assert!(!clear.contains(&(20, 10)), "not grass itself");
        assert!(!clear.contains(&(29, 10)), "a door touches it");
        assert!(clear.iter().all(|&(x, y)| {
            Dir::ALL.into_iter().all(|dir| {
                let (dx, dy) = dir.delta();
                map.get(x + dx, y + dy) == Some(&Tile::Floor)
            })
        }));
    }

    fn fixture(blueprint: &str, at: Spot, count: usize) -> Fixture {
        Fixture {
            blueprint: blueprint.into(),
            count: u32::try_from(count).unwrap_or(u32::MAX).into(),
            phases: Vec::new(),
            at,
        }
    }

    fn game_with_fixtures(seed: u64, fixtures: Vec<Fixture>) -> crate::base::state::GameState {
        let dungeon = Dungeon {
            fixtures,
            ..test_dungeon()
        };
        let blueprints = crate::base::dungeon::with_dungeons(
            crate::testkit::test_blueprints(),
            BTreeMap::from([("Test".to_string(), dungeon)]),
        )
        .unwrap();
        crate::start::new(seed, blueprints).unwrap()
    }

    fn named_at(state: &crate::base::state::GameState, name: &str) -> Vec<(i32, i32)> {
        let mut found: Vec<_> = state
            .select::<(
                &crate::base::components::Name,
                &crate::base::entity::Position,
                &crate::base::entity::SpawnSeq,
            )>()
            .iter()
            .filter(|(n, ..)| n.0 == name)
            .map(|(_, at, seq)| (*seq, (at.x, at.y)))
            .collect();
        found.sort();
        found.into_iter().map(|(_, at)| at).collect()
    }

    #[test]
    fn fixtures_are_placed_by_their_spot() {
        let state = game_with_fixtures(
            6,
            vec![
                fixture("Sconce", Spot::Wall, 3),
                fixture("Fire", Spot::Clear, 2),
            ],
        );
        let sconces = named_at(&state, "sconce");
        let fires = named_at(&state, "fire");
        assert_eq!((sconces.len(), fires.len()), (3, 2));
        for (x, y) in sconces {
            assert_eq!(state.map.get(x, y), Some(&Tile::Wall));
        }
        for (x, y) in fires {
            assert!(Spot::Clear.candidates(&state.map).contains(&(x, y)));
        }
    }

    #[test]
    fn a_floor_with_fixtures_is_the_same_for_the_same_seed() {
        let fixtures = || {
            vec![
                fixture("Sconce", Spot::Wall, 3),
                fixture("Fire", Spot::Clear, 2),
            ]
        };
        let a = game_with_fixtures(8, fixtures());
        let b = game_with_fixtures(8, fixtures());
        assert_eq!(named_at(&a, "sconce"), named_at(&b, "sconce"));
        assert_eq!(named_at(&a, "fire"), named_at(&b, "fire"));
        assert_eq!(a.map, b.map);
    }

    #[test]
    fn fixtures_leave_creatures_and_items_where_they_were() {
        let others = |state: &crate::base::state::GameState| {
            let mut found: Vec<_> = state
                .select::<(
                    &crate::base::components::Name,
                    &crate::base::entity::Position,
                    &crate::base::entity::SpawnSeq,
                )>()
                .iter()
                .filter(|(n, ..)| n.0 != "sconce" && n.0 != "fire")
                .map(|(n, at, seq)| (*seq, n.0.clone(), (at.x, at.y)))
                .collect();
            found.sort();
            found
        };
        let without = game_with_fixtures(11, Vec::new());
        let with = game_with_fixtures(
            11,
            vec![
                fixture("Sconce", Spot::Wall, 4),
                fixture("Fire", Spot::Clear, 2),
            ],
        );
        assert!(!others(&without).is_empty());
        assert_eq!(others(&without), others(&with));
    }

    #[test]
    fn a_blocking_fixture_cannot_be_walked_onto() {
        use crate::input::PlayerAction;
        let mut state = crate::testkit::bare_state();
        crate::testkit::thing("fire")
            .look('&', crate::cell::Rgb(255, 120, 40))
            .with(crate::base::components::BlocksMovement)
            .at(2, 1)
            .make(&mut state);
        let before = state.now;
        crate::time::take_turn(&mut state, PlayerAction::Move(Dir::E));
        assert_eq!(state.now, before, "no time spent");
        let player = state
            .part::<crate::base::entity::Position>(state.player())
            .unwrap();
        assert_eq!((player.x, player.y), (1, 1));
    }

    #[test]

    fn explore_routes_round_a_blocking_fixture() {
        let mut state = crate::testkit::bare_state();
        for x in 0..state.map.width {
            for y in 0..state.map.height {
                state.map.set(x, y, Tile::Wall);
            }
        }
        // A 3-wide room, the fire in its middle row across the way.
        for x in 1..=12 {
            for y in 1..=3 {
                state.map.set(x, y, Tile::Floor);
            }
        }
        state.map.set(12, 2, Tile::StairsDown);
        let fire = crate::testkit::thing("fire")
            .look('&', crate::cell::Rgb(255, 120, 40))
            .with(crate::base::components::BlocksMovement)
            .at(6, 2)
            .make(&mut state);
        crate::fov::update(&mut state);
        let spot = state
            .part::<crate::base::entity::Position>(fire)
            .map(|p| (p.x, p.y))
            .unwrap();
        for _ in 0..200 {
            if !crate::explore::explore_step(&mut state) {
                break;
            }
            let player = state
                .part::<crate::base::entity::Position>(state.player())
                .unwrap();
            assert_ne!((player.x, player.y), spot, "walked onto the fire");
        }
        let player = state
            .part::<crate::base::entity::Position>(state.player())
            .unwrap();
        assert_eq!((player.x, player.y), (12, 2), "went round to the stairs");
    }

    #[test]
    fn a_dungeon_naming_an_unknown_fixture_fails_to_load() {
        let dungeon = Dungeon {
            fixtures: vec![fixture("Brazier", Spot::Clear, 1)],
            ..test_dungeon()
        };
        let loaded = crate::base::dungeon::with_dungeons(
            crate::testkit::test_blueprints(),
            BTreeMap::from([("Lair".to_string(), dungeon)]),
        );
        assert!(
            matches!(loaded, Err(BlueprintError::BadDungeon { why, .. }) if why.contains("Brazier"))
        );
    }

    #[test]
    fn a_den_is_a_dead_end_not_a_corridor() {
        let mut map = crate::assembly::tests::map::room();
        for x in 0..map.width {
            for y in 0..map.height {
                map.set(x, y, Tile::Wall);
            }
        }
        // A corridor running east to a cap at (24, 10), a stub off it at (22, 9).
        for x in 20..25 {
            map.set(x, 10, Tile::Floor);
        }
        map.set(22, 9, Tile::Floor);
        let den = Spot::Den.candidates(&map);
        assert!(den.contains(&(24, 10)), "the cap");
        assert!(!den.contains(&(22, 10)), "a junction is not a dead end");
        assert!(den.contains(&(20, 10)), "the other cap");
        assert!(!den.contains(&(23, 10)), "a corridor passes through");
    }

    #[test]

    fn a_spot_the_floor_lacks_falls_back_to_open() {
        // The test caves have no doors, chasms or grass.
        for at in [Spot::Door, Spot::Edge, Spot::Grass] {
            let pack = Encounter {
                at,
                ..Encounter::of(&[("Goblin", 2)], 3)
            };
            let state = game_with(4, vec![pack]);
            assert_eq!(goblin_tiles(&state).len(), 6, "{at:?}");
        }
    }

    #[test]
    fn a_group_anchors_on_its_spot_when_the_floor_has_one() {
        let mut state = crate::testkit::bare_state_seeded(0);
        let mut map = crate::assembly::tests::map::room();
        map.set(30, 10, Tile::Door);
        state.map = map;
        let encounter = Encounter {
            at: Spot::Door,
            ..Encounter::of(&[("Goblin", 1)], 1)
        };
        for seed in 0..5 {
            state.rngs = crate::rng::Rngs::new(seed, seed);
            crate::start::place(&mut state, &encounter, (1, 1), 0).unwrap();
        }
        let beside = Spot::Door.candidates(&state.map);
        let goblins = goblin_tiles(&state);
        assert_eq!(goblins.len(), 5);
        assert!(goblins.iter().all(|at| beside.contains(at)));
    }

    fn room_state(seed: u64) -> crate::base::state::GameState {
        let mut state = crate::testkit::bare_state_seeded(seed);
        state.map = crate::assembly::tests::map::room();
        state
    }

    #[test]
    fn group_spacing_keeps_anchors_apart() {
        let mut state = room_state(0);
        let encounter = Encounter::of(&[("Goblin", 1)], 1);
        for _ in 0..4 {
            assert!(crate::start::place(&mut state, &encounter, (1, 1), 8).unwrap());
        }
        let goblins = goblin_tiles(&state);
        assert_eq!(goblins.len(), 4);
        for (i, a) in goblins.iter().enumerate() {
            for b in &goblins[i + 1..] {
                assert!((a.0 - b.0).abs().max((a.1 - b.1).abs()) >= 8, "{a:?} {b:?}");
            }
        }
    }

    /// Guards the tuning, not the content: it names no number. A group that
    /// finds no anchor is dropped quietly in play, so a floor tuned too small
    /// or too far apart would lose its creatures with nothing said.
    #[test]
    fn every_group_finds_room_on_every_data_floor() {
        use crate::base::entity::Position;
        let data = crate::testkit::blueprints();
        let phases: Vec<String> = crate::base::phase::list(&data)
            .iter()
            .map(|p| p.key.clone())
            .collect();
        let dungeons: Vec<(String, Dungeon)> = crate::base::dungeon::all(&data)
            .map(|(key, dungeon)| (key.to_string(), dungeon.clone()))
            .collect();
        for (key, dungeon) in &dungeons {
            for phase in &phases {
                for floor in 1..=dungeon.floors {
                    for seed in crate::testkit::seeds(1, 3) {
                        let mut state = crate::start::new(seed, data.clone()).unwrap();
                        let built = crate::dive::build(
                            seed,
                            dungeon,
                            key,
                            phase,
                            1,
                            floor,
                            Some(&crate::base::vault::Stamp {
                                vaults: crate::base::vault::vaults(&state.blueprints),
                                rarities: state.blueprints.rarities(),
                                first: false,
                            }),
                        );
                        let player = state.player();
                        let others: Vec<_> = state
                            .select::<(hecs::Entity, &Position)>()
                            .iter()
                            .map(|(e, _)| e)
                            .filter(|&e| e != player)
                            .collect();
                        for e in others {
                            crate::holding::drop_with_holdings(&mut state, e);
                        }
                        let (x, y) = built.arrival;
                        *state.parts::<&mut Position>(player).unwrap() = Position { x, y };
                        state.map = built.map;
                        *state.vaults_mut() = built.vaults;
                        *state.halls_mut() = built.halls;
                        state.place = crate::base::dive::Place::Floor {
                            dungeon: key.clone(),
                            phase: phase.clone(),
                            dive: 1,
                            floor,
                        };
                        crate::start::place_vault_things(&mut state, key, phase, floor).unwrap();
                        for encounter in dungeon
                            .encounters
                            .iter()
                            .filter(|e| e.stands_on(dungeon, phase, floor))
                        {
                            for n in 0..encounter.on_floor(floor) {
                                assert!(
                                    crate::start::place(
                                        &mut state,
                                        encounter,
                                        (x, y),
                                        dungeon.spacing
                                    )
                                    .unwrap(),
                                    "{key} {phase} floor {floor} seed {seed}: group {n} of {:?} has no room",
                                    encounter.lineup().collect::<Vec<_>>()
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn group_spacing_stops_when_there_is_no_room() {
        let mut state = room_state(0);
        let encounter = Encounter::of(&[("Goblin", 1)], 1);
        assert!(crate::start::place(&mut state, &encounter, (1, 1), 40).unwrap());
        assert!(!crate::start::place(&mut state, &encounter, (1, 1), 40).unwrap());
        assert_eq!(goblin_tiles(&state).len(), 1);
    }

    #[test]
    fn group_spacing_zero_draws_as_before() {
        let encounter = Encounter::of(&[("Goblin", 1)], 1);
        for seed in 0..5 {
            let mut state = room_state(seed);
            let occupied = crate::start::occupied(&state);
            let mut rng = state.rngs.spawn.clone();
            let expected = crate::map::choose_spawn_position(
                &state.map,
                &occupied,
                (1, 1),
                crate::base::state::CREATURE_MIN_DISTANCE,
                &mut rng,
            );
            crate::start::place(&mut state, &encounter, (1, 1), 0).unwrap();
            assert_eq!(goblin_tiles(&state), vec![expected.unwrap()], "seed {seed}");
        }
    }

    #[test]
    fn an_asleep_group_starts_its_sleepers_dozing_and_an_awake_one_does_not() {
        use crate::base::components::Name;
        use crate::base::entity::Dozing;
        for asleep in [true, false] {
            let pack = Encounter {
                asleep,
                ..Encounter::of(&[("Goblin", 2)], 2)
            };
            let state = game_with(3, vec![pack]);
            let mut goblins = 0;
            for (entity, name) in state.select::<(hecs::Entity, &Name)>().iter() {
                if name.0 == "goblin" {
                    goblins += 1;
                    assert_eq!(
                        state
                            .entity(entity)
                            .is_some_and(|view| view.satisfies::<&Dozing>()),
                        asleep
                    );
                }
            }
            assert_eq!(goblins, 4);
        }
    }

    #[test]
    fn an_empty_group_fails_at_load() {
        let mut dungeon = test_dungeon();
        dungeon.encounters[0].members.clear();
        let loaded = crate::base::dungeon::with_dungeons(
            crate::testkit::test_blueprints(),
            BTreeMap::from([("Lair".to_string(), dungeon)]),
        );
        assert!(matches!(
            loaded,
            Err(BlueprintError::BadDungeon { why, .. }) if why.contains("member")
        ));
    }

    fn made(state: &crate::base::state::GameState) -> Vec<String> {
        state
            .select::<&crate::base::entity::Made>()
            .iter()
            .map(|made| made.0.clone())
            .collect()
    }

    #[test]
    fn each_phase_has_its_natives_and_find_and_never_anothers() {
        let natives = [
            ("Embers", "EmberImp", "AshMantle"),
            ("Rime", "RimeWisp", "RimeCharm"),
            ("Tempest", "StormHawk", "StormJavelin"),
            ("Mire", "BogCrawler", "BogWaders"),
        ];
        for (phase, native, find) in natives {
            let here = made(&caves_in(phase));
            assert!(here.iter().any(|m| m == native), "{phase}: {native}");
            assert!(here.iter().any(|m| m == find), "{phase}: {find}");
            for (other, native, find) in natives.iter().filter(|(p, ..)| *p != phase) {
                assert!(
                    !here.iter().any(|m| m == native || m == find),
                    "{phase} has {other}'s"
                );
            }
        }
        let still = made(&caves_in("Stillness"));
        assert!(
            natives
                .iter()
                .all(|(_, n, f)| !still.iter().any(|m| m == n || m == f))
        );
    }

    #[test]
    fn natives_resist_and_deal_their_element() {
        use crate::base::components::Natural;
        use crate::base::damage_type::{Armor, DamageTypeId, DamageTypes};
        let data = crate::testkit::blueprints();
        let mut state = crate::start::new(5, data).unwrap();
        for (native, element) in [
            ("EmberImp", DamageTypeId::FIRE),
            ("RimeWisp", DamageTypeId::COLD),
            ("StormHawk", DamageTypeId::SHOCK),
            ("BogCrawler", DamageTypeId::ACID),
        ] {
            let it = state
                .spawn(crate::base::spawn::Spawn::blueprint(native))
                .unwrap();
            assert!(state.part::<Armor>(it).unwrap().of(element) > 0, "{native}");
            assert_eq!(
                *state.part::<Natural>(it).unwrap(),
                Natural(DamageTypes::single(element))
            );
            let strike = crate::combat::strike(state.reads(), state.blueprints.skills(), it);
            assert_eq!(
                strike.unwrap().types,
                DamageTypes::single(element),
                "{native}'s blow"
            );
        }
    }
}

#[cfg(test)]
pub(crate) mod room_tests {
    use super::*;
    use crate::map::{Grid, Map, Tile};
    use crate::zone::{ZONE_HEIGHT, ZONE_WIDTH, region};

    pub(crate) fn test_rooms() -> RoomsParams {
        RoomsParams {
            attempts: 60,
            min_size: 4,
            max_size: 10,
            doors: 0,
            width: ZONE_WIDTH,
            height: ZONE_HEIGHT,
        }
    }

    #[test]
    fn generator_size_rooms_follow_their_params() {
        let params = RoomsParams {
            width: 70,
            height: 30,
            ..test_rooms()
        };
        let map = generate_rooms(7, &params).0;
        assert_eq!((map.width, map.height), (70, 30));
    }

    #[test]
    fn doors_hang_only_in_doorways_and_only_when_asked() {
        let plain = generate_rooms(7, &test_rooms());
        let doors = |map: &Map| {
            (0..map.height)
                .flat_map(|y| (0..map.width).map(move |x| (x, y)))
                .filter(|&(x, y)| map.get(x, y) == Some(&Tile::Door))
                .collect::<Vec<_>>()
        };
        assert!(doors(&plain.0).is_empty());
        let with = generate_rooms(
            7,
            &RoomsParams {
                doors: 100,
                ..test_rooms()
            },
        );
        let hung = doors(&with.0);
        assert!(!hung.is_empty());
        for (x, y) in hung {
            let wall = |x, y| with.0.get(x, y) == Some(&Tile::Wall);
            assert!(
                (wall(x - 1, y) && wall(x + 1, y)) || (wall(x, y - 1) && wall(x, y + 1)),
                "a door at ({x}, {y}) between two walls"
            );
        }
        // Every tile but the doors is laid out the same.
        let mut opened = with.0.clone();
        for y in 0..opened.height {
            for x in 0..opened.width {
                if opened.get(x, y) == Some(&Tile::Door) {
                    opened.set(x, y, Tile::Floor);
                }
            }
        }
        assert_eq!(opened, plain.0);
    }

    #[test]
    fn the_same_seed_lays_out_the_same_floor() {
        assert_eq!(
            generate_rooms(5, &test_rooms()).0,
            generate_rooms(5, &test_rooms()).0
        );
        assert_ne!(
            generate_rooms(5, &test_rooms()).0,
            generate_rooms(6, &test_rooms()).0
        );
    }

    #[test]
    fn every_room_is_reachable_and_the_border_is_wall() {
        for seed in 0..10 {
            let (map, _, start) = generate_rooms(seed, &test_rooms());
            assert_eq!(map.get(start.0, start.1), Some(&Tile::Floor), "seed {seed}");
            let reached = region(&map, start, &mut Grid::new(map.width, map.height, false)).len();
            let floor = (0..map.height)
                .flat_map(|y| (0..map.width).map(move |x| (x, y)))
                .filter(|&(x, y)| map.get(x, y) == Some(&Tile::Floor))
                .count();
            assert_eq!(reached, floor, "seed {seed}: every floor tile connected");
            assert!(floor > 100, "seed {seed}: more than one small room");
            for x in 0..map.width {
                assert_eq!(map.get(x, 0), Some(&Tile::Wall));
                assert_eq!(map.get(x, map.height - 1), Some(&Tile::Wall));
            }
        }
    }

    #[test]
    fn no_door_stands_just_behind_another() {
        for seed in 0..10 {
            let params = RoomsParams {
                doors: 100,
                ..test_rooms()
            };
            let (map, ..) = generate_rooms(seed, &params);
            let doors: Vec<(i32, i32)> = (0..map.height)
                .flat_map(|y| (0..map.width).map(move |x| (x, y)))
                .filter(|&(x, y)| map.get(x, y) == Some(&Tile::Door))
                .collect();
            for &(ax, ay) in &doors {
                for &(bx, by) in &doors {
                    let apart = (ax - bx).abs().max((ay - by).abs());
                    assert!(
                        apart == 0 || apart > 2,
                        "seed {seed}: ({ax}, {ay}) and ({bx}, {by})"
                    );
                }
            }
        }
    }

    #[test]
    fn bad_tuning_is_refused() {
        assert_eq!(test_rooms().check(), Ok(()));
        let mut params = test_rooms();
        params.min_size = 1;
        assert!(params.check().is_err());
        params = test_rooms();
        params.max_size = 3;
        assert!(params.check().is_err());
    }
}
