//! Ammunition handling (ADR 0013): which launcher is wielded, nocking an
//! arrow, and the quiver. A nocked arrow is the only thing in its
//! launcher's `Inventory`; a quiver's arrows are its `Inventory`, so both
//! stay inert and are saved and despawned with their holder.

use hecs::{Entity, World};

use crate::entity::{Ammo, AmmoKind, Does, Launcher, Position, Quiver, SpawnSeq};
use crate::equipment::equipped;
use crate::grammar::Subject;
use crate::holding;
use crate::state::{GameState, Reads};

/// The launcher `actor` wields: the one on their lowest-numbered body part.
pub(crate) fn wielded_launcher(reads: Reads<'_>, actor: Entity) -> Option<(Entity, Launcher)> {
    let mut worn = equipped(reads, actor);
    worn.sort_by_key(|&(_, part)| part);
    worn.into_iter()
        .find_map(|(item, _)| Some((item, *reads.part::<Launcher>(item)?)))
}

/// `actor`'s equipped quivers for `kind`, lowest body part first.
fn quivers(reads: Reads<'_>, actor: Entity, kind: AmmoKind) -> Vec<(Entity, Quiver)> {
    let mut worn = equipped(reads, actor);
    worn.sort_by_key(|&(_, part)| part);
    worn.into_iter()
        .filter_map(|(item, _)| Some((item, *reads.part::<Quiver>(item)?)))
        .filter(|&(_, quiver)| quiver.ammo == kind)
        .collect()
}

fn kind_of(reads: Reads<'_>, item: Entity) -> Option<AmmoKind> {
    reads.part::<Ammo>(item).map(|ammo| ammo.0)
}

/// The arrow `launcher` would fire next, and what holds it: the nocked one
/// first, otherwise the first in an equipped quiver.
pub(crate) fn next_arrow(
    reads: Reads<'_>,
    actor: Entity,
    launcher: Entity,
    kind: AmmoKind,
) -> Option<(Entity, Entity)> {
    let nocked = holding::carried(reads, launcher)
        .into_iter()
        .find(|&arrow| kind_of(reads, arrow) == Some(kind));
    if let Some(arrow) = nocked {
        return Some((arrow, launcher));
    }
    quivers(reads, actor, kind)
        .into_iter()
        .find_map(|(quiver, _)| Some((*holding::carried(reads, quiver).first()?, quiver)))
}

/// A loose arrow in the pack that `kind` of launcher can nock, oldest first.
pub(crate) fn loose_ammo(reads: Reads<'_>, actor: Entity, kind: AmmoKind) -> Option<Entity> {
    holding::carried(reads, actor)
        .into_iter()
        .find(|&item| kind_of(reads, item) == Some(kind))
}

/// The nocked arrow of `launcher`, if any.
pub(crate) fn nocked(reads: Reads<'_>, launcher: Entity) -> Option<Entity> {
    holding::carried(reads, launcher).first().copied()
}

/// How many arrows `quiver` holds.
pub(crate) fn stored(reads: Reads<'_>, quiver: Entity) -> usize {
    holding::carried(reads, quiver).len()
}

/// Why `actor` can't nock `arrow`, or the launcher it would go on.
pub(crate) fn check_nock(
    state: &GameState,
    actor: Entity,
    arrow: Entity,
) -> Result<Entity, String> {
    let world = &state.world;
    if !holding::carried(Reads::of(world), actor).contains(&arrow) {
        return Err("You do not have that.".to_string());
    }
    let Some(kind) = kind_of(Reads::of(world), arrow) else {
        return Err("You can't nock that.".to_string());
    };
    let Some((launcher, spec)) = wielded_launcher(Reads::of(world), actor) else {
        return Err("You have nothing to nock it to.".to_string());
    };
    if spec.ammo != kind {
        return Err("That doesn't fit your weapon.".to_string());
    }
    Ok(launcher)
}

/// Applies `Command::Nock`: the arrow goes from the pack onto the launcher;
/// one already nocked goes back to the pack.
pub(crate) fn nock(state: &mut GameState, actor: Entity, arrow: Entity) {
    let Ok(launcher) = check_nock(state, actor, arrow) else {
        return;
    };
    if let Some(old) = nocked(state.reads(), launcher) {
        holding::unstow(&mut state.world, launcher, old);
        holding::stow(&mut state.world, actor, old);
    }
    holding::unstow(&mut state.world, actor, arrow);
    holding::stow(&mut state.world, launcher, arrow);
    let what = Subject::of(state.reads(), arrow);
    let message = Subject::of(state.reads(), actor).sentence("nock", what.noun());
    state.log.push(message);
}

/// An equipped quiver with room for `arrow`.
pub(crate) fn quiver_with_room(reads: Reads<'_>, actor: Entity, arrow: Entity) -> Option<Entity> {
    let kind = kind_of(reads, arrow)?;
    quivers(reads, actor, kind)
        .into_iter()
        .find(|&(quiver, spec)| stored(reads, quiver) < spec.capacity as usize)
        .map(|(quiver, _)| quiver)
}

