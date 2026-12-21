//! The ledger (docs/plans/telling.md, Decisions, The ledger): the player's memory of the
//! current fight, so a death can be told from the last minute and not only the last blow.
//! It reads the values the log's why-lines print, draws no randomness and changes no rule:
//! nothing but `telling::facts` reads it.

use hecs::Entity;
use serde::{Deserialize, Serialize};

use crate::base::resolve::Resolve;

use crate::base::combat::Outcome;
use crate::base::command::DamageCause;
use crate::base::components::{Dead, Name};
use crate::base::entity::{Ammo, Giver, Launcher, Position, SpawnSeq};
use crate::base::health::Health;
use crate::base::resolve::Mutate;
use crate::base::rest;
use crate::base::spell;
use crate::base::state::{GameState, Reads};
use crate::map::Tile;

/// How many exchanges a fight keeps: about the last minute of it.
pub const EXCHANGES: usize = 16;
/// Turns with no hostile in view before a fight is over and its exchanges are cleared.
pub const CALM: u64 = 20;

/// Saved part on the player.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    /// The current fight's last exchanges, oldest first, at most `EXCHANGES`.
    pub exchanges: Vec<Exchange>,
    /// The state the current fight began in; `None` between fights.
    pub fight: Option<FightStart>,
    /// The last turn a hostile was in view.
    pub last_hostile: u64,
    /// What outlives a fight.
    pub wear: Wear,
    /// Turns in a row with health under a third and a free step away from every enemy in
    /// view, none taken.
    pub stayed: u32,
    /// Hostiles beside the player, each with how many of the player's turns in a row it
    /// has stood there.
    pub beside: Vec<(u64, u32)>,
    /// Where the player stood at the end of their last turn, to tell a step from a stand.
    pub at: Option<(i32, i32)>,
}

/// One thing that happened in a fight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Exchange {
    Blow(Blow),
    /// The player stepped; each hostile in view with its distance before and after.
    Step {
        turn: u64,
        away: Vec<(u64, i32, i32)>,
    },
}

/// A blow, shot, spell or effect that the player struck or took.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blow {
    pub turn: u64,
    pub striker: Who,
    pub struck: Who,
    /// The chance to hit shown in the why-line, in percent; `None` for what is not rolled
    /// (a spell, bleeding, a fall).
    pub odds: Option<u32>,
    pub landed: Landed,
    /// Health it took.
    pub damage: i32,
    /// Tiles between striker and struck (the larger axis); 0 when either has no place.
    pub distance: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    You,
    /// A creature by its `SpawnSeq`, and its name as it was.
    Creature {
        seq: u64,
        name: String,
    },
    /// Terrain, bleeding, or nobody.
    World,
}

/// How a rolled exchange came out, or `Unrolled` for damage with no roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Landed {
    Hit,
    Graze,
    Miss,
    Dodged,
    Deflected,
    Blocked,
    Unrolled,
}

/// The state a fight began in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FightStart {
    pub turn: u64,
    pub health: i32,
    pub max: i32,
    pub pools: Pools,
    /// Each hostile in view with its distance.
    pub foes: Vec<(u64, i32)>,
    /// Blows exchanged in the fight, all of them (the list keeps only the last).
    pub blows: u32,
}

/// The pools a fight can spend. `None` for one the character does not have.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pools {
    pub rest: Option<u32>,
    pub stamina: Option<u32>,
    pub mana: Option<u32>,
    pub arrows: Option<u32>,
}

impl Pools {
    /// Whether any pool is at nil.
    #[must_use]
    pub fn any_spent(&self) -> bool {
        self.all().iter().any(|&(_, value)| value == Some(0))
    }

