//! Components: plain data stored in the hecs world. Behaviour lives in
//! event handlers (see `event`) and in the command applier, never here.

use hecs::Entity;
use serde::{Deserialize, Serialize};

use crate::blueprint::BlueprintId;
use crate::cell::Rgb;
use crate::skill::{Domain, SkillId};
use crate::time::Tick;

/// Every component, once: whether a blueprint can declare it and how a save
/// keeps it. `blueprint.rs` (`component_defs!`) and `save.rs`
/// (`saved_components!`) each build their own types from this list, so a new
/// component is one line here, never one per module. The lists:
/// - `plain`: declared in blueprints, saved as itself (`Clone` + `Serialize`,
///   no `Entity` inside, no runtime id);
/// - `state`: saved as itself, never declared (what play sets);
/// - `markers` / `state_markers`: unit structs, saved by name, the same split;
/// - `resolved`: declared by name, as the type in parentheses, which loading
///   resolves to ids (spawned from `ResolvedBlueprint`); saved as `custom`;
/// - `custom`: never declared; saved through a `CustomSaved` variant and its
///   arms in `save_custom`/`load_custom` (an `Entity` to remap, an id to name).
///
/// A save walks them in this order; an entity with a component none of them
/// covers fails to save rather than losing it.
macro_rules! with_components {
    ($callback:ident) => {
        $callback! {
            plain: [
                Name, Appearance, FlightLook, Health, Armor, Melee, Speed, Body, Equippable, Stats, Weapon,
                Throwable, Ammo, Projectile, Launcher, Quiver, Spell, SpellDamage, SpellRiders,
                Area, SummonLimit, BloodCasting, Focus, Fizzle, Chain, Delay, Blast, CooldownCasting,
                ManaCasting, HeatCasting, Heat, Mana, Bleeding, Regeneration, Morale, Hardiness, WindUp, Duration,
                Graze, Deflect, Block, Light, Strikes, Reaches, Spends,
                /// The verb its use is logged with (a language part, like `Name`).
                Verb,
                /// What looking at it reads (a language part).
                Note,
                /// What a material makes its product's name begin with
                /// ("slag staff"); a language part.
                Called,
                /// What its own blows carry.
                Natural,
                Footwork, Blow, Dash, Loose, Stamina, OffBalance, Material, Stock, Workable, Yields,
                Desperate, Stumbles,
                /// What a find is worth to the camp (docs/plans/prosperity.md).
                Worth,
                /// Effect part: the skills (by name) being subjected to it trains.
                Tempers,
                /// What a spark from facing, wielding, following or casting it
                /// may bring (docs/plans/sparks.md); tried before the table.
                Sparks,
                Recipes, Salvage, Sleeps,
                /// A creature that keeps to its ground: it gives up a foe beyond
                /// `radius` of its `Home` and walks back (`ai`).
                Holds,
                /// The means (names from `data/means.ron`) its strikes have, in
                /// place of the one their kind of strike defaults to.
                Delivers,
                /// A laid thing's life; its start is set when it is spawned.
                Lasts,
                /// What a broken tool lays on its burst's ground, by name.
                Lays,
                /// Laid-thing part: hurts whoever steps onto its tile.
                Hazard,
                /// One of a cache's three finds, by the cache's place among the
                /// floor's vaults; taking one forfeits the rest (`cache::Forfeit`).
                Offered,
                /// A bottom's relic: the phase it came from, so it still says so once the phase has turned.
                Relic,
                /// The mourner's rule: still while the player watches, it closes
                /// in unseen when the player is within `range` path steps.
                Unwatched,
                /// How far it sees in the dark, a lit creature, a light.
                Eyes,
                /// What it does at a light it sees but cannot make out.
                Glimpse,
                /// Furniture part: tiles round it that no other furniture takes, both ways.
                KeepsClear,
            ],
            state: [
                Position, Energy, SpawnSeq, EquippedOn, Recharging, Timed, RestBudget, Quarry,
                Fleeing, Home,
                Route, Strode, Loosed, Drawn, BaseHealth, Wounds, Discovered, Origin, Studied, Sighted,
                Attuned, Performed, Made, Stashed, Memoir, Reveals, Revealed, Quality,
                Pronoun, Ledger, Deepest, Bar, Epitaph, Giver, Spark,
            ],
            markers: [
                BlocksMovement, Player, Hostile, Item, Binding, Scroll, SpellAi, TechniqueAi,
                Roams, SprintAi, Skirmish, Draws, TakesCover, Rallies, Learner, Quiet, Proficiency,
                Opportunist, Skittish, Ripples,
                /// Effect part: its target is pinned (`opportunity::register`).
                Held,
                /// Effect part: its target is braced against the next blow
                /// (`effect::braced`).
                Braced,
                /// From what the holder is, never learned (ADR 0025).
                Ability,
                /// Made for one place, never found lying about.
                Keepsake,
                /// Studying it uses it up once its lesson is read (a ruined page).
                Crumbles,
                /// Item part: thrown, it breaks where it lands and bursts its
                /// `SpellDamage` over its `Area` instead of resting there.
                Shatters,
                /// Item part: used from the inventory beside a chasm, it is
                /// used up and its user climbs down to the next floor
                /// (`climb::ClimbDown`).
                Descends,
                /// Item part: a hold, used on a way-landing it is fixed there for its
                /// character (`fix::Fix`) and stays on the tile as a sign.
                Hold,
                /// Laid-thing part: while it `Lasts`, its tile blocks sight.
                Obscures,
                /// Light part: it burns steady, not as a flame.
                Steady,
                /// A piece of a building's furnishing, what a building's legend may name
                /// (docs/specs/camp-generation.md).
                Furniture,
            ],
            state_markers: [Dead, Found, Sprinting, Doused, Dozing, Noted, Left, Steadied],
            resolved: [
                /// The creature by blueprint name; spawned from `ResolvedBlueprint::summon`.
                Summon(SummonDef),
                /// Effects by blueprint name; spawned from `ResolvedBlueprint::on_hit`.
                OnHit(Vec<OnHitDef>),
                /// Fixed skill levels by name (ADR 0017); spawned as XP.
                Skills(BTreeMap<String, u32>),
                /// Skills by name that using this trains.
                Trains(Vec<String>),
                /// Skills by name; spawned from `ResolvedBlueprint::style`.
                Style(StyleDef),
                /// XP by skill name; spawned from `ResolvedBlueprint::lesson`.
                Lesson(BTreeMap<String, u32>),
                /// Skills by name; spawned from `ResolvedBlueprint::technique`.
                Technique(TechniqueDef),
                /// Technique blueprints by name; spawned from `ResolvedBlueprint::teaches`.
                Teaches(Vec<String>),
            ],
            custom: [Attachments, Inventory, EffectTarget, Summoned, Telegraph, Familiarity],
        }
    };
}
pub(crate) use with_components;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    pub glyph: char,
    pub fg: Rgb,
    pub bg: Rgb,
    /// A sprite from `data/tiles.ron`, for frontends that draw them
    /// (ADR 0023). By name, so saves and blueprints share it.
    #[serde(default)]
    pub sprite: Option<String>,
}

