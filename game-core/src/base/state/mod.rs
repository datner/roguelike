//! `GameState`, the message log, and `render_view`, which turns what the player knows into a `Grid<Cell>`.

use std::collections::VecDeque;

use hecs::{Entity, World};

use crate::base::blueprints::Blueprints;
use crate::base::command::Command;
use crate::base::command::bracket::Routing;
use crate::base::entity::{Energy, SpawnSeq, Speed};
use crate::base::explore::ExploreItems;
use crate::base::stands::Stands;
use crate::base::time::{Tick, Timers};
use crate::base::view;
use crate::event::EventRegistry;
use crate::holding;
use crate::map::{Grid, Map};
use crate::rng::Rngs;

mod here;
mod log;
mod mutation;
mod read;

pub use here::Here;
pub use log::Stamp;
pub use log::{LineClass, LineKind, Mark, MessageLog, Source};
pub use read::{EntityView, Reads};

/// Closest a creature may start to the player, in steps.
pub const CREATURE_MIN_DISTANCE: i32 = 12;
/// How far from its anchor, in walking steps, a group's members may stand.
pub const GROUP_RADIUS: i32 = 4;

/// Arrows the player starts with in their quiver.
pub const STARTING_ARROWS: usize = 12;
/// Arrows in a creature's quiver when it is placed on a floor, drawn.
pub const CREATURE_ARROWS: std::ops::RangeInclusive<usize> = 3..=8;
/// Closest an item may start to the player, in steps, so finding one means
/// leaving the starting spot.
pub const ITEM_MIN_DISTANCE: i32 = 4;

/// The player's view of a floor: written only by view updates, read for
/// drawing and perception. One struct, so that they move together is in the
/// type.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Memory {
    /// Tiles the player sees now: the visible set, as one flag per tile.
    /// Recomputed once per player turn (`Command::UpdateFov`), never per
    /// actor (ADR 0007): in line and near (dark sight) or lit (ADR 0041).
    #[serde(with = "crate::base::save::saved_grid")]
    pub visible: Grid<bool>,
    /// Tiles in line of the player out to `fov::FAR`, nothing opaque between:
    /// by symmetry, the tiles from which the player is in line too. What every
    /// creature's sight starts from (ADR 0041).
    #[serde(with = "crate::base::save::saved_grid")]
    pub los: Grid<bool>,
    /// Tiles some light reaches this turn (`light::lit_tiles` of every source).
    #[serde(with = "crate::base::save::saved_grid")]
    pub lit: Grid<bool>,
    /// Tiles the player has ever seen; their terrain is remembered.
    #[serde(with = "crate::base::save::saved_grid")]
    pub seen: Grid<bool>,
    /// The item last seen on each tile, drawn dimmed while out of view.
    /// Refreshed only for visible tiles, so it goes stale like the
    /// player's memory would.
    #[serde(with = "crate::base::save::saved_grid")]
    pub remembered_items: Grid<Option<crate::base::components::Appearance>>,
}

impl Memory {
    /// A player who has seen nothing of `map`.
    pub fn unseen(map: &Map) -> Self {
        Self {
            visible: Grid::new(map.width, map.height, false),
            los: Grid::new(map.width, map.height, false),
            lit: Grid::new(map.width, map.height, false),
            seen: Grid::new(map.width, map.height, false),
            remembered_items: Grid::new(map.width, map.height, None),
        }
    }
}

/// What the lineage keeps: carried into each `legacy::Record` at a life's end and seeded back
/// from past records at the start, so one field says it is the lineage's, not the simulation's.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Kept {
    /// The keys of the hints this character, and the lineage before them, has been
    /// shown (`hint.rs`). Saved, and written into the `Record`.
    pub hints: std::collections::BTreeSet<String>,
    /// Relic blueprint names (`Made`) this character brought home, oldest first, each once. Saved, and written into the `Record`.
    pub brought_home: Vec<String>,
    /// The guardians this lineage has met on a bottom (`bottom.rs`), by blueprint name. Saved,
    /// and written into the `Record`.
    pub met_guardians: std::collections::BTreeSet<String>,
    /// The relics any life of this lineage brought home (`Record.brought_home`), by blueprint
    /// name. Saved; `brought_home` stays this life's only.
    pub known_relics: std::collections::BTreeSet<String>,
    /// The camp's `first_dive` still binds this character: they are a lineage's first and have
    /// not yet come home from a dive. Saved; cleared where a dive ends at camp.
    pub first_dive_fixed: bool,
    /// The dive in progress has reached a way-landing or a bottom: coming home from it turns
    /// the phase (`dive::ascend`). Reset at floor 1, cleared at camp. Saved.
    #[serde(default)]
    pub reached_landing: bool,
    /// The way-landings this character has fixed with a hold (`fix.rs`), as (dungeon, floor).
    /// Saved, never written into the `Record`: a hold dies with its character.
    pub held: std::collections::BTreeSet<(String, u32)>,
}

