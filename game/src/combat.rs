//! Combat handlers, odds and rolls: what `Strike` (`strike.rs`) asks and rolls,
//! shared by the Do and the side-effect-free preview (`odds`).

use std::ops::ControlFlow;

use hecs::Entity;
use rand::RngExt;
use rand_pcg::Pcg64;

use crate::action::{Asked, Cause, Consider, Done, Exit, Reach};
use crate::base::resolve::{Mutate, Resolve};
use crate::command::DamageCause;
use crate::damage::Damage;
use crate::effect::BASIS_POINTS;
use crate::entity::{
    Armor, Block, Braced, DamageTypeId, DamageTypes, Deflect, Footwork, Graze, Health, Launcher,
    Melee, Natural, OnHit, Projectile, Spends, Stat, Stats, Throwable, Weapon,
};
use crate::equipment::equipped;
use crate::event::{Ctx, EventRegistry, Side};
use crate::fx::{self, Fx};
use crate::grammar::{Subject, capitalize};
use crate::prio;
use crate::side;
use crate::skill::{self, Launch, SkillBook, SkillId};
use crate::state::{GameState, Reads};
use crate::strike::Strike;
use crate::verbs::ApplyEffect;

pub(crate) fn register(registry: &mut EventRegistry) {
    registry.on(prio::ARMOR, Side::On, armor_reduces_damage);
    registry.on(prio::BRACE, Side::On, brace_doubles_armor);
    registry.on(prio::ON_HIT, Side::Actor, on_hit_applies_effects);
    registry.on(prio::BRACE, Side::On, brace_is_spent_by_the_blow);
    registry.on(prio::FOOTWORK, Side::On, footwork_steadies_dodges);
}

/// A braced creature counts the armor it has gathered twice against a blow
/// (after `armor_reduces_damage`, so every worn piece is in the sum). Effect
/// damage has no kind and passes either way.
fn brace_doubles_armor(
    _ctx: &mut Ctx<'_>,
    _: &Braced,
    mut ev: Consider<Damage>,
) -> ControlFlow<Consider<Damage>, Consider<Damage>> {
    ev.ask.armor = ev.ask.armor.plus(ev.ask.armor);
    ControlFlow::Continue(ev)
}

/// The blow a braced creature was braced for spends the brace; if armor soaked
/// all of it, its striker is left open (`effect::unbalance`'s effect, queued
/// here since a handler can only emit commands).
fn brace_is_spent_by_the_blow(
    ctx: &mut Ctx<'_>,
    _: &Braced,
    ev: Done<Damage>,
) -> ControlFlow<Done<Damage>, Done<Damage>> {
    let Damage { target, cause, .. } = ev.verb;
    let striker = match cause {
        DamageCause::Melee { attacker, .. } | DamageCause::Ranged { attacker, .. } => attacker,
        _ => return ControlFlow::Continue(ev),
    };
    ctx.out.push(
        crate::verbs::ModifyDuration {
            effect: ctx.holder,
            change: crate::effect::DurationChange::ScaleRemaining(0),
        }
        .into(),
    );
    let soaked = matches!(ev.exit, Exit::Did(0));
    if soaked
        && target != striker
        && let Some(reeling) = ctx.blueprints.id("OffBalance")
    {
        ctx.out.push(
            ApplyEffect {
                target: striker,
                blueprint: reeling,
                giver: None,
            }
            .into(),
        );
    }
    ControlFlow::Continue(ev)
}

/// A melee blow that dealt damage rolls every entry on the combat stream, even
/// at 0 or 10 000 bp, so the number of draws per hit doesn't depend on the
/// chances. A graze still rolls every entry but applies only those `on_graze`.
/// Only a melee means counts, read from the action that caused the damage
/// (the `Strike`, through `ctx.turn`; the `Damage` verb knows no means): a
/// shot or a spell never triggers its giver's on-hit parts, nor does an
/// effect's or a fall's damage, and armor that absorbs the whole blow stops
/// its poison too, since nothing was dealt.
fn on_hit_applies_effects(
    ctx: &mut Ctx<'_>,
    on_hit: &OnHit,
    ev: Done<Damage>,
) -> ControlFlow<Done<Damage>, Done<Damage>> {
    let Damage { target, cause, .. } = ev.verb;
    let melee = ctx
        .turn
        .action(ev.action)
        .and_then(|action| action.cause)
        .and_then(|cause| ctx.turn.action(cause))
        .is_some_and(|struck| ctx.blueprints.means().melee(&struck.means));
    if !melee || !matches!(ev.exit, Exit::Did(dealt) if dealt > 0) {
        return ControlFlow::Continue(ev);
    }
    let graze = cause.grazed();
    // Only a melee blow gets here, so the giver is whoever struck.
    let attacker = match cause {
        DamageCause::Melee { attacker, .. } => Some(attacker),
        _ => None,
    };
    for entry in &on_hit.0 {
        let rolled = ctx
            .rng(crate::rng::Stream::Combat)
            .random_range(0..BASIS_POINTS)
            < u64::from(entry.chance_bp);
        if rolled && (entry.on_graze || !graze) {
            ctx.out.push(
                ApplyEffect {
                    target,
                    blueprint: entry.effect,
                    giver: attacker,
                }
                .into(),
            );
        }
    }
    ControlFlow::Continue(ev)
}