/// How a thing looks while it flies (a display part beside `Appearance`): a
/// spell or a missile names what its flight carries, so each reads as its
/// own. Every field defaults to off: an entity without the part, or with
/// `FlightLook()`, flies as its bare glyph.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FlightLook {
    /// The light it carries, as a radius in tenths of a tile (`10`: a
    /// tile): a soft halo in its colour that lights the map it passes.
    pub halo: u8,
    /// How many fading copies trail it.
    pub wake: u8,
    /// What the wake is drawn as (embers `'·'`, drops `'.'`); its own
    /// glyph when unset.
    pub wake_glyph: Option<char>,
    /// How far, in percent, its core flickers toward white: `0` steady,
    /// `100` a crackle.
    pub shine: u8,
}

/// Marker component: an entity with this blocks movement onto its tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlocksMovement;

/// Marker component: the player character, addressed as "you" in messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player;

/// Marker component: died but kept in the world (only the player, so the
/// frontend can still render and report on it). The scheduler skips it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dead;

/// Bare noun without an article, e.g. "goblin"; `grammar::Subject` adds "the".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Name(pub String);

/// How a person is referred to when they are told about (docs/plans/telling.md): a language
/// part beside `Name`, set when a character is made and kept in its `Record`. A creature has
/// none and is "it".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Pronoun {
    She,
    He,
    #[default]
    They,
}

impl Pronoun {
    /// The next one, for a key that changes it.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::She => Self::He,
            Self::He => Self::They,
            Self::They => Self::She,
        }
    }

    /// The subject form: "she", "he", "they".
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::She => "she",
            Self::He => "he",
            Self::They => "they",
        }
    }
}

pub use crate::damage_type::{Armor, DamageTypeId, DamageTypes};
pub use crate::telling::{Bar, Deepest, Epitaph, Ledger};
pub use crate::worth::Worth;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    pub current: i32,
    pub max: i32,
}

/// Inclusive natural (unarmed) melee damage range, boosted by Strength.
/// An equipped `Weapon` replaces it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Melee {
    pub min: i32,
    pub max: i32,
}

/// What a creature's own blows (`Melee`) carry, beside it: a rime wisp's
/// touch is cold. Without one, a natural blow is blunt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Natural(pub DamageTypes);

/// A creature attribute an item can draw on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stat {
    Strength,
    Agility,
    Intelligence,
    Willpower,
}

impl Stat {
    /// As the character sheet names it: "STR".
    pub fn abbr(self) -> &'static str {
        match self {
            Stat::Strength => "STR",
            Stat::Agility => "AGI",
            Stat::Intelligence => "INT",
            Stat::Willpower => "WIL",
        }
    }
}

/// A creature's attribute scores. 16 is average: see `Stats::modifier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub strength: i32,
    pub agility: i32,
    pub intelligence: i32,
    pub willpower: i32,
}

impl Stats {
    /// Every score 16: no modifier anywhere.
    pub const AVERAGE: Self = Self {
        strength: 16,
        agility: 16,
        intelligence: 16,
        willpower: 16,
    };

    pub fn score(self, stat: Stat) -> i32 {
        match stat {
            Stat::Strength => self.strength,
            Stat::Agility => self.agility,
            Stat::Intelligence => self.intelligence,
            Stat::Willpower => self.willpower,
        }
    }

    /// Qud's bonus: +1 per 2 points above 16, -1 per 2 below (rounded down).
    pub fn modifier(self, stat: Stat) -> i32 {
        (self.score(stat) - 16).div_euclid(2)
    }
}

/// Item part: it can be thrown up to `range` tiles, hitting the first
/// creature on the way for `min..=max` plus the thrower's `stat` modifier.
/// Separate from `Weapon`, so a blade is a weaker missile than a dagger
/// is in the hand (ADR 0012: versatility is paid for in the dice).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Throwable {
    pub range: i32,
    pub min: i32,
    pub max: i32,
    pub stat: Stat,
    pub types: DamageTypes,
}

/// Which kind of magic a spell is. A caster's discipline for the school
/// decides what casting it costs (ADR 0014).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum School {
    Pyromancy,
    Arcane,
    Hemomancy,
}

/// Spell part: a spell a creature knows, held in its `Attachments`. `power`
/// is an abstract magnitude; each discipline converts it into its own cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spell {
    pub school: School,
    pub range: i32,
    pub power: i32,
}

/// Spell part: what the spell does to each creature it damaged, after the
/// damage and the spend of any opening (ADR 0036). Effects by blueprint name,
/// resolved when it is cast; a part of its own so `SpellDamage` stays damage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellRiders(pub Vec<crate::technique::RiderDef>);

/// Spell part: hits the first creature on the line for `min..=max` plus the
/// caster's modifier for the stat of the discipline casting it, resisted by
/// armor of its `types`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellDamage {
    pub min: i32,
    pub max: i32,
    /// The kinds it is (elements, usually); none for raw force, which no
    /// armor resists.
    #[serde(default)]
    pub types: DamageTypes,
}

/// The ground a spell covers; see `area::tiles`. Distances are rings, so a
/// radius-1 burst is the 3×3 block around its centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    /// Flies like a bolt, then bursts where it lands: every tile within
    /// `radius` of that spot that the spot can see.
    Burst { radius: i32 },
    /// A quarter circle from the caster toward the aimed tile, out to the
    /// spell's range.
    Cone,
    /// A straight line from the caster toward the aimed tile, through
    /// creatures, until a wall or the spell's range.
    Beam,
    /// Every tile within `radius` of the caster that the caster can see; not
    /// aimed.
    Nova { radius: i32 },
}

/// Who in an area a spell affects. Sides are hostile or not, until there are
/// factions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hits {
    /// Everyone, the caster included.
    All,
    /// Creatures on the other side from the caster.
    Enemies,
    /// The caster and creatures on its side.
    Allies,
}

/// Spell part: the spell covers an area instead of hitting the first
/// creature on a line. Each creature caught takes its own damage roll, less
/// `falloff` per tile from the area's centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Area {
    pub shape: Shape,
    pub hits: Hits,
    #[serde(default)]
    pub falloff: i32,
}

/// AI part: the creature casts the spells it knows when one would hit its
/// target and spare its own side, before it fights hand to hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellAi;

/// AI part: the creature performs the techniques it knows when one would
/// strike its target and spare its own side, before it bumps or steps
/// (ADR 0024).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechniqueAi;

/// Spell part: the spell does not go off when cast but leaves a rune where
/// it lands, which bursts `ticks` later: a timed effect on the caster (ADR
/// 0006), so `ModifyDuration` hastens or delays it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delay {
    pub ticks: u64,
}

/// Effect part: a delayed spell waiting on the ground, its damage fixed when
/// it was cast. Bursts over `area` on expiry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blast {
    pub min: i32,
    pub max: i32,
    pub bonus: i32,
    pub types: DamageTypes,
    pub area: Area,
}

/// Spell part: a bolt that, having hit, leaps on to the nearest enemy not
/// yet hit within `reach` tiles, up to `jumps` times. Each creature takes its
/// own roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chain {
    pub jumps: u32,
    pub reach: i32,
}