/// Derives its save format (ADR 0008): every field is saved unless it says
/// `#[serde(skip)]`, and those are exactly the ones documented as never
/// saved. A new field is therefore saved by default; leaving it out is an
/// explicit choice. The world, the player and the timers are saved by
/// `save.rs` itself (entity ids as indices), and `blueprints` and `events`
/// are rebuilt on load.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct GameState {
    #[serde(skip)]
    pub(crate) world: World,
    #[serde(with = "crate::base::save::saved_grid")]
    pub map: Map,
    pub log: MessageLog,
    /// One stream per subsystem (ADR 0005).
    pub rngs: Rngs,
    #[serde(skip)]
    pub(crate) commands: VecDeque<Command>,
    /// What an action sets off (a riposte): taken only once `commands` is
    /// drained, so it resolves after the action's last entry and finds what
    /// the action left (ADR 0036). Never saved: empty between turns.
    #[serde(skip)]
    pub(crate) set_off: VecDeque<Command>,
    /// The actions the turn being resolved has caused (ADR 0037); empty
    /// between turns, never saved.
    #[serde(skip)]
    pub(crate) turn: crate::base::turn::Turn,
    /// Creatures marked `Dead` whose despawn waits for the queue to drain
    /// (`apply_commands` flushes it in push order), so every queued command
    /// still names a live id. Empty between turns, never saved.
    #[serde(skip)]
    pub(crate) reaping: Vec<Entity>,
    #[serde(skip)]
    pub(crate) events: EventRegistry,
    /// The assembly's dispatch table, set where `events` is: in `with_map` and
    /// `save::read`, never saved.
    #[serde(skip)]
    pub(crate) routing: Routing,
    #[serde(skip)]
    pub blueprints: Blueprints,
    #[serde(skip, default = "dangling")]
    pub(crate) player: Entity,
    pub seed: u64,
    /// The global clock (ADR 0006).
    pub now: Tick,
    #[serde(skip)]
    pub timers: Timers,
    /// Set when the player dies; the scheduler stops and input is ignored.
    pub game_over: bool,
    /// What last hurt the player, as it reads ("the goblin's blow"), and by
    /// how much: what a death names (docs/plans/legibility.md). The third is whether it was a fall, the fourth whether it was a bleed. Not saved.
    #[serde(skip)]
    pub(crate) last_hurt: Option<(String, i32, bool, bool)>,
    /// Whether a turn of rest (`rest::rest_step`) is being taken, and the turn
    /// the last one ended: what a death says of rest (`DeathView`). Not saved.
    #[serde(skip)]
    pub(crate) resting: bool,
    #[serde(skip)]
    pub(crate) last_rest: Option<u64>,
    /// How the player died, once they have. Not saved: a dead character's
    /// save is gone.
    #[serde(skip)]
    pub(crate) death: Option<view::DeathView>,
    /// What the player sees now and remembers of this floor.
    pub memory: Memory,
    /// Who stands where, both ways: derived from `Position`, rebuilt on load, never saved.
    #[serde(skip)]
    pub(crate) stands: Stands,
    pub(crate) next_spawn_seq: u64,
    /// What auto-explore does on reaching a floor item. A player setting,
    /// but it decides actions, so it is game state and saved.
    pub explore_items: ExploreItems,
    /// Whether auto-explore has ended its first pass on this floor, which
    /// leaves slivers once the stairs are known: from then on it explores
    /// them too. Reset with each new floor.
    pub explore_slivers: bool,
    /// Which floor of which dive the player is on, or camp (`dive`).
    pub place: crate::base::dive::Place,
    /// Dives started, so each gets its own floors.
    pub dives: u32,
    /// The phase the next dive will be in, chosen at camp (`phase`).
    pub phase: String,
    /// What the lineage keeps (`Kept`): hints, relics, guardians, the first-dive fix.
    pub(crate) kept: Kept,
    /// Look only, never saved: draw under `Palette::BASELINE` whatever the
    /// phase grades, so a shot of light shows a light's own tint. A shot sets it.
    #[serde(skip)]
    pub baseline: bool,
    /// The bench's arena only, never saved: every tile counts as lit, so a
    /// duel measures the fight and not the dark (docs/plans/darkness.md;
    /// the floor bot plays the dark).
    #[serde(skip)]
    pub(crate) lit_everywhere: bool,
    /// The vaults stamped on this floor (`vault.rs`): their things are placed, and their
    /// footprints kept clear of encounters. Saved.
    pub(crate) vaults: Vec<crate::base::floor::Placed>,
    /// The halls dug on this floor (`figure::Laid`), each its disc: where a
    /// `Spot::Hall` group stands. Saved, as `vaults` are; empty in an old save.
    #[serde(default)]
    pub(crate) halls: Vec<Vec<(i32, i32)>>,
    /// Effects since the frontend last took them, for animation only:
    /// never read by the simulation, never saved (ADR 0022).
    #[serde(skip)]
    pub(crate) fx: Vec<crate::base::fx::Fx>,
    /// What the lineage gives a game, by type (`CampLayout`); never saved.
    #[serde(skip)]
    pub(crate) given: crate::base::content::Content,
}

