//! Opportunity (docs/plans/opportunity.md): a creature that steps out of a
//! foe's melee reach, or shoots, throws or casts a bolt inside it, gives that
//! foe a free blow. The blow answers the mover's intent (ADR 0038): the verb
//! says what it provokes (`Verb::provokes`), the bracket tells it on
//! `Commit<Any>`, and an `Opportunist` within `NEAR` hears it there and
//! reacts with a `FreeBlow`, resolved before the mover's Attempt.

use std::ops::ControlFlow;

use hecs::Entity;

use crate::action::{Action, Any, Asked, Cause, Commit, On, Verb};
use crate::command::Command;
use crate::entity::{Dead, Dozing, Fleeing, Opportunist, Position, SpawnSeq};
use crate::event::{EventRegistry, Side};
use crate::grammar::Subject;
use crate::prio;
use crate::state::GameState;
use crate::strike::{Strike, Struck};

/// What an action does that may give a foe its free blow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Provoked {
    /// A step to `to`: only a foe whose reach `to` leaves strikes.
    Step { to: (i32, i32) },
    /// A shot, throw or bolt loosed: every foe in reach strikes.
    Shot,
}

/// A foe that would get its free blow, for the warning and the odds panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Threat {
    /// "the goblin".
    pub name: String,
    /// The percent chance its blow hits `mover`, from the odds it would roll.
    pub hit_pct: u32,
}

fn named(state: &GameState, mover: Entity, provoked: Provoked) -> Vec<Threat> {
    opportunists(
        &state.sight(),
        &state.blueprints,
        state.now,
        mover,
        provoked,
    )
    .into_iter()
    .filter_map(|foe| {
        let dice = crate::combat::strike(&state.world, state.blueprints.skills(), foe)?;
        let odds = crate::combat::odds(state, &dice, foe, mover);
        Some(Threat {
            name: Subject::of(&state.world, foe).noun().to_string(),
            hit_pct: odds.hit_bp / 100,
        })
    })
    .collect()
}

/// Who would strike the player for a step in `dir`; none if the step does not
/// walk (a bump, a wall, a door).
pub fn step_opportunists(state: &GameState, dir: crate::input::Dir) -> Vec<Threat> {
    let Some(at) = state
        .world
        .get::<&Position>(state.player)
        .ok()
        .map(|pos| *pos)
    else {
        return Vec::new();
    };
    let (dx, dy) = dir.delta();
    let to = (at.x + dx, at.y + dy);
    if !crate::command::walks_to(state, state.player, to) {
        return Vec::new();
    }
    named(state, state.player, Provoked::Step { to })
}

/// Who would strike the player for a shot loosed from where it stands.
pub(crate) fn shot_opportunists(state: &GameState) -> Vec<Threat> {
    named(state, state.player, Provoked::Shot)
}

/// Whether `actor`'s step to `to` would draw a free blow: a hostile's intent.
pub(crate) fn step_provokes(state: &GameState, actor: Entity, to: (i32, i32)) -> bool {
    !opportunists(
        &state.sight(),
        &state.blueprints,
        state.now,
        actor,
        Provoked::Step { to },
    )
    .is_empty()
}

/// The foes that strike `mover` for `provoked`, in `SpawnSeq` order: each has
/// `Opportunist`, is awake, not off balance, not fleeing, perceives the mover and
/// has a melee blow that reaches it where it stands (and, for a step, not where
/// it goes). Forced movement never asks: it is no verb that provokes.
pub(crate) fn opportunists(
    sight: &crate::fov::Sight<'_>,
    blueprints: &crate::blueprint::Blueprints,
    now: crate::time::Tick,
    mover: Entity,
    provoked: Provoked,
) -> Vec<Entity> {
    let world = sight.world;
    let Some(at) = world.get::<&Position>(mover).ok().map(|pos| *pos) else {
        return Vec::new();
    };
    let mut found: Vec<(SpawnSeq, Entity, Position)> = world
        .query::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Opportunist>()
        .without::<&Dead>()
        .without::<&Dozing>()
        .without::<&Fleeing>()
        .iter()
        .map(|(entity, pos, seq)| (*seq, entity, *pos))
        .filter(|&(_, entity, _)| entity != mover)
        .collect();
    found.sort_by_key(|&(seq, ..)| seq);
    found
        .into_iter()
        .filter(|&(_, foe, from)| {
            if !crate::side::enemies(world, foe, mover)
                || !crate::effect::openings(world, foe, now).is_empty()
                || !crate::ai::perceives(sight, foe, from, mover, at)
            {
                return false;
            }
            let Some(dice) = crate::combat::strike(world, blueprints.skills(), foe) else {
                return false;
            };
            let reach = crate::strike::weapon_reach(world, dice.weapon);
            let apart = |(x, y): (i32, i32)| (from.x - x).abs().max((from.y - y).abs());
            apart((at.x, at.y)) <= reach
                && match provoked {
                    Provoked::Step { to } => apart(to) > reach,
                    Provoked::Shot => true,
                }
        })
        .map(|(_, foe, _)| foe)
        .collect()
}

