//! `GameState`, the message log, and `render_view`, which turns what the player knows into a `Grid<Cell>`.

use std::collections::VecDeque;

use hecs::{Entity, World};
use rand::RngExt;
use rand_pcg::Pcg64;
use serde::{Deserialize, Serialize};

use crate::action::{ActionId, VerbId};
use crate::blueprint::{BlueprintError, Blueprints};
use crate::camera::camera;
use crate::cell::{Cell, Rgb};
use crate::combat;
use crate::command::Command;
use crate::dungeon::{Encounter, Spot};
use crate::entity::{Appearance, Energy, Item, Position, Quiver, SpawnSeq, Speed};
use crate::event::EventRegistry;
use crate::explore::ExploreItems;
use crate::fov;
use crate::holding;
use crate::map::{Grid, Map, Tile, choose_spawn_position};
use crate::rng::Rngs;
use crate::spawn::{Held, Source, Spawn};
use crate::spell;
use crate::time::{Tick, Timers};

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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MessageLog {
    messages: VecDeque<String>,
    /// Why each of the newest messages happened, where it says
    /// (docs/plans/legibility.md): aligned with the end of `messages`, and
    /// never saved, so a loaded log has none.
    #[serde(skip)]
    whys: VecDeque<Option<String>>,
    /// What each of the newest messages is (`LineKind`), aligned like `whys`
    /// and never saved: a loaded log reads as `Event`s.
    #[serde(skip)]
    kinds: VecDeque<LineKind>,
    /// Lines ever pushed, never saved: a frontend that scrolls the log sees a
    /// new line by it moving, which `len` can't show once the log is full.
    #[serde(skip)]
    pushed: u64,
    /// What each of the newest lines is about and what it follows from,
    /// aligned like `whys` and never saved: a loaded log reads as `Plain`
    /// (docs/plans/log-colour.md).
    #[serde(skip)]
    marks: VecDeque<Mark>,
    /// The action being resolved, set by `bracket` for the whole of it and
    /// restored after, so a nested bracket stamps its own lines.
    #[serde(skip)]
    during: Option<Stamp>,
    /// Set by `apply_effect` while it makes an opening: whatever it logs is
    /// an `Opening`.
    #[serde(skip)]
    opening: bool,
    /// The latest line pushed under each action of the turn or under any of
    /// its causes (by number, see `Mark::parent`); cleared with the turn.
    #[serde(skip)]
    by_action: Vec<(ActionId, u64)>,
    /// Lasting effects (their `SpawnSeq`) against the line that opened them.
    #[serde(skip)]
    threads: Vec<(u64, u64)>,
}

/// What a log line is about, decided at push time from the action that
/// resolves (docs/plans/log-colour.md); the gui alone gives it a colour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LineClass {
    #[default]
    Plain,
    /// Harm to the player.
    Hurt,
    /// Harm to anyone else.
    Struck,
    /// A blow that did not land, either side.
    Missed,
    /// An opening made: stagger, reeling, off-balance.
    Opening,
    /// An effect starts or ends.
    Status,
    Death,
    Growth,
    Hint,
}

/// A line's place in the cause chain. A line's number is `pushed` as it
/// stood after the line was pushed (the newest line's is `pushed()`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mark {
    pub class: LineClass,
    /// The number of the line this one follows from; `None` starts a chain.
    pub parent: Option<u64>,
    /// Set off as a reaction (a riposte) to the line it follows.
    pub reaction: bool,
    /// The glyph and colour of whoever started the chain (or the reactor, for
    /// a reaction's first line); `None` where nothing with a look did.
    pub glyph: Option<(char, Rgb)>,
    /// The number of the line that opened the effect this line comes from.
    pub lasting: Option<u64>,
}

/// What `bracket` tells the log about the action it resolves.
#[derive(Debug, Clone)]
pub(crate) struct Stamp {
    pub id: ActionId,
    /// Its causes, nearest first.
    pub ancestors: Vec<ActionId>,
    pub verb: VerbId,
    /// Whether the player is what it acts on.
    pub to_player: bool,
    /// The nearest of it and its causes that was set off as a reaction: it
    /// and all it causes are the reaction's.
    pub reaction_root: Option<ActionId>,
    /// The root actor's, read now so a dead actor still has one.
    pub root_glyph: Option<(char, Rgb)>,
    /// The reaction root's actor's.
    pub reactor_glyph: Option<(char, Rgb)>,
    /// The `SpawnSeq` of the effect this action is the doing of, if it is.
    pub lasting: Option<u64>,
}

/// What a log line is, for a frontend to draw: most are `Event`s, plain; a
/// `Growth` line (a skill's rise, an inspiration, a style's lesson) is drawn
/// bright, so the player finds it (docs/plans/growth-felt.md). A `Hint` line
/// (`hint.rs`) explains a thing the first time it happens, drawn quiet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LineKind {
    #[default]
    Event,
    Growth,
    Hint,
}

/// Logs are the same when their messages are: the whys are for now.
impl PartialEq for MessageLog {
    fn eq(&self, other: &Self) -> bool {
        self.messages == other.messages
    }
}

