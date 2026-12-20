use hecs::Entity;

use crate::cost::TICKS_PER_TURN;
use crate::entity::{Recharging, Shape, Technique};
use crate::state::GameState;
use crate::state::Reads;
use crate::view::ItemRef;

use super::ready::{bonus_applies, continues, inspect, steps_of};
use super::{known, name};

/// One technique the player knows, for the technique list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TechniqueView {
    pub technique: ItemRef,
    /// Bare noun, e.g. "lunge".
    pub name: String,
    pub reach: i32,
    /// The ground it sweeps; `None` for one blow.
    pub shape: Option<Shape>,
    /// Damage range before the target's defences.
    pub damage: (i32, i32),
    /// Turns until it can be performed again; 0 when ready.
    pub recharging: u64,
    /// Turns it recharges for once performed.
    pub recharge: u64,
    /// Percent more it deals into an opening, and it ends one; 0 if it spends none.
    pub spends: u32,
    /// The styles whose bonuses it has now, by name.
    pub styled: Vec<String>,
    /// What each style it has now changes, so a list can say what the note
    /// "with Bow dancing" is worth.
    pub changes: Vec<StyleChange>,
    /// For a step of a form: which, of how many the player knows; `None`
    /// unless they know two steps or more of it.
    pub step: Option<(u32, u32)>,
    /// From the player's origin, never learned (ADR 0025).
    pub ability: bool,
    /// Why it can't be performed now, if it can't.
    pub blocked: Option<String>,
}

/// What one style's bonus changes in a technique, by the style's name. Each
/// number is a change (percent, or points of accuracy), 0 where it changes
/// nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleChange {
    pub style: String,
    pub accuracy: i32,
    pub damage_pct: i32,
    pub recharge_pct: i32,
    pub stamina_pct: i32,
    /// It adds an effect to the full hit.
    pub rider: bool,
}

/// What the player knows, in the order they learned it. A form of two steps
/// or more is one row: the next step while its chain is open, else the opener.
pub fn techniques(state: &GameState) -> Vec<TechniqueView> {
    let world = &state.world;
    known(Reads::of(world), state.player)
        .iter()
        .filter_map(|&technique| {
            let combo = state
                .part::<Technique>(technique)
                .and_then(|data| data.combo.clone());
            // For a form: its steps, the opener whose recharge the row shows.
            let form = combo
                .as_ref()
                .map(|combo| steps_of(Reads::of(world), state.player, &combo.group))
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
            let (ready, blocked) = inspect(state, state.player, technique).ok()?;
            let recharge = if recharging_of == technique {
                ready.recharge
            } else {
                inspect(state, state.player, recharging_of).ok()?.0.recharge
            };
            let left = state
                .part::<Recharging>(recharging_of)
                .map_or(0, |recharging| recharging.0.end().since(state.now));
            let (low, high) = ready.strike.range();
            Some(TechniqueView {
                technique: ItemRef::of(Reads::of(world), technique)?,
                name: name(Reads::of(world), technique),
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
                            .filter(|bonus| bonus_applies(Reads::of(world), state.player, bonus))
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
                .is_some_and(|combo| continues(state.reads(), state.player, &combo).is_some())
        })
        .unwrap_or(&steps[0]);
    next.1
}
