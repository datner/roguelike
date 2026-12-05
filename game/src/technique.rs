//! Techniques (ADR 0024): special actions done with the body and what it
//! wields, such as a lunge. They share the spell's effect half (shapes,
//! aiming) but not its payment: a technique costs a turn, a recharge and
//! stamina, and its blow is an ordinary blow (`combat::blow`), so it lands,
//! grazes and trains like a bump.

use hecs::{Entity, World};
use serde::{Deserialize, Serialize};

use crate::blueprint::BlueprintId;
use crate::verbs::Ride;

use crate::action::{Action, Asked, Cause, How, On, Reach, Verb};
use crate::combat::{self, BlowMods, Dice, Outcome};
use crate::command::Command;
use crate::cost::TICKS_PER_TURN;
use crate::entity::{
    Area, Blow, Dash, Name, Need, Pool, PoolRates, Position, Recharging, Rider, Shape, Stamina,
    Stats, StyleBonus, Technique, Telegraph, WindUp,
};
use crate::entity::{Combo, Loose, PartKind, Performed};
use crate::grammar::Subject;
use crate::holding;
use crate::map::Tile;
use crate::ranged;
use crate::reason::{self, ReasonId};
use crate::side;
use crate::skill::{self, Domain, SkillBook, SkillId};
use crate::spell;
use crate::state::GameState;
use crate::view::ItemRef;

/// A `Technique` as written in RON and saves: skills and effects by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechniqueDef {
    pub domain: Domain,
    #[serde(default = "one")]
    pub reach: i32,
    /// In ticks.
    #[serde(default)]
    pub recharge: u64,
    #[serde(default)]
    pub stamina: u32,
    #[serde(default)]
    pub requires: Vec<NeedDef>,
    #[serde(default)]
    pub riders: Vec<RiderDef>,
    #[serde(default)]
    pub uses: Option<Vec<String>>,
    #[serde(default)]
    pub bonuses: Vec<StyleBonusDef>,
    #[serde(default)]
    pub combo: Option<ComboDef>,
}

/// A `Combo` as written in RON and saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComboDef {
    pub group: String,
    pub step: u32,
    #[serde(default)]
    pub accuracy: i32,
    #[serde(default)]
    pub damage_pct: i32,
    #[serde(default)]
    pub riders: Vec<RiderDef>,
    #[serde(default)]
    pub xp_pct: u32,
}

/// A `StyleBonus` as written in RON and saves: the style by its skill's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyleBonusDef {
    pub style: String,
    #[serde(default)]
    pub from_level: u32,
    #[serde(default)]
    pub accuracy: i32,
    #[serde(default)]
    pub damage_pct: i32,
    #[serde(default)]
    pub recharge_pct: i32,
    #[serde(default)]
    pub stamina_pct: i32,
    #[serde(default)]
    pub riders: Vec<RiderDef>,
}

fn one() -> i32 {
    1
}

/// A `Need` as written in RON and saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NeedDef {
    Wielding(Vec<String>),
    Skill(String, u32),
    /// A style, by its skill's name.
    Following(String),
    Continuing,
    /// A body part of this kind.
    Part(PartKind),
}

/// A `Rider` as written in RON and saves: an effect by blueprint name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiderDef {
    Shove { tiles: i32 },
    Effect(String),
}

/// A name a `TechniqueDef` gives that the content lacks, or an id saved
/// content no longer has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Missing {
    Skill(String),
    Blueprint(String),
    SkillId(SkillId),
    BlueprintId(BlueprintId),
}

/// Names to ids, while a `TechniqueDef` resolves; ids to names, while a
/// `Technique` is saved.
pub(crate) struct Names<'a> {
    pub skills: &'a SkillBook,
    pub blueprint: &'a dyn Fn(&str) -> Option<BlueprintId>,
    pub blueprint_name: &'a dyn Fn(BlueprintId) -> Option<String>,
}

impl Names<'_> {
    fn skill(&self, name: &str) -> Result<SkillId, Missing> {
        self.skills
            .id(name)
            .ok_or_else(|| Missing::Skill(name.to_string()))
    }

    fn skills(&self, names: &[String]) -> Result<Vec<SkillId>, Missing> {
        let mut ids = names
            .iter()
            .map(|name| self.skill(name))
            .collect::<Result<Vec<_>, _>>()?;
        ids.sort();
        Ok(ids)
    }

    fn skill_name(&self, id: SkillId) -> Result<String, Missing> {
        self.skills
            .get(id)
            .map(|def| def.name.clone())
            .ok_or(Missing::SkillId(id))
    }

    fn skill_names(&self, ids: &[SkillId]) -> Result<Vec<String>, Missing> {
        ids.iter().map(|&id| self.skill_name(id)).collect()
    }

    fn rider(&self, rider: &RiderDef) -> Result<Rider, Missing> {
        Ok(match rider {
            &RiderDef::Shove { tiles } => Rider::Shove { tiles },
            RiderDef::Effect(name) => Rider::Effect(
                (self.blueprint)(name).ok_or_else(|| Missing::Blueprint(name.clone()))?,
            ),
        })
    }

    fn need(&self, need: &NeedDef) -> Result<Need, Missing> {
        Ok(match need {
            NeedDef::Wielding(skills) => Need::Wielding(self.skills(skills)?),
            NeedDef::Skill(skill, level) => Need::Skill(self.skill(skill)?, *level),
            NeedDef::Following(style) => Need::Following(self.skill(style)?),
            NeedDef::Continuing => Need::Continuing,
            &NeedDef::Part(kind) => Need::Part(kind),
        })
    }

    fn need_def(&self, need: &Need) -> Result<NeedDef, Missing> {
        Ok(match need {
            Need::Wielding(skills) => NeedDef::Wielding(self.skill_names(skills)?),
            Need::Skill(skill, level) => NeedDef::Skill(self.skill_name(*skill)?, *level),
            Need::Following(style) => NeedDef::Following(self.skill_name(*style)?),
            Need::Continuing => NeedDef::Continuing,
            &Need::Part(kind) => NeedDef::Part(kind),
        })
    }

    fn bonus(&self, bonus: &StyleBonusDef) -> Result<StyleBonus, Missing> {
        Ok(StyleBonus {
            style: self.skill(&bonus.style)?,
            from_level: bonus.from_level,
            accuracy: bonus.accuracy,
            damage_pct: bonus.damage_pct,
            recharge_pct: bonus.recharge_pct,
            stamina_pct: bonus.stamina_pct,
            riders: bonus
                .riders
                .iter()
                .map(|rider| self.rider(rider))
                .collect::<Result<_, _>>()?,
        })
    }

    fn bonus_def(&self, bonus: &StyleBonus) -> Result<StyleBonusDef, Missing> {
        Ok(StyleBonusDef {
            style: self.skill_name(bonus.style)?,
            from_level: bonus.from_level,
            accuracy: bonus.accuracy,
            damage_pct: bonus.damage_pct,
            recharge_pct: bonus.recharge_pct,
            stamina_pct: bonus.stamina_pct,
            riders: bonus
                .riders
                .iter()
                .map(|rider| self.rider_def(rider))
                .collect::<Result<_, _>>()?,
        })
    }

    fn combo(&self, combo: &ComboDef) -> Result<Combo, Missing> {
        Ok(Combo {
            group: combo.group.clone(),
            step: combo.step,
            accuracy: combo.accuracy,
            damage_pct: combo.damage_pct,
            riders: combo
                .riders
                .iter()
                .map(|rider| self.rider(rider))
                .collect::<Result<_, _>>()?,
            xp_pct: combo.xp_pct,
        })
    }

    fn combo_def(&self, combo: &Combo) -> Result<ComboDef, Missing> {
        Ok(ComboDef {
            group: combo.group.clone(),
            step: combo.step,
            accuracy: combo.accuracy,
            damage_pct: combo.damage_pct,
            riders: combo
                .riders
                .iter()
                .map(|rider| self.rider_def(rider))
                .collect::<Result<_, _>>()?,
            xp_pct: combo.xp_pct,
        })
    }

    fn rider_def(&self, rider: &Rider) -> Result<RiderDef, Missing> {
        Ok(match *rider {
            Rider::Shove { tiles } => RiderDef::Shove { tiles },
            Rider::Effect(id) => {
                RiderDef::Effect((self.blueprint_name)(id).ok_or(Missing::BlueprintId(id))?)
            }
        })
    }
}

impl TechniqueDef {
    /// The skills it names, for checking at load.
    pub(crate) fn names(&self) -> impl Iterator<Item = &String> {
        let needs = self.requires.iter().flat_map(|need| match need {
            NeedDef::Wielding(skills) => skills.iter().collect::<Vec<_>>(),
            NeedDef::Skill(skill, _) | NeedDef::Following(skill) => vec![skill],
            NeedDef::Continuing | NeedDef::Part(_) => Vec::new(),
        });
        let styles = self.bonuses.iter().map(|bonus| &bonus.style);
        needs.chain(self.uses.iter().flatten()).chain(styles)
    }

    /// The effect blueprints it applies, for checking at load.
    pub(crate) fn effects(&self) -> impl Iterator<Item = &String> {
        let bonuses = self.bonuses.iter().flat_map(|bonus| &bonus.riders);
        let combo = self.combo.iter().flat_map(|combo| &combo.riders);
        self.riders
            .iter()
            .chain(bonuses)
            .chain(combo)
            .filter_map(|rider| match rider {
                RiderDef::Effect(name) => Some(name),
                RiderDef::Shove { .. } => None,
            })
    }

    /// With every name resolved, or the first one `names` lacks.
    pub(crate) fn resolve(&self, names: &Names<'_>) -> Result<Technique, Missing> {
        let requires = self
            .requires
            .iter()
            .map(|need| names.need(need))
            .collect::<Result<_, Missing>>()?;
        Ok(Technique {
            domain: self.domain,
            reach: self.reach,
            recharge: self.recharge,
            stamina: self.stamina,
            requires,
            riders: self
                .riders
                .iter()
                .map(|rider| names.rider(rider))
                .collect::<Result<_, _>>()?,
            uses: self
                .uses
                .as_ref()
                .map(|uses| names.skills(uses))
                .transpose()?,
            bonuses: self
                .bonuses
                .iter()
                .map(|bonus| names.bonus(bonus))
                .collect::<Result<_, _>>()?,
            combo: self
                .combo
                .as_ref()
                .map(|combo| names.combo(combo))
                .transpose()?,
        })
    }

    /// `technique` with every id named, or the first one `names` lacks.
    pub(crate) fn of(technique: &Technique, names: &Names<'_>) -> Result<Self, Missing> {
        let requires = technique
            .requires
            .iter()
            .map(|need| names.need_def(need))
            .collect::<Result<_, Missing>>()?;
        Ok(Self {
            domain: technique.domain,
            reach: technique.reach,
            recharge: technique.recharge,
            stamina: technique.stamina,
            requires,
            riders: technique
                .riders
                .iter()
                .map(|rider| names.rider_def(rider))
                .collect::<Result<_, _>>()?,
            uses: technique
                .uses
                .as_ref()
                .map(|uses| names.skill_names(uses))
                .transpose()?,
            bonuses: technique
                .bonuses
                .iter()
                .map(|bonus| names.bonus_def(bonus))
                .collect::<Result<_, _>>()?,
            combo: technique
                .combo
                .as_ref()
                .map(|combo| names.combo_def(combo))
                .transpose()?,
        })
    }
}

/// The techniques `creature` knows, in the order it learned them.
pub(crate) fn known(world: &World, creature: Entity) -> Vec<Entity> {
    holding::attached(world, creature)
        .into_iter()
        .filter(|&thing| world.satisfies::<&Technique>(thing))
        .collect()
}

