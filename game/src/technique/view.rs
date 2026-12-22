//! The technique list's rows, read through `inspect` as the command is.

use hecs::Entity;

use crate::base::input::ItemRef;
use crate::cost::TICKS_PER_TURN;
use crate::entity::{Recharging, Technique};
use crate::state::GameState;

use super::ready::inspect;
use super::{StyleChange, TechniqueView, bonus_applies, continues, known, name, steps_of};

/// What the player knows, in the order they learned it. A form of two steps
/// or more is one row: the next step while its chain is open, else the opener.
pub fn techniques(state: &GameState) -> Vec<TechniqueView> {
    known(state.reads(), state.player())
        .iter()
        .filter_map(|&technique| {
            let combo = state
                .part::<Technique>(technique)
                .and_then(|data| data.combo.clone());
            // For a form: its steps, the opener whose recharge the row shows.
            let form = combo
                .as_ref()
                .map(|combo| steps_of(state.reads(), state.player(), &combo.group))
                .filter(|steps| steps.len() > 1);
            let mut recharging_of = technique;
            let mut step = None;
            if let (Some(combo), Some(steps)) = (&combo, &form) {
                if shown(state, steps) != technique {
                    return None;
                }
                recharging_of = steps[0].1;
                step = Some((combo.step, u32::try_from(steps.len()).unwrap_or(u32::MAX)));
            }
            let (ready, blocked) = inspect(state, state.player(), technique).ok()?;
            let recharge = if recharging_of == technique {
                ready.recharge
            } else {
                inspect(state, state.player(), recharging_of)
                    .ok()?
                    .0
                    .recharge
            };
            let left = state
                .part::<Recharging>(recharging_of)
                .map_or(0, |recharging| recharging.0.end().since(state.now));
            let (low, high) = ready.strike.range();
            Some(TechniqueView {
                technique: ItemRef::of(state.reads(), technique)?,
                name: name(state.reads(), technique),
                reach: ready.reach,
                shape: ready.area.map(|area| area.shape),
                damage: (ready.mods.scale(low), ready.mods.scale(high)),
                recharging: left.div_ceil(TICKS_PER_TURN),
                recharge: recharge.div_ceil(TICKS_PER_TURN),
                spends: ready.mods.spends,
                styled: ready
                    .styled
                    .iter()
                    .filter_map(|&style| state.blueprints.skills().get(style))
                    .map(|def| def.name.clone())
                    .collect(),
                changes: state
                    .part::<Technique>(technique)
                    .map(|data| {
                        data.bonuses
                            .iter()
                            .filter(|bonus| bonus_applies(state.reads(), state.player(), bonus))
                            .filter_map(|bonus| {
                                let style = state.blueprints.skills().get(bonus.style)?;
                                Some(StyleChange {
                                    style: style.name.clone(),
                                    accuracy: bonus.accuracy,
                                    damage_pct: bonus.damage_pct,
                                    recharge_pct: bonus.recharge_pct,
                                    stamina_pct: bonus.stamina_pct,
                                    rider: !bonus.riders.is_empty(),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                step,
                ability: state.part::<crate::entity::Ability>(technique).is_some(),
                blocked: blocked.map(|why| why.words(state, technique)),
            })
        })
        .collect()
}

/// The step of a form (`steps`, first first) the list shows: the one after
/// the player's last while a chain is open, else the opener.
fn shown(state: &GameState, steps: &[(u32, Entity)]) -> Entity {
    let next = steps
        .iter()
        .find(|&&(_, step)| {
            state
                .part::<Technique>(step)
                .and_then(|data| data.combo.clone())
                .is_some_and(|combo| continues(state.reads(), state.player(), &combo).is_some())
        })
        .unwrap_or(&steps[0]);
    next.1
}
