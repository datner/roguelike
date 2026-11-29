//! The `Strike` verb: one attack at one creature (ADR 0037). Its Consider is
//! where parts shape the odds (`combat::Odds`), its Do rolls how it lands and
//! the crit, pays the opening and pushes `Damage`, and its Done is where parts
//! answer how it landed (a riposte on a perfect dodge). A bump, and a
//! technique's blow, run one each through `combat::blow`.

use hecs::{Entity, World};
use rand::RngExt;

use crate::action::{Action, Asked, Cause, Exit, How, On, Reach, Verb};
use crate::blueprint::Blueprints;
use crate::combat::{self, BlowMods, Dice, Odds, Outcome};
use crate::command::{Command, DamageCause};
use crate::damage::Damage;
use crate::effect::BASIS_POINTS;
use crate::entity::{Position, Strikes};
use crate::fx;
use crate::means::{HurtBy, MeansId};
use crate::reason::ReasonId;
use crate::side;
use crate::skill::{self, Launch};
use crate::state::GameState;

/// `attacker` strikes `target` with `dice`. Its own module, as `Damage` is:
/// it asks (the odds) and reports (the outcome), with handlers on both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Strike {
    pub attacker: Entity,
    pub target: Entity,
    pub dice: Dice,
    /// The technique that struck it; its `uses` are the skills the strike
    /// trains, instead of the weapon's.
    pub via: Option<Entity>,
    /// Percent added to the damage rolled (a technique's `BlowMods`).
    pub damage_pct: i32,
    /// Percent more the attacker learns from it.
    pub xp_pct: u32,
    /// How it finds its target: `Contact` for a blow, `Flight` for a shot or
    /// throw (and the preview of its odds).
    pub reach: Reach,
    /// How a missile left its shooter, for a shot or throw's strike: its
    /// skills are the missile's, not the weapon's.
    pub launch: Option<Launch>,
    /// What its kind of strike is unless a part it is done with names other
    /// means (`Delivers`): the action's means is read from the world
    /// (`how_in`).
    pub means: MeansId,
}

impl Strike {
    /// A plain strike: no technique, nothing added, at arm's length.
    pub(crate) fn of(attacker: Entity, target: Entity, dice: Dice) -> Self {
        Self {
            attacker,
            target,
            dice,
            via: None,
            damage_pct: 0,
            xp_pct: 0,
            reach: Reach::Contact,
            launch: None,
            means: MeansId::MELEE,
        }
    }

    /// A shot's or throw's strike: it finds its target by flight, and trains
    /// what the missile trains.
    pub(crate) fn flown(attacker: Entity, target: Entity, dice: Dice, launch: Launch) -> Self {
        Self {
            reach: Reach::Flight,
            launch: Some(launch),
            means: MeansId::MISSILE,
            ..Self::of(attacker, target, dice)
        }
    }

    /// A cast's or a rune's strike at a creature its footprint caught: it
    /// always lands, so only its damage is drawn (`via` the spell, whose
    /// skills it names; a cast trains them once, in its own Do).
    pub(crate) fn caught(caster: Entity, target: Entity, dice: Dice, via: Option<Entity>) -> Self {
        Self {
            via,
            reach: Reach::Footprint,
            means: MeansId::SPELL,
            ..Self::of(caster, target, dice)
        }
    }

    /// Its means, reach, skills and what it is done with, from the world
    /// alone, so a handler building a riposte builds it as the bracket does.
    /// Its means is what a part it is done with says (`Delivers`: the
    /// technique, then the launcher, then the weapon), else its kind's own.
    pub(crate) fn how_in(&self, world: &World, blueprints: &Blueprints) -> How {
        let launcher = match self.launch {
            Some(Launch::Fired(launcher)) => Some(launcher),
            _ => None,
        };
        let means = crate::means::of(
            world,
            blueprints,
            &[self.via, launcher, self.dice.weapon],
            self.means,
        );
        if !blueprints.means().rolls(&means) {
            return How {
                means,
                reach: self.reach,
                skills: self
                    .via
                    .map(|spell| skill::cast(world, blueprints.skills(), spell))
                    .unwrap_or_default(),
                with: self.via,
            };
        }
        let uses = self.via.and_then(|technique| {
            world
                .get::<&crate::entity::Technique>(technique)
                .ok()
                .and_then(|technique| technique.uses.clone())
        });
        let skills = uses.unwrap_or_else(|| match self.launch {
            Some(launch) => skill::missile(world, blueprints.skills(), launch, &self.dice),
            None => skill::melee(world, blueprints.skills(), self.attacker, &self.dice),
        });
        let with = match self.launch {
            Some(Launch::Fired(launcher)) => Some(launcher),
            _ => self.via.or(self.dice.weapon),
        };
        How {
            means,
            reach: self.reach,
            skills,
            with,
        }
    }
}

