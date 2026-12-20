//! Opportunity (docs/plans/opportunity.md): a creature that steps out of a
//! foe's melee reach, or shoots, throws or casts a bolt inside it, gives that
//! foe a free blow. The blow answers the mover's intent (ADR 0038): the verb
//! says what it provokes (`Verb::provokes`), the bracket tells it on
//! `Commit<Any>`, and an `Opportunist` within `NEAR` hears it there and
//! reacts with a `FreeBlow`, resolved before the mover's Attempt.

use std::ops::ControlFlow;

use hecs::Entity;

use crate::action::{
    Action, Any, Asked, Attempt, Cause, Commit, How, On, Reach, Rules, Verb, VerbId,
};
use crate::base::resolve::Resolve;
use crate::combat::{Dice, Outcome};
use crate::command::{Command, Move};
use crate::entity::{Dead, Does, Dozing, Fleeing, Held, Opportunist, Position, Timed};
use crate::event::{EventRegistry, Side};
use crate::grammar::Subject;
use crate::prio;
use crate::ranged::Fire;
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
    /// What its blow does past damage, from its style's principles.
    pub answers: Vec<Answer>,
}

/// What a free blow does past its damage (docs/plans/opportunity.md),
/// named in the warning so it is seen before it happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// If it lands, the mover is held where it is (`Does::Pins`).
    Pins,
    /// If it lands, the mover is left open (`Does::Opens`).
    Opens,
    /// It is a shot, bow drawn (`Does::PointBlank`).
    Shot,
}

/// The free blow `foe` gives `mover`: a point-blank shot when a style answers
/// with one and a missile is ready to fly, else the plain melee `Strike`.
enum Blow {
    /// A `Fire` at the mover's tile, and the dice its arrow strikes with.
    Shot(Fire, Dice),
    /// A melee strike, its action (what its principles ask) and its dice.
    Strike(Strike, Box<Action>, Dice),
}

impl Blow {
    fn of(state: &GameState, foe: Entity, mover: Entity) -> Option<Self> {
        let at = crate::ranged::position(state, mover)?;
        let fire = Fire { actor: foe, at };
        if let Ok(ready) = crate::ranged::ready_fire(state, foe)
            && crate::ranged::check(state, foe, &ready, at).is_ok()
            && crate::style::answers(
                state.reads(),
                foe,
                &Action::of_verb(state, &fire),
                Does::PointBlank,
            )
        {
            return Some(Self::Shot(fire, ready.strike));
        }
        let dice = crate::combat::strike(state.reads(), state.blueprints.skills(), foe)?;
        let strike = Strike::of(foe, mover, dice);
        let action = Action::of(
            state.reads(),
            &state.blueprints,
            VerbId(Strike::NAME),
            foe,
            On::Creature(mover),
            strike.how_in(state.reads(), &state.blueprints),
        );
        Some(Self::Strike(strike, Box::new(action), dice))
    }

    fn dice(&self) -> Dice {
        match self {
            Self::Shot(_, dice) | Self::Strike(_, _, dice) => *dice,
        }
    }

    /// What it does past damage. A shot's landing is not read for `Pins` or
    /// `Opens`: no style has both today.
    fn answers(&self, state: &GameState, foe: Entity) -> Vec<Answer> {
        match self {
            Self::Shot(..) => vec![Answer::Shot],
            Self::Strike(_, action, _) => {
                [(Does::Pins, Answer::Pins), (Does::Opens, Answer::Opens)]
                    .into_iter()
                    .filter(|&(does, _)| crate::style::answers(state.reads(), foe, action, does))
                    .map(|(_, answer)| answer)
                    .collect()
            }
        }
    }
}

fn named(state: &GameState, action: &Action, provoked: Provoked) -> Vec<Threat> {
    let mover = action.actor;
    opportunists(
        &state.sight(),
        &state.blueprints,
        state.now,
        action,
        provoked,
    )
    .into_iter()
    .filter_map(|foe| {
        let blow = Blow::of(state, foe, mover)?;
        let odds = crate::combat::odds(state, &blow.dice(), foe, mover);
        Some(Threat {
            name: Subject::of(state.reads(), foe).noun().to_string(),
            hit_pct: odds.hit_bp / 100,
            answers: blow.answers(state, foe),
        })
    })
    .collect()
}