impl MessageLog {
    /// How many lines are kept.
    pub fn len(&self) -> usize {
        self.messages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    /// How many lines were ever pushed (not saved): it moves with each new one.
    pub fn pushed(&self) -> u64 {
        self.pushed
    }

    pub fn push(&mut self, message: impl Into<String>) {
        self.push_why(message, None);
    }

    /// `push`, with why it happened.
    pub fn push_with(&mut self, message: impl Into<String>, why: impl Into<String>) {
        self.push_why(message, Some(why.into()));
    }

    /// `push`, of a given kind.
    pub fn push_kind(&mut self, message: impl Into<String>, kind: LineKind) {
        self.push_line(message, None, kind);
    }

    fn push_why(&mut self, message: impl Into<String>, why: Option<String>) {
        self.push_line(message, why, LineKind::Event);
    }

    /// Runs `bracket`: the stamp for what resolves now, and the one before.
    pub(crate) fn stamp(&mut self, stamp: Option<Stamp>) -> Option<Stamp> {
        std::mem::replace(&mut self.during, stamp)
    }

    /// While `apply_effect` makes an opening, its lines are `Opening`s.
    pub(crate) fn making_opening(&mut self, on: bool) {
        self.opening = on;
    }

    /// Remembers that the newest line opened the effect `seq`.
    pub(crate) fn opened(&mut self, seq: u64) {
        if self.pushed > 0 {
            self.threads.push((seq, self.pushed));
        }
    }

    /// The turn is over: its actions' ids mean nothing now.
    pub(crate) fn end_turn(&mut self) {
        self.by_action.clear();
    }

    fn mark_for(&self, kind: LineKind, number: u64) -> Mark {
        let kept = match kind {
            LineKind::Growth => Some(LineClass::Growth),
            LineKind::Hint => Some(LineClass::Hint),
            LineKind::Event => None,
        };
        let opening = self.opening.then_some(LineClass::Opening);
        let Some(stamp) = &self.during else {
            return Mark {
                class: kept.or(opening).unwrap_or_default(),
                ..Mark::default()
            };
        };
        let class = match stamp.verb.0 {
            "Damage" if stamp.to_player => LineClass::Hurt,
            "Damage" => LineClass::Struck,
            "Strike" => LineClass::Missed,
            "ApplyEffect" | "ExpireEffect" => LineClass::Status,
            "Die" => LineClass::Death,
            _ => LineClass::Plain,
        };
        let follows = |id: ActionId| {
            self.by_action
                .iter()
                .find(|&&(action, _)| action == id)
                .map(|&(_, line)| line)
        };
        let own = follows(stamp.id);
        let parent = own.or_else(|| stamp.ancestors.iter().find_map(|&id| follows(id)));
        let glyph = if parent.is_none() {
            stamp.root_glyph
        } else if stamp
            .reaction_root
            .is_some_and(|root| follows(root).is_none())
        {
            stamp.reactor_glyph
        } else {
            None
        };
        let oldest = number.saturating_sub(499);
        let lasting = stamp.lasting.and_then(|seq| {
            self.threads
                .iter()
                .rev()
                .find(|&&(opened, line)| opened == seq && line >= oldest)
                .map(|&(_, line)| line)
        });
        Mark {
            class: kept.or(opening).unwrap_or(class),
            parent,
            reaction: stamp.reaction_root.is_some(),
            glyph,
            lasting,
        }
    }

    /// A line with the mark given, as if a resolving action had stamped it:
    /// lets `front`'s tests draw a thread without playing the fight.
    pub fn push_marked(&mut self, message: impl Into<String>, why: Option<&str>, mark: Mark) {
        self.push_line(message, why.map(str::to_string), LineKind::Event);
        if let Some(last) = self.marks.back_mut() {
            *last = mark;
        }
    }

    fn push_line(&mut self, message: impl Into<String>, why: Option<String>, kind: LineKind) {
        // A loaded log has its messages but a `pushed` of 0 (never saved):
        // count what it holds as pushed, so line numbers stay above the
        // oldest kept line and the cap's `oldest` below can't underflow.
        self.pushed = self.pushed.max(self.messages.len() as u64);
        let mark = self.mark_for(kind, self.pushed + 1);
        self.messages.push_back(message.into());
        self.whys.push_back(why);
        self.kinds.push_back(kind);
        self.marks.push_back(mark);
        self.pushed += 1;
        if let Some(stamp) = &self.during {
            for id in std::iter::once(stamp.id).chain(stamp.ancestors.iter().copied()) {
                match self.by_action.iter_mut().find(|(action, _)| *action == id) {
                    Some(entry) => entry.1 = self.pushed,
                    None => self.by_action.push((id, self.pushed)),
                }
            }
        }
        // Scroll-back (docs/plans/log-scroll.md) reaches what is kept here; a
        // saved log is a list of strings, so the cap needs no format bump.
        if self.messages.len() > 500 {
            if self.whys.len() >= self.messages.len() {
                self.whys.pop_front();
            }
            if self.kinds.len() >= self.messages.len() {
                self.kinds.pop_front();
            }
            if self.marks.len() >= self.messages.len() {
                self.marks.pop_front();
            }
            self.messages.pop_front();
            let oldest = self.pushed - self.messages.len() as u64 + 1;
            self.threads.retain(|&(_, line)| line >= oldest);
        }
    }

    /// Most recent message first.
    pub fn recent(&self, n: usize) -> impl Iterator<Item = &String> {
        self.messages.iter().rev().take(n)
    }

    /// Most recent message first, each with its why, if it has one.
    pub fn recent_with_why(&self, n: usize) -> impl Iterator<Item = (&String, Option<&str>)> {
        let whys = self
            .whys
            .iter()
            .rev()
            .map(Option::as_deref)
            .chain(std::iter::repeat(None));
        self.messages.iter().rev().zip(whys).take(n)
    }

    /// Most recent message first, each with its why and its kind.
    pub fn recent_with_kind(
        &self,
        n: usize,
    ) -> impl Iterator<Item = (&String, Option<&str>, LineKind)> {
        let kinds = self
            .kinds
            .iter()
            .rev()
            .copied()
            .chain(std::iter::repeat(LineKind::Event));
        self.recent_with_why(usize::MAX)
            .zip(kinds)
            .map(|((line, why), kind)| (line, why, kind))
            .take(n)
    }

    /// Most recent message first, each with its why, its kind and its mark
    /// (a line without one, from a loaded log, is `Plain` with no thread).
    pub fn recent_with_mark(
        &self,
        n: usize,
    ) -> impl Iterator<Item = (&String, Option<&str>, LineKind, Mark)> {
        let marks = self
            .marks
            .iter()
            .rev()
            .copied()
            .chain(std::iter::repeat(Mark::default()));
        self.recent_with_kind(usize::MAX)
            .zip(marks)
            .map(|((line, why, kind), mark)| (line, why, kind, mark))
            .take(n)
    }
}

pub struct GameState {
    pub(crate) world: World,
    pub map: Map,
    pub log: MessageLog,
    /// One stream per subsystem (ADR 0005).
    pub rngs: Rngs,
    pub(crate) commands: VecDeque<Command>,
    /// What an action sets off (a riposte): taken only once `commands` is
    /// drained, so it resolves after the action's last entry and finds what
    /// the action left (ADR 0036). Never saved: empty between turns.
    pub(crate) set_off: VecDeque<Command>,
    /// The actions the turn being resolved has caused (ADR 0037); empty
    /// between turns, never saved.
    pub(crate) turn: crate::action::Turn,
    /// Creatures marked `Dead` whose despawn waits for the queue to drain
    /// (`apply_commands` flushes it in push order), so every queued command
    /// still names a live id. Empty between turns, never saved.
    pub(crate) reaping: Vec<Entity>,
    pub(crate) events: EventRegistry,
    pub blueprints: Blueprints,
    pub(crate) player: Entity,
    pub seed: u64,
    /// The global clock (ADR 0006).
    pub now: Tick,
    pub timers: Timers,
    /// Set when the player dies; the scheduler stops and input is ignored.
    pub game_over: bool,
    /// What last hurt the player, as it reads ("the goblin's blow"), and by
    /// how much: what a death names (docs/plans/legibility.md). The third is whether it was a fall, the fourth whether it was a bleed. Not saved.
    pub(crate) last_hurt: Option<(String, i32, bool, bool)>,
    /// Whether a turn of rest (`rest::rest_step`) is being taken, and the turn
    /// the last one ended: what a death says of rest (`DeathView`). Not saved.
    pub(crate) resting: bool,
    pub(crate) last_rest: Option<u64>,
    /// How the player died, once they have. Not saved: a dead character's
    /// save is gone.
    pub(crate) death: Option<crate::view::DeathView>,
    /// Tiles the player sees now: the visible set, as one flag per tile.
    /// Recomputed once per player turn (`Command::UpdateFov`), never per
    /// actor (ADR 0007).
    pub visible: Grid<bool>,
    /// Tiles the player has ever seen; their terrain is remembered.
    pub seen: Grid<bool>,
    /// The item last seen on each tile, drawn dimmed while out of view.
    /// Refreshed only for visible tiles, so it goes stale like the
    /// player's memory would.
    pub remembered_items: Grid<Option<Appearance>>,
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
    /// Look only, never saved: draw under `Palette::BASELINE` whatever the
    /// phase grades, so a shot of light shows a light's own tint. A shot sets it.
    pub baseline: bool,
    /// The vaults stamped on this floor (`vault.rs`): their things are placed, and their
    /// footprints kept clear of encounters. Saved.
    pub(crate) vaults: Vec<crate::vault::Placed>,
    /// Effects since the frontend last took them, for animation only:
    /// never read by the simulation, never saved (ADR 0022).
    pub(crate) fx: Vec<crate::fx::Fx>,
}

impl GameState {
    /// The player's view, for perception (ADR 0038).
    pub(crate) fn sight(&self) -> crate::fov::Sight<'_> {
        crate::fov::Sight {
            world: &self.world,
            map: &self.map,
            visible: &self.visible,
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
        let mut state = Self::bare_as(seed, blueprints, origin)?;
        // What an earlier life was shown, this one has seen.
        state.hints.extend(
            records
                .iter()
                .flat_map(|record| record.hints.iter().cloned()),
        );
        // What an earlier life met and brought home, this one knows.
        state.met_guardians.extend(
            records
                .iter()
                .flat_map(|record| record.met_guardians.iter().cloned()),
        );
        state.known_relics.extend(
            records
                .iter()
                .flat_map(|record| record.brought_home.iter().cloned()),
        );
        // A lineage's first character is held to the camp's first dive.
        state.first_dive_fixed = records.is_empty();
        state.populate()?;
        crate::legacy::build_ruins(&mut state, records)?;
        let deepest = crate::legacy::deepest(records);
        state.give(state.player, deepest);
        let bar = crate::legacy::bar(&state.blueprints, records);
        state.give(state.player, bar);
        Ok(state)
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

    /// Lifts the camp's first-dive fix: for the bench and tests that start a game and then
    /// take any entrance or phase. Content lifts it for everyone by dropping `first_dive`.
    pub fn lift_first_dive(&mut self) {
        self.first_dive_fixed = false;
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
        if let Some(camp) = blueprints.camp() {
            let start = crate::dive::start(seed, camp);
            let mut rngs = Rngs::new(seed, 0);
            rngs.map = start.map_stream;
            rngs.spawn = start.spawn_stream;
            let (x, y) = start.arrival;
            let mut state =
                Self::with_map(seed, rngs, start.map, Position { x, y }, blueprints, origin)?;
            state.place = crate::dive::Place::Camp;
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
        state.place = crate::dive::Place::Floor {
            dungeon,
            phase,
            dive: 1,
            floor: 1,
        };
        Ok(state)
    }

    /// Arrows in the player's quiver at the start: a bow is no use without,
    /// and no RNG is drawn, so seeded worlds are unchanged by it.
    pub(crate) fn stock_quivers(&mut self) -> Result<(), BlueprintError> {
        self.stock_quivers_of(self.player, STARTING_ARROWS)
    }

    fn quivers_of(&self, holder: Entity) -> Vec<Entity> {
        crate::equipment::equipped(&self.world, holder)
            .into_iter()
            .map(|(item, _)| item)
            .filter(|&item| self.world.satisfies::<&Quiver>(item))
            .collect()
    }

    /// `count` arrows in each quiver `holder` wears.
    pub(crate) fn stock_quivers_of(
        &mut self,
        holder: Entity,
        count: usize,
    ) -> Result<(), BlueprintError> {
        for quiver in self.quivers_of(holder) {
            for _ in 0..count {
                self.spawn(Spawn::blueprint("Arrow").carried_by(quiver))?;
            }
        }
        Ok(())
    }

    pub(crate) fn populate(&mut self) -> Result<(), BlueprintError> {
        let Ok(from) = self
            .world
            .get::<&Position>(self.player)
            .map(|pos| (pos.x, pos.y))
        else {
            return Ok(());
        };
        let crate::dive::Place::Floor {
            dungeon,
            phase,
            floor,
            dive,
            ..
        } = &self.place
        else {
            // `first_dive_fixed` is set only for a lineage's first character and
            // cleared on coming home, so the one-armed man is met once.
            let first = self.first_dive_fixed;
            let lines = self
                .blueprints
                .camp()
                .map(|camp| camp.arrival_lines(first))
                .unwrap_or_default();
            for line in lines {
                self.log.push(line);
            }
            return Ok(());
        };
        let (floor, phase, dive, dungeon_key) = (*floor, phase.clone(), *dive, dungeon.clone());
        let Some(dungeon) = self.blueprints.dungeon(&dungeon_key).cloned() else {
            return Ok(());
        };
        // A placed vault's things stand where its layout put them, before any encounter.
        let things: Vec<_> = self
            .vaults
            .iter()
            .enumerate()
            .flat_map(|(group, placed)| {
                placed
                    .things
                    .iter()
                    .map(move |(at, thing)| (group, *at, thing.clone()))
            })
            .collect();
        let here = crate::find::Here {
            dungeon: dungeon_key.clone(),
            floor,
            phase: phase.clone(),
        };
        for (group, (x, y), thing) in things {
            let spawned = if let Some(name) = &thing.blueprint {
                self.spawn(Spawn::blueprint(name).at(x, y))?
            } else if let Some(roll) = &thing.find {
                let Some(found) =
                    crate::find::found(self, &here, roll.least.as_deref(), &roll.tags, (x, y))
                else {
                    continue;
                };
                if thing.offered {
                    let group = u32::try_from(group).unwrap_or(u32::MAX);
                    self.give(found, crate::entity::Offered(group));
                }
                found
            } else {
                continue;
            };
            if thing.asleep && self.world.satisfies::<&crate::entity::Sleeps>(spawned) {
                self.give(spawned, crate::entity::Dozing);
            }
        }
        for encounter in dungeon
            .encounters
            .iter()
            .filter(|e| e.stands_on(&dungeon, &phase, floor))
        {
            for _ in 0..encounter.on_floor(floor) {
                if !self.place(encounter, from)? {
                    break;
                }
            }
        }
        // After the creatures, so adding items leaves their placement alone;
        // named finds after the rest, likewise.
        let here: Vec<_> = dungeon
            .items
            .iter()
            .filter(|scatter| scatter.stands_on(&dungeon, &phase, floor))
            .collect();
        let any = here
            .iter()
            .filter(|scatter| scatter.blueprint.is_none())
            .map(|scatter| scatter.on_floor(floor))
            .sum();
        if self.blueprints.finds().is_empty() {
            self.scatter_items(self.blueprints.items(), any, from)?;
        } else {
            let here = crate::find::Here {
                dungeon: dungeon_key.clone(),
                floor,
                phase: phase.clone(),
            };
            self.scatter_with(any, from, |state, at| {
                crate::find::found(state, &here, None, &[], at);
                Ok(())
            })?;
        }
        for scatter in here {
            if let Some(id) = scatter
                .blueprint
                .as_ref()
                .and_then(|b| self.blueprints.id(b))
            {
                self.scatter_items(vec![id], scatter.on_floor(floor), from)?;
            }
        }
        // Fixtures last of all, on the map stream, so everything drawn before them stays put.
        for fixture in dungeon.fixtures.iter().filter(|f| f.in_phase(&phase)) {
            for _ in 0..fixture.on_floor(floor) {
                let mut taken = self.occupied();
                taken.extend(
                    self.vaults
                        .iter()
                        .flat_map(|placed| placed.footprint.iter().copied()),
                );
                let spots: Vec<(i32, i32)> = fixture
                    .at
                    .candidates(&self.map)
                    .into_iter()
                    .filter(|at| !taken.contains(at))
                    .collect();
                if spots.is_empty() {
                    break;
                }
                let (x, y) = spots[self.rngs.map.random_range(0..spots.len())];
                self.spawn(Spawn::blueprint(&fixture.blueprint).at(x, y))?;
            }
        }
        // The place's words, then what a visitor notices of the floor's creatures. The telling
        // reads the world and draws from a local generator on the TELLING stream, seeded from
        // the floor's address, so it moves no shared stream.
        let mut line = dungeon.arrival;
        let mut rng = Pcg64::new(
            u128::from(crate::dive::floor_seed(
                self.seed,
                &dungeon_key,
                &phase,
                dive,
                floor,
            )),
            crate::rng::stream::TELLING,
        );
        let seed = rng.random_range(0..u64::MAX);
        let told = crate::telling::traces::tell(
            self.blueprints.telling(),
            &crate::telling::facts::of_arrival(self),
            &crate::telling::Speaker::visitor(),
            seed,
        )
        .text();
        if !told.is_empty() {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&told);
        }
        self.log.push(line);
        Ok(())
    }

    /// One group of `encounter`: an anchor drawn on a free tile at least
    /// `CREATURE_MIN_DISTANCE` from `from`, then its members on the free
    /// tiles nearest the anchor, in the order listed (`dungeon::gather`).
    /// Members that don't fit within `GROUP_RADIUS` are dropped. False when
    /// the floor has no room for an anchor, so the caller stops.
    pub(crate) fn place(
        &mut self,
        encounter: &Encounter,
        from: (i32, i32),
    ) -> Result<bool, BlueprintError> {
        let mut occupied = self.occupied();
        // A vault is arranged by hand: no encounter stands in one (docs/plans/vaults.md).
        occupied.extend(
            self.vaults
                .iter()
                .flat_map(|placed| placed.footprint.iter().copied()),
        );
        // A spot with no free candidate on this floor falls back to open
        // ground, so a dungeon without doors can still list a door group.
        let spot: Vec<(i32, i32)> = encounter
            .at
            .candidates(&self.map)
            .into_iter()
            .filter(|&(x, y)| {
                (x - from.0).abs().max((y - from.1).abs()) >= CREATURE_MIN_DISTANCE
                    && !occupied.contains(&(x, y))
            })
            .collect();
        let anchor = if encounter.at == Spot::Open || spot.is_empty() {
            choose_spawn_position(
                &self.map,
                &occupied,
                from,
                CREATURE_MIN_DISTANCE,
                &mut self.rngs.spawn,
            )
        } else {
            Some(spot[self.rngs.spawn.random_range(0..spot.len())])
        };
        let Some(anchor) = anchor else {
            return Ok(false);
        };
        let lineup: Vec<&str> = encounter.lineup().collect();
        let far_enough = |(x, y): (i32, i32)| {
            (x - from.0).abs().max((y - from.1).abs()) >= CREATURE_MIN_DISTANCE
        };
        let tiles = crate::dungeon::gather(
            &self.map,
            anchor,
            |at| far_enough(at) && !occupied.contains(&at),
            lineup.len(),
            GROUP_RADIUS,
        );
        for (blueprint, (x, y)) in lineup.into_iter().zip(tiles) {
            let creature = self.spawn(Spawn::blueprint(blueprint).at(x, y))?;
            if encounter.asleep && self.world.satisfies::<&crate::entity::Sleeps>(creature) {
                self.give(creature, crate::entity::Dozing);
            }
            // An archer's quiver comes with a few arrows, drawn after its
            // placement, so creatures placed before it stay put.
            if !self.quivers_of(creature).is_empty() {
                let arrows = self.rngs.spawn.random_range(CREATURE_ARROWS);
                self.stock_quivers_of(creature, arrows)?;
            }
        }
        Ok(true)
    }

    fn occupied(&self) -> Vec<(i32, i32)> {
        self.world
            .query::<&Position>()
            .iter()
            .map(|pos| (pos.x, pos.y))
            .collect()
    }

    /// `count` items, each picked from `pool`, away from `from`.
    fn scatter_items(
        &mut self,
        pool: Vec<crate::blueprint::BlueprintId>,
        count: usize,
        from: (i32, i32),
    ) -> Result<(), BlueprintError> {
        if pool.is_empty() {
            return Ok(());
        }
        self.scatter_with(count, from, |state, (x, y)| {
            let id = pool[state.rngs.spawn.random_range(0..pool.len())];
            state.spawn(Spawn::id(id).at(x, y)).map(|_| ())
        })
    }

    /// `count` items, a position found first and then each put there by `place`, both on the
    /// spawn stream; a place that spawns nothing leaves the position empty.
    fn scatter_with(
        &mut self,
        count: usize,
        from: (i32, i32),
        mut place: impl FnMut(&mut GameState, (i32, i32)) -> Result<(), BlueprintError>,
    ) -> Result<(), BlueprintError> {
        for _ in 0..count {
            let occupied: Vec<(i32, i32)> = self
                .world
                .query::<&Position>()
                .iter()
                .map(|pos| (pos.x, pos.y))
                .collect();
            let Some((x, y)) = choose_spawn_position(
                &self.map,
                &occupied,
                from,
                ITEM_MIN_DISTANCE,
                &mut self.rngs.spawn,
            ) else {
                break;
            };
            place(self, (x, y))?;
        }
        Ok(())
    }

    pub(crate) fn with_map(
        seed: u64,
        rngs: Rngs,
        map: Map,
        player_at: Position,
        blueprints: Blueprints,
        origin: Option<&str>,
    ) -> Result<Self, BlueprintError> {
        let unseen = Grid::new(map.width, map.height, false);
        let no_items = Grid::new(map.width, map.height, None);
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

        let mut log = MessageLog::default();
        log.push(format!("Seed: {seed}"));

        let mut state = Self {
            world: World::new(),
            map,
            log,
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
            visible: unseen.clone(),
            seen: unseen,
            remembered_items: no_items,
            next_spawn_seq: 0,
            explore_items: ExploreItems::default(),
            explore_slivers: false,
            place,
            dives: 0,
            phase: first_phase,
            hints: std::collections::BTreeSet::new(),
            brought_home: Vec::new(),
            met_guardians: std::collections::BTreeSet::new(),
            known_relics: std::collections::BTreeSet::new(),
            first_dive_fixed: false,
            baseline: false,
            vaults: Vec::new(),
            fx: Vec::new(),
        };
        state.player = state.spawn_player(origin, player_at)?;
        state.give(state.player, crate::telling::Ledger::default());
        state.stock_quivers()?;
        fov::update(&mut state);
        Ok(state)
    }

    /// Creates what `spawn` describes and registers it and its equipment with
    /// the scheduler: a `SpawnSeq` each, for tie-breaking and save order,
    /// and, for anything with a `Speed`, `Energy(0)` so it can act on the
    /// tick it appears. The only way to create entities (ADR 0008); clippy
    /// rejects `World::spawn` elsewhere in `game`.
    pub(crate) fn spawn(&mut self, mut spawn: Spawn) -> Result<Entity, BlueprintError> {
        let entity = match spawn.source {
            Source::Blueprint(name) => {
                let id = self
                    .blueprints
                    .id(&name)
                    .ok_or(BlueprintError::UnknownBlueprint(name))?;
                self.blueprints.spawn_id(&mut self.world, id)?
            }
            Source::Id(id) => self.blueprints.spawn_id(&mut self.world, id)?,
            #[cfg(any(test, feature = "testing"))]
            Source::Blank => self.spawn_blank(),
        };
        // Extras go in before registration, so a `Speed` among them counts.
        self.give_all(entity, spawn.components.build());
        self.register(entity);
        #[cfg(test)]
        self.give_all(entity, spawn.overrides.build());
        crate::health::start(self, entity);
        crate::rest::start(self, entity);
        crate::laid::start(self, entity);

        let world = &mut self.world;
        match spawn.held {
            Some(Held::Attached(owner)) => holding::attach(world, owner, entity),
            #[cfg(test)]
            Some(Held::Equipped(owner, part)) => holding::put_on(world, owner, entity, part),
            Some(Held::Carried(owner)) => holding::stow(world, owner, entity),
            None => {}
        }
        Ok(entity)
    }

    /// Writes `component` onto `entity`, replacing one of its type: the
    /// checked way to change an entity outside `Spawn`. A gone entity is a
    /// bug (a stale id is a queued command's to skip before it gets here), so
    /// a test or debug build stops on it; a release build does nothing rather
    /// than panic. `give_all` is the same for a tuple or a built bundle.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked write: existence is asserted here"
    )]
    pub(crate) fn give<C: hecs::Component>(&mut self, entity: Entity, component: C) {
        debug_assert!(self.world.contains(entity), "give to a gone entity");
        let _ = self.world.insert_one(entity, component);
    }