/// Whether `creature` knows a technique called `name` (its bare noun).
pub(crate) fn knows(world: &World, creature: Entity, name: &str) -> bool {
    known(world, creature).into_iter().any(|technique| {
        world
            .get::<&Name>(technique)
            .is_ok_and(|known| known.0 == name)
    })
}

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
    fn of(state: &GameState, name: &str) -> Self {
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
fn continues(world: &World, actor: Entity, combo: &Combo) -> Option<u32> {
    let last = world.get::<&Performed>(actor).ok()?;
    (last.group == combo.group && last.step + 1 == combo.step).then_some(last.chain)
}

/// The techniques `actor` knows in form `group`, with their steps, first step
/// first.
fn steps_of(world: &World, actor: Entity, group: &str) -> Vec<(u32, Entity)> {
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
fn bonus_applies(world: &World, actor: Entity, bonus: &StyleBonus) -> bool {
    following(world, actor, bonus.style)
        && skill::level(skill::xp(world, actor, bonus.style)) >= bonus.from_level
}

/// Ends `actor`'s open chain of form `group`: removes `Performed` and starts
/// the opener's recharge. Why here and not at each step: the opener recharges
/// once the chain is over, never while it goes (ADR 0024).
fn close_chain(state: &mut GameState, actor: Entity, group: &str) {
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

pub(crate) fn name(world: &World, technique: Entity) -> String {
    world
        .get::<&Name>(technique)
        .map_or_else(|_| "technique".to_string(), |name| name.0.clone())
}

/// Where a technique aimed at a tile goes: whom it strikes and where its
/// performer ends up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Footprint {
    /// Who the blows fall on, in `SpawnSeq` order for an area.
    pub targets: Vec<Entity>,
    /// Where the performer stands when the blows land.
    pub stand: (i32, i32),
    /// The ground an area technique sweeps; empty for one blow.
    pub area: Vec<(i32, i32)>,
}

/// What `ready` aimed at `at` would strike from where `actor` stands, or why
/// it can't. One blow needs an enemy on `at`, in reach and view, on a
/// straight or diagonal line with open, empty ground between. An area is
/// aimed like a spell of its shape (ADR 0014) and must catch an enemy.
pub(crate) fn footprint(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    at: (i32, i32),
) -> Result<Footprint, Refusal> {
    let Some(from) = ranged::position(state, actor) else {
        return Err(Refusal::of(state, reason::NOWHERE));
    };
    if let Some(area) = ready.area {
        return swept(state, actor, ready, area, from, at);
    }
    if ready.loose {
        return loosed(state, actor, ready, from, at);
    }
    if from == at {
        return Err(Refusal::of(state, reason::AT_SELF));
    }
    let (dx, dy) = (at.0 - from.0, at.1 - from.1);
    if dx != 0 && dy != 0 && dx.abs() != dy.abs() {
        return Err(Refusal::of(state, reason::NOT_IN_LINE));
    }
    let distance = dx.abs().max(dy.abs());
    if distance > ready.reach {
        return Err(Refusal::of(state, reason::OUT_OF_REACH));
    }
    if !in_view(state, actor, at) {
        return Err(Refusal::of(state, reason::UNSEEN));
    }
    let step = (dx.signum(), dy.signum());
    let between = (1..distance).map(|k| (from.0 + step.0 * k, from.1 + step.1 * k));
    for tile in between {
        if !Tile::is_open(state.map.get(tile.0, tile.1)) || spell::occupied(&state.world, tile) {
            return Err(Refusal::of(state, reason::IN_THE_WAY));
        }
    }
    let target = creature_at(&state.world, at)
        .filter(|&target| side::enemies(&state.world, actor, target))
        .ok_or_else(|| Refusal::of(state, reason::NO_ENEMY))?;
    let moves = ready
        .dash
        .map_or(0, |dash| dash.tiles.clamp(0, distance - 1));
    Ok(Footprint {
        targets: vec![target],
        stand: (from.0 + step.0 * moves, from.1 + step.1 * moves),
        area: Vec::new(),
    })
}

/// Whom the wielded weapon's shape strikes besides a one-creature
/// technique's target, from where the performer stands when the blow lands
/// (`footprint.stand`, after a dash): what `Perform`'s Do strikes through
/// `command::shaped_blow`, for the preview and the forecast. Nothing for an
/// area (its footprint is its shape), a shot or an unarmed blow (ADR 0028).
pub(crate) fn shaped(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    footprint: &Footprint,
) -> Vec<Entity> {
    match footprint.targets.as_slice() {
        [target] if ready.area.is_none() && !ready.loose && !ready.mods.unarmed => {
            crate::command::shaped_victims_from(state, actor, footprint.stand, *target)
        }
        _ => Vec::new(),
    }
}

/// The ground a performance of `ready` at `at` would strike, for a forecast
/// (`ai::intent`): a shot's line of flight from where it is loosed, an area's
/// tiles, else the struck creatures' tiles (as a wind-up marks them).
pub(crate) fn marked(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    footprint: &Footprint,
    at: (i32, i32),
) -> Vec<(i32, i32)> {
    if ready.loose
        && let Ok(shot) = fired(state, actor, ready, footprint.stand)
    {
        return ranged::flight(state, actor, footprint.stand, at, shot.range).path;
    }
    if !footprint.area.is_empty() {
        return footprint.area.clone();
    }
    footprint
        .targets
        .iter()
        .chain(&shaped(state, actor, ready, footprint))
        .filter_map(|&target| ranged::position(state, target))
        .collect()
}

/// A shot's footprint: aimed within reach and view, stepping back first if it
/// dashes away (open, empty ground behind), then flying as a plain shot does
/// from there (`ranged::flight`): whoever is first in line must be an enemy.
pub(crate) fn loosed(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    from: (i32, i32),
    at: (i32, i32),
) -> Result<Footprint, Refusal> {
    if from == at {
        return Err(Refusal::of(state, reason::AT_SELF));
    }
    if ranged::distance(from, at) > ready.reach {
        return Err(Refusal::of(state, reason::OUT_OF_REACH));
    }
    if !in_view(state, actor, at) {
        return Err(Refusal::of(state, reason::UNSEEN));
    }
    let mut stand = from;
    if let Some(dash) = ready.dash.filter(|dash| dash.away) {
        let back = ((from.0 - at.0).signum(), (from.1 - at.1).signum());
        for _ in 0..dash.tiles {
            let next = (stand.0 + back.0, stand.1 + back.1);
            if !Tile::is_open(state.map.get(next.0, next.1)) || spell::occupied(&state.world, next)
            {
                return Err(Refusal::of(state, reason::NO_ROOM_BEHIND));
            }
            stand = next;
        }
    }
    let shot = fired(state, actor, ready, stand)?;
    let flight = ranged::flight(state, actor, stand, at, shot.range);
    let target = flight
        .hit
        .filter(|&target| side::enemies(&state.world, actor, target))
        .ok_or_else(|| Refusal::of(state, reason::NO_ENEMY))?;
    Ok(Footprint {
        targets: vec![target],
        stand,
        area: Vec::new(),
    })
}

/// The shot a `Loose` technique fires from `stand`: the launcher's next
/// arrow (`ranged::ready_fire_from`, so point blank is judged there), surer
/// and harder by its mods. Its damage is scaled here, since the shot rolls
/// it itself; `ready.strike` stays unscaled, as a blow's does.
pub(crate) fn fired(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    stand: (i32, i32),
) -> Result<ranged::Ready, Refusal> {
    let mut shot = ranged::ready_fire_from(state, actor, Some(stand)).map_err(Refusal::Shot)?;
    let (low, high) = shot.strike.range();
    shot.strike.accuracy += ready.mods.accuracy;
    shot.strike.min = ready.mods.scale(low);
    shot.strike.max = ready.mods.scale(high);
    shot.strike.bonus = 0;
    Ok(shot)
}

fn in_view(state: &GameState, actor: Entity, at: (i32, i32)) -> bool {
    actor != state.player || state.visible.get(at.0, at.1).copied().unwrap_or(false)
}

/// An area technique's footprint: the shape's ground (`spell::cover`, so a
/// spell and a technique of one shape catch the same creatures), aimed as a
/// spell of that shape is, catching at least one enemy.
fn swept(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    area: Area,
    from: (i32, i32),
    at: (i32, i32),
) -> Result<Footprint, Refusal> {
    match area.shape {
        Shape::Nova { .. } => {}
        Shape::Cone | Shape::Beam if from == at => {
            return Err(Refusal::of(state, reason::AT_SELF));
        }
        Shape::Cone | Shape::Beam => {}
        Shape::Burst { .. } => {
            if ranged::distance(from, at) > ready.reach {
                return Err(Refusal::of(state, reason::OUT_OF_REACH));
            }
            if !in_view(state, actor, at) {
                return Err(Refusal::of(state, reason::UNSEEN));
            }
        }
    }
    let spell::Cover {
        tiles, mut caught, ..
    } = spell::cover(state, actor, area, from, at, ready.reach);
    // A blow never falls on its own performer.
    caught.retain(|&target| target != actor);
    if !caught
        .iter()
        .any(|&target| side::enemies(&state.world, actor, target))
    {
        return Err(Refusal::of(state, reason::NO_ENEMY));
    }
    Ok(Footprint {
        targets: caught,
        stand: from,
        area: tiles,
    })
}

/// The living creature standing on `at`, if any.
pub(crate) fn creature_at(world: &World, at: (i32, i32)) -> Option<Entity> {
    world
        .query::<(Entity, &Position, &crate::entity::Health)>()
        .without::<&crate::entity::Dead>()
        .iter()
        .find(|&(_, pos, _)| (pos.x, pos.y) == at)
        .map(|(entity, _, _)| entity)
}

/// Why `Perform` can't go: readiness first, then where it is aimed.
/// `Refusal::words` words it for the refused input, from the same world.
pub(crate) fn refusal(
    state: &GameState,
    actor: Entity,
    technique: Entity,
    at: (i32, i32),
) -> Option<Refusal> {
    match ready(state, actor, technique) {
        Err(refusal) => Some(refusal),
        Ok(ready) => footprint(state, actor, &ready, at).err(),
    }
}

/// `actor` performs `technique`, which it knows, at the tile `at` (ADR 0024):
/// a verb (ADR 0037). Its blows are `Strike`s caused by it, and a loosed
/// shot's `Strike` and `Land` are its consequences too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Perform {
    pub actor: Entity,
    pub technique: Entity,
    pub at: (i32, i32),
}

impl Verb for Perform {
    const NAME: &'static str = "Perform";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn on(&self, _state: &GameState) -> On {
        On::Tile(self.at.0, self.at.1)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.technique)]
    }

    /// Its footprint finds what it strikes; its skills are its blows' own
    /// (`Strike::how_in`), named when each strikes.
    fn how(&self, state: &GameState) -> How {
        How {
            means: crate::means::of(
                &state.world,
                &state.blueprints,
                &[Some(self.technique)],
                crate::means::MeansId::MELEE,
            ),
            reach: Reach::Footprint,
            with: Some(self.technique),
            ..How::default()
        }
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        Some(crate::cost::PERFORM)
    }

    fn ask(&self, _state: &GameState) {}

    /// What `refusal` finds: the technique isn't ready, or can't be aimed
    /// there. A shot's own refusal (`ranged`, no reasons yet) is `not_ready`.
    fn unreachable(&self, state: &GameState, _action: &Action, _ask: &()) -> Option<ReasonId> {
        Some(match refusal(state, self.actor, self.technique, self.at)? {
            Refusal::Reason { reason, .. } => reason,
            Refusal::Shot(_) => state.blueprints.reasons().own(reason::NOT_READY),
        })
    }

    /// A technique that looses a shot provokes as a shot, its own step back
    /// with it (`PartingShot`): both are one action, begun inside reach. A
    /// melee technique never provokes.
    fn provokes(&self, state: &GameState, _ask: &()) -> Option<crate::opportunity::Provoked> {
        ready(state, self.actor, self.technique)
            .ok()
            .filter(|ready| ready.loose)
            .map(|_| crate::opportunity::Provoked::Shot)
    }

    fn act(self, state: &mut GameState, action: &Action, _asked: Asked<()>) {
        perform(state, action, self);
    }
}

impl From<Perform> for Command {
    fn from(verb: Perform) -> Self {
        Command::Perform(verb, None)
    }
}

/// `Perform`'s Do: pays, moves the performer if it dashes, strikes, and
/// starts the recharge.
fn perform(state: &mut GameState, action: &Action, verb: Perform) {
    let Perform {
        actor,
        technique,
        at,
    } = verb;
    let Ok(ready) = ready(state, actor, technique) else {
        return;
    };
    let Ok(footprint) = footprint(state, actor, &ready, at) else {
        return;
    };
    if ready.stamina > 0
        && let Some((pool, rates)) = stamina(state, actor)
    {
        let spent = pool.spend(ready.stamina, rates, state.now);
        let _ = state.world.insert_one(actor, Stamina(spent));
    }
    // A step of a form recharges nothing itself: the opener recharges when
    // the chain ends (`close_chain`).
    if let Some(performed) = ready.performed.clone() {
        let group = performed.group.clone();
        let step = performed.step;
        let _ = state.world.insert_one(actor, performed);
        if !steps_of(&state.world, actor, &group)
            .iter()
            .any(|&(other, _)| other > step)
        {
            close_chain(state, actor, &group);
        }
    } else if ready.recharge > 0 {
        state
            .commands
            .push_back(Command::from(crate::verbs::Recharge {
                spell: technique,
                duration: ready.recharge,
            }));
    }
    crate::command::relocate(state, actor, footprint.stand, crate::fx::Moved::Leapt);
    if actor == state.player && ranged::position(state, actor) != Some(at) {
        state.commands.push_back(Command::FindItems(actor));
    }
    if let Ok(wind_up) = state.world.get::<&WindUp>(technique).map(|w| *w) {
        let tiles = if footprint.area.is_empty() {
            footprint
                .targets
                .iter()
                .filter_map(|&target| ranged::position(state, target))
                .collect()
        } else {
            footprint.area.clone()
        };
        wind(state, actor, technique, tiles, wind_up);
        return;
    }
    if ready.loose {
        // The shot logs, lands, breaks and trains as a plain shot does.
        if let Ok(shot) = fired(state, actor, &ready, footprint.stand) {
            ranged::launch(state, actor, shot, at);
        }
        return;
    }
    // Content always gives a technique its `Verb` (checked at load).
    let (verb, at_target) = state
        .world
        .get::<&crate::entity::Verb>(technique)
        .map_or_else(
            |_| (name(&state.world, technique), false),
            |verb| (verb.word.clone(), verb.at),
        );
    let aimed = match footprint.targets.as_slice() {
        [target] if ready.area.is_none() => {
            let target = Subject::of(&state.world, *target).noun().to_string();
            if at_target {
                format!("at {target}")
            } else {
                target
            }
        }
        _ => String::new(),
    };
    let message = Subject::of(&state.world, actor).sentence(&verb, &aimed);
    state.log.push(message);
    let one = ready.area.is_none();
    for target in footprint.targets {
        // Riders follow a full hit's damage in the queue, so a target the
        // blow kills is neither shoved nor affected. A one-creature blow
        // also strikes what the weapon's shape catches, riderless; an area's
        // footprint is already its shape (ADR 0028).
        let cause = Some(Cause::Consequence(action.id));
        let via = Some(technique);
        let outcome = if one {
            crate::command::shaped_blow(state, actor, target, &ready.mods, via, cause)
        } else {
            combat::blow(state, actor, target, &ready.mods, via, cause)
        };
        if outcome == Some(Outcome::Hit) {
            for rider in &ready.riders {
                state.commands.push_back(
                    Ride {
                        actor,
                        target,
                        rider: *rider,
                    }
                    .into(),
                );
            }
        }
    }
}

