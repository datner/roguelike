use crate::base::command::DamageCause;
use crate::base::command::bracket;
use crate::base::command::*;
use crate::base::entity::{DamageTypes, Dead, Energy, Found, Position, Strikes, Weapon};
use crate::base::health::{Die, Health};
use crate::base::state::GameState;
use crate::command::{Attack, apply_commands};
use crate::command::{Command, Move};
use crate::damage::Damage;
use crate::entity::{DamageTypeId, Melee};
use crate::fx::Fx;
use crate::input::Dir;
use crate::map::Tile;
use crate::spawn::Spawn;
use crate::strike::Strike;
use crate::testkit::Kit;
use crate::testkit::bare_state;
use crate::testkit::{last_log, sure_hits, thing};
use crate::{cost, holding};
use crate::{equipment, fx};
use hecs::Entity;

/// For damage tests that don't care where the hit came from; an effect
/// cause never triggers on-hit effects.
pub(crate) const UNSOURCED: DamageCause = DamageCause::Effect {
    effect: Entity::DANGLING,
};

/// A melee hit from nobody, for tests about armor.
pub(crate) const BLOW: DamageCause = DamageCause::Melee {
    attacker: Entity::DANGLING,
    types: DamageTypes::single(DamageTypeId::BLUNT),
    graze: false,
    opened: false,
};

/// A goblin (8 HP, 1 AV leather armor) east of the player, who hits for
/// exactly `damage`.
fn facing_goblin(damage: i32) -> (GameState, Entity, Entity) {
    let mut state = bare_state();
    let player = state.player();
    sure_hits(&mut state, player);
    let goblin = state.spawn(Spawn::blueprint("Goblin").at(2, 1)).unwrap();
    let armor = holding::attached(state.reads(), goblin)[0];
    let player = state.player();
    state
        .world_mut()
        .insert_one(
            player,
            Melee {
                min: damage,
                max: damage,
            },
        )
        .unwrap();
    (state, goblin, armor)
}

fn bump_east(state: &mut GameState) {
    state.run(Command::from(Move {
        actor: state.player(),
        dir: Dir::E,
    }));
}

fn knife_at(state: &mut GameState, x: i32, y: i32) -> Entity {
    thing("knife").item().at(x, y).make(state)
}

fn inventory(state: &GameState, entity: Entity) -> Vec<Entity> {
    holding::carried(state.reads(), entity)
}

fn pick_up_here(state: &mut GameState) {
    state.run(Command::from(crate::verbs::PickUp(state.player())));
}

fn energy(state: &GameState, who: Entity) -> i64 {
    state.part::<Energy>(who).unwrap().0
}

#[test]
fn a_step_onto_rubble_costs_double() {
    let mut state = bare_state();
    let player = state.player();
    state.map.set(2, 1, Tile::Rubble);
    state.world_mut().insert_one(player, Energy(0)).unwrap();
    state.run(Command::from(Move {
        actor: player,
        dir: Dir::E,
    }));
    assert_eq!(energy(&state, player), -cost::RUBBLE_STEP);
    assert_eq!(
        *state.world().get::<&Position>(player).unwrap(),
        Position { x: 2, y: 1 }
    );
    state.world_mut().insert_one(player, Energy(0)).unwrap();
    state.run(Command::from(Move {
        actor: player,
        dir: Dir::E,
    }));
    assert_eq!(
        energy(&state, player),
        -cost::MOVE,
        "off it is a plain step"
    );
}

#[test]
fn a_bump_at_a_creature_in_rubble_costs_one_move() {
    let mut state = bare_state();
    let player = state.player();
    state.map.set(2, 1, Tile::Rubble);
    thing("goblin")
        .health(5)
        .hostile()
        .at(2, 1)
        .make(&mut state);
    state.world_mut().insert_one(player, Energy(0)).unwrap();
    state.run(Command::from(Move {
        actor: player,
        dir: Dir::E,
    }));
    assert_eq!(energy(&state, player), -cost::MOVE);
}

#[test]
fn creatures_pay_for_rubble_too() {
    let mut state = bare_state();
    state.map.set(5, 4, Tile::Rubble);
    let goblin = thing("goblin")
        .health(5)
        .hostile()
        .at(5, 5)
        .energy(0)
        .make(&mut state);
    state.run(Command::from(Move {
        actor: goblin,
        dir: Dir::N,
    }));
    assert_eq!(energy(&state, goblin), -cost::RUBBLE_STEP);
}

