use std::ops::ControlFlow;

use hecs::{Entity, World};

use crate::action::Consider;
use crate::blueprint::Blueprints;
use crate::cost::TICKS_PER_TURN;
use crate::entity::{
    BloodCasting, CooldownCasting, Fizzle, Focus, Health, Heat, HeatCasting, ManaCasting,
    Recharging, Stats, Summon, SummonLimit, Summoned,
};
use crate::event::{EventRegistry, Side};
use crate::prio;
use crate::skill::{self, SkillId};
use crate::state::Reads;
use crate::view::{CostLine, total_armor};

use super::{Cast, Mastery, Price, Way, pool, reason};

/// `Consider<Cast>` as its handlers get it: the cast and the answer so far.
type Asking = Consider<Cast>;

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
        let pool = pool(Reads::of(ctx.world), caster)
            .map_or(0, |(mana, rates)| mana.current(rates, ctx.now));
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
        let armor = total_armor(Reads::of(ctx.world), caster);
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
pub(super) const FIZZLE_CERTAIN: u32 = 10_000;

/// The skill paying `way` trains: none for a cooldown or heat.
pub(super) fn discipline_skill(blueprints: &Blueprints, way: Way) -> Option<SkillId> {
    let core = blueprints.skills().core()?;
    match way {
        Way::Cooldown | Way::Heat => None,
        Way::Mana => Some(core.channeling),
        Way::Blood => Some(core.bloodletting),
        Way::Scroll => Some(core.scroll_lore),
    }
}

pub(super) fn discipline_level(
    world: &World,
    blueprints: &Blueprints,
    caster: Entity,
    way: Way,
) -> u32 {
    discipline_skill(blueprints, way).map_or(0, |id| {
        skill::level(skill::xp(Reads::of(world), caster, id))
    })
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