/// The player field's skipped default: the save envelope sets the real one.
fn dangling() -> Entity {
    Entity::DANGLING
}

/// Read accessors for the fields `game` reads across the crate edge. The fields stay
/// `pub`: writing them is `Beside`'s or the kernel's.
impl GameState {
    /// The player's entity.
    pub fn player(&self) -> Entity {
        self.player
    }

    /// The actions the turn being resolved has caused.
    pub fn turn(&self) -> &crate::base::turn::Turn {
        &self.turn
    }

    /// What the lineage keeps.
    pub fn kept(&self) -> &Kept {
        &self.kept
    }

    /// What last hurt the player: what, how much, whether a fall, whether a bleed.
    pub fn last_hurt(&self) -> &Option<(String, i32, bool, bool)> {
        &self.last_hurt
    }

    /// Whether a turn of rest is being taken.
    pub fn resting(&self) -> bool {
        self.resting
    }

    /// The turn the last rest ended.
    pub fn last_rest(&self) -> Option<u64> {
        self.last_rest
    }

    /// How the player died, once they have.
    pub fn death(&self) -> &Option<view::DeathView> {
        &self.death
    }

    /// The vaults stamped on this floor.
    pub fn vaults(&self) -> &Vec<crate::base::floor::Placed> {
        &self.vaults
    }

    /// The halls dug on this floor.
    pub fn halls(&self) -> &Vec<Vec<(i32, i32)>> {
        &self.halls
    }

    /// Effects since the frontend last took them.
    pub fn fx(&self) -> &Vec<crate::base::fx::Fx> {
        &self.fx
    }

    /// What the lineage gives a game, by type.
    pub fn given(&self) -> &crate::base::content::Content {
        &self.given
    }

    /// The calls into the systems above, for a system crate over core to make (ADR 0046).
    pub fn hooks(&self) -> crate::command::bracket::Hooks {
        self.routing.hooks
    }
}

/// What `game`'s tests read and set on a bare state. Behind `testing`: play code reaches
/// the live state through commands and `Resolve` only (ADR 0002, 0037, 0047).
#[cfg(any(test, feature = "testing"))]
impl GameState {
    /// The world, for a test to read.
    pub fn world(&self) -> &World {
        &self.world
    }
    /// The world, for a test to set up.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }
    /// The queue of commands waiting.
    pub fn commands(&self) -> &VecDeque<Command> {
        &self.commands
    }
    /// The queue, for a test to fill or empty.
    pub fn commands_mut(&mut self) -> &mut VecDeque<Command> {
        &mut self.commands
    }
    /// Commands set off by the one running.
    pub fn set_off(&self) -> &VecDeque<Command> {
        &self.set_off
    }
    /// Entities waiting to be reaped.
    pub fn reaping(&self) -> &Vec<Entity> {
        &self.reaping
    }
    /// The event registry, for a test to hang a listener on.
    pub fn events_mut(&mut self) -> &mut EventRegistry {
        &mut self.events
    }
    /// Whether every tile is lit, for a test to set.
    pub fn lit_everywhere_mut(&mut self) -> &mut bool {
        &mut self.lit_everywhere
    }
    /// Whether a turn of rest is being taken, for a test to set.
    pub fn resting_mut(&mut self) -> &mut bool {
        &mut self.resting
    }
    /// The turn the last rest ended, for a test to set.
    pub fn last_rest_mut(&mut self) -> &mut Option<u64> {
        &mut self.last_rest
    }
    /// The vaults on this floor, for a test to set.
    pub fn vaults_mut(&mut self) -> &mut Vec<crate::base::floor::Placed> {
        &mut self.vaults
    }
    /// The halls on this floor, for a test to set.
    pub fn halls_mut(&mut self) -> &mut Vec<Vec<(i32, i32)>> {
        &mut self.halls
    }
    /// The effects, for a test to set.
    pub fn fx_mut(&mut self) -> &mut Vec<crate::base::fx::Fx> {
        &mut self.fx
    }
    /// The lineage's keep, for a test to set.
    pub fn kept_mut(&mut self) -> &mut Kept {
        &mut self.kept
    }
    /// The turn's record, for a test to mint actions in.
    pub fn turn_mut(&mut self) -> &mut crate::base::turn::Turn {
        &mut self.turn
    }
    /// The player, for a test to set.
    /// Stands `entity` on `at`, the index told: what a test uses where play uses `place`.
    pub fn stand(&mut self, entity: Entity, at: (i32, i32)) {
        self.give(entity, crate::base::entity::Position { x: at.0, y: at.1 });
        self.stands.put(entity, at);
    }

