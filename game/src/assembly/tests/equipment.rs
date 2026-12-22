use crate::assembly::tests::command::BLOW;
use crate::base::blow::Dice;
use crate::base::command::Command;
use crate::base::components::{Melee, Natural, Stat};
use crate::base::damage_type::{DamageTypeId, DamageTypes};
use crate::base::entity::{Body, BodyPart, Equippable, EquippedOn, PartKind, Weapon};
use crate::base::equipment::*;
use crate::base::grammar::{Subject, capitalize};
use crate::base::resolve::{Mutate, Resolve};
use crate::base::state::{GameState, Reads};
use crate::base::turn::rules_with_act;
use crate::base::verbs::{Equip, Unequip};
use crate::damage::Damage;
use crate::entity::{Armor, Health};
use crate::holding;
use crate::input::PlayerAction;
use crate::spawn::Spawn;
use crate::testkit::bare_state;
use crate::testkit::{last_log, thing};
use crate::time::take_turn;
use crate::view::{ItemRef, equipment_view, inventory_view};
use hecs::Entity;

/// An item of `kind` in the player's pack.
fn carry(state: &mut GameState, name: &str, kind: Option<PartKind>) -> Entity {
    let item = thing(name).item().carried_by(state.player);
    match kind {
        Some(part) => item.fits(part),
        None => item,
    }
    .make(state)
}

fn equip_cmd(state: &mut GameState, item: Entity, part: Option<u32>) {
    state.run(Command::from(crate::verbs::Equip {
        actor: state.player,
        item,
        part,
    }));
}

fn part_items(state: &GameState) -> Vec<(String, Option<String>)> {
    equipment_view(state)
        .into_iter()
        .map(|part| (part.name, part.item.map(|item| item.name)))
        .collect()
}

#[test]
fn equipping_fills_the_first_free_part_that_fits() {
    let mut state = bare_state();
    let first = carry(&mut state, "knife", Some(PartKind::Hand));
    let second = carry(&mut state, "dagger", Some(PartKind::Hand));

    equip_cmd(&mut state, first, None);
    assert_eq!(last_log(&state), "You equip the knife on your right hand.");
    equip_cmd(&mut state, second, None);
    assert_eq!(last_log(&state), "You equip the dagger on your left hand.");

    assert!(inventory_view(&state).is_empty());
    assert_eq!(
        part_items(&state),
        [
            ("head".to_string(), None),
            ("body".to_string(), None),
            ("right hand".to_string(), Some("knife".to_string())),
            ("left hand".to_string(), Some("dagger".to_string())),
        ]
    );
}

#[test]
fn equipping_onto_a_taken_part_swaps_the_old_item_out() {
    let mut state = bare_state();
    let knife = carry(&mut state, "knife", Some(PartKind::Hand));
    let dagger = carry(&mut state, "dagger", Some(PartKind::Hand));
    equip_cmd(&mut state, knife, Some(2));
    equip_cmd(&mut state, dagger, Some(2));

    let log: Vec<&String> = state.log.recent(2).collect();
    assert_eq!(
        log,
        [
            "You equip the dagger on your right hand.",
            "You unequip the knife."
        ]
    );
    assert_eq!(equipped(state.reads(), state.player), [(dagger, 2)]);
    assert_eq!(
        inventory_view(&state)
            .into_iter()
            .map(|item| item.name)
            .collect::<Vec<_>>(),
        ["knife"]
    );
}

#[test]
fn equipping_refuses_what_cannot_go_on() {
    let mut state = bare_state();
    let rock = carry(&mut state, "rock", None);
    let boots = carry(&mut state, "boots", Some(PartKind::Feet));
    let knife = carry(&mut state, "knife", Some(PartKind::Hand));
    let floor = thing("helm").item().make(&mut state);
    let player = state.player;
    let plan = |state: &GameState, item, part| plan_equip(state, player, item, part);

    assert_eq!(
        plan(&state, rock, None),
        Err("The rock cannot be equipped.".to_string())
    );
    assert_eq!(
        plan(&state, boots, None),
        Err("You have no feet to equip the boots on.".to_string())
    );
    assert_eq!(
        plan(&state, knife, Some(0)),
        Err("The knife does not fit there.".to_string())
    );
    assert_eq!(
        plan(&state, knife, Some(99)),
        Err("The knife does not fit there.".to_string())
    );
    assert_eq!(
        plan(&state, floor, None),
        Err("You do not carry that.".to_string())
    );
}

#[test]
fn unequipping_returns_the_item_to_the_pack() {
    let mut state = bare_state();
    let knife = carry(&mut state, "knife", Some(PartKind::Hand));
    equip_cmd(&mut state, knife, None);
    state.run(Command::from(crate::verbs::Unequip {
        actor: state.player,
        item: knife,
    }));

    assert_eq!(last_log(&state), "You unequip the knife.");
    assert!(equipped(state.reads(), state.player).is_empty());
    assert!(!state.entity(knife).is_some_and(|it| it.has::<EquippedOn>()));
    assert_eq!(inventory_view(&state).len(), 1);
    assert_eq!(
        check_unequip(&state, state.player, knife),
        Err("You do not have that equipped.".to_string())
    );
}

#[test]
fn a_refused_equip_takes_no_time_and_a_real_one_takes_a_turn() {
    let mut state = bare_state();
    let rock = carry(&mut state, "rock", None);
    let knife = carry(&mut state, "knife", Some(PartKind::Hand));
    let reference = |item| ItemRef::of(state.reads(), item).unwrap();
    let (rock, knife) = (reference(rock), reference(knife));
    let start = state.now;

    take_turn(
        &mut state,
        PlayerAction::Equip {
            item: rock,
            part: None,
        },
    );
    assert_eq!(state.now, start);
    assert_eq!(last_log(&state), "The rock cannot be equipped.");

    take_turn(
        &mut state,
        PlayerAction::Equip {
            item: knife,
            part: None,
        },
    );
    assert!(state.now > start);
    let equipped_at = state.now;
    take_turn(&mut state, PlayerAction::Unequip(knife));
    assert!(state.now > equipped_at);
    assert_eq!(last_log(&state), "You unequip the knife.");
}

#[test]
fn only_equipped_armor_protects() {
    let mut state = bare_state();
    let armor = carry(&mut state, "mail", Some(PartKind::Body));
    state.give(armor, Armor::uniform(1));
    let hit = |state: &mut GameState| {
        let before = state.part::<Health>(state.player).unwrap().current;
        state.run(
            Damage {
                target: state.player,
                amount: 3,
                cause: BLOW,
            }
            .into(),
        );
        before - state.part::<Health>(state.player).unwrap().current
    };

    assert_eq!(hit(&mut state), 3, "carried armor is inert");
    equip_cmd(&mut state, armor, None);
    assert_eq!(hit(&mut state), 2);
}

#[test]
fn spawned_equipment_sits_on_its_body_part() {
    let mut state = bare_state();
    let goblin = state.spawn(Spawn::blueprint("Goblin")).unwrap();
    let worn = equipped(state.reads(), goblin);
    assert_eq!(worn.len(), 1);
    // Leather armor goes on the body, the test anatomy's second part.
    assert_eq!(worn[0].1, 1);
}
