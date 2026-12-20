//! The `Strike` verb: one attack at one creature (ADR 0037). Its Consider is
//! where parts shape the odds (`combat::Odds`), its Do rolls how it lands and
//! the crit, pays the opening and pushes `Damage`, and its Done is where parts
//! answer how it landed (a riposte on a perfect dodge). A bump, and a
//! technique's blow, run one each through `combat::blow`.

use hecs::Entity;
use rand::RngExt;

use crate::action::{Action, Asked, Cause, Exit, How, On, Reach, Rules, Verb};
use crate::base::resolve::{Mutate, Resolve};
use crate::blueprint::Blueprints;
use crate::combat::{self, BlowMods, Dice, Odds, Outcome};
use crate::command::{Command, DamageCause};
use crate::damage::Damage;
use crate::effect::BASIS_POINTS;
use crate::entity::{Position, Reaches};
use crate::fx;
use crate::map::Tile;
use crate::means::{HurtBy, Means, MeansId};
use crate::reason::ReasonId;
use crate::side;
use crate::skill::{self, Launch, SkillId};
use crate::spell;
use crate::state::{GameState, Reads};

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
    pub(crate) fn how_in(&self, reads: Reads<'_>, blueprints: &Blueprints) -> How {
        let means = self.means_in(reads, blueprints);
        // A means that always lands is a cast: its skills are the spell's,
        // and it is done with the spell itself.
        let (skills, with) = if blueprints.means().rolls(&means) {
            (self.roll_skills(reads, blueprints), self.done_with())
        } else {
            (self.cast_skills(reads, blueprints), self.via)
        };
        How {
            means,
            reach: self.reach,
            skills,
            with,
        }
    }

    fn means_in(&self, reads: Reads<'_>, blueprints: &Blueprints) -> Means {
        crate::means::of(
            reads,
            blueprints,
            &[self.via, self.launcher(), self.dice.weapon],
            self.means,
        )
    }

    /// The launcher it was fired from, if it was a shot.
    fn launcher(&self) -> Option<Entity> {
        match self.launch {
            Some(Launch::Fired(launcher)) => Some(launcher),
            _ => None,
        }
    }

    /// What a rolling strike is done with: the launcher, else the technique,
    /// else the weapon.
    fn done_with(&self) -> Option<Entity> {
        self.launcher().or(self.via).or(self.dice.weapon)
    }

    /// The skills a cast's strike names: the spell's.
    fn cast_skills(&self, reads: Reads<'_>, blueprints: &Blueprints) -> Vec<SkillId> {
        self.via
            .map(|spell| skill::cast(reads, blueprints.skills(), spell))
            .unwrap_or_default()
    }

    /// The skills a rolling strike uses: the technique's `uses`, else the
    /// missile's, else the weapon's.
    fn roll_skills(&self, reads: Reads<'_>, blueprints: &Blueprints) -> Vec<SkillId> {
        let uses = self.via.and_then(|technique| {
            reads
                .part::<crate::entity::Technique>(technique)
                .and_then(|technique| technique.uses.clone())
        });
        uses.unwrap_or_else(|| match self.launch {
            Some(launch) => skill::missile(reads, blueprints.skills(), launch, &self.dice),
            None => skill::melee(reads, blueprints.skills(), self.attacker, &self.dice),
        })
    }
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
        self.how_in(state.reads(), &state.blueprints)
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
        let at = |entity| state.part::<Position>(entity).map(|pos| *pos);
        let (from, to) = (at(self.attacker)?, at(self.target)?);
        let apart = (from.x - to.x).abs().max((from.y - to.y).abs());
        (apart > weapon_reach(state.reads(), self.dice.weapon) || !clear_between(state, from, to))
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
}

/// `Strike`'s rules: the Consider is the verb's own, the Do is here.
pub(crate) struct StrikeRules;

