//! Holds (docs/plans/lineage-first.md): a consumable fixed on the way-landing its
//! character stands on, so that character may start later dives there. The hold stays
//! on the tile as a sign, spent. What is kept lives on the character (`Kept.held`) and
//! is never written into the `Record`: a hold dies with its character.

use hecs::Entity;

use crate::Place;
use crate::base::resolve::{Mutate, Resolve};
use crate::entity::{Hold, Position};
use crate::map::Tile;
use crate::state::GameState;

/// Why `actor` cannot fix `item` here, in words: not a hold, not on a way-landing's stairs up,
/// or a dungeon with no hold. One check, shared by the refused input and nothing else.
pub(crate) fn refusal(state: &GameState, actor: Entity, item: Entity) -> Option<&'static str> {
    if !state.entity(item).is_some_and(|e| e.has::<Hold>()) {
        return Some("That is no hold.");
    }
    let Place::Floor { dungeon, floor, .. } = &state.place else {
        return Some("A hold is fixed on a way-landing below.");
    };
    let Some(found) = crate::dungeon::dungeon(&state.blueprints, dungeon) else {
        return Some("A hold is fixed on a way-landing below.");
    };
    let at = state.part::<Position>(actor)?;
    let on_stairs = state.board.terrain.get(at.x, at.y) == Some(&Tile::StairsUp);
    if !on_stairs || !found.is_landing(*floor) || found.is_bottom(*floor) {
        return Some("A hold is fixed on a way-landing, at the stairs up.");
    }
    if found.hold.is_none() {
        return Some("Nothing here takes a hold.");
    }
    None
}

/// `Fix` applier: records the landing on the character, lays the hold down on the tile and
/// spends it (it keeps its look, loses `Hold`, so it is a sign and no start).
pub(crate) fn fix(r: &mut Resolve<'_>, actor: Entity, item: Entity) {
    if actor != r.state().player() || refusal(r.state(), actor, item).is_some() {
        return;
    }
    let Place::Floor { dungeon, floor, .. } = &r.state().place else {
        return;
    };
    let landing = (dungeon.clone(), *floor);
    let Some(at) = r.state().part::<Position>(actor).map(|at| *at) else {
        return;
    };
    r.unstow(actor, item);
    r.place(item, (at.x, at.y));
    r.give(item, crate::entity::Found);
    r.give(item, crate::entity::Left);
    r.forget::<Hold>(item);
    r.beside().log.push(format!(
        "You fix the hold here. You may start later dives from floor {}.",
        landing.1
    ));
    r.beside().kept.held.insert(landing);
}

/// The floors a dive into `dungeon` may start on for this character: floor 1, then each
/// landing held there, in order.
pub fn starts(state: &GameState, dungeon: &str) -> Vec<u32> {
    let mut floors = vec![1];
    floors.extend(
        state
            .kept()
            .held
            .iter()
            .filter(|(held, _)| held == dungeon)
            .map(|(_, floor)| *floor),
    );
    floors.sort_unstable();
    floors.dedup();
    floors
}

/// The dungeon the character stands at the entrance of, at camp, if any.
pub fn entrance(state: &GameState) -> Option<String> {
    if state.place != Place::Camp {
        return None;
    }
    let at = state.part::<Position>(state.player())?;
    crate::camp::camp(&state.blueprints)?
        .entrance_at((at.x, at.y))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::PlayerAction;
    use crate::state::GameState;
    use crate::testkit::Kit;
    use crate::testkit::{blueprints, last_log, thing, to_stairs_up};
    use crate::time::take_turn;
    use crate::view::ItemRef;

    fn state() -> GameState {
        crate::start::new(7, blueprints()).unwrap()
    }

    fn to_caves_entrance(state: &mut GameState) {
        let (x, y) = crate::camp::camp(&state.blueprints)
            .unwrap()
            .entrances
            .iter()
            .find(|(_, d)| *d == "Caves")
            .unwrap()
            .0;
        let player = state.player();
        state.stand(player, (x, y));
    }

    /// A character on the first way-landing of the Caves, carrying one hold.
    fn on_a_landing() -> (GameState, Entity) {
        let mut state = state();
        to_caves_entrance(&mut state);
        take_turn(&mut state, PlayerAction::Descend);
        take_turn(&mut state, PlayerAction::Start(1));
        crate::dive::go(&mut state, "Caves".into(), "Stillness".into(), 1, 3);
        to_stairs_up(&mut state);
        let hold = thing("piton")
            .item()
            .with(Hold)
            .carried_by(state.player())
            .make(&mut state);
        (state, hold)
    }

    fn use_item(state: &mut GameState, hold: Entity) {
        let item = ItemRef::of(state.reads(), hold).unwrap();
        take_turn(state, PlayerAction::Use(item));
    }

    #[test]
    fn starts_are_floor_one_and_each_held_landing_there() {
        let mut state = state();
        assert_eq!(starts(&state, "Caves"), vec![1]);
        state.kept_mut().held.insert(("Caves".into(), 6));
        state.kept_mut().held.insert(("Caves".into(), 3));
        state.kept_mut().held.insert(("Castle".into(), 2));
        assert_eq!(starts(&state, "Caves"), vec![1, 3, 6]);
    }

    #[test]
    fn a_hold_fixes_the_landing_and_stays_on_the_tile_as_a_sign() {
        let (mut state, hold) = on_a_landing();
        use_item(&mut state, hold);
        assert!(state.kept().held.contains(&("Caves".to_string(), 3)));
        assert!(state.entity(hold).is_some(), "the sign stays");
        assert!(
            !state.entity(hold).unwrap().has::<Hold>(),
            "spent: it is no hold"
        );
        let at = *state.part::<Position>(state.player()).unwrap();
        let there = *state.part::<Position>(hold).unwrap();
        assert_eq!((at.x, at.y), (there.x, there.y), "left on the tile");
    }

    #[test]
    fn a_hold_is_refused_off_a_landing() {
        let (mut state, hold) = on_a_landing();
        // One step off the stairs up.
        let at = *state.part::<Position>(state.player()).unwrap();
        state.give(
            state.player(),
            Position {
                x: at.x + 1,
                y: at.y,
            },
        );
        let before = state.now;
        use_item(&mut state, hold);
        assert!(state.kept().held.is_empty());
        assert!(state.entity(hold).unwrap().has::<Hold>(), "kept, unspent");
        assert_eq!(state.now, before, "no turn passed");
        assert!(
            last_log(&state).contains("way-landing"),
            "{}",
            last_log(&state)
        );
    }

    #[test]
    fn a_dive_may_start_on_a_held_landing_and_on_no_other() {
        let (mut state, hold) = on_a_landing();
        use_item(&mut state, hold);
        let player = state.player();
        crate::dive::ascend(&mut state, player);
        to_caves_entrance(&mut state);
        take_turn(&mut state, PlayerAction::Start(6));
        assert_eq!(state.place, Place::Camp, "no landing held on 6");
        take_turn(&mut state, PlayerAction::Start(3));
        assert!(matches!(state.place, Place::Floor { floor: 3, .. }));
    }

    #[test]
    fn a_hold_dies_with_its_character() {
        let (mut state, hold) = on_a_landing();
        use_item(&mut state, hold);
        let next = crate::start::new_in_lineage(8, blueprints(), None, &[]).unwrap();
        assert!(next.kept().held.is_empty());
        assert_eq!(starts(&next, "Caves"), vec![1]);
    }
}