#[test]
fn opening_a_door_costs_more_than_closing_it_for_the_player_and_a_goblin() {
    let mut state = bare_state();
    let player = state.player();
    let goblin = thing("goblin")
        .health(5)
        .hostile()
        .hands()
        .at(5, 5)
        .energy(0)
        .make(&mut state);
    for (who, door, dir, open_at) in [
        (player, (2, 1), Dir::E, (2, 1)),
        (goblin, (5, 4), Dir::N, (5, 4)),
    ] {
        state.map.set(door.0, door.1, Tile::Door);
        state.world_mut().insert_one(who, Energy(0)).unwrap();
        state.run(Command::from(Move { actor: who, dir }));
        assert_eq!(state.map.get(open_at.0, open_at.1), Some(&Tile::DoorOpen));
        assert_eq!(energy(&state, who), -cost::OPEN_DOOR);
        state.world_mut().insert_one(who, Energy(0)).unwrap();
        state.run(Command::from(crate::verbs::Close(who)));
        assert_eq!(state.map.get(open_at.0, open_at.1), Some(&Tile::Door));
        assert_eq!(energy(&state, who), -cost::CLOSE);
    }
    assert_eq!(cost::OPEN_DOOR - cost::CLOSE, cost::MOVE / 2);
}

#[test]
fn a_pursuer_through_a_closed_door_arrives_half_a_turn_after_one_through_a_doorway() {
    let mut state = bare_state();
    state.map.set(5, 4, Tile::Door);
    state.map.set(7, 4, Tile::DoorOpen);
    let shut = thing("goblin")
        .health(5)
        .hostile()
        .hands()
        .at(5, 5)
        .energy(0)
        .make(&mut state);
    let open = thing("goblin")
        .health(5)
        .hostile()
        .hands()
        .at(7, 5)
        .energy(0)
        .make(&mut state);
    // The closed one opens the door, then steps; the other just steps.
    state.run(Command::from(Move {
        actor: shut,
        dir: Dir::N,
    }));
    state.run(Command::from(Move {
        actor: shut,
        dir: Dir::N,
    }));
    state.run(Command::from(Move {
        actor: open,
        dir: Dir::N,
    }));
    assert_eq!(energy(&state, shut), -(cost::OPEN_DOOR + cost::MOVE));
    assert_eq!(energy(&state, open), -cost::MOVE);
    // A turn was what opening cost before; it is half a turn more now.
    assert_eq!(cost::OPEN_DOOR - cost::STANDARD, cost::MOVE / 2);
}

fn stumbler(chance_bp: u32, fleeing: bool) -> (GameState, Entity) {
    let data = crate::testkit::blueprints();
    let mut state = crate::testkit::bare_state_with(data);
    let goblin = thing("goblin")
        .health(5)
        .hostile()
        .at(5, 5)
        .energy(0)
        .make(&mut state);
    state
        .world_mut()
        .insert_one(goblin, crate::entity::Stumbles { chance_bp })
        .unwrap();
    if fleeing {
        let flight = crate::entity::Fleeing {
            chased: state.now,
            toward: None,
        };
        state.world_mut().insert_one(goblin, flight).unwrap();
    }
    (state, goblin)
}

#[test]
fn a_fleer_that_stumbles_stays_and_reels() {
    let (mut state, goblin) = stumbler(10_000, true);
    state.run(Command::from(Move {
        actor: goblin,
        dir: Dir::N,
    }));
    assert_eq!(
        *state.world().get::<&Position>(goblin).unwrap(),
        Position { x: 5, y: 5 }
    );
    assert!(!crate::effect::openings(state.reads(), goblin, state.now).is_empty());
}

#[test]
fn a_fleer_that_does_not_stumble_steps() {
    let (mut state, goblin) = stumbler(0, true);
    state.run(Command::from(Move {
        actor: goblin,
        dir: Dir::N,
    }));
    assert_eq!(
        *state.world().get::<&Position>(goblin).unwrap(),
        Position { x: 5, y: 4 }
    );
    assert!(crate::effect::openings(state.reads(), goblin, state.now).is_empty());
}

