//! Spells (ADR 0014): what makes a cast possible and what it costs lives in
//! the caster's disciplines, what it does lives in the spell. A cast is the
//! `Cast` verb (ADR 0037): a discipline claims, prices or refuses it in
//! `Consider<Cast>`, and `Pay` takes that price, so a discipline is a part
//! with a handler and `cast` never learns which resources exist.

use std::ops::ControlFlow;

use hecs::{Entity, World};
use rand::RngExt;
use rand_pcg::Pcg64;

use crate::action::{Action, ActionId, Asked, Cause, Consider, How, On, Reach, Verb};
use crate::area;
use crate::blueprint::Blueprints;
use crate::cell::Rgb;
use crate::combat::Dice;
use crate::command::{Command, DamageCause};
use crate::cost::TICKS_PER_TURN;
use crate::damage::Damage;
use crate::effect;
use crate::entity::{
    Appearance, Area, Blast, BlocksMovement, BloodCasting, Chain, CooldownCasting, DamageTypes,
    Dead, Delay, EffectTarget, Fizzle, Focus, Health, Heat, HeatCasting, Hits, Mana, ManaCasting,
    Name, Pool, PoolRates, Position, Recharging, Rider, School, Scroll, Shape, SpawnSeq, Spell,
    SpellDamage, SpellRiders, Stat, Stats, Summon, SummonLimit, Summoned, Timed,
};
use crate::event::{Ctx, EventRegistry, Side};
use crate::fx::Fx;
use crate::grammar::{Subject, capitalize};
use crate::holding;
use crate::map::Tile;
use crate::means::{Means, MeansId};
use crate::prio;
use crate::ranged::{self, Trail, check_range, flight};
use crate::reason::ReasonId;
use crate::side;
use crate::skill::{self, SkillId};
use crate::spawn::Spawn;
use crate::state::GameState;
use crate::strike::Strike;
use crate::technique::RiderDef;
use crate::verbs::{AddHeat, Recharge, Ride, SpendMana, UseUp};
use crate::view::{CostLine, total_armor};

/// `actor` casts `spell` at the tile `at` (ADR 0014): a verb (ADR 0037).
/// Its Consider is where foci change the cast, a discipline claims and prices
/// it (or refuses it) and armor adds a fizzle chance; its Do pushes `Pay`,
/// rolls the fizzle, then strikes every creature its footprint catches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cast {
    pub actor: Entity,
    pub spell: Entity,
    pub at: (i32, i32),
}

/// What `Consider<Cast>` asks, in priority order: a worn focus changes
/// `range`, `power` and `damage` first (`prio::FOCUS`); then the discipline
/// for the spell's school claims it (`way`), names the `stat` it scales with,
/// describes its price in `costs` (even when it then refuses, so a list can
/// show it) and sets the `price` `Pay` takes; a cast already claimed (a
/// scroll pays its own way, from `ask`) is left alone. Last, what could make
/// it fizzle, out of 10 000.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Casting {
    /// `None` for something that is no spell.
    pub school: Option<School>,
    pub range: i32,
    pub power: i32,
    /// Added to the damage roll.
    pub damage: i32,
    pub stat: Option<Stat>,
    pub costs: Vec<CostLine>,
    /// How the claiming discipline takes its price; `None` while unclaimed.
    pub way: Option<Way>,
    /// What `Pay` takes, as the claiming discipline priced it.
    pub price: Option<Price>,
    pub fizzle_bp: u32,
}

/// What a cast costs, set in its Consider by the discipline that claimed it,
/// and taken by `Pay`'s Do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Price {
    /// The spell recharges for this many ticks.
    Recharge(u64),
    Mana(u32),
    /// Heat banked on the caster, which may vent.
    Heat(u32),
    /// The caster's own health.
    Blood(i32),
    /// The scroll is used up.
    UseUp,
}

/// How a cast is paid for, set by the discipline that claims it. Decides
/// which discipline skill paying trains (ADR 0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    Cooldown,
    Mana,
    Heat,
    Blood,
    Scroll,
}

/// The caster's levels at paying, read from `ctx` by the handlers that need
/// them (events carry none): every 4 levels take a
/// point off that discipline's price (never below 1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Mastery {
    pub channeling: u32,
    pub bloodletting: u32,
}

/// `Consider<Cast>` as its handlers get it: the cast and the answer so far.
type Asking = Consider<Cast>;

/// The reason named `name`, which `reason::read` requires of every reasons
/// file (`reason::SPELL`); the bracket's own if content somehow lacks it.
fn reason(ctx: &Ctx<'_>, name: &str) -> ReasonId {
    let reasons = ctx.blueprints.reasons();
    reasons.id(name).unwrap_or_else(|| reasons.exhausted())
}