    /// `give` for several components at once (a tuple, or `EntityBuilder::build`).
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked bundle write: existence is asserted here"
    )]
    pub(crate) fn give_all(&mut self, entity: Entity, bundle: impl hecs::DynamicBundle) {
        debug_assert!(self.world.contains(entity), "give to a gone entity");
        let _ = self.world.insert(entity, bundle);
    }

    /// `entity`'s component of type `T`, taken off it if it has one. `None`
    /// when the entity is gone or never had it: for a queued effect that may
    /// outlive its target. Where absence is not expected, a caller that needs
    /// the value says what it means with `expect`.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked take: absence is an Option, not a discard"
    )]
    pub(crate) fn take<T: hecs::Component>(&mut self, entity: Entity) -> Option<T> {
        self.world.remove_one::<T>(entity).ok()
    }

    /// Drops `entity`'s `T` if it has one: `take` for when the value is not
    /// wanted and absence is expected.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked forget: absence is expected"
    )]
    pub(crate) fn forget<T: hecs::Component>(&mut self, entity: Entity) {
        let _ = self.world.remove_one::<T>(entity);
    }

    /// Despawns `entity` if it still exists: for what may already be gone.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one checked despawn: absence is expected"
    )]
    pub(crate) fn drop_entity(&mut self, entity: Entity) {
        if self.world.contains(entity) {
            let _ = self.world.despawn(entity);
        }
    }

    /// Owner first, then its equipment depth-first, matching save order.
    fn register(&mut self, entity: Entity) {
        let seq = SpawnSeq(self.next_spawn_seq);
        self.next_spawn_seq += 1;
        // Inserting into an entity spawned just before cannot fail.
        if self.world.satisfies::<&Speed>(entity) {
            self.give_all(entity, (seq, Energy(0)));
        } else {
            self.give(entity, seq);
        }
        for item in holding::attached(&self.world, entity) {
            self.register(item);
        }
    }

    #[cfg(any(test, feature = "testing"))]
    #[expect(
        clippy::disallowed_methods,
        reason = "the blank half of GameState::spawn, which registers it"
    )]
    fn spawn_blank(&mut self) -> Entity {
        self.world.spawn(())
    }
}