#[test]
fn only_a_fleer_with_the_part_draws() {
    // The part without a flight, and a flight without the part: neither rolls.
    let (mut state, goblin) = stumbler(10_000, false);
    let before = state.rngs.combat.clone();
    state.run(Command::from(Move {
        actor: goblin,
        dir: Dir::N,
    }));
    assert_eq!(state.rngs.combat, before);
    assert_eq!(state.world().get::<&Position>(goblin).unwrap().y, 4);
    let (mut state, goblin) = stumbler(10_000, true);
    state
        .world_mut()
        .remove_one::<crate::entity::Stumbles>(goblin)
        .unwrap();
    let before = state.rngs.combat.clone();
    state.run(Command::from(Move {
        actor: goblin,
        dir: Dir::N,
    }));
    assert_eq!(state.rngs.combat, before);
    assert_eq!(state.world().get::<&Position>(goblin).unwrap().y, 4);
}

#[test]
fn rubble_is_seen_and_shot_across() {
    assert!(Tile::is_transparent(Some(&Tile::Rubble)));
    assert!(Tile::is_clear(Some(&Tile::Rubble)));
}

#[test]
fn a_death_names_its_chain() {
    let mut state = bare_state();
    let goblin = crate::testkit::thing("goblin")
        .health(5)
        .hostile()
        .with(crate::entity::Melee { min: 3, max: 3 })
        .at(2, 1)
        .make(&mut state);
    crate::testkit::thing("goblin")
        .health(5)
        .hostile()
        .at(1, 2)
        .make(&mut state);
    crate::testkit::sure_hits(&mut state, goblin);
    let player = state.player();
    state.world().get::<&mut Health>(player).unwrap().current = 1;
    state.run(
        Attack {
            attacker: goblin,
            target: player,
        }
        .into(),
    );
    assert!(state.game_over);
    let death = crate::view::death(&state).unwrap();
    assert_eq!(death.killer, "the goblin's blow");
    assert_eq!(death.amount, 3);
    assert_eq!(death.outnumbered, 1);
}

#[test]
fn a_fall_is_named_when_it_kills() {
    let mut state = bare_state();
    let player = state.player();
    state.world().get::<&mut Health>(player).unwrap().current = 1;
    state.run(
        Damage {
            target: player,
            amount: 4,
            cause: DamageCause::Fall,
        }
        .into(),
    );
    assert_eq!(
        crate::view::death(&state).unwrap().killer,
        "the fall into the chasm"
    );
}

#[test]
fn walking_into_a_closed_door_opens_it_and_takes_the_move() {
    let mut state = bare_state();
    state.map.set(2, 1, Tile::Door);
    let before = state.now;
    crate::time::take_turn(&mut state, crate::input::PlayerAction::Move(Dir::E));
    assert!(state.now > before, "a turn");
    assert_eq!(state.map.get(2, 1), Some(&Tile::DoorOpen));
    assert_eq!(
        *state.world().get::<&Position>(state.player()).unwrap(),
        Position { x: 1, y: 1 },
        "it opens, you stay"
    );
    assert_eq!(crate::testkit::last_log(&state), "You open the door.");
}

#[test]
fn a_closed_door_blocks_sight_and_closing_one_needs_it_free() {
    let mut state = bare_state();
    state.map.set(2, 1, Tile::Door);
    assert!(!Tile::is_open(state.map.get(2, 1)));
    assert!(Tile::is_way(state.map.get(2, 1)));
    let before = state.now;
    crate::time::take_turn(&mut state, crate::input::PlayerAction::Close);
    assert_eq!(state.now, before, "nothing open to close");
    assert_eq!(
        crate::testkit::last_log(&state),
        "There is no open door beside you to close."
    );
    state.map.set(2, 1, Tile::DoorOpen);
    crate::time::take_turn(&mut state, crate::input::PlayerAction::Close);
    assert_eq!(state.map.get(2, 1), Some(&Tile::Door));
    assert_eq!(crate::testkit::last_log(&state), "You close the door.");
}

#[test]
fn a_goblin_opens_a_door_on_its_way() {
    let mut state = bare_state();
    state.map.set(2, 1, Tile::Door);
    let goblin = crate::testkit::thing("goblin")
        .health(5)
        .hostile()
        .hands()
        .at(3, 1)
        .make(&mut state);
    state.run(Command::from(Move {
        actor: goblin,
        dir: Dir::W,
    }));
    assert_eq!(state.map.get(2, 1), Some(&Tile::DoorOpen));
}