pub(crate) fn register(registry: &mut EventRegistry) {
    registry.on::<Asking, CooldownCasting>(prio::COOLDOWN, Side::Actor, |ctx, rule, mut ev| {
        if Some(rule.school) != ev.ask.school || ev.ask.way.is_some() {
            return ControlFlow::Continue(ev);
        }
        let ticks = recharge_ticks(rule, ev.ask.power);
        ev.ask.way = Some(Way::Cooldown);
        ev.ask.stat = Some(rule.stat);
        ev.ask.price = Some(Price::Recharge(ticks));
        ev.ask.costs.push(CostLine {
            resource: "turn recharge".to_string(),
            amount: ticks / TICKS_PER_TURN,
        });
        let recharging = ctx
            .world
            .get::<&Recharging>(ev.verb.spell)
            .is_ok_and(|recharging| recharging.0.is_active(ctx.now));
        if recharging {
            return ev.refuse(reason(ctx, crate::reason::NOT_READY));
        }
        ControlFlow::Continue(ev)
    });

    registry.on::<Asking, ManaCasting>(prio::MANA, Side::Actor, |ctx, rule, mut ev| {
        if Some(rule.school) != ev.ask.school || ev.ask.way.is_some() {
            return ControlFlow::Continue(ev);
        }
        let caster = ev.verb.actor;
        let price = mana_price(
            rule,
            ev.ask.power,
            mastery(ctx.world, ctx.blueprints, caster),
        );
        ev.ask.way = Some(Way::Mana);
        ev.ask.stat = Some(rule.stat);
        ev.ask.price = Some(Price::Mana(price));
        ev.ask.costs.push(CostLine {
            resource: "mana".to_string(),
            amount: u64::from(price),
        });
        let pool = pool(ctx.world, caster).map_or(0, |(mana, rates)| mana.current(rates, ctx.now));
        if pool < price {
            return ev.refuse(reason(ctx, crate::reason::NO_MANA));
        }
        ControlFlow::Continue(ev)
    });

    registry.on::<Asking, HeatCasting>(prio::HEAT, Side::Actor, |ctx, rule, mut ev| {
        if Some(rule.school) != ev.ask.school || ev.ask.way.is_some() {
            return ControlFlow::Continue(ev);
        }
        let caster = ev.verb.actor;
        let price = heat_price(rule, ev.ask.power);
        ev.ask.way = Some(Way::Heat);
        ev.ask.stat = Some(rule.stat);
        ev.ask.price = Some(Price::Heat(price));
        ev.ask.costs.push(CostLine {
            resource: "heat".to_string(),
            amount: u64::from(price),
        });
        if let Ok(heat) = ctx.world.get::<&Heat>(caster) {
            let total = heat.current(ctx.now).saturating_add(price);
            if total > heat.limit {
                ev.ask.costs.push(CostLine {
                    resource: "overload".to_string(),
                    amount: u64::from(total),
                });
            }
        }
        ControlFlow::Continue(ev)
    });

    registry.on::<Asking, SummonLimit>(prio::SUMMON_LIMIT, Side::Actor, |ctx, limit, ev| {
        let Ok(summon) = ctx
            .world
            .get::<&Summon>(ev.verb.spell)
            .map(|summon| *summon)
        else {
            return ControlFlow::Continue(ev);
        };
        let held = ctx
            .world
            .query::<&Summoned>()
            .iter()
            .filter(|summoned| summoned.owner == ev.verb.actor)
            .count();
        if held + summon.count as usize > limit.max as usize {
            return ev.refuse(reason(ctx, crate::reason::NO_ROOM));
        }
        ControlFlow::Continue(ev)
    });

    registry.on::<Asking, BloodCasting>(prio::BLOOD, Side::Actor, |ctx, rule, mut ev| {
        if Some(rule.school) != ev.ask.school || ev.ask.way.is_some() {
            return ControlFlow::Continue(ev);
        }
        let caster = ev.verb.actor;
        let price = blood_price(
            rule,
            ev.ask.power,
            mastery(ctx.world, ctx.blueprints, caster),
        );
        ev.ask.way = Some(Way::Blood);
        ev.ask.stat = Some(rule.stat);
        ev.ask.price = Some(Price::Blood(price));
        ev.ask.costs.push(CostLine {
            resource: "HP".to_string(),
            amount: u64::try_from(price).unwrap_or(0),
        });
        let health = ctx
            .world
            .get::<&Health>(caster)
            .map_or(0, |health| health.current);
        if health <= price {
            return ev.refuse(reason(ctx, crate::reason::FATAL));
        }
        ControlFlow::Continue(ev)
    });

    registry.on::<Asking, Focus>(prio::FOCUS, Side::Actor, |_, focus, mut ev| {
        if Some(focus.school) == ev.ask.school {
            ev.ask.range += focus.range;
            ev.ask.power = (ev.ask.power + focus.power).max(0);
            ev.ask.damage += focus.damage;
        }
        ControlFlow::Continue(ev)
    });

    registry.on::<Asking, Fizzle>(prio::FIZZLE, Side::Actor, |ctx, rule, mut ev| {
        let caster = ev.verb.actor;
        let armor = total_armor(ctx.world, caster);
        let worn = i64::from(armor.weight()).max(0);
        let modifier = ctx
            .world
            .get::<&Stats>(caster)
            .map_or(0, |stats| stats.modifier(rule.stat));
        let chance = i64::from(rule.base_bp) + i64::from(rule.per_armor_bp) * worn
            - i64::from(rule.per_modifier_bp) * i64::from(modifier);
        let chance = u32::try_from(chance.max(0)).unwrap_or(u32::MAX);
        ev.ask.fizzle_bp = ev.ask.fizzle_bp.saturating_add(chance).min(FIZZLE_CERTAIN);
        ControlFlow::Continue(ev)
    });
}

/// A fizzle chance of 10 000 out of 10 000.
const FIZZLE_CERTAIN: u32 = 10_000;

/// The skill paying `way` trains: none for a cooldown or heat.
fn discipline_skill(blueprints: &Blueprints, way: Way) -> Option<SkillId> {
    let core = blueprints.skills().core()?;
    match way {
        Way::Cooldown | Way::Heat => None,
        Way::Mana => Some(core.channeling),
        Way::Blood => Some(core.bloodletting),
        Way::Scroll => Some(core.scroll_lore),
    }
}

fn discipline_level(world: &World, blueprints: &Blueprints, caster: Entity, way: Way) -> u32 {
    discipline_skill(blueprints, way).map_or(0, |id| skill::level(skill::xp(world, caster, id)))
}

fn mastery(world: &World, blueprints: &Blueprints, caster: Entity) -> Mastery {
    Mastery {
        channeling: discipline_level(world, blueprints, caster, Way::Mana),
        bloodletting: discipline_level(world, blueprints, caster, Way::Blood),
    }
}

fn blood_price(rule: &BloodCasting, power: i32, mastery: Mastery) -> i32 {
    let price = power.max(0) * rule.hp_per_power;
    let eased = i32::try_from(mastery.bloodletting / 4).unwrap_or(0);
    if price > 0 {
        (price - eased).max(1)
    } else {
        price
    }
}

