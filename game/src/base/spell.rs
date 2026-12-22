//! What a cast costs and the price-taking payload, as values. The rules that
//! price a cast and take it stay in `spell`, which re-exports these.

use crate::base::entity::{Blast, Mana, Pool, PoolRates, School, Stat};
use hecs::Entity;

use crate::base::action::{On, Verb};
use crate::base::components::{BlocksMovement, Dead, Stats};
use crate::base::entity::Position;
use crate::base::health::Health;
use crate::base::state::{GameState, Reads};

/// Whether a living creature or a blocker stands on `tile`: what a shape's
/// tiles and a shove's landing both stop at, so it is base's one read.
pub(crate) fn occupied(reads: Reads<'_>, tile: (i32, i32)) -> bool {
    reads
        .select::<(&Position, Option<&Health>, Option<&BlocksMovement>)>()
        .without::<&Dead>()
        .iter()
        .any(|(pos, health, blocks)| {
            (pos.x, pos.y) == tile && (health.is_some() || blocks.is_some())
        })
}

impl Verb for Cast {
    const NAME: &'static str = "Cast";
    type Ask = Casting;
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.spell)]
    }
}

/// A rune bursting at `at` for `caster`: the same as an area cast centred on
/// the rune. A cone or beam has no direction left, so it bursts on the rune's
/// tile alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Burst {
    pub caster: Entity,
    pub at: (i32, i32),
    pub blast: Blast,
    /// A rune says so in the log; a broken tool was already told by its landing.
    pub rune: bool,
}

impl Verb for Burst {
    const NAME: &'static str = "Burst";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.caster
    }
}

/// What a cast costs, set in its Consider by the discipline that claimed it,
/// and taken by `Pay`'s Do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Price {
    /// The spell recharges for this many ticks.
    Recharge(u64),
    Mana(u32),
    /// Heat banked on the caster, which may vent.
    Heat(u32),
    /// The caster's own health.
    Blood(i32),
    /// The scroll is used up.
    UseUp,
}

/// `caster` pays for a cast what the discipline that claimed it priced in
/// `Consider<Cast>`: the cast's first consequence, its own action so a part
/// may answer it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pay {
    pub caster: Entity,
    pub spell: Entity,
    pub price: Price,
}

impl Verb for Pay {
    const NAME: &'static str = "Pay";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.caster
    }
}

impl Pay {
    pub(crate) fn on(&self, _state: &GameState) -> On {
        On::Item(self.spell)
    }

    /// A consequence: the cast has paid its energy.
    pub(crate) fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }
}

/// `actor` casts `spell` at the tile `at` (ADR 0014): a verb (ADR 0037).
/// Its Consider is where foci change the cast, a discipline claims and prices
/// it (or refuses it) and armor adds a fizzle chance; its Do pushes `Pay`,
/// rolls the fizzle, then strikes every creature its footprint catches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cast {
    pub actor: Entity,
    pub spell: Entity,
    pub at: (i32, i32),
}

/// What `Consider<Cast>` asks, in priority order: a worn focus changes
/// `range`, `power` and `damage` first (`prio::FOCUS`); then the discipline
/// for the spell's school claims it (`way`), names the `stat` it scales with,
/// describes its price in `costs` (even when it then refuses, so a list can
/// show it) and sets the `price` `Pay` takes; a cast already claimed (a
/// scroll pays its own way, from `ask`) is left alone. Last, what could make
/// it fizzle, out of 10 000.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Casting {
    /// `None` for something that is no spell.
    pub school: Option<School>,
    pub range: i32,
    pub power: i32,
    /// Added to the damage roll.
    pub damage: i32,
    pub stat: Option<Stat>,
    pub costs: Vec<CostLine>,
    /// How the claiming discipline takes its price; `None` while unclaimed.
    pub way: Option<Way>,
    /// What `Pay` takes, as the claiming discipline priced it.
    pub price: Option<Price>,
    pub fizzle_bp: u32,
}

/// How a cast is paid for, set by the discipline that claims it. Decides
/// which discipline skill paying trains (ADR 0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    Cooldown,
    Mana,
    Heat,
    Blood,
    Scroll,
}

/// One price a cast takes, as the discipline that takes it describes it:
/// "2 mana", "6 turn recharge".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostLine {
    pub resource: String,
    pub amount: u64,
}

/// `caster`'s mana pool and its size and pace for their stats.
pub(crate) fn pool(reads: Reads<'_>, caster: Entity) -> Option<(Pool, PoolRates)> {
    let mana = reads.part::<Mana>(caster)?.0.clone();
    let stats = reads.part::<Stats>(caster).map(|stats| *stats);
    let rates = mana.rates(stats);
    Some((mana, rates))
}