/// Every event handler in the game. Handlers are code, so a loaded save
/// rebuilds this rather than persisting it.
pub(crate) fn event_registry() -> EventRegistry {
    let mut events = EventRegistry::new();
    combat::register(&mut events);
    spell::register(&mut events);
    crate::style::register(&mut events);
    crate::sleep::register(&mut events);
    crate::ai::register(&mut events);
    crate::laid::register(&mut events);
    crate::opportunity::register(&mut events);
    #[cfg(test)]
    crate::testkit::register(&mut events);
    events
}

/// A `width` × `height` view through the camera following the player
/// (`camera::camera`). Visible tiles show terrain and whatever stands there;
/// remembered tiles show the terrain and the item last seen there, dimmed;
/// never-seen tiles and padding outside the zone stay blank. The player's
/// held light is baked into the colours (`light`).
pub fn render_view(state: &GameState, width: i32, height: i32) -> Grid<Cell> {
    let (mut cells, light) =
        crate::light::render_layers(state, width, height, crate::light::Flicker::REST).flat();
    for y in 0..cells.height {
        for x in 0..cells.width {
            if let (Some(cell), Some(Some(lit))) = (cells.get_mut(x, y), light.get(x, y)) {
                cell.fg = crate::light::tint(cell.fg, *lit);
                cell.bg = crate::light::tint(cell.bg, *lit);
            }
        }
    }
    cells
}

/// `render_view` before light and without the creatures (`creatures`): the
/// ground, with the items and things like a ruin on it.
pub(crate) fn render_ground(state: &GameState, width: i32, height: i32) -> Grid<Cell> {
    let camera = camera(state, width, height);
    // The phase's grade (ADR 0032) is laid on every world cell's colour as it
    // is made; the marks below (telegraph, intent) are the game speaking and
    // set backgrounds only, so they keep their colour. Unseen ground and
    // remembered ground are the palette's dark.
    let palette = crate::phase::palette(state);
    let mut grid = Grid::new(
        camera.width,
        camera.height,
        Cell {
            glyph: ' ',
            fg: Rgb(200, 200, 200),
            bg: palette.dark,
            sprite: None,
        },
    );
    let tiles = state.blueprints.tiles();
    let flag = |flags: &Grid<bool>, x, y| flags.get(x, y) == Some(&true);
    let (salt, walls) = crate::surface::of_place(state);
    for screen_y in 0..camera.height {
        for screen_x in 0..camera.width {
            let (x, y) = camera.screen_to_world((screen_x, screen_y));
            let visible = flag(&state.visible, x, y);
            if !visible && !flag(&state.seen, x, y) {
                continue;
            }
            let tile = state.map.get(x, y).copied().unwrap_or(Tile::Wall);
            let (glyph, fg) = match tile {
                Tile::Floor => ('.', Rgb(90, 90, 90)),
                Tile::Wall => ('#', Rgb(140, 140, 140)),
                Tile::StairsDown => ('>', Rgb(240, 220, 80)),
                Tile::StairsUp => ('<', Rgb(240, 220, 80)),
                Tile::Door => ('+', Rgb(170, 120, 60)),
                Tile::DoorOpen => ('\'', Rgb(170, 120, 60)),
                Tile::Chasm => (':', Rgb(70, 70, 120)),
                Tile::Grass => ('"', Rgb(70, 150, 60)),
                Tile::Rubble => (',', Rgb(150, 130, 100)),
                Tile::Workbench => ('=', Rgb(170, 130, 80)),
                Tile::DeepWater => ('~', Rgb(60, 110, 200)),
                // Drawn as rubble is, a step heavier (docs/look.md has no rule
                // yet for ground that blocks walking but not sight).
                Tile::Boulder => ('●', Rgb(175, 155, 125)),
                Tile::Rope => ('|', Rgb(170, 120, 60)),
            };
            // Floor, wall and chasm draw their still look (docs/plans/
            // terrain-look.md): a glyph, and a shade of the colour above.
            let (glyph, fg) =
                crate::surface::look(&state.map, (x, y), salt, walls).map_or((glyph, fg), |look| {
                    let shaded = |c: u8| (u16::from(c) * u16::from(look.shade) / 100) as u8;
                    (look.glyph, Rgb(shaded(fg.0), shaded(fg.1), shaded(fg.2)))
                });
            let remembered = state
                .remembered_items
                .get(x, y)
                .and_then(Option::as_ref)
                .filter(|_| !visible);
            let (glyph, fg) = remembered.map_or((glyph, fg), |look| (look.glyph, look.fg));
            let fg = palette.world(fg);
            if let Some(cell) = grid.get_mut(screen_x, screen_y) {
                cell.glyph = glyph;
                cell.fg = if visible { fg } else { palette.remember(fg) };
                cell.sprite = tiles.terrain(tile).filter(|_| visible);
            }
        }
    }

    // Tiles a wind-up will strike: marked, so stepping out is a choice
    // (docs/plans/fights.md).
    for (x, y) in crate::technique::telegraphed(state) {
        let (screen_x, screen_y) = camera.world_to_screen((x, y));
        if let Some(cell) = grid.get_mut(screen_x, screen_y) {
            cell.bg = TELEGRAPH_BG;
        }
    }

    // Ground a hostile in view would strike if it acted now (docs/plans/
    // intents.md). Computed from the world on each call, never stored; a
    // promised blow's tint is not overdrawn.
    for sighted in crate::ai::intents(state) {
        for (x, y) in sighted.intent.tiles {
            if state.visible.get(x, y) != Some(&true) {
                continue;
            }
            let (screen_x, screen_y) = camera.world_to_screen((x, y));
            if let Some(cell) = grid.get_mut(screen_x, screen_y)
                && cell.bg != TELEGRAPH_BG
            {
                cell.bg = INTENT_BG;
            }
        }
    }

    // Items, then things like a ruin: the ground a creature stands over. A
    // thing on a wall (a sconce) is not ground: it leaves the wall's glyph,
    // and `mounted` lists it to draw over the wall.
    let mut shown: Vec<(Position, Cell, u8)> = state
        .world
        .query::<(
            &Position,
            &Appearance,
            Option<&Item>,
            Option<&crate::entity::Health>,
        )>()
        .iter()
        .filter(|(pos, _, item, creature)| {
            (item.is_some() || (creature.is_none() && Tile::is_open(state.map.get(pos.x, pos.y))))
                && flag(&state.visible, pos.x, pos.y)
                && !crate::fov::hidden_in_grass(state, **pos)
        })
        .map(|(pos, look, item, _)| {
            let shows = Cell {
                glyph: look.glyph,
                fg: palette.world(look.fg),
                bg: look.bg,
                sprite: look.sprite.as_deref().and_then(|name| tiles.id(name)),
            };
            (*pos, shows, u8::from(item.is_none()))
        })
        .collect();
    shown.sort_by_key(|&(_, _, layer)| layer);
    for (pos, shows, _) in shown {
        let (screen_x, screen_y) = camera.world_to_screen((pos.x, pos.y));
        if let Some(cell) = grid.get_mut(screen_x, screen_y) {
            cell.glyph = shows.glyph;
            cell.fg = shows.fg;
            // No sprite of its own: its glyph, not the ground's sprite.
            cell.sprite = shows.sprite;
        }
    }

    grid
}

