//! Save games (ADR 0008): `GameState` to and from a RON string. File IO is
//! the frontend's job; this module only converts.
//!
//! Entities are written as lists of component values in a canonical order,
//! and every `Entity` reference as an index into that list, so a save never
//! depends on hecs ids. Blueprint references are written as names.

use std::collections::{BTreeMap, BTreeSet};

use hecs::{Component, Entity, EntityBuilder, EntityRef, World};
use ron::extensions::Extensions;
use ron::ser::PrettyConfig;
use serde::{Deserialize, Serialize};

use crate::base::blueprint::BlueprintId;
use crate::base::blueprints::{Blueprints, OnHitDef, SummonDef};
use crate::base::components::{
    Appearance, BlocksMovement, Dead, FlightLook, Melee, Name, Player, Spell, SpellDamage, Stats,
    Throwable,
};
use crate::base::components::{Natural, Pronoun};
use crate::base::damage_type::Armor;
use crate::base::entity::{
    Ability, Attuned, Blow, Called, Crumbles, Dash, Delivers, Descends, Giver, Hazard, Hold,
    Keepsake, Lasts, Lays, Lesson, Loose, Made, Material, Memoir, Note, Obscures, OffBalance,
    Offered, Origin, Performed, Quality, Recipes, Relic, Revealed, Reveals, Salvage, Shatters,
    Sighted, Stamina, Stashed, Steady, Stock, Studied, Teaches, Technique, TechniqueAi, Verb,
    Workable, Yields,
};
use crate::base::entity::{
    Ammo, Area, Attachments, Binding, Blast, Bleeding, Block, BloodCasting, Body, Chain,
    CooldownCasting, Deflect, Delay, Discovered, Duration, EffectTarget, Energy, Equippable,
    EquippedOn, Familiarity, Fizzle, Focus, Footwork, Found, Graze, Heat, HeatCasting, Hostile,
    Inventory, Item, Launcher, Learner, Light, Mana, ManaCasting, Morale, OnHit, OnHitEntry,
    Position, Proficiency, Projectile, Quarry, Quiver, Reaches, Recharging, Regeneration,
    RestBudget, Scroll, Skills, Spark, Sparks, SpawnSeq, Speed, SpellAi, SpellRiders, Spends,
    Strikes, Style, Summon, SummonLimit, Summoned, Tempers, Timed, Trains, Weapon,
};
use crate::base::entity::{
    Braced, Desperate, Doused, Dozing, Drawn, Draws, Eyes, Fleeing, Furniture, Glimpse, Hardiness,
    Held, Holds, Home, KeepsClear, Left, Loosed, Noted, Opportunist, Quiet, Rallies, Ripples,
    Roams, Route, Skirmish, Skittish, Sleeps, SprintAi, Sprinting, Steadied, Strode, Stumbles,
    TakesCover, Telegraph, Unwatched, WindUp, Wounds,
};
use crate::base::health::BaseHealth;
use crate::base::health::Health;
use crate::base::skill::SkillId;
use crate::base::skill_book::SkillBook;
use crate::base::state::GameState;
use crate::base::style_def::StyleDef;
use crate::base::technique::defs::{Missing, Names, TechniqueDef};
use crate::base::telling::record::{Bar, Deepest, Epitaph, Ledger};
use crate::base::time::{Tick, Timer, TimerKey, Timers};
use crate::base::worth::Worth;

/// Bumped on any change to the format. Older saves are refused, not migrated.
pub const SAVE_VERSION: u32 = 117;

#[derive(Debug)]
pub enum SaveError {
    /// Saving mid-turn would lose queued commands; save between player turns.
    CommandsPending(usize),
    /// The entity at this save index has a component the format doesn't
    /// know. Add it to one of the lists in `components!`.
    UnknownComponent(u32),
    /// This many entities have no `SpawnSeq`, so they have no place in the
    /// save order: they were created outside `GameState::spawn`.
    MissingSpawnSeq(usize),
    /// A reference to an entity that no longer exists, where one must.
    DanglingReference,
    UnknownBlueprintId(BlueprintId),
    UnknownSkillId(SkillId),
    Ron(ron::Error),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CommandsPending(n) => {
                write!(f, "cannot save mid-turn: {n} command(s) still queued")
            }
            Self::UnknownComponent(index) => {
                write!(
                    f,
                    "entity {index} has a component the save format doesn't know"
                )
            }
            Self::MissingSpawnSeq(n) => write!(
                f,
                "{n} entity(ies) have no SpawnSeq; entities must be created with GameState::spawn"
            ),
            Self::DanglingReference => write!(f, "an entity refers to one that no longer exists"),
            Self::UnknownBlueprintId(id) => write!(f, "no blueprint with id {id:?}"),
            Self::UnknownSkillId(id) => write!(f, "no skill with id {id:?}"),
            Self::Ron(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for SaveError {}

#[derive(Debug)]
pub enum LoadError {
    Parse(ron::error::SpannedError),
    Version {
        found: u32,
        expected: u32,
    },
    UnknownBlueprint(String),
    UnknownSkill(String),
    /// The save is in a dungeon the data no longer has.
    UnknownDungeon(String),
    BadEntityIndex(u32),
    BadGrid(&'static str),
    /// The entity at this save index has no `SpawnSeq` (ADR 0008).
    MissingSpawnSeq(u32),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(err) => write!(f, "malformed save: {err}"),
            Self::Version { found, expected } => write!(
                f,
                "save format version {found} is not supported (this build reads version {expected})"
            ),
            Self::UnknownBlueprint(name) => {
                write!(f, "save refers to unknown blueprint {name:?}")
            }
            Self::UnknownSkill(name) => write!(f, "save refers to unknown skill {name:?}"),
            Self::UnknownDungeon(name) => write!(f, "save is in unknown dungeon {name:?}"),
            Self::BadEntityIndex(index) => write!(f, "save refers to missing entity {index}"),
            Self::BadGrid(which) => write!(f, "save has a malformed {which} grid"),
            Self::MissingSpawnSeq(index) => write!(f, "saved entity {index} has no SpawnSeq"),
        }
    }
}

impl std::error::Error for LoadError {}

/// Read first and alone, so a save from another version fails with a
/// version error instead of whatever parse error its layout would cause.
#[derive(Deserialize)]
struct Header {
    version: u32,
}

/// The envelope `to_ron` writes: the format version (read first by `Header`),
/// the entity list, and the three pieces of state that name entities (the
/// player and the timers, by save index). The state itself derives its own
/// fields (see `GameState`): what it skips is saved here.
#[derive(Serialize)]
struct SaveRef<'a> {
    version: u32,
    entities: Vec<Vec<SavedComponent>>,
    player: u32,
    timers: SavedTimers,
    state: &'a GameState,
}

/// `SaveRef` for reading; its `version` was checked from the `Header` first.
#[derive(Deserialize)]
struct SaveOwned {
    entities: Vec<Vec<SavedComponent>>,
    player: u32,
    timers: SavedTimers,
    state: GameState,
}

/// A `Grid`'s serde: the width, height and cells every saved grid has had.
pub(crate) mod saved_grid {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::SavedGrid;
    use crate::map::Grid;

