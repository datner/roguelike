//! The `Strike` verb: one attack at one creature (ADR 0037). Its Consider is
//! where parts shape the odds (`combat::Odds`), its Do rolls how it lands and
//! the crit, pays the opening and pushes `Damage`, and its Done is where parts
//! answer how it landed (a riposte on a perfect dodge). A bump, and a
//! technique's blow, run one each through `combat::blow`.

use hecs::Entity;
use rand::RngExt;

use crate::action::{Action, Asked, Cause, Exit, How, On, Reach, Rules};
use crate::base::resolve::{Mutate, Resolve};
use crate::blueprint::Blueprints;
use crate::combat::{self, BlowMods, Odds, Outcome};
use crate::command::{Command, DamageCause};
use crate::damage::Damage;
use crate::effect::BASIS_POINTS;
use crate::entity::{Position, Reaches};
use crate::fx;
use crate::map::Tile;
use crate::means::{HurtBy, Means};
use crate::reason::ReasonId;
use crate::side;
use crate::skill::{self, Launch, SkillId};
use crate::spell;
use crate::state::{GameState, Reads};

/// Its means, reach, skills and what it is done with, from the world
/// alone, so a handler building a riposte builds it as the bracket does.
/// Its means is what a part it is done with says (`Delivers`: the
/// technique, then the launcher, then the weapon), else its kind's own.
pub(crate) fn how_in(strike: &Strike, reads: Reads<'_>, blueprints: &Blueprints) -> How {
    let means = means_in(strike, reads, blueprints);
    // A means that always lands is a cast: its skills are the spell's,
    // and it is done with the spell itself.
    let (skills, with) = if blueprints.means().rolls(&means) {
        (roll_skills(strike, reads, blueprints), done_with(strike))
    } else {
        (cast_skills(strike, reads, blueprints), strike.via)
    };
    How {
        means,
        reach: strike.reach,
        skills,
        with,
    }
}

fn means_in(strike: &Strike, reads: Reads<'_>, blueprints: &Blueprints) -> Means {
    crate::means::of(
        reads,
        blueprints,
        &[strike.via, launcher(strike), strike.dice.weapon],
        strike.means,
    )
}

/// The launcher it was fired from, if it was a shot.
fn launcher(strike: &Strike) -> Option<Entity> {
    match strike.launch {
        Some(Launch::Fired(launcher)) => Some(launcher),
        _ => None,
    }
}

/// What a rolling strike is done with: the launcher, else the technique,
/// else the weapon.
fn done_with(strike: &Strike) -> Option<Entity> {
    launcher(strike).or(strike.via).or(strike.dice.weapon)
}

/// The skills a cast's strike names: the spell's.
fn cast_skills(strike: &Strike, reads: Reads<'_>, blueprints: &Blueprints) -> Vec<SkillId> {
    strike
        .via
        .map(|spell| skill::cast(reads, blueprints.skills(), spell))
        .unwrap_or_default()
}

/// The skills a rolling strike uses: the technique's `uses`, else the
/// missile's, else the weapon's.
fn roll_skills(strike: &Strike, reads: Reads<'_>, blueprints: &Blueprints) -> Vec<SkillId> {
    let uses = strike.via.and_then(|technique| {
        reads
            .part::<crate::entity::Technique>(technique)
            .and_then(|technique| technique.uses.clone())
    });
    uses.unwrap_or_else(|| match strike.launch {
        Some(launch) => skill::missile(reads, blueprints.skills(), launch, &strike.dice),
        None => skill::melee(reads, blueprints.skills(), strike.attacker, &strike.dice),
    })
}

/// How far a weapon reaches, in tiles: its `Reaches`, else arm's length.
/// `Strikes(Through)` shapes where a blow lands (the creature behind the
/// target), never how far it is made, so it is not read here.
/// The reach rule reads it from the weapon (`Dice.weapon`), never from what
/// the strike is done `with`, which is the technique when there is one.
pub(crate) fn weapon_reach(reads: Reads<'_>, weapon: Option<Entity>) -> i32 {
    weapon
        .and_then(|weapon| reads.part::<Reaches>(weapon).map(|reaches| reaches.0))
        .map_or(1, |tiles| tiles.max(1))
}