    #[must_use]
    pub fn all(&self) -> [(Pool, Option<u32>); 4] {
        [
            (Pool::Rest, self.rest),
            (Pool::Stamina, self.stamina),
            (Pool::Mana, self.mana),
            (Pool::Arrows, self.arrows),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Pool {
    Rest,
    Stamina,
    Mana,
    Arrows,
}

/// What wears a character down across fights; cleared when health is full.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wear {
    /// Fights begun since health was last full.
    pub fights: u32,
    /// Turns spent under a third of health since it was last full.
    pub low_turns: u32,
    /// Health and pools on arriving at the current floor; never cleared by full health.
    pub arrival: Option<Arrival>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrival {
    pub dungeon: String,
    pub floor: u32,
    pub health: i32,
    pub max: i32,
    pub pools: Pools,
}

/// Saved part on the player: the deepest floor of each dungeon any earlier life of the
/// lineage reached, so a death can say it went further than any of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Deepest(pub Vec<(String, u32)>);

impl Deepest {
    #[must_use]
    pub fn of(&self, dungeon: &str) -> Option<u32> {
        self.0
            .iter()
            .find(|(name, _)| name == dungeon)
            .map(|&(_, floor)| floor)
    }
}

/// Saved part on the player: the narrator's memory of its last tellings. `ornaments` is the
/// ornament bar, one entry a telling (the ornament it carried, if any), latest last; `recent`
/// the angles of its last two. A new life takes both from the lineage (`legacy::bar`), so an
/// ornament stays barred and an angle stays less likely across lives.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bar {
    pub ornaments: Vec<Option<String>>,
    pub recent: Vec<String>,
}

fn distance(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

fn at(state: &GameState, entity: Entity) -> Option<(i32, i32)> {
    state.part::<Position>(entity).map(|pos| (pos.x, pos.y))
}

fn who(state: &GameState, entity: Entity) -> Who {
    if entity == state.player {
        return Who::You;
    }

    match state.part::<SpawnSeq>(entity) {
        Some(seq) => Who::Creature {
            seq: seq.0,
            name: state
                .part::<Name>(entity)
                .map_or_else(|| "something".to_string(), |name| name.0.clone()),
        },
        None => Who::World,
    }
}

/// The living creature with `seq`.
pub(crate) fn find(reads: Reads<'_>, seq: u64) -> Option<Entity> {
    reads
        .select::<(Entity, &SpawnSeq)>()
        .without::<&Dead>()
        .iter()
        .find(|&(_, s)| s.0 == seq)
        .map(|(entity, _)| entity)
}

/// The player's pools now.
pub(crate) fn pools(state: &GameState) -> Pools {
    let player = state.player;
    let held = || {
        let mut things = crate::holding::attached(state.reads(), player);
        things.extend(crate::holding::carried(state.reads(), player));
        things
    };
    let things = held();
    let mut arrows = 0;
    let mut shoots = false;
    for &thing in &things {
        shoots |= state.part::<Launcher>(thing).is_some();
        for inner in std::iter::once(thing).chain(crate::holding::carried(state.reads(), thing)) {
            if state.part::<Ammo>(inner).is_some() {
                arrows += 1;
            }
        }
    }
    Pools {
        rest: matches!(state.place, crate::base::dive::Place::Floor { .. })
            .then(|| rest::budget(state))
            .flatten(),
        stamina: crate::base::technique::stamina(state, player)
            .map(|(pool, rates)| pool.current(rates, state.now)),
        mana: spell::pool(state.reads(), player)
            .map(|(pool, rates)| pool.current(rates, state.now)),
        arrows: (shoots || arrows > 0).then_some(arrows),
    }
}

fn health(state: &GameState, entity: Entity) -> Option<Health> {
    state.part::<Health>(entity).map(|health| *health)
}

/// Hostiles the player can see, with their places.
fn foes_in_view(state: &GameState) -> Vec<(u64, (i32, i32))> {
    let player = state.player;
    let mut foes: Vec<_> = state
        .select::<(Entity, &Position, &SpawnSeq)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, pos, _)| {
            other != player
                && state.memory.visible.get(pos.x, pos.y) == Some(&true)
                && crate::side::enemies(state.reads(), player, other)
        })
        .map(|(_, pos, seq)| (seq.0, (pos.x, pos.y)))
        .collect();
    // By `SpawnSeq`, not query order: a loaded world keeps entities in another order,
    // and the ledger is saved (ADR 0006).
    foes.sort_unstable_by_key(|&(seq, _)| seq);
    foes
}

/// The player's `Ledger`, which this module alone writes (scripts/owners.tsv).
fn ledger_mut(state: &mut GameState) -> Option<&mut Ledger> {
    let player = state.player;
    state.parts::<&mut Ledger>(player)
}

fn begin(state: &GameState, foes: &[(u64, (i32, i32))]) -> Option<FightStart> {
    let player = state.player;
    let here = at(state, player)?;
    let health = health(state, player)?;
    Some(FightStart {
        turn: state.now.turn(),
        health: health.current,
        max: health.max,
        pools: pools(state),
        foes: foes
            .iter()
            .map(|&(seq, there)| (seq, distance(here, there)))
            .collect(),
        blows: 0,
    })
}

fn push(ledger: &mut Ledger, exchange: Exchange) {
    if let (Exchange::Blow(_), Some(fight)) = (&exchange, ledger.fight.as_mut()) {
        fight.blows += 1;
    }
    ledger.exchanges.push(exchange);
    if ledger.exchanges.len() > EXCHANGES {
        ledger.exchanges.remove(0);
    }
}

/// Records how a rolled blow or shot came out, where its why-line is built
/// (`combat::announce`); its damage is added when dealt (`damage`).
/// `blow` through the applier's capability.
pub(crate) fn blow_resolve(
    r: &mut crate::base::resolve::Resolve<'_>,
    attacker: Entity,
    target: Entity,
    odds_bp: u32,
    outcome: Outcome,
) {
    let (player, exchange, start) = {
        let state = r.state();
        if attacker != state.player && target != state.player {
            return;
        }
        let landed = match outcome {
            Outcome::Hit => Landed::Hit,
            Outcome::Graze => Landed::Graze,
            Outcome::Miss => Landed::Miss,
            Outcome::PerfectDodge => Landed::Dodged,
            Outcome::Deflected(_) => Landed::Deflected,
            Outcome::Blocked(_) => Landed::Blocked,
        };
        let exchange = Blow {
            turn: state.now.turn(),
            striker: who(state, attacker),
            struck: who(state, target),
            odds: Some(odds_bp / 100),
            landed,
            damage: 0,
            distance: match (at(state, attacker), at(state, target)) {
                (Some(a), Some(b)) => distance(a, b),
                _ => 0,
            },
        };
        (state.player, exchange, begin(state, &foes_in_view(state)))
    };
    if let Some(ledger) = r.parts::<&mut Ledger>(player) {
        if ledger.fight.is_none() {
            ledger.fight = start;
            ledger.wear.fights += 1;
        }
        push(ledger, Exchange::Blow(exchange));
    }
}

struct DamageRecord {
    rolled: bool,
    start: Option<FightStart>,
    dealt: i32,
    exchange: Exchange,
}

fn damage_record(
    state: &GameState,
    target: Entity,
    dealt: i32,
    cause: DamageCause,
) -> Option<DamageRecord> {
    let source = match cause {
        DamageCause::Melee { attacker, .. } | DamageCause::Ranged { attacker, .. } => {
            Some(attacker)
        }
        DamageCause::Spell { caster, .. } => Some(caster),
        DamageCause::Effect { .. } | DamageCause::Fall => None,
    };
    // A bleed's giver is kept on the effect by seq and name, so it is named even
    // when it is gone; an effect with none is the world's own.
    let given = match cause {
        DamageCause::Effect { effect } => state
            .part::<Giver>(effect)
            .map(|giver| (giver.seq, giver.name.clone())),
        _ => None,
    };
    let player = state.player;
    let giver_is_player = given.as_ref().is_some_and(|(seq, _)| {
        state
            .part::<SpawnSeq>(player)
            .is_some_and(|own| own.0 == *seq)
    });
    if target != player && source != Some(player) && !giver_is_player {
        return None;
    }
    let rolled = matches!(
        cause,
        DamageCause::Melee { .. } | DamageCause::Ranged { .. }
    );
    let (striker, source) = match (source, given) {
        (Some(source), _) => (who(state, source), Some(source)),
        (None, Some(_)) if giver_is_player => (Who::You, Some(player)),
        (None, Some((seq, name))) => (Who::Creature { seq, name }, find(state.reads(), seq)),
        (None, None) => (Who::World, None),
    };
    let struck = who(state, target);
    let distance = source
        .and_then(|source| Some(distance(at(state, source)?, at(state, target)?)))
        .unwrap_or(0);
    let turn = state.now.turn();
    let start = begin(state, &foes_in_view(state));
    Some(DamageRecord {
        rolled,
        start,
        dealt,
        exchange: Exchange::Blow(Blow {
            turn,
            striker,
            struck,
            odds: None,
            landed: Landed::Unrolled,
            damage: dealt,
            distance,
        }),
    })
}

fn record_damage(ledger: &mut Ledger, record: DamageRecord) {
    let Exchange::Blow(blow) = &record.exchange else {
        unreachable!("damage records a blow");
    };
    if record.rolled
        && let Some(Exchange::Blow(last)) = ledger.exchanges.iter_mut().rev().find(|exchange| {
            matches!(exchange, Exchange::Blow(last)
                if last.striker == blow.striker && last.struck == blow.struck && last.damage == 0
                    && matches!(last.landed, Landed::Hit | Landed::Graze))
        })
    {
        last.damage = record.dealt;
        return;
    }
    if ledger.fight.is_none() {
        ledger.fight = record.start;
        ledger.wear.fights += 1;
    }
    push(ledger, record.exchange);
}

/// The ledger write through an applier's mutation capability.
pub(crate) fn damage_resolve(
    r: &mut crate::base::resolve::Resolve<'_>,
    target: Entity,
    dealt: i32,
    cause: DamageCause,
) {
    let (player, record) = {
        let state = r.state();
        (state.player, damage_record(state, target, dealt, cause))
    };
    let Some(record) = record else {
        return;
    };
    if let Some(ledger) = r.parts::<&mut Ledger>(player) {
        record_damage(ledger, record);
    }
}

/// `Command::KeepLedger` applier, once a player turn after its action and before the
/// world answers: the step just taken, who is in view, when a fight begins and ends, and
/// the wear tally.
pub(crate) fn keep(r: &mut Resolve<'_>) {
    let player = r.state().player;
    let Some(here) = at(r.state(), player) else {
        return;
    };
    let Some(health) = health(r.state(), player) else {
        return;
    };
    let foes = foes_in_view(r.state());
    let turn = r.state().now.turn();
    let start = (!foes.is_empty())
        .then(|| begin(r.state(), &foes))
        .flatten();
    let low = health.current * 3 < health.max;
    let Some(previous) = r.state().part::<Ledger>(player).map(|ledger| ledger.at) else {
        return;
    };
    let stepped = previous.filter(|&from| from != here);
    let fled = stepped.is_some_and(|from| {
        foes.iter()
            .all(|&(_, foe)| distance(here, foe) > distance(from, foe))
    });
    // Whether a free step from where the player stood would have ended further from
    // every foe in view.
    let could_flee = previous.is_some_and(|from| {
        neighbours(from).into_iter().any(|to| {
            open(r.state(), to)
                && foes
                    .iter()
                    .all(|&(_, foe)| distance(to, foe) > distance(from, foe))
        })
    });
    let Some(ledger) = r.parts::<&mut Ledger>(player) else {
        return;
    };
    ledger.at = Some(here);
    if let Some(from) = stepped
        && ledger.fight.is_some()
    {
        let away = foes
            .iter()
            .map(|&(seq, foe)| (seq, distance(from, foe), distance(here, foe)))
            .collect();
        push(ledger, Exchange::Step { turn, away });
    }
    if foes.is_empty() {
        if ledger.fight.is_some() && turn.saturating_sub(ledger.last_hostile) >= CALM {
            ledger.fight = None;
            ledger.exchanges.clear();
            ledger.beside.clear();
            ledger.stayed = 0;
        }
    } else {
        ledger.last_hostile = turn;
        if ledger.fight.is_none() {
            ledger.fight = start;
            ledger.wear.fights += 1;
        }
    }
    ledger.beside = foes
        .iter()
        .filter(|&&(_, foe)| distance(here, foe) == 1)
        .map(|&(seq, _)| {
            let streak = ledger
                .beside
                .iter()
                .find(|&&(s, _)| s == seq)
                .map_or(0, |&(_, n)| n);
            (seq, streak + 1)
        })
        .collect();
    if low && !foes.is_empty() {
        if fled {
            ledger.stayed = 0;
        } else if could_flee {
            ledger.stayed += 1;
        }
        ledger.wear.low_turns += 1;
    } else if low {
        ledger.wear.low_turns += 1;
    } else {
        ledger.stayed = 0;
    }
    if health.current >= health.max {
        ledger.wear.fights = 0;
        ledger.wear.low_turns = 0;
    }
}

/// Notes health and pools on arriving at a floor (`dive::enter`).
pub(crate) fn arrive(state: &mut GameState) {
    let crate::base::dive::Place::Floor { dungeon, floor, .. } = state.place.clone() else {
        return;
    };
    let Some(health) = health(state, state.player) else {
        return;
    };
    let pools = pools(state);
    if let Some(ledger) = ledger_mut(state) {
        ledger.wear.arrival = Some(Arrival {
            dungeon,
            floor,
            health: health.current,
            max: health.max,
            pools,
        });
        ledger.at = None;
    }
}

pub(crate) fn neighbours((x, y): (i32, i32)) -> Vec<(i32, i32)> {
    let mut tiles = Vec::with_capacity(8);
    for dy in -1..=1 {
        for dx in -1..=1 {
            if (dx, dy) != (0, 0) {
                tiles.push((x + dx, y + dy));
            }
        }
    }
    tiles
}

/// A tile a creature could step onto now: open ground, nobody on it.
pub(crate) fn open(state: &GameState, (x, y): (i32, i32)) -> bool {
    Tile::is_open(state.map.get(x, y))
        && !state
            .select::<&Position>()
            .with::<&crate::base::components::BlocksMovement>()
            .iter()
            .any(|pos| (pos.x, pos.y) == (x, y))
}
