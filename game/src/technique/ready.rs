//! A technique as it would go now: the blow, the shot and every need checked
//! against the fight's rules (`combat`, `ranged`).

use hecs::Entity;

use crate::base::reasons as reason;
use crate::base::skill::SkillId;
use crate::base::skill_book as skill;
use crate::combat::{self, BlowMods};
use crate::entity::{Area, Blow, Dash, Loose, Need, Performed, Recharging, StyleBonus, Technique};
use crate::ranged;
use crate::state::GameState;

use super::{
    Ready, Refusal, bonus_applies, continues, following, known, scaled, stamina, steps_of,
};

/// `ready`, except that a technique that can't be performed now still comes
/// back, with the reason, so a list can show it; `Err` only if `actor`
/// doesn't know it or has nothing to strike with.
pub(crate) fn inspect(
    state: &GameState,
    actor: Entity,
    technique: Entity,
) -> Result<(Ready, Option<Refusal>), Refusal> {
    let data = match state.part::<Technique>(technique) {
        Some(data) if known(state.reads(), actor).contains(&technique) => (*data).clone(),
        _ => return Err(Refusal::of(state, reason::UNKNOWN)),
    };
    let blow = state
        .part::<Blow>(technique)
        .map_or_else(Blow::default, |blow| *blow);
    let bonuses: Vec<&StyleBonus> = data
        .bonuses
        .iter()
        .filter(|bonus| bonus_applies(state.reads(), actor, bonus))
        .collect();
    let sum = |part: fn(&StyleBonus) -> i32| bonuses.iter().map(|&bonus| part(bonus)).sum::<i32>();
    // How long the run is that this would continue, if it continues one.
    let run = data
        .combo
        .as_ref()
        .and_then(|combo| continues(state.reads(), actor, combo));
    let combo = data.combo.as_ref().filter(|_| run.is_some());
    let loose = state.part::<Loose>(technique).map(|loose| *loose);
    let shot = loose.unwrap_or_default();
    let mut mods = BlowMods {
        accuracy: blow.accuracy
            + shot.accuracy
            + sum(|bonus| bonus.accuracy)
            + combo.map_or(0, |combo| combo.accuracy),
        damage_pct: blow.damage_pct
            + shot.damage_pct
            + sum(|bonus| bonus.damage_pct)
            + combo.map_or(0, |combo| combo.damage_pct),
        uses: data.uses.clone(),
        xp_pct: combo.map_or(0, |combo| combo.xp_pct) * run.unwrap_or(0),
        unarmed: blow.unarmed,
        spends: state
            .part::<crate::entity::Spends>(technique)
            .map_or(0, |spends| spends.0),
    };
    let book = state.blueprints.skills();
    // A shot's strike is the launcher's; why it can't shoot is a refusal.
    let fired = loose.map(|_| ranged::ready_fire(state, actor));
    let (strike, used, unfired) = match fired {
        Some(Ok(fired)) => {
            let used = skill::missile(state.reads(), book, fired.launch, &fired.strike);
            let mut strike = fired.strike;
            strike.accuracy += mods.accuracy;
            (strike, used, None)
        }
        Some(Err(reason)) => {
            let Some((strike, used)) = combat::blow_strike(state.reads(), book, actor, &mods)
            else {
                return Err(Refusal::Shot(reason));
            };
            (strike, used, Some(reason))
        }
        None => {
            let Some((strike, used)) = combat::blow_strike(state.reads(), book, actor, &mods)
            else {
                return Err(Refusal::of(state, reason::UNARMED));
            };
            (strike, used, None)
        }
    };
    // Mastery scales with the level the blow is struck at, read from the
    // strike, so the preview and the blow agree.
    mods.damage_pct += blow.mastery * i32::try_from(strike.level).unwrap_or(0);
    let mut riders = data.riders.clone();
    riders.extend(
        bonuses
            .iter()
            .flat_map(|bonus| bonus.riders.iter().copied()),
    );
    riders.extend(combo.iter().flat_map(|combo| combo.riders.iter().copied()));
    let ready = Ready {
        reach: data.reach,
        strike,
        mods,
        dash: state.part::<Dash>(technique).map(|dash| *dash),
        area: state.part::<Area>(technique).map(|area| *area),
        riders,
        stamina: scaled(data.stamina.into(), sum(|bonus| bonus.stamina_pct))
            .try_into()
            .unwrap_or(u32::MAX),
        recharge: scaled(data.recharge, sum(|bonus| bonus.recharge_pct)),
        styled: bonuses.iter().map(|bonus| bonus.style).collect(),
        performed: data.combo.as_ref().map(|combo| Performed {
            group: combo.group.clone(),
            step: combo.step,
            chain: run.unwrap_or(0) + 1,
        }),
        loose: loose.is_some(),
    };
    let blocked = unmet(
        state,
        actor,
        technique,
        &data,
        &used,
        ready.stamina,
        run.is_some(),
    )
    .or(unfired.map(Refusal::Shot));
    Ok((ready, blocked))
}

/// `actor` performing `technique`: they know it, it has recharged, and every
/// need is met.
pub(crate) fn ready(state: &GameState, actor: Entity, technique: Entity) -> Result<Ready, Refusal> {
    match inspect(state, actor, technique)? {
        (_, Some(reason)) => Err(reason),
        (ready, None) => Ok(ready),
    }
}

/// Why `technique` can't be performed now, if it can't: still recharging, a
/// need unmet (`used` is the skills its blow would use), or too little
/// stamina.
fn unmet(
    state: &GameState,
    actor: Entity,
    technique: Entity,
    data: &Technique,
    used: &[SkillId],
    stamina_cost: u32,
    continuing: bool,
) -> Option<Refusal> {
    let recharging = state
        .part::<Recharging>(technique)
        .is_some_and(|recharging| recharging.0.is_active(state.now));
    // The opener of a form with an open chain is not ready: the chain must
    // end before the form can start again.
    let mid_chain = data.combo.as_ref().is_some_and(|combo| {
        state
            .part::<Performed>(actor)
            .is_some_and(|chain| chain.group == combo.group)
            && steps_of(state.reads(), actor, &combo.group)
                .first()
                .is_some_and(|&(_, opener)| opener == technique)
    });
    if recharging || mid_chain {
        return Some(Refusal::of(state, reason::NOT_READY));
    }
    for (index, need) in data.requires.iter().enumerate() {
        let met = match need {
            Need::Wielding(skills) => skills.iter().all(|skill| used.contains(skill)),
            &Need::Skill(skill, level) => {
                skill::level(skill::xp(state.reads(), actor, skill)) >= level
            }
            Need::Continuing => {
                if !continuing {
                    return Some(Refusal::of(state, reason::OUT_OF_STEP));
                }
                true
            }
            &Need::Part(kind) => state
                .part::<crate::entity::Body>(actor)
                .is_some_and(|body| body.0.iter().any(|part| part.kind == kind)),
            &Need::Following(style) => following(state.reads(), actor, style),
        };
        if !met {
            return Some(Refusal::Reason {
                reason: state.blueprints.reasons().own(reason::UNMET),
                need: Some(index),
            });
        }
    }
    if stamina_cost > 0 {
        let enough = stamina(state, actor)
            .is_some_and(|(pool, rates)| pool.current(rates, state.now) >= stamina_cost);
        if !enough {
            return Some(Refusal::of(state, reason::NO_STAMINA));
        }
    }
    None
}