/// A defender with `Footwork` dodges perfectly more often, a strike whose
/// means rolls (melee and missile, not a means that always lands: there is
/// no dodge to steady).
fn footwork_steadies_dodges(
    ctx: &mut Ctx<'_>,
    footwork: &Footwork,
    mut ev: Consider<Strike>,
) -> ControlFlow<Consider<Strike>, Consider<Strike>> {
    let rolls = ctx
        .during
        .is_some_and(|action| ctx.blueprints.means().rolls(&action.means));
    if !rolls {
        return ControlFlow::Continue(ev);
    }
    ev.ask.perfect_bp = ev.ask.perfect_bp.saturating_add(footwork.perfect_bp);
    ControlFlow::Continue(ev)
}

/// Each worn piece adds its resistance; the total is applied once, per kind,
/// in `Taken::dealt`. Effect damage such as bleeding is of no kind, so it
/// passes: armor stops blows, not what is already inside.
fn armor_reduces_damage(
    _ctx: &mut Ctx<'_>,
    armor: &Armor,
    mut ev: Consider<Damage>,
) -> ControlFlow<Consider<Damage>, Consider<Damage>> {
    ev.ask.armor = ev.ask.armor.plus(*armor);
    ControlFlow::Continue(ev)
}

/// How `attacker` hits in melee: the dice and the stat bonus added to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Dice {
    pub min: i32,
    pub max: i32,
    pub bonus: i32,
    pub types: DamageTypes,
    /// The equipped weapon used (not for natural `Melee`), or the missile.
    pub weapon: Option<Entity>,
    /// The attacker's effective skill level at it (ADR 0017).
    pub level: u32,
    /// What its hit chance is reckoned from: `level` plus the stat modifier.
    pub accuracy: i32,
    /// A shot's launcher holds steady this many tiles; each tile beyond takes
    /// `FALLOFF_BP` off the hit chance. `None` for blows, throws and spells.
    pub steady: Option<i32>,
    /// Shot with an enemy beside the shooter: a bow wants room to draw.
    pub point_blank: bool,
    /// Drawn on the move: shot soon after another, with a step between.
    pub snap: bool,
    /// Loosed while the shooter's draw holds (docs/plans/ranged.md).
    pub aimed: bool,
    /// Percent more damage into an opening (`Spends`), from the blow's mods; 0 for
    /// what spends nothing, and for every missile.
    pub spends: u32,
}

impl Dice {
    /// The dice of one blow or missile, before skills: every field a strike's
    /// own (level, accuracy, draw state) starts at nothing.
    pub(crate) fn new(
        (min, max): (i32, i32),
        bonus: i32,
        types: DamageTypes,
        weapon: Option<Entity>,
    ) -> Self {
        Self {
            min,
            max,
            bonus,
            types,
            weapon,
            level: 0,
            accuracy: 0,
            steady: None,
            point_blank: false,
            snap: false,
            aimed: false,
            spends: 0,
        }
    }

    /// Lowest and highest damage before armor; never negative.
    pub fn range(self) -> (i32, i32) {
        let max = self.max.max(self.min);
        (
            self.aim_damage((self.min + self.bonus).max(0)),
            self.aim_damage((max + self.bonus).max(0)),
        )
    }

    /// `amount` with an aimed shot's `AIMED_PCT` more.
    fn aim_damage(self, amount: i32) -> i32 {
        if self.aimed {
            amount * (100 + AIMED_PCT) / 100
        } else {
            amount
        }
    }
}

/// The equipped `Weapon` on the lowest-numbered body part, else natural
/// `Melee` (a Strength, blunt weapon); `None` if `attacker` has neither. The
/// wielder's `Stats` modifier for the weapon's stat, plus the damage bonus of
/// their skill level at this strike (ADR 0017), is the bonus.
pub(crate) fn strike(reads: Reads<'_>, skills: &SkillBook, attacker: Entity) -> Option<Dice> {
    blow_strike(reads, skills, attacker, &BlowMods::default()).map(|(strike, _)| strike)
}