/// Why `actor` can't put `arrow` in a quiver, or the quiver it would go in.
pub(crate) fn check_quiver(
    state: &GameState,
    actor: Entity,
    arrow: Entity,
) -> Result<Entity, String> {
    let world = &state.world;
    if !holding::carried(Reads::of(world), actor).contains(&arrow) {
        return Err("You do not have that.".to_string());
    }
    if kind_of(Reads::of(world), arrow).is_none() {
        return Err("That doesn't go in a quiver.".to_string());
    }
    quiver_with_room(Reads::of(world), actor, arrow)
        .ok_or_else(|| "You have no quiver with room for that.".to_string())
}

/// Applies `Command::Quiver`: loose ammunition from the pack into the quiver.
pub(crate) fn quiver(state: &mut GameState, actor: Entity, arrow: Entity) {
    let Ok(quiver) = check_quiver(state, actor, arrow) else {
        return;
    };
    holding::unstow(&mut state.world, actor, arrow);
    holding::stow(&mut state.world, quiver, arrow);
    log_quivered(state, actor, arrow);
}

/// Picking up ammunition fills an equipped quiver before the pack (ADR
/// 0013). Returns whether `arrow` went in one.
pub(crate) fn stow_found(state: &mut GameState, actor: Entity, arrow: Entity) -> bool {
    let Some(quiver) = quiver_with_room(state.reads(), actor, arrow) else {
        return false;
    };
    holding::stow(&mut state.world, quiver, arrow);
    log_quivered(state, actor, arrow);
    true
}

fn log_quivered(state: &mut GameState, actor: Entity, arrow: Entity) {
    let you = Subject::of(state.reads(), actor);
    let what = Subject::of(state.reads(), arrow);
    let rest = format!("{} in {} quiver", what.noun(), you.possessive());
    state.log.push(you.sentence("put", &rest));
}

/// Bow dancing's gathering (`Does::Gather`): with every action `actor`
/// takes, arrows lying on or next to its tile go back in its quiver while
/// there is room, at no cost. Oldest arrows first, so it is deterministic.
pub(crate) fn gather(state: &mut GameState, actor: Entity) {
    if !crate::style::has_principle(state.reads(), actor, Does::Gather) {
        return;
    }
    let Some(at) = crate::ranged::position(state, actor) else {
        return;
    };
    let mut near: Vec<(SpawnSeq, Entity)> = state
        .world
        .query::<(Entity, &Ammo, &Position, &SpawnSeq)>()
        .iter()
        .filter(|(_, _, pos, _)| crate::ranged::distance(at, (pos.x, pos.y)) <= 1)
        .map(|(arrow, _, _, seq)| (*seq, arrow))
        .collect();
    near.sort();
    let mut gathered = 0;
    for (_, arrow) in near {
        let Some(quiver) = quiver_with_room(state.reads(), actor, arrow) else {
            continue;
        };
        state.forget::<Position>(arrow);
        holding::stow(&mut state.world, quiver, arrow);
        gathered += 1;
    }
    if gathered > 0 {
        let what = if gathered == 1 {
            "an arrow".to_string()
        } else {
            format!("{gathered} arrows")
        };
        let message = Subject::of(state.reads(), actor).sentence("gather", &what);
        state.log.push(message);
    }
}