/// Whether a strike across `reach` tiles from `from` to `to` is clear: a
/// reach beyond arm's length must be along a line with no creature or wall on
/// the tiles between, as a `Lunge` needs (a spear cannot strike past a man).
fn clear_between(state: &GameState, from: Position, to: Position) -> bool {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let apart = dx.abs().max(dy.abs());
    if apart <= 1 {
        return true;
    }
    if dx != 0 && dy != 0 && dx.abs() != dy.abs() {
        return false;
    }
    let step = (dx.signum(), dy.signum());
    (1..apart).all(|k| {
        let tile = (from.x + step.0 * k, from.y + step.1 * k);
        Tile::is_open(state.map.get(tile.0, tile.1)) && !spell::occupied(state.reads(), tile)
    })
}

pub(crate) use crate::base::strike::Struck;

pub(crate) use crate::base::strike::Strike;

/// `Strike`'s rules: the Consider is the verb's own, the Do is here.
pub(crate) struct StrikeRules;

impl Rules<Strike> for StrikeRules {
    fn on(verb: &Strike, _state: &GameState) -> On {
        On::Creature(verb.target)
    }
    fn how(verb: &Strike, state: &GameState) -> How {
        how_in(verb, state.reads(), &state.blueprints)
    }
    /// A consequence: the bump or technique that struck it has paid.
    fn cost(_verb: &Strike, _state: &GameState) -> Option<i64> {
        None
    }
    fn ask(verb: &Strike, state: &GameState) -> Odds {
        combat::base_odds(state, &verb.dice, verb.attacker, verb.target).0
    }
    fn settle(verb: &Strike, state: &GameState, ask: Odds) -> Odds {
        combat::sure_into_opening(state, verb, ask)
    }
    /// A contact strike at a creature beyond its weapon's reach is refused:
    /// the riposte, or anything else that strikes from where it stands, never
    /// lands across a room.
    fn unreachable(
        verb: &Strike,
        state: &GameState,
        action: &Action,
        _ask: &Odds,
    ) -> Option<ReasonId> {
        // A technique's blow reaches as far as its own footprint says
        // (`technique::inspect`), not as far as the weapon.
        if action.reach != Reach::Contact || verb.via.is_some() {
            return None;
        }
        let at = |entity| state.part::<Position>(entity).map(|pos| *pos);
        let (from, to) = (at(verb.attacker)?, at(verb.target)?);
        let apart = (from.x - to.x).abs().max((from.y - to.y).abs());
        (apart > weapon_reach(state.reads(), verb.dice.weapon) || !clear_between(state, from, to))
            .then(|| state.blueprints.reasons().out_of_reach())
    }
    fn provokes(
        _verb: &Strike,
        _state: &GameState,
        _ask: &Odds,
    ) -> Option<crate::opportunity::Provoked> {
        None
    }

    fn act(verb: Strike, r: &mut Resolve<'_>, action: &Action, asked: Asked<Odds>) -> Struck {
        let odds = asked.ask;
        let means = r.state().blueprints.means();
        let (rolls, melee, hurt) = (
            means.rolls(&action.means),
            means.melee(&action.means),
            means.hurt(&action.means),
        );
        let outcome = land(&verb, r, &asked, rolls, melee);
        let crit = if matches!(outcome, Outcome::Hit | Outcome::Graze) {
            deal(&verb, r, odds, outcome, hurt)
        } else {
            false
        };
        // An aimed full hit makes an opening (a drawn launcher's); a dead
        // target is skipped by the queue.
        if verb.dice.aimed && outcome == Outcome::Hit {
            crate::effect::unbalance_resolve(r, verb.target);
        }
        // Only a fight teaches: hitting a friend or a summon of your own does
        // not. A cast trains once, for all it caught, in its own Do.
        if rolls && side::enemies(r.reads(), verb.attacker, verb.target) {
            skill::after_blow_resolve(
                r,
                (verb.attacker, verb.target),
                &action.skills,
                &odds,
                outcome,
                verb.xp_pct,
            );
        }
        Struck { outcome, crit }
    }
}

