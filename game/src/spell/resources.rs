use hecs::Entity;

use crate::base::resolve::{Mutate, Resolve};
use crate::command::DamageCause;
use crate::damage::Damage;
use crate::effect;
use crate::entity::{DamageTypes, Heat, Mana, Pool, PoolRates, Recharging, Stats, Timed};
use crate::state::Reads;

/// Test setup: the verb, through its bracket.
#[cfg(test)]
pub(crate) fn recharge(state: &mut crate::state::GameState, spell: Entity, duration: u64) {
    state.run(crate::verbs::Recharge { spell, duration }.into());
}

#[cfg(test)]
pub(crate) fn spend_mana(state: &mut crate::state::GameState, caster: Entity, amount: u32) {
    state.run(crate::verbs::SpendMana { caster, amount }.into());
}

#[cfg(test)]
pub(crate) fn add_heat(state: &mut crate::state::GameState, caster: Entity, amount: u32) {
    state.run(crate::verbs::AddHeat { caster, amount }.into());
}

/// `recharge` through the applier's capability.
pub(crate) fn recharge_resolve(r: &mut Resolve<'_>, spell: Entity, duration: u64) {
    recharge_on(r, spell, duration, r.state().now);
}

fn recharge_on(state: &mut impl Mutate, spell: Entity, duration: u64, now: crate::time::Tick) {
    state.give(
        spell,
        Recharging(Timed {
            start: now,
            duration,
        }),
    );
}

/// `spend_mana` through the applier's capability.
pub(crate) fn spend_mana_resolve(r: &mut Resolve<'_>, caster: Entity, amount: u32) {
    spend_mana_on(r, caster, amount, r.state().now);
}

fn spend_mana_on(state: &mut impl Mutate, caster: Entity, amount: u32, now: crate::time::Tick) {
    let Some((mana, rates)) = pool(state.reads(), caster) else {
        return;
    };
    state.give(caster, Mana(mana.spend(amount, rates, now)));
}

/// `add_heat` through the applier's capability.
pub(crate) fn add_heat_resolve(r: &mut Resolve<'_>, caster: Entity, amount: u32) {
    let now = r.state().now;
    if let Some(total) = add_heat_on(r, caster, amount, now) {
        r.push(heat_damage(caster, total));
        effect::unbalance_resolve(r, caster);
    }
}

fn add_heat_on(
    state: &mut impl Mutate,
    caster: Entity,
    amount: u32,
    now: crate::time::Tick,
) -> Option<u32> {
    let heat = state.parts::<&Heat>(caster).copied()?;
    let (heat, vented) = heat.add(amount, now);
    state.give(caster, heat);
    vented
}

fn heat_damage(caster: Entity, total: u32) -> crate::command::Command {
    Damage {
        target: caster,
        amount: i32::try_from(total).unwrap_or(i32::MAX),
        cause: DamageCause::Spell {
            caster,
            types: DamageTypes::single(crate::entity::DamageTypeId::FIRE),
        },
    }
    .into()
}

/// `caster`'s mana pool and its size and pace for their stats.
pub(crate) fn pool(reads: Reads<'_>, caster: Entity) -> Option<(Pool, PoolRates)> {
    let mana = reads.part::<Mana>(caster)?.0.clone();
    let stats = reads.part::<Stats>(caster).map(|stats| *stats);
    let rates = mana.rates(stats);
    Some((mana, rates))
}