#[test]
fn a_creature_without_hands_cannot_open_a_door() {
    let mut state = bare_state();
    state.map.set(2, 1, Tile::Door);
    let rat = crate::testkit::thing("rat")
        .health(5)
        .hostile()
        .at(3, 1)
        .make(&mut state);
    state.run(Command::from(Move {
        actor: rat,
        dir: Dir::W,
    }));
    assert_eq!(state.map.get(2, 1), Some(&Tile::Door));
}

#[test]
fn picking_up_takes_every_item_here_in_spawn_order() {
    let mut state = bare_state();
    let first = knife_at(&mut state, 1, 1);
    let second = knife_at(&mut state, 1, 1);
    let elsewhere = knife_at(&mut state, 2, 1);

    pick_up_here(&mut state);

    assert_eq!(inventory(&state, state.player()), [first, second]);
    assert!(state.world().get::<&Position>(first).is_err());
    assert!(state.world().get::<&Position>(elsewhere).is_ok());
    // Two equal lines in a row fold into one that counts them.
    let mark = crate::testkit::last_mark(&state);
    assert_eq!(last_log(&state), "You pick up the knife.");
    assert_eq!(mark.count, 2);
}

#[test]
fn dropping_puts_the_item_at_your_feet_as_found() {
    let mut state = bare_state();
    let knife = knife_at(&mut state, 1, 1);
    pick_up_here(&mut state);
    state.run(Command::from(crate::verbs::Drop {
        actor: state.player(),
        item: knife,
    }));

    assert!(inventory(&state, state.player()).is_empty());
    assert_eq!(
        *state.world().get::<&Position>(knife).unwrap(),
        Position { x: 1, y: 1 }
    );
    assert!(state.world().satisfies::<&Found>(knife));
    assert_eq!(last_log(&state), "You drop the knife.");
}

#[test]
fn dropping_what_you_do_not_carry_changes_nothing() {
    let mut state = bare_state();
    let knife = knife_at(&mut state, 5, 5);
    state.run(Command::from(crate::verbs::Drop {
        actor: state.player(),
        item: knife,
    }));
    assert_eq!(
        *state.world().get::<&Position>(knife).unwrap(),
        Position { x: 5, y: 5 }
    );
    assert_eq!(last_log(&state), "You do not carry that.");
}

#[test]
fn a_dying_creature_takes_its_inventory_with_it() {
    let mut state = bare_state();
    let goblin = thing("goblin").at(3, 3).make(&mut state);
    let knife = thing("knife").item().carried_by(goblin).make(&mut state);
    state.run(Die { entity: goblin }.into());
    assert!(!state.world().contains(knife));
}

#[test]
fn stepping_onto_an_item_finds_it_once() {
    let mut state = bare_state();
    let knife = knife_at(&mut state, 2, 1);
    bump_east(&mut state);
    assert!(state.world().satisfies::<&Found>(knife));
    assert_eq!(last_log(&state), "You find the knife.");

    state.log.push("marker");
    state.run(Command::FindItems(state.player()));
    assert_eq!(
        last_log(&state),
        "marker",
        "a found item is not announced again"
    );
}

#[test]
fn only_the_player_finds_items() {
    let mut state = bare_state();
    let knife = knife_at(&mut state, 3, 1);
    let walker = thing("goblin").at(2, 1).make(&mut state);
    state.run(Command::from(Move {
        actor: walker,
        dir: Dir::E,
    }));
    assert_eq!(
        *state.world().get::<&Position>(walker).unwrap(),
        Position { x: 3, y: 1 }
    );
    assert!(!state.world().satisfies::<&Found>(knife));
}

#[test]
fn bumping_a_creature_attacks_instead_of_moving() {
    let (mut state, goblin, _) = facing_goblin(4);
    bump_east(&mut state);
    assert_eq!(
        *state.world().get::<&Position>(state.player()).unwrap(),
        Position { x: 1, y: 1 }
    );
    assert_eq!(state.world().get::<&Health>(goblin).unwrap().current, 5);
    assert!(
        last_log(&state).contains("(1 blocked)"),
        "{}",
        last_log(&state)
    );
    assert_eq!(
        crate::testkit::last_mark(&state).source,
        Some(crate::base::state::Source::Melee)
    );
}

#[test]
fn killing_a_creature_despawns_it_and_its_attachments() {
    let (mut state, goblin, armor) = facing_goblin(5);
    bump_east(&mut state);
    assert!(state.world().contains(goblin));
    bump_east(&mut state);
    assert!(!state.world().contains(goblin));
    assert!(!state.world().contains(armor));
    assert_eq!(last_log(&state), "The goblin dies.");
    assert!(state.commands().is_empty());

    // The tile is free now.
    bump_east(&mut state);
    assert_eq!(
        *state.world().get::<&Position>(state.player()).unwrap(),
        Position { x: 2, y: 1 }
    );
}

