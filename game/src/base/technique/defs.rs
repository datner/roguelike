use serde::{Deserialize, Serialize};

use crate::base::blueprint::BlueprintId;
use crate::base::entity::{Combo, Need, PartKind, Rider, StyleBonus, Technique};
use crate::base::skill::{Domain, SkillId};
use crate::base::skill_book::SkillBook;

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