/// Spell part: calls `count` creatures of `blueprint` onto the free tiles
/// nearest the aimed spot, for `lifetime` ticks, on the caster's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summon {
    pub blueprint: BlueprintId,
    pub count: u32,
    pub lifetime: u64,
}

/// A summoned creature's tie to whoever called it: it fights on their side
/// and is dismissed when they die.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Summoned {
    pub owner: Entity,
}

/// Effect part: the timed effect holding a summon in the world. When it
/// expires, its target is dismissed (ADR 0006: the lifetime is `Timed`, so
/// `ModifyDuration` lengthens or shortens it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding;

/// Caster part: no more than `max` of the caster's summons at once. A cast
/// that would go over is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummonLimit {
    pub max: u32,
}

/// A spell that was just cast and cannot be cast again until `Timed` ends.
/// Read from the timestamps, never from a timer (ADR 0006).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recharging(pub Timed);

/// Caster part, the cooldown discipline: spells of `school` cost no resource,
/// they recharge for `power * ticks_per_power` after each cast, and scale
/// with `stat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CooldownCasting {
    pub school: School,
    pub ticks_per_power: u64,
    pub stat: Stat,
}

/// Caster part, the mana discipline: spells of `school` cost
/// `power * mana_per_power` from the caster's `Mana`, and scale with `stat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManaCasting {
    pub school: School,
    pub mana_per_power: u32,
    pub stat: Stat,
}

/// Caster part, blood magic: spells of `school` cost `power * hp_per_power`
/// of the caster's own health, which they can't pay with their last point;
/// they scale with `stat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BloodCasting {
    pub school: School,
    pub hp_per_power: i32,
    pub stat: Stat,
}

/// Spell part: the spell is a scroll, cast by reading it. It needs no
/// discipline and no stat, and reading it uses it up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scroll;

/// Equipment part: a focus for `school`, adding `range` tiles, `power` (a
/// negative one makes casts cheaper, never below 0) and `damage` to every
/// cast of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Focus {
    pub school: School,
    #[serde(default)]
    pub range: i32,
    #[serde(default)]
    pub power: i32,
    #[serde(default)]
    pub damage: i32,
}

/// Caster part: casting can fizzle, after the price is paid. The chance, out
/// of 10 000, is `base_bp` plus `per_armor_bp` for every point of armor worn,
/// less `per_modifier_bp` for every point of the `stat` modifier; never
/// below 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fizzle {
    pub base_bp: u32,
    pub per_armor_bp: u32,
    pub per_modifier_bp: u32,
    pub stat: Stat,
}

/// How one stat grows a pool, per point of its holder's modifier for it:
/// `max` more capacity and `regen_bp` faster regeneration (10 000 =
/// twice the pace). A negative modifier shrinks both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoolGrowth {
    pub stat: Stat,
    #[serde(default)]
    pub max: i32,
    #[serde(default)]
    pub regen_bp: i32,
}

/// A pool's size and pace for one holder: its base grown by their stats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolRates {
    pub max: u32,
    /// Ticks per point regained; 0 never regains.
    pub regen_ticks: u64,
}

/// However poor the stats, regeneration keeps a quarter of its base pace.
const SLOWEST_PACE_BP: i64 = 2_500;
const BASE_PACE_BP: i64 = 10_000;

/// A pool of something spent and regained (mana, stamina). `value` was the
/// pool at `as_of`; it regains a point every `regen_ticks` ticks since, up to
/// `max`, computed on read so no timer runs per tick (ADR 0006). `max` and
/// `regen_ticks` are the base, which `growth` scales by the holder's stats
/// (`rates`). A `value` above the maximum reads as full, so a blueprint can
/// start a pool full whatever the stats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pool {
    pub value: u32,
    pub max: u32,
    #[serde(default)]
    pub as_of: Tick,
    pub regen_ticks: u64,
    #[serde(default)]
    pub growth: Vec<PoolGrowth>,
}

impl Pool {
    /// Capacity and pace for a holder with `stats`. Stats are read now, for
    /// the whole stretch since `as_of`: anything that changes a stat should
    /// bank the pool first (`spend(0, ..)`).
    pub fn rates(&self, stats: Option<Stats>) -> PoolRates {
        let modifier = |stat| i64::from(stats.map_or(0, |stats| stats.modifier(stat)));
        let grown = |per: fn(&PoolGrowth) -> i32| -> i64 {
            self.growth
                .iter()
                .map(|growth| i64::from(per(growth)) * modifier(growth.stat))
                .sum()
        };
        let max = (i64::from(self.max) + grown(|growth| growth.max)).max(0);
        let pace = (BASE_PACE_BP + grown(|growth| growth.regen_bp)).max(SLOWEST_PACE_BP);
        let regen_ticks = match self.regen_ticks {
            0 => 0,
            base => {
                let ticks = u128::from(base) * BASE_PACE_BP as u128 / pace as u128;
                u64::try_from(ticks).unwrap_or(u64::MAX).max(1)
            }
        };
        PoolRates {
            max: u32::try_from(max).unwrap_or(u32::MAX),
            regen_ticks,
        }
    }

    fn regained(&self, rates: PoolRates, now: Tick) -> u64 {
        now.since(self.as_of)
            .checked_div(rates.regen_ticks)
            .unwrap_or(0)
    }

    pub fn current(&self, rates: PoolRates, now: Tick) -> u32 {
        let regained = u32::try_from(self.regained(rates, now)).unwrap_or(u32::MAX);
        self.value.saturating_add(regained).min(rates.max)
    }

    /// The pool after spending `amount` at `now`. Progress toward the next
    /// point carries over, unless the pool was full and so not regaining.
    pub fn spend(&self, amount: u32, rates: PoolRates, now: Tick) -> Self {
        let current = self.current(rates, now);
        let as_of = if current == rates.max {
            now
        } else {
            self.as_of
                .after(self.regained(rates, now) * rates.regen_ticks)
        };
        Self {
            value: current.saturating_sub(amount),
            as_of,
            ..self.clone()
        }
    }
}

/// Caster part, the heat discipline: spells of `school` bank
/// `power * heat_per_power` heat on the caster's `Heat`, and scale with `stat`.
/// It never refuses: crossing the `Heat`'s limit is the backlash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeatCasting {
    pub school: School,
    pub heat_per_power: u32,
    pub stat: Stat,
}

/// Caster part: the heat that `HeatCasting` spells bank. A pool that only
/// falls: `value` was the heat at `as_of`, and it loses a point every
/// `decay_ticks` ticks since, never below zero, computed on read so no timer
/// runs per tick (ADR 0006). Past `limit` it vents (`spell::add_heat`). A
/// `decay_ticks` of 0 never cools.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heat {
    pub value: u32,
    #[serde(default)]
    pub as_of: Tick,
    pub decay_ticks: u64,
    pub limit: u32,
}

impl Heat {
    /// Points lost since `as_of`.
    fn lost(&self, now: Tick) -> u64 {
        now.since(self.as_of)
            .checked_div(self.decay_ticks)
            .unwrap_or(0)
    }

    pub fn current(&self, now: Tick) -> u32 {
        self.value
            .saturating_sub(u32::try_from(self.lost(now)).unwrap_or(u32::MAX))
    }

