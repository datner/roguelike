//! `GameState`, the message log, and `render_view`, which turns what the player knows into a `Grid<Cell>`.

use std::collections::VecDeque;

use hecs::{Entity, World};

use crate::blueprint::{BlueprintError, Blueprints};
use crate::command::Command;
use crate::entity::{Energy, Position, SpawnSeq, Speed};
use crate::event::EventRegistry;
use crate::explore::ExploreItems;
use crate::holding;
use crate::map::{Grid, Map};
use crate::rng::Rngs;
use crate::time::{Tick, Timers};

mod log;
mod mutation;
mod populate;
mod read;
mod render;

pub(crate) use log::Stamp;
pub use log::{LineClass, LineKind, Mark, MessageLog, Source};
pub use read::{EntityView, Reads};
pub use render::{INTENT_BG, TELEGRAPH_BG, figure_cell, render_view};
pub(crate) use render::{creatures, glyph_of, mounted, render_ground};

/// Closest a creature may start to the player, in steps.
pub const CREATURE_MIN_DISTANCE: i32 = 12;
/// How far from its anchor, in walking steps, a group's members may stand.
pub const GROUP_RADIUS: i32 = 4;

/// Arrows the player starts with in their quiver.
pub const STARTING_ARROWS: usize = 12;
/// Arrows in a creature's quiver when it is placed on a floor, drawn.
const CREATURE_ARROWS: std::ops::RangeInclusive<usize> = 3..=8;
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
    #[serde(with = "crate::save::saved_grid")]
    pub visible: Grid<bool>,
    /// Tiles in line of the player out to `fov::FAR`, nothing opaque between:
    /// by symmetry, the tiles from which the player is in line too. What every
    /// creature's sight starts from (ADR 0041).
    #[serde(with = "crate::save::saved_grid")]
    pub los: Grid<bool>,
    /// Tiles some light reaches this turn (`light::lit_tiles` of every source).
    #[serde(with = "crate::save::saved_grid")]
    pub lit: Grid<bool>,
    /// Tiles the player has ever seen; their terrain is remembered.
    #[serde(with = "crate::save::saved_grid")]
    pub seen: Grid<bool>,
    /// The item last seen on each tile, drawn dimmed while out of view.
    /// Refreshed only for visible tiles, so it goes stale like the
    /// player's memory would.
    #[serde(with = "crate::save::saved_grid")]
    pub remembered_items: Grid<Option<crate::entity::Appearance>>,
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
pub(crate) struct Kept {
    /// The keys of the hints this character, and the lineage before them, has been
    /// shown (`hint.rs`). Saved, and written into the `Record`.
    pub(crate) hints: std::collections::BTreeSet<String>,
    /// Relic blueprint names (`Made`) this character brought home, oldest first, each once. Saved, and written into the `Record`.
    pub(crate) brought_home: Vec<String>,
    /// The guardians this lineage has met on a bottom (`bottom.rs`), by blueprint name. Saved,
    /// and written into the `Record`.
    pub(crate) met_guardians: std::collections::BTreeSet<String>,
    /// The relics any life of this lineage brought home (`Record.brought_home`), by blueprint
    /// name. Saved; `brought_home` stays this life's only.
    pub(crate) known_relics: std::collections::BTreeSet<String>,
    /// The camp's `first_dive` still binds this character: they are a lineage's first and have
    /// not yet come home from a dive. Saved; cleared where a dive ends at camp.
    pub(crate) first_dive_fixed: bool,
    /// The dive in progress has reached a way-landing or a bottom: coming home from it turns
    /// the phase (`dive::ascend`). Reset at floor 1, cleared at camp. Saved.
    #[serde(default)]
    pub(crate) reached_landing: bool,
    /// The way-landings this character has fixed with a hold (`fix.rs`), as (dungeon, floor).
    /// Saved, never written into the `Record`: a hold dies with its character.
    pub(crate) held: std::collections::BTreeSet<(String, u32)>,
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
    #[serde(with = "crate::save::saved_grid")]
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
    pub(crate) turn: crate::action::Turn,
    /// Creatures marked `Dead` whose despawn waits for the queue to drain
    /// (`apply_commands` flushes it in push order), so every queued command
    /// still names a live id. Empty between turns, never saved.
    #[serde(skip)]
    pub(crate) reaping: Vec<Entity>,
    #[serde(skip)]
    pub(crate) events: EventRegistry,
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
    pub(crate) death: Option<crate::view::DeathView>,
    /// What the player sees now and remembers of this floor.
    pub memory: Memory,
    pub(crate) next_spawn_seq: u64,
    /// What auto-explore does on reaching a floor item. A player setting,
    /// but it decides actions, so it is game state and saved.
    pub explore_items: ExploreItems,
    /// Whether auto-explore has ended its first pass on this floor, which
    /// leaves slivers once the stairs are known: from then on it explores
    /// them too. Reset with each new floor.
    pub explore_slivers: bool,
    /// Which floor of which dive the player is on, or camp (`dive`).
    pub place: crate::dive::Place,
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
    pub(crate) vaults: Vec<crate::vault::Placed>,
    /// The halls dug on this floor (`figure::Laid`), each its disc: where a
    /// `Spot::Hall` group stands. Saved, as `vaults` are; empty in an old save.
    #[serde(default)]
    pub(crate) halls: Vec<Vec<(i32, i32)>>,
    /// Effects since the frontend last took them, for animation only:
    /// never read by the simulation, never saved (ADR 0022).
    #[serde(skip)]
    pub(crate) fx: Vec<crate::fx::Fx>,
    /// What the lineage has grown at camp (docs/specs/camp-generation.md, The stored camp),
    /// which a homecoming builds the camp floor from. Never saved: the lineage file keeps it,
    /// and a loaded game takes it from there (`set_camp_layout`).
    #[serde(skip)]
    pub(crate) camp_layout: crate::camp::CampLayout,
}

