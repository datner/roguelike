//! Effects (ADR 0022): what just happened, for a frontend to animate: missiles in flight, damage dealt, misses and the like, deaths. The world has already moved on by the time they are read; nothing in the simulation reads them and they are never saved.

use hecs::Entity;

use crate::base::resolve::Mutate;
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
    /// A blow, shot or spell reached a creature with `Ripples`, absorbed or
    /// not: a frontend sends a ring out from `at`. Look only.
    Ripple {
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
    /// A blow or a death the player cannot see, within `EARSHOT` of them:
    /// `from` is its tile. Told in the log (`tell_heard`) and heard, never
    /// shown on the map; the only effect pushed for what is out of sight.
    Heard {
        from: (i32, i32),
        kind: Noise,
    },
    /// The player's `skill` (as the log names it, lower case) rose to `level`,
    /// at their tile: a frontend lets the word rise over them. Pushed after
    /// the log line, from `skill::gain`, so use and lessons all show.
    Grew {
        at: (i32, i32),
        skill: String,
        level: u32,
    },
    /// The player had a spark (`spark::bring`) at their tile: a frontend lets
    /// a `*` rise over them. Pushed after the `Growth` line that names it.
    Spark {
        at: (i32, i32),
    },
    /// A thing that lay at `at` is gone (a cache's forfeited find): `glyph` is
    /// how it was drawn, which a frontend fades in its own colour. No `who`:
    /// nothing follows it across effects.
    Vanish {
        at: (i32, i32),
        glyph: Cell,
    },
    /// `who` was made open, or its opening renewed, at `at` (ADR 0036): a
    /// frontend shakes, streaks and lets a `!` rise. Pushed from
    /// `effect::apply_effect`, so every way of making an opening shows.
    Opened {
        who: SpawnSeq,
        at: (i32, i32),
    },
    /// The first sign came into view at `at` (the tile of what was seen), as
    /// its hint fired (`hint::sight`): a frontend points a notice there. Look
    /// only; pushed once per lineage, as the hint is.
    Sign {
        at: (i32, i32),
    },
}

/// How far from the player, in tiles as a step counts them, a blow or a death
/// out of sight is heard. Not content: no rule reads it (a creature's hearing
/// is `Sleeps.hears`).
pub const EARSHOT: i32 = 12;

/// What was heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noise {
    /// A blow, landed or not.
    Blow,
    Death,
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
pub(crate) fn at(on: &mut impl Mutate, entity: Entity, fx: impl FnOnce((i32, i32)) -> Fx) {
    let Some(at) = on
        .reads()
        .part::<Position>(entity)
        .map(|position| (position.x, position.y))
    else {
        return;
    };
    let beside = on.beside();
    if beside.memory.visible.get(at.0, at.1) == Some(&true) {
        beside.fx.push(fx(at));
    }
}

/// Records an effect through an applier's mutation capability.
pub(crate) fn at_resolve(
    r: &mut crate::base::resolve::Resolve<'_>,
    entity: Entity,
    fx: impl FnOnce((i32, i32)) -> Fx,
) {
    at(r, entity, fx)
}

/// Whether the player sees `tile`.
fn seen(state: &GameState, tile: (i32, i32)) -> bool {
    state.memory.visible.get(tile.0, tile.1) == Some(&true)
}

/// Records that `entity` went `from` its tile `to` another, if the player sees
/// either. Called by `command::relocate`, the one place a creature's tile is
/// written during play.
pub(crate) fn moved(
    on: &mut impl crate::base::resolve::Mutate,
    entity: Entity,
    from: (i32, i32),
    to: (i32, i32),
    how: Moved,
) {
    if from == to {
        return;
    }
    let Some(who) = on.reads().part::<SpawnSeq>(entity).map(|who| *who) else {
        return;
    };
    let beside = on.beside();
    if beside.memory.visible.get(from.0, from.1) != Some(&true)
        && beside.memory.visible.get(to.0, to.1) != Some(&true)
    {
        return;
    }
    beside.fx.push(Fx::Move { who, from, to, how });
}

/// Records the contact of `attacker`'s blow on `target`, if the player sees
/// either tile.
#[cfg(test)]
pub(crate) fn strike(state: &mut GameState, attacker: Entity, target: Entity, weight: Weight) {
    let (Some(from), Some(at)) = (
        crate::ranged::position(state, attacker),
        crate::ranged::position(state, target),
    ) else {
        return;
    };
    let seq = |entity| state.part::<SpawnSeq>(entity).map(|who| *who);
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
    } else {
        heard(state, at, Noise::Blow);
    }
}