    /// The heat after banking `amount` at `now`, and the total vented when
    /// that is above `limit` (the heat is then 0). Progress toward the next
    /// point lost carries over, unless the heat was already cold.
    pub fn add(&self, amount: u32, now: Tick) -> (Self, Option<u32>) {
        let banked = self.current(now);
        let as_of = if banked == 0 {
            now
        } else {
            self.as_of.after(self.lost(now) * self.decay_ticks)
        };
        let total = banked.saturating_add(amount);
        if total > self.limit {
            let cooled = Self {
                value: 0,
                as_of: now,
                ..*self
            };
            (cooled, Some(total))
        } else {
            let warmed = Self {
                value: total,
                as_of,
                ..*self
            };
            (warmed, None)
        }
    }
}

/// Caster part: the mana pool spells of a `ManaCasting` school are paid from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Mana(pub Pool);

/// Creature part: the stamina pool techniques are paid from (ADR 0024). No
/// blueprint has one yet and every technique costs 0, so stamina is off
/// until content turns it on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Stamina(pub Pool);

/// What a launcher shoots and a quiver holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AmmoKind {
    Arrow,
}

/// Item part: a loose piece of ammunition. Anything with this can be nocked
/// or put in a quiver of its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ammo(pub AmmoKind);

/// Item part on ammunition: what it does when it hits. `break_bp` is the
/// chance (out of 10 000) that it is lost when it hits a creature; one that
/// misses always lands intact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Projectile {
    pub min: i32,
    pub max: i32,
    pub types: DamageTypes,
    pub break_bp: u32,
}

impl Projectile {
    /// As `Weapon::shifted`.
    pub(crate) fn shifted(self, by: i32) -> Self {
        let (min, max) = shift_range(self.min, self.max, by);
        Self { min, max, ..self }
    }

    /// As `Weapon::plus`.
    pub(crate) fn plus(self, more: i32) -> Self {
        Self {
            min: self.min + more,
            max: self.max + more,
            ..self
        }
    }

    /// As `Weapon::dealing`.
    pub(crate) fn dealing(self, kind: DamageTypeId) -> Self {
        Self {
            types: self.types.iter().chain([kind]).collect(),
            ..self
        }
    }
}

/// A damage range moved by `by` with its bounds kept sane: `max` at least 1,
/// `min` between 0 and `max`.
fn shift_range(min: i32, max: i32, by: i32) -> (i32, i32) {
    let max = (max + by).max(1);
    ((min + by).clamp(0, max), max)
}

/// Item part: fires `ammo` up to `range` tiles when equipped. The shot
/// rolls the ammunition's dice plus the shooter's `stat` modifier. A nocked
/// arrow is the one thing in the launcher's own `Inventory`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Launcher {
    pub range: i32,
    pub ammo: AmmoKind,
    pub stat: Stat,
    /// Tiles it holds steady; past them each tile costs accuracy
    /// (docs/plans/fights.md). A crude bow holds less.
    #[serde(default = "default_steady")]
    pub steady: i32,
}

fn default_steady() -> i32 {
    4
}

/// Item part: while equipped, a quiver supplies a launcher's shots. Its
/// arrows are the entities in its own `Inventory`, so they stay inert, are
/// saved and despawn with it. Loose ammunition does not stack; this is the
/// only place it does (ADR 0013).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quiver {
    pub ammo: AmmoKind,
    pub capacity: u32,
}

/// Item part: when equipped, melee hits roll this instead of the wielder's
/// natural `Melee`, plus the wielder's `stat` modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weapon {
    pub min: i32,
    pub max: i32,
    pub stat: Stat,
    pub types: DamageTypes,
}

impl Weapon {
    /// Quality moves the whole range by `by`, keeping `0 <= min <= max` and
    /// `max >= 1`.
    pub(crate) fn shifted(self, by: i32) -> Self {
        let (min, max) = shift_range(self.min, self.max, by);
        Self { min, max, ..self }
    }

    /// A material's damage adds to both ends, unclamped as it only grows.
    pub(crate) fn plus(self, more: i32) -> Self {
        Self {
            min: self.min + more,
            max: self.max + more,
            ..self
        }
    }

    /// A material's kind of harm joins the ones it already deals.
    pub(crate) fn dealing(self, kind: DamageTypeId) -> Self {
        Self {
            types: self.types.iter().chain([kind]).collect(),
            ..self
        }
    }
}

/// Entities carried by this one (equipment). Their components take part in
/// event dispatch to the owner, and they are despawned along with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Attachments(pub Vec<Entity>);

/// What a body part is, which decides what can be equipped on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PartKind {
    Head,
    Body,
    Back,
    Hand,
    Feet,
    /// A talisman hangs here: worn, not held, so the hands stay free.
    Neck,
}

impl PartKind {
    /// For messages: "You have no hand to equip the knife on."
    pub fn noun(self) -> &'static str {
        match self {
            PartKind::Head => "head",
            PartKind::Body => "body",
            PartKind::Back => "back",
            PartKind::Hand => "hand",
            PartKind::Feet => "feet",
            PartKind::Neck => "neck",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyPart {
    pub kind: PartKind,
    /// "left hand"; several parts may share a kind but not a name.
    pub name: String,
}

/// A creature's anatomy (Qud-style): each part holds at most one equipped
/// item. Parts are referred to by index, so the list never changes order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Body(pub Vec<BodyPart>);

/// Item part: it can be equipped on a body part of this kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Equippable {
    pub part: PartKind,
}

/// On an equipped item: the index of the owner's `Body` part it occupies.
/// The item is also in the owner's `Attachments`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EquippedOn(pub u32);

/// Items carried but not in use. Kept apart from `Attachments` so their
/// parts stay inert: a knife in the pack never makes anyone bleed. Despawned
/// with the carrier.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) struct Inventory(pub Vec<Entity>);

/// Energy gained per tick; `cost::NORMAL_SPEED` is normal. See `time`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Speed(pub u32);

/// Scheduler energy. The actor may act while this is `>= 0`; acting
/// subtracts the action's cost (`cost`). Runtime state, not blueprint data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Energy(pub i64);

/// Spawn order, assigned by `GameState::spawn`. Breaks scheduling ties so
/// turn order never depends on hecs `Entity` ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SpawnSeq(pub u64);

/// Marker component: acts against the player (see `ai`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hostile;

/// Marker component: a thing that can lie on the floor. Its blueprints are
/// the pool new zones scatter (`GameState::new`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item;

/// Marker component: the player has stood on this floor item, so
/// auto-explore stops heading for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found;

/// Marker component: the player has been told this sleeper is asleep, once
/// ever, so waking and dozing off again does not say it twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Noted;

/// Marker component: the player put this item down on purpose (or auto-explore
/// found it could not take it), so auto-explore never goes back for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left;

/// Blueprint-side length of a timed effect, in ticks. `ApplyEffect` swaps it
/// for `Timed`, since only then is the start known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Duration(pub u64);

/// A timed effect's lifetime, stored relative to its start so a changed
/// duration needs no bookkeeping. The end is always derived, and whether the
/// effect is active is answered from these timestamps alone, never from
/// timer state (ADR 0006).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timed {
    pub start: Tick,
    pub duration: u64,
}

impl Timed {
    pub fn end(self) -> Tick {
        self.start.after(self.duration)
    }

