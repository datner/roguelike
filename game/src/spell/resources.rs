use hecs::{Entity, World};

use crate::command::DamageCause;
use crate::damage::Damage;
use crate::effect;
use crate::entity::{DamageTypes, Heat, Mana, Pool, PoolRates, Recharging, Stats, Timed};
use crate::state::GameState;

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