#[test]
fn blows_and_a_kill_the_player_sees_are_effects() {
    let (mut state, _, _) = facing_goblin(5);
    state.memory.visible.set(2, 1, true);
    bump_east(&mut state);
    bump_east(&mut state);
    let hit = Fx::Damage {
        at: (2, 1),
        amount: 4,
        blocked: 1,
        to_player: false,
    };
    let stream = fx::take_fx(&mut state);
    // Each blow's contact comes before its damage; weights are the
    // content's numbers, so only their place is pinned here.
    let [
        Fx::Strike { .. },
        first,
        Fx::Strike { .. },
        second,
        Fx::Death { at, from, .. },
    ] = stream.as_slice()
    else {
        panic!("unexpected stream {stream:?}");
    };
    assert_eq!((first, second), (&hit, &hit));
    assert_eq!(
        (*at, *from),
        ((2, 1), Some((1, 1))),
        "struck from the player's tile"
    );
}

#[test]
fn attack_without_melee_does_nothing() {
    let (mut state, goblin, _) = facing_goblin(4);
    let player = state.player();
    state.world_mut().remove_one::<Melee>(player).unwrap();
    bump_east(&mut state);
    assert_eq!(state.world().get::<&Health>(goblin).unwrap().current, 8);
    assert!(state.commands().is_empty());
}

#[test]
fn damage_to_something_without_health_is_ignored() {
    let mut state = bare_state();
    let rock = thing("rock").make(&mut state);
    let log_before = state.log.clone();
    state.run(
        Damage {
            target: rock,
            amount: 5,
            cause: UNSOURCED,
        }
        .into(),
    );
    assert_eq!(state.log, log_before);
    assert!(state.world().contains(rock));
}

#[test]
fn zero_damage_without_armor_leaves_the_target_unharmed() {
    let mut state = bare_state();
    let dummy = thing("dummy").health(3).make(&mut state);
    state.run(
        Damage {
            target: dummy,
            amount: 0,
            cause: UNSOURCED,
        }
        .into(),
    );
    assert_eq!(state.world().get::<&Health>(dummy).unwrap().current, 3);
    assert_eq!(last_log(&state), "The dummy is unharmed.");
}

#[test]
fn messages_about_the_player_use_the_second_person() {
    let mut state = bare_state();
    state.run(
        Damage {
            target: state.player(),
            amount: 3,
            cause: UNSOURCED,
        }
        .into(),
    );
    assert_eq!(last_log(&state), "You take 3 damage.");

    state.run(
        Die {
            entity: state.player(),
        }
        .into(),
    );
    assert_eq!(last_log(&state), "You die.");
}

#[test]
fn dying_twice_is_harmless() {
    let (mut state, goblin, _) = facing_goblin(1);
    state
        .commands_mut()
        .push_back(Die { entity: goblin }.into());
    state.run(Die { entity: goblin }.into());
    assert!(!state.world().contains(goblin));
    assert_eq!(
        state.log.recent(2).collect::<Vec<_>>(),
        ["The goblin dies.", "Seed: 1"]
    );
}

#[test]
fn the_player_dies_once_and_is_kept() {
    let mut state = bare_state();
    let player = state.player();
    for _ in 0..2 {
        state
            .commands_mut()
            .push_back(Die { entity: player }.into());
    }
    apply_commands(&mut state);
    assert!(state.game_over);
    assert!(
        state
            .world()
            .satisfies::<(&Dead, &Position)>(state.player())
    );
    assert_eq!(
        state.log.recent(2).collect::<Vec<_>>(),
        ["You die.", "Seed: 1"]
    );
}

#[test]
fn a_second_death_in_one_drain_logs_once() {
    let mut state = bare_state();
    let goblin = thing("goblin").health(5).at(3, 3).make(&mut state);
    for _ in 0..2 {
        state
            .commands_mut()
            .push_back(Die { entity: goblin }.into());
    }
    apply_commands(&mut state);
    let deaths = state
        .log
        .recent(10)
        .filter(|line| line.contains("dies"))
        .count();
    assert_eq!(deaths, 1);
    assert!(!state.world().contains(goblin));
    assert!(state.reaping().is_empty());
}

