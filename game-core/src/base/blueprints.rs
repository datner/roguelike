//! Data-driven entity definitions, loaded from `data/entities/*.ron`. A
//! blueprint's name is its file stem. Inheritance is resolved once at load
//! time, so spawning never walks the parent chain.
//!
//! Inheritance follows one rule: the child's field wins. Each component
//! variant counts as its own field (a child's `Health` replaces the parent's,
//! other parent components are kept), and `equipment` is a single field
//! (absent inherits the parent's list, present replaces it, `[]` clears it).
//!
//! Every name a blueprint refers to (`inherits`, `equipment`, on-hit effects)
//! is checked and turned into a `BlueprintId` at load, so a typo fails
//! loading instead of surfacing mid-game.

use crate::base::fov;
use crate::base::tiles::Tiles;
use std::collections::BTreeMap;
use std::mem::discriminant;

use hecs::EntityBuilder;
use ron::extensions::Extensions;
use serde::{Deserialize, Serialize};

use crate::base::components::Natural;
use crate::base::components::{
    Appearance, BlocksMovement, FlightLook, Melee, Name, Player, Spell, SpellDamage, Stats,
    Throwable,
};
use crate::base::damage_type::Armor;
use crate::base::entity::{
    Ability, Braced, Called, Crumbles, Delivers, Descends, Desperate, Draws, Eyes, Furniture,
    Glimpse, Hardiness, Hazard, Held, Hold, Holds, KeepsClear, Keepsake, Lasts, Lays, Material,
    Note, Obscures, OffBalance, Offered, Opportunist, Quiet, Rallies, Recipes, Relic, Remains,
    Ripples, Roams, Salvage, Shatters, Shy, Skirmish, Skittish, Sleeps, SpellRiders, SprintAi,
    Steady, Stock, Stumbles, TakesCover, Teaches, TechniqueAi, Unwatched, Verb, WindUp, Workable,
    Yields,
};
use crate::base::entity::{
    Ammo, Area, Binding, Blast, Bleeding, Block, BloodCasting, Blow, Body, BodyPart, Chain,
    CooldownCasting, Dash, Deflect, Delay, Duration, Equippable, Fizzle, Focus, Footwork, Graze,
    Heat, HeatCasting, Hostile, Item, Launcher, Learner, Lesson, Light, Loose, Mana, ManaCasting,
    Morale, OnHit, OnHitEntry, PartKind, Proficiency, Projectile, Quiver, Reaches, Regeneration,
    Scroll, Skills, Sparks, Speed, SpellAi, Spends, Stamina, Strikes, Style, Summon, SummonLimit,
    Technique, Tempers, Trains, Weapon,
};
use crate::base::equipment::free_part;
use crate::base::health::Health;
use crate::base::skill_book::{SkillBook, xp_for};
use crate::base::style_def::StyleDef;
use crate::base::technique::defs::{Missing, Names, RiderDef, TechniqueDef};
use crate::base::worth::Worth;

pub use crate::base::blueprint::{BlueprintError, BlueprintId};