    pub fn is_active(self, now: Tick) -> bool {
        now < self.end()
    }
}

/// The entity a timed effect is attached to (it is also listed in the
/// target's `Attachments`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct EffectTarget(pub Entity);

/// Who caused a timed effect: the giver's `SpawnSeq` and bare name, so the
/// ledger can still name a giver that is dead or gone when the effect kills,
/// and a save needs no remapping. Absent when nothing gave it (the ground, a
/// last stand).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Giver {
    pub seq: u64,
    pub name: String,
}

/// Effect part: the skills, by name, that a learner given the effect trains
/// (tempering: being harmed has a correlated upside). Names are checked at
/// load (`blueprint::check_skills`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Tempers(pub Vec<String>);

/// Effect part: `damage` to the target every `interval` ticks while active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bleeding {
    pub damage: i32,
    pub interval: u64,
}

/// Where a creature last perceived an enemy (docs/plans/fights.md): it goes
/// there when it loses sight, so hiding is a lure, and forgets on arrival.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quarry {
    pub at: (i32, i32),
}

/// Technique part: performing it only winds up; the blow lands `ticks`
/// later on the tiles it marked, and a hit before then staggers it
/// (docs/plans/fights.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindUp {
    pub ticks: u64,
}

/// Effect part: a wound-up `technique` that lands on `tiles` when the effect
/// expires. Shown on the map, so stepping out of it is a choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Telegraph {
    pub technique: Entity,
    pub tiles: Vec<(i32, i32)>,
}

/// When a creature last stepped (docs/plans/fights.md): with `Loosed`, what
/// tells a steady shot from a snap shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Strode {
    pub at: Tick,
}

/// When a creature last shot a launcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loosed {
    pub at: Tick,
}

/// When a creature last drew a launcher (docs/plans/ranged.md): the draw holds
/// while it is later than `Strode` and `Loosed`, so the next shot is aimed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drawn {
    pub at: Tick,
}

/// A creature that keeps its distance (docs/plans/fights.md): with an enemy
/// beside it, it steps away when it can, and fights only when cornered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skirmish;

/// A creature that takes a step or shot even when it gives a foe its free
/// blow (docs/plans/opportunity.md): without it, an AI creature holds its
/// ground and bumps the first opportunist instead. Read only by `ai::plan`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skittish;

/// Creature part: it holds still while its tile is in the player's view and,
/// unseen, steps toward the player when they are within `range` path steps.
/// The one creature that senses the player through walls (ADR 0007); the
/// range keeps it from crossing the floor (docs/plans/dungeon-identity.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unwatched {
    pub range: i32,
}

/// Creature part: how far it sees (docs/plans/darkness.md), each a radius on
/// the FOV's circle. `dark`: an unlit tile in line; `clear`: a lit creature,
/// made out for who it is; `far`: a light at all (`clear <= far <=
/// fov::FAR`, checked at load). Sight is line and light (ADR 0041).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Eyes {
    pub dark: i32,
    pub clear: i32,
    pub far: i32,
}

/// What a creature does at a glimpse (docs/plans/darkness.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reaction {
    /// Goes to look: walks to the lit tile, with no alarm, shout or wake.
    Approach,
    /// Steps away from it while it is in sight.
    Avoid,
    /// Nothing; what a creature with no `Glimpse` does.
    Ignore,
}

/// Creature part: how it meets a light it sees but cannot make out (a lit
/// creature beyond `Eyes.clear`, within `far`). With `kin_lights`, it ignores
/// the glimpse while any creature of its side on the floor holds a lit light:
/// that light is its scout's. [Claude] draft
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glimpse {
    pub react: Reaction,
    #[serde(default)]
    pub kin_lights: bool,
}

impl Default for Eyes {
    /// For a creature built without them (a hand-built test world): sight as
    /// it was before darkness, the same 8 tiles lit or not, so those worlds
    /// keep their meaning. Every creature in `data/` has its own (`Creature`).
    fn default() -> Self {
        Self {
            dark: 8,
            clear: 11,
            far: 16,
        }
    }
}

/// Effect part: while its effect is active, its target's action that
/// provokes is refused (`pinned`) at the Attempt, its cost already spent. A
/// free blow that lands pins its mover with it, for one tick (ADR 0038).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held;

/// Effect part (`Braced`): its target has set itself against the next blow
/// it takes. That blow meets its armor twice over, a shove leaves it where it
/// stands, and a blow wholly soaked leaves its striker open. It ends with the
/// first blow or at the target's next action (`effect::end_brace`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Braced;

/// A shooter that draws before it looses (docs/plans/ranged.md): about to
/// perform a `Loose` technique it draws first unless its draw holds, so its
/// rhythm is draw, loose, draw, loose, and a step costs it the draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draws;

/// A shooter that steps to cover (docs/plans/ranged.md): not pressed and not
/// in cover from its nearest enemy, it takes one step to a tile where a
/// boulder covers it and its shot still holds, then draws from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakesCover;

/// Sprinting (`sprint`): steps cost half the energy and a point of stamina,
/// and attacking is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sprinting;

/// On a light item: put out by its holder (`light::douse`). A doused light
/// lights nothing wherever it is (held, dropped, thrown) until lit again;
/// the item keeps the marker, so a dropped one stays dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doused;

/// Blueprint part: this kind of creature can be caught asleep (`sleep`). A
/// separate part from `Dozing`: what a creature can do is the kind's, whether
/// it does is the encounter's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sleeps {
    /// How far off (tiles) a perceived enemy wakes it; doubled while that
    /// enemy sprints.
    pub hears: i32,
    /// Added to the hit chance of a blow at it while it sleeps.
    pub hit_bp: u32,
}

/// Asleep: it does nothing until `sleep::wake` (docs/plans/encounters.md).
/// Saved, never declared by a blueprint: an encounter starts its members so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dozing;

/// A creature that sprints while chasing from afar (`sprint::decide`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SprintAi;

/// A creature that patrols the floor when it has no quarry: it walks to the
/// farthest open ground it can reach, then picks the farthest from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roams;

/// It strikes a foe that steps out of its reach, or shoots inside it: a free
/// blow (docs/plans/opportunity.md), its answer at `Side::Near` to the
/// mover's Commit (`opportunity::register`, ADR 0038). On the base
/// creature, so every creature and the player has it; content may take it off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opportunist;

/// Look only: a blow on it sends a ring out over the ground
/// (`fx::Fx::Ripple`). No rule reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ripples;

/// Where a `Holds` creature keeps to: the tile it was placed on, set by
/// `populate` for encounter members and vault things alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Home {
    pub x: i32,
    pub y: i32,
}

/// How far from its `Home` (king moves) a `Holds` creature follows a foe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holds {
    pub radius: i32,
}

/// Where a roamer is walking to (`Roams`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    pub to: (i32, i32),
}

/// Below `flee_below` percent of its max health a creature breaks and flees
/// (`Fleeing`), and fights only when cornered. Once it has calmed (`Steadied`)
/// it breaks again only below `again_below`. `calm` is how long, in ticks,
/// it must go unchased to steady (docs/plans/hostiles.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Morale {
    pub flee_below: u32,
    pub again_below: u32,
    pub calm: u64,
}

