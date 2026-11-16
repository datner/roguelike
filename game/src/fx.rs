//! Effects (ADR 0022): what just happened, for a frontend to animate: missiles in flight, damage dealt, misses and the like, deaths. The world has already moved on by the time they are read; nothing in the simulation reads them and they are never saved.

use hecs::Entity;

use crate::cell::Cell;
use crate::entity::{Health, Position, SpawnSeq};
use crate::ranged::Trail;
use crate::state::GameState;

/// One thing worth showing, in the order it happened. Positions are world
/// tiles, read when it happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fx {
    Flight(Trail),
    /// `amount` got through; `blocked` was stopped by armor.
    Damage {
        at: (i32, i32),
        amount: i32,
        blocked: i32,
        to_player: bool,
    },
    Outcome {
        at: (i32, i32),
        kind: Outcome,
    },
    /// A creature that changed tile, for a frontend to slide: `who` is its
    /// `SpawnSeq`, so one creature can be followed across effects. Seen when
    /// either end is.
    Move {
        who: SpawnSeq,
        from: (i32, i32),
        to: (i32, i32),
        how: Moved,
    },
    /// A melee blow's contact: `from` the striker's tile `at` the struck's.
    /// Pushed where the blow resolves (a miss at once, a hit with its damage),
    /// before the `Damage` or `Outcome` it goes with. `who` struck and `whom`
    /// was struck, as `SpawnSeq`s, so a frontend can lean the one and recoil
    /// the other after the moves that brought them there.
    Strike {
        who: SpawnSeq,
        whom: SpawnSeq,
        from: (i32, i32),
        at: (i32, i32),
        weight: Weight,
    },
    /// `glyph` is what died, as it was drawn; `from` is the tile the killing
    /// blow came from, `None` when nothing struck it (bleeding, a fall).
    Death {
        who: SpawnSeq,
        at: (i32, i32),
        glyph: Cell,
        from: Option<(i32, i32)>,
    },
}

/// How a creature came to change tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    Step,
    Shoved,
    Leapt,
}

/// How hard a blow landed: a fact about the blow, which a frontend shows as
/// held frames and recoil and `sound` will hear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    Light,
    Solid,
    Heavy,
}

/// Under this share of the struck's full health a blow is `Light`.
const LIGHT_BELOW_PCT: i32 = 15;
/// From this share it is `Heavy`.
const HEAVY_FROM_PCT: i32 = 40;

/// The weight of a blow that dealt `dealt` to something with `health` before
/// it. A graze or a blow armor took everything from is `Light`; one that spent
/// an opening or took `HEAVY_FROM_PCT` of full health is `Heavy`.
pub(crate) fn weigh(dealt: i32, health: Health, graze: bool, opened: bool) -> Weight {
    let max = health.max.max(1);
    let share = |pct: i32| i64::from(dealt) * 100 >= i64::from(pct) * i64::from(max);
    if graze || dealt <= 0 {
        Weight::Light
    } else if opened || share(HEAVY_FROM_PCT) {
        Weight::Heavy
    } else if share(LIGHT_BELOW_PCT) {
        Weight::Solid
    } else {
        Weight::Light
    }
}

/// A blow that did no damage, or only some.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Miss,
    Graze,
    Dodge,
    Deflect,
    /// Armor took all of it.
    Absorbed,
}

/// The effects since the last call, oldest first.
pub fn take_fx(state: &mut GameState) -> Vec<Fx> {
    std::mem::take(&mut state.fx)
}

/// Records an effect at `entity`'s tile, if the player sees it: the
/// effects show no more than the log and the map do.
pub(crate) fn at(state: &mut GameState, entity: Entity, fx: impl FnOnce((i32, i32)) -> Fx) {
    let Ok(at) = state
        .world
        .get::<&Position>(entity)
        .map(|position| (position.x, position.y))
    else {
        return;
    };
    if state.visible.get(at.0, at.1) == Some(&true) {
        state.fx.push(fx(at));
    }
}

/// Whether the player sees `tile`.
fn seen(state: &GameState, tile: (i32, i32)) -> bool {
    state.visible.get(tile.0, tile.1) == Some(&true)
}

/// Records that `entity` went `from` its tile `to` another, if the player sees
/// either. Called by `command::relocate`, the one place a creature's tile is
/// written during play.
pub(crate) fn moved(
    state: &mut GameState,
    entity: Entity,
    from: (i32, i32),
    to: (i32, i32),
    how: Moved,
) {
    if from == to || !(seen(state, from) || seen(state, to)) {
        return;
    }
    if let Ok(who) = state.world.get::<&SpawnSeq>(entity).map(|who| *who) {
        state.fx.push(Fx::Move { who, from, to, how });
    }
}

/// Records the contact of `attacker`'s blow on `target`, if the player sees
/// either tile.
pub(crate) fn strike(state: &mut GameState, attacker: Entity, target: Entity, weight: Weight) {
    let (Some(from), Some(at)) = (
        crate::ranged::position(state, attacker),
        crate::ranged::position(state, target),
    ) else {
        return;
    };
    let seq = |entity| state.world.get::<&SpawnSeq>(entity).ok().map(|who| *who);
    let (Some(who), Some(whom)) = (seq(attacker), seq(target)) else {
        return;
    };
    if seen(state, from) || seen(state, at) {
        state.fx.push(Fx::Strike {
            who,
            whom,
            from,
            at,
            weight,
        });
    }
}

