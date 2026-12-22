//! How a blow resolved, as a value. The blow's rules stay in `combat`,
//! which re-exports this.

use hecs::Entity;

use crate::base::damage_type::DamageTypes;
use crate::base::entity::{Spends, Weapon};
use crate::base::equipment::equipped;
use crate::base::skill::SkillId;
use crate::base::state::Reads;

/// How `attacker` hits in melee: the dice and the stat bonus added to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Dice {
    pub min: i32,
    pub max: i32,
    pub bonus: i32,
    pub types: DamageTypes,
    /// The equipped weapon used (not for natural `Melee`), or the missile.
    pub weapon: Option<Entity>,
    /// The attacker's effective skill level at it (ADR 0017).
    pub level: u32,
    /// What its hit chance is reckoned from: `level` plus the stat modifier.
    pub accuracy: i32,
    /// A shot's launcher holds steady this many tiles; each tile beyond takes
    /// `FALLOFF_BP` off the hit chance. `None` for blows, throws and spells.
    pub steady: Option<i32>,
    /// Shot with an enemy beside the shooter: a bow wants room to draw.
    pub point_blank: bool,
    /// Drawn on the move: shot soon after another, with a step between.
    pub snap: bool,
    /// Loosed while the shooter's draw holds (docs/plans/ranged.md).
    pub aimed: bool,
    /// Percent more damage into an opening (`Spends`), from the blow's mods; 0 for
    /// what spends nothing, and for every missile.
    pub spends: u32,
}

impl Dice {
    /// The dice of one blow or missile, before skills: every field a strike's
    /// own (level, accuracy, draw state) starts at nothing.
    pub(crate) fn new(
        (min, max): (i32, i32),
        bonus: i32,
        types: DamageTypes,
        weapon: Option<Entity>,
    ) -> Self {
        Self {
            min,
            max,
            bonus,
            types,
            weapon,
            level: 0,
            accuracy: 0,
            steady: None,
            point_blank: false,
            snap: false,
            aimed: false,
            spends: 0,
        }
    }
}

/// How a blow resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Hit,
    /// Half damage, and only on-hit effects meant for grazes.
    Graze,
    /// A graze turned aside by this worn item: nothing gets through.
    Deflected(Entity),
    /// A hit turned aside whole by this worn shield: no damage, no graze.
    Blocked(Entity),
    Miss,
    /// No graze is even rolled.
    PerfectDodge,
}

/// A certain chance, in basis points.
pub(crate) const CERTAIN: u32 = 10_000;

/// The chances of each way a blow can land, in basis points (ADR 0017): what
/// `Consider<Strike>` asks. Parts at the attacker (`Side::Actor`), then the
/// defender (`Side::On`), adjust them (an ability that makes every dodge
/// perfect sets `perfect_bp` to `CERTAIN`); the strike's Do rolls them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Odds {
    pub hit_bp: u32,
    /// Asked only after a miss: dodged so cleanly that no graze is rolled.
    pub perfect_bp: u32,
    /// Asked only after a miss that wasn't a perfect dodge.
    pub graze_bp: u32,
    /// Asked only of a graze, and only with a `deflector`.
    pub deflect_bp: u32,
    /// The defender's worn item that would turn a graze aside.
    pub deflector: Option<Entity>,
    /// Asked only of a hit, and only with a `blocker`.
    pub block_bp: u32,
    /// The defender's worn shield that would turn a hit aside.
    pub blocker: Option<Entity>,
    /// Asked only of a hit: the chance it is a critical one. No draw at 0,
    /// which every blow has until content gives one (ADR 0037).
    pub crit_bp: u32,
    /// Percent more damage a critical hit deals.
    pub crit_pct: u32,
}

impl Odds {
    /// The chance, out of `CERTAIN`, that the blow ends as a graze: it
    /// misses, isn't dodged perfectly, grazes, and isn't deflected.
    pub(crate) fn graze_overall_bp(&self) -> u32 {
        let not = |bp: u32| u64::from(CERTAIN - bp.min(CERTAIN));
        let deflect = if self.deflector.is_some() {
            self.deflect_bp
        } else {
            0
        };
        let chance = not(self.hit_bp)
            * not(self.perfect_bp)
            * u64::from(self.graze_bp.min(CERTAIN))
            * not(deflect)
            / u64::from(CERTAIN).pow(3);
        u32::try_from(chance).unwrap_or(CERTAIN)
    }
}

/// How a technique shifts a blow (ADR 0024). The default is a plain bump.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct BlowMods {
    pub accuracy: i32,
    /// Percent added to the damage rolled; negative takes it away.
    pub damage_pct: i32,
    /// The skills the blow uses, for its level and its training, instead of
    /// the weapon's: a blow that is not plain weapon work.
    pub uses: Option<Vec<SkillId>>,
    /// Percent more the attacker learns from it.
    pub xp_pct: u32,
    /// Struck with the body, whatever is wielded (`Blow::unarmed`).
    pub unarmed: bool,
    /// Percent more damage when the target is an opening, if more than the
    /// opening's own (`Spends`, ADR 0036).
    pub spends: u32,
}

impl BlowMods {
    /// A plain bump's mods: none, but what the wielded weapon spends (the first
    /// worn `Weapon`, as `blow_strike` picks it). A weapon's `Spends` is for a
    /// bump only; a technique's blow carries its own.
    pub(crate) fn bump(reads: Reads<'_>, attacker: Entity) -> Self {
        let mut worn = equipped(reads, attacker);
        worn.sort_by_key(|&(_, part)| part);
        let spends = worn
            .into_iter()
            .find(|&(item, _)| reads.part::<Weapon>(item).is_some())
            .and_then(|(weapon, _)| reads.part::<Spends>(weapon).map(|spends| spends.0))
            .unwrap_or(0);
        Self {
            spends,
            ..Self::default()
        }
    }

    /// `amount` of damage after `damage_pct`; never negative.
    pub(crate) fn scale(&self, amount: i32) -> i32 {
        (amount * (100 + self.damage_pct) / 100).max(0)
    }
}

/// Percent more damage an aimed shot does, as well as its hit chance.
pub(crate) const AIMED_PCT: i32 = 50;

impl Dice {
    /// Lowest and highest damage before armor; never negative.
    pub fn range(self) -> (i32, i32) {
        let max = self.max.max(self.min);
        (
            self.aim_damage((self.min + self.bonus).max(0)),
            self.aim_damage((max + self.bonus).max(0)),
        )
    }

    /// `amount` with an aimed shot's `AIMED_PCT` more.
    pub(crate) fn aim_damage(self, amount: i32) -> i32 {
        if self.aimed {
            amount * (100 + AIMED_PCT) / 100
        } else {
            amount
        }
    }
}