/// A creature in flight: a remembered state, not re-decided from sight each
/// turn. `chased` is when it last perceived an enemy (a timestamp, ADR 0006);
/// once `Morale.calm` has passed since, it steadies. `toward` is where it
/// runs for company, if it runs for any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fleeing {
    pub chased: Tick,
    pub toward: Option<(i32, i32)>,
}

/// A fleer's step may fail: it rolls `chance_bp` of 10 000 on the combat stream
/// in the move's applier, and a stumble keeps it in place and off balance
/// (docs/plans/hostiles.md). On no blueprint until the bench rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stumbles {
    pub chance_bp: u32,
}

/// An effect that logs neither its start nor its end: something else already
/// told the player (`LastStand`, after "turns on you").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quiet;

/// A creature that, once it breaks, runs for the nearest of its kin and rouses
/// them (docs/plans/hostiles.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rallies;

/// It has fled and calmed: only `Morale.again_below` shakes it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Steadied;

/// Max health grows with Toughness (docs/plans/sturdiness.md): the base
/// (`BaseHealth`) plus `per_level` for each level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hardiness {
    pub per_level: i32,
}

/// Max health before Toughness: what the blueprint gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseHealth(pub i32);

/// Health lost to enemies on this floor and not yet healed back: what
/// regeneration repays, training Recovery (docs/plans/sturdiness.md).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wounds {
    pub owed: u32,
}

/// Health regained over time (docs/plans/rest.md): a point every `interval`
/// ticks while the floor's `RestBudget` lasts. Entering a floor sets the
/// budget to `per_floor` percent of max health, so a floor heals only so much.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regeneration {
    pub interval: u64,
    pub per_floor: u32,
    /// Percent of max health each tick heals (at least a point), so a rest
    /// takes as long whatever max health has grown to.
    #[serde(default = "default_share")]
    pub share: u32,
}

fn default_share() -> u32 {
    5
}

/// Health still to regain on this floor. A count, not a clock: only
/// healing spends it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestBudget {
    pub left: u32,
}

/// Effects applied to the victim when the holder, or the creature it is
/// attached to, lands a melee hit that deals damage. Built from
/// `ComponentDef::OnHit` at load; not serializable, since it holds ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnHit(pub Vec<OnHitEntry>);

/// Each entry rolls on its own; every success applies a new effect instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnHitEntry {
    pub effect: BlueprintId,
    /// Out of `effect::BASIS_POINTS`.
    pub chance_bp: u32,
    /// Whether a graze is enough: a poisoned needle's is, a bleeding cut's
    /// is not.
    pub on_graze: bool,
}

/// Weapon part: the chance, out of 10 000, that a blow which misses still
/// grazes (ADR 0017). Forgiving weapons graze more; without it, the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graze(pub u32);

/// Weapon part: who else a bump with it strikes (ADR 0028), read where a bump
/// becomes a blow. Without it a bump strikes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Strikes {
    /// The creature directly behind the target as well.
    Through,
    /// The creatures on the two tiles beside the target that the attacker touches.
    Arc,
    /// A hit (not a graze) shoves the target back this many tiles, through the
    /// shove rider.
    Back(i32),
}

/// Weapon part: how many tiles away the weapon strikes (a spear's 2), read by
/// `strike::weapon_reach`; without it, 1. Named `Reaches`, not `Reach`: `Reach`
/// is the enum of how an action finds its target (contact, ranged, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reaches(pub i32);

/// Technique or weapon part: its blow into an opening deals this percent
/// more when that is more than the opening's own `bonus_pct` (ADR 0036). A
/// weapon's applies to a plain bump only, never to a technique's blow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spends(pub u32);

/// Equipment part: the chance, out of 10 000, to turn a graze aside
/// entirely (a buckler, a pauldron). Only the best one worn counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deflect(pub u32);

/// Equipment part: the chance, out of 10 000, that a hit is turned aside whole
/// (a round shield). Rolled after a hit lands, before any graze or deflection;
/// only the best one worn counts. A sure blow into an opening is never blocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block(pub u32);

/// Equipment part: a light source, such as a torch. Held, it lets its
/// holder see out to `radius` (if that beats plain sight) and tints every
/// tile it lights `tint_bp` / 10 000 of the way toward `tint`. Only the
/// brightest one held counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Light {
    pub radius: i32,
    pub tint: Rgb,
    pub tint_bp: u32,
}

/// A piece of furniture: what a building's legend names and furnishing places. It blocks
/// walking through its blueprint's `BlocksMovement`, which a walkable piece leaves out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Furniture;

/// Furniture part: tiles round it (Chebyshev) that no other furniture takes, and that it
/// takes none of theirs: a fire's 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeepsClear(pub u8);

/// On a light: it burns steady, not as a flame. Its pool never flickers,
/// sways or leans, it sheds no embers, and held by the player it keeps its
/// own colour where a flame takes the phase's (a talisman's white light is
/// not fire).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Steady;

/// What a creature has learned: XP per skill, sorted by id (ADR 0017).
/// Levels are derived (`skill::level`), never stored. Built from
/// `ComponentDef::Skills` at load and saved by name, since it holds ids.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Skills(pub Vec<(SkillId, u32)>);

/// Item, spell or creature part: the skills that using it trains (a knife
/// trains Dagger), on top of those the action itself implies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trains(pub Vec<SkillId>);

/// A creature whose skills grow by use: only the player (ADR 0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Learner;

/// How often a learner has trained each skill against each kind of thing
/// (its `Name`), sorted; repetition makes a use teach less (ADR 0017).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Familiarity(pub Vec<(SkillId, String, u32)>);

/// One spark meter per character (docs/plans/sparks.md, Decisions): what a
/// use with stakes has charged, the charge a spark takes, and how much each
/// domain added since the last one, sorted by domain. `skill::charge` is the
/// only thing that moves it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spark {
    pub charge: u32,
    pub threshold: u32,
    pub by_domain: Vec<(Domain, u32)>,
    /// Sparks fired so far: what the bench reads to find the floor of the first.
    #[serde(default)]
    pub fired: u32,
}

impl Spark {
    /// A fresh meter: empty, and the first spark costs the plain threshold
    /// (later ones are drawn from the band, `skill::next_threshold`).
    pub(crate) fn new() -> Self {
        Self {
            charge: 0,
            threshold: crate::skill::SPARK_THRESHOLD,
            by_domain: Vec::new(),
            fired: 0,
        }
    }
}

/// Spark entries, tried in order before the domain's table when a spark
/// fires while facing, wielding, following or casting this
/// (docs/plans/sparks.md, Decisions).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sparks(pub Vec<crate::spark::SparkEntry>);

/// Marks a proficiency (ADR 0018): a passive qualification attached to the
/// creature that attained it, whose other parts do the work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proficiency;

/// Marks an ability (ADR 0025): a technique or part that comes from what its
/// holder is, from its origin, never taught, discovered or invented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ability;

/// Proficiency part: dodging perfectly is `perfect_bp` (out of 10 000) more
/// likely when the holder is attacked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Footwork {
    pub perfect_bp: u32,
}

/// The discoveries a learner has made, by name, sorted (ADR 0018).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discovered(pub Vec<String>);