fn recharge_ticks(rule: &CooldownCasting, power: i32) -> u64 {
    u64::try_from(power).unwrap_or(0) * rule.ticks_per_power
}

/// No mastery discount: heat trains no skill.
fn heat_price(rule: &HeatCasting, power: i32) -> u32 {
    u32::try_from(power).unwrap_or(0) * rule.heat_per_power
}

fn mana_price(rule: &ManaCasting, power: i32, mastery: Mastery) -> u32 {
    let price = u32::try_from(power).unwrap_or(0) * rule.mana_per_power;
    if price > 0 {
        price.saturating_sub(mastery.channeling / 4).max(1)
    } else {
        price
    }
}

/// A cast as it would go now, checked the same way for the command, the aim
/// preview and the spell list.
#[derive(Debug, Clone)]
pub(crate) struct Ready {
    pub range: i32,
    /// `None` for a spell that does no damage, such as a pure summoning.
    pub strike: Option<Dice>,
    pub summon: Option<Summon>,
    /// A bolt that leaps on; ignored for an area.
    pub chain: Option<Chain>,
    /// Goes off later, from a rune; needs an `Area` and damage.
    pub delay: Option<Delay>,
    /// What the claiming disciplines will take, as they describe it.
    pub costs: Vec<CostLine>,
    /// The ground it covers; `None` for a bolt, which hits the first
    /// creature on its line.
    pub area: Option<Area>,
    /// Chance, out of 10 000, that it fizzles once paid for.
    pub fizzle_bp: u32,
    /// What `Pay` takes, as the claiming discipline priced it.
    price: Option<Price>,
    /// The skills it uses (ADR 0017), trained when it catches an enemy.
    skills: Vec<SkillId>,
    /// How it is paid for.
    way: Option<Way>,
}

/// What `spell` hits for when `caster` casts it: its dice plus the caster's
/// modifier for `stat` (the claiming discipline's) and `extra` (from
/// `ModifyCast`), untyped. `None` if it does no damage.
fn strike(
    world: &World,
    caster: Entity,
    spell: Entity,
    stat: Option<Stat>,
    extra: i32,
) -> Option<Dice> {
    let damage = *world.get::<&SpellDamage>(spell).ok()?;
    let bonus = world
        .get::<&Stats>(caster)
        .ok()
        .zip(stat)
        .map_or(0, |(stats, stat)| stats.modifier(stat));
    Some(Dice {
        min: damage.min,
        max: damage.max,
        bonus: bonus + extra,
        types: damage.types,
        level: 0,
        accuracy: 0,
        weapon: None,
        steady: None,
        point_blank: false,
        snap: false,
        aimed: false,
        spends: 0,
    })
}

/// Whether `actor` can try to cast `spell`: they know it (it is in their
/// `Attachments`) or carry it as a scroll.
fn has(world: &World, actor: Entity, spell: Entity) -> bool {
    holding::attached(world, actor).contains(&spell)
        || (world.satisfies::<&Scroll>(spell) && holding::carried(world, actor).contains(&spell))
}

/// `actor` casting `spell`: they must know it and a discipline must claim
/// its school and allow it.
pub(crate) fn name(world: &World, spell: Entity) -> String {
    world
        .get::<&Name>(spell)
        .map_or_else(|_| "spell".to_string(), |name| name.0.clone())
}

pub(crate) fn ready_cast(state: &GameState, actor: Entity, spell: Entity) -> Result<Ready, String> {
    match inspect_cast(state, actor, spell)? {
        (_, Some(reason)) => Err(reason),
        (ready, None) => Ok(ready),
    }
}

/// `ready_cast`, except that a cast the disciplines refuse still comes back,
/// with the reason worded from its `Why`, so a spell list can show it; `Err`
/// only if `actor` doesn't know `spell`. It is `Consider<Cast>` and nothing
/// more (`action::preview`), so it is what the Do will get.
pub(crate) fn inspect_cast(
    state: &GameState,
    actor: Entity,
    spell: Entity,
) -> Result<(Ready, Option<String>), String> {
    let world = &state.world;
    if !knows(world, actor, spell) {
        return Err("You don't know that spell.".to_string());
    }
    // No part asks where a cast is aimed: its own tile stands in.
    let at = ranged::position(state, actor).unwrap_or_default();
    let asked = crate::action::preview(state, Cast { actor, spell, at });
    let blocked = asked.refused.map(|why| {
        let with = name(world, spell);
        state.blueprints.reasons().words(why.reason, &with, "")
    });
    Ok((ready_from(state, actor, spell, asked.ask), blocked))
}

/// Whether `actor` can try to cast `spell` at all: they know it, it is a
/// spell, and it does something.
fn knows(world: &World, actor: Entity, spell: Entity) -> bool {
    has(world, actor, spell)
        && world.satisfies::<&Spell>(spell)
        && (world.satisfies::<&SpellDamage>(spell) || world.satisfies::<&Summon>(spell))
}

/// The cast `casting` (its Consider's answer) describes, as `actor` would
/// cast `spell` now: one answer for the Do and every preview.
fn ready_from(state: &GameState, actor: Entity, spell: Entity, casting: Casting) -> Ready {
    let world = &state.world;
    // Skill steadies the cast and strengthens it, as it does a blow.
    let skills = skill::cast(world, state.blueprints.skills(), spell);
    let level = skill::effective(world, state.blueprints.skills(), actor, &skills);
    Ready {
        range: casting.range,
        strike: strike(world, actor, spell, casting.stat, casting.damage).map(|mut strike| {
            strike.level = level;
            strike.bonus += skill::damage_bonus(level);
            strike
        }),
        summon: world.get::<&Summon>(spell).ok().map(|summon| *summon),
        chain: world.get::<&Chain>(spell).ok().map(|chain| *chain),
        delay: world.get::<&Delay>(spell).ok().map(|delay| *delay),
        costs: casting.costs,
        area: world.get::<&Area>(spell).ok().map(|area| *area),
        // Reading a scroll well is a skill of its own.
        fizzle_bp: skill::steadied(
            casting.fizzle_bp,
            level
                + match casting.way {
                    Some(Way::Scroll) => {
                        discipline_level(world, &state.blueprints, actor, Way::Scroll)
                    }
                    _ => 0,
                },
        ),
        price: casting.price,
        skills,
        way: casting.way,
    }
}

