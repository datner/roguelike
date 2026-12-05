use hecs::{Entity, World};

use crate::combat::{self, BlowMods, Dice};
use crate::command::Command;
use crate::entity::{
    Area, Blow, Combo, Dash, Loose, Need, Performed, Pool, PoolRates, Recharging, Rider, Stamina,
    Stats, StyleBonus, Technique,
};
use crate::ranged;
use crate::reason::{self, ReasonId};
use crate::skill::{self, SkillId};
use crate::state::GameState;

use super::perform::Perform;
use super::{known, name};

/// A technique as it would go now, checked the same way for the command, the
/// aim preview, the technique list and the AI.
#[derive(Debug, Clone)]
pub(crate) struct Ready {
    pub reach: i32,
    /// The blow as it would land, before the target's defences.
    pub strike: Dice,
    pub mods: BlowMods,
    pub dash: Option<Dash>,
    /// The ground it sweeps; `None` strikes the one creature aimed at.
    pub area: Option<Area>,
    /// What each full hit does besides its damage.
    pub riders: Vec<Rider>,
    pub stamina: u32,
    pub recharge: u64,
    /// The styles (by skill) whose bonuses it has now.
    pub styled: Vec<SkillId>,
    /// What performing it now records, for a step of a form.
    pub performed: Option<Performed>,
    /// It shoots (`Loose`) rather than strikes: `strike` is the shot's, from
    /// where the performer stands now.
    pub loose: bool,
}

/// `actor`'s stamina pool and its size and pace for their stats.
pub(crate) fn stamina(state: &GameState, actor: Entity) -> Option<(Pool, PoolRates)> {
    let world = &state.world;
    let pool = world.get::<&Stamina>(actor).ok()?.0.clone();
    let stats = world.get::<&Stats>(actor).ok().map(|stats| *stats);
    let mut rates = pool.rates(stats);
    // The phase's StaminaRecovery, the one place it is read. A pool spans a
    // change of phase only across stairs, so reading today's rate is enough.
    let slower = crate::phase::rule(state, actor, |rule| match rule {
        crate::phase::Rule::StaminaRecovery(pct) => Some(pct),
        _ => None,
    });
    let ticks = i64::try_from(rates.regen_ticks).unwrap_or(i64::MAX);
    rates.regen_ticks = u64::try_from(crate::phase::grown(ticks, slower)).unwrap_or(u64::MAX);
    Some((pool, rates))
}