#[test]
fn a_blow_queued_after_a_death_finds_it_dead() {
    let mut state = bare_state();
    let goblin = thing("goblin").health(5).at(3, 3).make(&mut state);
    state
        .commands_mut()
        .push_back(Die { entity: goblin }.into());
    state.commands_mut().push_back(
        Damage {
            target: goblin,
            amount: 3,
            cause: UNSOURCED,
        }
        .into(),
    );
    // The corpse is still in the world while the queue drains.
    bracket::drain(&mut state, crate::assembly::route::ROUTING);
    assert!(state.world().satisfies::<&Dead>(goblin));
    assert_eq!(state.world().get::<&Health>(goblin).unwrap().current, 5);
    assert_eq!(last_log(&state), "The goblin dies.");
    apply_commands(&mut state);
    assert!(!state.world().contains(goblin));
}

#[test]
fn the_player_is_never_reaped() {
    let mut state = bare_state();
    let player = state.player();
    state.run(Die { entity: player }.into());
    assert!(state.reaping().is_empty());
    assert!(state.world().satisfies::<&Dead>(player));
}

#[test]
fn damage_queued_after_the_players_death_does_nothing() {
    let mut state = bare_state();
    let player = state.player();
    state
        .commands_mut()
        .push_back(Die { entity: player }.into());
    state.run(
        Damage {
            target: player,
            amount: 5,
            cause: UNSOURCED,
        }
        .into(),
    );
    assert_eq!(state.world().get::<&Health>(player).unwrap().current, 20);
    assert_eq!(
        state.log.recent(2).collect::<Vec<_>>(),
        ["You die.", "Seed: 1"]
    );
}

#[derive(Debug, Clone, Copy)]
struct Seen;

#[test]
fn a_bumps_strike_is_caused_by_its_attack() {
    let (mut state, goblin, _) = facing_goblin(4);
    let player = state.player();
    state.world_mut().insert_one(player, Seen).unwrap();
    let causes = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = std::rc::Rc::clone(&causes);
    state.events_mut().on::<crate::action::Done<Strike>, Seen>(
        crate::prio::TEST_WATCH,
        crate::event::Side::Actor,
        move |ctx, _, ev| {
            let cause = ctx.during.and_then(|action| action.cause);
            log.borrow_mut().push(
                cause
                    .and_then(|cause| ctx.turn.action(cause))
                    .map(|a| a.verb),
            );
            std::ops::ControlFlow::Continue(ev)
        },
    );

    state.run(
        Attack {
            attacker: player,
            target: goblin,
        }
        .into(),
    );

    assert_eq!(*causes.borrow(), [Some(crate::action::VerbId("Attack"))]);
}

#[test]
fn an_attack_from_the_dead_player_does_nothing() {
    let (mut state, goblin, _) = facing_goblin(4);
    let player = state.player();
    state.run(Die { entity: player }.into());
    let (log, combat) = (state.log.clone(), state.rngs.combat.clone());

    state.run(
        Attack {
            attacker: player,
            target: goblin,
        }
        .into(),
    );
    assert_eq!(state.world().get::<&Health>(goblin).unwrap().current, 8);
    assert_eq!(state.log, log);
    assert_eq!(state.rngs.combat, combat, "no damage was rolled");
    assert!(state.commands().is_empty());
}

#[test]
fn exceeding_the_command_cap_logs_an_error_and_empties_the_queue() {
    let mut state = bare_state();
    for _ in 0..MAX_COMMANDS_PER_STEP + 5 {
        state.commands_mut().push_back(
            Die {
                entity: Entity::DANGLING,
            }
            .into(),
        );
    }
    apply_commands(&mut state);
    assert!(state.commands().is_empty());
    assert_eq!(
        last_log(&state),
        format!(
            "Error: command limit ({MAX_COMMANDS_PER_STEP}) reached; dropped 5 queued commands (Die)."
        )
    );
}

#[test]
fn the_cap_is_not_hit_at_exactly_the_limit() {
    let mut state = bare_state();
    for _ in 0..MAX_COMMANDS_PER_STEP {
        state.commands_mut().push_back(
            Die {
                entity: Entity::DANGLING,
            }
            .into(),
        );
    }
    apply_commands(&mut state);
    assert_eq!(last_log(&state), "Seed: 1");
}