/// Winds `technique` up: a `Telegraph` effect on `actor` marking `tiles`,
/// which lands when it expires (`land`).
fn wind(
    state: &mut GameState,
    actor: Entity,
    technique: Entity,
    tiles: Vec<(i32, i32)>,
    wind_up: WindUp,
) {
    let timed = crate::entity::Timed {
        start: state.now,
        duration: wind_up.ticks,
    };
    let spawn = crate::spawn::Spawn::blueprint("Telegraph")
        .with(timed)
        .with(crate::entity::EffectTarget(actor))
        .with(Telegraph { technique, tiles })
        .attached_to(actor);
    match state.spawn(spawn) {
        Ok(telegraph) => {
            let what = name(&state.world, technique);
            let message =
                Subject::of(&state.world, actor).sentence("wind", &format!("up a {what}"));
            state.log.push(message);
            crate::effect::schedule_expiry(state, telegraph);
        }
        Err(err) => {
            // Content is checked at load: a spawn of a named blueprint failing
            // here is a bug, said quietly to the player and loudly to tests.
            debug_assert!(false, "the Telegraph blueprint exists: {err}");
            state.log.push("The wind-up comes to nothing.".to_string());
        }
    }
}

/// A wind-up's blow, from `effect::expire_effect`: an ordinary blow (the
/// technique's, as it stands now) on every enemy standing in the marked
/// tiles. Whoever stepped out is spared.
pub(crate) fn land(
    state: &mut GameState,
    actor: Entity,
    telegraph: &Telegraph,
    cause: Option<Cause>,
) {
    if state.world.satisfies::<&crate::entity::Dead>(actor) {
        return;
    }
    let Ok((ready, _)) = inspect(state, actor, telegraph.technique) else {
        return;
    };
    let verb = state
        .world
        .get::<&crate::entity::Verb>(telegraph.technique)
        .map_or_else(
            |_| name(&state.world, telegraph.technique),
            |verb| verb.word.clone(),
        );
    let message = Subject::of(&state.world, actor).sentence(&verb, "");
    state.log.push(message);
    let mut struck: Vec<(crate::entity::SpawnSeq, Entity)> = state
        .world
        .query::<(Entity, &Position, &crate::entity::SpawnSeq)>()
        .with::<&crate::entity::Health>()
        .without::<&crate::entity::Dead>()
        .iter()
        .filter(|&(other, pos, _)| {
            telegraph.tiles.contains(&(pos.x, pos.y)) && side::enemies(&state.world, actor, other)
        })
        .map(|(other, _, seq)| (*seq, other))
        .collect();
    struck.sort();
    for (_, target) in struck {
        if combat::blow(
            state,
            actor,
            target,
            &ready.mods,
            Some(telegraph.technique),
            cause,
        ) == Some(Outcome::Hit)
        {
            for rider in &ready.riders {
                state.commands.push_back(
                    Ride {
                        actor,
                        target,
                        rider: *rider,
                    }
                    .into(),
                );
            }
        }
    }
}

/// `actor`'s wind-up, if it has one under way.
pub(crate) fn winding_up(world: &World, actor: Entity) -> Option<Entity> {
    holding::attached(world, actor)
        .into_iter()
        .find(|&effect| world.satisfies::<&Telegraph>(effect))
}

/// Making `target` an opening, or moving it, while it winds up staggers it.
/// Returns whether there was a wind-up to break.
pub(crate) fn stagger(state: &mut GameState, target: Entity) -> bool {
    let Some(telegraph) = winding_up(&state.world, target) else {
        return false;
    };
    holding::detach(&mut state.world, target, telegraph);
    let _ = state.world.despawn(telegraph);
    let message = Subject::of(&state.world, target).sentence("stagger", "");
    state.log.push(message);
    true
}

/// Every tile a wind-up in view will strike, for drawing.
pub(crate) fn telegraphed(state: &GameState) -> Vec<(i32, i32)> {
    let mut query = state.world.query::<&Telegraph>();
    query
        .iter()
        .flat_map(|telegraph| telegraph.tiles.iter().copied())
        .filter(|&(x, y)| state.visible.get(x, y) == Some(&true))
        .collect()
}

/// Why the player's step in `dir` deserves a second thought: it ends on a
/// tile a wind-up in view will strike (docs/plans/fights-2.md). A bump at a
/// creature is no step, so it is never warned; a swap with your own summon
/// is. The frontend's flow decides what a warning does.
pub fn step_warning(state: &GameState, dir: crate::input::Dir) -> Option<&'static str> {
    let at = *state.world.get::<&Position>(state.player).ok()?;
    let (dx, dy) = dir.delta();
    let to = (at.x + dx, at.y + dy);
    if crate::command::fightable_at(state, state.player, to) {
        return None;
    }
    if telegraphed(state).contains(&to) {
        return Some("A blow is about to land there. Step again to go anyway.");
    }
    // A hazard seen on the tile (caltrops) hurts whoever steps onto it.
    crate::explore::known_hazards(state)
        .contains(&to)
        .then_some("Something sharp lies there. Step again to go anyway.")
}

/// Applies `Command::Ride`: `rider` on `target`, unless the hit killed it (its
/// `Die` is queued after the rider, so health is what tells).
pub(crate) fn ride(state: &mut GameState, actor: Entity, target: Entity, rider: Rider) {
    let alive = state
        .world
        .get::<&crate::entity::Health>(target)
        .is_ok_and(|health| health.current > 0);
    if !alive {
        return;
    }
    match rider {
        Rider::Shove { tiles } => shove(state, actor, target, tiles),
        Rider::Effect(blueprint) => {
            crate::effect::apply_effect(state, target, blueprint, Some(actor));
        }
    }
}

/// How a shove ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ends {
    /// Over the edge: into this chasm or deep water.
    Drop(Tile),
    /// Driven into a wall, a closed door or a creature: an opening.
    Stopped,
    /// All the tiles it had, across open floor.
    Free,
}

/// Where a shove leaves its target and how it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Landing {
    pub at: (i32, i32),
    pub ends: Ends,
}

/// Where `pusher`'s shove of up to `tiles` leaves `target`: straight away,
/// a tile at a time. One function for the shove and for the AI's forecast of
/// it, so the two agree as `footprint` makes aim and cast agree. Reads only.
pub(crate) fn shove_landing(
    state: &GameState,
    pusher: Entity,
    target: Entity,
    tiles: i32,
) -> Option<Landing> {
    let from = ranged::position(state, pusher)?;
    let start = ranged::position(state, target)?;
    let step = ((start.0 - from.0).signum(), (start.1 - from.1).signum());
    let mut at = start;
    for _ in 0..tiles {
        let next = (at.0 + step.0, at.1 + step.1);
        let tile = state.map.get(next.0, next.1);
        if step != (0, 0)
            && Tile::is_drop(tile)
            && let Some(&drop) = tile
        {
            return Some(Landing {
                at,
                ends: Ends::Drop(drop),
            });
        }
        if step == (0, 0) || !Tile::is_open(tile) || spell::occupied(&state.world, next) {
            return Some(Landing {
                at,
                ends: Ends::Stopped,
            });
        }
        at = next;
    }
    Some(Landing {
        at,
        ends: Ends::Free,
    })
}

