use hecs::Entity;

use crate::combat::Dice;
use crate::entity::{
    Area, Chain, Delay, Name, Scroll, Shape, Spell, SpellDamage, Stat, Stats, Summon,
};
use crate::holding;
use crate::ranged::{self, check_range};
use crate::skill::{self, SkillId};
use crate::state::{GameState, Reads};
use crate::view::CostLine;

use super::handlers::discipline_level;
use super::{Cast, Casting, Price, Way};

/// A cast as it would go now, checked the same way for the command, the aim
/// preview and the spell list.
#[derive(Debug, Clone)]
pub(crate) struct Ready {
    pub range: i32,
    /// `None` for a spell that does no damage, such as a pure summoning.
    pub strike: Option<Dice>,
    pub summon: Option<Summon>,
    /// A bolt that leaps on; ignored for an area.
    pub chain: Option<Chain>,
    /// Goes off later, from a rune; needs an `Area` and damage.
    pub delay: Option<Delay>,
    /// What the claiming disciplines will take, as they describe it.
    pub costs: Vec<CostLine>,
    /// The ground it covers; `None` for a bolt, which hits the first
    /// creature on its line.
    pub area: Option<Area>,
    /// Chance, out of 10 000, that it fizzles once paid for.
    pub fizzle_bp: u32,
    /// What `Pay` takes, as the claiming discipline priced it.
    pub(super) price: Option<Price>,
    /// The skills it uses (ADR 0017), trained when it catches an enemy.
    pub(super) skills: Vec<SkillId>,
    /// How it is paid for.
    pub(super) way: Option<Way>,
}

/// What `spell` hits for when `caster` casts it: its dice plus the caster's
/// modifier for `stat` (the claiming discipline's) and `extra` (from
/// `ModifyCast`), untyped. `None` if it does no damage.
pub(super) fn strike(
    reads: Reads<'_>,
    caster: Entity,
    spell: Entity,
    stat: Option<Stat>,
    extra: i32,
) -> Option<Dice> {
    let damage = *reads.part::<SpellDamage>(spell)?;
    let bonus = reads
        .part::<Stats>(caster)
        .zip(stat)
        .map_or(0, |(stats, stat)| stats.modifier(stat));
    Some(Dice {
        min: damage.min,
        max: damage.max,
        bonus: bonus + extra,
        types: damage.types,
        level: 0,
        accuracy: 0,
        weapon: None,
        steady: None,
        point_blank: false,
        snap: false,
        aimed: false,
        spends: 0,
    })
}

/// Whether `actor` can try to cast `spell`: they know it (it is in their
/// `Attachments`) or carry it as a scroll.
fn has(reads: Reads<'_>, actor: Entity, spell: Entity) -> bool {
    holding::attached(reads, actor).contains(&spell)
        || (reads.part::<Scroll>(spell).is_some()
            && holding::carried(reads, actor).contains(&spell))
}

/// `actor` casting `spell`: they must know it and a discipline must claim
/// its school and allow it.
pub(crate) fn name(reads: Reads<'_>, spell: Entity) -> String {
    reads
        .part::<Name>(spell)
        .map_or_else(|| "spell".to_string(), |name| name.0.clone())
}

pub(crate) fn ready_cast(state: &GameState, actor: Entity, spell: Entity) -> Result<Ready, String> {
    match inspect_cast(state, actor, spell)? {
        (_, Some(reason)) => Err(reason),
        (ready, None) => Ok(ready),
    }
}

/// `ready_cast`, except that a cast the disciplines refuse still comes back,
/// with the reason worded from its `Why`, so a spell list can show it; `Err`
/// only if `actor` doesn't know `spell`. It is `Consider<Cast>` and nothing
/// more (`action::preview`), so it is what the Do will get.
pub(crate) fn inspect_cast(
    state: &GameState,
    actor: Entity,
    spell: Entity,
) -> Result<(Ready, Option<String>), String> {
    let world = &state.world;
    if !knows(Reads::of(world), actor, spell) {
        return Err("You don't know that spell.".to_string());
    }
    // No part asks where a cast is aimed: its own tile stands in.
    let at = ranged::position(state, actor).unwrap_or_default();
    let asked = crate::action::preview(state, Cast { actor, spell, at });
    let blocked = asked.refused.map(|why| {
        let with = name(Reads::of(world), spell);
        state.blueprints.reasons().words(why.reason, &with, "")
    });
    Ok((ready_from(state, actor, spell, asked.ask), blocked))
}

/// Whether `actor` can try to cast `spell` at all: they know it, it is a
/// spell, and it does something.
pub(super) fn knows(reads: Reads<'_>, actor: Entity, spell: Entity) -> bool {
    has(reads, actor, spell)
        && reads.part::<Spell>(spell).is_some()
        && (reads.part::<SpellDamage>(spell).is_some() || reads.part::<Summon>(spell).is_some())
}

/// The cast `casting` (its Consider's answer) describes, as `actor` would
/// cast `spell` now: one answer for the Do and every preview.
pub(super) fn ready_from(
    state: &GameState,
    actor: Entity,
    spell: Entity,
    casting: Casting,
) -> Ready {
    let world = &state.world;
    // Skill steadies the cast and strengthens it, as it does a blow.
    let skills = skill::cast(Reads::of(world), state.blueprints.skills(), spell);
    let level = skill::effective(Reads::of(world), state.blueprints.skills(), actor, &skills);
    Ready {
        range: casting.range,
        strike: strike(Reads::of(world), actor, spell, casting.stat, casting.damage).map(
            |mut strike| {
                strike.level = level;
                strike.bonus += skill::damage_bonus(level);
                strike
            },
        ),
        summon: state.part::<Summon>(spell).map(|summon| *summon),
        chain: state.part::<Chain>(spell).map(|chain| *chain),
        delay: state.part::<Delay>(spell).map(|delay| *delay),
        costs: casting.costs,
        area: state.part::<Area>(spell).map(|area| *area),
        // Reading a scroll well is a skill of its own.
        fizzle_bp: skill::steadied(
            casting.fizzle_bp,
            level
                + match casting.way {
                    Some(Way::Scroll) => {
                        discipline_level(Reads::of(world), &state.blueprints, actor, Way::Scroll)
                    }
                    _ => 0,
                },
        ),
        price: casting.price,
        skills,
        way: casting.way,
    }
}

/// Why `Cast` is refused, if it is.
pub(crate) fn check_cast(
    state: &GameState,
    actor: Entity,
    spell: Entity,
    at: (i32, i32),
) -> Result<(), String> {
    check_target(state, actor, &ready_cast(state, actor, spell)?, at)
}

/// Whether `at` is a tile the spell can be aimed at. Bolts and bursts are
/// aimed at a point, which must be in range and in view; cones and beams at
/// a direction, any tile but the caster's; a nova is not aimed at all.
pub(crate) fn check_target(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    at: (i32, i32),
) -> Result<(), String> {
    match ready.area.map(|area| area.shape) {
        None | Some(Shape::Burst { .. }) => check_range(state, actor, ready.range, at),
        Some(Shape::Cone | Shape::Beam) => match ranged::position(state, actor) {
            Some(from) if from == at => Err("You can't aim at yourself.".to_string()),
            Some(_) => Ok(()),
            None => Err("You can't aim from nowhere.".to_string()),
        },
        Some(Shape::Nova { .. }) => Ok(()),
    }
}