/// The `Opportunist` part answers a mover's Commit (ADR 0038): heard at
/// `Side::Near` on `Commit<Any>`, it reacts with a `FreeBlow` if it is among
/// the `opportunists` of what the action provokes. Its answer resolves whole
/// before the mover's Attempt, so a blow that kills the mover ends its action
/// `Interrupted`.
pub(crate) fn register(registry: &mut EventRegistry) {
    registry.on::<Commit<Any>, Opportunist>(prio::OPPORTUNIST, Side::Near, |ctx, _, ev| {
        let (Some(provoked), Some(action)) = (ev.provokes, ctx.during) else {
            return ControlFlow::Continue(ev);
        };
        let (opportunist, mover) = (ctx.holder, action.actor);
        if opportunists(&ctx.sight(), ctx.blueprints, ctx.now, mover, provoked)
            .contains(&opportunist)
        {
            ctx.out.react(
                FreeBlow {
                    opportunist,
                    mover,
                    provoked,
                }
                .into(),
            );
        }
        ControlFlow::Continue(ev)
    });
}

/// An opportunist's free blow at `mover`, for what it `provoked`: a reaction
/// to the mover's Commit, so it counts toward `MAX_REACTIONS`, costs the
/// opportunist no time and ends no chain of a form. Its Do logs the line and
/// brackets one plain melee `Strike` with the opportunist's own weapon,
/// nested, and reports how it landed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FreeBlow {
    pub opportunist: Entity,
    pub mover: Entity,
    pub provoked: Provoked,
}

impl Verb for FreeBlow {
    const NAME: &'static str = "FreeBlow";
    type Ask = ();
    type Result = Option<Struck>;

    fn actor(&self) -> Entity {
        self.opportunist
    }

    fn on(&self, _state: &GameState) -> On {
        On::Creature(self.mover)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.opportunist), Some(self.mover)]
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) -> Self::Ask {}

    fn act(self, state: &mut GameState, action: &Action, _asked: Asked<()>) -> Option<Struck> {
        let (foe, mover) = (self.opportunist, self.mover);
        let dice = crate::combat::strike(&state.world, state.blueprints.skills(), foe)?;
        if mover == state.player
            || foe == state.player
            || crate::ai::can_see_player(&state.sight(), foe)
        {
            let as_ = Subject::of(&state.world, mover);
            let doing = match self.provoked {
                Provoked::Step { .. } => as_.verb("step") + " away",
                Provoked::Shot => as_.verb("shoot"),
            };
            let line = Subject::of(&state.world, foe)
                .sentence("strike", &format!("as {} {doing}", as_.noun()));
            state.log.push(line);
        }
        crate::strike::run(
            state,
            Strike::of(foe, mover, dice),
            Some(Cause::Consequence(action.id)),
        )
    }
}