/// Language part, beside `Name`: the verb a thing's use is logged with,
/// conjugated for whoever does it: "trip" reads "You trip the goblin." and
/// "The goblin trips you." Kept apart from what the thing does, so its data
/// describes only that.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verb {
    pub word: String,
    /// Whether it takes its object with "at": "You lunge at the goblin."
    #[serde(default)]
    pub at: bool,
}

/// The blueprint a thing was made from, by name, set by every spawn from a
/// blueprint. What outlives the world names things by it (a legacy record,
/// docs/plans/legacy.md), never by `BlueprintId`, which is runtime-only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made(pub String);

/// Language part: what looking at a thing reads, beyond its name ("An
/// abandoned camp, left years ago.").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note(pub String);

/// Language part of a material: the word a thing made first from it is named
/// by ("slag" staff). One concern apart from `Material`'s properties.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Called(pub String);

/// A material for crafting (docs/plans/crafting.md): its properties, by
/// name from `data/properties.ron`, which decide what it can fill in a
/// recipe and what it gives the product.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Material(pub Vec<String>);

/// The shape a material comes in (docs/plans/stock.md): a name from
/// `data/stocks.ron`, which decides with its properties what slots it fits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock(pub String);

/// How a material can be worked (docs/plans/stock.md): each method a
/// working recipe names, with the difficulty it adds; a method it does not
/// list cannot work it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workable(pub Vec<(String, u32)>);

/// Weapon, launcher, spell or technique part: what its strikes are
/// (`data/means.ron`), where it is not what its kind of strike is by
/// default (a weapon's blow is `Melee`, a shot `Missile`, a cast `Spell`).
/// By name: checked at load, read when an action is built, never an id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delivers(pub Vec<String>);

/// How well a crafted thing turned out (docs/plans/crafting.md): its damage
/// or armor is one off either way, and its name says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Crude,
    Plain,
    Fine,
}

/// The recipes a creature knows, by name from `data/recipes.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Recipes(pub Vec<String>);

/// What taking a thing apart gives (docs/plans/crafting.md): its recipe, by
/// name, and the materials it returns, by blueprint. Taking it apart (`Command::Salvage`) does it, from the pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Salvage {
    /// Writing has none: taken apart it gives vellum and teaches nothing.
    #[serde(default)]
    pub recipe: Option<String>,
    #[serde(default)]
    pub returns: Vec<String>,
}

/// What a creature leaves when it dies: each entry a blueprint by name and
/// its chance in basis points, drawn on the `craft` stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Yields(pub Vec<Yield>);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Yield {
    pub blueprint: String,
    pub chance_bp: u32,
}

/// Marker: an item made for one place, such as a predecessor's writings in
/// their ruins (docs/plans/legacy.md), so it is never found lying about on
/// a floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keepsake;

/// Marker (docs/plans/self-explaining.md): a thing studying uses up once its
/// lesson is read, as a ruined page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crumbles;

/// Marker (docs/plans/finds.md): a thrown tool that breaks where it lands and
/// bursts its `SpellDamage` over its `Area` (`ranged::Land`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shatters;

/// Marker (docs/plans/finds.md): a tool used beside a chasm to climb down it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Descends;

/// Marker (docs/plans/lineage-first.md): a hold, a consumable fixed on a way-landing
/// (`fix::Fix`). Named `Hold`, not `Holds`: that part is a creature keeping to its `Home`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold;

/// Payload part (docs/plans/finds.md): a broken tool lays one thing of this
/// blueprint on each open tile its burst covers (`laid::lay`). By name:
/// checked at load, never an id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lays(pub String);

/// Laid-thing part (docs/plans/finds.md): while its `Lasts` holds, nothing
/// is seen through or into its tile (`fov::update`); a missile still flies
/// through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Obscures;

/// Laid-thing part (docs/plans/finds.md): whoever steps onto its tile is
/// struck for `min..=max` of `types`, without a roll (`laid::register`); a
/// shove onto it is no step, so it does not. With `opens`, the mover is left
/// off balance. Known hazards are closed to auto-explore and travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hazard {
    pub min: i32,
    pub max: i32,
    #[serde(default)]
    pub types: DamageTypes,
    #[serde(default)]
    pub opens: bool,
}

/// Item part (docs/plans/finds.md): one of a cache's finds. The number is the
/// cache's place in `GameState.vaults`, so two caches on a floor are two groups.
/// Taking one (`pick_up`) pushes `cache::Forfeit`, which loses the others and
/// takes this part off the one carried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offered(pub u32);

/// Item part: a bottom's relic (docs/plans/bottoms.md). The phase's key, so a relic from an Embers bottom still says so after the phase has turned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relic {
    pub phase: String,
}

/// A laid thing's life (ADR 0006): its end is read, never ticked. The data
/// gives `duration` in ticks; `start` is the tick it was spawned
/// (`laid::start`), so a blueprint leaves it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lasts {
    #[serde(default)]
    pub start: crate::time::Tick,
    pub duration: u64,
}

impl Lasts {
    pub fn end(self) -> crate::time::Tick {
        self.start.after(self.duration)
    }

    pub fn is_active(self, now: crate::time::Tick) -> bool {
        now < self.end()
    }
}

/// Item part (docs/plans/legacy.md): studying it raises each skill to at
/// most this level, never lowering one. By skill name, like the record it
/// is written from; a name the content no longer has is skipped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memoir(pub Vec<(String, u32)>);

/// Item part (docs/plans/legacy.md): studying it reveals these discoveries,
/// by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reveals(pub Vec<String>);

/// The discoveries a learner has read of (`Reveals`), by name, sorted:
/// `discovery::ideas` lists each with all its requirements, met or not.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revealed(pub Vec<String>);

/// An item left on the camp floor while the player is away
/// (docs/plans/legacy.md): its spot, in place of a `Position`, so leaving
/// camp doesn't forget it and nothing on a floor sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stashed(pub Position);

/// Where a character started (docs/plans/origins.md): the key of its origin
/// in `data/origins.ron`. Saved by key; legacy will read it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin(pub String);

/// A style (ADR 0019): a practice its holder follows. A known style is
/// carried (`Inventory`), inert; the one followed is attached, so its
/// principles take part in events. One followed per domain; a hybrid fills
/// every domain it lists. Built from `StyleDef` at load (it holds ids) and
/// saved by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Style {
    pub domains: Vec<crate::skill::Domain>,
    /// Its own skill, trained by uses that follow it.
    pub skill: SkillId,
    /// A use follows the style when it uses all of these.
    pub follows: Vec<SkillId>,
    /// ... and the wielded weapon has all of these (`style::following`).
    pub wielding: Vec<SkillId>,
    pub principles: Vec<Principle>,
    /// Techniques it invents at levels of its skill (ADR 0024).
    pub invents: Vec<(u32, crate::blueprint::BlueprintId)>,
    /// Phases it thrives in, by key, each with how much more style XP a use
    /// following it gains on a dive there, in percent (docs/plans/phases.md).
    pub thrives: Vec<(String, u32)>,
}

/// What a style does once its skill reaches `from_level`; nothing before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Principle {
    pub from_level: u32,
    pub does: Does,
}