impl Rules<Strike> for StrikeRules {
    fn on(verb: &Strike, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &Strike, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &Strike, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &Strike, state: &GameState) -> Odds {
        verb.ask(state)
    }
    fn settle(verb: &Strike, state: &GameState, ask: Odds) -> Odds {
        verb.settle(state, ask)
    }
    fn unreachable(
        verb: &Strike,
        state: &GameState,
        action: &Action,
        ask: &Odds,
    ) -> Option<ReasonId> {
        verb.unreachable(state, action, ask)
    }
    fn provokes(
        _verb: &Strike,
        _state: &GameState,
        _ask: &Odds,
    ) -> Option<crate::opportunity::Provoked> {
        None
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "11e: StrikeRules reaches effect/skill helpers that still take GameState; tracked by scripts/state-mut.tsv"
    )]
    fn act(verb: Strike, r: &mut Resolve<'_>, action: &Action, asked: Asked<Odds>) -> Struck {
        let odds = asked.ask;
        let means = r.state().blueprints.means();
        let (rolls, melee, hurt) = (
            means.rolls(&action.means),
            means.melee(&action.means),
            means.hurt(&action.means),
        );
        let outcome = verb.land(r, &asked, rolls, melee);
        let crit = if matches!(outcome, Outcome::Hit | Outcome::Graze) {
            verb.deal(r, odds, outcome, hurt)
        } else {
            false
        };
        // An aimed full hit makes an opening (a drawn launcher's); a dead
        // target is skipped by the queue.
        if verb.dice.aimed && outcome == Outcome::Hit {
            crate::effect::unbalance(r.state_mut(), verb.target);
        }
        // Only a fight teaches: hitting a friend or a summon of your own does
        // not. A cast trains once, for all it caught, in its own Do.
        if rolls && side::enemies(r.reads(), verb.attacker, verb.target) {
            skill::after_blow(
                r.state_mut(),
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

impl Strike {
    /// How it lands: the odds rolled (or a sure hit for a means that does not
    /// roll), announced and marked, and what a failed blow leaves behind.
    #[expect(
        clippy::disallowed_methods,
        reason = "11e: strike landing's ledger/combat helpers still take GameState; tracked by scripts/state-mut.tsv"
    )]
    fn land(&self, r: &mut Resolve<'_>, asked: &Asked<Odds>, rolls: bool, melee: bool) -> Outcome {
        let state = r.state_mut();
        // A strike whose means does not roll lands without a roll, a line or a
        // why: a cast says what it did.
        if !rolls {
            return Outcome::Hit;
        }
        let odds = asked.ask;
        let why = combat::explain(&odds, &combat::reasons(state, self, asked));
        let outcome = combat::resolve(&mut state.rngs.combat, &odds);
        combat::announce(state, self.attacker, self.target, outcome, &why);
        crate::telling::ledger::blow(state, self.attacker, self.target, odds.hit_bp, outcome);
        // A blow turned aside leaves its striker open. Here, not in `announce`:
        // a shot turned aside costs the archer no footing.
        if let Outcome::Deflected(_) | Outcome::Blocked(_) = outcome
            && melee
        {
            crate::effect::unbalance(state, self.attacker);
        }
        // A blow that lands is weighed with its damage (`Damage`'s Do); one that
        // does not is light. A missile has no blow to show.
        if melee && !matches!(outcome, Outcome::Hit | Outcome::Graze) {
            fx::strike(state, self.attacker, self.target, fx::Weight::Light);
        }
        // A miss wakes a sleeper too; a hit's damage would anyway.
        if let Some(command) = crate::sleep::harmed(state, self.target) {
            r.push(command);
        }
        outcome
    }

    /// Its damage, if it landed: the dice rolled, a hit's crit and opening
    /// applied, and the `Damage` pushed with the cause its means leaves.
    /// Whether the hit was critical.
    #[expect(
        clippy::disallowed_methods,
        reason = "11e: strike damage's effect helpers still take GameState; tracked by scripts/state-mut.tsv"
    )]
    fn deal(&self, r: &mut Resolve<'_>, odds: Odds, outcome: Outcome, hurt: HurtBy) -> bool {
        let state = r.state_mut();
        let dice = self.dice;
        let hit = combat::roll_strike(&mut state.rngs.combat, dice);
        // Only a hit can be critical, and only a chance above zero draws.
        let crit = outcome == Outcome::Hit
            && odds.crit_bp > 0
            && state.rngs.combat.random_range(0..BASIS_POINTS) < u64::from(odds.crit_bp);
        // Any blow that hits an opening pays into it and spends it, read at
        // the hit (ADR 0036). An opening is always hit fully, so a graze
        // here found none.
        let bonus = (outcome == Outcome::Hit)
            .then(|| crate::effect::pay(state, self.target, dice.spends))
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
                attacker: self.attacker,
                types: hit.types,
                graze,
                opened,
            },
            HurtBy::Spell => DamageCause::Spell {
                caster: self.attacker,
                types: hit.types,
            },
            HurtBy::Shot => DamageCause::Ranged {
                attacker: self.attacker,
                types: hit.types,
            },
        };
        state.commands.push_back(
            Damage {
                target: self.target,
                amount: if graze { amount / 2 } else { amount },
                cause,
            }
            .into(),
        );
        crit
    }
}

/// Runs `strike` through its bracket now, inside the Do of what caused it
/// (`cause`), so the caller reads how it landed (a bump's shove, a
/// technique's or spell's riders). `None` if it was refused or interrupted.
pub(crate) fn run(state: &mut GameState, strike: Strike, cause: Option<Cause>) -> Option<Struck> {
    let id = state.turn.next_id();
    crate::command::bracket_with::<_, StrikeRules>(state, strike, cause);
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
mod tests;
