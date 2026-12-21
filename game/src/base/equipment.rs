//! Equipping items on body parts (Qud-style anatomy). An equipped item is
//! in its owner's `Attachments` with `EquippedOn(part)`, so its parts take
//! part in the owner's events; a carried one is in `Inventory` and inert.

use hecs::Entity;

use crate::base::combat::Dice;
use crate::base::components::{Melee, Natural, Stat};
use crate::base::damage_type::{DamageTypeId, DamageTypes};
use crate::base::entity::{Body, BodyPart, Equippable, EquippedOn, PartKind, Weapon};
use crate::base::grammar::{Subject, capitalize};
use crate::base::resolve::{Mutate, Resolve};
use crate::base::state::{GameState, Reads};
use crate::base::turn::rules_with_act;
use crate::base::verbs::{Equip, Unequip};
use crate::holding;

/// The first part of `kind` not in `occupied`, by index.
pub(crate) fn free_part(body: &[BodyPart], occupied: &[u32], kind: PartKind) -> Option<u32> {
    (0..)
        .zip(body)
        .find(|&(index, part)| part.kind == kind && !occupied.contains(&index))
        .map(|(index, _)| index)
}

/// What `wielder` strikes with in hand, as dice before stats and skills, with
/// the stat it adds: the equipped `Weapon` on the lowest-numbered body part,
/// else natural `Melee` (Strength, blunt unless `Natural` says otherwise);
/// `None` with neither. `unarmed` skips what is wielded. The one answer to
/// "what is in hand": the blow (`combat::blow_strike`) and the style check
/// (`style::following`) both read it, so they never disagree. The named seam
/// the holding-reads plan replaces (`docs/roadmap.md`, Next).
pub(crate) fn wielded(reads: Reads<'_>, wielder: Entity, unarmed: bool) -> Option<(Dice, Stat)> {
    let mut worn = equipped(reads, wielder);
    worn.sort_by_key(|&(_, part)| part);
    let weapon = worn.into_iter().filter(|_| !unarmed).find_map(|(item, _)| {
        let weapon = *reads.part::<Weapon>(item)?;
        Some((
            Dice::new((weapon.min, weapon.max), 0, weapon.types, Some(item)),
            weapon.stat,
        ))
    });
    weapon.or_else(|| {
        let melee = *reads.part::<Melee>(wielder)?;
        let types = reads
            .part::<Natural>(wielder)
            .map_or(DamageTypes::single(DamageTypeId::BLUNT), |natural| {
                natural.0
            });
        Some((
            Dice::new((melee.min, melee.max), 0, types, None),
            Stat::Strength,
        ))
    })
}

/// `owner`'s equipped items with the part each occupies, in `Attachments` order.
pub(crate) fn equipped(reads: Reads<'_>, owner: Entity) -> Vec<(Entity, u32)> {
    holding::attached(reads, owner)
        .into_iter()
        .filter_map(|item| Some((item, reads.part::<EquippedOn>(item)?.0)))
        .collect()
}

/// Where `item` would go if `actor` equipped it (on `part`, or the first
/// free part that fits, else the first that fits), and what it would
/// displace there. `Err` is the message for why it can't.
pub(crate) fn plan_equip(
    state: &GameState,
    actor: Entity,
    item: Entity,
    part: Option<u32>,
) -> Result<(u32, Option<Entity>), String> {
    plan(state.reads(), actor, item, part)
}

fn plan(
    reads: Reads<'_>,
    actor: Entity,
    item: Entity,
    part: Option<u32>,
) -> Result<(u32, Option<Entity>), String> {
    let you = Subject::of(reads, actor);
    let what = Subject::of(reads, item);
    if !holding::carried(reads, actor).contains(&item) {
        return Err(you.sentence("do", "not carry that"));
    }
    let Some(kind) = reads.part::<Equippable>(item).map(|e| e.part) else {
        return Err(format!("{} cannot be equipped.", capitalize(what.noun())));
    };
    let body = reads
        .part::<Body>(actor)
        .map(|b| b.0.clone())
        .unwrap_or_default();
    let worn = equipped(reads, actor);
    let part = match part {
        Some(index) => {
            let fits = body.get(index as usize).is_some_and(|p| p.kind == kind);
            if !fits {
                return Err(format!("{} does not fit there.", capitalize(what.noun())));
            }
            index
        }
        None => {
            let occupied: Vec<u32> = worn.iter().map(|&(_, index)| index).collect();
            let Some(index) =
                free_part(&body, &occupied, kind).or_else(|| free_part(&body, &[], kind))
            else {
                let rest = format!("no {} to equip {} on", kind.noun(), what.noun());
                return Err(you.sentence("have", &rest));
            };
            index
        }
    };
    let displaced = worn.iter().find(|&&(_, at)| at == part).map(|&(e, _)| e);
    Ok((part, displaced))
}