/// Every component a blueprint can declare: the `plain`, `markers` and
/// `resolved` lists of `entity::with_components!`. A `resolved` one holds
/// names that loading resolves to ids, so it is spawned from
/// `ResolvedBlueprint`, never added here.
///
/// A child's entry overrides the parent's entry of the same variant.
macro_rules! component_defs {
    (
        plain: [$($(#[$plain_doc:meta])* $plain:ident),* $(,)?],
        state: [$($_state:tt)*],
        markers: [$($(#[$marker_doc:meta])* $marker:ident),* $(,)?],
        state_markers: [$($_state_marker:tt)*],
        resolved: [$($(#[$resolved_doc:meta])* $resolved:ident($ty:ty)),* $(,)?],
        custom: [$($_custom:tt)*] $(,)?
    ) => {
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        pub enum ComponentDef {
            $($(#[$plain_doc])* $plain($plain),)*
            $($(#[$marker_doc])* $marker,)*
            $($(#[$resolved_doc])* $resolved($ty),)*
        }

        impl ComponentDef {
            pub fn add_to(&self, builder: &mut EntityBuilder) {
                match self {
                    $(ComponentDef::$plain(c) => {
                        builder.add(c.clone());
                    })*
                    $(ComponentDef::$marker => {
                        builder.add($marker);
                    })*
                    $(ComponentDef::$resolved(_))|* => {}
                }
            }
        }
    };
}

crate::base::entity::with_components!(component_defs);

/// A `Summon` as written in RON: the creature by blueprint name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummonDef {
    pub blueprint: String,
    pub count: u32,
    pub lifetime: u64,
}

/// An `OnHitEntry` as written in RON: the effect by blueprint name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnHitDef {
    pub effect: String,
    pub chance_bp: u32,
    /// Whether a graze applies it too (`OnHitEntry::on_graze`).
    #[serde(default)]
    pub on_graze: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blueprint {
    pub inherits: Option<String>,
    pub components: Vec<ComponentDef>,
    /// Blueprint names spawned as separate entities and attached to this one.
    /// `None` inherits the parent's list; `Some` (even empty) replaces it.
    pub equipment: Option<Vec<String>>,
    /// Spells the creature knows, spawned as separate entities and attached
    /// (ADR 0014). `None` inherits the parent's; `Some` (even empty) replaces.
    pub spells: Option<Vec<String>>,
    /// Techniques the creature knows (ADR 0024), spawned and attached like
    /// `spells`, and inherited or replaced the same way.
    pub techniques: Option<Vec<String>>,
    /// The one style it follows, attached at spawn as a player's origin attaches
    /// its own (ADR 0019); a creature's style skill level comes from `skills`.
    /// Inherited, and a child's replaces it.
    pub style: Option<String>,
}

impl Blueprint {
    /// The equipment list, treating `None` as empty.
    pub fn equipment(&self) -> &[String] {
        self.equipment.as_deref().unwrap_or_default()
    }
}

/// A blueprint after load: inheritance flattened and every reference an id.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedBlueprint {
    pub name: String,
    /// The blueprint it inherits from, kept after flattening: telling groups creatures into
    /// families by it (docs/plans/telling.md, A floor's arrival is observed).
    pub inherits: Option<String>,
    /// Every declared component except `OnHit` and `Summon`, which hold
    /// names and live in `on_hit` and `summon` with ids.
    pub components: Vec<ComponentDef>,
    pub on_hit: Option<OnHit>,
    pub summon: Option<Summon>,
    pub skills: Option<Skills>,
    pub trains: Option<Trains>,
    pub style: Option<Style>,
    pub lesson: Option<Lesson>,
    pub equipment: Vec<BlueprintId>,
    /// The `Body` part each `equipment` entry is spawned on, index for index.
    pub equipped_on: Vec<u32>,
    pub spells: Vec<BlueprintId>,
    pub technique: Option<Technique>,
    pub techniques: Vec<BlueprintId>,
    /// The style blueprint it follows, spawned and attached with it.
    pub followed: Option<BlueprintId>,
    pub teaches: Option<Teaches>,
}

impl ResolvedBlueprint {
    /// Whether it comes only from an origin (ADR 0025).
    pub fn is_ability(&self) -> bool {
        self.components.contains(&ComponentDef::Ability)
    }

    pub fn body(&self) -> &[BodyPart] {
        self.components
            .iter()
            .find_map(|c| match c {
                ComponentDef::Body(body) => Some(body.0.as_slice()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// How long an effect made from this lasts, in ticks.
    pub fn duration(&self) -> Option<u64> {
        self.components.iter().find_map(|c| match c {
            ComponentDef::Duration(Duration(ticks)) => Some(*ticks),
            _ => None,
        })
    }

    /// Whether this makes a creature an opening (it has `OffBalance`).
    pub fn is_opening(&self) -> bool {
        self.bonus_pct().is_some()
    }

    /// How much more an attack into the opening this makes deals, in percent.
    pub fn bonus_pct(&self) -> Option<u32> {
        self.components.iter().find_map(|c| match c {
            ComponentDef::OffBalance(off) => Some(off.bonus_pct),
            _ => None,
        })
    }

    /// What things made from this are called (their `Name`).
    pub fn noun(&self) -> Option<&str> {
        self.components.iter().find_map(|c| match c {
            ComponentDef::Name(name) => Some(name.0.as_str()),
            _ => None,
        })
    }

    pub fn equippable(&self) -> Option<PartKind> {
        self.components.iter().find_map(|c| match c {
            ComponentDef::Equippable(e) => Some(e.part),
            _ => None,
        })
    }
}

/// A loaded, validated set of blueprints.
#[derive(Debug, Clone, Default)]
pub struct Blueprints {
    /// Indexed by `BlueprintId`; ids follow name order.
    resolved: Vec<ResolvedBlueprint>,
    ids: BTreeMap<String, BlueprintId>,
    /// The skill list (`data/skills.ron`), which blueprints name skills from.
    skills: SkillBook,
    /// The auxiliary tables (crafting, discoveries, sparks, thoughts,
    /// explanations), by type: each module owns its own and reads it
    /// through a free function, so the core names none of them (ADR 0042,
    /// docs/plans/core-free.md).
    tables: crate::content::Content,
    /// Sprites (`data/tiles.ron`, ADR 0023).
    tiles: Tiles,
    /// Why an action may be refused (`data/reasons.ron`, ADR 0037).
    reasons: crate::base::reasons::Reasons,
    /// The rarities a rolled thing's odds come from (`data/rarity.ron`, docs/plans/vaults.md).
    rarities: crate::rarity::Rarities,
    /// What an action can be (`data/means.ron`, ADR 0037).
    means: crate::base::means_table::MeansTable,
    /// What damages can be (`data/damage.ron`, ADR 0037).
    damage_types: crate::damage_type::DamageTypeTable,
}

impl std::fmt::Display for BlueprintError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(path, err) => write!(f, "{}: {err}", path.display()),
            Self::Parse(path, err) => write!(f, "{}:{err}", path.display()),
            Self::UnknownBlueprint(name) => write!(f, "unknown blueprint {name:?}"),
            Self::UnknownSprite { owner, sprite } => {
                write!(f, "{owner:?} names unknown sprite {sprite:?}")
            }
            Self::SpriteWithoutFrames(name) => write!(f, "sprite {name:?} has no frames"),
            Self::TooManySprites => write!(f, "too many sprites"),
            Self::BadDungeon { dungeon, why } => write!(f, "dungeon {dungeon:?}: {why}"),
            Self::BadVault { vault, why } => write!(f, "vault {vault:?}: {why}"),
            Self::NoDungeon => write!(f, "no dungeons in data/dungeons"),
            Self::Missing(name) => write!(
                f,
                "content table {name:?} is not loaded, not registered or in a cycle"
            ),
            Self::BadCamp(why) => write!(f, "data/camp.ron: {why}"),
            Self::BadSettlement(why) => write!(f, "data/camp/: {why}"),
            Self::BadPhases(why) => write!(f, "data/phases.ron: {why}"),
            Self::BadOrigins(why) => write!(f, "data/origins.ron: {why}"),
            Self::BadLegacy(why) => write!(f, "data/legacy.ron: {why}"),
            Self::BadReasons(why) => write!(f, "data/reasons.ron: {why}"),
            Self::BadHints(why) => write!(f, "data/hints.ron: {why}"),
            Self::BadRarity(why) => write!(f, "rarity.ron: {why}"),
            Self::BadFind(why) => write!(f, "finds.ron: {why}"),
            Self::BadMeans(why) => write!(f, "means: {why}"),
            Self::BadDamageType(why) => write!(f, "damage types: {why}"),
            Self::BadTelling(why) => write!(f, "data/telling: {why}"),
            Self::BadCraft(why) => write!(f, "crafting: {why}"),
            Self::BadThoughts(why) => write!(f, "thoughts: {why}"),
            Self::BadExplanations(why) => write!(f, "explanations: {why}"),
            Self::UnknownOrigin(key) => write!(f, "no origin {key:?}"),
            Self::BadEyes(name) => {
                write!(
                    f,
                    "{name}: Eyes need 0 <= dark, clear <= far <= {}",
                    fov::FAR
                )
            }
            Self::TechniqueWithoutVerb(name) => {
                write!(f, "technique {name:?} has no Verb to be logged with")
            }
            Self::AbilityHandedOut { by, ability } => write!(
                f,
                "{by} hands out the ability {ability:?}; abilities come only from origins"
            ),
            Self::UnknownParent { child, parent } => {
                write!(f, "blueprint {child:?} inherits from unknown {parent:?}")
            }
            Self::UnknownEquipment { owner, item } => {
                write!(f, "blueprint {owner:?} is equipped with unknown {item:?}")
            }
            Self::UnknownEffect { owner, effect } => {
                write!(
                    f,
                    "blueprint {owner:?} applies unknown effect {effect:?} on hit"
                )
            }
            Self::UnknownSpell { owner, spell } => {
                write!(f, "blueprint {owner:?} knows unknown spell {spell:?}")
            }
            Self::NotAStyle { owner, item } => {
                write!(
                    f,
                    "blueprint {owner:?} follows {item:?}, which is not a style"
                )
            }
            Self::UnknownTechnique { owner, technique } => {
                write!(
                    f,
                    "blueprint {owner:?} knows unknown technique {technique:?}"
                )
            }
            Self::UnknownSkill { owner, skill } => {
                write!(f, "blueprint {owner:?} names unknown skill {skill:?}")
            }
            Self::DuplicateSkill(name) => write!(f, "skill {name:?} is listed twice"),
            Self::MissingSkill(name) => write!(f, "the skill list lacks {name:?}"),
            Self::TooManySkills => write!(f, "too many skills"),
            Self::UnknownInDiscovery { discovery, what } => {
                write!(
                    f,
                    "discovery {discovery:?} names unknown {what:?} (or not a proficiency)"
                )
            }
            Self::UnknownSummon { owner, summon } => {
                write!(f, "blueprint {owner:?} summons unknown {summon:?}")
            }
            Self::EffectWithoutDuration { owner, effect } => write!(
                f,
                "blueprint {owner:?} applies effect {effect:?} on hit, which has no Duration"
            ),
            Self::InheritanceCycle(path) => write!(f, "inheritance cycle: {}", path.join(" -> ")),
            Self::TooDeep(what) => write!(f, "{what} is nested too deeply"),
            Self::EquipmentCycle(path) => write!(f, "equipment cycle: {}", path.join(" -> ")),
            Self::EquipmentDoesNotFit { owner, item } => {
                write!(
                    f,
                    "blueprint {owner:?} has no free body part for equipment {item:?}"
                )
            }
            Self::SchoolClaimedTwice { owner, school } => {
                write!(f, "blueprint {owner:?} has two disciplines for {school:?}")
            }
        }
    }
}

impl std::error::Error for BlueprintError {}

pub fn ron_options() -> ron::Options {
    ron::Options::default()
        .with_default_extension(Extensions::UNWRAP_VARIANT_NEWTYPES | Extensions::IMPLICIT_SOME)
}

/// Every blueprint in `entities/`, by file stem, before inheritance is
/// resolved.
#[derive(Clone)]
pub struct RawEntities(pub BTreeMap<String, Blueprint>);

use crate::content::{Content, Source};

impl crate::content::Table for RawEntities {
    const NAME: &'static str = "entities";

    fn needs() -> Vec<std::any::TypeId> {
        crate::content::after_damage_types()
    }

    fn build(src: &dyn Source, _: &Content) -> Result<Self, BlueprintError> {
        crate::content::folder(src, "entities").map(Self)
    }
}

impl Blueprints {
    /// The core of a full `Content` (`assembly::content::loader`): resolves the entities,
    /// then adds each core table and runs its cross-checks, in the order
    /// content was once read. The auxiliary tables are the assembly's to add
    /// (`assembly::content::from_content`); `assembly::content::load` does both.
    pub fn from_content(content: &Content) -> Result<Self, BlueprintError> {
        let damage = content.require::<crate::damage_type::DamageTypeTable>()?;
        // Content names damage types in components and phases: resolved under
        // the table it lists, so an unknown name fails the load.
        crate::damage_type::scoped(damage, || {
            Self::resolve_with(
                content.require::<RawEntities>()?.0.clone(),
                content.require::<SkillBook>()?.clone(),
            )?
            .with_tiles(content.require::<Tiles>()?.clone())?
            .with_rarities(content.require::<crate::rarity::Rarities>()?.clone())
            .with_reasons(content.require::<crate::base::reasons::Reasons>()?.clone())
            .with_means(
                content
                    .require::<crate::base::means_table::MeansTable>()?
                    .clone(),
            )?
            .checked_lays()
        })?
        .with_damage_types(damage.clone())
    }

    /// `resolve_with` and no skills: for tests whose blueprints name none.
    pub fn resolve(raw: BTreeMap<String, Blueprint>) -> Result<Self, BlueprintError> {
        Self::resolve_with(raw, SkillBook::default())
    }

    /// Checks that every referenced name exists, flattens inheritance,
    /// assigns ids in name order, and rejects on-hit effects without a
    /// `Duration` and equipment cycles, so neither can fail during play.
    pub fn resolve_with(
        raw: BTreeMap<String, Blueprint>,
        skills: SkillBook,
    ) -> Result<Self, BlueprintError> {
        check_references(&raw)?;
        check_skills(&raw, &skills)?;
        let mut flat = BTreeMap::new();
        for name in raw.keys() {
            resolve_one(name, &raw, &mut flat, &mut Vec::new())?;
        }
        check_effect_durations(&raw, &flat)?;
        check_disciplines(&flat)?;
        check_eyes(&raw)?;

        let ids: BTreeMap<String, BlueprintId> =
            flat.keys().cloned().zip((0..).map(BlueprintId)).collect();
        let id_of = |name: &String| {
            ids.get(name)
                .copied()
                .ok_or_else(|| BlueprintError::UnknownBlueprint(name.clone()))
        };
        let mut resolved = Vec::with_capacity(flat.len());
        for (name, blueprint) in flat {
            let mut components = Vec::with_capacity(blueprint.components.len());
            let mut on_hit = None;
            let mut summon = None;
            let mut learned = None;
            let mut trains = None;
            let mut style = None;
            let mut lesson = None;
            let mut technique = None;
            let mut teaches = None;
            let skill_id = |skill: &String| {
                skills
                    .id(skill)
                    .ok_or_else(|| BlueprintError::UnknownSkill {
                        owner: name.clone(),
                        skill: skill.clone(),
                    })
            };
            for component in blueprint.components {
                match component {
                    ComponentDef::OnHit(entries) => {
                        let entries = entries
                            .iter()
                            .map(|entry| {
                                Ok(OnHitEntry {
                                    effect: id_of(&entry.effect)?,
                                    chance_bp: entry.chance_bp,
                                    on_graze: entry.on_graze,
                                })
                            })
                            .collect::<Result<_, BlueprintError>>()?;
                        on_hit = Some(OnHit(entries));
                    }
                    ComponentDef::Summon(def) => {
                        summon = Some(Summon {
                            blueprint: id_of(&def.blueprint)?,
                            count: def.count,
                            lifetime: def.lifetime,
                        });
                    }
                    ComponentDef::Skills(levels) => {
                        let mut xp = levels
                            .iter()
                            .map(|(name, &level)| Ok((skill_id(name)?, xp_for(level))))
                            .collect::<Result<Vec<_>, BlueprintError>>()?;
                        xp.sort();
                        learned = Some(Skills(xp));
                    }
                    ComponentDef::Trains(names) => {
                        let mut ids = names.iter().map(skill_id).collect::<Result<Vec<_>, _>>()?;
                        ids.sort();
                        ids.dedup();
                        trains = Some(Trains(ids));
                    }
                    ComponentDef::Lesson(grants) => {
                        let grants = grants
                            .iter()
                            .map(|(skill, &xp)| Ok((skill_id(skill)?, xp)))
                            .collect::<Result<Vec<_>, BlueprintError>>()?;
                        lesson = Some(Lesson(grants));
                    }
                    ComponentDef::Style(def) => {
                        let names = Names {
                            skills: &skills,
                            blueprint: &|name| ids.get(name).copied(),
                            blueprint_name: &|_| None,
                        };
                        style = Some(def.resolve(&names).map_err(|missing| match missing {
                            Missing::Blueprint(technique) => BlueprintError::UnknownTechnique {
                                owner: name.clone(),
                                technique,
                            },
                            Missing::Skill(skill) => BlueprintError::UnknownSkill {
                                owner: name.clone(),
                                skill,
                            },
                            Missing::SkillId(_) | Missing::BlueprintId(_) => {
                                BlueprintError::UnknownBlueprint(name.clone())
                            }
                        })?);
                    }
                    ComponentDef::Technique(def) => {
                        let names = Names {
                            skills: &skills,
                            blueprint: &|name| ids.get(name).copied(),
                            blueprint_name: &|_| None,
                        };
                        technique = Some(def.resolve(&names).map_err(|missing| match missing {
                            Missing::Skill(skill) => BlueprintError::UnknownSkill {
                                owner: name.clone(),
                                skill,
                            },
                            Missing::Blueprint(effect) => BlueprintError::UnknownEffect {
                                owner: name.clone(),
                                effect,
                            },
                            Missing::SkillId(_) | Missing::BlueprintId(_) => {
                                BlueprintError::UnknownBlueprint(name.clone())
                            }
                        })?);
                    }
                    ComponentDef::Teaches(names) => {
                        let ids = names.iter().map(id_of).collect::<Result<_, _>>()?;
                        teaches = Some(Teaches(ids));
                    }
                    other => components.push(other),
                }
            }
            let equipment = blueprint
                .equipment
                .iter()
                .flatten()
                .map(id_of)
                .collect::<Result<_, _>>()?;
            let spells = blueprint
                .spells
                .iter()
                .flatten()
                .map(id_of)
                .collect::<Result<_, _>>()?;
            let techniques = blueprint
                .techniques
                .iter()
                .flatten()
                .map(id_of)
                .collect::<Result<_, _>>()?;
            let followed = blueprint.style.iter().map(id_of).next().transpose()?;
            let inherits = raw.get(&name).and_then(|raw| raw.inherits.clone());
            resolved.push(ResolvedBlueprint {
                name,
                inherits,
                components,
                on_hit,
                summon,
                skills: learned,
                trains,
                style,
                lesson,
                equipment,
                equipped_on: Vec::new(),
                spells,
                technique,
                techniques,
                followed,
                teaches,
            });
        }
        check_equipment_cycles(&resolved)?;
        check_taught(&resolved)?;
        fit_equipment(&mut resolved)?;
        Ok(Self {
            resolved,
            ids,
            skills,
            tables: crate::content::Content::default(),
            tiles: Tiles::default(),
            reasons: crate::base::reasons::Reasons::default(),
            rarities: crate::rarity::Rarities::default(),
            means: crate::base::means_table::MeansTable::default(),
            damage_types: crate::damage_type::DamageTypeTable::default(),
        })
    }

    /// An auxiliary table its module put in (ADR 0042, superseding note):
    /// `None` when content has none, and the module reads its own empty value.
    pub fn table<T: std::any::Any + Send + Sync>(&self) -> Option<&T> {
        self.tables.get::<T>()
    }

    /// Puts `table` in, replacing any earlier one: the owning module's
    /// `check` (or a test helper) calls it once the table is checked.
    pub fn insert_table<T: std::any::Any + Send + Sync>(&mut self, table: T) {
        self.tables.insert(table);
    }

    /// A blueprint of `components` named `name`, appended unchecked (the last
    /// id): for tests whose things must come from a blueprint, as a craft's
    /// materials do, with parts of their own. A name already present is kept.
    #[cfg(any(test, feature = "testing"))]
    pub fn with_unchecked(self, name: &str, components: Vec<ComponentDef>) -> Self {
        self.with_unchecked_inheriting(name, components, None)
    }

    /// `with_unchecked` that inherits `inherits`: a working's child, which
    /// `craft::shaped` finds by its parent.
    #[cfg(any(test, feature = "testing"))]
    pub fn with_unchecked_inheriting(
        mut self,
        name: &str,
        components: Vec<ComponentDef>,
        inherits: Option<&str>,
    ) -> Self {
        if self.ids.contains_key(name) {
            return self;
        }
        let id = BlueprintId(u32::try_from(self.resolved.len()).unwrap_or(u32::MAX));
        self.ids.insert(name.to_string(), id);
        self.resolved.push(ResolvedBlueprint {
            name: name.to_string(),
            inherits: inherits.map(str::to_string),

            components,
            followed: None,
            on_hit: None,
            summon: None,
            skills: None,
            trains: None,
            style: None,
            lesson: None,
            equipment: Vec::new(),
            equipped_on: Vec::new(),
            spells: Vec::new(),
            technique: None,
            techniques: Vec::new(),
            teaches: None,
        });
        self
    }

    /// Takes the reasons a refusal can give (checked by `reason::read`).
    pub fn with_reasons(mut self, reasons: crate::base::reasons::Reasons) -> Self {
        self.reasons = reasons;
        self
    }

    pub fn with_rarities(mut self, rarities: crate::rarity::Rarities) -> Self {
        self.rarities = rarities;
        self
    }

    pub fn rarities(&self) -> &crate::rarity::Rarities {
        &self.rarities
    }

    pub fn reasons(&self) -> &crate::base::reasons::Reasons {
        &self.reasons
    }

    /// Checks that every blueprint a `Lays` names exists, so none fails
    /// during play.
    pub fn checked_lays(self) -> Result<Self, BlueprintError> {
        for blueprint in &self.resolved {
            for def in &blueprint.components {
                if let ComponentDef::Lays(Lays(name)) = def
                    && self.id(name).is_none()
                {
                    return Err(BlueprintError::UnknownBlueprint(name.clone()));
                }
            }
        }
        Ok(self)
    }

    /// Takes the means actions can have (checked by `means::read`), and
    /// checks that every means a blueprint's `Delivers` names is among them,
    /// so none fails during play.
    pub fn with_means(
        mut self,
        means: crate::base::means_table::MeansTable,
    ) -> Result<Self, BlueprintError> {
        for blueprint in &self.resolved {
            for def in &blueprint.components {
                if let ComponentDef::Delivers(delivers) = def
                    && let Some(name) = delivers.0.iter().find(|name| means.id(name).is_none())
                {
                    return Err(BlueprintError::BadMeans(format!(
                        "{:?} delivers by unknown means {name:?}",
                        blueprint.name
                    )));
                }
            }
        }
        self.means = means;
        Ok(self)
    }

    /// Replaces the means, unchecked: for tests of one content adds.
    #[cfg(any(test, feature = "testing"))]
    pub fn set_means(&mut self, means: crate::base::means_table::MeansTable) {
        self.means = means;
    }

    pub fn means(&self) -> &crate::base::means_table::MeansTable {
        &self.means
    }

    /// Takes the damage types content gives (checked by `damage_type::read`),
    /// and the skills striking with each trains, so no name fails in play.
    pub fn with_damage_types(
        mut self,
        table: crate::damage_type::DamageTypeTable,
    ) -> Result<Self, BlueprintError> {
        self.skills.train_by_damage(&table)?;
        self.damage_types = table;
        Ok(self)
    }

    pub fn damage_types(&self) -> &crate::damage_type::DamageTypeTable {
        &self.damage_types
    }

    /// The blueprint `name` inherits from.
    pub fn parent(&self, name: &str) -> Option<&str> {
        self.get(name)?.inherits.as_deref()
    }

    /// Every skill there is.
    pub fn skills(&self) -> &SkillBook {
        &self.skills
    }

    /// Every sprite a blueprint names must be in `tiles`.
    pub fn with_tiles(mut self, tiles: Tiles) -> Result<Self, BlueprintError> {
        for blueprint in &self.resolved {
            for component in &blueprint.components {
                if let ComponentDef::Appearance(Appearance {
                    sprite: Some(sprite),
                    ..
                }) = component
                    && tiles.id(sprite).is_none()
                {
                    return Err(BlueprintError::UnknownSprite {
                        owner: blueprint.name.clone(),
                        sprite: sprite.clone(),
                    });
                }
            }
        }
        self.tiles = tiles;
        Ok(self)
    }

    pub fn tiles(&self) -> &Tiles {
        &self.tiles
    }

    /// Every blueprint, in id (name) order.
    pub fn all(&self) -> impl Iterator<Item = (BlueprintId, &ResolvedBlueprint)> {
        (0..)
            .zip(&self.resolved)
            .map(|(id, blueprint)| (BlueprintId(id), blueprint))
    }

    pub fn id(&self, name: &str) -> Option<BlueprintId> {
        self.ids.get(name).copied()
    }

    pub fn by_id(&self, id: BlueprintId) -> Option<&ResolvedBlueprint> {
        self.resolved.get(id.0 as usize)
    }

    pub fn get(&self, name: &str) -> Option<&ResolvedBlueprint> {
        self.by_id(self.id(name)?)
    }

    /// Every blueprint with a `Worth`, in id order (docs/plans/prosperity.md).
    pub fn worths(&self) -> Vec<(BlueprintId, Worth)> {
        (0..)
            .zip(&self.resolved)
            .filter_map(|(id, blueprint)| {
                blueprint.components.iter().find_map(|def| match def {
                    ComponentDef::Worth(worth) => Some((BlueprintId(id), *worth)),
                    _ => None,
                })
            })
            .collect()
    }

    /// Every item that can be found lying about (an `Item`, not a
    /// `Keepsake`), in id (name) order so picking from it by index is
    /// deterministic. Materials are left out: they come from yields and a
    /// dungeon's named scatters only, so a phase's material stays in its
    /// phase (docs/plans/crafting.md). Holds likewise: a dungeon's `items` scatter them by
    /// name, so their find chance is the dungeon's (docs/plans/lineage-first.md).
    pub fn items(&self) -> Vec<BlueprintId> {
        (0..)
            .zip(&self.resolved)
            .filter(|(_, blueprint)| {
                blueprint.components.contains(&ComponentDef::Item)
                    && !blueprint.components.contains(&ComponentDef::Keepsake)
                    && !blueprint.components.contains(&ComponentDef::Hold)
                    && !blueprint
                        .components
                        .iter()
                        .any(|def| matches!(def, ComponentDef::Material(_)))
            })
            .map(|(id, _)| BlueprintId(id))
            .collect()
    }
}

/// Every skill a blueprint names exists. Reported against the blueprint
/// that wrote it, like `check_references`.
fn check_skills(raw: &BTreeMap<String, Blueprint>, book: &SkillBook) -> Result<(), BlueprintError> {
    for (owner, blueprint) in raw {
        let named = blueprint.components.iter().flat_map(|c| match c {
            ComponentDef::Skills(levels) => levels.keys().collect::<Vec<_>>(),
            ComponentDef::Trains(names) => names.iter().collect(),
            ComponentDef::Tempers(Tempers(names)) => names.iter().collect(),
            ComponentDef::Style(def) => def.names().collect(),
            ComponentDef::Technique(def) => def.names().collect(),
            ComponentDef::Lesson(grants) => grants.keys().collect(),
            _ => Vec::new(),
        });
        for skill in named {
            if book.id(skill).is_none() {
                return Err(BlueprintError::UnknownSkill {
                    owner: owner.clone(),
                    skill: skill.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Every `Eyes` written: `clear <= far <= fov::FAR`, dark no farther than
/// `FAR` either, as nothing past the player's line is ever seen.
fn check_eyes(raw: &BTreeMap<String, Blueprint>) -> Result<(), BlueprintError> {
    for (name, blueprint) in raw {
        for component in &blueprint.components {
            if let ComponentDef::Eyes(eyes) = component {
                let far = fov::FAR;
                let ok = (0..=far).contains(&eyes.dark)
                    && 0 <= eyes.clear
                    && eyes.clear <= eyes.far
                    && eyes.far <= far;
                if !ok {
                    return Err(BlueprintError::BadEyes(name.clone()));
                }
            }
        }
    }
    Ok(())
}

/// On-hit effects are applied with `ApplyEffect`, which needs a `Duration`
/// (possibly inherited, hence checked on `flat`). Reported against the
/// blueprint that wrote the entry, like `check_references`.
fn check_effect_durations(
    raw: &BTreeMap<String, Blueprint>,
    flat: &BTreeMap<String, Blueprint>,
) -> Result<(), BlueprintError> {
    for (owner, blueprint) in raw {
        let effects = blueprint
            .components
            .iter()
            .flat_map(|component| match component {
                ComponentDef::OnHit(entries) => entries.iter().map(|e| &e.effect).collect(),
                ComponentDef::Technique(def) => def.effects().collect(),
                ComponentDef::SpellRiders(SpellRiders(riders)) => riders
                    .iter()
                    .filter_map(|rider| match rider {
                        RiderDef::Effect(name) => Some(name),
                        RiderDef::Shove { .. } => None,
                    })
                    .collect(),
                _ => Vec::new(),
            });
        for effect in effects {
            let has_duration = flat.get(effect).is_some_and(|effect| {
                effect
                    .components
                    .iter()
                    .any(|c| matches!(c, ComponentDef::Duration(_)))
            });
            if !has_duration {
                return Err(BlueprintError::EffectWithoutDuration {
                    owner: owner.clone(),
                    effect: effect.clone(),
                });
            }
        }
    }
    Ok(())
}

/// What a manual teaches, a creature knows and a style invents must be
/// techniques; what is taught or invented must not be an ability.
fn check_taught(resolved: &[ResolvedBlueprint]) -> Result<(), BlueprintError> {
    for blueprint in resolved {
        let taught = blueprint.teaches.iter().flat_map(|teaches| &teaches.0);
        let invented = blueprint
            .style
            .iter()
            .flat_map(|style| style.invents.iter().map(|(_, id)| id));
        let learned: Vec<BlueprintId> = taught.chain(invented).copied().collect();
        for &id in learned.iter().chain(&blueprint.techniques) {
            let target = &resolved[id.0 as usize];
            if target.technique.is_none() {
                return Err(BlueprintError::UnknownTechnique {
                    owner: blueprint.name.clone(),
                    technique: target.name.clone(),
                });
            }
        }
        if let Some(id) = blueprint.followed
            && resolved[id.0 as usize].style.is_none()
        {
            return Err(BlueprintError::NotAStyle {
                owner: blueprint.name.clone(),
                item: resolved[id.0 as usize].name.clone(),
            });
        }
        let has_verb = blueprint
            .components
            .iter()
            .any(|c| matches!(c, ComponentDef::Verb(_)));
        if blueprint.technique.is_some() && !has_verb {
            return Err(BlueprintError::TechniqueWithoutVerb(blueprint.name.clone()));
        }
        if let Some(&id) = learned
            .iter()
            .find(|id| resolved[id.0 as usize].is_ability())
        {
            return Err(BlueprintError::AbilityHandedOut {
                by: format!("blueprint {:?}", blueprint.name),
                ability: resolved[id.0 as usize].name.clone(),
            });
        }
    }
    Ok(())
}

/// A school is claimed by one discipline per caster, so which one pays for
/// a cast never depends on handler order. Checked after flattening: a child
/// can add a discipline to an inherited one.
fn check_disciplines(flat: &BTreeMap<String, Blueprint>) -> Result<(), BlueprintError> {
    for (owner, blueprint) in flat {
        let mut schools = Vec::new();
        for component in &blueprint.components {
            let school = match component {
                ComponentDef::CooldownCasting(rule) => rule.school,
                ComponentDef::ManaCasting(rule) => rule.school,
                ComponentDef::HeatCasting(rule) => rule.school,
                ComponentDef::BloodCasting(rule) => rule.school,
                _ => continue,
            };
            if schools.contains(&school) {
                return Err(BlueprintError::SchoolClaimedTwice {
                    owner: owner.clone(),
                    school,
                });
            }
            schools.push(school);
        }
    }
    Ok(())
}

/// Checked after flattening, since a cycle can run through inherited
/// equipment lists.
/// Puts each blueprint's equipment on the first free body part that fits,
/// in list order, so spawning can never fail to place it.
fn fit_equipment(resolved: &mut [ResolvedBlueprint]) -> Result<(), BlueprintError> {
    for owner in 0..resolved.len() {
        let mut parts = Vec::with_capacity(resolved[owner].equipment.len());
        for &item in &resolved[owner].equipment {
            let item = &resolved[item.0 as usize];
            let part = item
                .equippable()
                .and_then(|kind| free_part(resolved[owner].body(), &parts, kind))
                .ok_or_else(|| BlueprintError::EquipmentDoesNotFit {
                    owner: resolved[owner].name.clone(),
                    item: item.name.clone(),
                })?;
            parts.push(part);
        }
        resolved[owner].equipped_on = parts;
    }
    Ok(())
}

fn check_equipment_cycles(resolved: &[ResolvedBlueprint]) -> Result<(), BlueprintError> {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        New,
        Open,
        Done,
    }

    fn visit(
        resolved: &[ResolvedBlueprint],
        id: usize,
        marks: &mut [Mark],
        path: &mut Vec<usize>,
    ) -> Result<(), BlueprintError> {
        match marks[id] {
            Mark::Done => return Ok(()),
            Mark::Open => {
                let start = path.iter().position(|&p| p == id).unwrap_or_default();
                let cycle = path[start..]
                    .iter()
                    .chain([&id])
                    .map(|&i| resolved[i].name.clone())
                    .collect();
                return Err(BlueprintError::EquipmentCycle(cycle));
            }
            Mark::New => {}
        }
        if path.len() >= crate::MAX_DEPTH {
            return Err(BlueprintError::TooDeep("equipment graph".to_owned()));
        }
        marks[id] = Mark::Open;
        path.push(id);
        let held = resolved[id].equipment.iter().chain(&resolved[id].spells);
        for item in held
            .chain(&resolved[id].techniques)
            .take(crate::MAX_ITERATIONS)
        {
            visit(resolved, item.0 as usize, marks, path)?;
        }
        path.pop();
        marks[id] = Mark::Done;
        Ok(())
    }

    let mut marks = vec![Mark::New; resolved.len()];
    for id in (0..resolved.len()).take(crate::MAX_ITERATIONS) {
        visit(resolved, id, &mut marks, &mut Vec::new())?;
    }
    Ok(())
}

/// Checks equipment and on-hit names as written, before flattening, so the
/// error names the blueprint that wrote the bad reference rather than a
/// child that inherited it. `resolve_one` checks `inherits`.
fn check_references(raw: &BTreeMap<String, Blueprint>) -> Result<(), BlueprintError> {
    for (owner, blueprint) in raw {
        if let Some(item) = blueprint
            .equipment()
            .iter()
            .find(|item| !raw.contains_key(*item))
        {
            return Err(BlueprintError::UnknownEquipment {
                owner: owner.clone(),
                item: item.clone(),
            });
        }
        if let Some(spell) = blueprint
            .spells
            .iter()
            .flatten()
            .find(|spell| !raw.contains_key(*spell))
        {
            return Err(BlueprintError::UnknownSpell {
                owner: owner.clone(),
                spell: spell.clone(),
            });
        }
        if let Some(technique) = blueprint
            .techniques
            .iter()
            .flatten()
            .find(|technique| !raw.contains_key(*technique))
        {
            return Err(BlueprintError::UnknownTechnique {
                owner: owner.clone(),
                technique: technique.clone(),
            });
        }
        let effects = blueprint
            .components
            .iter()
            .flat_map(|component| match component {
                ComponentDef::OnHit(entries) => entries.as_slice(),
                _ => &[],
            });
        for entry in effects {
            if !raw.contains_key(&entry.effect) {
                return Err(BlueprintError::UnknownEffect {
                    owner: owner.clone(),
                    effect: entry.effect.clone(),
                });
            }
        }
        let summons = blueprint
            .components
            .iter()
            .filter_map(|component| match component {
                ComponentDef::Summon(def) => Some(&def.blueprint),
                _ => None,
            });
        for summon in summons {
            if !raw.contains_key(summon) {
                return Err(BlueprintError::UnknownSummon {
                    owner: owner.clone(),
                    summon: summon.clone(),
                });
            }
        }
    }
    Ok(())
}

fn resolve_one(
    name: &str,
    raw: &BTreeMap<String, Blueprint>,
    resolved: &mut BTreeMap<String, Blueprint>,
    stack: &mut Vec<String>,
) -> Result<(), BlueprintError> {
    if resolved.contains_key(name) {
        return Ok(());
    }
    if let Some(start) = stack.iter().position(|n| n == name) {
        let mut cycle = stack[start..].to_vec();
        cycle.push(name.to_string());
        return Err(BlueprintError::InheritanceCycle(cycle));
    }
    if stack.len() >= crate::MAX_DEPTH {
        return Err(BlueprintError::TooDeep(format!("blueprint {name:?}")));
    }
    let blueprint = &raw[name];

    let mut flat = Blueprint::default();
    if let Some(parent) = &blueprint.inherits {
        if !raw.contains_key(parent) {
            return Err(BlueprintError::UnknownParent {
                child: name.to_string(),
                parent: parent.clone(),
            });
        }
        stack.push(name.to_string());
        resolve_one(parent, raw, resolved, stack)?;
        stack.pop();
        flat = resolved[parent].clone();
    }

    for component in &blueprint.components {
        match flat
            .components
            .iter_mut()
            .find(|existing| discriminant(*existing) == discriminant(component))
        {
            Some(slot) => *slot = component.clone(),
            None => flat.components.push(component.clone()),
        }
    }
    if blueprint.equipment.is_some() {
        flat.equipment = blueprint.equipment.clone();
    }
    if blueprint.spells.is_some() {
        flat.spells = blueprint.spells.clone();
    }
    if blueprint.techniques.is_some() {
        flat.techniques = blueprint.techniques.clone();
    }
    if blueprint.style.is_some() {
        flat.style = blueprint.style.clone();
    }

    resolved.insert(name.to_string(), flat);
    Ok(())
}