impl Verb for Cast {
    const NAME: &'static str = "Cast";
    type Ask = Casting;
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn on(&self, _state: &GameState) -> On {
        On::Tile(self.at.0, self.at.1)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.spell)]
    }

    fn how(&self, state: &GameState) -> How {
        How {
            means: crate::means::of(
                &state.world,
                &state.blueprints,
                &[Some(self.spell)],
                MeansId::SPELL,
            ),
            reach: Reach::Footprint,
            skills: skill::cast(&state.world, state.blueprints.skills(), self.spell),
            with: Some(self.spell),
        }
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        Some(crate::cost::CAST)
    }

    /// The spell as written. A scroll pays its own way: it is carried, so no
    /// part of it hears the caster's Consider, and a caster's discipline must
    /// never claim it.
    fn ask(&self, state: &GameState) -> Casting {
        let world = &state.world;
        let data = world.get::<&Spell>(self.spell).ok().map(|spell| *spell);
        let scroll = world.satisfies::<&Scroll>(self.spell);
        Casting {
            school: data.map(|data| data.school),
            range: data.map_or(0, |data| data.range),
            power: data.map_or(0, |data| data.power),
            damage: 0,
            stat: None,
            costs: if scroll {
                vec![CostLine {
                    resource: "scroll".to_string(),
                    amount: 1,
                }]
            } else {
                Vec::new()
            },
            way: scroll.then_some(Way::Scroll),
            price: scroll.then_some(Price::UseUp),
            fizzle_bp: 0,
        }
    }

    /// A cast no discipline claimed has no way to be paid for.
    fn unreachable(&self, state: &GameState, _action: &Action, ask: &Casting) -> Option<ReasonId> {
        let reasons = state.blueprints.reasons();
        (ask.way.is_none() || !knows(&state.world, self.actor, self.spell)).then(|| {
            reasons
                .id(crate::reason::NO_WAY)
                .unwrap_or_else(|| reasons.exhausted())
        })
    }

    /// A bolt flies, so it provokes; an area, a touch or a summons does not.
    fn provokes(&self, state: &GameState, ask: &Casting) -> Option<crate::opportunity::Provoked> {
        let ready = ready_from(state, self.actor, self.spell, ask.clone());
        is_missile(&ready).then_some(crate::opportunity::Provoked::Shot)
    }

    fn act(self, state: &mut GameState, action: &Action, asked: Asked<Casting>) {
        let ready = ready_from(state, self.actor, self.spell, asked.ask);
        cast(state, action, self, ready);
    }
}

impl From<Cast> for Command {
    fn from(verb: Cast) -> Self {
        Command::Cast(verb, None)
    }
}

/// `caster` pays for a cast what the discipline that claimed it priced in
/// `Consider<Cast>`: the cast's first consequence, its own action so a part
/// may answer it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pay {
    pub caster: Entity,
    pub spell: Entity,
    pub price: Price,
}

impl Verb for Pay {
    const NAME: &'static str = "Pay";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.caster
    }

    fn on(&self, _state: &GameState) -> On {
        On::Item(self.spell)
    }

    fn how(&self, state: &GameState) -> How {
        How {
            means: crate::means::of(
                &state.world,
                &state.blueprints,
                &[Some(self.spell)],
                MeansId::SPELL,
            ),
            with: Some(self.spell),
            ..How::default()
        }
    }

    /// A consequence: the cast has paid its energy.
    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) {}

    fn act(self, state: &mut GameState, _action: &Action, _asked: Asked<()>) {
        let Pay {
            caster,
            spell,
            price,
        } = self;
        let command = match price {
            Price::Recharge(duration) => Command::from(Recharge { spell, duration }),
            Price::Mana(amount) => SpendMana { caster, amount }.into(),
            Price::Heat(amount) => AddHeat { caster, amount }.into(),
            Price::Blood(amount) => Damage {
                target: caster,
                amount,
                cause: DamageCause::Spell {
                    caster,
                    types: DamageTypes::default(),
                },
            }
            .into(),
            Price::UseUp => UseUp {
                holder: caster,
                item: spell,
            }
            .into(),
        };
        state.commands.push_back(command);
    }
}

impl From<Pay> for Command {
    fn from(verb: Pay) -> Self {
        Command::Pay(verb, None)
    }
}

/// Why `Cast` is refused, if it is.
pub(crate) fn check_cast(
    state: &GameState,
    actor: Entity,
    spell: Entity,
    at: (i32, i32),
) -> Result<(), String> {
    check_target(state, actor, &ready_cast(state, actor, spell)?, at)
}

/// Whether `at` is a tile the spell can be aimed at. Bolts and bursts are
/// aimed at a point, which must be in range and in view; cones and beams at
/// a direction, any tile but the caster's; a nova is not aimed at all.
pub(crate) fn check_target(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    at: (i32, i32),
) -> Result<(), String> {
    match ready.area.map(|area| area.shape) {
        None | Some(Shape::Burst { .. }) => check_range(state, actor, ready.range, at),
        Some(Shape::Cone | Shape::Beam) => match ranged::position(state, actor) {
            Some(from) if from == at => Err("You can't aim at yourself.".to_string()),
            Some(_) => Ok(()),
            None => Err("You can't aim from nowhere.".to_string()),
        },
        Some(Shape::Nova { .. }) => Ok(()),
    }
}