/// `strike` shifted by `mods`, with the skills it uses: the weapon's
/// (`skill::melee`), or `mods.uses` instead. An unarmed blow skips what is
/// wielded for the natural `Melee`.
pub(crate) fn blow_strike(
    reads: Reads<'_>,
    skills: &SkillBook,
    attacker: Entity,
    mods: &BlowMods,
) -> Option<(Dice, Vec<SkillId>)> {
    let mut worn = equipped(reads, attacker);
    worn.sort_by_key(|&(_, part)| part);
    let wielded = worn
        .into_iter()
        .filter(|_| !mods.unarmed)
        .find_map(|(item, _)| {
            let weapon = *reads.part::<Weapon>(item)?;
            Some((
                weapon.min,
                weapon.max,
                weapon.stat,
                weapon.types,
                Some(item),
            ))
        });
    let natural = || {
        let melee = *reads.part::<Melee>(attacker)?;
        let types = reads
            .part::<Natural>(attacker)
            .map_or(DamageTypes::single(DamageTypeId::BLUNT), |natural| {
                natural.0
            });
        Some((melee.min, melee.max, Stat::Strength, types, None))
    };
    let (min, max, stat, types, weapon) = wielded.or_else(natural)?;
    let bonus = reads
        .part::<Stats>(attacker)
        .map_or(0, |stats| stats.modifier(stat));
    let strike = Dice {
        spends: mods.spends,
        ..Dice::new((min, max), bonus, types, weapon)
    };
    let used = match mods.uses.as_deref() {
        Some(uses) => uses.to_vec(),
        None => skill::melee(reads, skills, attacker, &strike),
    };
    let mut strike = skilled(reads, skills, attacker, strike, &used);
    strike.accuracy += mods.accuracy;
    Some((strike, used))
}

/// How a technique shifts a blow (ADR 0024). The default is a plain bump.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct BlowMods {
    pub accuracy: i32,
    /// Percent added to the damage rolled; negative takes it away.
    pub damage_pct: i32,
    /// The skills the blow uses, for its level and its training, instead of
    /// the weapon's: a blow that is not plain weapon work.
    pub uses: Option<Vec<SkillId>>,
    /// Percent more the attacker learns from it.
    pub xp_pct: u32,
    /// Struck with the body, whatever is wielded (`Blow::unarmed`).
    pub unarmed: bool,
    /// Percent more damage when the target is an opening, if more than the
    /// opening's own (`Spends`, ADR 0036).
    pub spends: u32,
}

impl BlowMods {
    /// A plain bump's mods: none, but what the wielded weapon spends (the first
    /// worn `Weapon`, as `blow_strike` picks it). A weapon's `Spends` is for a
    /// bump only; a technique's blow carries its own.
    pub(crate) fn bump(reads: Reads<'_>, attacker: Entity) -> Self {
        let mut worn = equipped(reads, attacker);
        worn.sort_by_key(|&(_, part)| part);
        let spends = worn
            .into_iter()
            .find(|&(item, _)| reads.part::<Weapon>(item).is_some())
            .and_then(|(weapon, _)| reads.part::<Spends>(weapon).map(|spends| spends.0))
            .unwrap_or(0);
        Self {
            spends,
            ..Self::default()
        }
    }

    /// `amount` of damage after `damage_pct`; never negative.
    pub(crate) fn scale(&self, amount: i32) -> i32 {
        (amount * (100 + self.damage_pct) / 100).max(0)
    }
}

/// One blow from `attacker` at `target`, `via` a technique if one strikes it:
/// a `Strike` run through its bracket now (`strike::run`), so the caller
/// reads how it landed (a bump's shove, a technique's riders). A bump is a
/// blow with no mods and no `via`, and no cause; a technique's is caused by
/// its `Perform`. `None` if `attacker` has nothing to strike with, or the
/// strike was refused or interrupted.
#[cfg(test)]
pub(crate) fn blow(
    state: &mut GameState,
    attacker: Entity,
    target: Entity,
    mods: &BlowMods,
    via: Option<Entity>,
    cause: Option<Cause>,
) -> Option<Outcome> {
    blow_reaching(state, attacker, target, mods, via, cause, Reach::Contact)
}

/// `blow` through the applier's capability.
pub(crate) fn blow_resolve(
    r: &mut Resolve<'_>,
    attacker: Entity,
    target: Entity,
    mods: &BlowMods,
    via: Option<Entity>,
    cause: Option<Cause>,
) -> Option<Outcome> {
    blow_reaching_resolve(r, attacker, target, mods, via, cause, Reach::Contact)
}