/// The effects a principle can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Does {
    /// After a perfect dodge, strike back at once, for free.
    Riposte,
    /// Shooting with an enemy alongside costs no accuracy (point blank).
    SteadyClose,
    /// With every action, arrows lying within a tile go back in the quiver.
    Gather,
    /// A free blow that lands holds its mover where it is (`Held`).
    Pins,
    /// A free blow that lands leaves its mover open.
    Opens,
    /// The creature's shots give no foe a free blow.
    ShootsFree,
    /// The creature's free blow is a shot, bow drawn, when it can loose one.
    /// Never below `ShootsFree`, so that shot provokes nothing.
    PointBlank,
    /// Behind a `Block` shield and standing still, each foe adjacent counts
    /// one fewer for the outnumbered rule.
    Holds,
    /// A blow the creature blocks shoves the striker back one tile.
    ShieldBlow,
    /// A foe that steps into the creature's weapon's reach takes a free blow.
    StandsFast,
}

impl Does {
    /// Every variant, for what must have one entry each (its explanation).
    pub const ALL: [Does; 10] = [
        Does::Holds,
        Does::ShieldBlow,
        Does::StandsFast,
        Does::Riposte,
        Does::SteadyClose,
        Does::Gather,
        Does::Pins,
        Does::Opens,
        Does::ShootsFree,
        Does::PointBlank,
    ];
}

/// Item part: studying it teaches these skills this much XP, once per kind
/// of thing (its `Name`) for each learner (ADR 0017). Built from
/// `ComponentDef::Lesson` at load and saved by name, since it holds ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lesson(pub Vec<(SkillId, u32)>);

/// Item part: studying it teaches these techniques (ADR 0024), once per
/// kind of thing, like a `Lesson`. Built from `ComponentDef::Teaches` at
/// load and saved by name, since it holds ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teaches(pub Vec<crate::blueprint::BlueprintId>);

/// The kinds of thing (by `Name`) a learner has already studied, sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Studied(pub Vec<String>);

/// The kinds of creature (by `Name`) the player has laid eyes on, sorted:
/// each teaches Beast lore once (ADR 0017).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sighted(pub Vec<String>);

/// The spells (by `Name`) the player has cast at least once, sorted: each
/// teaches Arcana the first time (ADR 0017).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attuned(pub Vec<String>);

/// A technique (ADR 0024): a special action its holder knows, attached to
/// them like a spell. It says how it is aimed and what it asks; payload parts
/// (`Blow`, `Dash`) say what it does. Built from `TechniqueDef` at load (it
/// holds ids) and saved by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Technique {
    pub domain: crate::skill::Domain,
    /// How far away, in tiles, its target may stand.
    pub reach: i32,
    /// Ticks before it can be performed again, whatever its holder's speed.
    pub recharge: u64,
    /// Taken from the performer's `Stamina`; 0 needs no pool.
    pub stamina: u32,
    /// All must hold for it to be performed.
    pub requires: Vec<Need>,
    /// What else a full hit does, after its damage.
    pub riders: Vec<Rider>,
    /// The skills its blow uses, for its level and its training, instead of
    /// the weapon's: a technique that is not plain weapon work.
    pub uses: Option<Vec<SkillId>>,
    /// What it gains while a style is followed.
    pub bonuses: Vec<StyleBonus>,
    /// Its place in a form of several techniques performed in turn.
    pub combo: Option<Combo>,
}

/// A step of a form (ADR 0024): techniques of one `group`, performed in
/// order of `step`, each the actor's very next action after the one before.
/// A step that continues the chain gains its bonus, and every blow of a chain
/// trains `xp_pct` percent more per step already in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo {
    pub group: String,
    pub step: u32,
    pub accuracy: i32,
    pub damage_pct: i32,
    pub riders: Vec<Rider>,
    pub xp_pct: u32,
}

/// Creature part: a form's open chain: the last step performed and how many
/// steps the chain has had (ADR 0024). Present only while the chain is open;
/// the actor's next action that is not the next step removes it
/// (`technique::end_chain`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Performed {
    pub group: String,
    pub step: u32,
    pub chain: u32,
}

/// What a technique gains while the style whose skill is `style` is
/// followed, from `from_level` of that skill (ADR 0024): its numbers, its
/// price, more riders. Percentages add to the base (negative takes away).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleBonus {
    pub style: SkillId,
    pub from_level: u32,
    pub accuracy: i32,
    pub damage_pct: i32,
    pub recharge_pct: i32,
    pub stamina_pct: i32,
    pub riders: Vec<Rider>,
}

/// What a technique's full hit does besides its damage (ADR 0024). Data, so
/// a style's bonus can add one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rider {
    /// Pushes the target straight away from the performer, up to `tiles`,
    /// stopping at walls and creatures.
    Shove { tiles: i32 },
    /// Applies a timed effect to the target (`ApplyEffect`).
    Effect(crate::blueprint::BlueprintId),
}

/// Effect part: its target is an opening, so any attack at it lands fully
/// and deals `bonus_pct` percent more, and the first spends it (ADR 0036).
/// Active while attached; its expiry is checked against its timestamps like
/// any effect's (ADR 0006).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffBalance {
    pub bonus_pct: u32,
}

/// Effect part (`LastStand`): its holder's blows land more often by `hit_bp`.
/// Active while attached; its expiry is checked against its timestamps like
/// any effect's (ADR 0006).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Desperate {
    pub hit_bp: u32,
}

/// Something a technique asks of its performer. Each is checked in one place
/// (`technique::unmet`), with its own refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    /// The blow uses all of these skills: what is wielded and how (a
    /// thrusting weapon, an empty off hand).
    Wielding(Vec<SkillId>),
    /// At least this level of a skill.
    Skill(SkillId, u32),
    /// The style whose skill this is is followed.
    Following(SkillId),
    /// Only as the next step of a run of its form (`Combo`).
    Continuing,
    /// A body part of this kind: feet to kick with.
    Part(PartKind),
}

/// Technique part: it strikes with what its performer wields, shifted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blow {
    #[serde(default)]
    pub accuracy: i32,
    /// Percent added to the damage rolled; negative takes it away.
    #[serde(default)]
    pub damage_pct: i32,
    /// Struck with the body (a kick), not what is wielded: the creature's
    /// natural `Melee`, trained as an unarmed blow, whatever is in hand.
    #[serde(default)]
    pub unarmed: bool,
    /// Percent added to the damage per level of the blow's skill: a form
    /// rewards understanding far more than a formless bump does.
    #[serde(default)]
    pub mastery: i32,
}

/// Technique part: the performer first moves up to `tiles` along the line to
/// its target, stopping beside it; or, `away`, steps back that far from it,
/// needing open, empty ground behind (a shot then flies from there).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dash {
    pub tiles: i32,
    #[serde(default)]
    pub away: bool,
}

/// Technique part: it shoots the wielded launcher's next arrow (ADR 0013)
/// instead of striking, shifted like a blow. The shot is an ordinary shot:
/// its flight, odds, breaking and training are `ranged`'s.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loose {
    #[serde(default)]
    pub accuracy: i32,
    /// Percent added to its damage; negative takes it away.
    #[serde(default)]
    pub damage_pct: i32,
}