/// How far a weapon reaches, in tiles: arm's length, two for one that strikes through.
/// The reach rule reads it from the weapon (`Dice.weapon`), never from what
/// the strike is done `with`, which is the technique when there is one.
pub(crate) fn weapon_reach(world: &World, weapon: Option<Entity>) -> i32 {
    // A weapon that strikes through its target reaches the creature behind it.
    let through = weapon.is_some_and(|weapon| {
        matches!(
            world.get::<&Strikes>(weapon).as_deref(),
            Ok(Strikes::Through)
        )
    });
    if through { 2 } else { 1 }
}

/// What a strike's Do reports: how it landed, and whether a hit was critical.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Struck {
    pub outcome: Outcome,
    pub crit: bool,
}

impl Verb for Strike {
    const NAME: &'static str = "Strike";
    type Ask = Odds;
    type Result = Struck;

    fn actor(&self) -> Entity {
        self.attacker
    }

    fn on(&self, _state: &GameState) -> On {
        On::Creature(self.target)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.attacker), Some(self.target)]
    }

    /// The skills it uses: the technique's `uses`, else the weapon's
    /// (`skill::melee`), as `combat::blow_strike` names them.
    fn how(&self, state: &GameState) -> How {
        self.how_in(&state.world, &state.blueprints)
    }

    /// A contact strike at a creature beyond its weapon's reach is refused:
    /// the riposte, or anything else that strikes from where it stands, never
    /// lands across a room.
    fn unreachable(&self, state: &GameState, action: &Action, _odds: &Odds) -> Option<ReasonId> {
        // A technique's blow reaches as far as its own footprint says
        // (`technique::inspect`), not as far as the weapon.
        if action.reach != Reach::Contact || self.via.is_some() {
            return None;
        }
        let world = &state.world;
        let at = |entity| world.get::<&Position>(entity).ok().map(|pos| *pos);
        let (from, to) = (at(self.attacker)?, at(self.target)?);
        let apart = (from.x - to.x).abs().max((from.y - to.y).abs());
        (apart > weapon_reach(world, self.dice.weapon))
            .then(|| state.blueprints.reasons().out_of_reach())
    }

    /// A consequence: the bump or technique that struck it has paid.
    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, state: &GameState) -> Odds {
        combat::base_odds(state, &self.dice, self.attacker, self.target).0
    }

    fn settle(&self, state: &GameState, odds: Odds) -> Odds {
        combat::sure_into_opening(state, self, odds)
    }

    fn act(self, state: &mut GameState, action: &Action, asked: Asked<Odds>) -> Struck {
        let Strike {
            attacker,
            target,
            dice,
            ..
        } = self;
        let odds = asked.ask;
        let means = state.blueprints.means();
        let (rolls, melee, hurt) = (
            means.rolls(&action.means),
            means.melee(&action.means),
            means.hurt(&action.means),
        );
        // A strike whose means does not roll lands without a roll, a line or a
        // why: a cast says what it did.
        let outcome = if rolls {
            let why = combat::explain(&odds, &combat::reasons(state, &self, &asked));
            let outcome = combat::resolve(&mut state.rngs.combat, &odds);
            combat::announce(state, attacker, target, outcome, &why);
            crate::telling::ledger::blow(state, attacker, target, odds.hit_bp, outcome);
            outcome
        } else {
            Outcome::Hit
        };
        // A blow turned aside leaves its striker open. Here, not in `announce`:
        // a shot turned aside costs the archer no footing.
        if let Outcome::Deflected(_) = outcome
            && melee
        {
            crate::effect::unbalance(state, attacker);
        }
        // A miss wakes a sleeper too; a hit's damage would anyway.
        if rolls {
            crate::sleep::harmed(state, target);
        }
        // A blow that lands is weighed with its damage (`Damage`'s Do); one that
        // does not is light. A missile has no blow to show.
        if melee && !matches!(outcome, Outcome::Hit | Outcome::Graze) {
            fx::strike(state, attacker, target, fx::Weight::Light);
        }
        let mut crit = false;
        if let Outcome::Hit | Outcome::Graze = outcome {
            let hit = combat::roll_strike(&mut state.rngs.combat, dice);
            // Only a hit can be critical, and only a chance above zero draws.
            crit = outcome == Outcome::Hit
                && odds.crit_bp > 0
                && state.rngs.combat.random_range(0..BASIS_POINTS) < u64::from(odds.crit_bp);
            // Any blow that hits an opening pays into it and spends it, read at
            // the hit (ADR 0036). An opening is always hit fully, so a graze
            // here found none.
            let bonus = (outcome == Outcome::Hit)
                .then(|| crate::effect::pay(state, target, dice.spends))
                .flatten();
            let opened = bonus.is_some();
            let pct = |pct: u32| i32::try_from(pct).unwrap_or(0);
            let amount = BlowMods {
                damage_pct: self.damage_pct
                    + pct(bonus.unwrap_or(0))
                    + if crit { pct(odds.crit_pct) } else { 0 },
                ..BlowMods::default()
            }
            .scale(hit.amount);
            let graze = outcome == Outcome::Graze;
            // Missile and spell damage stay untyped for `OnHit`: only a melee
            // cause fires it. The means says which cause it leaves.
            let cause = match hurt {
                HurtBy::Blow => DamageCause::Melee {
                    attacker,
                    types: hit.types,
                    graze,
                    opened,
                },
                HurtBy::Spell => DamageCause::Spell {
                    caster: attacker,
                    types: hit.types,
                },
                HurtBy::Shot => DamageCause::Ranged {
                    attacker,
                    types: hit.types,
                },
            };
            state.commands.push_back(
                Damage {
                    target,
                    amount: if graze { amount / 2 } else { amount },
                    cause,
                }
                .into(),
            );
        }
        // An aimed full hit makes an opening (a drawn launcher's); a dead
        // target is skipped by the queue.
        if dice.aimed && outcome == Outcome::Hit {
            crate::effect::unbalance(state, target);
        }
        // Only a fight teaches: hitting a friend or a summon of your own does
        // not. A cast trains once, for all it caught, in its own Do.
        if rolls && side::enemies(&state.world, attacker, target) {
            skill::after_blow(
                state,
                (attacker, target),
                &action.skills,
                &odds,
                outcome,
                self.xp_pct,
            );
        }
        Struck { outcome, crit }
    }
}