/// `blow` finding its target as `reach` says: a weapon shape's second victim is
/// `Reach::Shaped`, which the weapon's reach never refuses.
#[cfg(test)]
pub(crate) fn blow_reaching(
    state: &mut GameState,
    attacker: Entity,
    target: Entity,
    mods: &BlowMods,
    via: Option<Entity>,
    cause: Option<Cause>,
    reach: Reach,
) -> Option<Outcome> {
    let (dice, _) = blow_strike(state.reads(), state.blueprints.skills(), attacker, mods)?;
    let strike = Strike {
        reach,
        via,
        damage_pct: mods.damage_pct,
        xp_pct: mods.xp_pct,
        ..Strike::of(attacker, target, dice)
    };
    crate::strike::run(state, strike, cause).map(|struck| struck.outcome)
}

/// `blow_reaching` through the applier's capability.
pub(crate) fn blow_reaching_resolve(
    r: &mut Resolve<'_>,
    attacker: Entity,
    target: Entity,
    mods: &BlowMods,
    via: Option<Entity>,
    cause: Option<Cause>,
    reach: Reach,
) -> Option<Outcome> {
    let (dice, _) = blow_strike(r.reads(), r.state().blueprints.skills(), attacker, mods)?;
    let strike = Strike {
        reach,
        via,
        damage_pct: mods.damage_pct,
        xp_pct: mods.xp_pct,
        ..Strike::of(attacker, target, dice)
    };
    crate::strike::run_resolve(r, strike, cause).map(|struck| struck.outcome)
}

/// One melee hit before armor: how much, and of which kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hit {
    pub amount: i32,
    pub types: DamageTypes,
}

/// Raw damage of one of `attacker`'s melee hits (see `strike`), or `None`
/// if it can't attack. Always exactly one draw from `rng`. Tests use it; play
/// rolls through `roll_strike`.
#[cfg(test)]
pub(crate) fn roll_melee(
    reads: Reads<'_>,
    skills: &SkillBook,
    rng: &mut Pcg64,
    attacker: Entity,
) -> Option<Hit> {
    Some(roll_strike(rng, strike(reads, skills, attacker)?))
}

/// One draw from `rng` for `strike`.
pub(crate) fn roll_strike(rng: &mut Pcg64, strike: Dice) -> Hit {
    let roll = rng.random_range(strike.min..=strike.max.max(strike.min));
    Hit {
        amount: strike.aim_damage((roll + strike.bonus).max(0)),
        types: strike.types,
    }
}

/// A certain chance, in basis points.
pub(crate) const CERTAIN: u32 = 10_000;
/// Hit chance between equals, and per point of accuracy over defence.
const EVEN_HIT_BP: i32 = 7_500;
const HIT_BP_PER_POINT: i32 = 400;
/// Hit chance never goes past these, so no blow is hopeless or sure.
const MIN_HIT_BP: i32 = 500;
/// Added to the hit chance against a defender for each enemy beside it
/// beyond the first (docs/plans/fights.md): corridors and corners matter.
const OUTNUMBERED_BP: i32 = 1_000;
/// Taken off a shot's hit chance for each tile beyond its launcher's
/// `steady` range (docs/plans/fights.md).
const FALLOFF_BP: i32 = 500;
/// Taken off a snap shot: an arrow drawn and set on the move.
const SNAP_BP: i32 = 2_000;
/// Added to an aimed shot's hit chance, and its damage in percent: a draw held.
pub(crate) const AIMED_BP: i32 = 2_000;
pub(crate) const AIMED_PCT: i32 = 50;
const MAX_HIT_BP: i32 = 9_500;
/// How often a miss grazes, for a weapon without its own `Graze`.
pub(crate) const DEFAULT_GRAZE_BP: u32 = 3_000;
/// Perfect-dodge and deflect chance per level of Poise and Deflection.
const BP_PER_DEFENCE_LEVEL: u32 = 100;

/// The chances of each way a blow can land, in basis points (ADR 0017): what
/// `Consider<Strike>` asks. Parts at the attacker (`Side::Actor`), then the
/// defender (`Side::On`), adjust them (an ability that makes every dodge
/// perfect sets `perfect_bp` to `CERTAIN`); the strike's Do rolls them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Odds {
    pub hit_bp: u32,
    /// Asked only after a miss: dodged so cleanly that no graze is rolled.
    pub perfect_bp: u32,
    /// Asked only after a miss that wasn't a perfect dodge.
    pub graze_bp: u32,
    /// Asked only of a graze, and only with a `deflector`.
    pub deflect_bp: u32,
    /// The defender's worn item that would turn a graze aside.
    pub deflector: Option<Entity>,
    /// Asked only of a hit, and only with a `blocker`.
    pub block_bp: u32,
    /// The defender's worn shield that would turn a hit aside.
    pub blocker: Option<Entity>,
    /// Asked only of a hit: the chance it is a critical one. No draw at 0,
    /// which every blow has until content gives one (ADR 0037).
    pub crit_bp: u32,
    /// Percent more damage a critical hit deals.
    pub crit_pct: u32,
}