/// Records a blow's contact through an applier's mutation capability.
pub(crate) fn strike_resolve(
    r: &mut crate::base::resolve::Resolve<'_>,
    attacker: Entity,
    target: Entity,
    weight: Weight,
) {
    let (from, at, who, whom, player) = {
        let reads = r.reads();
        (
            reads.part::<Position>(attacker).map(|p| (p.x, p.y)),
            reads.part::<Position>(target).map(|p| (p.x, p.y)),
            reads.part::<SpawnSeq>(attacker).map(|seq| *seq),
            reads.part::<SpawnSeq>(target).map(|seq| *seq),
            reads.part::<Position>(r.state().player).map(|p| (p.x, p.y)),
        )
    };
    let (Some(from), Some(at), Some(who), Some(whom)) = (from, at, who, whom) else {
        return;
    };
    let beside = r.beside();
    if beside.memory.visible.get(from.0, from.1) == Some(&true)
        || beside.memory.visible.get(at.0, at.1) == Some(&true)
    {
        beside.fx.push(Fx::Strike {
            who,
            whom,
            from,
            at,
            weight,
        });
    } else if let Some(player) = player
        && crate::ranged::distance(player, at) <= EARSHOT
    {
        beside.fx.push(Fx::Heard {
            from: at,
            kind: Noise::Blow,
        });
    }
}

/// Records `kind` at `from`, out of the player's sight, if it is within
/// `EARSHOT` of them.
#[cfg(test)]
fn heard(state: &mut GameState, from: (i32, i32), kind: Noise) {
    let Some(player) = crate::ranged::position(state, state.player) else {
        return;
    };
    if crate::ranged::distance(player, from) <= EARSHOT {
        state.fx.push(Fx::Heard { from, kind });
    }
}

/// `died` through an applier's mutation capability.
pub(crate) fn died_resolve(r: &mut crate::base::resolve::Resolve<'_>, entity: Entity) {
    let state = r.state();
    let Some(glyph) = crate::state::glyph_of(state, entity) else {
        return;
    };
    let Some(at) = crate::ranged::position(state, entity) else {
        return;
    };
    let Some(who) = state.part::<SpawnSeq>(entity).map(|who| *who) else {
        return;
    };
    let player = crate::ranged::position(state, state.player);
    let seen_here = seen(state, at);
    let from = state.fx.iter().rev().find_map(|fx| match fx {
        Fx::Strike {
            from, at: struck, ..
        } if *struck == at => Some(*from),
        _ => None,
    });
    let beside = r.beside();
    if !seen_here {
        if let Some(player) = player
            && crate::ranged::distance(player, at) <= EARSHOT
        {
            beside.fx.push(Fx::Heard {
                from: at,
                kind: Noise::Death,
            });
        }
        return;
    }
    beside.fx.push(Fx::Death {
        who,
        at,
        glyph,
        from,
    });
}

/// Logs one line for what was heard among `turn`'s effects (a death before a
/// blow, else the first), with its bearing from the player: at most one a
/// turn, so a fight out of sight is one line, not one per blow. Why the line:
/// sound is never the only carrier of a fact.
pub(crate) fn tell_heard(state: &mut GameState, turn: std::ops::RangeFrom<usize>) {
    let heard: Vec<_> = state
        .fx
        .get(turn)
        .into_iter()
        .flatten()
        .filter_map(|fx| match *fx {
            Fx::Heard { from, kind } => Some((from, kind)),
            _ => None,
        })
        .collect();
    let Some(&(from, kind)) = heard
        .iter()
        .find(|&&(_, kind)| kind == Noise::Death)
        .or(heard.first())
    else {
        return;
    };
    let Some(player) = crate::ranged::position(state, state.player) else {
        return;
    };
    let what = match kind {
        Noise::Blow => "fighting",
        Noise::Death => "something fall",
    };
    let line = crate::grammar::Subject::you()
        .sentence("hear", &format!("{what} {}", bearing(player, from)));
    state.log.push(line);
}

