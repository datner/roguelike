//! Simulation and game logic. This crate must never depend on a
//! terminal/graphics crate (crossterm, ratatui, etc.) — that boundary is
//! what makes the rendering seam real instead of aspirational.

// Tests poke the world directly; production code goes through
// GameState::give/take/forget/drop_entity (game/clippy.toml).
#![cfg_attr(test, allow(clippy::disallowed_methods))]

/// Shared iteration and recursion caps (`game_core`).
pub use game_core::{MAX_DEPTH, MAX_ITERATIONS};

pub mod assembly;
pub mod base;
pub mod health;

use base::rarity;
pub use base::{
    cell, content, cost, damage_type, event, holding, input, map, prio, rng, side, worth, zone,
};

pub use cell::{Cell, Rgb};
pub use input::{Dir, InputEvent, PlayerAction};

pub use map::{Grid, Terrain, Tile, random_seed};

pub use zone::{CaveParams, ZONE_HEIGHT, ZONE_WIDTH, ZoneCoord, generate_cave, zone_seed};

pub mod blueprint;

pub use blueprint::{
    Blueprint, BlueprintError, BlueprintId, Blueprints, ComponentDef, OnHitDef, ResolvedBlueprint,
};

pub mod action;
pub mod ai;
pub mod aim;
pub mod ammo;
pub mod area;
pub mod balance;
mod bottom;
mod cache;
pub mod camera;
pub mod camp;
mod climb;
pub mod combat;
pub mod craft;
mod damage;
pub mod discovery;
pub mod dive;
pub mod dungeon;
pub mod effect;
pub mod entity;
pub mod equipment;
pub mod explain;
pub mod explore;
mod figure;
mod find;
pub mod fix;
pub mod fov;
pub mod fx;
pub mod grammar;
pub mod hint;
mod laid;
pub mod legacy;
pub mod light;
pub mod lore;
mod means;
mod opportunity;
pub mod origin;
pub mod phase;
pub mod prosperity;
pub mod ranged;
pub mod rating;
pub mod reason;
pub mod remains;
mod resolve;
pub mod rest;
pub mod rooms;
pub mod save;
pub mod skill;
pub mod sleep;
pub(crate) mod spark;
pub mod spawn;
pub mod spell;
pub mod sprint;
pub mod start;
mod strike;
pub mod style;
pub mod surface;
pub mod technique;
pub mod telling;
pub mod thought;
pub mod tiles;
pub mod time;
pub mod training;
use base::vault;
pub mod verbs;
pub mod view;

#[cfg(test)]
mod properties;
#[cfg(feature = "testing")]
#[allow(
    clippy::disallowed_methods,
    reason = "test helpers poke the world directly"
)]
pub mod testing;
#[cfg(test)]
mod testkit;

pub mod command {
    #[cfg(test)]
    pub(crate) use crate::assembly::attack::Attack;
    pub(crate) use crate::assembly::attack::{
        shaped_blow_resolve, shaped_victims, shaped_victims_from, wielded_shape,
    };
    pub(crate) use crate::assembly::death::{die, dismiss, use_up};
    #[cfg(test)]
    pub(crate) use crate::assembly::movement::Step;
    pub(crate) use crate::assembly::movement::{
        Move, Wait, close_door, drop_item, fall, fightable_at, floor_items_under, lift, pick_up,
        place, relocate, sink, thing_blocks, walks_to,
    };
    #[cfg(test)]
    pub(crate) use crate::assembly::route::apply_commands;
    #[cfg(test)]
    pub(crate) use crate::assembly::route::bracket_with;
    #[cfg(test)]
    pub(crate) use crate::assembly::route::dispatch;
    pub(crate) use crate::assembly::screen::reject_input;
    pub(crate) use crate::base::command::bracket::bracket_with_resolve;
    pub use crate::base::command::*;
}

pub mod state {
    pub use crate::assembly::render::{INTENT_BG, TELEGRAPH_BG, figure_cell, render_view};
    pub(crate) use crate::assembly::render::{creatures, glyph_of, mounted, render_ground};
    pub use crate::base::state::*;
}

pub use ai::{Intent, IntentKind, Sighted, intents};
pub use aim::{Aim, Chances, FireStep, Opening, Shot, aim, aim_range, aim_targets, fire_step};
pub use camera::{Camera, camera};
pub use camp::{Beat, Camp, Scene};
pub use command::MAX_COMMANDS_PER_STEP;
pub use craft::{MAX_SLOTS, RecipeView, SlotView, recipe, recipes};
pub use discovery::{
    DiscoveryDef, Grant, IdeaView, ProficiencyView, Requirement, ideas, proficiencies,
};
pub use dive::{Place, PlaceView, place_view};
pub use dungeon::{Dungeon, Encounter, Generator, Member, Scatter, Spot};
pub use effect::DurationChange;
pub use entity::{
    Ammo, AmmoKind, Appearance, Area, Armor, Bleeding, BlocksMovement, Body, BodyPart,
    DamageTypeId, DamageTypes, Dead, Duration, Energy, Equippable, EquippedOn, FlightLook, Found,
    Health, Hits, Hostile, Item, Launcher, Melee, Name, OnHit, OnHitEntry, PartKind, Player,
    Position, Projectile, Pronoun, Quiver, Shape, SpawnSeq, Speed, Stat, Stats, Throwable, Timed,
    Weapon,
};
pub use explore::{ExploreItems, cycle_explore_items, explore_step, travel_step};
pub use fx::{EARSHOT, Fx, Moved, Noise, Outcome, Weight, take_fx};
pub use grammar::{Subject, capitalize};
pub use hint::{Hint, Hints, Trigger};
pub use legacy::{LifeView, Record, brought_home, summary};
pub use light::{
    Creature, Flame, Flicker, Layers, Lit, Mounted, fade, render_layers, strength_bp, tint,
};
pub use lore::{Inspection, inspect, look_targets};
pub use opportunity::{Answer, Threat, step_opportunists};
pub use origin::{OriginDef, OriginView, origins};
pub use phase::{Palette, Phase, PhaseView, Rule, Weather, WeatherKind, air, phases, weather};
pub use ranged::Trail;
pub use rarity::{Rarities, Rarity};
pub use rest::{rest_refusal, rest_step};
pub use rng::Rngs;
pub use rooms::RoomsParams;
pub use save::{LoadError, SAVE_VERSION, SaveError};
pub use skill::{Domain, SkillBook, SkillDef};
pub use sleep::{hearing, sleepers};
pub use sprint::sprinting;
pub use state::{
    GameState, LineClass, LineKind, Mark, MessageLog, Source, figure_cell, render_view,
};
pub use style::{Fit, Need, StyleDef, StyleView, Unmet, styles};
pub use technique::{NeedDef, StyleChange, TechniqueDef, TechniqueView, step_warning, techniques};
pub use telling::{About, Fact, Facts, Key, SkillKind, Speaker, Telling, Weighed, Words};
pub use tiles::{Sprite, SpriteId, Tiles};
pub use time::{Tick, Timers, advance, take_turn};
pub use vault::{Site, Thing, Vault};
pub use view::{
    CastPreview, CharacterSheet, CostLine, DeathView, HitChance, ItemRef, ItemView, PartView,
    SkillView, SpellView, Underfoot, character_sheet, damage_words, death, equipment_view,
    hit_chance, inventory_view, outnumbered, skills, spells, throwables, underfoot,
};