impl Odds {
    /// The chance, out of `CERTAIN`, that the blow ends as a graze: it
    /// misses, isn't dodged perfectly, grazes, and isn't deflected.
    pub(crate) fn graze_overall_bp(&self) -> u32 {
        let not = |bp: u32| u64::from(CERTAIN - bp.min(CERTAIN));
        let deflect = if self.deflector.is_some() {
            self.deflect_bp
        } else {
            0
        };
        let chance = not(self.hit_bp)
            * not(self.perfect_bp)
            * u64::from(self.graze_bp.min(CERTAIN))
            * not(deflect)
            / u64::from(CERTAIN).pow(3);
        u32::try_from(chance).unwrap_or(CERTAIN)
    }
}

/// How a blow resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Hit,
    /// Half damage, and only on-hit effects meant for grazes.
    Graze,
    /// A graze turned aside by this worn item: nothing gets through.
    Deflected(Entity),
    /// A hit turned aside whole by this worn shield: no damage, no graze.
    Blocked(Entity),
    Miss,
    /// No graze is even rolled.
    PerfectDodge,
}

/// The odds of `dice` against `defender`: `Consider<Strike>` asked
/// (`action::preview`), so the parts have their say and nothing changes.
pub(crate) fn odds(state: &GameState, dice: &Dice, attacker: Entity, defender: Entity) -> Odds {
    odds_explained(state, dice, attacker, defender).0
}

/// One named part of a hit chance (docs/plans/legibility.md): what added it
/// and how much, in basis points. A chance's reasons add up to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    pub what: String,
    pub bp: i32,
}

/// `odds`, with the hit chance's reasons: the base (accuracy against
/// dodge), being outnumbered, each part that moved it (by its name), and the
/// limit when it clamps.
pub(crate) fn odds_explained(
    state: &GameState,
    dice: &Dice,
    attacker: Entity,
    defender: Entity,
) -> (Odds, Vec<Reason>) {
    odds_explained_by(state, dice, attacker, defender, Reach::Contact)
}

/// `odds_explained` for a blow that finds its target by `reach`: a shot's
/// preview is `Flight`, so the contact rule never refuses it.
pub(crate) fn odds_explained_by(
    state: &GameState,
    dice: &Dice,
    attacker: Entity,
    defender: Entity,
    reach: Reach,
) -> (Odds, Vec<Reason>) {
    let strike = Strike {
        reach,
        ..Strike::of(attacker, defender, *dice)
    };
    let asked = crate::action::preview(state, strike);
    let reasons = reasons(state, &strike, &asked);
    (asked.ask, reasons)
}

/// The why of a strike's settled odds: the base's reasons, then each part that
/// moved the hit chance (by its name, from the Consider's trace), then the
/// opening's sure rule. The Do and a preview build it alike.
pub(crate) fn reasons(state: &GameState, strike: &Strike, asked: &Asked<Odds>) -> Vec<Reason> {
    let (base, mut reasons) = base_odds(state, &strike.dice, strike.attacker, strike.target);

    for changed in &asked.trace {
        let bp = i64::from(changed.after.hit_bp) - i64::from(changed.before.hit_bp);
        if bp == 0 {
            continue;
        }
        // A sleeper's own bonus is its sleep, not its kind.
        let what = if state.part::<crate::entity::Dozing>(changed.by).is_some() {
            "asleep".to_string()
        } else {
            state
                .part::<crate::entity::Name>(changed.by)
                .map_or_else(|| "something".to_string(), |name| name.0.clone())
        };
        reasons.push(Reason {
            what,
            bp: i32::try_from(bp).unwrap_or(0),
        });
    }
    let before = asked
        .trace
        .last()
        .map_or(base.hit_bp, |changed| changed.after.hit_bp);
    if let Some(pct) = crate::effect::bonus(state, strike.target, strike.dice.spends) {
        reasons.push(Reason {
            what: format!("an opening: sure, +{pct}%"),
            bp: i32::try_from(asked.ask.hit_bp.saturating_sub(before)).unwrap_or(0),
        });
    }
    reasons
}