    pub fn serialize<T: Clone + Serialize, S: Serializer>(
        grid: &Grid<T>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        SavedGrid {
            width: grid.width,
            height: grid.height,
            cells: grid.cells().to_vec(),
        }
        .serialize(serializer)
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Grid<T>, D::Error> {
        let saved = SavedGrid::<T>::deserialize(deserializer)?;
        Grid::from_cells(saved.width, saved.height, saved.cells)
            .ok_or_else(|| serde::de::Error::custom("a grid's cells do not fill its size"))
    }
}

#[derive(Serialize, Deserialize)]
struct SavedGrid<T> {
    width: i32,
    height: i32,
    cells: Vec<T>,
}

#[derive(Serialize, Deserialize)]
struct SavedTimers {
    next_seq: u64,
    /// In firing order; `order` keeps same-tick order stable across reschedules.
    queue: Vec<SavedTimer>,
}

#[derive(Serialize, Deserialize)]
struct SavedTimer {
    at: Tick,
    order: SpawnSeq,
    timer: SavedTimerKind,
}

/// `None`: the timer's entity is already gone. Such a timer is a queued
/// no-op, kept so the queue (and the clock jumps it causes) is unchanged.
#[derive(Serialize, Deserialize)]
enum SavedTimerKind {
    ExpireEffect(Option<u32>),
    BleedTick(Option<u32>),
    Regenerate(Option<u32>),
    LastOut(Option<u32>),
}

/// The code that saves and loads every component of
/// `entity::with_components!`: `plain` and `state` as themselves, both marker
/// lists by name, `resolved` and `custom` through `save_custom`/`load_custom`.
macro_rules! saved_components {
    (
        plain: [$($(#[$_plain_doc:meta])* $plain:ident),* $(,)?],
        state: [$($state:ident),* $(,)?],
        markers: [$($(#[$_marker_doc:meta])* $marker:ident),* $(,)?],
        state_markers: [$($state_marker:ident),* $(,)?],
        resolved: [$($(#[$_resolved_doc:meta])* $resolved:ident($_def:ty)),* $(,)?],
        custom: [$($custom:ident),* $(,)?] $(,)?
    ) => {
        saved_components! {
            @kinds
            plain: [$($plain,)* $($state,)*],
            markers: [$($marker,)* $($state_marker,)*],
            custom: [$($resolved,)* $($custom,)*],
        }
    };
    (
        @kinds
        plain: [$($plain:ident,)*],
        markers: [$($marker:ident,)*],
        custom: [$($custom:ident,)*] $(,)?
    ) => {
        #[derive(Debug, Clone, Copy)]
        enum ComponentKind {
            $($plain,)*
            $($marker,)*
            $($custom,)*
        }

        impl ComponentKind {
            const ALL: &[ComponentKind] = &[
                $(Self::$plain,)*
                $(Self::$marker,)*
                $(Self::$custom,)*
            ];
        }

        /// A component as saved: plain values as-is, markers by name, the
        /// rest as `CustomSaved` (entity references as save indices,
        /// blueprints and skills as names).
        #[derive(Debug, Serialize, Deserialize)]
        enum SavedComponent {
            $($plain($plain),)*
            $($marker,)*
            Custom(CustomSaved),
        }

        fn save_component(
            kind: ComponentKind,
            entity: EntityRef<'_>,
            refer: &impl Fn(Entity) -> Result<u32, SaveError>,
            blueprints: &Blueprints,
        ) -> Result<Option<SavedComponent>, SaveError> {
            Ok(match kind {
                $(ComponentKind::$plain => entity
                    .get::<&$plain>()
                    .map(|component| SavedComponent::$plain((*component).clone())),)*
                $(ComponentKind::$marker => {
                    entity.has::<$marker>().then_some(SavedComponent::$marker)
                })*
                $(ComponentKind::$custom)|* => {
                    save_custom(kind, entity, refer, blueprints)?.map(SavedComponent::Custom)
                }
            })
        }

        fn load_component(
            component: SavedComponent,
            builder: &mut EntityBuilder,
            entity: &impl Fn(u32) -> Result<Entity, LoadError>,
            blueprints: &Blueprints,
        ) -> Result<(), LoadError> {
            match component {
                $(SavedComponent::$plain(c) => {
                    builder.add(c);
                })*
                $(SavedComponent::$marker => {
                    builder.add($marker);
                })*
                SavedComponent::Custom(c) => load_custom(c, builder, entity, blueprints)?,
            }
            Ok(())
        }
    };
}

crate::base::entity::with_components!(saved_components);

/// The components that can't be saved as themselves.
#[derive(Debug, Serialize, Deserialize)]
enum CustomSaved {
    Attachments(Vec<u32>),
    Inventory(Vec<u32>),
    EffectTarget(u32),
    Summoned(u32),
    Summon(SummonDef),
    Telegraph {
        technique: u32,
        tiles: Vec<(i32, i32)>,
    },
    OnHit(Vec<OnHitDef>),
    /// XP by skill name.
    Skills(Vec<(String, u32)>),
    Trains(Vec<String>),
    /// Uses by skill name and kind of thing.
    Familiarity(Vec<(String, String, u32)>),
    /// XP by skill name.
    Lesson(Vec<(String, u32)>),
    /// Skills by name.
    Style(StyleDef),
    /// Skills by name.
    Technique(TechniqueDef),
    /// Technique blueprints by name.
    Teaches(Vec<String>),
}

/// Every part `entity` carries, as the save would write it (entity references as 0): what a test
/// compares to see that a spawn's part set and values did not change.
#[cfg(test)]
pub(crate) fn parts_of(state: &GameState, entity: Entity) -> Vec<String> {
    let Ok(entity) = state.world.entity(entity) else {
        return Vec::new();
    };
    ComponentKind::ALL
        .iter()
        .filter_map(|&kind| {
            save_component(kind, entity, &|_| Ok(0), &state.blueprints)
                .ok()
                .flatten()
                .map(|saved| format!("{saved:?}"))
        })
        .collect()
}

/// Serializes `state`. Only valid between player turns, with the command
/// queue empty.
pub fn to_ron(state: &GameState) -> Result<String, SaveError> {
    // Damage types are saved by name, under the table the game was played with.
    crate::damage_type::scoped(state.blueprints.damage_types(), || write(state))
}

fn write(state: &GameState) -> Result<String, SaveError> {
    if !state.commands.is_empty() || !state.set_off.is_empty() {
        return Err(SaveError::CommandsPending(
            state.commands.len() + state.set_off.len(),
        ));
    }

    let order = save_order(&state.world)?;
    let index: BTreeMap<Entity, u32> = order.iter().copied().zip(0..).collect();
    let refer = |entity: Entity| index.get(&entity).copied();
    let must_refer = |entity: Entity| refer(entity).ok_or(SaveError::DanglingReference);

    let mut entities = Vec::with_capacity(order.len());
    for (i, &entity) in (0..).zip(&order) {
        let entity = state
            .world
            .entity(entity)
            .map_err(|_| SaveError::DanglingReference)?;
        let mut components = Vec::new();
        for &kind in ComponentKind::ALL {
            if let Some(component) = save_component(kind, entity, &must_refer, &state.blueprints)? {
                components.push(component);
            }
        }
        if components.len() != entity.len() {
            return Err(SaveError::UnknownComponent(i));
        }
        entities.push(components);
    }

    let queue = state
        .timers
        .queue
        .iter()
        .map(|(&TimerKey { at, order, .. }, &timer)| SavedTimer {
            at,
            order,
            timer: match timer {
                Timer::ExpireEffect(e) => SavedTimerKind::ExpireEffect(refer(e)),
                Timer::BleedTick(e) => SavedTimerKind::BleedTick(refer(e)),
                Timer::Regenerate(e) => SavedTimerKind::Regenerate(refer(e)),
                Timer::LastOut(e) => SavedTimerKind::LastOut(refer(e)),
            },
        })
        .collect();

    let save = SaveRef {
        version: SAVE_VERSION,
        entities,
        player: must_refer(state.player)?,
        timers: SavedTimers {
            next_seq: state.timers.next_seq,
            queue,
        },
        state,
    };
    let config = PrettyConfig::new().extensions(Extensions::UNWRAP_VARIANT_NEWTYPES);
    ron::ser::to_string_pretty(&save, config).map_err(SaveError::Ron)
}

/// The format version `text` was saved in, read without loading the rest,
/// or `None` if it is not a save.
pub fn version(text: &str) -> Option<u32> {
    header(text).ok().map(|header| header.version)
}

/// Parses only the text up to the first field's end: `to_ron` writes
/// `version` first. Letting serde skip the rest instead is quadratic in ron
/// 0.12 (each skipped number scans the remaining text for `..`), and cost
/// most of a load.
fn header(text: &str) -> Result<Header, ron::error::SpannedError> {
    match text.find(',') {
        Some(first) => ron::from_str(&format!("{})", &text[..first])),
        None => ron::from_str(text),
    }
}

/// `events` and `routing` are the assembly's, which a state cannot carry in a save.
pub(crate) fn read_raw(
    text: &str,
    blueprints: Blueprints,
    events: crate::base::event::EventRegistry,
    routing: crate::base::command::bracket::Routing,
) -> Result<GameState, LoadError> {
    let header = header(text).map_err(LoadError::Parse)?;
    if header.version != SAVE_VERSION {
        return Err(LoadError::Version {
            found: header.version,
            expected: SAVE_VERSION,
        });
    }
    let save: SaveOwned = ron::from_str(text).map_err(LoadError::Parse)?;

    let mut world = World::new();
    #[expect(
        clippy::disallowed_methods,
        reason = "restores saved entities, SpawnSeq included; nothing new is created"
    )]
    let handles: Vec<Entity> = save.entities.iter().map(|_| world.spawn(())).collect();
    let entity = |index: u32| {
        handles
            .get(index as usize)
            .copied()
            .ok_or(LoadError::BadEntityIndex(index))
    };

    for ((&handle, components), index) in handles.iter().zip(save.entities).zip(0..) {
        if !components
            .iter()
            .any(|component| matches!(component, SavedComponent::SpawnSeq(_)))
        {
            return Err(LoadError::MissingSpawnSeq(index));
        }
        let mut builder = EntityBuilder::new();
        for component in components {
            load_component(component, &mut builder, &entity, &blueprints)?;
        }
        // `handle` was spawned just above. The world is bare: no GameState yet to give through.
        #[expect(
            clippy::disallowed_methods,
            reason = "restores saved components onto the bare world before GameState exists"
        )]
        let _ = world.insert(handle, builder.build());
    }

    let timer_entity = |index: Option<u32>| match index {
        Some(index) => entity(index),
        None => Ok(Entity::DANGLING),
    };
    let mut queue = BTreeMap::new();
    for SavedTimer { at, order, timer } in save.timers.queue {
        let timer = match timer {
            SavedTimerKind::ExpireEffect(e) => Timer::ExpireEffect(timer_entity(e)?),

            SavedTimerKind::BleedTick(e) => Timer::BleedTick(timer_entity(e)?),
            SavedTimerKind::Regenerate(e) => Timer::Regenerate(timer_entity(e)?),
            SavedTimerKind::LastOut(e) => Timer::LastOut(timer_entity(e)?),
        };
        queue.insert(
            TimerKey {
                at,
                order,
                kind: timer.kind(),
            },
            timer,
        );
    }

    let mut state = save.state;
    if (state.memory.seen.width, state.memory.seen.height) != (state.map.width, state.map.height) {
        return Err(LoadError::BadGrid("seen"));
    }
    if (
        state.memory.remembered_items.width,
        state.memory.remembered_items.height,
    ) != (state.map.width, state.map.height)
    {
        return Err(LoadError::BadGrid("remembered_items"));
    }
    if (state.memory.visible.width, state.memory.visible.height)
        != (state.map.width, state.map.height)
    {
        return Err(LoadError::BadGrid("visible"));
    }
    state.world = world;
    state.player = entity(save.player)?;
    state.timers = Timers {
        queue,
        next_seq: save.timers.next_seq,
    };
    state.blueprints = blueprints;
    state.events = events;
    state.routing = routing;
    Ok(state)
}

/// Entities in `SpawnSeq` order, each followed depth-first by what it
/// carries, so the order depends only on game state, never on hecs ids or
/// archetype layout. Every entity must have a `SpawnSeq` (ADR 0008).
fn save_order(world: &World) -> Result<Vec<Entity>, SaveError> {
    let unsequenced = world
        .iter()
        .filter(|entity| !entity.has::<SpawnSeq>())
        .count();
    if unsequenced > 0 {
        return Err(SaveError::MissingSpawnSeq(unsequenced));
    }
    let mut sequenced: Vec<(SpawnSeq, Entity)> = world
        .query::<(Entity, &SpawnSeq)>()
        .iter()
        .map(|(entity, &seq)| (seq, entity))
        .collect();
    sequenced.sort();

    let mut order = Vec::new();
    let mut visited = BTreeSet::new();
    for (_, root) in sequenced {
        visit(world, root, &mut order, &mut visited);
    }
    Ok(order)
}

fn visit(world: &World, entity: Entity, order: &mut Vec<Entity>, visited: &mut BTreeSet<Entity>) {
    if !world.contains(entity) || !visited.insert(entity) {
        return;
    }
    order.push(entity);
    let mut carried = world
        .get::<&Attachments>(entity)
        .map(|attachments| attachments.0.clone())
        .unwrap_or_default();
    if let Ok(inventory) = world.get::<&Inventory>(entity) {
        carried.extend(inventory.0.iter().copied());
    }
    for item in carried {
        visit(world, item, order, visited);
    }
}

/// `save_component` for a `custom` component: entity references as save
/// indices, blueprint and skill ids as names.
fn save_custom(
    kind: ComponentKind,
    entity: EntityRef<'_>,
    refer: &impl Fn(Entity) -> Result<u32, SaveError>,
    blueprints: &Blueprints,
) -> Result<Option<CustomSaved>, SaveError> {
    fn copy<T: Component + Clone>(entity: EntityRef<'_>) -> Option<T> {
        entity.get::<&T>().map(|component| (*component).clone())
    }
    let missing = |missing| match missing {
        Missing::SkillId(id) => SaveError::UnknownSkillId(id),
        Missing::BlueprintId(id) => SaveError::UnknownBlueprintId(id),
        // Saving only looks ids up.
        Missing::Skill(_) | Missing::Blueprint(_) => SaveError::DanglingReference,
    };
    use CustomSaved as C;

    Ok(match kind {
        ComponentKind::Attachments => match copy::<Attachments>(entity) {
            Some(Attachments(items)) => Some(C::Attachments(
                items.into_iter().map(refer).collect::<Result<_, _>>()?,
            )),
            None => None,
        },
        ComponentKind::Inventory => match copy::<Inventory>(entity) {
            Some(Inventory(items)) => Some(C::Inventory(
                items.into_iter().map(refer).collect::<Result<_, _>>()?,
            )),
            None => None,
        },
        ComponentKind::EffectTarget => match copy::<EffectTarget>(entity) {
            Some(EffectTarget(target)) => Some(C::EffectTarget(refer(target)?)),
            None => None,
        },
        ComponentKind::Summoned => match copy::<Summoned>(entity) {
            Some(summoned) => Some(C::Summoned(refer(summoned.owner)?)),
            None => None,
        },
        ComponentKind::Summon => match copy::<Summon>(entity) {
            Some(summon) => {
                let blueprint = blueprints
                    .by_id(summon.blueprint)
                    .ok_or(SaveError::UnknownBlueprintId(summon.blueprint))?;
                Some(C::Summon(SummonDef {
                    blueprint: blueprint.name.clone(),
                    count: summon.count,
                    lifetime: summon.lifetime,
                }))
            }
            None => None,
        },
        ComponentKind::Telegraph => match copy::<Telegraph>(entity) {
            Some(Telegraph { technique, tiles }) => Some(C::Telegraph {
                technique: refer(technique)?,
                tiles,
            }),
            None => None,
        },
        ComponentKind::OnHit => match copy::<OnHit>(entity) {
            Some(OnHit(entries)) => Some(C::OnHit(
                entries
                    .into_iter()
                    .map(|entry| {
                        let blueprint = blueprints
                            .by_id(entry.effect)
                            .ok_or(SaveError::UnknownBlueprintId(entry.effect))?;
                        Ok(OnHitDef {
                            effect: blueprint.name.clone(),
                            chance_bp: entry.chance_bp,
                            on_graze: entry.on_graze,
                        })
                    })
                    .collect::<Result<_, SaveError>>()?,
            )),
            None => None,
        },
        ComponentKind::Skills => match copy::<Skills>(entity) {
            Some(Skills(entries)) => Some(C::Skills(
                entries
                    .into_iter()
                    .map(|(id, xp)| Ok((skill_name(blueprints.skills(), id)?, xp)))
                    .collect::<Result<_, SaveError>>()?,
            )),
            None => None,
        },
        ComponentKind::Trains => match copy::<Trains>(entity) {
            Some(Trains(ids)) => Some(C::Trains(
                ids.into_iter()
                    .map(|id| skill_name(blueprints.skills(), id))
                    .collect::<Result<_, SaveError>>()?,
            )),
            None => None,
        },
        ComponentKind::Familiarity => match copy::<Familiarity>(entity) {
            Some(Familiarity(entries)) => Some(C::Familiarity(
                entries
                    .into_iter()
                    .map(|(id, kind, uses)| Ok((skill_name(blueprints.skills(), id)?, kind, uses)))
                    .collect::<Result<_, SaveError>>()?,
            )),
            None => None,
        },
        ComponentKind::Lesson => match copy::<Lesson>(entity) {
            Some(Lesson(grants)) => Some(C::Lesson(
                grants
                    .into_iter()
                    .map(|(id, xp)| Ok((skill_name(blueprints.skills(), id)?, xp)))
                    .collect::<Result<_, SaveError>>()?,
            )),
            None => None,
        },
        ComponentKind::Style => match copy::<Style>(entity) {
            Some(style) => Some(C::Style(
                with_names(blueprints, |names| StyleDef::of(&style, names)).map_err(missing)?,
            )),
            None => None,
        },
        ComponentKind::Technique => match copy::<Technique>(entity) {
            Some(technique) => Some(C::Technique(
                with_names(blueprints, |names| TechniqueDef::of(&technique, names))
                    .map_err(missing)?,
            )),
            None => None,
        },
        ComponentKind::Teaches => match copy::<Teaches>(entity) {
            Some(Teaches(ids)) => Some(C::Teaches(
                ids.into_iter()
                    .map(|id| {
                        blueprints
                            .by_id(id)
                            .map(|bp| bp.name.clone())
                            .ok_or(SaveError::UnknownBlueprintId(id))
                    })
                    .collect::<Result<_, _>>()?,
            )),
            None => None,
        },
        // Plain components and markers are saved by `components!`.
        _ => None,
    })
}

/// `f` with a `Technique`'s names and ids looked up in `blueprints`.
fn with_names<T>(blueprints: &Blueprints, f: impl FnOnce(&Names<'_>) -> T) -> T {
    f(&Names {
        skills: blueprints.skills(),
        blueprint: &|name| blueprints.id(name),
        blueprint_name: &|id| blueprints.by_id(id).map(|bp| bp.name.clone()),
    })
}

fn skill_name(book: &SkillBook, id: SkillId) -> Result<String, SaveError> {
    book.get(id)
        .map(|def| def.name.clone())
        .ok_or(SaveError::UnknownSkillId(id))
}

fn skill_id(book: &SkillBook, name: String) -> Result<SkillId, LoadError> {
    book.id(&name).ok_or(LoadError::UnknownSkill(name))
}

/// `load_component` for a `CustomSaved`: indices back to entities, names
/// back to ids.
fn load_custom(
    component: CustomSaved,
    builder: &mut EntityBuilder,
    entity: &impl Fn(u32) -> Result<Entity, LoadError>,
    blueprints: &Blueprints,
) -> Result<(), LoadError> {
    let missing = |missing| match missing {
        Missing::Skill(name) => LoadError::UnknownSkill(name),
        Missing::Blueprint(name) => LoadError::UnknownBlueprint(name),
        Missing::SkillId(id) => LoadError::UnknownSkill(format!("{id:?}")),
        Missing::BlueprintId(id) => LoadError::UnknownBlueprint(format!("{id:?}")),
    };
    use CustomSaved as C;

    match component {
        C::Attachments(items) => builder.add(Attachments(
            items.into_iter().map(entity).collect::<Result<_, _>>()?,
        )),
        C::Inventory(items) => builder.add(Inventory(
            items.into_iter().map(entity).collect::<Result<_, _>>()?,
        )),
        C::EffectTarget(target) => builder.add(EffectTarget(entity(target)?)),
        C::Summoned(owner) => builder.add(Summoned {
            owner: entity(owner)?,
        }),
        C::Summon(def) => builder.add(Summon {
            blueprint: blueprints
                .id(&def.blueprint)
                .ok_or(LoadError::UnknownBlueprint(def.blueprint))?,
            count: def.count,
            lifetime: def.lifetime,
        }),
        C::Telegraph { technique, tiles } => builder.add(Telegraph {
            technique: entity(technique)?,
            tiles,
        }),
        C::OnHit(entries) => builder.add(OnHit(
            entries
                .into_iter()
                .map(|entry| {
                    let effect = blueprints
                        .id(&entry.effect)
                        .ok_or(LoadError::UnknownBlueprint(entry.effect))?;
                    Ok(OnHitEntry {
                        effect,
                        chance_bp: entry.chance_bp,
                        on_graze: entry.on_graze,
                    })
                })
                .collect::<Result<_, LoadError>>()?,
        )),
        // Sorted by id, which follows the skill file: it may have been
        // reordered since the save.
        C::Skills(entries) => {
            let mut learned = Skills::default();
            for (name, xp) in entries {
                learned.set(skill_id(blueprints.skills(), name)?, xp);
            }
            builder.add(learned)
        }
        C::Trains(names) => {
            let mut ids = names
                .into_iter()
                .map(|name| skill_id(blueprints.skills(), name))
                .collect::<Result<Vec<_>, _>>()?;
            ids.sort();
            builder.add(Trains(ids))
        }
        C::Familiarity(entries) => {
            let mut familiarity = entries
                .into_iter()
                .map(|(name, kind, uses)| Ok((skill_id(blueprints.skills(), name)?, kind, uses)))
                .collect::<Result<Vec<_>, LoadError>>()?;
            familiarity.sort();
            builder.add(Familiarity(familiarity))
        }
        C::Lesson(grants) => builder.add(Lesson(
            grants
                .into_iter()
                .map(|(name, xp)| Ok((skill_id(blueprints.skills(), name)?, xp)))
                .collect::<Result<_, LoadError>>()?,
        )),
        C::Style(def) => {
            builder.add(with_names(blueprints, |names| def.resolve(names)).map_err(missing)?)
        }
        C::Technique(def) => {
            builder.add(with_names(blueprints, |names| def.resolve(names)).map_err(missing)?)
        }
        C::Teaches(names) => builder.add(Teaches(
            names
                .into_iter()
                .map(|name| {
                    blueprints
                        .id(&name)
                        .ok_or(LoadError::UnknownBlueprint(name))
                })
                .collect::<Result<_, _>>()?,
        )),
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::command::Wait;

    use super::*;
    use crate::base::state::tests::{bare_state, test_blueprints};
    use crate::command::{Attack, Command};
    use crate::entity::{DamageTypeId, Stat};
    use crate::input::{Dir, PlayerAction};
    use crate::map::Grid;
    use crate::map::Tile;
    use crate::spawn::Spawn;
    use crate::testkit::thing;
    use crate::time::{Step, step, take_turn};
    use crate::verbs::{ApplyEffect, Die};

    fn data_blueprints() -> Blueprints {
        let dir = crate::testkit::data();
        crate::testkit::load(&dir).unwrap()
    }

    /// A new game on the caves' first floor: the shipped content without
    /// its camp, so there is something to fight and save.
    fn new_game(seed: u64) -> GameState {
        crate::start::new(seed, crate::base::camp::with_camp(data_blueprints(), None)).unwrap()
    }

    fn reload(state: &GameState, blueprints: Blueprints) -> GameState {
        crate::save::from_ron(&to_ron(state).unwrap(), blueprints).unwrap()
    }

    #[test]
    fn select_iterates_in_spawn_order_after_a_reload() {
        let state = new_game(7);
        let loaded = reload(
            &state,
            crate::base::camp::with_camp(data_blueprints(), None),
        );
        let order = |state: &GameState| -> Vec<(u64, hecs::Entity)> {
            state
                .select::<(&crate::entity::SpawnSeq, hecs::Entity)>()
                .iter()
                .map(|(seq, entity)| (seq.0, entity))
                .collect()
        };
        for state in [&state, &loaded] {
            let seqs: Vec<u64> = order(state).iter().map(|&(seq, _)| seq).collect();
            assert!(seqs.len() > 1);
            assert!(seqs.windows(2).all(|pair| pair[0] < pair[1]), "{seqs:?}");
        }
        let seqs =
            |state: &GameState| -> Vec<u64> { order(state).iter().map(|&(seq, _)| seq).collect() };
        assert_eq!(seqs(&state), seqs(&loaded));
    }

    #[test]
    fn vaults_survive_a_round_trip() {
        let mut state = new_game(1);
        state.vaults = vec![crate::vault::Placed {
            key: "Test".to_string(),
            footprint: vec![(3, 4), (4, 4)],
            things: vec![(
                (3, 4),
                crate::vault::Thing {
                    blueprint: Some("Bone".to_string()),
                    asleep: true,
                    ..Default::default()
                },
            )],
        }];
        let back = reload(
            &state,
            crate::base::camp::with_camp(data_blueprints(), None),
        );
        assert_eq!(back.vaults, state.vaults);
    }

    #[test]
    fn a_rope_tile_survives_a_round_trip() {
        let mut state = new_game(1);
        let at = *state
            .part::<crate::entity::Position>(state.player)
            .expect("the player has a position");
        state.map.set(at.x, at.y, crate::map::Tile::Rope);
        let loaded = reload(
            &state,
            crate::base::camp::with_camp(data_blueprints(), None),
        );
        assert_eq!(loaded.map, state.map);
    }

    fn goblin(state: &GameState) -> Option<Entity> {
        state
            .select::<(Entity, &Name)>()
            .iter()
            .find(|(_, name)| name.0 == "goblin")
            .map(|(entity, _)| entity)
    }

    fn goblins(state: &GameState) -> Vec<Position> {
        state
            .select::<(&Name, &Position)>()
            .without::<&Dead>()
            .iter()
            .filter(|(name, _)| name.0 == "goblin")
            .map(|(_, pos)| *pos)
            .collect()
    }

    /// Steps along a shortest path to the nearest goblin (attacking once
    /// adjacent), or waits. Decided from the state, so both runs issue the
    /// same inputs.
    fn scripted_turn(state: &mut GameState) {
        let toward = state
            .part::<Position>(state.player)
            .and_then(|from| first_step((from.x, from.y), state, &goblins(state)));
        let action = match toward {
            Some(dir) => PlayerAction::Move(dir),
            None => PlayerAction::Wait,
        };
        take_turn(state, action);
    }

    /// Breadth-first over walkable ground (doors too) from `from` until a
    /// goblin tile; the first step of that path.
    fn first_step(from: (i32, i32), state: &GameState, goblins: &[Position]) -> Option<Dir> {
        let map = &state.map;
        let mut first: Grid<Option<Dir>> = Grid::new(map.width, map.height, None);
        let mut queue = std::collections::VecDeque::new();
        for dir in Dir::ALL {
            let (dx, dy) = dir.delta();
            let next = (from.0 + dx, from.1 + dy);
            if Tile::is_way(map.get(next.0, next.1)) {
                first.set(next.0, next.1, Some(dir));
                queue.push_back(next);
            }
        }
        while let Some((x, y)) = queue.pop_front() {
            let dir = first.get(x, y).copied().flatten()?;
            if goblins.contains(&Position { x, y }) {
                return Some(dir);
            }
            for next_dir in Dir::ALL {
                let (dx, dy) = next_dir.delta();
                let next = (x + dx, y + dy);
                if next != from
                    && Tile::is_way(map.get(next.0, next.1))
                    && first.get(next.0, next.1) == Some(&None)
                {
                    first.set(next.0, next.1, Some(dir));
                    queue.push_back(next);
                }
            }
        }
        None
    }

    #[test]
    fn a_reloaded_game_continues_exactly_like_an_uninterrupted_one() {
        let (n, m) = (20, 130);
        let mut uninterrupted = new_game(42);
        for _ in 0..n + m {
            scripted_turn(&mut uninterrupted);
        }

        let mut first = new_game(42);
        for _ in 0..n {
            scripted_turn(&mut first);
        }
        let mut resumed = reload(&first, data_blueprints());
        for _ in 0..m {
            scripted_turn(&mut resumed);
        }

        assert!(
            uninterrupted.now > new_game(42).now && !uninterrupted.log.is_empty(),
            "the script acted"
        );
        assert_eq!(to_ron(&resumed).unwrap(), to_ron(&uninterrupted).unwrap());
        assert_eq!(resumed.log, uninterrupted.log);
        assert_eq!(resumed.now, uninterrupted.now);
    }

    #[test]
    fn saving_a_loaded_game_reproduces_the_save() {
        let mut state = new_game(7);
        for _ in 0..3 {
            scripted_turn(&mut state);
        }
        let saved = to_ron(&state).unwrap();
        let loaded = crate::save::from_ron(&saved, data_blueprints()).unwrap();
        assert_eq!(to_ron(&loaded).unwrap(), saved);
        assert_eq!(loaded.memory.visible, state.memory.visible);
    }

    /// Steps the scheduler until no bleed is left; returns that tick.
    fn bleed_expiry(state: &mut GameState) -> Tick {
        while state.select::<&Bleeding>().iter().count() > 0 {
            if matches!(step(state), Step::PlayerReady) {
                take_turn(state, PlayerAction::Wait);
            }
        }
        state.now
    }

    #[test]
    fn the_rest_budget_and_the_pending_tick_survive_a_round_trip() {
        let mut state = new_game(4);
        // Loading looks around; so must the game it is compared with.
        state.run(crate::base::command::Command::UpdateFov);
        let player = state.player;
        state.give(player, RestBudget { left: 7 });
        let loaded = reload(
            &state,
            crate::base::camp::with_camp(data_blueprints(), None),
        );
        let budget = *loaded.part::<RestBudget>(loaded.player).unwrap();
        assert_eq!(budget, RestBudget { left: 7 });
        assert!(
            loaded
                .timers
                .queue
                .values()
                .any(|&timer| timer == Timer::Regenerate(loaded.player))
        );
        assert_eq!(to_ron(&loaded).unwrap(), to_ron(&state).unwrap());
    }

    #[test]
    fn a_salvage_with_no_recipe_survives_a_round_trip() {
        let mut state = bare_state();
        thing("page")
            .item()
            .at(1, 1)
            .with(crate::entity::Salvage {
                recipe: None,
                returns: vec!["page".into()],
            })
            .make(&mut state);
        take_turn(&mut state, PlayerAction::PickUp);
        let loaded = reload(&state, test_blueprints());
        assert_eq!(to_ron(&loaded).unwrap(), to_ron(&state).unwrap());
        let kept = loaded
            .select::<&crate::entity::Salvage>()
            .iter()
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].recipe, None);
    }

    #[test]
    fn a_carried_inventory_survives_a_round_trip() {
        let mut state = bare_state();
        for name in ["first", "second"] {
            thing(name).item().at(1, 1).make(&mut state);
        }
        take_turn(&mut state, PlayerAction::PickUp);
        let names = |state: &GameState| -> Vec<String> {
            crate::view::inventory_view(state)
                .into_iter()
                .map(|item| item.name)
                .collect()
        };
        assert_eq!(names(&state), ["first", "second"]);

        state.explore_items = crate::explore::ExploreItems::PickUp;
        let loaded = reload(&state, test_blueprints());
        assert_eq!(names(&loaded), ["first", "second"]);
        assert_eq!(loaded.explore_items, crate::explore::ExploreItems::PickUp);
        assert_eq!(to_ron(&loaded).unwrap(), to_ron(&state).unwrap());
    }

    #[test]
    fn a_quiver_its_arrows_and_a_nocked_arrow_survive_a_round_trip() {
        use crate::entity::{Ammo, AmmoKind, Launcher, Projectile, Quiver};
        let mut state = bare_state();
        let arrow = || {
            thing("arrow").item().ammo(AmmoKind::Arrow).projectile(
                1,
                3,
                &[DamageTypeId::PIERCING],
                2500,
            )
        };
        let bow = thing("bow")
            .item()
            .launcher(8, AmmoKind::Arrow, Stat::Agility)
            .equipped_on(state.player, 3)
            .make(&mut state);
        let quiver = thing("quiver")
            .item()
            .quiver(AmmoKind::Arrow, 10)
            .equipped_on(state.player, 2)
            .make(&mut state);
        for _ in 0..2 {
            let loaded = arrow().make(&mut state);
            state.stow(quiver, loaded);
        }
        let nocked = arrow().make(&mut state);
        state.stow(bow, nocked);

        let loaded = reload(&state, test_blueprints());
        let worn = crate::equipment::equipped(loaded.reads(), loaded.player);
        let find = |has: fn(crate::base::state::EntityView<'_>) -> bool| {
            worn.iter()
                .map(|&(item, _)| item)
                .find(|&item| loaded.entity(item).is_some_and(has))
        };
        let bow = find(|e| e.has::<Launcher>()).unwrap();
        let quiver = find(|e| e.has::<Quiver>()).unwrap();
        assert_eq!(crate::holding::carried(loaded.reads(), quiver).len(), 2);
        let nocked = crate::holding::carried(loaded.reads(), bow);
        assert_eq!(nocked.len(), 1);
        assert!(loaded.part::<Ammo>(nocked[0]).is_some());
        assert_eq!(loaded.part::<Projectile>(nocked[0]).unwrap().break_bp, 2500);
        assert_eq!(to_ron(&loaded).unwrap(), to_ron(&state).unwrap());
    }

    #[test]
    fn a_recharging_technique_survives_a_round_trip() {
        let mut state = bare_state();
        let player = state.player;
        let book = state.blueprints.skills();
        let technique = Technique {
            domain: crate::skill::Domain::Martial,
            reach: 2,
            recharge: 500,
            stamina: 1,
            requires: vec![
                crate::entity::Need::Wielding(vec![book.id("Pierce").unwrap()]),
                crate::entity::Need::Skill(book.id("Dagger").unwrap(), 3),
                crate::entity::Need::Part(crate::entity::PartKind::Feet),
            ],
            riders: vec![
                crate::entity::Rider::Shove { tiles: 2 },
                crate::entity::Rider::Effect(state.blueprints.id("Bleeding").unwrap()),
            ],
            uses: Some(vec![book.id("Unarmed").unwrap()]),
            bonuses: vec![crate::entity::StyleBonus {
                style: book.id("Dagger").unwrap(),
                from_level: 5,
                accuracy: 1,
                damage_pct: 10,
                recharge_pct: -40,
                stamina_pct: -50,
                riders: vec![crate::entity::Rider::Shove { tiles: 1 }],
            }],
            combo: Some(crate::entity::Combo {
                group: "tri-sword".to_string(),
                step: 2,
                accuracy: 1,
                damage_pct: 15,
                riders: Vec::new(),
                xp_pct: 50,
            }),
        };
        let lunge = thing("lunge")
            .with(technique.clone())
            .with(Dash {
                tiles: 1,
                away: false,
            })
            .with(Loose {
                accuracy: 1,
                damage_pct: 10,
            })
            .with(Blow {
                accuracy: 2,
                damage_pct: 25,
                unarmed: true,
                mastery: 4,
            })
            .attached_to(player)
            .make(&mut state);
        state.give(
            player,
            Stamina(crate::entity::Pool {
                value: 4,
                max: 10,
                as_of: Tick::default(),
                regen_ticks: 300,
                growth: Vec::new(),
            }),
        );
        crate::spell::recharge(&mut state, lunge, 500);
        state.give(
            player,
            Performed {
                group: "tri-sword".to_string(),
                step: 1,
                chain: 1,
            },
        );
        let goblin = thing("goblin").at(3, 1).health(5).make(&mut state);
        thing("reeling")
            .with(OffBalance { bonus_pct: 25 })
            .with(crate::entity::Timed {
                start: Tick::default(),
                duration: 300,
            })
            .attached_to(goblin)
            .make(&mut state);

        let loaded = reload(&state, test_blueprints());
        let known = crate::technique::known(loaded.reads(), loaded.player);
        assert_eq!(known.len(), 1);
        assert_eq!(*loaded.part::<Technique>(known[0]).unwrap(), technique);
        assert!(
            loaded
                .part::<Recharging>(known[0])
                .unwrap()
                .0
                .is_active(loaded.now)
        );
        assert_eq!(to_ron(&loaded).unwrap(), to_ron(&state).unwrap());
    }

    #[test]
    fn a_known_and_a_followed_style_survive_a_round_trip() {
        let mut state = bare_state();
        let player = state.player;
        let book = state.blueprints.skills();
        let style = Style {
            domains: vec![crate::skill::Domain::Martial],
            skill: book.id("Dagger").unwrap(),
            follows: vec![book.id("Melee").unwrap()],
            wielding: vec![book.id("Dagger").unwrap()],
            principles: vec![crate::entity::Principle {
                from_level: 5,
                does: crate::entity::Does::Riposte,
            }],
            invents: vec![(3, state.blueprints.id("Bleeding").unwrap())],
            thrives: vec![("Embers".into(), 50)],
        };
        thing("knifework")
            .with(style.clone())
            .carried_by(player)
            .make(&mut state);
        thing("fencing")
            .with(style.clone())
            .attached_to(player)
            .make(&mut state);

        let loaded = reload(&state, test_blueprints());
        let known = crate::style::known(loaded.reads(), loaded.player);
        assert_eq!(known.len(), 2);
        for thing in known {
            assert_eq!(*loaded.part::<Style>(thing).unwrap(), style);
        }
        assert_eq!(
            crate::style::followed(loaded.reads(), loaded.player).len(),
            1
        );
        assert_eq!(to_ron(&loaded).unwrap(), to_ron(&state).unwrap());
    }

    #[test]
    fn a_lesson_and_what_was_studied_survive_a_round_trip() {
        let mut state = bare_state();
        let player = state.player;
        let dagger = state.blueprints.skills().id("Dagger").unwrap();
        thing("manual")
            .item()
            .with(Lesson(vec![(dagger, 150)]))
            .carried_by(player)
            .make(&mut state);
        state.give(player, Studied(vec!["primer".into()]));
        state.give(player, Sighted(vec!["goblin".into()]));
        state.give(player, Attuned(vec!["firebolt".into()]));

        let loaded = reload(&state, test_blueprints());
        let manual = crate::holding::carried(loaded.reads(), loaded.player)[0];
        assert_eq!(
            *loaded.part::<Lesson>(manual).unwrap(),
            Lesson(vec![(dagger, 150)])
        );
        assert_eq!(
            *loaded.part::<Studied>(loaded.player).unwrap(),
            Studied(vec!["primer".into()])
        );
        assert_eq!(
            *loaded.part::<Sighted>(loaded.player).unwrap(),
            Sighted(vec!["goblin".into()])
        );
        assert_eq!(
            *loaded.part::<Attuned>(loaded.player).unwrap(),
            Attuned(vec!["firebolt".into()])
        );
    }

    #[test]
    fn discoveries_and_proficiencies_survive_a_round_trip() {
        let mut state = bare_state();
        let player = state.player;
        state.give(player, Discovered(vec!["Footwork".into()]));
        thing("footwork")
            .with(Proficiency)
            .with(Footwork { perfect_bp: 500 })
            .attached_to(player)
            .make(&mut state);

        let loaded = reload(&state, test_blueprints());
        let player = loaded.player;
        assert_eq!(
            *loaded.part::<Discovered>(player).unwrap(),
            Discovered(vec!["Footwork".into()])
        );
        let footwork = crate::holding::attached(loaded.reads(), player)[0];
        assert!(loaded.part::<Proficiency>(footwork).is_some());
        assert_eq!(
            *loaded.part::<Footwork>(footwork).unwrap(),
            Footwork { perfect_bp: 500 }
        );
    }

    #[test]
    fn graze_and_deflect_chances_survive_a_round_trip() {
        let mut state = bare_state();
        let player = state.player;
        thing("rapier")
            .weapon(1, 6, Stat::Agility)
            .with(Graze(4_000))
            .equipped_on(player, 2)
            .make(&mut state);
        thing("buckler")
            .with(Deflect(2_000))
            .equipped_on(player, 3)
            .make(&mut state);

        let loaded = reload(&state, test_blueprints());
        let worn = crate::equipment::equipped(loaded.reads(), loaded.player);
        let has = |part| worn.iter().find(|&&(_, on)| on == part).unwrap().0;
        assert_eq!(*loaded.part::<Graze>(has(2)).unwrap(), Graze(4_000));
        assert_eq!(*loaded.part::<Deflect>(has(3)).unwrap(), Deflect(2_000));
    }

    #[test]
    fn skills_familiarity_and_what_a_weapon_trains_survive_a_round_trip() {
        let mut state = bare_state();
        let player = state.player;
        let book = state.blueprints.skills();
        let (melee, dagger) = (book.id("Melee").unwrap(), book.id("Dagger").unwrap());
        state.give(player, Learner);
        let goblin = thing("goblin")
            .health(50)
            .hostile()
            .at(2, 1)
            .make(&mut state);
        thing("knife")
            .weapon(1, 3, Stat::Agility)
            .with(Trains(vec![dagger]))
            .equipped_on(player, 2)
            .make(&mut state);
        state.run(
            Attack {
                attacker: player,
                target: goblin,
            }
            .into(),
        );
        let skills = (*state.part::<Skills>(player).unwrap()).clone();
        let familiarity = (*state.part::<Familiarity>(player).unwrap()).clone();
        assert!(skills.xp(melee) > 0 && skills.xp(dagger) > 0);

        let loaded = reload(&state, test_blueprints());
        let player = loaded.player;
        assert!(loaded.part::<Learner>(player).is_some());
        assert_eq!(*loaded.part::<Skills>(player).unwrap(), skills);
        assert_eq!(*loaded.part::<Familiarity>(player).unwrap(), familiarity);
        let (knife, _) = crate::equipment::equipped(loaded.reads(), player)[0];
        assert_eq!(*loaded.part::<Trains>(knife).unwrap(), Trains(vec![dagger]));
        assert_eq!(to_ron(&loaded).unwrap(), to_ron(&state).unwrap());
    }

    #[test]
    fn a_patch_of_caltrops_survives_a_round_trip() {
        let mut state = bare_state();
        let hazard = crate::entity::Hazard {
            min: 1,
            max: 3,
            types: crate::damage_type::DamageTypes::of(&[DamageTypeId::PIERCING]),
            opens: true,
        };
        thing("caltrops").with(hazard).at(3, 1).make(&mut state);

        let loaded = reload(&state, test_blueprints());
        let found: Vec<crate::entity::Hazard> = loaded
            .select::<&crate::entity::Hazard>()
            .iter()
            .copied()
            .collect();
        assert_eq!(found, [hazard]);
    }

    #[test]
    fn a_throwable_item_and_its_damage_kinds_survive_a_round_trip() {
        let mut state = bare_state();
        let dagger = thing("dagger")
            .item()
            .throwable(
                6,
                (1, 2),
                Stat::Agility,
                &[DamageTypeId::SLASHING, DamageTypeId::PIERCING],
            )
            .carried_by(state.player)
            .make(&mut state);
        let before = *state.part::<Throwable>(dagger).unwrap();

        let loaded = reload(&state, test_blueprints());
        let carried = crate::holding::carried(loaded.reads(), loaded.player);
        assert_eq!(*loaded.part::<Throwable>(carried[0]).unwrap(), before);
    }

    #[test]
    fn a_recharging_spell_and_its_discipline_survive_a_round_trip() {
        let mut state = bare_state();
        let player = state.player;
        state.give(
            player,
            CooldownCasting {
                school: crate::entity::School::Pyromancy,
                ticks_per_power: 300,
                stat: crate::entity::Stat::Willpower,
            },
        );
        let spell = thing("firebolt")
            .spell(crate::entity::School::Pyromancy, 6, 2)
            .spell_damage(3, 3)
            .attached_to(player)
            .make(&mut state);
        crate::spell::recharge(&mut state, spell, 600);

        let loaded = reload(&state, test_blueprints());
        let known = crate::view::known_spells(&loaded);
        assert_eq!(known.len(), 1);
        let recharging = *loaded.part::<Recharging>(known[0]).unwrap();
        assert_eq!(recharging.0.duration, 600);
        assert_eq!(
            crate::spell::check_cast(&loaded, loaded.player, known[0], (3, 1)),
            Err("Your firebolt is not ready.".to_string())
        );
    }

    #[test]
    fn a_summon_its_binding_and_the_spell_that_called_it_survive_a_round_trip() {
        let mut state = bare_state();
        let player = state.player;
        let wolf_id = state.blueprints.id("SpiritWolf").unwrap();
        let summon = Summon {
            blueprint: wolf_id,
            count: 1,
            lifetime: 3000,
        };
        thing("summon wolf")
            .spell(crate::entity::School::Arcane, 5, 3)
            .with(summon)
            .attached_to(player)
            .make(&mut state);

        state.give(player, SummonLimit { max: 2 });

        let wolf = thing("spirit wolf")
            .at(2, 1)
            .health(8)
            .summoned_by(player)
            .make(&mut state);
        crate::effect::bind(&mut state, wolf, 3000);

        let loaded = reload(&state, test_blueprints());
        let spell = crate::view::known_spells(&loaded)[0];
        let summon_after = *loaded.part::<Summon>(spell).unwrap();
        assert_eq!(
            summon_after.blueprint,
            loaded.blueprints.id("SpiritWolf").unwrap()
        );
        assert_eq!((summon_after.count, summon_after.lifetime), (1, 3000));
        let (wolf, summoned) = loaded
            .select::<(Entity, &Summoned)>()
            .iter()
            .map(|(entity, summoned)| (entity, *summoned))
            .next()
            .unwrap();
        assert_eq!(summoned.owner, loaded.player);
        let bound = crate::holding::attached(loaded.reads(), wolf)
            .into_iter()
            .any(|effect| {
                loaded
                    .entity(effect)
                    .is_some_and(|e| e.satisfies::<(&Binding, &Timed)>())
            });
        assert!(bound);
        assert_eq!(loaded.part::<SummonLimit>(loaded.player).unwrap().max, 2);
    }

    #[test]
    fn a_spells_area_survives_a_round_trip() {
        let mut state = bare_state();
        let player = state.player;
        let spell = thing("fireball")
            .spell(crate::entity::School::Pyromancy, 6, 4)
            .spell_damage(3, 6)
            .area(
                crate::entity::Shape::Burst { radius: 1 },
                crate::entity::Hits::All,
                1,
            )
            .attached_to(player)
            .make(&mut state);
        let before = *state.part::<Area>(spell).unwrap();

        let loaded = reload(&state, test_blueprints());
        let known = crate::view::known_spells(&loaded);
        assert_eq!(*loaded.part::<Area>(known[0]).unwrap(), before);
    }

    #[test]
    fn a_part_spent_mana_pool_and_its_discipline_survive_a_round_trip() {
        let mut state = bare_state();
        let player = state.player;
        let rule = ManaCasting {
            school: crate::entity::School::Arcane,
            mana_per_power: 3,
            stat: crate::entity::Stat::Intelligence,
        };
        let pool = Mana(crate::entity::Pool {
            value: 10,
            max: 10,
            as_of: Tick::default(),
            regen_ticks: 200,
            growth: vec![crate::entity::PoolGrowth {
                stat: crate::entity::Stat::Willpower,
                max: 1,
                regen_bp: 2_000,
            }],
        });
        state.give_all(player, (rule, pool));
        state.now = state.now.after(1_000);
        crate::spell::spend_mana(&mut state, player, 4);
        state.now = state.now.after(250);

        let loaded = reload(&state, test_blueprints());
        let (mana, rates) = crate::spell::pool(loaded.reads(), loaded.player).unwrap();
        assert_eq!(*loaded.part::<ManaCasting>(loaded.player).unwrap(), rule);
        assert_eq!(mana, state.part::<Mana>(player).unwrap().0);
        assert_eq!(mana.growth.len(), 1);
        assert_eq!(mana.current(rates, loaded.now), 7);
    }

    #[test]
    fn heat_and_its_discipline_survive_a_round_trip() {
        let mut state = bare_state();
        let player = state.player;
        let rule = crate::entity::HeatCasting {
            school: crate::entity::School::Pyromancy,
            heat_per_power: 4,
            stat: crate::entity::Stat::Willpower,
        };
        let heat = crate::entity::Heat {
            value: 9,
            as_of: Tick::default(),
            decay_ticks: 100,
            limit: 12,
        };
        state.give_all(player, (rule, heat));
        state.now = state.now.after(250);

        let loaded = reload(&state, test_blueprints());
        assert_eq!(
            *loaded
                .part::<crate::entity::HeatCasting>(loaded.player)
                .unwrap(),
            rule
        );
        let read = *loaded.part::<crate::entity::Heat>(loaded.player).unwrap();
        assert_eq!(read, heat);
        assert_eq!(read.current(loaded.now), 7);
    }

    #[test]
    fn found_and_unfound_floor_items_survive_a_round_trip() {
        let mut state = bare_state();
        thing("found").item().found().at(4, 4).make(&mut state);
        thing("unfound").item().at(5, 4).make(&mut state);
        state.map.set(6, 4, Tile::StairsDown);

        let loaded = reload(&state, test_blueprints());
        let found: Vec<(String, bool)> = loaded
            .select::<(&Name, &Item, Option<&Found>)>()
            .iter()
            .map(|(name, _, found)| (name.0.clone(), found.is_some()))
            .collect();
        assert_eq!(
            found,
            [("found".to_string(), true), ("unfound".to_string(), false)]
        );
        assert_eq!(loaded.map.get(6, 4), Some(&Tile::StairsDown));
    }

    #[test]
    fn an_equipped_bleeding_goblin_survives_a_round_trip() {
        let mut state = bare_state();
        let goblin_entity = state.spawn(Spawn::blueprint("Goblin").at(12, 10)).unwrap();
        let blueprint = state.blueprints.id("Bleeding").unwrap();
        state.run(
            ApplyEffect {
                target: goblin_entity,
                blueprint,
                giver: None,
            }
            .into(),
        );
        take_turn(&mut state, PlayerAction::Wait);

        let mut resumed = reload(&state, test_blueprints());

        let goblin_entity = goblin(&resumed).unwrap();
        let carried = crate::holding::attached(resumed.reads(), goblin_entity);
        assert_eq!(carried.len(), 2);
        assert!(resumed.part::<Armor>(carried[0]).is_some());
        let bleed = carried[1];
        assert!(
            resumed
                .entity(bleed)
                .is_some_and(|e| e.satisfies::<(&Bleeding, &Timed)>())
        );
        assert_eq!(
            resumed.part::<EffectTarget>(bleed).unwrap().0,
            goblin_entity
        );

        assert_eq!(bleed_expiry(&mut resumed), bleed_expiry(&mut state));
        assert_eq!(resumed.log, state.log);
    }

    #[test]
    fn a_save_from_another_version_is_refused() {
        let saved = to_ron(&bare_state()).unwrap();
        let other = saved.replacen(
            &format!("version: {SAVE_VERSION},"),
            &format!("version: {},", SAVE_VERSION + 1),
            1,
        );
        assert_ne!(other, saved);
        let err = crate::save::from_ron(&other, test_blueprints())
            .err()
            .unwrap();
        assert!(
            matches!(err, LoadError::Version { found, expected: SAVE_VERSION } if found == SAVE_VERSION + 1),
            "{err}"
        );

        let different_layout = "(version: 0, whatever: [1, 2])";
        let err = crate::save::from_ron(different_layout, test_blueprints())
            .err()
            .unwrap();
        assert!(matches!(err, LoadError::Version { found: 0, .. }), "{err}");
        assert_eq!(
            err.to_string(),
            format!(
                "save format version 0 is not supported (this build reads version {SAVE_VERSION})"
            )
        );
    }

    #[test]
    fn a_save_naming_an_unknown_blueprint_is_refused() {
        let saved = to_ron(&new_game(1)).unwrap();
        assert!(
            saved.contains("\"Bleeding\""),
            "the goblin's knife is saved"
        );
        let broken = saved.replace("\"Bleeding\"", "\"Nope\"");
        let err = crate::save::from_ron(&broken, data_blueprints())
            .err()
            .unwrap();
        assert!(matches!(&err, LoadError::UnknownBlueprint(name) if name == "Nope"));
        assert_eq!(err.to_string(), "save refers to unknown blueprint \"Nope\"");
    }

    #[test]
    fn saving_mid_turn_is_refused() {
        let mut state = bare_state();
        state.commands.push_back(Command::from(Wait {
            actor: state.player,
        }));
        assert!(matches!(to_ron(&state), Err(SaveError::CommandsPending(1))));
    }

    #[test]
    fn an_entity_without_a_spawn_seq_fails_the_save() {
        let mut state = bare_state();
        let rock = thing("rock").make(&mut state);
        // Stands in for an entity created outside `GameState::spawn`.
        state.take::<SpawnSeq>(rock).unwrap();
        let err = to_ron(&state).err().unwrap();
        assert!(matches!(err, SaveError::MissingSpawnSeq(1)));
        assert_eq!(
            err.to_string(),
            "1 entity(ies) have no SpawnSeq; entities must be created with GameState::spawn"
        );
    }

    #[test]
    fn spawned_equipment_gets_a_spawn_seq_after_its_owner() {
        let mut state = bare_state();
        let goblin = state.spawn(Spawn::blueprint("Goblin")).unwrap();
        let armor = state.part::<Attachments>(goblin).unwrap().0[0];
        let seq = |entity| *state.part::<SpawnSeq>(entity).unwrap();
        assert_eq!(seq(armor), SpawnSeq(seq(goblin).0 + 1));
    }

    #[test]
    fn a_save_with_an_entity_missing_its_spawn_seq_is_refused() {
        let saved = to_ron(&bare_state()).unwrap();
        let broken: String = saved
            .lines()
            .filter(|line| !line.trim_start().starts_with("SpawnSeq("))
            .map(|line| format!("{line}\n"))
            .collect();
        assert_ne!(broken, saved);
        let err = crate::save::from_ron(&broken, test_blueprints())
            .err()
            .unwrap();
        assert!(matches!(err, LoadError::MissingSpawnSeq(0)));
        assert_eq!(err.to_string(), "saved entity 0 has no SpawnSeq");
    }

    #[test]
    fn a_component_the_format_does_not_know_fails_the_save() {
        let mut state = bare_state();
        state.give(state.player, 7_u8);
        assert!(matches!(
            to_ron(&state),
            Err(SaveError::UnknownComponent(0))
        ));
    }

    #[test]
    fn a_timer_for_a_despawned_entity_stays_queued() {
        let mut state = bare_state();
        let goblin_entity = state.spawn(Spawn::blueprint("Goblin").at(12, 10)).unwrap();
        let blueprint = state.blueprints.id("Bleeding").unwrap();
        state.commands.push_back(
            ApplyEffect {
                target: goblin_entity,
                blueprint,
                giver: None,
            }
            .into(),
        );
        state.run(
            Die {
                entity: goblin_entity,
            }
            .into(),
        );
        let queued = state.timers.len();
        assert!(queued > 0);

        let loaded = reload(&state, test_blueprints());
        assert_eq!(loaded.timers.len(), queued);
        assert_eq!(loaded.timers.next_due(), state.timers.next_due());
        assert_eq!(
            loaded.timers.queue.keys().collect::<Vec<_>>(),
            state.timers.queue.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_holders_home_survives_a_round_trip() {
        let mut state = new_game(4);
        state.run(crate::base::command::Command::UpdateFov);
        let player = state.player;
        state.give(player, crate::entity::Home { x: 3, y: 4 });
        let loaded = reload(
            &state,
            crate::base::camp::with_camp(data_blueprints(), None),
        );
        assert_eq!(
            *loaded.part::<crate::entity::Home>(loaded.player).unwrap(),
            crate::entity::Home { x: 3, y: 4 }
        );
        assert_eq!(to_ron(&loaded).unwrap(), to_ron(&state).unwrap());
    }

    #[test]
    fn a_flight_and_a_steadied_nerve_survive_a_round_trip() {
        let mut state = new_game(4);
        state.run(crate::base::command::Command::UpdateFov);
        let player = state.player;
        let fleeing = crate::entity::Fleeing {
            chased: Tick(250),
            toward: Some((4, 5)),
        };
        state.give(player, fleeing);
        state.give(player, crate::entity::Steadied);
        let loaded = reload(
            &state,
            crate::base::camp::with_camp(data_blueprints(), None),
        );
        assert_eq!(
            *loaded
                .part::<crate::entity::Fleeing>(loaded.player)
                .unwrap(),
            fleeing
        );
        assert!(
            loaded
                .part::<crate::entity::Steadied>(loaded.player)
                .is_some()
        );
        assert_eq!(to_ron(&loaded).unwrap(), to_ron(&state).unwrap());
    }
}