/// The player's `SpawnSeq`: which effects are the player's own, so a frontend
/// can play the player's blows before the creatures'.
pub fn player(state: &GameState) -> Option<SpawnSeq> {
    state
        .world
        .get::<&SpawnSeq>(state.player)
        .ok()
        .map(|who| *who)
}

/// Records `entity`'s death where it stood, with what it looked like and the
/// tile of the blow that killed it (the last `Strike` on that tile).
pub(crate) fn died(state: &mut GameState, entity: Entity) {
    let Some(glyph) = crate::state::glyph_of(state, entity) else {
        return;
    };
    let Some(at) = crate::ranged::position(state, entity) else {
        return;
    };
    let Ok(who) = state.world.get::<&SpawnSeq>(entity).map(|who| *who) else {
        return;
    };
    if !seen(state, at) {
        return;
    }
    let from = state.fx.iter().rev().find_map(|fx| match fx {
        Fx::Strike {
            from, at: struck, ..
        } if *struck == at => Some(*from),
        _ => None,
    });
    state.fx.push(Fx::Death {
        who,
        at,
        glyph,
        from,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::input::Dir;
    use crate::state::tests::bare_state;
    use crate::testkit::thing;

    #[test]
    fn effects_are_taken_once_and_only_where_the_player_sees() {
        let mut state = bare_state();
        let seen = thing("seen").at(2, 1).make(&mut state);
        let unseen = thing("unseen").at(3, 1).make(&mut state);
        state.visible.set(2, 1, true);
        state.visible.set(3, 1, false);
        let hit = |at| Fx::Outcome {
            at,
            kind: Outcome::Miss,
        };
        at(&mut state, seen, hit);
        at(&mut state, unseen, hit);
        assert_eq!(take_fx(&mut state), [hit((2, 1))]);
        assert!(take_fx(&mut state).is_empty());
    }

    fn health(current: i32, max: i32) -> Health {
        Health { current, max }
    }

    #[test]
    fn a_blow_is_light_under_fifteen_percent_of_full_health_and_heavy_from_forty() {
        // Full health is the struck's maximum, so a wounded one changes nothing.
        let at_full = |dealt| weigh(dealt, health(100, 100), false, false);
        assert_eq!(at_full(14), Weight::Light);
        assert_eq!(at_full(15), Weight::Solid);
        assert_eq!(at_full(39), Weight::Solid);
        assert_eq!(at_full(40), Weight::Heavy);
        let wounded = |dealt| weigh(dealt, health(30, 100), false, false);
        assert_eq!(wounded(14), Weight::Light, "the same blow, a wounded foe");
        assert_eq!(wounded(39), Weight::Solid);
    }

    #[test]
    fn a_graze_or_a_blocked_blow_is_light_however_much_it_carried() {
        assert_eq!(weigh(90, health(100, 100), true, false), Weight::Light);
        assert_eq!(weigh(0, health(100, 100), false, false), Weight::Light);
    }

    #[test]
    fn a_spent_opening_is_heavy() {
        assert_eq!(weigh(5, health(100, 100), false, true), Weight::Heavy);
        assert_eq!(weigh(5, health(100, 100), false, false), Weight::Light);
    }

    #[test]
    fn a_step_is_one_move_with_its_ends_and_an_unseen_one_is_nothing() {
        let mut state = bare_state();
        let player = state.player;
        let who = *state.world.get::<&SpawnSeq>(player).unwrap();
        state.visible.set(1, 1, true);
        state.run(Command::TryMove(player, Dir::E));
        assert_eq!(
            take_fx(&mut state),
            [Fx::Move {
                who,
                from: (1, 1),
                to: (2, 1),
                how: Moved::Step
            }]
        );
        // Neither end in view: the stream says nothing.
        for x in 1..5 {
            state.visible.set(x, 1, false);
        }
        state.run(Command::TryMove(player, Dir::E));
        assert!(take_fx(&mut state).is_empty());
        // Into view from out of it is seen.
        state.visible.set(4, 1, true);
        state.run(Command::TryMove(player, Dir::E));
        assert_eq!(take_fx(&mut state).len(), 1, "the tile it went to is seen");
    }

    #[test]
    fn the_stream_draws_no_randomness() {
        // The same fight with the whole room in view and with none of it.
        let fight = |seen: bool| {
            let mut state = bare_state();
            let player = state.player;
            thing("goblin")
                .at(2, 1)
                .health(500)
                .hostile()
                .make(&mut state);
            for x in 0..6 {
                state.visible.set(x, 1, seen);
            }
            for _ in 0..4 {
                state.run(Command::TryMove(player, Dir::E));
            }
            (state.rngs.clone(), take_fx(&mut state).len())
        };
        let (watched, shown) = fight(true);
        let (unwatched, hidden) = fight(false);
        assert_eq!(watched, unwatched);
        assert!(shown > 0 && hidden == 0);
    }
}