/// The odds of `strike` against `defender` before any part: the attacker's
/// accuracy against the defender's Dodge and Agility gives the hit chance;
/// the weapon, the graze chance; Poise, the perfect-dodge chance; the best
/// `Deflect` worn plus Deflection, the deflect chance. With the hit chance's
/// own reasons. `Strike`'s `ask`.
pub(crate) fn base_odds(
    state: &GameState,
    strike: &Dice,
    attacker: Entity,
    defender: Entity,
) -> (Odds, Vec<Reason>) {
    let at = |who: Entity| {
        state
            .part::<crate::entity::Position>(who)
            .map(|p| (p.x, p.y))
    };
    let core = state.blueprints.skills().core();
    let level = |skill: Option<SkillId>| {
        skill.map_or(0, |id| skill::level(skill::xp(state.reads(), defender, id)))
    };
    let dodge = i32::try_from(level(core.map(|c| c.dodge))).unwrap_or(0)
        + state
            .part::<Stats>(defender)
            .map_or(0, |stats| stats.modifier(Stat::Agility));
    let crowd = i32::try_from(outnumbered(state, defender)).unwrap_or(0);
    let base = EVEN_HIT_BP + HIT_BP_PER_POINT * (strike.accuracy - dodge);
    let beyond = strike.steady.map_or(0, |steady| {
        at(attacker)
            .zip(at(defender))
            .map_or(0, |(a, d)| (crate::ranged::distance(a, d) - steady).max(0))
    });
    let point_blank = if strike.point_blank {
        -HIT_BP_PER_POINT * crate::ranged::POINT_BLANK
    } else {
        0
    };
    let snap = if strike.snap { -SNAP_BP } else { 0 };
    let aimed = if strike.aimed { AIMED_BP } else { 0 };
    // The phase's RangedFalloff, the one place it is read: a missile (one
    // with a steady range) loses it for every tile it flies.
    let phase_falloff = match strike.steady {
        None => 0,
        Some(_) => {
            let pct = crate::phase::rule(state, attacker, |rule| match rule {
                crate::phase::Rule::RangedFalloff(pct) => Some(pct),
                _ => None,
            });
            let tiles = at(attacker)
                .zip(at(defender))
                .map_or(0, |(a, d)| crate::ranged::distance(a, d));
            -i32::try_from(pct).unwrap_or(0) * 100 * tiles
        }
    };
    // Cover: a missile (one with a steady range) across a boulder beside its
    // target.
    let cover = if strike.steady.is_some()
        && at(attacker)
            .zip(at(defender))
            .is_some_and(|(a, d)| crate::ranged::in_cover(state, a, d))
    {
        -crate::ranged::COVER_BP
    } else {
        0
    };
    let raw = base + OUTNUMBERED_BP * crowd - FALLOFF_BP * beyond
        + cover
        + point_blank
        + snap
        + aimed
        + phase_falloff;
    let hit_bp = raw.clamp(MIN_HIT_BP, MAX_HIT_BP);
    let mut reasons = vec![Reason {
        what: format!("accuracy {} against dodge {dodge}", strike.accuracy),
        bp: base,
    }];
    if crowd > 0 {
        reasons.push(Reason {
            what: format!("outnumbered by {crowd}"),
            bp: OUTNUMBERED_BP * crowd,
        });
    }
    if point_blank != 0 {
        reasons.push(Reason {
            what: "point blank".to_string(),
            bp: point_blank,
        });
    }
    if snap != 0 {
        reasons.push(Reason {
            what: "drawn on the move".to_string(),
            bp: snap,
        });
    }
    if aimed != 0 {
        reasons.push(Reason {
            what: "aimed".to_string(),
            bp: aimed,
        });
    }
    if beyond > 0 {
        reasons.push(Reason {
            what: format!("range, {beyond} past steady"),
            bp: -FALLOFF_BP * beyond,
        });
    }
    if cover != 0 {
        reasons.push(Reason {
            what: "cover".to_string(),
            bp: cover,
        });
    }
    if phase_falloff != 0 {
        let phase = crate::phase::current(state).map_or("", |phase| phase.name.as_str());
        reasons.push(Reason {
            what: format!("{phase}, over the distance"),
            bp: phase_falloff,
        });
    }
    if hit_bp != raw {
        reasons.push(Reason {
            what: "the limit".to_string(),
            bp: hit_bp - raw,
        });
    }
    let graze_bp = strike
        .weapon
        .and_then(|weapon| state.part::<Graze>(weapon).map(|graze| graze.0))
        .unwrap_or(DEFAULT_GRAZE_BP);
    let mut worn = equipped(state.reads(), defender);
    worn.sort_by_key(|&(_, part)| part);
    let deflector = worn
        .into_iter()
        .filter_map(|(item, _)| Some((state.part::<Deflect>(item)?.0, item)))
        .fold(None, |best: Option<(u32, Entity)>, (bp, item)| match best {
            Some((top, _)) if top >= bp => best,
            _ => Some((bp, item)),
        });
    let deflect_bp = deflector.map_or(0, |(bp, _)| {
        bp + BP_PER_DEFENCE_LEVEL * level(core.map(|c| c.deflection))
    });

    let blocker = equipped(state.reads(), defender)
        .into_iter()
        .filter_map(|(item, part)| Some((state.part::<Block>(item)?.0, part, item)))
        .fold(
            None,
            |best: Option<(u32, u32, Entity)>, (bp, part, item)| match best {
                Some((top, held, _)) if top > bp || (top == bp && held <= part) => best,
                _ => Some((bp, part, item)),
            },
        );
    let block_bp = blocker.map_or(0, |(bp, _, _)| {
        bp + BP_PER_DEFENCE_LEVEL * level(core.map(|c| c.shield))
    });

    let odds = Odds {
        hit_bp: u32::try_from(hit_bp).unwrap_or(0),
        perfect_bp: BP_PER_DEFENCE_LEVEL * level(core.map(|c| c.poise)),
        graze_bp,
        deflect_bp,
        deflector: deflector.map(|(_, item)| item),
        block_bp,
        blocker: blocker.map(|(_, _, item)| item),
        crit_bp: 0,
        crit_pct: 0,
    };
    (odds, reasons)
}