/// The player at (5, 5) wielding a blade of fixed damage with `shape`.
fn wielder(shape: Option<Strikes>) -> GameState {
    let mut state = bare_state();
    let player = state.player();
    sure_hits(&mut state, player);
    if let Ok(mut pos) = state.world().get::<&mut Position>(player) {
        (pos.x, pos.y) = (5, 5);
    }
    let mut blade = thing("blade")
        .item()
        .weapon(3, 3, crate::entity::Stat::Strength);
    if let Some(shape) = shape {
        blade = blade.with(shape);
    }
    blade.equipped_on(player, 2).make(&mut state);
    state
}

fn foe(state: &mut GameState, at: (i32, i32)) -> Entity {
    thing("goblin")
        .at(at.0, at.1)
        .health(10)
        .hostile()
        .make(state)
}

fn hurt(state: &GameState, who: Entity) -> bool {
    state.part::<Health>(who).unwrap().current < 10
}

fn bump(state: &mut GameState, dir: Dir) {
    let player = state.player();
    state.run(Command::from(Move { actor: player, dir }));
}

#[test]
fn through_strikes_the_one_behind_but_not_two_back() {
    let mut state = wielder(Some(Strikes::Through));
    let (front, behind, far) = (
        foe(&mut state, (6, 5)),
        foe(&mut state, (7, 5)),
        foe(&mut state, (8, 5)),
    );
    bump(&mut state, Dir::E);
    assert!(hurt(&state, front) && hurt(&state, behind) && !hurt(&state, far));
}

#[test]
fn through_does_not_lengthen_the_bump() {
    let mut state = wielder(Some(Strikes::Through));
    let player = state.player();
    let two_away = foe(&mut state, (7, 5));
    state.run(
        Attack {
            attacker: player,
            target: two_away,
        }
        .into(),
    );
    assert!(
        !hurt(&state, two_away),
        "out_of_reach: shape is impact only"
    );
}

#[test]
fn through_spares_allies_and_summons_behind() {
    let mut state = wielder(Some(Strikes::Through));
    let player = state.player();
    foe(&mut state, (6, 5));
    let wolf = thing("wolf")
        .at(7, 5)
        .health(10)
        .summoned_by(player)
        .make(&mut state);
    bump(&mut state, Dir::E);
    assert!(!hurt(&state, wolf));
}

#[test]
fn a_wall_behind_stops_through() {
    let mut state = wielder(Some(Strikes::Through));
    let player = state.player();
    if let Ok(mut pos) = state.world().get::<&mut Position>(player) {
        (pos.x, pos.y) = (2, 1);
    }
    let front = foe(&mut state, (1, 1));
    // A creature inside the wall is out of reach.
    let inside = foe(&mut state, (0, 1));
    bump(&mut state, Dir::W);
    assert!(hurt(&state, front) && !hurt(&state, inside));
}

#[test]
fn arc_strikes_the_two_beside_the_target_only() {
    let mut state = wielder(Some(Strikes::Arc));
    let target = foe(&mut state, (6, 5));
    let (north, south) = (foe(&mut state, (6, 4)), foe(&mut state, (6, 6)));
    let behind = foe(&mut state, (7, 5));
    let beside_me = foe(&mut state, (5, 4));
    bump(&mut state, Dir::E);
    assert!(hurt(&state, target) && hurt(&state, north) && hurt(&state, south));
    assert!(!hurt(&state, behind) && !hurt(&state, beside_me));
}

#[test]
fn arc_on_a_diagonal_bump_strikes_the_two_tiles_both_touch() {
    let mut state = wielder(Some(Strikes::Arc));
    let target = foe(&mut state, (6, 6));
    let (a, b) = (foe(&mut state, (6, 5)), foe(&mut state, (5, 6)));
    let other = foe(&mut state, (7, 6));
    bump(&mut state, Dir::SE);
    assert!(hurt(&state, target) && hurt(&state, a) && hurt(&state, b));
    assert!(!hurt(&state, other));
}

#[test]
fn arc_spares_the_players_own_summon() {
    let mut state = wielder(Some(Strikes::Arc));
    let player = state.player();
    foe(&mut state, (6, 5));
    let wolf = thing("wolf")
        .at(6, 4)
        .health(10)
        .summoned_by(player)
        .make(&mut state);
    bump(&mut state, Dir::E);
    assert!(!hurt(&state, wolf));
}