/// The player field's skipped default: the save envelope sets the real one.
fn dangling() -> Entity {
    Entity::DANGLING
}

impl GameState {
    /// The player's view, for perception (ADR 0038).
    pub(crate) fn sight(&self) -> crate::fov::Sight<'_> {
        crate::fov::Sight {
            reads: self.reads(),
            map: &self.map,
            visible: &self.memory.visible,
            los: &self.memory.los,
            lit: &self.memory.lit,
            player: self.player,
        }
    }

    /// The first floor of the first dungeon (`dive::build`), filled from
    /// the dungeon's spawn table by the spawn stream.
    pub fn new(seed: u64, blueprints: Blueprints) -> Result<Self, BlueprintError> {
        Self::new_as(seed, blueprints, None)
    }

    /// `new`, the player starting as `origin` (a key in `data/origins.ron`;
    /// `None` for the first). The world is the same for every origin.
    pub fn new_as(
        seed: u64,
        blueprints: Blueprints,
        origin: Option<&str>,
    ) -> Result<Self, BlueprintError> {
        Self::new_in_lineage(seed, blueprints, origin, &[])
    }

    /// `new_as`, finding at camp the ruins of the lineage's past lives
    /// (`records`, newest first; docs/plans/legacy.md). Records are an input
    /// like the seed: the same ones give the same game.
    pub fn new_in_lineage(
        seed: u64,
        blueprints: Blueprints,
        origin: Option<&str>,
        records: &[crate::legacy::Record],
    ) -> Result<Self, BlueprintError> {
        Self::lineage_and_camp(seed, blueprints, origin, records, &Default::default())
    }

    /// `new_in_lineage` from the whole lineage file: its lives and the camp they grew, which
    /// the camp floor is built from (docs/specs/camp-generation.md, The stored camp).
    pub fn new_of(
        seed: u64,
        blueprints: Blueprints,
        origin: Option<&str>,
        lineage: &crate::legacy::Lineage,
    ) -> Result<Self, BlueprintError> {
        Self::lineage_and_camp(seed, blueprints, origin, &lineage.records, &lineage.camp)
    }

    fn lineage_and_camp(
        seed: u64,
        blueprints: Blueprints,
        origin: Option<&str>,
        records: &[crate::legacy::Record],
        camp: &crate::camp::CampLayout,
    ) -> Result<Self, BlueprintError> {
        let mut state = Self::bare_in(seed, blueprints, origin, camp)?;
        // What an earlier life was shown, this one has seen.
        state.kept.hints.extend(
            records
                .iter()
                .flat_map(|record| record.hints.iter().cloned()),
        );
        // What an earlier life met and brought home, this one knows.
        state.kept.met_guardians.extend(
            records
                .iter()
                .flat_map(|record| record.met_guardians.iter().cloned()),
        );
        state.kept.known_relics.extend(
            records
                .iter()
                .flat_map(|record| record.brought_home.iter().cloned()),
        );
        // A lineage's first character is held to the camp's first dive.
        state.kept.first_dive_fixed = records.is_empty();
        state.populate()?;
        crate::legacy::build_ruins(&mut state, records)?;
        let deepest = crate::legacy::deepest(records);
        state.give(state.player, deepest);
        let bar = crate::legacy::bar(&state.blueprints, records);
        state.give(state.player, bar);
        Ok(state)
    }

    /// The camp a loaded game comes home to: the lineage file's, since a save never carries it.
    pub fn set_camp_layout(&mut self, layout: crate::camp::CampLayout) {
        self.camp_layout = layout;
    }

    /// How the character is referred to when told about (docs/plans/telling.md), chosen
    /// with their name before play.
    pub fn set_pronoun(&mut self, pronoun: crate::entity::Pronoun) {
        self.give(self.player, pronoun);
    }

    /// Just the starting place and the player: camp if the content has one,
    /// else the first dungeon's first floor, on its stairs up. No other
    /// entities.
    pub fn bare(seed: u64, blueprints: Blueprints) -> Result<Self, BlueprintError> {
        Self::bare_as(seed, blueprints, None)
    }

    /// Whether every tile is lit whatever lights stand on it: camp is above
    /// ground, by the fire (docs/plans/darkness.md), and the bench's arena
    /// measures the fight, not the dark. Sight and light ask this, not where
    /// the player is, so they need not know the places a dive goes.
    pub(crate) fn daylit(&self) -> bool {
        self.lit_everywhere || self.place == crate::dive::Place::Camp
    }

    /// Lifts the camp's first-dive fix: for the bench and tests that start a game and then
    /// take any entrance or phase. Content lifts it for everyone by dropping `first_dive`.
    pub fn lift_first_dive(&mut self) {
        self.kept.first_dive_fixed = false;
    }

    /// A developer's shortcut (`gui --bottom`): dives straight to a bottom
    /// and stands the player beside its guardian (`dive::to_bottom`).
    pub fn to_bottom(&mut self) -> bool {
        crate::dive::to_bottom(self)
    }

    /// `bare`, the player starting as `origin`.
    pub fn bare_as(
        seed: u64,
        blueprints: Blueprints,
        origin: Option<&str>,
    ) -> Result<Self, BlueprintError> {
        Self::bare_in(
            seed,
            blueprints,
            origin,
            &crate::camp::CampLayout::default(),
        )
    }

    /// `bare_as`, its camp grown as `layout` (the lineage's) says.
    fn bare_in(
        seed: u64,
        blueprints: Blueprints,
        origin: Option<&str>,
        layout: &crate::camp::CampLayout,
    ) -> Result<Self, BlueprintError> {
        if let Some(camp) = blueprints.camp() {
            let start = crate::dive::start(seed, camp, layout);
            let mut rngs = Rngs::new(seed, 0);
            rngs.map = start.map_stream;
            rngs.spawn = start.spawn_stream;
            let (x, y) = start.arrival;
            let mut state =
                Self::with_map(seed, rngs, start.map, Position { x, y }, blueprints, origin)?;
            state.place = crate::dive::Place::Camp;
            state.camp_layout = layout.clone();
            return Ok(state);
        }
        let dungeon = blueprints
            .first_dungeon()
            .ok_or(BlueprintError::NoDungeon)?
            .to_string();
        let found = blueprints
            .dungeon(&dungeon)
            .ok_or(BlueprintError::NoDungeon)?
            .clone();
        let phase = blueprints
            .phases()
            .first()
            .map(|phase| phase.key.clone())
            .unwrap_or_default();
        let floor = crate::dive::build(
            seed,
            &found,
            &dungeon,
            &phase,
            1,
            1,
            Some(&crate::dive::Stamp {
                vaults: blueprints.vaults(),
                rarities: blueprints.rarities(),
                first: false,
            }),
        );
        let mut rngs = Rngs::new(seed, 0);
        rngs.map = floor.map_stream;
        rngs.spawn = floor.spawn_stream;
        let (x, y) = floor.arrival;
        let mut state =
            Self::with_map(seed, rngs, floor.map, Position { x, y }, blueprints, origin)?;
        state.vaults = floor.vaults;
        state.halls = floor.halls;
        state.place = crate::dive::Place::Floor {
            dungeon,
            phase,
            dive: 1,
            floor: 1,
        };
        Ok(state)
    }

    /// A state with nothing in it yet: the given map, streams, content and
    /// place, every other field as a fresh game has it.
    fn empty(
        seed: u64,
        map: Map,
        rngs: Rngs,
        blueprints: Blueprints,
        place: crate::dive::Place,
        first_phase: String,
    ) -> Self {
        Self {
            world: World::new(),
            memory: Memory::unseen(&map),
            map,
            log: MessageLog::default(),
            rngs,
            commands: VecDeque::new(),
            set_off: VecDeque::new(),
            turn: crate::action::Turn::default(),
            reaping: Vec::new(),
            events: event_registry(),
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
            camp_layout: crate::camp::CampLayout::default(),
        }
    }

    pub(crate) fn with_map(
        seed: u64,
        rngs: Rngs,
        map: Map,
        player_at: Position,
        blueprints: Blueprints,
        origin: Option<&str>,
    ) -> Result<Self, BlueprintError> {
        // The first dungeon until the caller says where this is.
        let first_phase = blueprints
            .phases()
            .first()
            .map(|phase| phase.key.clone())
            .unwrap_or_default();
        let place = crate::dive::Place::Floor {
            dungeon: blueprints.first_dungeon().unwrap_or_default().to_string(),
            phase: first_phase.clone(),
            dive: 1,
            floor: 1,
        };
        let mut state = Self::empty(seed, map, rngs, blueprints, place, first_phase);
        state.log.push(format!("Seed: {seed}"));
        state.player = state.spawn_player(origin, player_at)?;
        state.give(state.player, crate::telling::Ledger::default());
        state.stock_quivers()?;
        crate::fov::update(&mut state);
        Ok(state)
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

/// Every event handler in the game. Handlers are code, so a loaded save
/// rebuilds this rather than persisting it.
pub(crate) fn event_registry() -> EventRegistry {
    let mut events = EventRegistry::new();
    crate::combat::register(&mut events);
    crate::spell::register(&mut events);
    crate::style::register(&mut events);
    crate::sleep::register(&mut events);
    crate::ai::register(&mut events);
    crate::laid::register(&mut events);
    crate::opportunity::register(&mut events);
    #[cfg(test)]
    crate::testkit::register(&mut events);
    events
}

#[cfg(test)]
pub(crate) mod tests;