/// The things on a wall in view (a sconce, a mounted torch: no `Item`, no
/// `Health`, on a tile that is not `Tile::is_open`), each to be drawn over
/// its wall, never in place of it (docs/plans/fixed-lights.md, Decisions).
pub(crate) fn mounted(state: &GameState, width: i32, height: i32) -> Vec<crate::light::Mounted> {
    let camera = camera(state, width, height);
    let palette = crate::phase::palette(state);
    let tiles = state.blueprints.tiles();
    state
        .world
        .query::<(&Position, &Appearance)>()
        .without::<&Item>()
        .without::<&crate::entity::Health>()
        .iter()
        .filter(|(pos, _)| {
            state.visible.get(pos.x, pos.y) == Some(&true)
                && !Tile::is_open(state.map.get(pos.x, pos.y))
        })
        .map(|(pos, look)| crate::light::Mounted {
            at: camera.world_to_screen((pos.x, pos.y)),
            glyph: look.glyph,
            fg: palette.world(look.fg),
            sprite: look.sprite.as_deref().and_then(|name| tiles.id(name)),
        })
        .collect()
}

/// The creatures in view, each as the cell it draws over the ground, in the
/// order the world holds them (a later one is drawn over an earlier one on
/// the same tile). Split from the ground so a frontend can move them.
pub(crate) fn creatures(state: &GameState, width: i32, height: i32) -> Vec<crate::light::Creature> {
    let camera = camera(state, width, height);
    let palette = crate::phase::palette(state);
    let tiles = state.blueprints.tiles();
    state
        .world
        .query::<(
            hecs::Entity,
            &Position,
            &Appearance,
            &SpawnSeq,
            &crate::entity::Health,
            Option<&crate::entity::Dozing>,
        )>()
        .without::<&Item>()
        .iter()
        .filter(|(_, pos, ..)| {
            state.visible.get(pos.x, pos.y) == Some(&true)
                && !crate::fov::hidden_in_grass(state, **pos)
        })
        .map(
            |(entity, pos, look, who, _, asleep)| crate::light::Creature {
                at: (pos.x, pos.y),
                screen: camera.world_to_screen((pos.x, pos.y)),
                who: *who,
                cell: creature_cell(look, asleep.is_some(), &palette, tiles),
                open: !crate::effect::openings(&state.world, entity, state.now).is_empty(),
            },
        )
        .collect()
}

/// What a figure that is no creature draws as, under the current phase's
/// grade: a scene's figure (docs/plans/first-scene.md), which a frontend lays
/// on the map itself since there is no entity to render.
pub fn figure_cell(state: &GameState, look: &Appearance) -> Cell {
    creature_cell(
        look,
        false,
        &crate::phase::palette(state),
        state.blueprints.tiles(),
    )
}

/// What a creature with this `look` draws as.
fn creature_cell(
    look: &Appearance,
    asleep: bool,
    palette: &crate::phase::Palette,
    tiles: &crate::tiles::Tiles,
) -> Cell {
    Cell {
        glyph: look.glyph,
        // A sleeper's glyph is dimmed: it isn't doing anything.
        fg: if asleep {
            dim(palette.world(look.fg))
        } else {
            palette.world(look.fg)
        },
        bg: look.bg,
        sprite: look.sprite.as_deref().and_then(|name| tiles.id(name)),
    }
}

/// What `entity` draws as now, for an effect that outlives it (a death).
pub(crate) fn glyph_of(state: &GameState, entity: Entity) -> Option<Cell> {
    let look = state.world.get::<&Appearance>(entity).ok()?;
    let asleep = state.world.satisfies::<&crate::entity::Dozing>(entity);
    Some(creature_cell(
        &look,
        asleep,
        &crate::phase::palette(state),
        state.blueprints.tiles(),
    ))
}

/// The ground a wind-up will strike.
pub const TELEGRAPH_BG: Rgb = Rgb(110, 20, 20);

/// The ground a hostile's forecast shot, spell or technique would strike:
/// dimmer than `TELEGRAPH_BG` and ochre, not red, so a promised blow stands
/// out from a forecast one.
pub const INTENT_BG: Rgb = Rgb(70, 50, 10);