#[test]
fn a_weapon_without_a_shape_strikes_one() {
    let mut state = wielder(None);
    let (front, behind, side) = (
        foe(&mut state, (6, 5)),
        foe(&mut state, (7, 5)),
        foe(&mut state, (6, 4)),
    );
    bump(&mut state, Dir::E);
    assert!(hurt(&state, front) && !hurt(&state, behind) && !hurt(&state, side));
}

fn at(state: &GameState, who: Entity) -> Option<(i32, i32)> {
    let pos = state.part::<Position>(who)?;
    Some((pos.x, pos.y))
}

#[test]
fn back_knocks_a_hit_target_one_tile() {
    let mut state = wielder(Some(Strikes::Back(1)));
    let target = foe(&mut state, (6, 5));
    bump(&mut state, Dir::E);
    assert!(hurt(&state, target));
    assert_eq!(at(&state, target), Some((7, 5)));
}

#[test]
fn back_moves_only_on_a_full_hit() {
    let mut state = wielder(Some(Strikes::Back(1)));
    let player = state.player();
    let _ = state
        .world_mut()
        .remove_one::<crate::testkit::SureHits>(player);
    // A blade of 6 to 6: a full hit takes 6, a graze less, a miss nothing.
    let blade = equipment::equipped(state.reads(), player)[0].0;
    if let Ok(mut weapon) = state.world().get::<&mut Weapon>(blade) {
        (weapon.min, weapon.max) = (6, 6);
    }
    let target = foe(&mut state, (6, 5));
    let (mut full, mut other) = (0, 0);
    for _ in 0..300 {
        if let Ok(mut health) = state.world().get::<&mut Health>(target) {
            health.current = 1000;
        }
        if let Ok(mut pos) = state.world().get::<&mut Position>(target) {
            (pos.x, pos.y) = (6, 5);
        }
        bump(&mut state, Dir::E);
        let lost = 1000 - state.part::<Health>(target).unwrap().current;
        let moved = at(&state, target) != Some((6, 5));
        assert_eq!(moved, lost == 6, "moved only when it hit in full");
        if moved {
            full += 1;
        } else {
            other += 1;
        }
    }
    assert!(full > 0 && other > 0, "saw hits and non-hits");
}

#[test]
fn back_does_not_shove_the_dead() {
    let mut state = wielder(Some(Strikes::Back(1)));
    let target = thing("goblin")
        .at(6, 5)
        .health(1)
        .hostile()
        .make(&mut state);
    bump(&mut state, Dir::E);
    assert_eq!(at(&state, target).unwrap_or((6, 5)), (6, 5));
}

#[test]
fn back_stops_at_a_wall() {
    let mut state = wielder(Some(Strikes::Back(1)));
    let player = state.player();
    if let Ok(mut pos) = state.world().get::<&mut Position>(player) {
        (pos.x, pos.y) = (2, 1);
    }
    let target = foe(&mut state, (1, 1));
    bump(&mut state, Dir::W);
    assert!(hurt(&state, target));
    assert_eq!(at(&state, target), Some((1, 1)));
}

#[test]
fn back_into_a_chasm_drops_the_target() {
    let mut state = wielder(Some(Strikes::Back(1)));
    state.map.set(7, 5, Tile::Chasm);
    let target = foe(&mut state, (6, 5));
    bump(&mut state, Dir::E);
    assert!(
        state.world().satisfies::<&crate::entity::Dead>(target) || !state.world().contains(target)
    );
    assert!(
        state
            .log
            .recent(8)
            .any(|line| line == "The goblin falls into the chasm.")
    );
}

#[test]
fn a_hostile_wielder_gets_the_shape() {
    let mut state = bare_state();
    let player = state.player();
    if let Ok(mut pos) = state.world().get::<&mut Position>(player) {
        (pos.x, pos.y) = (5, 5);
    }
    let goblin = thing("goblin")
        .at(7, 5)
        .health(10)
        .hostile()
        .make(&mut state);
    sure_hits(&mut state, goblin);
    thing("blade")
        .item()
        .weapon(3, 3, crate::entity::Stat::Strength)
        .with(Strikes::Through)
        .equipped_on(goblin, 2)
        .make(&mut state);
    let wolf = thing("wolf")
        .at(6, 5)
        .health(10)
        .summoned_by(player)
        .make(&mut state);
    state.run(
        Attack {
            attacker: goblin,
            target: wolf,
        }
        .into(),
    );
    assert!(hurt(&state, wolf));
    assert!(
        state.world().get::<&Health>(player).unwrap().current
            < state.world().get::<&Health>(player).unwrap().max
    );
}