/// An opening is hit for sure (ADR 0036): `Strike`'s `settle`, after every
/// part has had its say, so nothing takes it away; the rest of the odds are
/// asked only after a miss.
pub(crate) fn sure_into_opening(state: &GameState, strike: &Strike, mut odds: Odds) -> Odds {
    if crate::effect::bonus(state, strike.target, strike.dice.spends).is_some() {
        odds.hit_bp = odds.hit_bp.max(CERTAIN);
        odds.perfect_bp = 0;
        odds.block_bp = 0;
    }
    odds
}

/// Whether `defender` has a `Block` shield equipped.
pub(crate) fn blocks(reads: Reads<'_>, defender: Entity) -> bool {
    equipped(reads, defender)
        .into_iter()
        .any(|(item, _)| reads.part::<Block>(item).is_some())
}

/// How many enemies stand beside `defender` beyond the first: each makes it
/// easier to hit. No facing, so this is the one positional rule. A holder
/// (`Does::Holds`, `style::holds`) counts each foe one fewer.
pub(crate) fn outnumbered(state: &GameState, defender: Entity) -> u32 {
    use crate::entity::{Dead, Position};
    let Some(at) = state.part::<Position>(defender).map(|pos| *pos) else {
        return 0;
    };
    let beside = state
        .select::<(Entity, &Position)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, pos)| {
            other != defender
                && (pos.x - at.x).abs().max((pos.y - at.y).abs()) == 1
                && side::enemies(state.reads(), defender, other)
        })
        .count();
    let held = usize::from(crate::style::holds(state, defender));
    u32::try_from(beside.saturating_sub(1 + held)).unwrap_or(0)
}

/// Rolls `odds` on `rng`: hit, else perfect dodge, else graze or miss, and a
/// graze may be deflected. A chance of 0 or `CERTAIN` draws nothing, so
/// creatures without the parts involved leave the stream untouched.
pub(crate) fn resolve(rng: &mut Pcg64, odds: &Odds) -> Outcome {
    let mut roll = |bp: u32| match bp {
        0 => false,
        bp if bp >= CERTAIN => true,
        bp => rng.random_range(0..BASIS_POINTS) < u64::from(bp),
    };
    if roll(odds.hit_bp) {
        return match odds.blocker {
            Some(item) if roll(odds.block_bp) => Outcome::Blocked(item),
            _ => Outcome::Hit,
        };
    }
    if roll(odds.perfect_bp) {
        return Outcome::PerfectDodge;
    }
    if !roll(odds.graze_bp) {
        return Outcome::Miss;
    }
    match odds.deflector {
        Some(item) if roll(odds.deflect_bp) => Outcome::Deflected(item),
        _ => Outcome::Graze,
    }
}

/// The why of a blow's outcome line: "75% to hit: accuracy 2 against dodge
/// 2 75, outnumbered by 1 +10".
pub(crate) fn explain(odds: &Odds, reasons: &[Reason]) -> String {
    let parts: Vec<String> = reasons
        .iter()
        .enumerate()
        .map(|(i, reason)| {
            let points = reason.bp / 100;
            if reason.bp == 0 && i > 0 {
                reason.what.clone()
            } else if i == 0 {
                format!("{} {points}", reason.what)
            } else {
                format!("{} {points:+}", reason.what)
            }
        })
        .collect();
    format!("{}% to hit: {}", odds.hit_bp / 100, parts.join(", "))
}