/// Where `to` lies from `from`, in eight ways: "to the east", "to the
/// northwest"; within a tile's eighth of the axis it is the axis.
fn bearing(from: (i32, i32), to: (i32, i32)) -> &'static str {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    // tan 22.5° ≈ 5/12: closer than that to an axis, the axis.
    let east_west = dy.abs() * 12 < dx.abs() * 5;
    let north_south = dx.abs() * 12 < dy.abs() * 5;
    match (dx.signum(), dy.signum()) {
        (0, 0) => "close by",
        (1, _) if east_west => "to the east",
        (-1, _) if east_west => "to the west",
        (_, -1) if north_south => "to the north",
        (_, 1) if north_south => "to the south",
        (1, -1) => "to the northeast",
        (-1, -1) => "to the northwest",
        (1, _) => "to the southeast",
        _ => "to the southwest",
    }
}

/// The player's `SpawnSeq`: which effects are the player's own, so a frontend
/// can play the player's blows before the creatures'.
pub fn player(state: &GameState) -> Option<SpawnSeq> {
    state.part::<SpawnSeq>(state.player).map(|who| *who)
}

/// The player's tile: where a frontend hears what the effects say from.
pub fn player_at(state: &GameState) -> Option<(i32, i32)> {
    crate::ranged::position(state, state.player)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::command::Move;
    use crate::input::Dir;
    use crate::state::tests::bare_state;
    use crate::testkit::{last_log, thing};

    #[test]
    fn effects_are_taken_once_and_only_where_the_player_sees() {
        let mut state = bare_state();
        let seen = thing("seen").at(2, 1).make(&mut state);
        let unseen = thing("unseen").at(3, 1).make(&mut state);
        state.memory.visible.set(2, 1, true);
        state.memory.visible.set(3, 1, false);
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
        let who = *state.part::<SpawnSeq>(player).unwrap();
        state.memory.visible.set(1, 1, true);
        state.run(Command::from(Move {
            actor: player,
            dir: Dir::E,
        }));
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
            state.memory.visible.set(x, 1, false);
        }
        state.run(Command::from(Move {
            actor: player,
            dir: Dir::E,
        }));
        assert!(take_fx(&mut state).is_empty());
        // Into view from out of it is seen.
        state.memory.visible.set(4, 1, true);
        state.run(Command::from(Move {
            actor: player,
            dir: Dir::E,
        }));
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
                state.memory.visible.set(x, 1, seen);
            }
            for _ in 0..4 {
                state.run(Command::from(Move {
                    actor: player,
                    dir: Dir::E,
                }));
            }
            let shown = take_fx(&mut state)
                .into_iter()
                .filter(|fx| !matches!(fx, Fx::Heard { .. }))
                .count();
            (state.rngs.clone(), shown)
        };
        let (watched, shown) = fight(true);
        let (unwatched, hidden) = fight(false);
        assert_eq!(watched, unwatched);
        assert!(shown > 0 && hidden == 0);
    }

    /// Two creatures `at` and a tile east of it, with nothing in view.
    fn unseen_pair(state: &mut GameState, at: (i32, i32)) -> (Entity, Entity) {
        state.memory.visible = crate::map::Grid::new(state.map.width, state.map.height, false);
        let look = crate::cell::Rgb(200, 200, 200);
        let one = thing("one").at(at.0, at.1).look('a', look).make(state);
        let other = thing("other")
            .at(at.0 + 1, at.1)
            .look('b', look)
            .make(state);
        (one, other)
    }

    #[test]
    fn a_blow_or_a_death_out_of_sight_is_heard_within_earshot_only() {
        let mut state = bare_state();
        let player = player_at(&state).unwrap();
        let near = (player.0 + EARSHOT - 1, player.1);
        let (one, other) = unseen_pair(&mut state, near);
        strike(&mut state, one, other, Weight::Solid);
        state.run(crate::verbs::Die { entity: other }.into());
        let other_at = (near.0 + 1, near.1);
        assert_eq!(
            take_fx(&mut state),
            [
                Fx::Heard {
                    from: other_at,
                    kind: Noise::Blow
                },
                Fx::Heard {
                    from: other_at,
                    kind: Noise::Death
                },
            ]
        );
        // One tile further: past earshot, nothing.
        let mut state = bare_state();
        let (one, other) = unseen_pair(&mut state, (player.0 + EARSHOT, player.1));
        strike(&mut state, one, other, Weight::Solid);
        state.run(crate::verbs::Die { entity: other }.into());
        assert!(take_fx(&mut state).is_empty());
    }

    #[test]
    fn a_blow_in_view_is_shown_and_not_heard() {
        let mut state = bare_state();
        let (one, other) = unseen_pair(&mut state, (3, 1));
        state.memory.visible.set(4, 1, true);
        strike(&mut state, one, other, Weight::Light);
        let fx = take_fx(&mut state);
        assert!(matches!(fx[..], [Fx::Strike { .. }]), "{fx:?}");
    }

    #[test]
    fn a_hit_on_what_ripples_ripples_whatever_it_came_by() {
        use crate::command::DamageCause;
        use crate::damage::Damage;
        use crate::entity::{Armor, DamageTypeId, DamageTypes, Health, Ripples};

        let mut state = bare_state();
        let player = state.player;
        let types = DamageTypes::of(&[DamageTypeId::BLUNT]);
        let armor = Armor::only(DamageTypeId::BLUNT, 3);
        let health = Health {
            current: 100,
            max: 100,
        };
        let still = thing("still")
            .at(3, 1)
            .with(health)
            .with(armor)
            .with(Ripples)
            .make(&mut state);
        let plain = thing("plain").at(4, 1).with(health).make(&mut state);
        state.memory.visible.set(3, 1, true);
        state.memory.visible.set(4, 1, true);
        let rippled = |state: &mut GameState, target, cause, amount| {
            take_fx(state);
            state.run(
                Damage {
                    target,
                    amount,
                    cause,
                }
                .into(),
            );
            take_fx(state)
                .iter()
                .any(|fx| matches!(fx, Fx::Ripple { at: (3, 1), .. }))
        };
        let melee = DamageCause::Melee {
            attacker: player,
            types,
            graze: false,
            opened: false,
        };
        let shot = DamageCause::Ranged {
            attacker: player,
            types,
        };
        let spell = DamageCause::Spell {
            caster: player,
            types,
        };
        for cause in [melee, shot, spell] {
            assert!(rippled(&mut state, still, cause, 5), "{cause:?}");
            assert!(rippled(&mut state, still, cause, 1), "absorbed: {cause:?}");
            assert!(!rippled(&mut state, plain, cause, 1), "no part: {cause:?}");
        }
        assert!(!rippled(&mut state, still, DamageCause::Fall, 5));
        state.memory.visible.set(3, 1, false);
        assert!(!rippled(&mut state, still, melee, 5), "out of sight");
    }

    #[test]
    fn the_shortcut_stands_the_player_beside_a_guardian() {
        let blueprints = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::GameState::new(7, blueprints).unwrap();
        assert!(state.to_bottom());
        let player = player_at(&state).unwrap();
        let ripples = state
            .select::<&crate::entity::Position>()
            .with::<&crate::entity::Hostile>()
            .iter()
            .any(|at| (at.x - player.0).abs() <= 1 && (at.y - player.1).abs() <= 1);
        assert!(ripples, "a foe stands beside");
    }

    #[test]
    fn the_heard_line_gives_the_bearing_from_the_player() {
        let from = (10, 10);
        for (to, said) in [
            ((15, 10), "to the east"),
            ((15, 8), "to the east"),
            ((15, 7), "to the northeast"),
            ((10, 2), "to the north"),
            ((5, 15), "to the southwest"),
            ((9, 16), "to the south"),
            ((4, 10), "to the west"),
            ((7, 7), "to the northwest"),
            ((12, 13), "to the southeast"),
        ] {
            assert_eq!(bearing(from, to), said, "{to:?}");
        }
    }

    #[test]
    fn a_turn_says_what_it_heard_once_and_a_death_before_a_blow() {
        let mut state = bare_state();
        let player = player_at(&state).unwrap();
        let east = (player.0 + 5, player.1);
        state.fx.push(Fx::Outcome {
            at: east,
            kind: Outcome::Miss,
        });
        let turn = state.fx.len();
        for _ in 0..3 {
            state.fx.push(Fx::Heard {
                from: east,
                kind: Noise::Blow,
            });
        }
        let lines = |state: &GameState| state.log.recent(usize::MAX).count();
        let before = lines(&state);
        tell_heard(&mut state, turn..);
        assert_eq!(lines(&state), before + 1, "one line for three blows");
        assert_eq!(last_log(&state), "You hear fighting to the east.");
        state.fx.push(Fx::Heard {
            from: (player.0, player.1 + 5),
            kind: Noise::Death,
        });
        tell_heard(&mut state, turn..);
        assert_eq!(last_log(&state), "You hear something fall to the south.");
        // A turn that heard nothing says nothing.
        let quiet = state.fx.len();
        tell_heard(&mut state, quiet..);
        assert_eq!(lines(&state), before + 2);
    }
}