/// Runs `strike` through its bracket now, inside the Do of what caused it
/// (`cause`), so the caller reads how it landed (a bump's shove, a
/// technique's or spell's riders). `None` if it was refused or interrupted.
pub(crate) fn run(state: &mut GameState, strike: Strike, cause: Option<Cause>) -> Option<Struck> {
    let id = state.turn.next_id();
    crate::command::bracket(state, strike, cause);
    match state.turn.exit::<Strike>(id)? {
        Exit::Did(struck) => Some(struck),
        Exit::Refused(_) | Exit::Interrupted => None,
    }
}

impl From<Strike> for Command {
    fn from(verb: Strike) -> Self {
        Command::Strike(verb, None)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::ops::ControlFlow;
    use std::rc::Rc;

    use super::*;
    use crate::action::{Consider, Done, Exit};
    use crate::combat::CERTAIN;
    use crate::entity::Health;
    use crate::event::Side;
    use crate::prio;
    use crate::state::tests::bare_state;
    use crate::testkit::{sure_hits, thing};

    /// Test part: its holder's hits are all critical, for double damage.
    #[derive(Debug, Clone, Copy)]
    struct Keen;

    /// Test part: its holder dodges every blow perfectly.
    #[derive(Debug, Clone, Copy)]
    struct Slippery;

    /// The player, with natural 4-4, and a 1000 HP dummy beside them.
    fn duel() -> (GameState, Entity) {
        let mut state = bare_state();
        let player = state.player;
        state
            .world
            .insert_one(player, crate::entity::Melee { min: 4, max: 4 })
            .unwrap();
        let dummy = thing("dummy")
            .health(1000)
            .hostile()
            .at(2, 1)
            .make(&mut state);
        (state, dummy)
    }

    fn strike(state: &GameState, target: Entity) -> Strike {
        let dice = combat::strike(&state.world, state.blueprints.skills(), state.player).unwrap();
        Strike::of(state.player, target, dice)
    }

    fn health(state: &GameState, who: Entity) -> i32 {
        state.world.get::<&Health>(who).unwrap().current
    }

    #[test]
    fn a_strike_that_lands_pushes_its_damage() {
        let (mut state, dummy) = duel();
        let player = state.player;
        sure_hits(&mut state, player);
        state.run(strike(&state, dummy).into());
        assert_eq!(health(&state, dummy), 1000 - 4);
    }

    /// A means the content adds that does not roll, and a thing that
    /// delivers by it.
    fn psionic(state: &mut GameState) -> Entity {
        use crate::entity::Delivers;
        use crate::means::MeansTable;
        state
            .blueprints
            .set_means(MeansTable::listing(&[("Psionic", false, HurtBy::Shot)]));
        thing("focus")
            .with(Delivers(vec!["Psionic".into()]))
            .make(state)
    }

    #[test]
    fn a_means_from_data_that_does_not_roll_always_lands() {
        let (mut state, dummy) = duel();
        // Odds that would never land a blow, and a dodge that never fails.
        state.world.insert_one(dummy, Slippery).unwrap();
        state
            .events
            .on::<Consider<Strike>, Slippery>(prio::TEST_PART, Side::On, |_, _, mut ev| {
                ev.ask.hit_bp = 0;
                ev.ask.perfect_bp = CERTAIN;
                ControlFlow::Continue(ev)
            });
        let focus = psionic(&mut state);
        let mut plain = state.rngs.combat.clone();
        let _ = rand::RngExt::random_range(&mut plain, 4..=4);
        let focused = Strike {
            via: Some(focus),
            ..strike(&state, dummy)
        };
        assert!(!state.blueprints.means().rolls(&focused.how(&state).means));
        state.run(focused.into());
        assert_eq!(health(&state, dummy), 1000 - 4, "it landed, odds ignored");
        assert_eq!(state.rngs.combat, plain, "no odds were drawn, only damage");
        // The same strike by its default means is dodged.
        state.run(strike(&state, dummy).into());
        assert_eq!(
            health(&state, dummy),
            1000 - 4,
            "a blow rolls and is dodged"
        );
    }

    #[test]
    fn a_crit_adds_its_percent_and_draws_only_when_it_can_happen() {
        let (mut state, dummy) = duel();
        let player = state.player;
        sure_hits(&mut state, player);
        state.world.insert_one(player, Keen).unwrap();
        state
            .events
            .on::<Consider<Strike>, Keen>(prio::TEST_PART, Side::Actor, |_, _, mut ev| {
                ev.ask.crit_bp = CERTAIN;
                ev.ask.crit_pct = 100;
                ControlFlow::Continue(ev)
            });
        state.run(strike(&state, dummy).into());
        assert_eq!(health(&state, dummy), 1000 - 8, "a crit doubles");

        // No chance, no draw: a plain strike draws only its damage.
        let _ = state.world.remove_one::<Keen>(player);
        let mut plain = state.rngs.combat.clone();
        let _ = rand::RngExt::random_range(&mut plain, 4..=4);
        state.run(strike(&state, dummy).into());
        assert_eq!(state.rngs.combat, plain);
    }

    #[test]
    fn its_done_tells_the_defender_how_it_landed() {
        let (mut state, dummy) = duel();
        state.world.insert_one(dummy, Slippery).unwrap();
        let heard = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&heard);
        state
            .events
            .on::<Consider<Strike>, Slippery>(prio::TEST_PART, Side::On, |_, _, mut ev| {
                ev.ask.hit_bp = 0;
                ev.ask.perfect_bp = CERTAIN;
                ControlFlow::Continue(ev)
            })
            .on::<Done<Strike>, Slippery>(prio::TEST_PART, Side::On, move |_, _, ev| {
                log.borrow_mut().push(ev.exit);
                ControlFlow::Continue(ev)
            });
        state.run(strike(&state, dummy).into());
        assert_eq!(
            *heard.borrow(),
            [Exit::Did(Struck {
                outcome: Outcome::PerfectDodge,
                crit: false
            })]
        );
        assert_eq!(health(&state, dummy), 1000);
    }

    #[test]
    fn a_strike_at_the_gone_is_interrupted_and_draws_nothing() {
        let (mut state, dummy) = duel();
        let verb = strike(&state, dummy);
        state.world.despawn(dummy).unwrap();
        let before = state.rngs.combat.clone();
        let id = state.turn.next_id();
        crate::command::bracket(&mut state, verb, None);
        assert_eq!(state.turn.exit::<Strike>(id), Some(Exit::Interrupted));
        assert_eq!(state.rngs.combat, before);
    }
}