/// Where a cast at a tile goes and whom it catches: one answer for the cast
/// and for the aim preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Footprint {
    /// The bolt's flight, or a burst's before it bursts; empty for shapes
    /// that don't fly.
    pub path: Vec<(i32, i32)>,
    /// Where a missile comes down, or the aimed tile for the rest.
    pub landing: (i32, i32),
    /// The tiles an area covers, nearest its centre first; empty for a bolt.
    pub area: Vec<(i32, i32)>,
    /// Where falloff is measured from.
    pub centre: (i32, i32),
    /// The creatures it affects, in `SpawnSeq` order (a chain's in the order
    /// it leaps).
    pub caught: Vec<Entity>,
    /// Where its summons appear, in the order they are called.
    pub placed: Vec<(i32, i32)>,
}

/// A bolt: a spell that flies its line to its first victim, with a strike and
/// no `Area` (a `Burst` is an area, so a fireball is not one). Cover stops
/// these and no other spell (docs/plans/ranged.md).
pub(crate) fn is_missile(ready: &Ready) -> bool {
    ready.strike.is_some() && ready.area.is_none()
}

/// The chance, out of 10 000, that a boulder beside the bolt's first victim
/// stops it. A chain checks its first leg only. Shared by the cast and the aim
/// preview, so they agree.
pub(crate) fn cover_bp(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    footprint: &Footprint,
) -> u32 {
    let covered = is_missile(ready)
        && footprint
            .caught
            .first()
            .and_then(|&first| ranged::position(state, first))
            .zip(ranged::position(state, actor))
            .is_some_and(|(victim, from)| ranged::in_cover(state, from, victim));
    if covered {
        ranged::COVER_BP.unsigned_abs()
    } else {
        0
    }
}

/// `rng` is the spell stream, which placing summons draws from: the cast
/// passes the real one, a preview a clone, so both place them alike.
pub(crate) fn footprint(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    at: (i32, i32),
    rng: &mut Pcg64,
) -> Option<Footprint> {
    let from = ranged::position(state, actor)?;
    let shape = ready.area.map(|area| area.shape);
    // Bolts and bursts fly; a spell that only summons is placed, not thrown.
    let flies = match shape {
        None => ready.strike.is_some(),
        Some(Shape::Burst { .. }) => true,
        Some(Shape::Cone | Shape::Beam | Shape::Nova { .. }) => false,
    };
    let flight = flies.then(|| flight(state, actor, from, at, ready.range));
    let landing = flight.as_ref().map_or(at, |flight| flight.landing);
    let mut path = flight
        .as_ref()
        .map_or_else(Vec::new, |flight| flight.path.clone());
    let (tiles, centre, mut caught) = match ready.area {
        Some(area) => {
            let cover = cover(state, actor, area, from, landing, ready.range);
            (cover.tiles, cover.centre, cover.caught)
        }
        None => {
            let hit = flight.as_ref().and_then(|flight| flight.hit);
            (Vec::new(), landing, hit.into_iter().collect())
        }
    };
    if let (None, Some(chain)) = (ready.area, ready.chain) {
        jump(state, actor, chain, &mut caught, &mut path);
    }
    let placed = ready.summon.map_or_else(Vec::new, |summon| {
        placement(state, landing, summon.count, rng)
    });
    Some(Footprint {
        path,
        landing,
        area: tiles,
        centre,
        caught,
        placed,
    })
}

/// Carries a bolt on from its last victim to the nearest enemy of `actor`
/// not yet hit, within `chain.reach` and with open ground between (ties by
/// `SpawnSeq`), up to `chain.jumps` times. Each jump's line joins `path`, so
/// the animation follows it.
fn jump(
    state: &GameState,
    actor: Entity,
    chain: Chain,
    caught: &mut Vec<Entity>,
    path: &mut Vec<(i32, i32)>,
) {
    let world = &state.world;
    let creatures: Vec<(Entity, (i32, i32), SpawnSeq)> = world
        .query::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, _, _)| other != actor && side::enemies(world, actor, other))
        .map(|(other, pos, seq)| (other, (pos.x, pos.y), *seq))
        .collect();
    for _ in 0..chain.jumps {
        let Some(&last) = caught.last() else {
            return;
        };
        let Some(from) = ranged::position(state, last) else {
            return;
        };
        let next = creatures
            .iter()
            .filter(|(other, at, _)| {
                !caught.contains(other)
                    && ranged::distance(from, *at) <= chain.reach
                    && ranged::line(from, *at)
                        .into_iter()
                        .all(|(x, y)| Tile::is_transparent(state.map.get(x, y)))
            })
            .min_by_key(|(_, at, seq)| (ranged::distance(from, *at), *seq));
        let Some(&(next, at, _)) = next else {
            return;
        };
        path.extend(ranged::line(from, at));
        caught.push(next);
    }
}

/// How far from the aimed spot a summon may appear.
const SUMMON_REACH: i32 = 2;

/// Up to `count` free tiles nearest `at`: open ground in view of it, within
/// `SUMMON_REACH`, with no creature or blocker. Tiles equally near are
/// shuffled from the spell stream, ring by ring and only as far as needed,
/// so where summons appear is fair but seeded.
fn placement(state: &GameState, at: (i32, i32), count: u32, rng: &mut Pcg64) -> Vec<(i32, i32)> {
    let count = count as usize;
    let ring = |(x, y): (i32, i32)| (x - at.0).pow(2) + (y - at.1).pow(2);
    let mut free: Vec<(i32, i32)> = area::tiles(
        &state.map,
        Shape::Nova {
            radius: SUMMON_REACH,
        },
        at,
        at,
        0,
    )
    .into_iter()
    .filter(|&tile| !occupied(&state.world, tile))
    .collect();
    let mut start = 0;
    while start < free.len() && start < count {
        let key = ring(free[start]);
        let end = free[start..]
            .iter()
            .position(|&tile| ring(tile) != key)
            .map_or(free.len(), |len| start + len);
        let group = &mut free[start..end];
        for i in (1..group.len()).rev() {
            group.swap(i, rng.random_range(0..=i));
        }
        start = end;
    }
    free.truncate(count);
    free
}