    pub fn player_mut(&mut self) -> &mut Entity {
        &mut self.player
    }
}

impl GameState {
    /// The player's view, for perception (ADR 0038).
    pub fn sight(&self) -> crate::base::fov::Sight<'_> {
        crate::base::fov::Sight {
            reads: self.reads(),
            map: &self.map,
            visible: &self.memory.visible,
            los: &self.memory.los,
            lit: &self.memory.lit,
            player: self.player,
        }
    }

    /// How the character is referred to when told about (docs/plans/telling.md), chosen
    /// with their name before play.
    pub fn set_pronoun(&mut self, pronoun: crate::base::components::Pronoun) {
        self.give(self.player, pronoun);
    }

    /// Whether every tile is lit whatever lights stand on it: camp is above
    /// ground, by the fire (docs/plans/darkness.md), and the bench's arena
    /// measures the fight, not the dark. Sight and light ask this, not where
    /// the player is, so they need not know the places a dive goes.
    pub fn daylit(&self) -> bool {
        self.lit_everywhere || self.place == crate::base::dive::Place::Camp
    }

    /// Lifts the camp's first-dive fix: for the bench and tests that start a game and then
    /// take any entrance or phase. Content lifts it for everyone by dropping `first_dive`.
    pub fn lift_first_dive(&mut self) {
        self.kept.first_dive_fixed = false;
    }

    /// A state with nothing in it yet: the given map, streams, content and
    /// place, every other field as a fresh game has it.
    #[expect(
        clippy::too_many_arguments,
        reason = "the constructor of the whole state; each is a field or the assembly's table"
    )]
    pub fn empty(
        seed: u64,
        map: Map,
        rngs: Rngs,
        blueprints: Blueprints,
        place: crate::base::dive::Place,
        first_phase: String,
        events: EventRegistry,
        routing: Routing,
    ) -> Self {
        Self {
            world: World::new(),
            memory: Memory::unseen(&map),
            stands: Stands::default(),
            map,
            log: MessageLog::default(),
            rngs,
            commands: VecDeque::new(),
            set_off: VecDeque::new(),
            turn: crate::base::turn::Turn::default(),
            reaping: Vec::new(),
            events,
            routing,
            blueprints,
            player: Entity::DANGLING,
            seed,
            now: Tick::default(),
            timers: Timers::default(),
            game_over: false,
            last_hurt: None,
            resting: false,
            last_rest: None,
            death: None,
            next_spawn_seq: 0,
            explore_items: ExploreItems::default(),
            explore_slivers: false,
            place,
            dives: 0,
            phase: first_phase,
            kept: Kept::default(),
            baseline: false,
            lit_everywhere: false,
            vaults: Vec::new(),
            halls: Vec::new(),
            fx: Vec::new(),
            given: crate::base::content::Content::default(),
        }
    }

    /// What registration gives a thing about to be spawned from `builder`: the next `SpawnSeq`,
    /// and `Energy(0)` if it has a `Speed`, so it can act on the tick it appears.
    fn registration(&mut self, builder: &hecs::EntityBuilder) -> hecs::EntityBuilder {
        let mut parts = hecs::EntityBuilder::new();
        parts.add(SpawnSeq(self.next_spawn_seq));
        self.next_spawn_seq += 1;
        if builder.has::<Speed>() {
            parts.add(Energy(0));
        }
        parts
    }

    /// An owner's held things, registered depth-first after it, matching save order.
    fn register(&mut self, entity: Entity) {
        let seq = SpawnSeq(self.next_spawn_seq);
        self.next_spawn_seq += 1;
        // Inserting into an entity spawned just before cannot fail.
        if self.world.satisfies::<&Speed>(entity) {
            self.give_all(entity, (seq, Energy(0)));
        } else {
            self.give(entity, seq);
        }
        for item in holding::attached(self.reads(), entity) {
            self.register(item);
        }
    }
}