/// Logs a blow's outcome (a hit says nothing here; its damage line does),
/// with `why` beside the line.
pub(crate) fn announce(
    on: &mut impl Mutate,
    attacker: Entity,
    target: Entity,
    outcome: Outcome,
    why: &str,
) {
    let shown = match outcome {
        Outcome::Hit => None,
        Outcome::Graze => Some(fx::Outcome::Graze),
        Outcome::Miss => Some(fx::Outcome::Miss),
        Outcome::PerfectDodge => Some(fx::Outcome::Dodge),
        Outcome::Deflected(_) | Outcome::Blocked(_) => Some(fx::Outcome::Deflect),
    };
    if let Some(kind) = shown {
        fx::at(on, target, |at| Fx::Outcome { at, kind });
    }
    let striker = Subject::of(on.reads(), attacker);
    let struck = Subject::of(on.reads(), target);
    let line = match outcome {
        Outcome::Hit => None,
        Outcome::Graze => Some(striker.sentence("graze", struck.noun())),
        Outcome::Miss => Some(striker.sentence("miss", struck.noun())),
        Outcome::PerfectDodge => Some(struck.sentence("dodge", "perfectly")),
        Outcome::Blocked(by) => {
            let item = Subject::of(on.reads(), by);
            Some(capitalize(&format!(
                "{} {} turns the blow on its shield.",
                struck.possessive(),
                item.noun().trim_start_matches("the "),
            )))
        }
        Outcome::Deflected(by) => {
            let item = Subject::of(on.reads(), by);
            Some(capitalize(&format!(
                "{} {} turns {} blow.",
                struck.possessive(),
                item.noun().trim_start_matches("the "),
                striker.possessive()
            )))
        }
    };
    if let Some(line) = line {
        on.beside().log.push_with(line, why);
    }
}

/// How `shooter` fires `arrow` from `launcher` (an entity with `spec`): the
/// ammunition's dice and kinds, plus the shooter's modifier for the
/// launcher's stat and the damage bonus of their skill at it; and the
/// arrow's chance (out of 10 000) to break on a hit. `None` if `arrow` is
/// not a projectile.
pub(crate) fn fire_strike(
    reads: Reads<'_>,
    skills: &SkillBook,
    shooter: Entity,
    (launcher, spec): (Entity, Launcher),
    arrow: Entity,
) -> Option<(Dice, u32)> {
    let projectile = *reads.part::<Projectile>(arrow)?;
    let bonus = reads
        .part::<Stats>(shooter)
        .map_or(0, |stats| stats.modifier(spec.stat));
    let strike = Dice {
        steady: Some(spec.steady),
        ..Dice::new(
            (projectile.min, projectile.max),
            bonus,
            projectile.types,
            Some(arrow),
        )
    };
    let used = skill::missile(reads, skills, Launch::Fired(launcher), &strike);
    Some((
        skilled(reads, skills, shooter, strike, &used),
        projectile.break_bp,
    ))
}

/// How `thrower` hurls `missile`: its `Throwable` dice plus the thrower's
/// stat modifier and the damage bonus of their skill at it. `None` if it
/// can't be thrown.
pub(crate) fn throw_strike(
    reads: Reads<'_>,
    skills: &SkillBook,
    thrower: Entity,
    missile: Entity,
) -> Option<Dice> {
    let throwable = *reads.part::<Throwable>(missile)?;
    let bonus = reads
        .part::<Stats>(thrower)
        .map_or(0, |stats| stats.modifier(throwable.stat));
    let strike = Dice::new(
        (throwable.min, throwable.max),
        bonus,
        throwable.types,
        Some(missile),
    );
    let used = skill::missile(reads, skills, Launch::Thrown, &strike);
    Some(skilled(reads, skills, thrower, strike, &used))
}

/// `strike` (its `bonus` still the bare stat modifier) as `attacker` makes
/// it with `used` skills: their effective level, the accuracy reckoned from
/// it, and its damage bonus.
fn skilled(
    reads: Reads<'_>,
    skills: &SkillBook,
    attacker: Entity,
    mut strike: Dice,
    used: &[SkillId],
) -> Dice {
    strike.level = skill::effective(reads, skills, attacker, used);
    strike.accuracy = strike.bonus + i32::try_from(strike.level).unwrap_or(0);
    strike.bonus += skill::damage_bonus(strike.level);
    strike
}

/// Damage the next real `Attack { attacker, target }` would deal, computed on
/// a cloned RNG with commands emitted into a scratch buffer. Leaves the world,
/// RNG, log and queue untouched. `None` if the attacker has no `Melee` or the
/// target has no `Health`. Tests use it to prove a preview agrees with the
/// attack it previews.
#[cfg(test)]
pub(crate) fn preview_damage(state: &GameState, attacker: Entity, target: Entity) -> Option<i32> {
    if !state.entity(target).is_some_and(|it| it.has::<Health>()) {
        return None;
    }
    let mut rng = state.rngs.combat.clone();
    let hit = roll_melee(state.reads(), state.blueprints.skills(), &mut rng, attacker)?;
    let cause = DamageCause::Melee {
        attacker,
        types: hit.types,
        graze: false,
        opened: false,
    };
    let damage = Damage {
        target,
        amount: hit.amount,
        cause,
    };
    Some(crate::damage::preview_dealt(state, damage))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod odds_tests;