pub(crate) fn occupied(world: &World, tile: (i32, i32)) -> bool {
    world
        .query::<(&Position, Option<&Health>, Option<&BlocksMovement>)>()
        .iter()
        .any(|(pos, health, blocks)| {
            (pos.x, pos.y) == tile && (health.is_some() || blocks.is_some())
        })
}

/// The ground an area covers and who it affects there.
pub(crate) struct Cover {
    /// Nearest the centre first.
    pub tiles: Vec<(i32, i32)>,
    /// Where falloff is measured from.
    pub centre: (i32, i32),
    /// In `SpawnSeq` order.
    pub caught: Vec<Entity>,
}

/// What `area` covers from `from` toward `aim` (out to `range`): one answer
/// for spells and techniques (ADR 0024).
pub(crate) fn cover(
    state: &GameState,
    actor: Entity,
    area: Area,
    from: (i32, i32),
    aim: (i32, i32),
    range: i32,
) -> Cover {
    let tiles = area::tiles(&state.map, area.shape, from, aim, range);
    Cover {
        caught: caught(&state.world, actor, area.hits, &tiles),
        centre: area::centre(area.shape, from, aim),
        tiles,
    }
}

/// Living creatures standing on `tiles` whom `hits` lets the spell affect,
/// in `SpawnSeq` order.
pub(crate) fn caught(
    world: &World,
    caster: Entity,
    hits: Hits,
    tiles: &[(i32, i32)],
) -> Vec<Entity> {
    let mut standing: Vec<(SpawnSeq, Entity)> = world
        .query::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(_, pos, _)| tiles.contains(&(pos.x, pos.y)))
        .map(|(entity, _, seq)| (*seq, entity))
        .collect();
    standing.sort_by_key(|&(seq, _)| seq);
    let ours = side::side(world, caster);
    standing
        .into_iter()
        .map(|(_, entity)| entity)
        .filter(|&entity| match hits {
            Hits::All => true,
            Hits::Enemies => side::side(world, entity) != ours,
            Hits::Allies => side::side(world, entity) == ours,
        })
        .collect()
}

/// `Cast`'s Do: works out the footprint, pushes `Pay`, then strikes every
/// creature caught (`strike_caught`). Each strike takes one combat-stream
/// roll, in `SpawnSeq` order, less the area's falloff for its distance from
/// the centre; a bolt that hits nothing draws nothing.
fn cast(state: &mut GameState, action: &Action, verb: Cast, ready: Ready) {
    let Cast { actor, spell, at } = verb;
    let mut rng = state.rngs.spell.clone();
    let footprint = footprint(state, actor, &ready, at, &mut rng);
    state.rngs.spell = rng;
    let Some(footprint) = footprint else {
        return;
    };
    if let Some(price) = ready.price {
        state.commands.push_back(
            Pay {
                caster: actor,
                spell,
                price,
            }
            .into(),
        );
    }

    let name = state
        .world
        .get::<&Name>(spell)
        .map_or_else(|_| "spell".to_string(), |name| name.0.clone());
    // One spell-stream draw, and only when there is a chance at all, so
    // casters who never fizzle leave the stream untouched.
    if ready.fizzle_bp > 0 && state.rngs.spell.random_range(0..FIZZLE_CERTAIN) < ready.fizzle_bp {
        let caster = Subject::of(&state.world, actor);
        state.log.push(format!(
            "{} {name} fizzles.",
            capitalize(&caster.possessive())
        ));
        return;
    }

    // A bolt across a boulder beside its victim may be stopped: a casting
    // chance like the fizzle, rolled only when covered.
    let stop = cover_bp(state, actor, &ready, &footprint);
    if stop > 0 && state.rngs.spell.random_range(0..FIZZLE_CERTAIN) < stop {
        let spell_says = Subject::of(&state.world, spell).sentence("strike", "the boulder");
        state.log.push(spell_says);
        return;
    }

    // The flight, then the area spreading from its centre; a delayed spell
    // only flies now.
    let (glyph, fg) = state
        .world
        .get::<&Appearance>(spell)
        .map_or(('*', Rgb(255, 140, 40)), |look| (look.glyph, look.fg));
    let spreads = if ready.delay.is_some() {
        Vec::new()
    } else {
        footprint.area.clone()
    };
    for path in [&footprint.path, &spreads, &footprint.placed] {
        if !path.is_empty() {
            state.fx.push(Fx::Flight(Trail {
                glyph,
                fg,
                path: path.clone(),
            }));
        }
    }

    let aimed = match (ready.area, footprint.caught.first()) {
        (None, Some(&target)) => format!(" at {}", Subject::of(&state.world, target).noun()),
        _ => String::new(),
    };
    let message = Subject::of(&state.world, actor).sentence("cast", &format!("{name}{aimed}"));
    state.log.push(message);
    crate::lore::first_cast(state, actor, spell);

    if let (Some(delay), Some(strike), Some(area)) = (ready.delay, ready.strike, ready.area) {
        lay_rune(state, actor, footprint.landing, delay, strike, area);
        return;
    }
    if let Some(strike) = ready.strike {
        let falloff = ready.area.map_or(0, |area| area.falloff);
        let riders = spell_riders(state, spell);
        let caught = Caught {
            caster: actor,
            via: Some(spell),
            centre: footprint.centre,
            falloff,
            cause: action.id,
        };
        strike_caught(state, caught, strike, &footprint.caught, &riders);
    }
    if let Some(strike) = ready.strike
        && strike.types.contains(crate::entity::DamageTypeId::FIRE)
    {
        burn_grass(state, &footprint.area);
    }
    if let Some(summon) = ready.summon {
        call(state, actor, summon, &footprint.placed);
    }
    // A cast teaches when it catches an enemy, named by the first one.
    let enemy = footprint
        .caught
        .iter()
        .copied()
        .find(|&target| side::enemies(&state.world, actor, target));
    if let Some(enemy) = enemy {
        // Paying for a cast that counted trains the discipline too.
        let mut trained = ready.skills.clone();
        trained.extend(
            ready
                .way
                .and_then(|way| discipline_skill(&state.blueprints, way)),
        );
        trained.sort();
        skill::train(state, actor, &trained, enemy, skill::BASE_XP);
    }
}