/// Who would strike the player for a step in `dir`; none if the step does not
/// walk (a bump, a wall, a door).
pub fn step_opportunists(state: &GameState, dir: crate::input::Dir) -> Vec<Threat> {
    let Some(at) = state.part::<Position>(state.player).map(|pos| *pos) else {
        return Vec::new();
    };
    let (dx, dy) = dir.delta();
    let to = (at.x + dx, at.y + dy);
    if !crate::command::walks_to(state, state.player, to) {
        return Vec::new();
    }
    let step = Move {
        actor: state.player,
        dir,
    };
    named(state, &Action::of_verb(state, &step), Provoked::Step { to })
}

/// Who would strike the player for the shot `action` (a `Fire`, `Throw`,
/// `Cast` or `Perform` as `Action::of_verb` builds it) loosed from where it
/// stands.
pub(crate) fn shot_opportunists(state: &GameState, action: &Action) -> Vec<Threat> {
    named(state, action, Provoked::Shot)
}

/// Whether `actor`'s step in `dir` would draw a free blow: a hostile's intent.
pub(crate) fn step_provokes(state: &GameState, actor: Entity, dir: crate::input::Dir) -> bool {
    let Some((x, y)) = crate::ranged::position(state, actor) else {
        return false;
    };
    let (dx, dy) = dir.delta();
    !opportunists(
        &state.sight(),
        &state.blueprints,
        state.now,
        &Action::of_verb(state, &Move { actor, dir }),
        Provoked::Step {
            to: (x + dx, y + dy),
        },
    )
    .is_empty()
}

/// The foes that strike the mover (`action`'s actor) for `provoked`, in
/// `SpawnSeq` order: each has `Opportunist`, is awake, not off balance, not
/// fleeing, perceives the mover and has a melee blow that reaches it where it
/// stands (and, for a step, not where it goes). None for a shot that follows a
/// style with `ShootsFree`; a step is never exempt. Forced movement never
/// asks: it is no verb that provokes.
pub(crate) fn opportunists(
    sight: &crate::fov::Sight<'_>,
    blueprints: &crate::blueprint::Blueprints,
    now: crate::time::Tick,
    action: &Action,
    provoked: Provoked,
) -> Vec<Entity> {
    let world = sight.reads;
    let mover = action.actor;
    if provoked == Provoked::Shot && crate::style::answers(world, mover, action, Does::ShootsFree) {
        return Vec::new();
    }
    let Some(at) = world.part::<Position>(mover).map(|pos| *pos) else {
        return Vec::new();
    };
    let found: Vec<(Entity, Position)> = world
        .select::<(Entity, &Position)>()
        .with::<&Opportunist>()
        .without::<&Dead>()
        .without::<&Dozing>()
        .without::<&Fleeing>()
        .iter()
        .map(|(entity, pos)| (entity, *pos))
        .filter(|&(entity, _)| entity != mover)
        .collect();
    found
        .into_iter()
        .filter(|&(foe, from)| {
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
            // Stands fast: the mirror of stepping out, a step that ends inside
            // the reach from outside it.
            let stands_fast = || {
                let strike = crate::strike::Strike::of(foe, mover, dice);
                let held = Action::of(
                    world,
                    blueprints,
                    crate::action::VerbId(crate::strike::Strike::NAME),
                    foe,
                    crate::action::On::Creature(mover),
                    strike.how_in(world, blueprints),
                );
                crate::style::answers(world, foe, &held, Does::StandsFast)
            };
            match provoked {
                Provoked::Step { to } => {
                    (apart((at.x, at.y)) <= reach && apart(to) > reach)
                        || (apart((at.x, at.y)) > reach && apart(to) <= reach && stands_fast())
                }
                Provoked::Shot => apart((at.x, at.y)) <= reach,
            }
        })
        .map(|(foe, _)| foe)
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
        if opportunists(&ctx.sight(), ctx.blueprints, ctx.now, action, provoked)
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
    // A pinned creature's action that provokes is refused at its Attempt, its
    // cost spent at the Commit: the step not taken, the shot not loosed.
    registry.on::<Attempt<Any>, Held>(prio::HELD, Side::Actor, |ctx, _, ev| {
        let held = ctx
            .reads
            .part::<Timed>(ctx.holder)
            .is_some_and(|timed| timed.is_active(ctx.now));
        if held && ev.provokes.is_some() {
            let pinned = ctx.blueprints.reasons().own(crate::reason::PINNED);
            return ev.refuse(pinned);
        }
        ControlFlow::Continue(ev)
    });
}

