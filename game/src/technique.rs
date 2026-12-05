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
mod tests;
