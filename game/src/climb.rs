//! The knotted rope (docs/plans/finds.md): an item with `Descends`, used
//! beside a chasm, is used up and its user climbs down to the next floor,
//! arriving where the stairs down arrive (`dive::descend`).

use hecs::Entity;

use crate::Place;
use crate::action::{Action, Asked, How, On, Rules, Verb};
use crate::base::resolve::{Mutate, Resolve};
use crate::cost;
use crate::entity::Position;
use crate::map::Tile;
use crate::opportunity::Provoked;
use crate::reason::{NO_CHASM, NO_FLOOR_BELOW, ReasonId};
use crate::state::GameState;

/// `actor` climbs down a chasm beside them on `item`, a rope they carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClimbDown {
    pub actor: Entity,
    pub item: Entity,
}

/// Why `actor` cannot climb down here: no chasm beside them, or no floor below
/// (the bottom of a dungeon, or camp). One check, shared by the refused input
/// and the bracket's Attempt, so the two agree.
fn refusal(state: &GameState, actor: Entity) -> Option<ReasonId> {
    let reasons = state.blueprints.reasons();
    let beside = state
        .part::<Position>(actor)
        .map(|at| (at.x, at.y))
        .is_some_and(|(x, y)| {
            (-1..=1)
                .any(|dy| (-1..=1).any(|dx| state.map.get(x + dx, y + dy) == Some(&Tile::Chasm)))
        });
    if !beside {
        return Some(reasons.own(NO_CHASM));
    }
    let below = match &state.place {
        Place::Camp => false,
        Place::Floor { dungeon, floor, .. } => state
            .blueprints
            .dungeon(dungeon)
            .is_some_and(|found| !found.is_bottom(*floor)),
    };
    (!below).then(|| reasons.own(NO_FLOOR_BELOW))
}

impl From<ClimbDown> for crate::command::Command {
    fn from(verb: ClimbDown) -> Self {
        crate::command::Command::ClimbDown(verb, None)
    }
}

impl Verb for ClimbDown {
    const NAME: &'static str = "ClimbDown";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn on(&self, _state: &GameState) -> On {
        On::Item(self.item)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.item)]
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        Some(cost::CLIMB)
    }

    fn ask(&self, _state: &GameState) {}

    fn unreachable(&self, state: &GameState, _action: &Action, _ask: &()) -> Option<ReasonId> {
        refusal(state, self.actor)
    }

    /// Going over the edge turns your back: every foe in reach strikes, as it
    /// does at a thrower, and a blow that kills ends the climb.
    fn provokes(&self, _state: &GameState, _ask: &()) -> Option<Provoked> {
        Some(Provoked::Shot)
    }
}

/// `ClimbDown`'s rules: everything but the Do is the verb's own.
pub(crate) struct ClimbDownRules;