/// What `spell` does to each creature it damaged: its `SpellRiders`, with
/// effect names resolved to blueprints. Read here and nowhere else.
fn spell_riders(state: &GameState, spell: Entity) -> Vec<Rider> {
    let Ok(riders) = state.world.get::<&SpellRiders>(spell) else {
        return Vec::new();
    };
    riders
        .0
        .iter()
        .filter_map(|rider| match rider {
            &RiderDef::Shove { tiles } => Some(Rider::Shove { tiles }),
            RiderDef::Effect(name) => state.blueprints.id(name).map(Rider::Effect),
        })
        .collect()
}

/// Who a cast's or a rune's strikes come from, and how their damage falls
/// off with distance from `centre`.
#[derive(Debug, Clone, Copy)]
struct Caught {
    caster: Entity,
    /// The spell; `None` for a rune's burst, which trains nothing.
    via: Option<Entity>,
    centre: (i32, i32),
    /// Damage taken off per tile from the centre.
    falloff: i32,
    /// The cast or burst whose consequences the strikes are.
    cause: ActionId,
}

/// One `Strike` at each of `targets` in turn, run now as a consequence of
/// the cast or burst: by its footprint, so it always lands (no odds rolled)
/// and only its damage is drawn. Riders follow a strike that landed, after
/// its damage and its spend, so a lance that spends an opening leaves its
/// target open again (ADR 0036); a strike a part refused carries none.
fn strike_caught(
    state: &mut GameState,
    caught: Caught,
    dice: Dice,
    targets: &[Entity],
    riders: &[Rider],
) {
    for &target in targets {
        let away =
            ranged::position(state, target).map_or(0, |at| ranged::distance(caught.centre, at));
        // Off the bonus, before the floor at zero: the same as off the roll.
        let dice = Dice {
            bonus: dice.bonus - caught.falloff * away,
            ..dice
        };
        let strike = Strike::caught(caught.caster, target, dice, caught.via);
        if crate::strike::run(state, strike, Some(Cause::Consequence(caught.cause))).is_none() {
            continue;
        }
        for &rider in riders {
            state.commands.push_back(
                Ride {
                    actor: caught.caster,
                    target,
                    rider,
                }
                .into(),
            );
        }
    }
}

/// Fire spreading over `tiles` burns tall grass to floor
/// (docs/plans/fights.md).
fn burn_grass(state: &mut GameState, tiles: &[(i32, i32)]) {
    let mut seen = false;
    for &(x, y) in tiles {
        if state.map.get(x, y) == Some(&Tile::Grass) {
            state.map.set(x, y, Tile::Floor);
            seen |= state.visible.get(x, y) == Some(&true);
        }
    }
    if seen {
        state.log.push("The grass burns away.");
    }
}

/// Leaves a delayed spell's rune at `at`: a timed effect on `caster`
/// carrying the damage as rolled-for now, which bursts on expiry (`detonate`).
fn lay_rune(
    state: &mut GameState,
    caster: Entity,
    at: (i32, i32),
    delay: Delay,
    strike: Dice,
    area: Area,
) {
    let blast = Blast {
        min: strike.min,
        max: strike.max,
        bonus: strike.bonus,
        types: strike.types,
        area,
    };
    let timed = Timed {
        start: state.now,
        duration: delay.ticks,
    };
    let spawn = Spawn::blueprint("Rune")
        .at(at.0, at.1)
        .with(timed)
        .with(EffectTarget(caster))
        .with(blast)
        .attached_to(caster);
    match state.spawn(spawn) {
        Ok(rune) => {
            state.log.push("A rune glows on the ground.");
            effect::schedule_expiry(state, rune);
        }
        Err(err) => {
            // Content is checked at load: a spawn of a named blueprint failing
            // here is a bug, said quietly to the player and loudly to tests.
            debug_assert!(false, "the Rune blueprint exists: {err}");
            state.log.push("The rune fails to settle.".to_string());
        }
    }
}

/// A rune's burst, from `effect::expire_effect`: its own action, the caster's,
/// with no cause (ADR 0037), since the cast that laid it is long over.
pub(crate) fn detonate(state: &mut GameState, caster: Entity, at: (i32, i32), blast: Blast) {
    let rune = true;
    crate::command::bracket(
        state,
        Burst {
            caster,
            at,
            blast,
            rune,
        },
        None,
    );
}

/// A broken tool's burst (`ranged::Land`), caused by the landing: the same
/// `Burst` a rune makes, so the two cannot differ in what they catch.
pub(crate) fn shatter(
    state: &mut GameState,
    caster: Entity,
    at: (i32, i32),
    blast: Blast,
    cause: ActionId,
) {
    let burst = Burst {
        caster,
        at,
        blast,
        rune: false,
    };
    crate::command::bracket(state, burst, Some(Cause::Consequence(cause)));
}

/// What a `Shatters` item bursts into: its own `SpellDamage` over its `Area`,
/// fixed at no bonus (a thrown flask is not a cast).
pub(crate) fn blast_of(world: &World, item: Entity) -> Option<Blast> {
    if !world.satisfies::<&crate::entity::Shatters>(item) {
        return None;
    }
    let damage = *world.get::<&SpellDamage>(item).ok()?;
    let area = *world.get::<&Area>(item).ok()?;
    Some(Blast {
        min: damage.min,
        max: damage.max,
        bonus: 0,
        types: damage.types,
        area,
    })
}