impl From<FreeBlow> for Command {
    fn from(verb: FreeBlow) -> Self {
        Command::FreeBlow(verb, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Move, apply_commands};
    use crate::entity::Health;
    use crate::fx::Fx;
    use crate::input::Dir;
    use crate::state::tests::bare_state;
    use crate::testkit::{see_everything, sure_hits, thing};

    /// The player at (5, 5) with a goblin that strikes at each of `foes`.
    fn standoff(foes: &[(i32, i32)]) -> (GameState, Vec<Entity>) {
        let mut state = bare_state();
        let player = state.player;
        state
            .world
            .insert_one(player, Position { x: 5, y: 5 })
            .unwrap();
        let foes = foes
            .iter()
            .map(|&(x, y)| {
                let foe = thing("goblin")
                    .health(100)
                    .melee(1, 1)
                    .hostile()
                    .at(x, y)
                    .make(&mut state);
                state.world.insert_one(foe, Opportunist).unwrap();
                sure_hits(&mut state, foe);
                foe
            })
            .collect();
        see_everything(&mut state);
        (state, foes)
    }

    fn health(state: &GameState, entity: Entity) -> i32 {
        state.world.get::<&Health>(entity).unwrap().current
    }

    fn blows(state: &GameState) -> usize {
        state
            .log
            .recent_with_kind(usize::MAX)
            .filter(|(line, ..)| line.contains("as you"))
            .count()
    }

    fn step(state: &mut GameState, dir: Dir) {
        let actor = state.player;
        state.run(Move { actor, dir }.into());
    }

    #[test]
    fn stepping_away_from_an_awake_foe_draws_one_blow_before_the_step() {
        let (mut state, _) = standoff(&[(6, 5)]);
        let before = health(&state, state.player);
        state.fx.clear();
        step(&mut state, Dir::W);
        assert_eq!(blows(&state), 1);
        // A contact strike from two tiles away is refused (`out_of_reach`):
        // that it landed says it was struck before the step.
        assert!(health(&state, state.player) < before);
        assert!(state.fx.iter().any(|fx| matches!(fx, Fx::Strike { .. })));
        assert_eq!(
            *state.world.get::<&Position>(state.player).unwrap(),
            Position { x: 4, y: 5 },
            "a hit does not stop the mover"
        );
    }

    #[test]
    fn the_warning_names_each_opportunist_with_its_odds_and_only_for_a_walk() {
        let (state, _) = standoff(&[(6, 5), (5, 6)]);
        let named = step_opportunists(&state, Dir::NW);
        assert_eq!(named.len(), 2);
        assert!(named.iter().all(|foe| foe.name == "the goblin"));
        assert!(named.iter().all(|foe| foe.hit_pct == 100), "sure hits");
        assert_eq!(shot_opportunists(&state).len(), 2);
        // A bump at a creature is no walk, so it warns of nothing.
        assert!(step_opportunists(&state, Dir::E).is_empty());
    }

    #[test]
    fn a_step_that_stays_in_reach_draws_none() {
        let (mut state, _) = standoff(&[(6, 5)]);
        step(&mut state, Dir::N);
        assert_eq!(blows(&state), 0);
    }

    #[test]
    fn an_off_balance_foe_gives_no_blow() {
        let (mut state, foes) = standoff(&[(6, 5)]);
        crate::testkit::open(&mut state, foes[0]);
        step(&mut state, Dir::W);
        assert_eq!(blows(&state), 0);
    }

    #[test]
    fn a_sleeping_or_fleeing_foe_gives_no_blow() {
        let (mut state, foes) = standoff(&[(6, 5), (4, 5)]);
        state.world.insert_one(foes[0], Dozing).unwrap();
        let fleeing = Fleeing {
            chased: state.now,
            toward: None,
        };
        state.world.insert_one(foes[1], fleeing).unwrap();
        step(&mut state, Dir::N);
        step(&mut state, Dir::N);
        assert_eq!(blows(&state), 0);
    }

    #[test]
    fn a_push_out_of_reach_gives_no_blow() {
        let (mut state, foes) = standoff(&[(6, 5)]);
        let player = state.player;
        state.world.insert_one(player, Opportunist).unwrap();
        let before = health(&state, foes[0]);
        crate::technique::shove(&mut state, player, foes[0], 2);
        apply_commands(&mut state);
        assert_eq!(health(&state, foes[0]), before);
        assert_eq!(blows(&state), 0);
    }

    #[test]
    fn a_throw_inside_reach_draws_one_blow() {
        let (mut state, _) = standoff(&[(6, 5)]);
        let player = state.player;
        let rock = thing("rock")
            .item()
            .throwable(
                5,
                (1, 1),
                crate::entity::Stat::Strength,
                &[crate::damage_type::DamageTypeId::BLUNT],
            )
            .carried_by(player)
            .make(&mut state);
        let throw = crate::ranged::Throw {
            actor: player,
            item: rock,
            at: (5, 8),
        };
        state.run(throw.into());
        assert_eq!(blows(&state), 1);
    }

    #[test]
    fn two_foes_left_behind_strike_once_each() {
        let (mut state, _) = standoff(&[(6, 5), (6, 6)]);
        step(&mut state, Dir::W);
        assert_eq!(blows(&state), 2);
    }

    fn at_death_door(state: &mut GameState, who: Entity) {
        state.world.get::<&mut Health>(who).unwrap().current = 1;
    }

    #[test]
    fn a_free_blow_that_kills_the_mover_interrupts_its_step() {
        let (mut state, _) = standoff(&[(6, 5)]);
        let player = state.player;
        at_death_door(&mut state, player);
        step(&mut state, Dir::W);
        assert_eq!(blows(&state), 1);
        assert!(health(&state, player) <= 0);
        assert_eq!(
            *state.world.get::<&Position>(player).unwrap(),
            Position { x: 5, y: 5 },
            "the blow lands before the step, and the dead take none"
        );
    }

    #[test]
    fn a_free_blow_that_kills_the_thrower_keeps_the_throw_in_hand() {
        let (mut state, _) = standoff(&[(6, 5)]);
        let player = state.player;
        at_death_door(&mut state, player);
        let rock = thing("rock")
            .item()
            .throwable(
                5,
                (1, 1),
                crate::entity::Stat::Strength,
                &[crate::damage_type::DamageTypeId::BLUNT],
            )
            .carried_by(player)
            .make(&mut state);
        let throw = crate::ranged::Throw {
            actor: player,
            item: rock,
            at: (5, 8),
        };
        state.run(throw.into());
        assert_eq!(blows(&state), 1);
        assert!(
            state.world.get::<&Position>(rock).is_err(),
            "the rock is never loosed"
        );
    }

    #[test]
    fn a_foe_without_the_part_gives_no_blow() {
        let (mut state, foes) = standoff(&[(6, 5)]);
        state.world.remove_one::<Opportunist>(foes[0]).unwrap();
        step(&mut state, Dir::W);
        assert_eq!(blows(&state), 0);
    }
}