impl Rules<ClimbDown> for ClimbDownRules {
    fn on(verb: &ClimbDown, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &ClimbDown, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &ClimbDown, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &ClimbDown, state: &GameState) {
        verb.ask(state);
    }
    fn settle(_verb: &ClimbDown, _state: &GameState, _ask: ()) {}
    fn unreachable(
        verb: &ClimbDown,
        state: &GameState,
        action: &Action,
        ask: &(),
    ) -> Option<ReasonId> {
        verb.unreachable(state, action, ask)
    }
    fn provokes(verb: &ClimbDown, state: &GameState, ask: &()) -> Option<Provoked> {
        verb.provokes(state, ask)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "whole-world floor generation has no Resolve capability yet; isolate the exception here"
    )]
    fn act(verb: ClimbDown, r: &mut Resolve<'_>, _action: &Action, _asked: Asked<()>) {
        // The rope stays on the chasm's rim: it must not cross with the climber.
        r.unstow(verb.actor, verb.item);
        r.drop_with_holdings(verb.item);
        r.beside()
            .log
            .push("You make the rope fast and climb down.");
        // `descend` builds the next floor on `&mut GameState` until slice 12.
        crate::dive::descend(r.state_mut(), verb.actor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::{Descends, Health, Opportunist};
    use crate::input::PlayerAction;
    use crate::state::tests::{bare_state, test_blueprints};
    use crate::testkit::{last_log, see_everything, sure_hits, thing};
    use crate::time::take_turn;
    use crate::view::ItemRef;

    fn rope(state: &mut GameState) -> Entity {
        let player = state.player;
        thing("rope")
            .item()
            .with(Descends)
            .carried_by(player)
            .make(state)
    }

    fn floor(state: &GameState) -> u32 {
        match state.place {
            Place::Floor { floor, .. } => floor,
            Place::Camp => 0,
        }
    }

    /// A real first floor (so there is one below), a chasm east of the player
    /// and a rope in the pack.
    fn beside_a_chasm() -> (GameState, Entity) {
        let mut state = GameState::new(9, test_blueprints()).unwrap();
        let at = *state.part::<Position>(state.player).unwrap();
        state.map.set(at.x + 1, at.y, Tile::Chasm);
        let rope = rope(&mut state);
        (state, rope)
    }

    /// A goblin west of the player that strikes whoever turns from it.
    fn goblin_beside(state: &mut GameState) -> Entity {
        let at = *state.part::<Position>(state.player).unwrap();
        state.map.set(at.x - 1, at.y, Tile::Floor);
        let goblin = thing("goblin")
            .health(100)
            .melee(1, 1)
            .hostile()
            .at(at.x - 1, at.y)
            .make(state);
        state.give(goblin, Opportunist);
        sure_hits(state, goblin);
        see_everything(state);
        goblin
    }

    fn blows(state: &GameState) -> usize {
        state
            .log
            .recent(usize::MAX)
            .filter(|line| line.contains("as you"))
            .count()
    }

    fn words(state: &GameState, reason: &str) -> String {
        let reasons = state.blueprints.reasons();
        reasons.words(reasons.own(reason), "", "")
    }

    fn use_it(state: &mut GameState, item: Entity) {
        let item = ItemRef::of(state.reads(), item).unwrap();
        take_turn(state, PlayerAction::Use(item));
    }

    #[test]
    fn the_rope_climbs_down_to_the_next_floor_and_stays_behind() {
        let (mut state, rope) = beside_a_chasm();
        assert_eq!(floor(&state), 1);
        use_it(&mut state, rope);
        assert_eq!(floor(&state), 2);
        assert!(state.entity(rope).is_none(), "the rope is used up");
        assert!(
            state
                .log
                .recent(20)
                .any(|line| line == "You make the rope fast and climb down.")
        );
    }

    #[test]
    fn away_from_a_chasm_the_rope_is_refused_and_costs_nothing() {
        let mut state = bare_state();
        let rope = rope(&mut state);
        let before = state.now;
        use_it(&mut state, rope);
        assert_eq!(state.now, before);
        assert!(state.entity(rope).is_some());
        assert_eq!(last_log(&state), words(&state, NO_CHASM));
    }

    #[test]
    fn on_the_bottom_there_is_no_floor_below() {
        let (mut state, rope) = beside_a_chasm();
        let bottom = match &state.place {
            Place::Floor { dungeon, .. } => state.blueprints.dungeon(dungeon).unwrap().floors,
            Place::Camp => unreachable!(),
        };
        if let Place::Floor { floor, .. } = &mut state.place {
            *floor = bottom;
        }
        let before = state.now;
        use_it(&mut state, rope);
        assert_eq!(state.now, before);
        assert_eq!(floor(&state), bottom);
        assert_eq!(last_log(&state), words(&state, NO_FLOOR_BELOW));
    }

    #[test]
    fn only_a_thing_that_descends_is_used() {
        let (mut state, _) = beside_a_chasm();
        let player = state.player;
        let stick = thing("stick").item().carried_by(player).make(&mut state);
        use_it(&mut state, stick);
        assert_eq!(floor(&state), 1);
        assert_eq!(last_log(&state), "You can't use that.");
    }

    #[test]
    fn a_foe_beside_the_climber_strikes_first() {
        let (mut state, rope) = beside_a_chasm();
        goblin_beside(&mut state);
        let player = state.player;
        let health = state.part::<Health>(player).unwrap().current;
        state.run(
            ClimbDown {
                actor: player,
                item: rope,
            }
            .into(),
        );
        assert_eq!(blows(&state), 1);
        assert!(state.part::<Health>(player).unwrap().current < health);
        assert_eq!(floor(&state), 2, "the blow does not stop the climb");
    }

    #[test]
    fn a_blow_that_kills_interrupts_the_climb() {
        let (mut state, rope) = beside_a_chasm();
        goblin_beside(&mut state);
        let player = state.player;
        state.parts::<&mut Health>(player).unwrap().current = 1;
        state.run(
            ClimbDown {
                actor: player,
                item: rope,
            }
            .into(),
        );
        assert_eq!(blows(&state), 1);
        assert_eq!(floor(&state), 1, "the dead climb nowhere");
        assert!(state.entity(rope).is_some(), "the rope is not used");
    }
}