/// `ready`, except that a technique that can't be performed now still comes
/// back, with the reason, so a list can show it; `Err` only if `actor`
/// doesn't know it or has nothing to strike with.
pub(crate) fn inspect(
    state: &GameState,
    actor: Entity,
    technique: Entity,
) -> Result<(Ready, Option<Refusal>), Refusal> {
    let world = &state.world;
    let data = match world.get::<&Technique>(technique) {
        Ok(data) if known(world, actor).contains(&technique) => (*data).clone(),
        _ => return Err(Refusal::of(state, reason::UNKNOWN)),
    };
    let blow = world
        .get::<&Blow>(technique)
        .map_or_else(|_| Blow::default(), |blow| *blow);
    let bonuses: Vec<&StyleBonus> = data
        .bonuses
        .iter()
        .filter(|bonus| bonus_applies(world, actor, bonus))
        .collect();
    let sum = |part: fn(&StyleBonus) -> i32| bonuses.iter().map(|&bonus| part(bonus)).sum::<i32>();
    // How long the run is that this would continue, if it continues one.
    let run = data
        .combo
        .as_ref()
        .and_then(|combo| continues(world, actor, combo));
    let combo = data.combo.as_ref().filter(|_| run.is_some());
    let loose = world.get::<&Loose>(technique).ok().map(|loose| *loose);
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
        spends: world
            .get::<&crate::entity::Spends>(technique)
            .map_or(0, |spends| spends.0),
    };
    let book = state.blueprints.skills();
    // A shot's strike is the launcher's; why it can't shoot is a refusal.
    let fired = loose.map(|_| ranged::ready_fire(state, actor));
    let (strike, used, unfired) = match fired {
        Some(Ok(fired)) => {
            let used = skill::missile(world, book, fired.launch, &fired.strike);
            let mut strike = fired.strike;
            strike.accuracy += mods.accuracy;
            (strike, used, None)
        }
        Some(Err(reason)) => {
            let Some((strike, used)) = combat::blow_strike(world, book, actor, &mods) else {
                return Err(Refusal::Shot(reason));
            };
            (strike, used, Some(reason))
        }
        None => {
            let Some((strike, used)) = combat::blow_strike(world, book, actor, &mods) else {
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
        dash: world.get::<&Dash>(technique).ok().map(|dash| *dash),
        area: world.get::<&Area>(technique).ok().map(|area| *area),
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

/// Why a technique can't be performed: a reason from `data/reasons.ron`, which
/// `words` fills, or, until `ranged`'s refusals are reasons too, the words of
/// a shot's own. `Why` carries no payload, so the need an `Unmet` names is
/// kept here, by its place in `requires`, and worded again from the world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    Reason {
        reason: ReasonId,
        need: Option<usize>,
    },
    Shot(String),
}

impl Refusal {
    pub(super) fn of(state: &GameState, name: &str) -> Self {
        Self::Reason {
            reason: state.blueprints.reasons().own(name),
            need: None,
        }
    }

    /// What the player reads, for `technique`.
    pub(crate) fn words(&self, state: &GameState, technique: Entity) -> String {
        match self {
            Self::Shot(words) => words.clone(),
            Self::Reason { reason, need } => {
                let with = name(&state.world, technique);
                let need = need.map_or_else(String::new, |at| need_words(state, technique, at));
                state.blueprints.reasons().words(*reason, &with, &need)
            }
        }
    }
}

/// The words for `technique`'s need number `index` in `requires`: the skills a
/// blow must use, a skill and its level, a body part's noun, or the style to
/// follow. A need that is not about the creature (`Continuing`) has none.
pub(crate) fn need_words(state: &GameState, technique: Entity, index: usize) -> String {
    let book = state.blueprints.skills();
    let named = |ids: &[SkillId]| {
        let names: Vec<String> = ids
            .iter()
            .filter_map(|&id| book.get(id).map(|def| def.name.clone()))
            .collect();
        names.join(" and ")
    };
    let Ok(data) = state.world.get::<&Technique>(technique) else {
        return String::new();
    };
    match data.requires.get(index) {
        Some(Need::Wielding(skills)) => named(skills),
        Some(&Need::Skill(skill, level)) => format!("{} {level}", named(&[skill])),
        Some(&Need::Part(kind)) => kind.noun().to_string(),
        Some(&Need::Following(style)) => format!("you to follow {}", named(&[style])),
        Some(Need::Continuing) | None => String::new(),
    }
}

/// `base` changed by `pct` percent; never below 0.
fn scaled(base: u64, pct: i32) -> u64 {
    let pct = u64::try_from(100 + i64::from(pct)).unwrap_or(0);
    base * pct / 100
}

/// How many steps the chain `combo` would continue has had, if `actor`'s chain
/// is open and its last step was the one before it.
pub(super) fn continues(world: &World, actor: Entity, combo: &Combo) -> Option<u32> {
    let last = world.get::<&Performed>(actor).ok()?;
    (last.group == combo.group && last.step + 1 == combo.step).then_some(last.chain)
}

/// The techniques `actor` knows in form `group`, with their steps, first step
/// first.
pub(super) fn steps_of(world: &World, actor: Entity, group: &str) -> Vec<(u32, Entity)> {
    let mut steps: Vec<(u32, Entity)> = known(world, actor)
        .into_iter()
        .filter_map(|technique| {
            let data = world.get::<&Technique>(technique).ok()?;
            let combo = data.combo.as_ref().filter(|combo| combo.group == group)?;
            Some((combo.step, technique))
        })
        .collect();
    steps.sort_by_key(|&(step, _)| step);
    steps
}

/// `data`'s recharge for `actor` now, scaled by the style bonuses it has.
fn recharge_of(world: &World, actor: Entity, data: &Technique) -> u64 {
    let pct = data
        .bonuses
        .iter()
        .filter(|bonus| bonus_applies(world, actor, bonus))
        .map(|bonus| bonus.recharge_pct)
        .sum();
    scaled(data.recharge, pct)
}

/// Whether `actor` follows `bonus`'s style at its level.
pub(super) fn bonus_applies(world: &World, actor: Entity, bonus: &StyleBonus) -> bool {
    following(world, actor, bonus.style)
        && skill::level(skill::xp(world, actor, bonus.style)) >= bonus.from_level
}

/// Ends `actor`'s open chain of form `group`: removes `Performed` and starts
/// the opener's recharge. Why here and not at each step: the opener recharges
/// once the chain is over, never while it goes (ADR 0024).
pub(super) fn close_chain(state: &mut GameState, actor: Entity, group: &str) {
    let _ = state.world.remove_one::<Performed>(actor);
    let Some(&(_, opener)) = steps_of(&state.world, actor, group).first() else {
        return;
    };
    let recharge = state
        .world
        .get::<&Technique>(opener)
        .map_or(0, |data| recharge_of(&state.world, actor, &data));
    if recharge > 0 {
        state
            .commands
            .push_back(Command::from(crate::verbs::Recharge {
                spell: opener,
                duration: recharge,
            }));
    }
}

/// Called where an action of `actor` becomes a turn (`time::submit` for the
/// player, `time::act` for a creature), before it runs: an open chain ends
/// unless `command` performs the form's next step.
pub(crate) fn end_chain(state: &mut GameState, actor: Entity, command: &Command) {
    let Some(chain) = state
        .world
        .get::<&Performed>(actor)
        .ok()
        .map(|chain| (*chain).clone())
    else {
        return;
    };
    if let &Command::Perform(
        Perform {
            actor: performer,
            technique,
            ..
        },
        _,
    ) = command
        && performer == actor
        && state.world.get::<&Technique>(technique).is_ok_and(|data| {
            data.combo
                .as_ref()
                .is_some_and(|combo| continues(&state.world, actor, combo).is_some())
        })
    {
        return;
    }
    close_chain(state, actor, &chain.group);
}

/// Whether `actor` follows the style whose skill is `style`.
fn following(world: &World, actor: Entity, style: SkillId) -> bool {
    crate::style::followed(world, actor)
        .into_iter()
        .any(|thing| {
            world
                .get::<&crate::entity::Style>(thing)
                .is_ok_and(|followed| followed.skill == style)
        })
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
    let world = &state.world;
    let recharging = world
        .get::<&Recharging>(technique)
        .is_ok_and(|recharging| recharging.0.is_active(state.now));
    // The opener of a form with an open chain is not ready: the chain must
    // end before the form can start again.
    let mid_chain = data.combo.as_ref().is_some_and(|combo| {
        world
            .get::<&Performed>(actor)
            .is_ok_and(|chain| chain.group == combo.group)
            && steps_of(world, actor, &combo.group)
                .first()
                .is_some_and(|&(_, opener)| opener == technique)
    });
    if recharging || mid_chain {
        return Some(Refusal::of(state, reason::NOT_READY));
    }
    for (index, need) in data.requires.iter().enumerate() {
        let met = match need {
            Need::Wielding(skills) => skills.iter().all(|skill| used.contains(skill)),
            &Need::Skill(skill, level) => skill::level(skill::xp(world, actor, skill)) >= level,
            Need::Continuing => {
                if !continuing {
                    return Some(Refusal::of(state, reason::OUT_OF_STEP));
                }
                true
            }
            &Need::Part(kind) => world
                .get::<&crate::entity::Body>(actor)
                .is_ok_and(|body| body.0.iter().any(|part| part.kind == kind)),
            &Need::Following(style) => following(world, actor, style),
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
