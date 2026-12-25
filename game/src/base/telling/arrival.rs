//! The facts of the floor just reached, which read `Words`' traces to tell its families; and
//! the tests of the facts, which need `game`'s testkit. What they return is the ledger's `Facts`.

use crate::base::health::Health;
use crate::base::state::GameState;
use crate::base::telling::facts::*;

/// Whether `family` lives on no earlier floor of `dungeon` in `phase`. Every family is on no
/// earlier floor of the first, where nothing is new yet, so nothing is new there.
fn new_here(
    blueprints: &crate::base::blueprints::Blueprints,
    dungeon: &crate::base::dungeon::Dungeon,
    phase: &str,
    floor: u32,
    family: &str,
) -> bool {
    let traces = &crate::base::telling::telling(blueprints).traces;
    floor > 1
        && !dungeon
            .encounters
            .iter()
            .filter(|encounter| {
                (1..floor).any(|above| {
                    encounter.stands_on(dungeon, phase, above) && encounter.on_floor(above) > 0
                })
            })
            .any(|encounter| {
                encounter
                    .lineup()
                    .any(|member| traces.family(blueprints, member) == family)
            })
}

/// The facts of the floor the player has just reached: its creatures (the player's enemies),
/// grouped by family. Reads the world only; draws nothing.
pub(crate) fn of_arrival(state: &GameState) -> Facts {
    use crate::base::components::{Dead, Name};
    use crate::base::entity::{Dozing, Made, Position, Sighted};
    let crate::base::dive::Place::Floor {
        dungeon,
        phase,
        floor,
        ..
    } = &state.place
    else {
        return Facts::default();
    };
    let blueprints = &state.blueprints;
    let traces = &crate::base::telling::telling(blueprints).traces;
    let player = state.player();
    let sighted = state
        .part::<Sighted>(player)
        .map(|sighted| sighted.0.clone())
        .unwrap_or_default();
    let mut families: Vec<Family> = Vec::new();
    for (entity, made, name, dozing) in state
        .select::<(hecs::Entity, &Made, &Name, Option<&Dozing>)>()
        .with::<(&Health, &Position)>()
        .without::<&Dead>()
        .iter()
    {
        if entity == player || !crate::side::enemies(state.reads(), player, entity) {
            continue;
        }
        let family = traces.family(blueprints, &made.0);
        let at = match families.iter().position(|f| f.name == family) {
            Some(at) => at,
            None => {
                let noun = blueprints.get(family).and_then(|b| b.noun());
                families.push(Family {
                    name: family.to_string(),
                    count: 0,
                    dozing: 0,
                    new: crate::base::dungeon::dungeon(blueprints, dungeon).is_some_and(
                        |dungeon| new_here(blueprints, dungeon, phase, *floor, family),
                    ),
                    known: noun.is_some_and(|noun| sighted.iter().any(|s| s == noun)),
                });
                families.len() - 1
            }
        };
        let f = &mut families[at];
        f.count += 1;
        f.dozing += usize::from(dozing.is_some());
        f.known |= sighted.contains(&name.0);
    }
    grounded(arrival(&families), &ground(state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::command::Command;
    use crate::base::resolve::Mutate;
    use crate::base::telling::record::*;
    use crate::command::Move;
    use crate::entity::{AmmoKind, BlocksMovement, SpawnSeq, Stat};
    use crate::input::Dir;
    use crate::telling::ledger::{FightStart, Pools};
    use crate::testkit::Kit;
    use crate::testkit::{bare_state, bare_state_seeded};
    use crate::testkit::{see_everything, thing};

    fn foe(state: &mut GameState, x: i32, y: i32, health: i32) -> (hecs::Entity, u64) {
        let foe = thing("brute")
            .hostile()
            .health(health)
            .with(BlocksMovement)
            .at(x, y)
            .make(state);
        let seq = state.part::<SpawnSeq>(foe).unwrap().0;
        (foe, seq)
    }

    fn ledger(state: &mut GameState) -> &mut Ledger {
        let player = state.player();
        state.parts::<&mut Ledger>(player).unwrap()
    }

    fn max(state: &GameState) -> i32 {
        state.part::<Health>(state.player()).unwrap().max
    }

    fn start(state: &GameState, health: i32, foes: Vec<(u64, i32)>, blows: u32) -> FightStart {
        FightStart {
            turn: 0,
            health,
            max: max(state),
            pools: Pools::default(),
            foes,
            blows,
        }
    }

    fn blow(striker: Who, struck: Who, odds: Option<u32>, landed: Landed, damage: i32) -> Exchange {
        Exchange::Blow(Blow {
            turn: 0,
            striker,
            struck,
            odds,
            landed,
            damage,
            distance: 1,
        })
    }

    fn by(seq: u64) -> Who {
        Who::Creature {
            seq,
            name: "brute".into(),
        }
    }

    fn has(state: &GameState, matches: impl Fn(&Fact) -> bool) -> bool {
        of_death(state, 0).has(matches)
    }

    #[test]
    fn a_cornered_death_has_at_most_one_free_tile_beside_it() {
        let mut state = bare_state();
        foe(&mut state, 2, 1, 10);
        assert!(!has(&state, |fact| matches!(fact, Fact::Cornered { .. })));
        foe(&mut state, 2, 2, 10);
        assert!(has(&state, |fact| *fact == Fact::Cornered { free: 1 }));
    }

    #[test]
    fn three_misses_in_the_last_five_attacks_at_good_odds_are_bad_luck() {
        let mut state = bare_state();
        let (_, seq) = foe(&mut state, 3, 3, 10);
        let attack = |landed, odds| blow(Who::You, by(seq), Some(odds), landed, 0);
        let mut five = vec![
            attack(Landed::Miss, GOOD_ODDS),
            attack(Landed::Hit, 90),
            attack(Landed::Graze, 70),
            attack(Landed::Hit, 70),
        ];
        ledger(&mut state).exchanges = five.clone();
        assert!(!has(&state, |fact| matches!(fact, Fact::BadLuck { .. })));
        five.push(attack(Landed::Dodged, 75));
        ledger(&mut state).exchanges = five.clone();
        assert!(has(&state, |fact| *fact == Fact::BadLuck { missed: 3, of: 5 }));
        // Under good odds a miss is no bad luck.
        five[0] = attack(Landed::Miss, GOOD_ODDS - 1);
        ledger(&mut state).exchanges = five;
        assert!(!has(&state, |fact| matches!(fact, Fact::BadLuck { .. })));
    }

    #[test]
    fn an_emptied_quiver_is_spent_and_a_full_one_is_not() {
        let mut state = bare_state();
        let player = state.player();
        let bow = thing("bow")
            .item()
            .launcher(5, AmmoKind::Arrow, Stat::Agility)
            .make(&mut state);
        state.stow(player, bow);
        let quiver = thing("quiver")
            .item()
            .quiver(AmmoKind::Arrow, 4)
            .make(&mut state);
        state.stow(player, quiver);
        let arrow = thing("arrow").item().ammo(AmmoKind::Arrow).make(&mut state);
        state.stow(quiver, arrow);
        let pools = super::super::ledger::pools(&state);
        assert_eq!(pools.arrows, Some(1));
        let mut fight = start(&state, max(&state), Vec::new(), 1);
        fight.pools = pools;
        ledger(&mut state).fight = Some(fight);
        assert!(!has(&state, |fact| matches!(fact, Fact::Spent(_))));
        state.unstow(quiver, arrow);
        state.drop_entity(arrow);
        assert!(has(&state, |fact| *fact == Fact::Spent(vec![Pool::Arrows])));
    }

    #[test]
    fn readings_of_how_the_fight_began_fire_on_their_thresholds() {
        let mut state = bare_state();
        let full = max(&state);
        let (_, seq) = foe(&mut state, 2, 1, 10);
        let fresh = |state: &GameState| has(state, |fact| *fact == Fact::Fresh);
        let favoured = |state: &GameState| has(state, |fact| *fact == Fact::Favoured);
        let hurt = |state: &GameState| has(state, |fact| matches!(fact, Fact::Hurt { .. }));
        ledger(&mut state).fight = Some(start(&state, full, vec![(seq, 1)], 9));
        assert!(fresh(&state) && favoured(&state) && !hurt(&state));
        ledger(&mut state).fight = Some(start(&state, full / 2 - 1, vec![(seq, 1)], 9));
        assert!(!fresh(&state) && !favoured(&state) && hurt(&state));
        let crowd = vec![(seq, 1), (seq + 100, 2), (seq + 101, 3)];
        ledger(&mut state).fight = Some(start(&state, full, crowd, 9));
        assert!(
            fresh(&state) && !favoured(&state),
            "two enemies beyond the first"
        );
    }

    #[test]
    fn quick_no_big_blow_and_nearly_read_the_blows() {
        let mut state = bare_state();
        let full = max(&state);
        let (brute, seq) = foe(&mut state, 2, 1, 10);
        let quick = |state: &GameState| has(state, |fact| *fact == Fact::Quick);
        let small = |state: &GameState| has(state, |fact| *fact == Fact::NoBigBlow);
        let nearly = |state: &GameState| has(state, |fact| *fact == Fact::Nearly);
        let mut fight = start(&state, full, vec![(seq, 1)], 4);
        ledger(&mut state).fight = Some(fight.clone());
        ledger(&mut state).exchanges = vec![blow(by(seq), Who::You, Some(50), Landed::Hit, 1)];
        assert!(quick(&state) && small(&state) && !nearly(&state));
        fight.blows = 5;
        ledger(&mut state).fight = Some(fight);
        assert!(!quick(&state));
        ledger(&mut state).exchanges =
            vec![blow(by(seq), Who::You, Some(50), Landed::Hit, full / 2 + 1)];
        assert!(quick(&state) && !small(&state), "one big blow");
        state.parts::<&mut Health>(brute).unwrap().current = 1;
        assert!(nearly(&state));
    }

    #[test]
    fn wasted_hits_flight_staying_and_wear_fire_on_their_counts() {
        let mut state = bare_state();
        let (_, seq) = foe(&mut state, 2, 1, 100);
        let hit = |damage| blow(Who::You, by(seq), Some(80), Landed::Hit, damage);
        let step = |before, after| Exchange::Step {
            turn: 0,
            away: vec![(seq, before, after)],
        };
        let killing = blow(by(seq), Who::You, Some(50), Landed::Hit, 1);
        ledger(&mut state).exchanges =
            vec![hit(3), hit(3), step(1, 2), step(2, 3), killing.clone()];
        assert!(!has(&state, |fact| matches!(fact, Fact::NoEffect { .. })));
        assert!(!has(&state, |fact| *fact == Fact::Fled));
        ledger(&mut state).exchanges = vec![
            hit(3),
            hit(3),
            hit(3),
            step(1, 2),
            step(2, 3),
            step(3, 4),
            killing,
        ];
        assert!(has(&state, |fact| *fact
            == Fact::NoEffect { hits: 3, damage: 9 }));
        assert!(has(&state, |fact| *fact == Fact::Fled));
        assert!(!has(&state, |fact| matches!(
            fact,
            Fact::Stayed { .. } | Fact::Worn { .. }
        )));
        ledger(&mut state).stayed = 3;
        ledger(&mut state).wear.fights = 3;
        assert!(has(&state, |fact| *fact == Fact::Stayed { turns: 3 }));
        assert!(has(&state, |fact| matches!(
            fact,
            Fact::Worn { fights: 3, .. }
        )));
    }

    #[test]
    fn a_fall_or_the_world_is_their_own_doing_and_a_creature_is_not() {
        let mut state = bare_state();
        let (_, seq) = foe(&mut state, 3, 3, 10);
        ledger(&mut state).exchanges = vec![blow(by(seq), Who::You, None, Landed::Unrolled, 2)];
        assert!(!has(&state, |fact| *fact == Fact::OwnDoing));
        ledger(&mut state).exchanges = vec![blow(Who::World, Who::You, None, Landed::Unrolled, 2)];
        assert!(has(&state, |fact| *fact == Fact::OwnDoing));
        *state.resting_mut() = true;
        assert!(has(&state, |fact| *fact == Fact::Asleep));
    }

    /// Bleeds the player at 1 health to death from a bleed `giver` gave, through
    /// the real `ApplyEffect` and `BleedTick`.
    fn bled_out(state: &mut GameState, giver: Option<hecs::Entity>) {
        let player = state.player();
        state.parts::<&mut Health>(player).unwrap().current = 1;
        let blueprint = state.blueprints.id("Bleeding").unwrap();
        state.run(
            crate::verbs::ApplyEffect {
                target: player,
                blueprint,
                giver,
            }
            .into(),
        );
        let effect = *crate::holding::attached(state.reads(), player)
            .last()
            .unwrap();
        state.run(crate::verbs::BleedTick(effect).into());
    }

    #[test]
    fn a_bleed_a_creature_gave_is_not_their_own_doing_and_names_it() {
        let mut state = bare_state();
        let (brute, seq) = foe(&mut state, 3, 3, 10);
        bled_out(&mut state, Some(brute));
        assert!(!has(&state, |fact| *fact == Fact::OwnDoing));
        let last = state
            .part::<Ledger>(state.player())
            .unwrap()
            .exchanges
            .last()
            .cloned();
        assert!(
            matches!(last, Some(Exchange::Blow(Blow { striker, .. })) if striker == by(seq)),
            "the last exchange's striker is the giver"
        );
        assert!(has(&state, |fact| matches!(
            fact,
            Fact::Blow { who: Some(who), bled: true, .. } if who == "brute"
        )));
    }

    #[test]
    fn a_bleed_the_character_gave_themselves_is_their_own_doing() {
        let mut state = bare_state();
        let player = state.player();
        bled_out(&mut state, Some(player));
        assert!(has(&state, |fact| *fact == Fact::OwnDoing));
        assert!(has(&state, |fact| matches!(
            fact,
            Fact::Blow {
                who: None,
                bled: true,
                ..
            }
        )));
        let mut state = bare_state();
        bled_out(&mut state, None);
        assert!(has(&state, |fact| *fact == Fact::OwnDoing));
    }

    #[test]
    fn a_bump_is_recorded_with_its_odds_and_damage_and_a_turn_starts_the_fight() {
        let mut state = bare_state();
        see_everything(&mut state);
        let (_, seq) = foe(&mut state, 2, 1, 50);
        let player = state.player();
        crate::testkit::sure_hits(&mut state, player);
        let player = state.player();
        crate::time::submit(
            &mut state,
            Command::from(Move {
                actor: player,
                dir: Dir::E,
            }),
        );
        let ledger = state.part::<Ledger>(state.player()).unwrap();
        assert!(ledger.fight.is_some());
        let Some(Exchange::Blow(first)) = ledger.exchanges.first() else {
            panic!("no blow in {:?}", ledger.exchanges);
        };
        assert_eq!(
            (first.striker.clone(), first.struck.clone()),
            (Who::You, by(seq))
        );
        assert!(first.odds.is_some() && first.landed == Landed::Hit && first.damage > 0);
    }

    /// Plays the same turns into two games, one of them without a ledger.
    fn fought(seed: u64, keep: bool) -> GameState {
        let mut state = bare_state_seeded(seed);
        if !keep {
            let player = state.player();
            state.forget::<Ledger>(player);
        }
        see_everything(&mut state);
        foe(&mut state, 2, 1, 30);
        for _ in 0..6 {
            let player = state.player();
            crate::time::submit(
                &mut state,
                Command::from(Move {
                    actor: player,
                    dir: Dir::E,
                }),
            );
        }
        state
    }

    #[test]
    fn the_ledger_draws_no_randomness() {
        let (with, without) = (fought(7, true), fought(7, false));
        assert_eq!(with.rngs, without.rngs);
        assert_eq!(with.log, without.log);
        let again = fought(7, true);
        let ledger = |state: &GameState| (*state.part::<Ledger>(state.player()).unwrap()).clone();
        assert_eq!(ledger(&with), ledger(&again));
        assert!(!ledger(&with).exchanges.is_empty());
    }

    #[test]
    fn a_save_round_trips_the_ledger() {
        let state = fought(3, true);
        let text = crate::save::to_ron(&state).unwrap();
        let loaded = crate::save::from_ron(&text, crate::testkit::test_blueprints()).unwrap();
        let ledger = |state: &GameState| (*state.part::<Ledger>(state.player()).unwrap()).clone();
        assert_eq!(ledger(&loaded), ledger(&state));
    }

    /// A floor of the test caves and its goblins (the test content has no traces, so each
    /// blueprint is its own family).
    fn arrived() -> (GameState, Vec<hecs::Entity>) {
        let state = crate::start::new(5, crate::testkit::test_blueprints()).unwrap();
        let goblins: Vec<hecs::Entity> = state
            .select::<(hecs::Entity, &crate::entity::Made)>()
            .iter()
            .filter(|(_, made)| made.0 == "Goblin")
            .map(|(entity, _)| entity)
            .collect();
        assert!(!goblins.is_empty());
        (state, goblins)
    }

    #[test]
    fn an_arrival_counts_a_family_in_bands_and_tells_who_is_awake() {
        use crate::entity::Dozing;
        let (mut state, goblins) = arrived();
        for &goblin in &goblins {
            state.give(goblin, Dozing);
        }
        let facts = of_arrival(&state);
        let band = Band::of(goblins.len());
        let goblin = String::from("Goblin");
        assert!(facts.has(|f| *f
            == Fact::Dwellers {
                family: goblin.clone(),
                band
            }));
        assert!(facts.has(|f| *f
            == Fact::Sleeping {
                family: goblin.clone(),
                band
            }));
        assert!(facts.of(Key::Roaming).is_none());
        state.forget::<Dozing>(goblins[0]);
        let facts = of_arrival(&state);
        let awake = Fact::Roaming {
            family: goblin,
            band: Band::Few,
        };
        assert!(facts.has(|f| *f == awake), "{facts:?}");
    }

    /// The ground facts of `state`, by `what`.
    fn grounds(state: &GameState) -> Vec<String> {
        of_arrival(state)
            .0
            .into_iter()
            .filter_map(|w| match w.fact {
                Fact::Ground { what, .. } => Some(what),
                _ => None,
            })
            .collect()
    }

    /// Every tile of the map out of the player's sight but `at`, which is floor.
    fn blind_but(state: &mut GameState, at: (i32, i32)) {
        let (width, height) = (state.board.terrain.width, state.board.terrain.height);
        state.board.memory.visible = crate::map::Grid::new(width, height, false);
        state.board.memory.visible.set(at.0, at.1, true);
    }

    #[test]
    fn an_arrival_tells_no_ground_it_does_not_see() {
        use crate::map::Tile;
        let (mut state, _) = arrived();
        let at = *state
            .part::<crate::entity::Position>(state.player())
            .unwrap();
        let words =
            crate::testkit::table::<crate::telling::Words>(&crate::testkit::data()).unwrap();
        // Water everywhere but where the player stands, and none of it in sight.
        for y in 0..state.board.terrain.height {
            for x in 0..state.board.terrain.width {
                if (x, y) != (at.x, at.y) && state.board.terrain.get(x, y) == Some(&Tile::Floor) {
                    state.board.terrain.set(x, y, Tile::DeepWater);
                }
            }
        }
        blind_but(&mut state, (at.x, at.y));
        assert!(!grounds(&state).contains(&"water".to_string()));
        let water: Vec<&str> = words
            .traces
            .general
            .iter()
            .filter(|t| t.what == "water")
            .map(|t| t.text.as_str())
            .collect();
        for seed in 0..50 {
            for line in crate::telling::traces::tell_ground(&words, &of_arrival(&state), seed) {
                assert!(!water.iter().any(|w| line.starts_with(w)), "{line}");
                assert!(!line.to_lowercase().contains("water"), "{line}");
            }
        }
        crate::fov::update(&mut state);
        assert!(grounds(&state).contains(&"water".to_string()));
    }

    #[test]
    fn an_arrival_beside_a_barricade_tells_stacked_stone() {
        use crate::map::Tile;
        let (mut state, _) = arrived();
        let at = *state
            .part::<crate::entity::Position>(state.player())
            .unwrap();
        let words =
            crate::testkit::table::<crate::telling::Words>(&crate::testkit::data()).unwrap();
        blind_but(&mut state, (at.x, at.y));
        for dy in -1..=1 {
            state.board.terrain.set(at.x + 1, at.y + dy, Tile::Rubble);
            state.board.memory.visible.set(at.x + 1, at.y + dy, true);
        }
        let barricade = "barricade".to_string();
        assert!(grounds(&state).contains(&barricade));
        // Two rubble tiles are no line.
        state.board.terrain.set(at.x + 1, at.y + 1, Tile::Floor);
        assert!(!grounds(&state).contains(&barricade));
        state.board.terrain.set(at.x + 1, at.y + 1, Tile::Rubble);
        let stacked: Vec<String> = words
            .traces
            .general
            .iter()
            .filter(|t| t.what == "barricade")
            .map(|t| format!("{}.", t.text))
            .collect();
        assert!(stacked.iter().all(|t| t.contains("stone")));
        for seed in 0..20 {
            let told = crate::telling::traces::tell_ground(&words, &of_arrival(&state), seed);
            // The heaviest ground first: what someone stacked.
            assert!(stacked.contains(&told[0]), "{told:?}");
        }
    }

    #[test]
    fn an_arrival_family_is_unknown_until_sighted() {
        let (mut state, _) = arrived();
        let player = state.player();
        state.forget::<crate::entity::Sighted>(player);
        assert!(of_arrival(&state).of(Key::Unknown).is_some());
        state.give(player, crate::entity::Sighted(vec!["goblin".into()]));
        assert!(of_arrival(&state).of(Key::Unknown).is_none());
    }

    #[test]
    fn a_family_is_new_on_the_first_floor_it_lives_on_and_not_below_it() {
        use crate::dungeon::{Encounter, tests::test_dungeon};
        let blueprints = crate::testkit::test_blueprints();
        let dungeon = crate::dungeon::Dungeon {
            encounters: vec![Encounter {
                count: crate::dungeon::Amount::Curve(vec![(3, 2)]),
                ..Encounter::of(&[("Goblin", 1)], 2)
            }],
            ..test_dungeon()
        };
        let new = |floor| new_here(&blueprints, &dungeon, "Still", floor, "Goblin");
        assert!(new(3));
        assert!(!new(4));
        assert!(!new(1), "nothing is new on the first floor");
        let elsewhere = crate::dungeon::Dungeon {
            encounters: vec![Encounter {
                phases: vec!["Embers".into()],
                ..Encounter::of(&[("Goblin", 1)], 2)
            }],
            ..dungeon.clone()
        };
        let mut both = elsewhere.clone();
        both.encounters.extend(dungeon.encounters.clone());
        // Living above in another phase does not make it old in this one.
        assert!(new_here(&blueprints, &both, "Still", 3, "Goblin"));
        assert!(!new_here(&blueprints, &both, "Embers", 3, "Goblin"));
    }
}