/// A launcher leaving `actor`'s hands gives its nocked arrow back to the pack.
pub(crate) fn return_nocked(world: &mut World, actor: Entity, launcher: Entity) {
    for arrow in holding::carried(Reads::of(world), launcher) {
        holding::unstow(world, launcher, arrow);
        holding::stow(world, actor, arrow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::entity::{DamageTypeId, Stat};
    use crate::spawn::Spawn;
    use crate::state::tests::bare_state;
    use crate::testkit::{last_log, thing};

    fn bow(state: &mut GameState) -> Entity {
        thing("bow")
            .item()
            .launcher(8, AmmoKind::Arrow, Stat::Agility)
            .equipped_on(state.player, 3)
            .make(state)
    }

    fn quiver_of(state: &mut GameState, capacity: u32) -> Entity {
        thing("quiver")
            .item()
            .quiver(AmmoKind::Arrow, capacity)
            .equipped_on(state.player, 2)
            .make(state)
    }

    fn arrow() -> Spawn {
        thing("arrow")
            .item()
            .ammo(AmmoKind::Arrow)
            .projectile(1, 1, &[DamageTypeId::PIERCING], 0)
    }

    #[test]
    fn nocking_moves_an_arrow_from_the_pack_to_the_bow() {
        let mut state = bare_state();
        let bow = bow(&mut state);
        let spec = arrow().carried_by(state.player).make(&mut state);
        state.run(Command::from(crate::verbs::Nock {
            actor: state.player,
            arrow: spec,
        }));
        assert_eq!(nocked(state.reads(), bow), Some(spec));
        assert!(holding::carried(state.reads(), state.player).is_empty());
        assert_eq!(last_log(&state), "You nock the arrow.");
    }

    #[test]
    fn nocking_over_a_nocked_arrow_swaps_it_back_to_the_pack() {
        let mut state = bare_state();
        let bow = bow(&mut state);
        let first = arrow().carried_by(state.player).make(&mut state);
        let second = arrow().carried_by(state.player).make(&mut state);
        for arrow in [first, second] {
            state.run(Command::from(crate::verbs::Nock {
                actor: state.player,
                arrow,
            }));
        }
        assert_eq!(nocked(state.reads(), bow), Some(second));
        assert_eq!(holding::carried(state.reads(), state.player), [first]);
    }

    #[test]
    fn only_matching_carried_ammunition_can_be_nocked() {
        let mut state = bare_state();
        bow(&mut state);
        let lump = thing("lump")
            .item()
            .carried_by(state.player)
            .make(&mut state);
        let loose = arrow().at(3, 3).make(&mut state);
        let player = state.player;
        assert_eq!(
            check_nock(&state, player, lump),
            Err("You can't nock that.".to_string())
        );
        assert_eq!(
            check_nock(&state, player, loose),
            Err("You do not have that.".to_string())
        );
    }

    #[test]
    fn there_is_nothing_to_nock_to_without_a_launcher() {
        let mut state = bare_state();
        let spec = arrow().carried_by(state.player).make(&mut state);
        assert_eq!(
            check_nock(&state, state.player, spec),
            Err("You have nothing to nock it to.".to_string())
        );
    }

    #[test]
    fn the_quiver_takes_arrows_up_to_its_capacity() {
        let mut state = bare_state();
        let quiver = quiver_of(&mut state, 2);
        let arrows: Vec<Entity> = (0..3)
            .map(|_| arrow().carried_by(state.player).make(&mut state))
            .collect();
        for &arrow in &arrows {
            state.run(Command::from(crate::verbs::Quiver {
                actor: state.player,
                arrow,
            }));
        }
        assert_eq!(stored(state.reads(), quiver), 2);
        assert_eq!(holding::carried(state.reads(), state.player), [arrows[2]]);
        assert_eq!(
            check_quiver(&state, state.player, arrows[2]),
            Err("You have no quiver with room for that.".to_string())
        );
    }

    #[test]
    fn an_unequipped_quiver_does_not_count() {
        let mut state = bare_state();
        thing("quiver")
            .item()
            .quiver(AmmoKind::Arrow, 5)
            .carried_by(state.player)
            .make(&mut state);
        let loose = arrow().carried_by(state.player).make(&mut state);
        assert_eq!(quiver_with_room(state.reads(), state.player, loose), None);
    }

    #[test]
    fn the_next_arrow_is_the_nocked_one_before_the_quiver() {
        let mut state = bare_state();
        let bow = bow(&mut state);
        let quiver = quiver_of(&mut state, 5);
        let quivered = arrow().make(&mut state);
        holding::stow(&mut state.world, quiver, quivered);
        let player = state.player;
        assert_eq!(
            next_arrow(state.reads(), player, bow, AmmoKind::Arrow),
            Some((quivered, quiver))
        );

        let special = arrow().carried_by(player).make(&mut state);
        state.run(Command::from(crate::verbs::Nock {
            actor: player,
            arrow: special,
        }));
        assert_eq!(
            next_arrow(state.reads(), player, bow, AmmoKind::Arrow),
            Some((special, bow))
        );
    }

    #[test]
    fn a_launcher_leaving_the_hands_returns_its_nocked_arrow() {
        let mut state = bare_state();
        let bow = bow(&mut state);
        let spec = arrow().carried_by(state.player).make(&mut state);
        state.run(Command::from(crate::verbs::Nock {
            actor: state.player,
            arrow: spec,
        }));
        state.run(Command::from(crate::verbs::Unequip {
            actor: state.player,
            item: bow,
        }));
        assert_eq!(nocked(state.reads(), bow), None);
        assert!(holding::carried(state.reads(), state.player).contains(&spec));
    }
    #[test]
    fn picked_up_arrows_go_into_an_equipped_quiver_until_it_is_full() {
        let mut state = bare_state();
        let quiver = quiver_of(&mut state, 1);
        let first = arrow().at(1, 1).make(&mut state);
        let second = arrow().at(1, 1).make(&mut state);
        state.run(Command::from(crate::verbs::PickUp(state.player)));
        assert_eq!(holding::carried(state.reads(), quiver), [first]);
        assert_eq!(holding::carried(state.reads(), state.player), [second]);
        assert!(state.world.get::<&crate::entity::Position>(first).is_err());
        let log: Vec<_> = state.log.recent(2).cloned().collect();
        assert_eq!(
            log,
            [
                "You pick up the arrow.",
                "You put the arrow in your quiver."
            ]
        );
    }

    #[test]
    fn without_a_quiver_picked_up_arrows_go_to_the_pack() {
        let mut state = bare_state();
        let loose = arrow().at(1, 1).make(&mut state);
        state.run(Command::from(crate::verbs::PickUp(state.player)));
        assert_eq!(holding::carried(state.reads(), state.player), [loose]);
    }
}