/// An opportunist's free blow at `mover`, for what it `provoked`: a reaction
/// to the mover's Commit, so it counts toward `MAX_REACTIONS`, costs the
/// opportunist no time and ends no chain of a form. Its Do logs the line and
/// brackets its `Blow` nested: a point-blank `Fire` (`Does::PointBlank`), else
/// one melee `Strike` with the opportunist's own weapon (and a `Reach::Shaped`
/// one at each second victim its shape strikes, as a bump's), which, if it lands,
/// its style may answer: `Does::Pins` holds the mover (`Held`), `Does::Opens`
/// leaves it open. It reports how a strike landed (`None` for a shot).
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
}

/// `FreeBlow`'s rules: the Consider is the verb's own, the Do is here.
pub(crate) struct FreeBlowRules;

impl Rules<FreeBlow> for FreeBlowRules {
    fn on(verb: &FreeBlow, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &FreeBlow, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &FreeBlow, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &FreeBlow, state: &GameState) {
        verb.ask(state);
    }
    fn settle(_verb: &FreeBlow, _state: &GameState, _ask: ()) {}
    fn unreachable(
        _verb: &FreeBlow,
        _state: &GameState,
        _action: &Action,
        _ask: &(),
    ) -> Option<crate::reason::ReasonId> {
        None
    }
    fn provokes(_verb: &FreeBlow, _state: &GameState, _ask: &()) -> Option<Provoked> {
        None
    }