/// The ground a blast covers when it goes off at `at` and who stands on it:
/// one answer for the burst and for the aim preview.
pub(crate) fn blast_cover(
    state: &GameState,
    caster: Entity,
    blast: &Blast,
    at: (i32, i32),
) -> (Vec<(i32, i32)>, Vec<Entity>) {
    let radius = match blast.area.shape {
        Shape::Burst { radius } | Shape::Nova { radius } => radius,
        Shape::Cone | Shape::Beam => 0,
    };
    let tiles = area::tiles(&state.map, Shape::Burst { radius }, at, at, 0);
    let caught = caught(&state.world, caster, blast.area.hits, &tiles);
    (tiles, caught)
}

/// A rune bursting at `at` for `caster`: the same as an area cast centred on
/// the rune. A cone or beam has no direction left, so it bursts on the rune's
/// tile alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Burst {
    pub caster: Entity,
    pub at: (i32, i32),
    pub blast: Blast,
    /// A rune says so in the log; a broken tool was already told by its landing.
    pub rune: bool,
}

impl Verb for Burst {
    const NAME: &'static str = "Burst";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.caster
    }

    fn on(&self, _state: &GameState) -> On {
        On::Tile(self.at.0, self.at.1)
    }

    fn how(&self, _state: &GameState) -> How {
        How {
            means: Means::of(MeansId::SPELL),
            reach: Reach::Footprint,
            ..How::default()
        }
    }

    /// Nobody's turn: it goes off on its own.
    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) {}

    fn act(self, state: &mut GameState, action: &Action, _asked: Asked<()>) {
        burst(state, action, self);
    }
}

/// `Burst`'s Do: strikes everyone the blast catches, as `strike_caught` does
/// for a cast.
fn burst(state: &mut GameState, action: &Action, verb: Burst) {
    let Burst {
        caster,
        at,
        blast,
        rune,
    } = verb;
    let (tiles, caught) = blast_cover(state, caster, &blast, at);
    if rune {
        state.log.push("The rune bursts.");
    }
    if blast.types.contains(crate::entity::DamageTypeId::FIRE) && !rune {
        burn_grass(state, &tiles);
    }
    state.fx.push(Fx::Flight(Trail {
        glyph: '*',
        fg: Rgb(255, 90, 20),
        path: tiles,
    }));
    let strike = Dice {
        min: blast.min,
        max: blast.max,
        bonus: blast.bonus,
        types: blast.types,
        weapon: None,
        level: 0,
        accuracy: 0,
        steady: None,
        point_blank: false,
        snap: false,
        aimed: false,
        spends: 0,
    };
    let from = Caught {
        caster,
        via: None,
        centre: at,
        falloff: blast.area.falloff,
        cause: action.id,
    };
    strike_caught(state, from, strike, &caught, &[]);
}

/// Spawns `summon`'s creatures on `tiles`, on `caster`'s side, each held by
/// a `Binding` for the summon's lifetime.
fn call(state: &mut GameState, caster: Entity, summon: Summon, tiles: &[(i32, i32)]) {
    if tiles.is_empty() {
        state.log.push("Nothing answers: there is no room.");
    }
    for &(x, y) in tiles {
        let spawn = Spawn::id(summon.blueprint)
            .at(x, y)
            .with(Summoned { owner: caster });
        match state.spawn(spawn) {
            Ok(creature) => {
                let message = Subject::of(&state.world, creature).sentence("appear", "");
                state.log.push(message);
                effect::bind(state, creature, summon.lifetime);
            }
            Err(err) => {
                // The summon's blueprint was resolved at load: this is a bug.
                debug_assert!(false, "a summon's blueprint is known: {err}");
                state.log.push("The summon does not come.".to_string());
            }
        }
    }
}

/// Applies `Command::Recharge`: the spell cannot be cast for `duration`
/// ticks from now.
pub(crate) fn recharge(state: &mut GameState, spell: Entity, duration: u64) {
    let timed = Timed {
        start: state.now,
        duration,
    };
    let _ = state.world.insert_one(spell, Recharging(timed));
}

/// Applies `Command::SpendMana`: the regained mana is banked as of now and
/// `amount` taken from it.
pub(crate) fn spend_mana(state: &mut GameState, caster: Entity, amount: u32) {
    let Some((mana, rates)) = pool(&state.world, caster) else {
        return;
    };
    let _ = state
        .world
        .insert_one(caster, Mana(mana.spend(amount, rates, state.now)));
}

/// Applies `Command::AddHeat`: the heat cooled so far is banked as of now and
/// `amount` added. Above the limit it all vents: the heat goes to 0, the
/// banked total burns the caster as fire, and they are left off balance (the
/// backlash is made of a `Damage` and an `OffBalance`, pushed here).
pub(crate) fn add_heat(state: &mut GameState, caster: Entity, amount: u32) {
    let Some(heat) = state.world.get::<&Heat>(caster).ok().map(|heat| *heat) else {
        return;
    };
    let (heat, vented) = heat.add(amount, state.now);
    let _ = state.world.insert_one(caster, heat);
    let Some(total) = vented else {
        return;
    };
    state.commands.push_back(
        Damage {
            target: caster,
            amount: i32::try_from(total).unwrap_or(i32::MAX),
            cause: DamageCause::Spell {
                caster,
                types: DamageTypes::single(crate::entity::DamageTypeId::FIRE),
            },
        }
        .into(),
    );
    effect::unbalance(state, caster);
}

/// `caster`'s mana pool and its size and pace for their stats.
pub(crate) fn pool(world: &World, caster: Entity) -> Option<(Pool, PoolRates)> {
    let mana = world.get::<&Mana>(caster).ok()?.0.clone();
    let stats = world.get::<&Stats>(caster).ok().map(|stats| *stats);
    let rates = mana.rates(stats);
    Some((mana, rates))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod paying_tests;

#[cfg(test)]
mod complex_tests;