/// How it lands: the odds rolled (or a sure hit for a means that does not
/// roll), announced and marked, and what a failed blow leaves behind.
fn land(
    strike: &Strike,
    r: &mut Resolve<'_>,
    asked: &Asked<Odds>,
    rolls: bool,
    melee: bool,
) -> Outcome {
    // A strike whose means does not roll lands without a roll, a line or a
    // why: a cast says what it did.
    if !rolls {
        return Outcome::Hit;
    }
    let odds = asked.ask;
    let why = combat::explain(&odds, &combat::reasons(r.state(), strike, asked));
    let outcome = combat::resolve(&mut r.beside().rngs.combat, &odds);
    combat::announce(r, strike.attacker, strike.target, outcome, &why);
    crate::telling::ledger::blow_resolve(r, strike.attacker, strike.target, odds.hit_bp, outcome);
    // A blow turned aside leaves its striker open. Here, not in `announce`:
    // a shot turned aside costs the archer no footing.
    if let Outcome::Deflected(_) | Outcome::Blocked(_) = outcome
        && melee
    {
        crate::effect::unbalance_resolve(r, strike.attacker);
    }
    // A blow that lands is weighed with its damage (`Damage`'s Do); one that
    // does not is light. A missile has no blow to show.
    if melee && !matches!(outcome, Outcome::Hit | Outcome::Graze) {
        fx::strike_resolve(r, strike.attacker, strike.target, fx::Weight::Light);
    }
    // A miss wakes a sleeper too; a hit's damage would anyway.
    if let Some(command) = crate::sleep::harmed(r.state(), strike.target) {
        r.push(command);
    }
    outcome
}

/// Its damage, if it landed: the dice rolled, a hit's crit and opening
/// applied, and the `Damage` pushed with the cause its means leaves.
/// Whether the hit was critical.
fn deal(strike: &Strike, r: &mut Resolve<'_>, odds: Odds, outcome: Outcome, hurt: HurtBy) -> bool {
    let dice = strike.dice;
    let hit = combat::roll_strike(&mut r.beside().rngs.combat, dice);
    // Only a hit can be critical, and only a chance above zero draws.
    let crit = outcome == Outcome::Hit
        && odds.crit_bp > 0
        && r.beside().rngs.combat.random_range(0..BASIS_POINTS) < u64::from(odds.crit_bp);
    // Any blow that hits an opening pays into it and spends it, read at
    // the hit (ADR 0036). An opening is always hit fully, so a graze
    // here found none.
    let bonus = (outcome == Outcome::Hit)
        .then(|| crate::effect::pay_resolve(r, strike.target, dice.spends))
        .flatten();
    let opened = bonus.is_some();
    let pct = |pct: u32| i32::try_from(pct).unwrap_or(0);
    let amount = BlowMods {
        damage_pct: strike.damage_pct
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
            attacker: strike.attacker,
            types: hit.types,
            graze,
            opened,
        },
        HurtBy::Spell => DamageCause::Spell {
            caster: strike.attacker,
            types: hit.types,
        },
        HurtBy::Shot => DamageCause::Ranged {
            attacker: strike.attacker,
            types: hit.types,
        },
    };
    r.push(
        Damage {
            target: strike.target,
            amount: if graze { amount / 2 } else { amount },
            cause,
        }
        .into(),
    );
    crit
}

/// Runs `strike` through its bracket now, inside the Do of what caused it
/// (`cause`), so the caller reads how it landed (a bump's shove, a
/// technique's or spell's riders). `None` if it was refused or interrupted.
#[cfg(test)]
pub(crate) fn run(state: &mut GameState, strike: Strike, cause: Option<Cause>) -> Option<Struck> {
    let id = state.turn.next_id();
    crate::command::bracket_with::<_, StrikeRules>(state, strike, cause);
    match state.turn.exit::<Strike>(id)? {
        Exit::Did(struck) => Some(struck),
        Exit::Refused(_) | Exit::Interrupted => None,
    }
}

/// `run` through the applier's capability.
pub(crate) fn run_resolve(
    r: &mut Resolve<'_>,
    strike: Strike,
    cause: Option<Cause>,
) -> Option<Struck> {
    let id = r.next_action_id();
    crate::command::bracket_with_resolve::<_, StrikeRules>(r, strike, cause);
    match r.state().turn.exit::<Strike>(id)? {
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
mod tests;
