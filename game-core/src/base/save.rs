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
    Offered, Origin, Performed, Quality, Recipes, Relic, Remains, Revealed, Reveals, Salvage,
    Shatters, Sighted, Stamina, Stashed, Steady, Stock, Studied, Teaches, Technique, TechniqueAi,
    Verb, Workable, Yields,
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
    Roams, Route, Shy, Skirmish, Skittish, Sleeps, SprintAi, Sprinting, Steadied, Strode, Stumbles,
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
pub const SAVE_VERSION: u32 = 122;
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

/// A `Grid<bool>`'s serde: width, height and the flags packed eight to a byte (low bit first),
/// as one hex string. RON would write a `true`/`false` per tile, a line each when pretty.
pub mod saved_flags {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::map::Grid;

    const DIGITS: &[u8; 16] = b"0123456789abcdef";

    pub fn serialize<S: Serializer>(grid: &Grid<bool>, serializer: S) -> Result<S::Ok, S::Error> {
        let mut bytes = vec![0u8; grid.cells().len().div_ceil(8)];
        for (i, _) in grid.cells().iter().enumerate().filter(|(_, on)| **on) {
            bytes[i / 8] |= 1 << (i % 8);
        }
        let hex: String = bytes
            .iter()
            .flat_map(|b| [DIGITS[usize::from(b >> 4)], DIGITS[usize::from(b & 15)]])
            .map(char::from)
            .collect();
        (grid.width, grid.height, hex).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Grid<bool>, D::Error> {
        let (width, height, hex) = <(i32, i32, String)>::deserialize(deserializer)?;
        let bad = || serde::de::Error::custom("a flag grid's bits do not fill its size");
        let nibbles = hex
            .chars()
            .map(|c| c.to_digit(16).and_then(|d| u8::try_from(d).ok()))
            .collect::<Option<Vec<u8>>>()
            .ok_or_else(bad)?;
        let cells = usize::try_from(width.max(0)).unwrap_or(0)
            * usize::try_from(height.max(0)).unwrap_or(0);
        if nibbles.len() != cells.div_ceil(8) * 2 {
            return Err(bad());
        }
        let flags = (0..cells)
            .map(|i| {
                let (hi, lo) = (nibbles[i / 8 * 2], nibbles[i / 8 * 2 + 1]);
                ((hi << 4 | lo) >> (i % 8)) & 1 == 1
            })
            .collect();
        Grid::from_cells(width, height, flags).ok_or_else(bad)
    }
}

/// A `Grid`'s serde as `(width, height, runs)`, a run being `(cell, count)` in row-major order.
/// For grids that are mostly one value, or long stretches of it: terrain is walls and floor in
/// bands, remembered items are `None` almost everywhere.
pub mod saved_runs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::map::Grid;

    pub fn serialize<T: Clone + PartialEq + Serialize, S: Serializer>(
        grid: &Grid<T>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut runs: Vec<(T, u32)> = Vec::new();
        for cell in grid.cells() {
            match runs.last_mut() {
                Some((last, count)) if last == cell => *count += 1,
                _ => runs.push((cell.clone(), 1)),
            }
        }
        (grid.width, grid.height, runs).serialize(serializer)
    }

    pub fn deserialize<'de, T: Clone + Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Grid<T>, D::Error> {
        let (width, height, runs) = <(i32, i32, Vec<(T, u32)>)>::deserialize(deserializer)?;
        let mut cells = Vec::new();
        for (cell, count) in runs {
            let count = usize::try_from(count).unwrap_or(0);
            cells.extend(std::iter::repeat_n(cell, count));
        }
        Grid::from_cells(width, height, cells)
            .ok_or_else(|| serde::de::Error::custom("a grid's runs do not fill its size"))
    }
}

/// A `Grid`'s serde: the width, height and cells every saved grid has had.
pub mod saved_grid {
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
#[cfg(any(test, feature = "testing"))]
pub fn parts_of(state: &GameState, entity: Entity) -> Vec<String> {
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
pub fn read_raw(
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
    if (
        state.board.memory.seen.width,
        state.board.memory.seen.height,
    ) != (state.board.terrain.width, state.board.terrain.height)
    {
        return Err(LoadError::BadGrid("seen"));
    }
    if (
        state.board.memory.remembered_items.width,
        state.board.memory.remembered_items.height,
    ) != (state.board.terrain.width, state.board.terrain.height)
    {
        return Err(LoadError::BadGrid("remembered_items"));
    }
    state.world = world;
    state.stands = crate::base::stands::Stands::of(state.reads());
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
    for (_, root) in sequenced.into_iter().take(crate::MAX_ITERATIONS) {
        visit(world, root, &mut order, &mut visited);
    }
    Ok(order)
}

fn visit(world: &World, root: Entity, order: &mut Vec<Entity>, visited: &mut BTreeSet<Entity>) {
    let mut stack = vec![root];
    let mut steps = 0usize;
    while let Some(entity) = stack.pop() {
        steps += 1;
        if steps > crate::MAX_ITERATIONS {
            break;
        }
        if !world.contains(entity) || !visited.insert(entity) {
            continue;
        }
        order.push(entity);
        let mut carried = world
            .get::<&Attachments>(entity)
            .map(|attachments| attachments.0.clone())
            .unwrap_or_default();
        if let Ok(inventory) = world.get::<&Inventory>(entity) {
            carried.extend(inventory.0.iter().copied());
        }
        for item in carried.into_iter().rev().take(crate::MAX_ITERATIONS) {
            stack.push(item);
        }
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