/// Remembered terrain: half brightness.
fn dim(Rgb(r, g, b): Rgb) -> Rgb {
    Rgb(r / 2, g / 2, b / 2)
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::command::Move;
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_loaded_full_log_takes_new_lines_without_underflow() {
        let mut log = MessageLog::default();
        for i in 0..500 {
            log.push(format!("line {i}"));
        }
        // What a save holds: the messages alone, `pushed` back at 0.
        let text = ron::to_string(&log).unwrap();
        let mut loaded: MessageLog = ron::from_str(&text).unwrap();
        loaded.push("one more");
        assert_eq!(loaded.len(), 500);
        assert_eq!(loaded.pushed(), 501);
    }
    use crate::blueprint::{Blueprint, ComponentDef, SummonDef};
    use crate::combat::roll_melee;
    use crate::entity::{
        Area, Armor, Attachments, Bleeding, BodyPart, DamageTypes, Duration, Equippable, Found,
        Health, Hits, Light, Melee, Name, PartKind, School, Shape, Spell, SpellDamage,
    };
    use crate::input::{Dir, PlayerAction};
    use crate::map::tests::room;
    use crate::testkit::{last_log, thing};
    use rand::Rng;

    fn blueprint(components: Vec<ComponentDef>, equipment: &[&str]) -> Blueprint {
        Blueprint {
            inherits: None,
            components,
            equipment: Some(equipment.iter().map(|s| s.to_string()).collect()),
            spells: None,
            techniques: None,
        }
    }

    fn look(glyph: char) -> ComponentDef {
        ComponentDef::Appearance(Appearance {
            glyph,
            fg: Rgb(255, 255, 255),
            bg: Rgb(0, 0, 0),
            sprite: None,
        })
    }

    /// Head, body, two hands: enough anatomy for the test items.
    pub(crate) fn test_body() -> ComponentDef {
        let part = |kind, name: &str| BodyPart {
            kind,
            name: name.to_string(),
        };
        ComponentDef::Body(crate::entity::Body(vec![
            part(PartKind::Head, "head"),
            part(PartKind::Body, "body"),
            part(PartKind::Hand, "right hand"),
            part(PartKind::Hand, "left hand"),
        ]))
    }

    /// Player: 20 HP, 2-4 melee. Goblin: 8 HP wearing 1-AV armor, hostile.
    /// Both normal speed. Bleeding: 1 damage every 100 ticks for 500 ticks.
    pub(crate) fn test_blueprints() -> Blueprints {
        let name = |n: &str| ComponentDef::Name(Name(n.to_string()));
        Blueprints::resolve_with(
            BTreeMap::from([
                (
                    "Player".to_string(),
                    blueprint(
                        vec![
                            name("player"),
                            ComponentDef::Player,
                            test_body(),
                            look('@'),
                            ComponentDef::BlocksMovement,
                            ComponentDef::Health(Health {
                                current: 20,
                                max: 20,
                            }),
                            ComponentDef::Melee(Melee { min: 2, max: 4 }),
                            ComponentDef::Speed(Speed(100)),
                        ],
                        &[],
                    ),
                ),
                (
                    "Bone".to_string(),
                    blueprint(
                        vec![
                            name("bone"),
                            ComponentDef::Item,
                            ComponentDef::Material(crate::entity::Material(vec!["hard".into()])),
                        ],
                        &[],
                    ),
                ),
                (
                    "Shiv".to_string(),
                    blueprint(
                        vec![
                            name("shiv"),
                            ComponentDef::Item,
                            ComponentDef::Weapon(crate::entity::Weapon {
                                min: 1,
                                max: 2,
                                stat: crate::entity::Stat::Agility,
                                types: crate::entity::DamageTypes::single(
                                    crate::entity::DamageTypeId::SLASHING,
                                ),
                            }),
                        ],
                        &[],
                    ),
                ),
                (
                    "Rubble".to_string(),
                    blueprint(
                        vec![name("rubble"), look('%'), ComponentDef::BlocksMovement],
                        &[],
                    ),
                ),
                (
                    "Sconce".to_string(),
                    blueprint(
                        vec![
                            name("sconce"),
                            look('!'),
                            ComponentDef::Light(crate::entity::Light {
                                radius: 4,
                                tint: Rgb(255, 160, 60),
                                tint_bp: 5_000,
                            }),
                        ],
                        &[],
                    ),
                ),
                (
                    "Fire".to_string(),
                    blueprint(
                        vec![
                            name("fire"),
                            look('&'),
                            ComponentDef::BlocksMovement,
                            ComponentDef::Light(crate::entity::Light {
                                radius: 5,
                                tint: Rgb(255, 120, 40),
                                tint_bp: 5_000,
                            }),
                        ],
                        &[],
                    ),
                ),
                (
                    "Goblin".to_string(),
                    blueprint(
                        vec![
                            name("goblin"),
                            test_body(),
                            look('g'),
                            ComponentDef::BlocksMovement,
                            ComponentDef::Health(Health { current: 8, max: 8 }),
                            ComponentDef::Melee(Melee { min: 1, max: 3 }),
                            ComponentDef::Speed(Speed(100)),
                            ComponentDef::Hostile,
                            ComponentDef::Sleeps(crate::entity::Sleeps {
                                hears: 4,
                                hit_bp: 2_000,
                            }),
                        ],
                        &["LeatherArmor"],
                    ),
                ),
                (
                    "Firebolt".to_string(),
                    blueprint(
                        vec![
                            name("firebolt"),
                            ComponentDef::Spell(Spell {
                                school: School::Pyromancy,
                                range: 7,
                                power: 2,
                            }),
                            ComponentDef::SpellDamage(SpellDamage {
                                min: 3,
                                max: 6,
                                types: DamageTypes::default(),
                            }),
                        ],
                        &[],
                    ),
                ),
                (
                    "MagicMissile".to_string(),
                    blueprint(
                        vec![
                            name("magic missile"),
                            ComponentDef::Spell(Spell {
                                school: School::Arcane,
                                range: 8,
                                power: 1,
                            }),
                            ComponentDef::SpellDamage(SpellDamage {
                                min: 2,
                                max: 4,
                                types: DamageTypes::default(),
                            }),
                        ],
                        &[],
                    ),
                ),
                (
                    "Fireball".to_string(),
                    blueprint(
                        vec![
                            name("fireball"),
                            ComponentDef::Spell(Spell {
                                school: School::Pyromancy,
                                range: 6,
                                power: 4,
                            }),
                            ComponentDef::SpellDamage(SpellDamage {
                                min: 2,
                                max: 5,
                                types: DamageTypes::default(),
                            }),
                            ComponentDef::Area(Area {
                                shape: Shape::Burst { radius: 1 },
                                hits: Hits::All,
                                falloff: 0,
                            }),
                        ],
                        &[],
                    ),
                ),
                (
                    "ArcaneLance".to_string(),
                    blueprint(
                        vec![
                            name("arcane lance"),
                            ComponentDef::Spell(Spell {
                                school: School::Arcane,
                                range: 8,
                                power: 2,
                            }),
                            ComponentDef::SpellDamage(SpellDamage {
                                min: 2,
                                max: 4,
                                types: DamageTypes::default(),
                            }),
                            ComponentDef::Area(Area {
                                shape: Shape::Beam,
                                hits: Hits::Enemies,
                                falloff: 0,
                            }),
                        ],
                        &[],
                    ),
                ),
                (
                    "SummonWolf".to_string(),
                    blueprint(
                        vec![
                            name("summon wolf"),
                            ComponentDef::Spell(Spell {
                                school: School::Arcane,
                                range: 5,
                                power: 3,
                            }),
                            ComponentDef::Summon(SummonDef {
                                blueprint: "SpiritWolf".to_string(),
                                count: 1,
                                lifetime: 3000,
                            }),
                        ],
                        &[],
                    ),
                ),
                (
                    "SpiritWolf".to_string(),
                    blueprint(
                        vec![
                            name("spirit wolf"),
                            ComponentDef::BlocksMovement,
                            ComponentDef::Health(Health { current: 8, max: 8 }),
                            ComponentDef::Melee(Melee { min: 2, max: 4 }),
                            ComponentDef::Speed(Speed(120)),
                        ],
                        &[],
                    ),
                ),
                (
                    "Binding".to_string(),
                    blueprint(vec![ComponentDef::Binding], &[]),
                ),
                (
                    "Rune".to_string(),
                    blueprint(
                        vec![ComponentDef::Appearance(Appearance {
                            glyph: 'o',
                            fg: Rgb(255, 120, 40),
                            bg: Rgb(0, 0, 0),
                            sprite: None,
                        })],
                        &[],
                    ),
                ),
                (
                    "GoblinShaman".to_string(),
                    blueprint(
                        vec![
                            name("goblin shaman"),
                            ComponentDef::BlocksMovement,
                            ComponentDef::Health(Health {
                                current: 10,
                                max: 10,
                            }),
                            ComponentDef::Melee(Melee { min: 1, max: 3 }),
                            ComponentDef::Speed(Speed(100)),
                            ComponentDef::Hostile,
                        ],
                        &[],
                    ),
                ),
                (
                    "Bleeding".to_string(),
                    blueprint(
                        vec![
                            name("bleeding"),
                            ComponentDef::Bleeding(Bleeding {
                                damage: 1,
                                interval: 100,
                            }),
                            ComponentDef::Duration(Duration(500)),
                        ],
                        &[],
                    ),
                ),
                (
                    "LeatherArmor".to_string(),
                    blueprint(
                        vec![
                            name("leather armor"),
                            look('['),
                            ComponentDef::Item,
                            ComponentDef::Equippable(Equippable {
                                part: PartKind::Body,
                            }),
                            ComponentDef::Armor(Armor::uniform(1)),
                        ],
                        &[],
                    ),
                ),
            ]),
            crate::skill::tests::book(),
        )
        .and_then(|blueprints| {
            blueprints
                .with_phases(crate::phase::tests::test_phases())?
                .with_dungeons(BTreeMap::from([(
                    "Test".to_string(),
                    crate::dungeon::tests::test_dungeon(),
                )]))
        })
        .expect("test blueprints resolve")
    }

    /// The hand-built `room` with the player at (1, 1) and nothing else, so
    /// tests control every other entity and generator tuning can't move
    /// walls under them.
    pub(crate) fn bare_state() -> GameState {
        bare_state_seeded(1)
    }

    /// `bare_state` with other content, such as the real `data/`.
    pub(crate) fn bare_state_with(blueprints: Blueprints) -> GameState {
        GameState::with_map(
            1,
            Rngs::new(1, 1),
            room(),
            Position { x: 1, y: 1 },
            blueprints,
            None,
        )
        .unwrap()
    }

    /// `bare_state` with `seed`'s RNG streams.
    pub(crate) fn bare_state_seeded(seed: u64) -> GameState {
        let rngs = Rngs::new(seed, seed);
        GameState::with_map(
            seed,
            rngs,
            room(),
            Position { x: 1, y: 1 },
            test_blueprints(),
            None,
        )
        .unwrap()
    }

    pub(crate) fn player_position(state: &GameState) -> Position {
        *state.world.get::<&Position>(state.player).unwrap()
    }

    fn goblins(state: &GameState) -> Vec<(Position, Vec<Entity>)> {
        state
            .world
            .query::<(&Name, &Position, &Attachments)>()
            .iter()
            .filter(|(name, _, _)| name.0 == "goblin")
            .map(|(_, pos, attachments)| (*pos, attachments.0.clone()))
            .collect()
    }

    #[test]
    fn new_spawns_armored_goblins_on_floor_away_from_the_player() {
        for seed in 0..5 {
            let state = GameState::new(seed, test_blueprints()).unwrap();
            let player = player_position(&state);
            let goblins = goblins(&state);
            let expected = crate::dungeon::tests::test_dungeon().encounters[0].count;
            assert_eq!(goblins.len(), expected, "seed {seed}");
            for (at, gear) in &goblins {
                assert_eq!(state.map.get(at.x, at.y), Some(&Tile::Floor));
                let distance = (at.x - player.x).abs().max((at.y - player.y).abs());
                assert!(distance >= CREATURE_MIN_DISTANCE, "seed {seed}: {at:?}");
                assert!(state.world.satisfies::<&Armor>(gear[0]));
            }
        }
    }

    #[test]
    fn new_scatters_unfound_items_and_places_a_reachable_exit() {
        for seed in 0..5 {
            let state = GameState::new(seed, test_blueprints()).unwrap();
            let player = player_position(&state);
            let items: Vec<Position> = state
                .world
                .query::<(&Position, &Item, Option<&Found>)>()
                .iter()
                .map(|(pos, _, found)| {
                    assert!(found.is_none(), "seed {seed}");
                    *pos
                })
                .collect();
            let expected = crate::dungeon::tests::test_dungeon().items[0].count;
            assert_eq!(items.len(), expected, "seed {seed}");
            for at in &items {
                assert_eq!(state.map.get(at.x, at.y), Some(&Tile::Floor));
                let distance = (at.x - player.x).abs().max((at.y - player.y).abs());
                assert!(distance >= ITEM_MIN_DISTANCE, "seed {seed}: {at:?}");
            }
            let exits = state
                .map
                .cells()
                .iter()
                .filter(|&&t| t == Tile::StairsDown)
                .count();
            assert_eq!(exits, 1, "seed {seed}");
        }
        let a = GameState::new(9, test_blueprints()).unwrap();
        let b = GameState::new(9, test_blueprints()).unwrap();
        assert_eq!(a.map, b.map);
    }

    /// Entering a floor logs the place's words and the telling of its traces in one line; the
    /// same seed gives the same line, and the telling moves no shared stream.
    #[test]
    fn a_floor_logs_the_place_and_its_traces_in_one_line_the_same_each_time() {
        let enter = |seed| {
            let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
            let mut state = GameState::bare(seed, data).unwrap();
            // Camp is where a game starts; stand the player on the first dungeon's first floor
            // and fill it, as `dive::descend` does.
            let dungeon = state.blueprints.first_dungeon().unwrap().to_string();
            let arrival = state.blueprints.dungeon(&dungeon).unwrap().arrival.clone();
            state.place = crate::dive::Place::Floor {
                dungeon,
                phase: state.phase.clone(),
                dive: 1,
                floor: 1,
            };
            state.populate().unwrap();
            let line = crate::testkit::last_log(&state).to_string();
            (line, arrival, state.rngs.clone())
        };
        let (line, arrival, rngs) = enter(9);
        assert!(line.starts_with(&arrival), "{line}");
        assert!(line.len() > arrival.len(), "no traces told: {line}");
        assert!(!line.contains(|c: char| c.is_ascii_digit()), "{line}");
        assert_eq!((line, rngs), {
            let (line, _, rngs) = enter(9);
            (line, rngs)
        });
    }

    #[test]
    fn the_player_starts_on_the_stairs_up_nearest_the_centre() {
        let state = GameState::bare(3, test_blueprints()).unwrap();
        let start = player_position(&state);
        assert_eq!(state.map.get(start.x, start.y), Some(&Tile::StairsUp));
        let (cx, cy) = (state.map.width / 2, state.map.height / 2);
        let dist = |x: i32, y: i32| (x - cx).pow(2) + (y - cy).pow(2);
        let nearest_floor = crate::map::floor_candidates(&state.map, &[])
            .into_iter()
            .map(|(x, y)| dist(x, y))
            .min()
            .unwrap();
        assert!(dist(start.x, start.y) <= nearest_floor);
    }

    fn positions(state: &GameState) -> Vec<(Position, Option<String>)> {
        let mut all: Vec<_> = state
            .world
            .query::<(&Position, Option<&Name>)>()
            .iter()
            .map(|(pos, name)| (*pos, name.map(|n| n.0.clone())))
            .collect();
        all.sort_by_key(|(pos, name)| (pos.x, pos.y, name.clone()));
        all
    }

    fn combat_rolls(state: &mut GameState) -> Vec<i32> {
        (0..20)
            .map(|_| {
                roll_melee(
                    &state.world,
                    state.blueprints.skills(),
                    &mut state.rngs.combat,
                    state.player,
                )
                .unwrap()
                .amount
            })
            .collect()
    }

    #[test]
    fn same_seed_yields_identical_map_spawns_and_combat_rolls() {
        let mut a = GameState::new(9, test_blueprints()).unwrap();
        let mut b = GameState::new(9, test_blueprints()).unwrap();
        assert_eq!(a.map, b.map);
        assert_eq!(positions(&a), positions(&b));
        assert_eq!(combat_rolls(&mut a), combat_rolls(&mut b));
    }

    #[test]
    fn an_extra_spawn_draw_leaves_map_and_combat_streams_alone() {
        let mut fresh = GameState::new(9, test_blueprints()).unwrap();

        let mut perturbed = GameState::bare(9, test_blueprints()).unwrap();
        perturbed.rngs.spawn.next_u64();
        perturbed.populate().unwrap();

        assert_eq!(perturbed.map, fresh.map);
        assert_eq!(perturbed.rngs.map, fresh.rngs.map);
        assert_ne!(perturbed.rngs.spawn, fresh.rngs.spawn);
        assert_eq!(combat_rolls(&mut perturbed), combat_rolls(&mut fresh));
    }

    #[test]
    fn spawns_avoid_walls_the_player_and_each_other() {
        for seed in 0..10 {
            let state = GameState::new(seed, test_blueprints()).unwrap();
            let tiles: Vec<Position> = positions(&state).into_iter().map(|(p, _)| p).collect();
            for (i, pos) in tiles.iter().enumerate() {
                assert!(Tile::is_open(state.map.get(pos.x, pos.y)), "seed {seed}");
                assert!(
                    !tiles[i + 1..].contains(pos),
                    "seed {seed}: overlap at {pos:?}"
                );
            }
        }
    }

    #[test]
    fn missing_player_blueprint_is_an_error() {
        assert!(GameState::bare(1, Blueprints::default()).is_err());
    }

    #[test]
    fn move_onto_open_floor_succeeds() {
        let mut state = bare_state();
        state.run(Command::from(Move {
            actor: state.player,
            dir: Dir::E,
        }));
        assert_eq!(player_position(&state), Position { x: 2, y: 1 });
    }

    #[test]
    fn move_into_wall_is_blocked_and_logs_a_message() {
        let mut state = bare_state();
        // (1,1) -> north is (1,0), a wall in `room`.
        state.run(Command::from(Move {
            actor: state.player,
            dir: Dir::N,
        }));
        assert_eq!(player_position(&state), Position { x: 1, y: 1 });
        assert_eq!(last_log(&state), "You bump into a wall.");
    }

    #[test]
    fn move_into_blocking_entity_is_blocked_and_logs_a_message() {
        let mut state = bare_state();
        state.spawn(Spawn::blueprint("Rubble").at(2, 1)).unwrap();
        state.run(Command::from(Move {
            actor: state.player,
            dir: Dir::E,
        }));
        assert_eq!(player_position(&state), Position { x: 1, y: 1 });
        assert_eq!(last_log(&state), "Something blocks your way.");
    }

    #[test]
    fn remembered_terrain_renders_dimmed_without_creatures() {
        let mut state = bare_state();
        for _ in 0..10 {
            crate::time::take_turn(&mut state, PlayerAction::Move(Dir::E));
        }
        assert_eq!(player_position(&state), Position { x: 11, y: 1 });
        // (2, 1) was seen from the start and is now 9 tiles away.
        assert_eq!(state.visible.get(2, 1), Some(&false));
        assert_eq!(state.seen.get(2, 1), Some(&true));
        state.spawn(Spawn::blueprint("Goblin").at(2, 1)).unwrap();

        // The whole room fits, so screen and world coordinates agree.
        let view = render_view(&state, 40, 20);
        let remembered = view.get(2, 1).unwrap();
        // Floor's still look (`surface`) picks its glyph and a shade of 90.
        let floor = |x, y| {
            let (salt, walls) = crate::surface::of_place(&state);
            let look = crate::surface::look(&state.map, (x, y), salt, walls).unwrap();
            (look.glyph, (90 * u16::from(look.shade) / 100) as u8)
        };
        let (glyph, grey) = floor(2, 1);
        assert_eq!(
            (remembered.glyph, remembered.fg),
            (glyph, Rgb(grey / 2, grey / 2, grey / 2))
        );
        let in_view = view.get(10, 1).unwrap();
        let (glyph, grey) = floor(10, 1);
        assert_eq!((in_view.glyph, in_view.fg), (glyph, Rgb(grey, grey, grey)));
        let never_seen = view.get(38, 18).unwrap();
        assert_eq!(never_seen.glyph, ' ');
    }

    #[test]
    fn a_held_torch_sees_further_and_warms_what_it_lights() {
        let mut state = bare_state();
        let player = state.player;
        let torch = thing("torch")
            .item()
            .equipped_on(player, 4)
            .make(&mut state);
        let light = Light {
            radius: 11,
            tint: Rgb(255, 150, 50),
            tint_bp: 2_000,
        };
        state.give(torch, light);
        crate::time::take_turn(&mut state, PlayerAction::Wait);

        // Plain sight stops at 8 tiles; the torch reaches 11.
        assert_eq!(player_position(&state), Position { x: 1, y: 1 });
        assert_eq!(state.visible.get(12, 1), Some(&true));
        assert_eq!(state.visible.get(13, 1), Some(&false));

        let view = render_view(&state, 40, 20);
        let lit = view.get(10, 1).unwrap();
        // Nine tiles out of eleven, the glow is down by the falloff.
        let glow = crate::light::Lit {
            tint: Rgb(255, 150, 50),
            strength_bp: crate::light::strength_bp(crate::light::fade(81.0, 11.0), 2_000.0),
        };
        let grey = |state: &GameState, x, y| {
            let (salt, walls) = crate::surface::of_place(state);
            let look = crate::surface::look(&state.map, (x, y), salt, walls).unwrap();
            let grey = (90 * u16::from(look.shade) / 100) as u8;
            Rgb(grey, grey, grey)
        };
        assert_eq!(
            (lit.fg, lit.bg),
            (
                crate::light::tint(grey(&state, 10, 1), glow),
                crate::light::tint(Rgb(0, 0, 0), glow)
            )
        );
        let player_cell = view.get(1, 1).unwrap();
        assert_ne!(player_cell.fg, Rgb(255, 255, 255));

        // Out of hand, it lights nothing.
        crate::equipment::unequip(&mut state, player, torch);
        crate::time::take_turn(&mut state, PlayerAction::Wait);
        assert_eq!(state.visible.get(12, 1), Some(&false));
        let unlit = *render_view(&state, 40, 20).get(5, 1).unwrap();
        assert_eq!((unlit.fg, unlit.bg), (grey(&state, 5, 1), Rgb(0, 0, 0)));
    }

    fn knife_at(state: &mut GameState, x: i32, y: i32) -> Entity {
        thing("knife")
            .look('/', Rgb(200, 100, 50))
            .item()
            .at(x, y)
            .make(state)
    }

    #[test]
    fn items_seen_are_remembered_dimmed_out_of_view() {
        let mut state = bare_state();
        knife_at(&mut state, 2, 1);
        // Spawned after the starting view; it is seen on the first turn.
        for _ in 0..10 {
            crate::time::take_turn(&mut state, PlayerAction::Move(Dir::E));
        }
        assert_eq!(state.visible.get(2, 1), Some(&false));

        let remembered = *render_view(&state, 40, 20).get(2, 1).unwrap();
        assert_eq!((remembered.glyph, remembered.fg), ('/', Rgb(100, 50, 25)));
    }

    #[test]
    fn item_memory_is_only_updated_by_seeing_the_tile() {
        let mut state = bare_state();
        let knife = knife_at(&mut state, 2, 1);
        for _ in 0..10 {
            crate::time::take_turn(&mut state, PlayerAction::Move(Dir::E));
        }
        // Moved out of view: the old spot is still remembered, the new one
        // unknown.
        state.give(knife, Position { x: 2, y: 2 });
        crate::time::take_turn(&mut state, PlayerAction::Wait);
        let view = render_view(&state, 40, 20);
        assert_eq!(view.get(2, 1).map(|cell| cell.glyph), Some('/'));
        assert_eq!(view.get(2, 2).map(|cell| cell.glyph), Some('.'));

        // Seeing the tiles again corrects the memory.
        for _ in 0..10 {
            crate::time::take_turn(&mut state, PlayerAction::Move(Dir::W));
        }
        assert_eq!(state.remembered_items.get(2, 1), Some(&None));
        assert!(
            state
                .remembered_items
                .get(2, 2)
                .is_some_and(Option::is_some)
        );
    }

    #[test]
    fn the_view_is_the_viewport_size_and_centred_on_the_player() {
        let state = GameState::bare(3, test_blueprints()).unwrap();
        let view = render_view(&state, 41, 21);
        assert_eq!((view.width, view.height), (41, 21));
        assert_eq!(view.get(20, 10).map(|cell| cell.glyph), Some('@'));
    }

    /// The unlit background at world tile `at`.
    fn bg_at(state: &GameState, at: (i32, i32)) -> Rgb {
        let (width, height) = (state.map.width, state.map.height);
        let view = render_ground(state, width, height);
        let (x, y) = crate::camera::camera(state, width, height).world_to_screen(at);
        view.get(x, y).unwrap().bg
    }

    fn data_state() -> GameState {
        let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        bare_state_with(data)
    }

    fn hostile_at(state: &mut GameState, name: &str, at: (i32, i32)) -> Entity {
        let hostile = state
            .spawn(Spawn::blueprint(name).with(Position { x: at.0, y: at.1 }))
            .unwrap();
        // An archer shoots only with arrows in its quiver.
        let quiver = crate::equipment::equipped(&state.world, hostile)
            .into_iter()
            .map(|(item, _)| item)
            .find(|&item| state.world.satisfies::<&crate::entity::Quiver>(item));
        if let Some(quiver) = quiver {
            for _ in 0..4 {
                state
                    .spawn(Spawn::blueprint("Arrow").carried_by(quiver))
                    .unwrap();
            }
        }
        crate::testkit::see_everything(state);
        hostile
    }

    #[test]
    fn an_archers_line_is_tinted_up_to_its_target_and_no_further() {
        let mut state = data_state();
        hostile_at(&mut state, "GoblinArcher", (6, 1));
        assert_eq!(bg_at(&state, (3, 1)), INTENT_BG, "on the line");
        assert_eq!(bg_at(&state, (7, 1)), Rgb(0, 0, 0), "behind the archer");
        assert_eq!(bg_at(&state, (3, 3)), Rgb(0, 0, 0), "off the line");
    }

    #[test]
    fn a_bump_tints_nothing() {
        let mut state = bare_state();
        thing("goblin")
            .at(2, 1)
            .health(8)
            .melee(1, 2)
            .hostile()
            .make(&mut state);
        crate::testkit::see_everything(&mut state);
        for x in 0..6 {
            assert_eq!(bg_at(&state, (x, 1)), Rgb(0, 0, 0), "x = {x}");
        }
    }

    #[test]
    fn a_telegraphed_tile_keeps_the_telegraphs_colour() {
        let mut state = data_state();
        let brute = hostile_at(&mut state, "GoblinBrute", (2, 1));
        assert_eq!(
            bg_at(&state, (1, 1)),
            INTENT_BG,
            "forecast before the swing"
        );
        let command = crate::ai::decide(&state, brute);
        state.run(command);
        assert!(crate::technique::telegraphed(&state).contains(&(1, 1)));
        assert_eq!(bg_at(&state, (1, 1)), TELEGRAPH_BG);
    }

    /// `bare_state` under a phase with `palette`, a knife out of view
    /// remembered, a wall and a floor in view.
    fn graded_state(palette: crate::phase::Palette) -> GameState {
        let mut phases = crate::phase::tests::test_phases();
        phases[0].palette = palette;
        let blueprints = test_blueprints().with_phases(phases).unwrap();
        bare_state_with(blueprints)
    }

    fn world_cells(state: &GameState) -> Vec<Cell> {
        let view = render_view(state, 40, 20);
        (0..view.height)
            .flat_map(|y| (0..view.width).map(move |x| (x, y)))
            .filter_map(|(x, y)| view.get(x, y).copied())
            .collect()
    }

    #[test]
    fn the_identity_palette_changes_no_cell() {
        let plain = bare_state();
        let graded = graded_state(crate::phase::Palette::default());
        assert_eq!(world_cells(&plain), world_cells(&graded));
    }

    #[test]
    fn a_palette_with_no_saturation_makes_every_world_cell_grey() {
        let mut state = graded_state(crate::phase::Palette {
            sat: 0,
            ..crate::phase::Palette::default()
        });
        knife_at(&mut state, 2, 1);
        crate::time::take_turn(&mut state, PlayerAction::Wait);
        let cells = world_cells(&state);
        assert!(cells.iter().any(|cell| cell.glyph != ' '));
        for cell in cells {
            let Rgb(r, g, b) = cell.fg;
            assert!(r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1, "{cell:?}");
        }
    }

    #[test]
    fn remembered_ground_keeps_the_palettes_share_of_its_colour() {
        let mut state = graded_state(crate::phase::Palette {
            sat: 100,
            remembered: 25,
            ..crate::phase::Palette::default()
        });
        knife_at(&mut state, 2, 1);
        for _ in 0..10 {
            crate::time::take_turn(&mut state, PlayerAction::Move(Dir::E));
        }
        let remembered = *render_view(&state, 40, 20).get(2, 1).unwrap();
        assert_eq!(remembered.fg, Rgb(50, 25, 12));
    }

    #[test]
    fn a_hostile_out_of_view_tints_nothing() {
        let mut state = data_state();
        hostile_at(&mut state, "GoblinArcher", (6, 1));
        for x in 1..=6 {
            state.visible.set(x, 1, false);
        }
        assert_eq!(bg_at(&state, (3, 1)), Rgb(0, 0, 0));
    }

    fn open_tiles(state: &GameState) -> Vec<(i32, i32)> {
        let mut tiles = Vec::new();
        for y in 0..state.map.height {
            for x in 0..state.map.width {
                if state.map.get(x, y).is_some_and(|t| Tile::is_open(Some(t))) {
                    tiles.push((x, y));
                }
            }
        }
        tiles
    }

    /// `GameState::new`'s floor with nothing but the player on it.
    fn emptied_floor() -> GameState {
        let mut state = GameState::new(3, test_blueprints()).unwrap();
        let others: Vec<_> = state
            .world
            .iter()
            .map(|e| e.entity())
            .filter(|&e| e != state.player)
            .collect();
        for entity in others {
            state.drop_entity(entity);
        }
        state
    }

    #[test]
    fn a_placed_vaults_things_stand_where_it_put_them() {
        let mut state = emptied_floor();
        let me = player_position(&state);
        let at = open_tiles(&state)
            .into_iter()
            .find(|&(x, y)| state.map.get(x, y) == Some(&Tile::Floor) && (x, y) != (me.x, me.y))
            .unwrap();
        state.vaults = vec![crate::vault::Placed {
            key: "Test".to_string(),
            footprint: vec![at],
            things: vec![(
                at,
                crate::vault::Thing {
                    blueprint: Some("Bone".to_string()),
                    ..Default::default()
                },
            )],
        }];
        state.populate().unwrap();
        let found = state
            .world
            .query::<(&Position, &crate::entity::Name)>()
            .iter()
            .any(|(pos, name)| (pos.x, pos.y) == at && name.0 == "bone");
        assert!(found);
    }

    #[test]
    fn no_encounter_stands_in_a_vault() {
        let mut state = emptied_floor();
        let half = state.map.width / 2;
        let footprint: Vec<_> = open_tiles(&state)
            .into_iter()
            .filter(|&(x, _)| x < half)
            .collect();
        state.vaults = vec![crate::vault::Placed {
            key: "Test".to_string(),
            footprint: footprint.clone(),
            things: Vec::new(),
        }];
        state.populate().unwrap();
        let player = state.player;
        let others: Vec<_> = state
            .world
            .query::<(hecs::Entity, &Position, &crate::entity::BlocksMovement)>()
            .iter()
            .filter(|&(e, ..)| e != player)
            .map(|(_, pos, _)| (pos.x, pos.y))
            .collect();
        assert!(!others.is_empty(), "the floor spawned no encounter");
        assert!(others.iter().all(|at| !footprint.contains(at)));
    }

    #[test]
    fn diagonal_move_succeeds() {
        let mut state = bare_state();
        state.run(Command::from(Move {
            actor: state.player,
            dir: Dir::SE,
        }));
        assert_eq!(player_position(&state), Position { x: 2, y: 2 });
    }
}
