//! A style as written in RON and saves (ADR 0019): skills by name. Resolving it to a `Style`
//! and naming one back are here with the data; the rules over styles stay in `style`, which
//! re-exports `StyleDef`.

use serde::{Deserialize, Serialize};

use crate::base::entity::{Principle, Style};
use crate::base::skill::{Domain, SkillId};
use crate::base::technique::defs::{Missing, Names};

/// A `Style` as written in RON and saves: skills by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyleDef {
    pub domains: Vec<Domain>,
    pub skill: String,
    pub follows: Vec<String>,
    /// Skills the wielded weapon must have for a use to follow it (the
    /// short bow); read from the hand, not the use.
    #[serde(default)]
    pub wielding: Vec<String>,
    #[serde(default)]
    pub principles: Vec<Principle>,
    /// Technique blueprints by name, each at a level of its skill.
    #[serde(default)]
    pub invents: Vec<(u32, String)>,
    /// Phases by key, each with % more style XP on a dive there.
    #[serde(default)]
    pub thrives: Vec<(String, u32)>,
}

impl StyleDef {
    /// The skills it names, for checking at load.
    pub(crate) fn names(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.skill)
            .chain(&self.follows)
            .chain(&self.wielding)
    }

    /// With every name resolved, or the first one `names` lacks.
    pub(crate) fn resolve(&self, names: &Names<'_>) -> Result<Style, Missing> {
        let id = |name: &String| {
            names
                .skills
                .id(name)
                .ok_or_else(|| Missing::Skill(name.clone()))
        };
        let mut follows = self.follows.iter().map(id).collect::<Result<Vec<_>, _>>()?;
        follows.sort();
        let mut wielding = self
            .wielding
            .iter()
            .map(id)
            .collect::<Result<Vec<_>, _>>()?;
        wielding.sort();
        Ok(Style {
            domains: self.domains.clone(),
            skill: id(&self.skill)?,
            follows,
            wielding,
            principles: self.principles.clone(),
            invents: self
                .invents
                .iter()
                .map(|(level, name)| {
                    let id =
                        (names.blueprint)(name).ok_or_else(|| Missing::Blueprint(name.clone()))?;
                    Ok((*level, id))
                })
                .collect::<Result<_, Missing>>()?,
            thrives: self.thrives.clone(),
        })
    }

    /// `style` with every id named, or the first one `names` lacks.
    pub(crate) fn of(style: &Style, names: &Names<'_>) -> Result<Self, Missing> {
        let name = |id: SkillId| {
            names
                .skills
                .get(id)
                .map(|def| def.name.clone())
                .ok_or(Missing::SkillId(id))
        };
        Ok(Self {
            domains: style.domains.clone(),
            skill: name(style.skill)?,
            follows: style
                .follows
                .iter()
                .map(|&id| name(id))
                .collect::<Result<_, _>>()?,
            wielding: style
                .wielding
                .iter()
                .map(|&id| name(id))
                .collect::<Result<_, _>>()?,
            principles: style.principles.clone(),
            invents: style
                .invents
                .iter()
                .map(|&(level, id)| {
                    let name = (names.blueprint_name)(id).ok_or(Missing::BlueprintId(id))?;
                    Ok((level, name))
                })
                .collect::<Result<_, Missing>>()?,
            thrives: style.thrives.clone(),
        })
    }
}