/// `target` moves straight away from `pusher` (`shove_landing`). No RNG and
/// no damage from what it meets.
pub(crate) fn shove(state: &mut GameState, pusher: Entity, target: Entity, tiles: i32) {
    let Some(start) = ranged::position(state, target) else {
        return;
    };
    let Some(Landing { at, ends }) = shove_landing(state, pusher, target, tiles) else {
        return;
    };
    crate::sleep::harmed(state, target);
    // Before a drop too: the player hauls out of water where the shove left them.
    crate::command::relocate(state, target, at, crate::fx::Moved::Shoved);
    // A broken wind-up leaves it open: a free shove makes no opening of its own.
    let broken = at != start && stagger(state, target);
    match ends {
        Ends::Drop(Tile::DeepWater) => {
            return state
                .commands
                .push_back(Command::from(crate::verbs::Sink(target)));
        }
        Ends::Drop(_) => {
            return state
                .commands
                .push_back(Command::from(crate::verbs::Fall(target)));
        }
        // Driven into something solid: an opening. A shove across open floor makes none.
        Ends::Stopped => crate::effect::unbalance(state, target),
        Ends::Free if broken => crate::effect::unbalance(state, target),
        Ends::Free => {}
    }
    let shoved = Subject::of(&state.world, target);
    if at == start {
        state.log.push(shoved.sentence("hold", "firm"));
        return;
    }
    state.log.push(shoved.sentence("be", "shoved back"));
    if target == state.player {
        state.commands.push_back(Command::FindItems(target));
    }
}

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
    known(world, state.player)
        .iter()
        .filter_map(|&technique| {
            let combo = world
                .get::<&Technique>(technique)
                .ok()
                .and_then(|data| data.combo.clone());
            // For a form: its steps, the opener whose recharge the row shows.
            let form = combo
                .as_ref()
                .map(|combo| steps_of(world, state.player, &combo.group))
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
            let left = world
                .get::<&Recharging>(recharging_of)
                .map_or(0, |recharging| recharging.0.end().since(state.now));
            let (low, high) = ready.strike.range();
            Some(TechniqueView {
                technique: ItemRef::of(world, technique)?,
                name: name(world, technique),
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
                changes: world
                    .get::<&Technique>(technique)
                    .map(|data| {
                        data.bonuses
                            .iter()
                            .filter(|bonus| bonus_applies(world, state.player, bonus))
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
                ability: world.satisfies::<&crate::entity::Ability>(technique),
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
                .world
                .get::<&Technique>(step)
                .ok()
                .and_then(|data| data.combo.clone())
                .is_some_and(|combo| continues(&state.world, state.player, &combo).is_some())
        })
        .unwrap_or(&steps[0]);
    next.1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::Damage;
    use crate::entity::{DamageTypeId, DamageTypes, Health, Learner, Stat, Weapon};
    use crate::input::{Dir, PlayerAction};
    use crate::state::tests::bare_state;
    use crate::testkit::{last_log, see_everything, sure_hits, thing};
    use crate::time::take_turn;

    /// A lunge as `Lunge.ron` has it, needing what `needs` names.
    fn lunge(stamina: u32, needs: Vec<Need>) -> Technique {
        Technique {
            domain: Domain::Martial,
            reach: 2,
            recharge: 500,
            stamina,
            requires: needs,
            riders: Vec::new(),
            uses: None,
            bonuses: Vec::new(),
            combo: None,
        }
    }

    fn pierce(state: &GameState) -> SkillId {
        state.blueprints.skills().id("Pierce").unwrap()
    }

    /// A bare room, everything in view, the player holding a thrusting blade
    /// in the right hand and knowing a lunge that needs Pierce.
    fn lunger() -> (GameState, Entity) {
        let mut state = bare_state();
        see_everything(&mut state);
        wield(&mut state, &[DamageTypeId::PIERCING]);
        let needs = vec![Need::Wielding(vec![pierce(&state)])];
        let technique = learn(&mut state, lunge(0, needs), Blow::default());
        (state, technique)
    }

    fn wield(state: &mut GameState, kinds: &[DamageTypeId]) -> Entity {
        let player = state.player;
        thing("blade")
            .item()
            .with(Weapon {
                min: 2,
                max: 2,
                stat: Stat::Agility,
                types: DamageTypes::of(kinds),
            })
            .equipped_on(player, 2)
            .make(state)
    }

    fn learn(state: &mut GameState, technique: Technique, blow: Blow) -> Entity {
        let player = state.player;
        thing("lunge")
            .with(technique)
            .with(crate::entity::Verb {
                word: "lunge".to_string(),
                at: true,
            })
            .with(Dash {
                tiles: 1,
                away: false,
            })
            .with(blow)
            .attached_to(player)
            .make(state)
    }

    fn goblin(state: &mut GameState, at: (i32, i32)) -> Entity {
        thing("goblin")
            .at(at.0, at.1)
            .health(10)
            .hostile()
            .make(state)
    }

    fn perform(state: &mut GameState, technique: Entity, at: (i32, i32)) {
        let technique = ItemRef::of(&state.world, technique).unwrap();
        take_turn(state, PlayerAction::Perform { technique, at });
    }

    fn at(state: &GameState, who: Entity) -> (i32, i32) {
        ranged::position(state, who).unwrap()
    }

    fn health(state: &GameState, who: Entity) -> i32 {
        state.world.get::<&Health>(who).unwrap().current
    }

    /// The real brute and a player beside it, from the data.
    fn brute_beside_player() -> (GameState, Entity) {
        let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::tests::bare_state_with(data);
        let brute = state
            .spawn(crate::spawn::Spawn::blueprint("GoblinBrute").at(2, 1))
            .unwrap();
        crate::testkit::see_everything(&mut state);
        (state, brute)
    }

    fn swing(state: &mut GameState, brute: Entity) {
        let swing = known(&state.world, brute)[0];
        state.run(Command::from(Perform {
            actor: brute,
            technique: swing,
            at: (1, 1),
        }));
    }

    fn player_health(state: &GameState) -> i32 {
        state
            .world
            .get::<&crate::entity::Health>(state.player)
            .unwrap()
            .current
    }

    #[test]
    fn a_wind_up_marks_its_tiles_and_lands_when_it_ends() {
        let (mut state, brute) = brute_beside_player();
        crate::testkit::sure_hits(&mut state, brute);
        let before = player_health(&state);
        swing(&mut state, brute);
        assert!(telegraphed(&state).contains(&(1, 1)), "your tile is marked");
        let (view, _) = crate::light::render_layers(
            &state,
            state.map.width,
            state.map.height,
            crate::light::Flicker::REST,
        )
        .flat();
        let me = state
            .world
            .get::<&Position>(state.player)
            .map(|p| *p)
            .unwrap();
        let camera = crate::camera::Camera::follow(
            (me.x, me.y),
            (state.map.width, state.map.height),
            (state.map.width, state.map.height),
        );
        let (sx, sy) = camera.world_to_screen((1, 1));
        assert_eq!(
            view.get(sx, sy).unwrap().bg,
            crate::state::TELEGRAPH_BG,
            "drawn"
        );
        assert_eq!(player_health(&state), before, "nothing yet");
        assert_eq!(
            crate::testkit::last_log(&state),
            "The goblin brute winds up a heavy swing."
        );
        let telegraph = winding_up(&state.world, brute).unwrap();
        crate::effect::schedule_expiry(&mut state, telegraph);
        state.now = state.now.after(150);
        crate::effect::expire_effect(&mut state, telegraph, None);
        crate::command::apply_commands(&mut state);
        assert!(player_health(&state) < before, "it landed");
        assert!(telegraphed(&state).is_empty());
    }

    #[test]
    fn stepping_out_of_the_marked_tiles_avoids_the_blow() {
        let (mut state, brute) = brute_beside_player();
        crate::testkit::sure_hits(&mut state, brute);
        let before = player_health(&state);
        swing(&mut state, brute);
        let telegraph = winding_up(&state.world, brute).unwrap();
        let player = state.player;
        *state.world.get::<&mut Position>(player).unwrap() = Position { x: 5, y: 1 };
        state.now = state.now.after(150);
        crate::effect::expire_effect(&mut state, telegraph, None);
        crate::command::apply_commands(&mut state);
        assert_eq!(player_health(&state), before);
    }

    #[test]
    fn a_step_onto_a_marked_tile_is_warned_and_others_are_not() {
        let (mut state, brute) = brute_beside_player();
        swing(&mut state, brute);
        let player = state.player;
        *state.world.get::<&mut Position>(player).unwrap() = Position { x: 4, y: 1 };
        assert!(step_warning(&state, Dir::W).is_some(), "into the swing");
        assert_eq!(step_warning(&state, Dir::E), None, "away from it");
        state.visible.set(3, 1, false);
        assert_eq!(step_warning(&state, Dir::W), None, "not in view");
    }

    #[test]
    fn a_bump_at_a_creature_on_a_marked_tile_is_not_warned() {
        let (mut state, brute) = brute_beside_player();
        swing(&mut state, brute);
        thing("rat").health(3).at(1, 2).make(&mut state);
        assert_eq!(step_warning(&state, Dir::S), None);
        assert!(step_warning(&state, Dir::SE).is_some());
    }

    #[test]
    fn a_swap_with_your_summon_onto_a_marked_tile_is_warned() {
        let (mut state, brute) = brute_beside_player();
        swing(&mut state, brute);
        let player = state.player;
        thing("wolf")
            .health(3)
            .summoned_by(player)
            .at(1, 2)
            .make(&mut state);
        assert!(step_warning(&state, Dir::S).is_some());
    }

    /// A brute winding up at the player, and a content technique `name` the
    /// player knows and always hits with.
    fn winding_brute_and(name: &str) -> (GameState, Entity, Entity) {
        let (mut state, brute) = brute_beside_player();
        swing(&mut state, brute);
        let player = state.player;
        crate::testkit::sure_hits(&mut state, player);
        let technique = state
            .spawn(crate::spawn::Spawn::blueprint(name).attached_to(player))
            .unwrap();
        (state, brute, technique)
    }

    fn perform_at_brute(state: &mut GameState, technique: Entity) {
        state.run(Command::from(Perform {
            actor: state.player,
            technique,
            at: (2, 1),
        }));
    }

    fn brute_health(state: &GameState, brute: Entity) -> i32 {
        state
            .world
            .get::<&crate::entity::Health>(brute)
            .unwrap()
            .current
    }

    #[test]
    fn plain_damage_during_the_wind_up_does_not_stagger_it() {
        let (mut state, brute) = brute_beside_player();
        swing(&mut state, brute);
        state.run(
            Damage {
                target: brute,
                amount: 2,
                cause: crate::command::DamageCause::Fall,
            }
            .into(),
        );
        assert!(winding_up(&state.world, brute).is_some());
        assert!(crate::effect::is_open(&state.world, brute, state.now));
    }

    #[test]
    fn a_hit_on_a_winding_brute_lands_sure_and_leaves_the_wind_up() {
        let (mut state, brute) = brute_beside_player();
        swing(&mut state, brute);
        let player = state.player;
        let mut mods = crate::combat::BlowMods::bump(&state.world, player);
        mods.accuracy = -1_000;
        let outcome = crate::combat::blow(&mut state, player, brute, &mods, None, None);
        crate::command::apply_commands(&mut state);
        assert_eq!(outcome, Some(crate::combat::Outcome::Hit));
        assert!(winding_up(&state.world, brute).is_some(), "it goes on");
    }

    #[test]
    fn a_trip_staggers_a_wind_up_and_leaves_it_open_without_damage() {
        let (mut state, brute, trip) = winding_brute_and("Trip");
        let before = brute_health(&state, brute);
        perform_at_brute(&mut state, trip);
        assert!(winding_up(&state.world, brute).is_none());
        assert!(
            state
                .log
                .recent(6)
                .any(|line| line == "The goblin brute staggers.")
        );
        assert!(crate::effect::is_open(&state.world, brute, state.now));
        assert_eq!(
            brute_health(&state, brute),
            before,
            "a trip deals no damage"
        );
    }

    /// docs/plans/log-colour.md: a trip's lines are openings that follow one
    /// another in one chain, started by the tripper.
    #[test]
    fn a_trips_lines_are_openings_in_one_chain_the_tripper_started() {
        use crate::state::LineClass;
        let (mut state, _brute, trip) = winding_brute_and("Trip");
        perform_at_brute(&mut state, trip);
        let lines = crate::testkit::marked(&state);
        let at = lines
            .iter()
            .position(|(_, line, _)| line == "The goblin brute staggers.")
            .expect("it staggers");
        let (number, _, first) = &lines[at];
        assert_eq!(first.class, LineClass::Opening);
        let (_, _, next) = &lines[at + 1];
        assert_eq!(next.class, LineClass::Opening);
        assert_eq!(next.parent, Some(*number));
        assert_eq!(next.glyph, None);
        assert!(!next.reaction);
        // Back along the parents is the line the trip started, with its glyph.
        let mut head = first;
        while let Some(parent) = head.parent {
            head = &lines
                .iter()
                .find(|(n, _, _)| *n == parent)
                .expect("the parent is kept")
                .2;
        }
        let tripper = state
            .world
            .get::<&crate::entity::Appearance>(state.player)
            .ok()
            .map(|look| (look.glyph, look.fg));
        assert_eq!(head.glyph, tripper);
    }

    /// docs/plans/log-colour.md: the brute's own action is a chain of its own,
    /// started with the brute's glyph, never one that follows the player's.
    #[test]
    fn a_brutes_own_action_starts_a_new_chain_with_its_glyph() {
        let (mut state, brute) = brute_beside_player();
        swing(&mut state, brute);
        let lines = crate::testkit::marked(&state);
        let (_, _, first) = lines.last().expect("the swing says something");
        assert_eq!(first.parent, None);
        let brutes = state
            .world
            .get::<&crate::entity::Appearance>(brute)
            .ok()
            .map(|look| (look.glyph, look.fg));
        assert!(brutes.is_some());
        assert_eq!(first.glyph, brutes, "{lines:?}");
    }

    #[test]
    fn a_headbutt_staggers_a_wind_up_and_leaves_it_open() {
        let (mut state, brute, headbutt) = winding_brute_and("Headbutt");
        perform_at_brute(&mut state, headbutt);
        assert!(winding_up(&state.world, brute).is_none());
        assert!(crate::effect::is_open(&state.world, brute, state.now));
    }

    #[test]
    fn a_shove_staggers_a_wind_up_and_into_a_wall_leaves_it_open() {
        let (mut state, brute, shove) = winding_brute_and("Shove");
        state.map.set(3, 1, Tile::Wall);
        perform_at_brute(&mut state, shove);
        assert!(winding_up(&state.world, brute).is_none());
        assert!(crate::effect::is_open(&state.world, brute, state.now));
    }

    #[test]
    fn a_shove_across_open_floor_staggers_a_wind_up_and_leaves_it_open() {
        let (mut state, brute, shove) = winding_brute_and("Shove");
        perform_at_brute(&mut state, shove);
        assert!(winding_up(&state.world, brute).is_none());
        assert!(crate::effect::is_open(&state.world, brute, state.now));
    }

    #[test]
    fn a_trip_shows_at_least_nine_in_ten_to_hit_a_goblin() {
        let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::tests::bare_state_with(data);
        let goblin = state
            .spawn(crate::spawn::Spawn::blueprint("Goblin").at(2, 1))
            .unwrap();
        let player = state.player;
        let trip = known(&state.world, player)
            .into_iter()
            .find(|&t| {
                state
                    .world
                    .get::<&Name>(t)
                    .is_ok_and(|name| name.0 == "trip")
            })
            .expect("the starting origin knows the trip");
        let ready = ready(&state, player, trip).unwrap();
        let odds = crate::combat::odds(&state, &ready.strike, player, goblin);
        assert!(odds.hit_bp >= 9_000, "{}", odds.hit_bp);
    }

    #[test]
    fn a_trips_opening_outlasts_the_trippers_next_turn() {
        let (mut state, brute, trip) = winding_brute_and("Trip");
        perform_at_brute(&mut state, trip);
        state.now = state.now.after(crate::cost::TICKS_PER_TURN);
        assert!(crate::effect::is_open(&state.world, brute, state.now));
    }

    #[test]
    fn a_shove_over_the_edge_of_a_chasm_kills() {
        let mut state = crate::state::tests::bare_state();
        state.map.set(3, 1, Tile::Chasm);
        let goblin = crate::testkit::thing("goblin")
            .health(8)
            .hostile()
            .at(2, 1)
            .make(&mut state);
        let player = state.player;
        shove(&mut state, player, goblin, 2);
        crate::command::apply_commands(&mut state);
        assert!(
            state.world.satisfies::<&crate::entity::Dead>(goblin) || !state.world.contains(goblin),
            "gone over the edge"
        );
        assert!(
            state
                .log
                .recent(5)
                .any(|line| line == "The goblin falls into the chasm.")
        );
    }

    #[test]
    fn a_shove_into_deep_water_drowns() {
        let mut state = crate::state::tests::bare_state();
        state.map.set(3, 1, Tile::DeepWater);
        let goblin = crate::testkit::thing("goblin")
            .health(8)
            .hostile()
            .at(2, 1)
            .make(&mut state);
        let player = state.player;
        shove(&mut state, player, goblin, 2);
        crate::command::apply_commands(&mut state);
        assert!(
            state.world.satisfies::<&crate::entity::Dead>(goblin) || !state.world.contains(goblin),
            "drowned"
        );
        assert!(
            state
                .log
                .recent(5)
                .any(|line| line == "The goblin sinks into the deep water.")
        );
    }

    #[test]
    fn the_player_shoved_into_deep_water_hauls_out_a_turn_down() {
        let mut state = crate::state::tests::bare_state();
        state.map.set(4, 1, Tile::DeepWater);
        let goblin = crate::testkit::thing("goblin")
            .health(8)
            .hostile()
            .at(1, 1)
            .make(&mut state);
        let player = state.player;
        *state.world.get::<&mut Position>(player).unwrap() = Position { x: 2, y: 1 };
        state
            .world
            .insert_one(player, crate::entity::Energy(0))
            .unwrap();
        shove(&mut state, goblin, player, 2);
        crate::command::apply_commands(&mut state);
        assert_eq!(at(&state, player), (3, 1), "on the bank, a tile on");
        assert!(!state.game_over);
        assert_eq!(
            state.world.get::<&crate::entity::Energy>(player).unwrap().0,
            -crate::cost::FLOUNDER
        );
        assert_eq!(
            last_log(&state),
            "You plunge into the deep water and haul yourself out."
        );
    }

    #[test]
    fn a_lunge_steps_in_and_strikes_from_two_tiles() {
        let (mut state, technique) = lunger();
        let player = state.player;
        sure_hits(&mut state, player);
        let goblin = goblin(&mut state, (3, 1));

        perform(&mut state, technique, (3, 1));

        assert_eq!(at(&state, player), (2, 1));
        assert!(health(&state, goblin) < 10);
        assert!(
            state
                .log
                .recent(10)
                .any(|line| line == "You lunge at the goblin.")
        );
    }

    /// Effects `who` is under.
    fn effects_on(state: &GameState, who: Entity) -> usize {
        state
            .world
            .query::<&crate::entity::EffectTarget>()
            .iter()
            .filter(|target| target.0 == who)
            .count()
    }

    /// Gives the wielded weapon `shape`.
    fn shape_the_blade(state: &mut GameState, shape: crate::entity::Strikes) {
        let blades: Vec<Entity> = state
            .world
            .query::<(Entity, &Weapon)>()
            .iter()
            .map(|(blade, _)| blade)
            .collect();
        for blade in blades {
            let _ = state.world.insert_one(blade, shape);
        }
    }

    #[test]
    fn a_lunge_with_a_through_blade_strikes_the_one_behind_without_its_rider() {
        let mut state = bare_state();
        see_everything(&mut state);
        let player = state.player;
        sure_hits(&mut state, player);
        wield(&mut state, &[DamageTypeId::PIERCING]);
        shape_the_blade(&mut state, crate::entity::Strikes::Through);
        let bleeding = state.blueprints.id("Bleeding").unwrap();
        let technique = learn(
            &mut state,
            Technique {
                riders: vec![Rider::Effect(bleeding)],
                ..lunge(0, Vec::new())
            },
            Blow::default(),
        );
        let front = goblin(&mut state, (3, 1));
        let behind = goblin(&mut state, (4, 1));
        let far = goblin(&mut state, (5, 1));
        // The preview reads the line from where the dash ends, as the Do does.
        let ready = ready(&state, player, technique).unwrap();
        let footprint = footprint(&state, player, &ready, (3, 1)).unwrap();
        assert_eq!(shaped(&state, player, &ready, &footprint), [behind]);

        perform(&mut state, technique, (3, 1));

        assert_eq!(at(&state, player), (2, 1));
        assert!(health(&state, front) < 10 && health(&state, behind) < 10);
        assert_eq!(health(&state, far), 10);
        assert!(effects_on(&state, front) > 0);
        assert_eq!(effects_on(&state, behind), 0);
    }

    #[test]
    fn an_area_technique_with_a_through_blade_strikes_no_second_creature() {
        let (mut state, technique) = sweeper(Shape::Nova { radius: 1 });
        shape_the_blade(&mut state, crate::entity::Strikes::Through);
        let east = goblin(&mut state, (2, 1));
        let behind = goblin(&mut state, (3, 1));

        perform(&mut state, technique, (1, 1));

        assert!(health(&state, east) < 10);
        assert_eq!(health(&state, behind), 10);
    }

    #[test]
    fn a_lunge_is_one_leap_and_a_shove_is_one_shoved_move() {
        use crate::entity::SpawnSeq;
        use crate::fx::{Fx, Moved, take_fx};

        let (mut state, technique) = lunger();
        let player = state.player;
        let me = *state.world.get::<&SpawnSeq>(player).unwrap();
        sure_hits(&mut state, player);
        let goblin = goblin(&mut state, (3, 1));
        let it = *state.world.get::<&SpawnSeq>(goblin).unwrap();
        state.visible.set(1, 1, true);
        state.visible.set(2, 1, true);
        state.visible.set(3, 1, true);
        take_fx(&mut state);

        perform(&mut state, technique, (3, 1));
        let moves: Vec<Fx> = take_fx(&mut state)
            .into_iter()
            .filter(|fx| matches!(fx, Fx::Move { .. }))
            .collect();
        assert_eq!(
            moves,
            [Fx::Move {
                who: me,
                from: (1, 1),
                to: (2, 1),
                how: Moved::Leapt
            }]
        );

        for tile in 1..7 {
            state.visible.set(tile, 1, true);
        }
        shove(&mut state, player, goblin, 2);
        assert_eq!(
            take_fx(&mut state),
            [Fx::Move {
                who: it,
                from: (3, 1),
                to: (5, 1),
                how: Moved::Shoved
            }]
        );
        // Held firm against a wall: no tile changed, nothing to slide.
        state.map.set(6, 1, Tile::Wall);
        shove(&mut state, player, goblin, 3);
        assert_eq!(at(&state, goblin), (5, 1));
        assert!(take_fx(&mut state).is_empty());
    }

    #[test]
    fn an_ability_is_listed_as_one_and_performs_like_any_technique() {
        let (mut state, technique) = lunger();
        let player = state.player;
        let _ = state.world.insert_one(technique, crate::entity::Ability);
        sure_hits(&mut state, player);
        let goblin = goblin(&mut state, (3, 1));

        assert!(techniques(&state).iter().all(|view| view.ability));
        perform(&mut state, technique, (3, 1));

        assert!(health(&state, goblin) < 10);
    }

    #[test]
    fn a_lunge_from_beside_its_target_strikes_without_moving() {
        let (mut state, technique) = lunger();
        let player = state.player;
        sure_hits(&mut state, player);
        let goblin = goblin(&mut state, (2, 1));

        perform(&mut state, technique, (2, 1));

        assert_eq!(at(&state, player), (1, 1));
        assert!(health(&state, goblin) < 10);
    }

    /// Refused input logs why and leaves the world as it was.
    fn refused(state: &mut GameState, technique: Entity, aim: (i32, i32), why: &str) {
        let player = state.player;
        let now = state.now;
        perform(state, technique, aim);
        assert_eq!(last_log(state), why);
        assert_eq!(at(state, player), (1, 1));
        assert_eq!(state.now, now);
    }

    #[test]
    fn a_lunge_needs_an_enemy_in_reach_on_a_clear_line() {
        let (mut state, technique) = lunger();
        goblin(&mut state, (4, 1));
        refused(&mut state, technique, (4, 1), "That is out of reach.");
        goblin(&mut state, (3, 2));
        refused(&mut state, technique, (3, 2), "Only in a straight line.");
        refused(&mut state, technique, (1, 3), "No enemy in reach.");
        goblin(&mut state, (3, 3));
        thing("rubble")
            .at(2, 2)
            .with(crate::entity::BlocksMovement)
            .make(&mut state);
        refused(&mut state, technique, (3, 3), "Something is in the way.");
        refused(&mut state, technique, (1, 1), "You can't aim at yourself.");
    }

    #[test]
    fn a_perform_out_of_reach_is_refused_by_its_own_consider_and_never_runs() {
        let (mut state, technique) = lunger();
        let player = state.player;
        sure_hits(&mut state, player);
        let goblin = goblin(&mut state, (4, 1));
        let verb = Perform {
            actor: player,
            technique,
            at: (4, 1),
        };

        let refused = crate::action::preview(&state, verb).refused;
        let out_of_reach = state.blueprints.reasons().out_of_reach();
        assert_eq!(
            refused,
            Some(crate::action::Why {
                by: player,
                reason: out_of_reach
            })
        );
        // The bracket refuses it too, so its Do (pay, step, strike) never runs.
        state.run(verb.into());
        assert_eq!(at(&state, player), (1, 1));
        assert_eq!(health(&state, goblin), 10);
        assert!(
            !state.world.satisfies::<&Recharging>(technique),
            "no recharge started"
        );
    }

    #[test]
    fn a_lunge_with_a_slashing_blade_is_refused() {
        let mut state = bare_state();
        see_everything(&mut state);
        wield(&mut state, &[DamageTypeId::SLASHING]);
        let needs = vec![Need::Wielding(vec![pierce(&state)])];
        let technique = learn(&mut state, lunge(0, needs), Blow::default());
        goblin(&mut state, (3, 1));
        refused(&mut state, technique, (3, 1), "Your lunge needs Pierce.");
    }

    #[test]
    fn a_skill_need_asks_for_its_level() {
        let mut state = bare_state();
        see_everything(&mut state);
        wield(&mut state, &[DamageTypeId::PIERCING]);
        let dagger = state.blueprints.skills().id("Dagger").unwrap();
        let technique = learn(
            &mut state,
            lunge(0, vec![Need::Skill(dagger, 3)]),
            Blow::default(),
        );
        goblin(&mut state, (3, 1));
        refused(&mut state, technique, (3, 1), "Your lunge needs Dagger 3.");

        let mut skills = crate::entity::Skills::default();
        skills.set(dagger, skill::xp_for(3));
        let player = state.player;
        let _ = state.world.insert_one(player, skills);
        perform(&mut state, technique, (3, 1));
        assert_eq!(at(&state, player), (2, 1));
    }

    #[test]
    fn performing_starts_a_recharge_read_from_the_timestamps() {
        let (mut state, technique) = lunger();
        let player = state.player;
        goblin(&mut state, (3, 1));
        perform(&mut state, technique, (3, 1));
        let _ = state.world.insert_one(player, Position { x: 1, y: 1 });

        refused(&mut state, technique, (3, 1), "Your lunge is not ready.");
        assert_eq!(techniques(&state)[0].recharging, 4);

        state.now = state.now.after(500);
        assert!(ready(&state, player, technique).is_ok());
        assert_eq!(techniques(&state)[0].recharging, 0);
    }

    fn pool(value: u32) -> Stamina {
        Stamina(Pool {
            value,
            max: 10,
            as_of: crate::time::Tick::default(),
            regen_ticks: 0,
            growth: Vec::new(),
        })
    }

    #[test]
    fn stamina_is_paid_from_a_pool_and_refused_without_enough() {
        let mut state = bare_state();
        see_everything(&mut state);
        let player = state.player;
        wield(&mut state, &[DamageTypeId::PIERCING]);
        let technique = learn(&mut state, lunge(3, Vec::new()), Blow::default());
        goblin(&mut state, (3, 1));
        refused(&mut state, technique, (3, 1), "Not enough stamina.");

        let _ = state.world.insert_one(player, pool(2));
        refused(&mut state, technique, (3, 1), "Not enough stamina.");

        let _ = state.world.insert_one(player, pool(5));
        perform(&mut state, technique, (3, 1));
        let (left, rates) = stamina(&state, player).unwrap();
        assert_eq!(left.current(rates, state.now), 2);
    }

    #[test]
    fn a_technique_costing_nothing_needs_no_pool() {
        let (mut state, technique) = lunger();
        let player = state.player;
        goblin(&mut state, (3, 1));
        perform(&mut state, technique, (3, 1));
        assert_eq!(at(&state, player), (2, 1));
        assert!(!state.world.satisfies::<&Stamina>(player));
    }

    #[test]
    fn a_plain_lunge_rolls_like_a_bump_from_the_same_stream() {
        // One lunges from two tiles, the other bumps from beside: the same
        // draws, the same damage, and the same stream after.
        let (mut lunging, technique) = lunger();
        let (mut bumping, _) = lunger();
        let player = lunging.player;
        let _ = bumping.world.insert_one(player, Position { x: 2, y: 1 });
        let a = goblin(&mut lunging, (3, 1));
        let b = goblin(&mut bumping, (3, 1));

        perform(&mut lunging, technique, (3, 1));
        take_turn(&mut bumping, PlayerAction::Move(crate::input::Dir::E));

        assert_eq!(health(&lunging, a), health(&bumping, b));
        assert_eq!(lunging.rngs.combat, bumping.rngs.combat);
    }

    #[test]
    fn a_blow_shifts_accuracy_and_damage() {
        let (mut state, _) = lunger();
        let player = state.player;
        let plain = combat::blow_strike(
            &state.world,
            state.blueprints.skills(),
            player,
            &BlowMods::default(),
        )
        .unwrap()
        .0;
        let technique = learn(
            &mut state,
            lunge(0, Vec::new()),
            Blow {
                accuracy: 2,
                damage_pct: 50,
                unarmed: false,
                mastery: 0,
            },
        );
        let (ready, _) = inspect(&state, player, technique).unwrap();
        assert_eq!(ready.strike.accuracy, plain.accuracy + 2);
        let view = techniques(&state);
        assert_eq!(view[1].damage, (3, 3));
    }

    #[test]
    fn a_lunge_trains_what_the_blow_uses() {
        let (mut state, technique) = lunger();
        let player = state.player;
        let _ = state.world.insert_one(player, Learner);
        sure_hits(&mut state, player);
        goblin(&mut state, (3, 1));
        perform(&mut state, technique, (3, 1));
        let pierce = pierce(&state);
        assert!(skill::xp(&state.world, player, pierce) > 0);
    }

    #[test]
    fn the_aim_preview_agrees_with_the_performance() {
        let (mut state, technique) = lunger();
        goblin(&mut state, (3, 1));
        goblin(&mut state, (3, 2));
        goblin(&mut state, (5, 1));
        let shot = crate::aim::Shot::Technique(ItemRef::of(&state.world, technique).unwrap());

        assert_eq!(crate::aim::aim_targets(&state, shot), [(3, 1)]);
        let aim = crate::aim::aim(&state, shot, (3, 1)).unwrap();
        assert_eq!(aim.target.as_deref(), Some("goblin"));
        assert_eq!((aim.problem, aim.damage), (None, (2, 2)));
        assert!(aim.chances.is_some());
        let off_line = crate::aim::aim(&state, shot, (3, 2)).unwrap();
        assert_eq!(
            off_line.problem.as_deref(),
            Some("Only in a straight line.")
        );
        assert_eq!(off_line.target, None);
    }

    /// The player, holding a slashing blade, knowing an area technique.
    fn sweeper(shape: Shape) -> (GameState, Entity) {
        let mut state = bare_state();
        see_everything(&mut state);
        let player = state.player;
        sure_hits(&mut state, player);
        wield(&mut state, &[DamageTypeId::SLASHING]);
        let technique = thing("cleave")
            .with(Technique {
                ..lunge(0, Vec::new())
            })
            .with(Area {
                shape,
                hits: crate::entity::Hits::Enemies,
                falloff: 0,
            })
            .attached_to(player)
            .make(&mut state);
        (state, technique)
    }

    #[test]
    fn a_cleave_strikes_every_enemy_around_and_spares_allies() {
        let (mut state, technique) = sweeper(Shape::Nova { radius: 1 });
        let player = state.player;
        let east = goblin(&mut state, (2, 1));
        let south = goblin(&mut state, (1, 2));
        let far = goblin(&mut state, (3, 1));
        let wolf = thing("wolf")
            .at(2, 2)
            .health(10)
            .summoned_by(player)
            .make(&mut state);

        perform(&mut state, technique, (1, 1));

        assert!(health(&state, east) < 10 && health(&state, south) < 10);
        assert_eq!((health(&state, far), health(&state, wolf)), (10, 10));
        assert!(state.log.recent(10).any(|line| line == "You cleave."));
    }

    #[test]
    fn an_area_with_no_enemy_in_it_is_refused() {
        let (mut state, technique) = sweeper(Shape::Nova { radius: 1 });
        goblin(&mut state, (3, 1));
        refused(&mut state, technique, (1, 1), "No enemy in reach.");
    }

    #[test]
    fn a_wall_stops_a_sweep_as_it_stops_a_cone_spell() {
        let (mut state, technique) = sweeper(Shape::Cone);
        let behind = goblin(&mut state, (3, 1));
        let open = (state.map.clone(), behind);
        if let Some(tile) = state.map.get_mut(2, 1) {
            *tile = Tile::Wall;
        }
        refused(&mut state, technique, (3, 1), "No enemy in reach.");

        state.map = open.0;
        perform(&mut state, technique, (3, 1));
        assert!(health(&state, open.1) < 10);
    }

    #[test]
    fn an_area_preview_counts_everyone_the_blows_reach() {
        let (mut state, technique) = sweeper(Shape::Nova { radius: 1 });
        goblin(&mut state, (2, 1));
        goblin(&mut state, (2, 2));
        let shot = crate::aim::Shot::Technique(ItemRef::of(&state.world, technique).unwrap());
        let aim = crate::aim::aim(&state, shot, (1, 1)).unwrap();
        // In the room's corner, walls leave four of the nine tiles.
        assert_eq!((aim.caught, aim.problem, aim.area.len()), (2, None, 4));
        assert_eq!(aim.chances, None);
        assert_eq!(techniques(&state)[0].shape, Some(Shape::Nova { radius: 1 }));
    }

    /// The player knowing a one-tile technique with `riders`, wielding a
    /// thrusting blade, every blow landing.
    fn rider(riders: Vec<Rider>) -> (GameState, Entity) {
        let mut state = bare_state();
        see_everything(&mut state);
        let player = state.player;
        sure_hits(&mut state, player);
        wield(&mut state, &[DamageTypeId::PIERCING]);
        let technique = thing("shove")
            .with(Technique {
                reach: 1,
                riders,
                ..lunge(0, Vec::new())
            })
            .attached_to(player)
            .make(&mut state);
        (state, technique)
    }

    fn tough_goblin(state: &mut GameState, at: (i32, i32)) -> Entity {
        thing("goblin")
            .at(at.0, at.1)
            .health(100)
            .hostile()
            .make(state)
    }

    #[test]
    fn a_shove_drives_the_target_straight_back() {
        let (mut state, technique) = rider(vec![Rider::Shove { tiles: 2 }]);
        let goblin = tough_goblin(&mut state, (2, 2));
        perform(&mut state, technique, (2, 2));
        assert_eq!(at(&state, goblin), (4, 4));
        assert!(
            state
                .log
                .recent(10)
                .any(|line| line == "The goblin is shoved back.")
        );
    }

    #[test]
    fn a_shove_stops_at_what_is_in_the_way() {
        let (mut state, technique) = rider(vec![Rider::Shove { tiles: 3 }]);
        let goblin = tough_goblin(&mut state, (2, 1));
        thing("rubble")
            .at(4, 1)
            .with(crate::entity::BlocksMovement)
            .make(&mut state);
        perform(&mut state, technique, (2, 1));
        assert_eq!(at(&state, goblin), (3, 1));

        let (mut state, technique) = rider(vec![Rider::Shove { tiles: 3 }]);
        let goblin = tough_goblin(&mut state, (2, 1));
        tough_goblin(&mut state, (3, 1));
        perform(&mut state, technique, (2, 1));
        assert_eq!(at(&state, goblin), (2, 1));
        assert_eq!(last_log(&state), "The goblin holds firm.");
    }

    #[test]
    fn a_blow_that_kills_shoves_no_one() {
        let (mut state, technique) = rider(vec![Rider::Shove { tiles: 2 }]);
        let goblin = thing("goblin")
            .at(2, 1)
            .health(1)
            .hostile()
            .make(&mut state);
        perform(&mut state, technique, (2, 1));
        let gone =
            !state.world.contains(goblin) || state.world.satisfies::<&crate::entity::Dead>(goblin);
        assert!(gone);
        assert!(!state.log.recent(10).any(|line| line.contains("shoved")));
    }

    #[test]
    fn an_effect_rider_applies_its_effect_on_a_hit() {
        let bleeding = bare_state().blueprints.id("Bleeding").unwrap();
        let (mut state, technique) = rider(vec![Rider::Effect(bleeding)]);
        let goblin = tough_goblin(&mut state, (2, 1));
        perform(&mut state, technique, (2, 1));
        let effects = holding::attached(&state.world, goblin);
        assert!(
            effects
                .iter()
                .any(|&effect| state.world.satisfies::<&crate::entity::Bleeding>(effect))
        );
    }

    #[test]
    fn a_trip_leaves_the_target_reeling_until_its_time_runs_out() {
        let data = crate::testkit::data();
        let blueprints = crate::blueprint::Blueprints::load(&data).unwrap();
        let mut state = crate::state::tests::bare_state_with(blueprints);
        see_everything(&mut state);
        let player = state.player;
        let trip = known(&state.world, player)
            .into_iter()
            .find(|&t| name(&state.world, t) == "trip")
            .unwrap();
        let goblin = tough_goblin(&mut state, (2, 1));
        let odds = |state: &GameState| {
            let strike = combat::strike(&state.world, state.blueprints.skills(), player).unwrap();
            combat::odds(state, &strike, player, goblin)
        };
        let before = odds(&state);

        sure_hits(&mut state, player);
        perform(&mut state, trip, (2, 1));
        let _ = state.world.remove_one::<crate::testkit::SureHits>(player);
        assert!(
            state
                .log
                .recent(10)
                .any(|line| line == "The goblin starts reeling.")
        );
        let reeling = odds(&state);
        assert_eq!(
            reeling.hit_bp,
            combat::CERTAIN,
            "an opening is hit for sure"
        );
        assert_eq!(reeling.perfect_bp, 0);

        for _ in 0..3 {
            take_turn(&mut state, PlayerAction::Wait);
        }
        assert_eq!(odds(&state), before);
    }

    #[test]
    fn a_technique_that_names_its_skills_is_levelled_and_trained_by_them() {
        let book = crate::skill::tests::book();
        let unarmed = book.id("Unarmed").unwrap();
        let (mut state, technique) = rider(Vec::new());
        let player = state.player;
        let _ = state.world.insert_one(player, Learner);
        let mut skills = crate::entity::Skills::default();
        skills.set(unarmed, skill::xp_for(8));
        let _ = state.world.insert_one(player, skills);
        let _ = state.world.get::<&mut Technique>(technique).map(|mut t| {
            t.uses = Some(vec![unarmed]);
        });
        goblin(&mut state, (2, 1));

        let (ready, _) = inspect(&state, player, technique).unwrap();
        assert_eq!(ready.strike.level, 8);
        perform(&mut state, technique, (2, 1));

        let pierce = pierce(&state);
        assert_eq!(skill::xp(&state.world, player, pierce), 0);
        assert!(skill::xp(&state.world, player, unarmed) > skill::xp_for(8));
    }

    /// Gives the player a style whose skill is Dagger, at `level`, followed
    /// or only known.
    fn style(state: &mut GameState, level: u32, followed: bool) -> Entity {
        let player = state.player;
        let dagger = state.blueprints.skills().id("Dagger").unwrap();
        let mut skills = crate::entity::Skills::default();
        skills.set(dagger, skill::xp_for(level));
        let _ = state.world.insert_one(player, skills);
        let style = thing("knifework").with(crate::entity::Style {
            domains: vec![Domain::Martial],
            skill: dagger,
            follows: Vec::new(),
            wielding: Vec::new(),
            principles: Vec::new(),
            invents: Vec::new(),
            thrives: Vec::new(),
        });
        if followed {
            style.attached_to(player).make(state)
        } else {
            style.carried_by(player).make(state)
        }
    }

    fn with_bonus(state: &mut GameState, technique: Entity, from_level: u32) {
        let dagger = state.blueprints.skills().id("Dagger").unwrap();
        let bleeding = state.blueprints.id("Bleeding").unwrap();
        let _ = state.world.get::<&mut Technique>(technique).map(|mut t| {
            t.bonuses.push(StyleBonus {
                style: dagger,
                from_level,
                accuracy: 3,
                damage_pct: 100,
                recharge_pct: -40,
                stamina_pct: 0,
                riders: vec![Rider::Effect(bleeding)],
            });
        });
    }

    #[test]
    fn a_style_bonus_applies_only_while_following_from_its_level() {
        let (mut state, technique) = lunger();
        let player = state.player;
        with_bonus(&mut state, technique, 3);
        let (plain, _) = inspect(&state, player, technique).unwrap();

        let known = style(&mut state, 5, false);
        assert_eq!(
            inspect(&state, player, technique).unwrap().0.recharge,
            plain.recharge
        );

        let _ = state.world.despawn(known);
        style(&mut state, 2, true);
        assert_eq!(
            inspect(&state, player, technique).unwrap().0.recharge,
            plain.recharge
        );

        let (mut state, technique) = lunger();
        with_bonus(&mut state, technique, 3);
        style(&mut state, 3, true);
        let (styled, _) = inspect(&state, player, technique).unwrap();
        assert_eq!(styled.recharge, 300);
        assert_eq!(styled.strike.accuracy, plain.strike.accuracy + 3);
        assert_eq!((styled.mods.damage_pct, styled.riders.len()), (100, 1));
        assert_eq!(techniques(&state)[0].styled, ["Dagger"]);
    }

    #[test]
    fn the_preview_shows_a_style_bonus_as_the_blow_lands_it() {
        let (mut state, technique) = lunger();
        let player = state.player;
        with_bonus(&mut state, technique, 0);
        // Only the numbers: a bleeding rider would tick into the damage.
        let _ = state.world.get::<&mut Technique>(technique).map(|mut t| {
            t.bonuses[0].riders.clear();
        });
        style(&mut state, 1, true);
        sure_hits(&mut state, player);
        let goblin = tough_goblin(&mut state, (3, 1));
        let shot = crate::aim::Shot::Technique(ItemRef::of(&state.world, technique).unwrap());
        let aim = crate::aim::aim(&state, shot, (3, 1)).unwrap();

        perform(&mut state, technique, (3, 1));

        let dealt = 100 - health(&state, goblin);
        assert!((aim.damage.0..=aim.damage.1).contains(&dealt));
        assert_eq!(aim.damage, (4, 4));
    }

    #[test]
    fn a_technique_of_a_style_is_refused_once_the_style_is_set_aside() {
        let (mut state, technique) = lunger();
        let dagger = state.blueprints.skills().id("Dagger").unwrap();
        let _ = state.world.get::<&mut Technique>(technique).map(|mut t| {
            t.requires.push(Need::Following(dagger));
        });
        goblin(&mut state, (3, 1));
        refused(
            &mut state,
            technique,
            (3, 1),
            "Your lunge needs you to follow Dagger.",
        );
        style(&mut state, 0, true);
        perform(&mut state, technique, (3, 1));
        assert_eq!(at(&state, state.player), (2, 1));
    }

    /// The three steps of a form for `holder`: the opener recharges 500
    /// ticks, steps 2 and 3 only follow the one before.
    fn steps_for(state: &mut GameState, holder: Entity) -> [Entity; 3] {
        [1, 2, 3].map(|step| {
            let requires = if step == 1 {
                Vec::new()
            } else {
                vec![Need::Continuing]
            };
            thing(&format!("step {step}"))
                .with(Technique {
                    reach: 1,
                    recharge: if step == 1 { 500 } else { 0 },
                    combo: Some(Combo {
                        group: "form".to_string(),
                        step,
                        accuracy: 1,
                        damage_pct: 0,
                        riders: Vec::new(),
                        xp_pct: 50,
                    }),
                    ..lunge(0, requires)
                })
                .attached_to(holder)
                .make(state)
        })
    }

    /// The player, holding a blade, knowing the three steps of a form.
    fn form() -> (GameState, [Entity; 3]) {
        let mut state = bare_state();
        see_everything(&mut state);
        let player = state.player;
        sure_hits(&mut state, player);
        wield(&mut state, &[DamageTypeId::PIERCING]);
        let steps = steps_for(&mut state, player);
        (state, steps)
    }

    /// Ticks left on `technique`'s recharge.
    fn left(state: &GameState, technique: Entity) -> u64 {
        state
            .world
            .get::<&Recharging>(technique)
            .map_or(0, |recharging| recharging.0.end().since(state.now))
    }

    #[test]
    fn the_next_step_of_a_form_is_boosted_only_right_after_the_one_before() {
        let (mut state, [first, second, third]) = form();
        let player = state.player;
        tough_goblin(&mut state, (2, 1));
        refused(
            &mut state,
            second,
            (2, 1),
            "Your step 2 only follows the step before it.",
        );
        let plain = inspect(&state, player, first).unwrap().0.strike.accuracy;

        perform(&mut state, first, (2, 1));
        let (ready, _) = inspect(&state, player, second).unwrap();
        assert_eq!(ready.strike.accuracy, plain + 1);
        assert_eq!(ready.mods.xp_pct, 50);
        refused(
            &mut state,
            third,
            (2, 1),
            "Your step 3 only follows the step before it.",
        );

        perform(&mut state, second, (2, 1));
        assert_eq!(inspect(&state, player, third).unwrap().0.mods.xp_pct, 100);
        perform(&mut state, third, (2, 1));
        // The last step ends the chain.
        assert!(state.world.get::<&Performed>(player).is_err());
    }

    #[test]
    fn another_action_between_steps_ends_the_chain() {
        let (mut state, [first, second, _]) = form();
        tough_goblin(&mut state, (2, 1));
        perform(&mut state, first, (2, 1));
        take_turn(&mut state, PlayerAction::Wait);
        refused(
            &mut state,
            second,
            (2, 1),
            "Your step 2 only follows the step before it.",
        );
    }

    #[test]
    fn a_whole_chain_leaves_the_openers_full_recharge() {
        let (mut state, [first, second, third]) = form();
        tough_goblin(&mut state, (2, 1));
        perform(&mut state, first, (2, 1));
        assert_eq!(left(&state, first), 0, "no recharge while the chain goes");
        perform(&mut state, second, (2, 1));
        let before = state.now;
        perform(&mut state, third, (2, 1));
        assert_eq!(left(&state, first), 500 - state.now.since(before));
        assert_eq!(left(&state, second), 0);
        assert_eq!(left(&state, third), 0);
    }

    #[test]
    fn a_broken_chain_starts_the_openers_recharge_at_the_breaking_action() {
        let (mut state, [first, _, _]) = form();
        tough_goblin(&mut state, (2, 1));
        perform(&mut state, first, (2, 1));
        let before = state.now;
        take_turn(&mut state, PlayerAction::Wait);
        let spent = state.now.since(before);
        assert_eq!(left(&state, first), 500 - spent);
        assert!(state.world.get::<&Performed>(state.player).is_err());
    }

    #[test]
    fn the_opener_is_not_ready_while_its_chain_is_open() {
        let (mut state, [first, _, _]) = form();
        tough_goblin(&mut state, (2, 1));
        perform(&mut state, first, (2, 1));
        refused(&mut state, first, (2, 1), "Your step 1 is not ready.");
        assert!(state.world.get::<&Performed>(state.player).is_ok());
    }

    #[test]
    fn a_technique_without_a_combo_recharges_at_performing() {
        let (mut state, technique) = lunger();
        goblin(&mut state, (3, 1));
        perform(&mut state, technique, (3, 1));
        assert!(left(&state, technique) > 0);
    }

    #[test]
    fn a_creatures_chain_ends_with_its_next_other_action() {
        let mut state = bare_state();
        see_everything(&mut state);
        let walker = thing("goblin")
            .at(9, 5)
            .health(10)
            .hostile()
            .speed(100)
            .make(&mut state);
        let [first, _, _] = steps_for(&mut state, walker);
        let _ = state.world.insert_one(
            walker,
            Performed {
                group: "form".to_string(),
                step: 1,
                chain: 1,
            },
        );
        take_turn(&mut state, PlayerAction::Wait);
        assert!(state.world.get::<&Performed>(walker).is_err());
        assert!(left(&state, first) > 0);
    }

    #[test]
    fn a_form_is_one_row_that_walks_its_steps() {
        let (mut state, [first, second, _]) = form();
        let names = |state: &GameState| {
            techniques(state)
                .into_iter()
                .map(|view| (view.name, view.step))
                .collect::<Vec<_>>()
        };
        tough_goblin(&mut state, (2, 1));
        assert_eq!(names(&state), [("step 1".to_string(), Some((1, 3)))]);
        perform(&mut state, first, (2, 1));
        assert_eq!(names(&state), [("step 2".to_string(), Some((2, 3)))]);
        // The row's recharge is the opener's, whichever step it shows.
        assert_eq!(
            techniques(&state)[0].recharge,
            500_u64.div_ceil(TICKS_PER_TURN)
        );
        perform(&mut state, second, (2, 1));
        assert_eq!(names(&state)[0].0, "step 3");
        take_turn(&mut state, PlayerAction::Wait);
        assert_eq!(names(&state)[0].0, "step 1");
        assert!(techniques(&state)[0].recharging > 0);
    }

    #[test]
    fn the_same_inputs_run_a_form_the_same_way() {
        let run = || {
            let (mut state, steps) = form();
            let player = state.player;
            let _ = state.world.remove_one::<crate::testkit::SureHits>(player);
            let goblin = tough_goblin(&mut state, (2, 1));
            for step in steps {
                perform(&mut state, step, (2, 1));
            }
            (health(&state, goblin), state.rngs.combat.clone())
        };
        assert_eq!(run(), run());
    }

    /// A hostile at `at` that knows `technique` (with `area` if given),
    /// wields a thrusting blade and performs techniques.
    fn fighter(
        state: &mut GameState,
        at: (i32, i32),
        technique: Technique,
        area: Option<Area>,
    ) -> (Entity, Entity) {
        let fighter = thing("duelist")
            .at(at.0, at.1)
            .health(10)
            .hostile()
            .with(crate::entity::TechniqueAi)
            .with(test_body())
            .make(state);
        thing("blade")
            .item()
            .with(Weapon {
                min: 2,
                max: 2,
                stat: Stat::Agility,
                types: DamageTypes::of(&[DamageTypeId::PIERCING]),
            })
            .equipped_on(fighter, 2)
            .make(state);
        let mut known = thing("lunge").with(technique).with(Dash {
            tiles: 1,
            away: false,
        });
        if let Some(area) = area {
            known = known.with(area);
        }
        let known = known.attached_to(fighter).make(state);
        (fighter, known)
    }

    fn test_body() -> crate::entity::Body {
        let crate::blueprint::ComponentDef::Body(body) = crate::state::tests::test_body() else {
            unreachable!("test_body is a body");
        };
        body
    }

    /// A performer with a technique that spends `spends`, if any.
    fn spender(spends: Option<u32>) -> (GameState, Entity) {
        let (mut state, technique) = rider(Vec::new());
        if let Some(percent) = spends {
            state
                .world
                .insert_one(technique, crate::entity::Spends(percent))
                .unwrap();
        }
        (state, technique)
    }

    /// What one performance at a goblin deals, and whether it is still open.
    fn spend_on(state: &mut GameState, technique: Entity, open: bool) -> (i32, bool) {
        let goblin = tough_goblin(state, (2, 1));
        if open {
            crate::testkit::open(state, goblin);
        }
        perform(state, technique, (2, 1));
        let left = !crate::effect::openings(&state.world, goblin, state.now).is_empty();
        (100 - health(state, goblin), left)
    }

    #[test]
    fn a_spending_technique_hits_harder_into_an_opening_and_ends_it() {
        let (mut state, technique) = spender(Some(100));
        let (plain, _) = spend_on(&mut state, technique, false);
        let (mut state, technique) = spender(Some(100));
        let (spent, left) = spend_on(&mut state, technique, true);
        assert_eq!(spent, plain * 2);
        assert!(!left, "a hit ends the opening");
    }

    #[test]
    fn a_technique_with_no_spends_pays_the_openings_own_bonus_and_ends_it() {
        let (mut state, technique) = spender(None);
        let (plain, _) = spend_on(&mut state, technique, false);
        let (mut state, technique) = spender(None);
        let (struck, left) = spend_on(&mut state, technique, true);
        let pct = i32::try_from(crate::testkit::OPEN_PCT).unwrap();
        assert_eq!(struck, plain * (100 + pct) / 100);
        assert!(!left, "every attack spends");
    }

    #[test]
    fn a_spends_smaller_than_the_openings_own_bonus_pays_the_bonus() {
        let (mut state, technique) = spender(None);
        let (plain, _) = spend_on(&mut state, technique, false);
        let (mut state, technique) = spender(Some(1));
        let (struck, _) = spend_on(&mut state, technique, true);
        let pct = i32::try_from(crate::testkit::OPEN_PCT).unwrap();
        assert_eq!(struck, plain * (100 + pct) / 100, "the larger of the two");
    }

    #[test]
    fn a_weapons_spend_is_for_a_bump_not_for_a_technique() {
        let (mut state, technique) = spender(None);
        let blade = state
            .world
            .query::<(Entity, &Weapon)>()
            .iter()
            .map(|(blade, _)| blade)
            .next()
            .unwrap();
        state
            .world
            .insert_one(blade, crate::entity::Spends(100))
            .unwrap();
        let (plain, _) = {
            let (mut closed, technique) = spender(None);
            spend_on(&mut closed, technique, false)
        };
        let (struck, _) = spend_on(&mut state, technique, true);
        let pct = i32::try_from(crate::testkit::OPEN_PCT).unwrap();
        assert_eq!(
            struck,
            plain * (100 + pct) / 100,
            "no weapon bonus on a technique's blow, only the opening's"
        );
    }

    #[test]
    fn the_aim_names_the_opening_a_technique_would_spend() {
        let (mut state, technique) = spender(Some(100));
        let goblin = tough_goblin(&mut state, (2, 1));
        let shot = crate::aim::Shot::Technique(ItemRef::of(&state.world, technique).unwrap());
        assert_eq!(
            crate::aim::aim(&state, shot, (2, 1)).unwrap().opening,
            Some(crate::aim::Opening::Shut)
        );
        crate::testkit::open(&mut state, goblin);
        let Some(crate::aim::Opening::Open { pays, pct }) =
            crate::aim::aim(&state, shot, (2, 1)).unwrap().opening
        else {
            panic!("the goblin is open");
        };
        assert_eq!(pct, 100);
        assert_eq!(pays, vec![name(&state.world, technique)]);
    }

    #[test]
    fn a_hostile_spends_its_spender_first_into_an_opening() {
        let mut state = bare_state();
        see_everything(&mut state);
        let (duelist, first) = fighter(&mut state, (3, 1), lunge(0, Vec::new()), None);
        let spender = thing("heavy lunge")
            .with(lunge(0, Vec::new()))
            .with(Dash {
                tiles: 1,
                away: false,
            })
            .with(crate::entity::Spends(100))
            .attached_to(duelist)
            .make(&mut state);
        assert!(matches!(
            crate::ai::decide(&state, duelist),
            Command::Perform(Perform { technique, .. }, _) if technique == first
        ));
        let player = state.player;
        crate::testkit::open(&mut state, player);
        assert!(matches!(
            crate::ai::decide(&state, duelist),
            Command::Perform(Perform { technique, .. }, _) if technique == spender
        ));
    }

    #[test]
    fn a_creature_lunges_from_two_tiles_and_bumps_while_it_recharges() {
        let mut state = bare_state();
        see_everything(&mut state);
        let (duelist, known) = fighter(&mut state, (3, 1), lunge(0, Vec::new()), None);
        assert!(matches!(
            crate::ai::decide(&state, duelist),
            Command::Perform(Perform { technique, at: (1, 1), .. }, _) if technique == known
        ));
        spell::recharge(&mut state, known, 500);
        assert!(matches!(
            crate::ai::decide(&state, duelist),
            Command::Move(..)
        ));
    }

    #[test]
    fn a_creature_never_sweeps_its_own_side() {
        let mut state = bare_state();
        see_everything(&mut state);
        let all = Area {
            shape: Shape::Nova { radius: 1 },
            hits: crate::entity::Hits::All,
            falloff: 0,
        };
        let (duelist, _) = fighter(&mut state, (2, 1), lunge(0, Vec::new()), Some(all));
        thing("goblin")
            .at(3, 1)
            .health(5)
            .hostile()
            .make(&mut state);
        assert!(matches!(
            crate::ai::decide(&state, duelist),
            Command::Move(..)
        ));
    }

    /// A bare room with the real content: the real player, who learns.
    fn real() -> GameState {
        let data = crate::testkit::data();
        let blueprints = crate::blueprint::Blueprints::load(&data).unwrap();
        let mut state = crate::state::tests::bare_state_with(blueprints);
        see_everything(&mut state);
        state
    }

    fn treatise(state: &mut GameState) -> ItemRef {
        let player = state.player;
        let id = state.blueprints.id("LungeTreatise").unwrap();
        let treatise = state
            .spawn(crate::spawn::Spawn::id(id).carried_by(player))
            .unwrap();
        ItemRef::of(&state.world, treatise).unwrap()
    }

    #[test]
    fn a_manual_teaches_its_technique_once() {
        let mut state = real();
        let player = state.player;
        assert!(!knows(&state.world, player, "lunge"));
        let first = treatise(&mut state);
        take_turn(&mut state, PlayerAction::Study(first));
        assert!(knows(&state.world, player, "lunge"));
        assert_eq!(last_log(&state), "You learn the lunge.");

        let second = treatise(&mut state);
        take_turn(&mut state, PlayerAction::Study(second));
        assert_eq!(
            last_log(&state),
            "You have nothing more to learn from the treatise on the lunge."
        );
        assert_eq!(
            known(&state.world, player)
                .into_iter()
                .filter(|&t| name(&state.world, t) == "lunge")
                .count(),
            1
        );
    }

    #[test]
    fn inspiration_can_bring_a_technique() {
        let mut state = real();
        let player = state.player;
        let book = state.blueprints.skills();
        let mut skills = crate::entity::Skills::default();
        for skill in ["Melee", "Slash"] {
            skills.set(book.id(skill).unwrap(), skill::xp_for(3));
        }
        let _ = state.world.insert_one(player, skills);
        crate::discovery::inspire(&mut state, player);
        assert!(knows(&state.world, player, "cleave"));
        assert!(
            state
                .log
                .recent(5)
                .any(|line| line == "Inspiration. You discover the cleave.")
        );
    }

    #[test]
    fn mastery_adds_damage_per_level_of_the_blow() {
        let (mut state, _) = lunger();
        let player = state.player;
        let form = learn(
            &mut state,
            lunge(0, Vec::new()),
            Blow {
                damage_pct: -30,
                mastery: 8,
                ..Blow::default()
            },
        );
        let pct = |state: &GameState| {
            let (ready, _) = inspect(state, player, form).unwrap();
            (ready.strike.level, ready.mods.damage_pct)
        };
        let (level, at_first) = pct(&state);
        assert_eq!(at_first, -30 + 8 * i32::try_from(level).unwrap());
        let mut skills = crate::entity::Skills::default();
        for skill in combat::blow_strike(
            &state.world,
            state.blueprints.skills(),
            player,
            &BlowMods::default(),
        )
        .unwrap()
        .1
        {
            skills.set(skill, skill::xp_for(level + 5));
        }
        let _ = state.world.insert_one(player, skills);
        let (higher, later) = pct(&state);
        assert_eq!(higher, level + 5);
        assert_eq!(later - at_first, 40, "8% for each of 5 levels");
    }

    /// The real player (a short bow in hand) knowing the push kick.
    fn kicker() -> (GameState, Entity) {
        let mut state = real();
        let player = state.player;
        let id = state.blueprints.id("PushKick").unwrap();
        let kick = state
            .spawn(crate::spawn::Spawn::id(id).attached_to(player))
            .unwrap();
        (state, kick)
    }

    #[test]
    fn a_kick_strikes_with_the_leg_whatever_is_in_hand() {
        let (mut state, kick) = kicker();
        let player = state.player;
        let book = state.blueprints.skills().clone();
        let bump = combat::strike(&state.world, &book, player).unwrap();
        assert!(bump.weapon.is_some(), "a bump hits with the bow");
        let (ready, blocked) = inspect(&state, player, kick).unwrap();
        assert_eq!(blocked, None);
        assert_eq!(ready.strike.weapon, None);
        let own = *state.world.get::<&crate::entity::Melee>(player).unwrap();
        assert_eq!(
            (ready.strike.min, ready.strike.max),
            (own.min, own.max),
            "the player's own"
        );

        let goblin = thing("goblin")
            .at(2, 1)
            .health(1000)
            .hostile()
            .make(&mut state);
        crate::testkit::sure_hits(&mut state, player);
        perform(&mut state, kick, (2, 1));
        assert_eq!(at(&state, goblin), (3, 1), "kicked back a step");
        let xp = |name| skill::xp(&state.world, player, book.id(name).unwrap());
        assert!(xp("Unarmed") > 0);
        assert_eq!((xp("Bow"), xp("Short bow")), (0, 0), "the bow did nothing");
    }

    #[test]
    fn a_kick_needs_feet() {
        let (mut state, kick) = kicker();
        let player = state.player;
        goblin(&mut state, (2, 1));
        let _ = state
            .world
            .insert_one(player, crate::entity::Body(Vec::new()));
        refused(&mut state, kick, (2, 1), "Your push kick needs feet.");
    }

    /// The real player (short bow, stocked quiver) at (5, 5) knowing the
    /// parting shot, with a sturdy goblin at `goblin`.
    fn parting(goblin: (i32, i32)) -> (GameState, Entity, Entity) {
        let mut state = real();
        let player = state.player;
        let _ = state.world.insert_one(player, Position { x: 5, y: 5 });
        let id = state.blueprints.id("PartingShot").unwrap();
        let shot = state
            .spawn(crate::spawn::Spawn::id(id).attached_to(player))
            .unwrap();
        let target = thing("goblin")
            .at(goblin.0, goblin.1)
            .health(1000)
            .hostile()
            .make(&mut state);
        see_everything(&mut state);
        (state, shot, target)
    }

    fn arrows_held(state: &GameState) -> usize {
        state
            .world
            .query::<(&crate::entity::Ammo, Option<&Position>)>()
            .iter()
            .filter(|(_, position)| position.is_none())
            .count()
    }

    #[test]
    fn a_parting_shot_steps_back_and_shoots_without_point_blank() {
        let (mut state, shot, goblin) = parting((6, 5));
        let player = state.player;
        let technique = ItemRef::of(&state.world, shot).unwrap();
        let aim = crate::aim::aim(&state, crate::aim::Shot::Technique(technique), (6, 5)).unwrap();
        assert_eq!(aim.problem, None);
        assert!(!aim.point_blank, "it shoots from a step back");
        let plain = crate::aim::aim(&state, crate::aim::Shot::Fire, (6, 5)).unwrap();
        assert!(plain.point_blank);
        assert!(aim.chances.unwrap().hit_bp > plain.chances.unwrap().hit_bp);

        let before = arrows_held(&state);
        crate::testkit::sure_hits(&mut state, player);
        perform(&mut state, shot, (6, 5));
        assert_eq!(at(&state, player), (4, 5));
        assert_eq!(arrows_held(&state), before - 1);
        assert!(health(&state, goblin) < 1000);
        let book = state.blueprints.skills();
        let xp = |name| skill::xp(&state.world, player, book.id(name).unwrap());
        assert!(xp("Archery") > 0 && xp("Bow") > 0, "it trains as a shot");
        assert_eq!(xp("Unarmed"), 0);
    }

    #[test]
    fn a_parting_shot_needs_room_behind_arrows_and_reach() {
        let (mut state, shot, _) = parting((6, 5));
        thing("crate")
            .at(4, 5)
            .with(crate::entity::BlocksMovement)
            .make(&mut state);
        let refuse = |state: &mut GameState, at, why: &str| {
            let now = state.now;
            perform(state, shot, at);
            assert_eq!(last_log(state), why);
            assert_eq!(state.now, now);
        };
        refuse(&mut state, (6, 5), "There is no room behind you.");

        let (mut state, shot, _) = parting((12, 5));
        let refuse = |state: &mut GameState, at, why: &str| {
            let now = state.now;
            perform(state, shot, at);
            assert_eq!(last_log(state), why);
            assert_eq!(state.now, now);
        };
        refuse(&mut state, (12, 5), "That is out of reach.");

        let (mut state, shot, _) = parting((8, 5));
        // The quiver goes, and its arrows with it.
        let player = state.player;
        for (item, _) in crate::equipment::equipped(&state.world, player) {
            if state.world.satisfies::<&crate::entity::Quiver>(item) {
                holding::take_off(&mut state.world, player, item);
                crate::command::despawn_with_holdings(&mut state, item);
            }
        }
        let now = state.now;
        perform(&mut state, shot, (8, 5));
        assert_eq!(last_log(&state), "You have no arrows.");
        assert_eq!(state.now, now);
    }

    #[test]
    fn learned_techniques_survive_a_save() {
        let mut state = real();
        let first = treatise(&mut state);
        take_turn(&mut state, PlayerAction::Study(first));
        let text = crate::save::to_ron(&state).unwrap();
        let loaded = crate::save::from_ron(&text, real().blueprints).unwrap();
        assert!(knows(&loaded.world, loaded.player, "lunge"));
        assert!(knows(&loaded.world, loaded.player, "trip"));
    }

    /// The real player following Fencing at `level`, and a goblin to have
    /// fought.
    fn fencer(level: u32) -> (GameState, Entity, Entity) {
        let mut state = real();
        let player = state.player;
        let id = state.blueprints.id("Fencing").unwrap();
        let fencing = state
            .spawn(crate::spawn::Spawn::id(id).attached_to(player))
            .unwrap();
        let skill = state.blueprints.skills().id("Fencing").unwrap();
        let mut skills = crate::entity::Skills::default();
        skills.set(skill, skill::xp_for(level));
        let _ = state.world.insert_one(player, skills);
        let goblin = tough_goblin(&mut state, (5, 5));
        (state, fencing, goblin)
    }

    #[test]
    fn a_followed_style_invents_at_its_level_after_a_use_with_stakes() {
        let (mut state, fencing, goblin) = fencer(3);
        let player = state.player;
        let melee = state.blueprints.skills().id("Melee").unwrap();
        assert!(!knows(&state.world, player, "lunge"));

        skill::train(&mut state, player, &[melee], goblin, skill::BASE_XP);
        assert!(knows(&state.world, player, "lunge"));
        assert!(
            state
                .log
                .recent(10)
                .any(|line| line == "Fencing teaches you something new: the lunge.")
        );

        skill::train(&mut state, player, &[melee], goblin, skill::BASE_XP);
        let lunges = known(&state.world, player)
            .into_iter()
            .filter(|&t| name(&state.world, t) == "lunge")
            .count();
        assert_eq!(lunges, 1);

        // Set aside, the style keeps what it invented.
        state.run(Command::from(crate::verbs::FollowStyle {
            actor: player,
            style: fencing,
        }));
        assert!(crate::style::followed(&state.world, player).is_empty());
        assert!(knows(&state.world, player, "lunge"));
    }

    #[test]
    fn practice_never_invents() {
        let (mut state, _, _) = fencer(2);
        let player = state.player;
        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        skill::gain(&mut state, player, &[(fencing, skill::xp_for(5))]);
        assert!(skill::level(skill::xp(&state.world, player, fencing)) >= 3);
        assert!(!knows(&state.world, player, "lunge"));
    }

    #[test]
    fn a_style_close_to_inventing_shows_in_the_journal() {
        let (state, _, _) = fencer(1);
        let idea = crate::discovery::IdeaView {
            name: "lunge".to_string(),
            met: vec![("Fencing".to_string(), 1)],
            unmet: 1,
            missing: Vec::new(),
            phase: None,
            thought: state
                .blueprints
                .id("Lunge")
                .and_then(|lunge| state.blueprints.thoughts().of_invention(lunge))
                .map(str::to_string),
        };
        assert!(idea.thought.is_some());
        assert!(crate::discovery::ideas(&state).contains(&idea));
        let (state, _, _) = fencer(0);
        assert!(
            !crate::discovery::ideas(&state)
                .iter()
                .any(|idea| idea.name == "lunge")
        );
    }

    /// The real player following bow dancing at `level`, a goblin beside.
    fn bow_dancer(level: u32) -> (GameState, Entity) {
        let mut state = real();
        let player = state.player;
        let id = state.blueprints.id("BowDancing").unwrap();
        let style = state
            .spawn(crate::spawn::Spawn::id(id).carried_by(player))
            .unwrap();
        crate::style::follow(&mut state, player, style);
        let skill = state.blueprints.skills().id("Bow dancing").unwrap();
        let mut skills = state
            .world
            .get::<&crate::entity::Skills>(player)
            .map(|skills| (*skills).clone())
            .unwrap_or_default();
        skills.set(skill, skill::xp_for(level));
        let _ = state.world.insert_one(player, skills);
        let goblin = thing("goblin")
            .at(2, 1)
            .health(1000)
            .hostile()
            .make(&mut state);
        (state, goblin)
    }

    fn named(state: &GameState, name: &str) -> SkillId {
        state.blueprints.skills().id(name).unwrap()
    }

    #[test]
    fn a_kick_follows_bow_dancing_with_a_short_bow_in_hand_only() {
        let (mut state, _) = bow_dancer(1);
        let player = state.player;
        let book = state.blueprints.skills().clone();
        let kick = [named(&state, "Melee"), named(&state, "Unarmed")];
        let dancing = named(&state, "Bow dancing");
        let follows = |state: &GameState, used: &[SkillId]| {
            crate::style::following(&state.world, &book, player, used)
        };
        assert_eq!(follows(&state, &kick), [dancing]);
        let spell = [named(&state, "Magic"), named(&state, "Arcane")];
        assert!(follows(&state, &spell).is_empty(), "a spell is not martial");

        for (item, _) in crate::equipment::equipped(&state.world, player) {
            holding::take_off(&mut state.world, player, item);
        }
        let sabre = state
            .spawn(crate::spawn::Spawn::blueprint("Sabre").carried_by(player))
            .unwrap();
        crate::equipment::equip(&mut state, player, sabre, None);
        assert!(
            follows(&state, &kick).is_empty(),
            "not with a sabre in hand"
        );
    }

    #[test]
    fn bow_dancing_steadies_a_shot_up_close_from_its_level_3() {
        let pressed = |level| {
            let (state, _) = bow_dancer(level);
            ranged::ready_fire(&state, state.player)
                .unwrap()
                .strike
                .point_blank
        };
        assert!(pressed(1), "a goblin at its elbow");
        assert!(pressed(2), "a goblin at its elbow");
        // From level 3 the style steadies it: the shot is as sure as with room.
        assert!(!pressed(3));
    }

    #[test]
    fn bow_dancing_invents_the_push_kick_at_2_once() {
        let (mut state, goblin) = bow_dancer(1);
        let player = state.player;
        let dancing = named(&state, "Bow dancing");
        let mut skills = state
            .world
            .get::<&crate::entity::Skills>(player)
            .map(|skills| (*skills).clone())
            .unwrap();
        skills.set(dancing, skill::xp_for(2) - 1);
        let _ = state.world.insert_one(player, skills);
        assert!(!knows(&state.world, player, "push kick"));
        sure_hits(&mut state, player);
        let bash = [named(&state, "Melee"), named(&state, "Bow")];
        skill::train(&mut state, player, &bash, goblin, 10);
        assert!(knows(&state.world, player, "push kick"));
        skill::train(&mut state, player, &bash, goblin, 10);
        let kicks = known(&state.world, player)
            .into_iter()
            .filter(|&t| name(&state.world, t) == "push kick")
            .count();
        assert_eq!(kicks, 1);
    }

    #[test]
    fn a_bow_dancer_gathers_arrows_within_a_tile_with_any_action() {
        let gathered = |level| {
            let (mut state, _) = bow_dancer(level);
            let arrow = |state: &mut GameState, x, y| {
                let id = state.blueprints.id("Arrow").unwrap();
                state.spawn(crate::spawn::Spawn::id(id).at(x, y)).unwrap()
            };
            // The player stands at (1, 1); the goblin at (2, 1).
            let near = [arrow(&mut state, 1, 2), arrow(&mut state, 2, 2)];
            let far = arrow(&mut state, 3, 3);
            let before = arrows_held(&state);
            take_turn(&mut state, PlayerAction::Wait);
            let on_floor = |e| state.world.satisfies::<&Position>(e);
            assert!(on_floor(far), "two tiles off is out of reach");
            let said = state
                .log
                .recent(5)
                .any(|line| line == "You gather 2 arrows.");
            (
                arrows_held(&state) - before,
                near.iter().all(|&e| !on_floor(e)),
                said,
            )
        };
        let (count, taken, said) = gathered(1);
        assert_eq!((count, taken), (2, true));
        assert!(said);
        assert_eq!(gathered(0).0, 0, "a fresh style gathers nothing");
    }

    #[test]
    fn the_bow_dancers_techniques_stand_alone_and_say_what_the_style_does() {
        let (mut state, _) = bow_dancer(1);
        let id = state.blueprints.id("PushKick").unwrap();
        let player = state.player;
        state
            .spawn(crate::spawn::Spawn::id(id).attached_to(player))
            .unwrap();
        let views = techniques(&state);
        for name in ["push kick", "trip"] {
            let view = views.iter().find(|view| view.name == name).unwrap();
            assert_eq!(view.step, None, "{name} stands alone");
            let [change] = view.changes.as_slice() else {
                panic!("{name}: {:?}", view.changes)
            };
            assert_eq!(change.style, "Bow dancing");
            assert!(change.accuracy > 0 && change.recharge_pct < 0);
            assert!(view.styled == ["Bow dancing"]);
        }
    }
}