/// Tells the player, once, when a change of grip left a followed style unmet
/// that `before` (from `style::unmet_followed`) had met.
fn warn_unmet(r: &mut Resolve<'_>, actor: Entity, before: &[Entity]) {
    if actor == r.state().player
        && crate::base::style::unmet_followed(r.state(), actor)
            .iter()
            .any(|style| !before.contains(style))
    {
        let fresh = crate::base::hint::fresh(r.state(), crate::base::hint::Trigger::StyleUnmet);
        let beside = r.beside();
        crate::base::hint::keep(beside.log, beside.kept, fresh);
    }
}

/// What `wear` changed: the body part the item went on and the item it pushed off it.
pub(crate) struct Worn {
    pub part: u32,
    pub displaced: Option<Entity>,
}

/// Moves `item` from `actor`'s pack onto a body part (`part`, or the first that fits), the old
/// one there back to the pack. Tells nothing: `EquipRules` does, and building calls this.
/// `Err` is the message for why it can't.
pub(crate) fn wear(
    m: &mut impl Mutate,
    actor: Entity,
    item: Entity,
    part: Option<u32>,
) -> Result<Worn, String> {
    let (part, displaced) = plan(m.reads(), actor, item, part)?;
    if let Some(old) = displaced {
        // Not a verb's own take-off: the hint judges the grip after the swap, not between its halves.
        let _ = take_off(m, actor, old);
    }
    m.unstow(actor, item);
    m.put_on(actor, item, part);
    Ok(Worn { part, displaced })
}

/// `Err` is the message for why `actor` can't unequip `item`.
pub(crate) fn check_unequip(state: &GameState, actor: Entity, item: Entity) -> Result<(), String> {
    check_off(state.reads(), actor, item)
}

fn check_off(reads: Reads<'_>, actor: Entity, item: Entity) -> Result<(), String> {
    if equipped(reads, actor).iter().any(|&(e, _)| e == item) {
        return Ok(());
    }
    let you = Subject::of(reads, actor);
    Err(you.sentence("do", "not have that equipped"))
}

/// Moves an equipped `item` back to `actor`'s pack, a launcher's nocked arrow with it. Tells
/// nothing: `UnequipRules` does, and setup calls this.
pub(crate) fn take_off(m: &mut impl Mutate, actor: Entity, item: Entity) -> Result<(), String> {
    check_off(m.reads(), actor, item)?;
    m.take_off(actor, item);
    m.stow(actor, item);
    return_nocked(m, actor, item);
    Ok(())
}

fn tell_unequipped(r: &mut Resolve<'_>, actor: Entity, item: Entity) {
    let you = Subject::of(r.reads(), actor);
    let what = Subject::of(r.reads(), item);
    r.beside().log.push(you.sentence("unequip", what.noun()));
}

rules_with_act!(EquipRules for Equip, |v, r, _action| {
    let before = crate::base::style::unmet_followed(r.state(), v.actor);
    let worn = match wear(r, v.actor, v.item, v.part) {
        Ok(worn) => worn,
        Err(message) => {
            r.beside().log.push(message);
            return;
        }
    };
    if let Some(old) = worn.displaced {
        tell_unequipped(r, v.actor, old);
    }
    let part_name = r
        .reads()
        .part::<Body>(v.actor)
        .and_then(|body| body.0.get(worn.part as usize).map(|p| p.name.clone()))
        .unwrap_or_default();
    let you = Subject::of(r.reads(), v.actor);
    let what = Subject::of(r.reads(), v.item);
    let rest = format!("{} on {} {part_name}", what.noun(), you.possessive());
    r.beside().log.push(you.sentence("equip", &rest));
    warn_unmet(r, v.actor, &before);
});

rules_with_act!(UnequipRules for Unequip, |v, r, _action| {
    let before = crate::base::style::unmet_followed(r.state(), v.actor);
    match take_off(r, v.actor, v.item) {
        Ok(()) => tell_unequipped(r, v.actor, v.item),
        Err(message) => r.beside().log.push(message),
    }
    warn_unmet(r, v.actor, &before);
});

/// A launcher leaving `actor`'s hands gives its nocked arrow back to the pack.
pub(crate) fn return_nocked(m: &mut impl Mutate, actor: Entity, launcher: Entity) {
    for arrow in holding::carried(m.reads(), launcher) {
        m.unstow(launcher, arrow);
        m.stow(actor, arrow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::command::Command;
    use crate::base::command::tests::BLOW;
    use crate::base::state::tests::bare_state;
    use crate::damage::Damage;
    use crate::entity::{Armor, Health};
    use crate::input::PlayerAction;
    use crate::spawn::Spawn;
    use crate::testkit::{last_log, thing};
    use crate::time::take_turn;
    use crate::view::{ItemRef, equipment_view, inventory_view};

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
}