    // It nests brackets (`strike::run`, `bracket_via`) and calls rules of other pieces, which
    // take the state until they convert.
    #[expect(
        clippy::disallowed_methods,
        reason = "11e: FreeBlow nests strike/ranged rules that still take GameState; tracked by scripts/state-mut.tsv"
    )]
    fn act(
        verb: FreeBlow,
        r: &mut Resolve<'_>,
        action: &Action,
        _asked: Asked<()>,
    ) -> Option<Struck> {
        let state = r.state_mut();
        let (foe, mover) = (verb.opportunist, verb.mover);
        let blow = Blow::of(state, foe, mover)?;
        let told =
            mover == state.player || foe == state.player || crate::ai::in_view(&state.sight(), foe);
        if told {
            let as_ = Subject::of(state.reads(), mover);
            let doing = match verb.provoked {
                Provoked::Step { .. } => as_.verb("step") + " away",
                Provoked::Shot => as_.verb("shoot"),
            };
            let does = match blow {
                Blow::Shot(..) => "shoot",
                Blow::Strike(..) => "strike",
            };
            let line = Subject::of(state.reads(), foe)
                .sentence(does, &format!("as {} {doing}", as_.noun()));
            state.log.push(line);
        }
        let cause = Some(Cause::Consequence(action.id));
        let (strike, blow) = match blow {
            Blow::Shot(fire, _) => {
                crate::command::bracket_with::<_, crate::ranged::FireRules>(state, fire, cause);
                return None;
            }
            Blow::Strike(strike, blow, _) => (strike, blow),
        };
        // The weapon's shape is its impact however it is swung (ADR 0028): who
        // it strikes besides the mover is read from the opportunist's tile, and
        // each takes one `Reach::Shaped` blow after the mover's. Riders stay
        // the mover's.
        let seconds: Vec<Strike> = crate::command::shaped_victims(state, foe, mover)
            .into_iter()
            .map(|victim| Strike {
                target: victim,
                reach: Reach::Shaped,
                ..strike
            })
            .collect();
        let struck = crate::strike::run(state, strike, cause);
        for second in seconds {
            let _ = crate::strike::run(state, second, cause);
        }
        let struck = struck?;
        if !matches!(struck.outcome, Outcome::Hit | Outcome::Graze) {
            return Some(struck);
        }
        if crate::style::answers(state.reads(), foe, &blow, Does::Pins)
            && let Some(held) = state.blueprints.id("Held")
        {
            if told {
                let mover = Subject::of(state.reads(), mover).noun().to_string();
                let line =
                    Subject::of(state.reads(), foe).sentence("pin", &format!("{mover} in place"));
                state.log.push(line);
            }
            state.commands.push_back(
                crate::verbs::ApplyEffect {
                    target: mover,
                    blueprint: held,
                    giver: Some(foe),
                }
                .into(),
            );
        }
        if crate::style::answers(state.reads(), foe, &blow, Does::Opens) {
            crate::effect::unbalance(state, mover);
        }
        Some(struck)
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
    use crate::base::resolve::Mutate;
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
        state.give(player, Position { x: 5, y: 5 });
        let foes = foes
            .iter()
            .map(|&(x, y)| {
                let foe = thing("goblin")
                    .health(100)
                    .melee(1, 1)
                    .hostile()
                    .at(x, y)
                    .make(&mut state);
                state.give(foe, Opportunist);
                sure_hits(&mut state, foe);
                foe
            })
            .collect();
        see_everything(&mut state);
        (state, foes)
    }

    fn health(state: &GameState, entity: Entity) -> i32 {
        state.part::<Health>(entity).unwrap().current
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
            *state.part::<Position>(state.player).unwrap(),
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
        let fire = Fire {
            actor: state.player,
            at: (5, 9),
        };
        let shot = Action::of_verb(&state, &fire);
        assert_eq!(shot_opportunists(&state, &shot).len(), 2);
        // A bump at a creature is no walk, so it warns of nothing.
        assert!(step_opportunists(&state, Dir::E).is_empty());
    }

    #[test]
    fn a_foe_two_tiles_off_with_a_through_weapon_gives_no_blow() {
        let (mut state, foes) = standoff(&[(7, 5)]);
        thing("rapier")
            .item()
            .weapon(3, 3, crate::entity::Stat::Strength)
            .with(crate::entity::Strikes::Through)
            .equipped_on(foes[0], 2)
            .make(&mut state);
        step(&mut state, Dir::W);
        assert_eq!(blows(&state), 0, "Through shapes the impact, not the reach");
    }

    #[test]
    fn a_foe_stepping_from_two_tiles_to_three_from_a_spear_gives_a_free_blow() {
        let (mut state, foes) = standoff(&[(7, 5)]);
        thing("spear")
            .item()
            .weapon(3, 3, crate::entity::Stat::Strength)
            .with(crate::entity::Reaches(2))
            .equipped_on(foes[0], 2)
            .make(&mut state);
        let dice =
            crate::combat::strike(state.reads(), state.blueprints.skills(), foes[0]).unwrap();
        assert_eq!(crate::strike::weapon_reach(state.reads(), dice.weapon), 2);
        assert_eq!(step_opportunists(&state, Dir::W).len(), 1, "named");
        step(&mut state, Dir::W);
        assert_eq!(
            blows(&state),
            1,
            "the spear reached it at 2, so it threatens: {:?}",
            state.log.recent(usize::MAX).collect::<Vec<_>>()
        );
    }

    /// A foe at (6, 5) and a creature of the mover's side at (4, 5), directly
    /// behind the mover; the foe wields `shape`, if any. Returns the one behind.
    fn behind_the_mover(shape: Option<crate::entity::Strikes>) -> (GameState, Entity) {
        let (mut state, foes) = standoff(&[(6, 5)]);
        let weapon = thing("blade")
            .item()
            .weapon(3, 3, crate::entity::Stat::Strength)
            .equipped_on(foes[0], 2);
        match shape {
            Some(shape) => weapon.with(shape).make(&mut state),
            None => weapon.make(&mut state),
        };
        let behind = thing("ally").health(100).at(4, 5).make(&mut state);
        (state, behind)
    }

    #[test]
    fn a_through_weapons_free_blow_also_strikes_the_one_behind_the_mover() {
        let (mut state, behind) = behind_the_mover(Some(crate::entity::Strikes::Through));
        step(&mut state, Dir::NW);
        assert!(health(&state, behind) < 100);
    }

    #[test]
    fn a_plain_weapons_free_blow_strikes_only_the_mover() {
        let (mut state, behind) = behind_the_mover(None);
        step(&mut state, Dir::NW);
        assert_eq!(health(&state, behind), 100);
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
        state.give(foes[0], Dozing);
        let fleeing = Fleeing {
            chased: state.now,
            toward: None,
        };
        state.give(foes[1], fleeing);
        step(&mut state, Dir::N);
        step(&mut state, Dir::N);
        assert_eq!(blows(&state), 0);
    }

    #[test]
    fn a_push_out_of_reach_gives_no_blow() {
        let (mut state, foes) = standoff(&[(6, 5)]);
        let player = state.player;
        state.give(player, Opportunist);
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
        state.parts::<&mut Health>(who).unwrap().current = 1;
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
            *state.part::<Position>(player).unwrap(),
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
            state.part::<Position>(rock).is_none(),
            "the rock is never loosed"
        );
    }

    /// The shipped content's player at (5, 5), sure to hit, with a goblin
    /// opportunist sure to hit at (6, 5): the content holds `Held`,
    /// `OffBalance`, the skills and the player's bow and arrows.
    fn content_standoff() -> (GameState, Entity) {
        let blueprints = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::tests::bare_state_with(blueprints);
        let player = state.player;
        state.give(player, Position { x: 5, y: 5 });
        sure_hits(&mut state, player);
        let foe = thing("goblin")
            .health(100)
            .melee(1, 1)
            .hostile()
            .at(6, 5)
            .make(&mut state);
        state.give(foe, Opportunist);
        sure_hits(&mut state, foe);
        see_everything(&mut state);
        (state, foe)
    }

    /// `who` follows a style of its own, martial and asking nothing more of a
    /// use, that answers with `does` from level 2; its skill is at `level`.
    fn follows(state: &mut GameState, who: Entity, does: Does, level: u32) {
        let skill = state.blueprints.skills().id("Brawling").unwrap();
        let mut skills = state
            .part::<crate::entity::Skills>(who)
            .map(|skills| (*skills).clone())
            .unwrap_or_default();
        skills.set(skill, crate::skill::xp_for(level));
        state.give(who, skills);
        thing("style")
            .with(crate::entity::Style {
                domains: vec![crate::Domain::Martial],
                skill,
                follows: Vec::new(),
                wielding: Vec::new(),
                principles: vec![crate::entity::Principle {
                    from_level: 2,
                    does,
                }],
                invents: Vec::new(),
                thrives: Vec::new(),
            })
            .attached_to(who)
            .make(state);
    }

    fn held(state: &GameState, who: Entity) -> bool {
        state
            .select::<(&crate::entity::EffectTarget, &Timed)>()
            .with::<&Held>()
            .iter()
            .any(|(target, timed)| target.0 == who && timed.is_active(state.now))
    }

    fn at(state: &GameState, who: Entity) -> Position {
        *state.part::<Position>(who).unwrap()
    }

    #[test]
    fn a_pinning_blow_refuses_the_step_and_lets_the_next_turn_go() {
        let (mut state, foe) = content_standoff();
        follows(&mut state, foe, Does::Pins, 2);
        let player = state.player;
        let id = state.turn.next_id();
        crate::command::bracket_with::<_, crate::assembly::movement::MoveRules>(
            &mut state,
            Move {
                actor: player,
                dir: Dir::W,
            },
            None,
        );
        let refused = match state.turn.exit::<Move>(id) {
            Some(crate::action::Exit::Refused(why)) => {
                Some(state.blueprints.reasons().name(why.reason).to_string())
            }
            _ => None,
        };
        assert_eq!(refused.as_deref(), Some(crate::reason::PINNED));
        assert!(held(&state, player), "held at the Attempt");
        apply_commands(&mut state);
        assert_eq!(at(&state, player), Position { x: 5, y: 5 });
        assert!(
            state
                .log
                .recent_with_kind(usize::MAX)
                .any(|(line, ..)| line.contains("pins you in place"))
        );
        // The mover's next turn: the hold is gone, and a step goes.
        crate::time::take_turn(&mut state, crate::input::PlayerAction::Wait);
        assert!(!held(&state, player), "gone by the next turn");
        assert!(
            state.select::<&Held>().iter().next().is_none(),
            "its expiry removed it"
        );
        step(&mut state, Dir::N);
        assert_eq!(at(&state, player), Position { x: 5, y: 4 });
    }

    #[test]
    fn below_its_level_the_blow_does_not_pin() {
        let (mut state, foe) = content_standoff();
        follows(&mut state, foe, Does::Pins, 1);
        step(&mut state, Dir::W);
        assert_eq!(blows(&state), 1);
        assert_eq!(at(&state, state.player), Position { x: 4, y: 5 });
    }

    #[test]
    fn an_opening_blow_leaves_the_mover_open_on_its_new_tile() {
        for (level, open) in [(2, true), (1, false)] {
            let (mut state, foe) = content_standoff();
            follows(&mut state, foe, Does::Opens, level);
            let player = state.player;
            step(&mut state, Dir::W);
            assert_eq!(blows(&state), 1);
            assert_eq!(at(&state, player), Position { x: 4, y: 5 });
            let opened = !crate::effect::openings(state.reads(), player, state.now).is_empty();
            assert_eq!(opened, open, "level {level}");
        }
    }

    #[test]
    fn standing_fast_strikes_a_step_into_reach_with_a_spear_at_two_and_a_knife_at_one() {
        for (level, spear, from, fires) in [
            (2, true, 8, true),
            (2, false, 7, true),
            (1, true, 8, false),
            (1, false, 7, false),
            // Already inside its reach: stepping nearer is no entry.
            (2, true, 7, false),
        ] {
            let (mut state, foe) = content_standoff();
            state.give(foe, Position { x: from, y: 5 });
            if spear {
                thing("spear")
                    .item()
                    .weapon(3, 3, crate::entity::Stat::Strength)
                    .with(crate::entity::Reaches(2))
                    .equipped_on(foe, 2)
                    .make(&mut state);
            }
            follows(&mut state, foe, Does::StandsFast, level);
            step(&mut state, Dir::E);
            assert_eq!(
                blows(&state),
                usize::from(fires),
                "level {level}, spear {spear}, from {from}"
            );
        }
    }

    #[test]
    fn a_bow_dancers_shot_inside_reach_draws_no_blow_nor_warning() {
        for (level, drawn) in [(2, 0), (1, 1)] {
            let (mut state, _) = content_standoff();
            let player = state.player;
            follows(&mut state, player, Does::ShootsFree, level);
            let fire = Fire {
                actor: player,
                at: (5, 9),
            };
            let warned = shot_opportunists(&state, &Action::of_verb(&state, &fire));
            assert_eq!(warned.len(), drawn, "level {level}");
            state.run(fire.into());
            assert_eq!(blows(&state), drawn, "level {level}");
            // A step is never exempt.
            assert_eq!(step_opportunists(&state, Dir::W).len(), 1);
        }
    }

    #[test]
    fn a_bow_dancers_free_blow_is_a_shot_that_spends_an_arrow() {
        for (level, shot) in [(2, true), (1, false)] {
            let (mut state, foe) = content_standoff();
            let player = state.player;
            state.forget::<Opportunist>(foe);
            state.give(player, Opportunist);
            follows(&mut state, player, Does::PointBlank, level);
            let nocked = crate::ranged::ready_fire(&state, player).unwrap().missile;
            state.run(
                Move {
                    actor: foe,
                    dir: Dir::E,
                }
                .into(),
            );
            let loosed = state
                .entity(player)
                .is_some_and(|it| it.has::<crate::entity::Loosed>());
            assert_eq!(loosed, shot, "level {level}");
            let spent = crate::ranged::ready_fire(&state, player)
                .map_or(true, |ready| ready.missile != nocked);
            assert_eq!(spent, shot, "level {level}");
            assert!(health(&state, foe) < 100, "either blow lands");
        }
    }

    #[test]
    fn a_foe_without_the_part_gives_no_blow() {
        let (mut state, foes) = standoff(&[(6, 5)]);
        state.forget::<Opportunist>(foes[0]);
        step(&mut state, Dir::W);
        assert_eq!(blows(&state), 0);
    }
}
