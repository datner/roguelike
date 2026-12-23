//! Health that grows (docs/plans/sturdiness.md): max health is the blueprint's base plus what
//! Toughness adds, and Toughness grows by being hurt in a fight. One place pays the skill off, as
//! ADR 0017 asks. Sturdiness stays a composite: armor, resistances and avoidance are their own
//! layers, grown elsewhere.

use hecs::{Entity, EntityBuilder};

use crate::base::resolve::{Mutate, Resolve};
use crate::command::DamageCause;
use crate::entity::{BaseHealth, Hardiness, Health, Skills, Wounds};
use crate::skill;
use crate::skill_book;
use crate::state::Reads;
use crate::verbs::Die;

/// What a new holder of `Hardiness` starts with (`GameState::spawn`): the blueprint's max as its
/// base, and its health grown by the Toughness it starts with.
#[derive(hecs::Bundle)]
pub struct Hardy {
    base: BaseHealth,
    health: Health,
}

/// `Hardy` for what `builder` holds, before the entity exists; `None` without `Hardiness` and
/// `Health`.
pub fn start(builder: &EntityBuilder, toughness: Option<skill::SkillId>) -> Option<Hardy> {
    let per_level = builder.get::<&Hardiness>()?.per_level;
    let health = *builder.get::<&Health>()?;
    let xp = toughness
        .zip(builder.get::<&Skills>())
        .map_or(0, |(toughness, skills)| skills.xp(toughness));
    let max = health.max + grown(per_level, xp);
    Some(Hardy {
        base: BaseHealth(health.max),
        health: Health {
            current: (health.current + (max - health.max).max(0)).min(max),
            max,
        },
    })
}

/// Max health from Toughness: `per_level` per level of `xp`.
fn grown(per_level: i32, xp: u32) -> i32 {
    per_level * i32::try_from(skill_book::level(xp)).unwrap_or(0)
}

/// Max health from Toughness right now.
pub fn from_toughness(reads: Reads<'_>, toughness: Option<skill::SkillId>, entity: Entity) -> i32 {
    let Some(per_level) = reads.part::<Hardiness>(entity).map(|h| h.per_level) else {
        return 0;
    };
    let xp = toughness.map_or(0, |toughness| {
        reads
            .part::<Skills>(entity)
            .map_or(0, |skills| skills.xp(toughness))
    });
    grown(per_level, xp)
}

/// Max health brought up to date with Toughness. What it gains is healed:
/// growing tougher never leaves you hurt.
pub fn refresh(on: &mut impl Mutate, entity: Entity) {
    let Some(base) = on.reads().part::<BaseHealth>(entity).map(|base| base.0) else {
        return;
    };
    let max = base
        + from_toughness(
            on.reads(),
            on.skills().core().map(|core| core.toughness),
            entity,
        );
    if let Some(health) = on.parts::<&mut Health>(entity) {
        let grown = max - health.max;
        health.max = max;
        health.current = (health.current + grown.max(0)).min(max);
    }
}

/// Takes `dealt` off `entity`'s health and returns what is left, `None` if it
/// has no health. Only the `Damage` Do calls it: this module is the one
/// writer of `Health` (the `health-owner` rule), so how much a creature has
/// can never drift from what grows and heals it. At 0 it queues `Die`: the
/// queue stamps it with the running `Damage`, and it lands before
/// `Done<Damage>`, so a killing blow's on-hit effects fizzle.
pub fn take(r: &mut Resolve<'_>, entity: Entity, dealt: i32) -> Option<i32> {
    let health = r.parts::<&mut Health>(entity)?;
    health.current -= dealt;
    let left = health.current;
    if left <= 0 {
        r.push(Die { entity }.into());
    }
    Some(left)
}

/// Heals `entity` by up to `amount`, never past its max; returns how much it
/// healed.
pub fn heal(on: &mut impl Mutate, entity: Entity, amount: i32) -> i32 {
    let Some(health) = on.parts::<&mut Health>(entity) else {
        return 0;
    };
    let healed = amount.clamp(0, (health.max - health.current).max(0));
    health.current += healed;
    healed
}

/// Heals `entity` in full.
pub fn fill(on: &mut impl Mutate, entity: Entity) {
    if let Some(health) = on.parts::<&mut Health>(entity) {
        health.current = health.max;
    }
}

/// What `hurt` touches on its target: the wound it owes, if any yet.
#[derive(hecs::Query)]
struct Hurt<'a> {
    wounds: Option<&'a mut Wounds>,
}

/// `target` took `dealt` from `cause`: hurt by an enemy, it trains Toughness
/// (stakes, so familiarity and novelty apply) and owes the wound for
/// Recovery to heal back. A fall is not a fight.
pub fn hurt(r: &mut Resolve<'_>, target: Entity, cause: DamageCause, dealt: i32) {
    let source = match cause {
        DamageCause::Melee { attacker, .. } | DamageCause::Ranged { attacker, .. } => attacker,
        DamageCause::Spell { caster, .. } => caster,
        DamageCause::Effect { effect } => effect,
        DamageCause::Fall => return,
    };
    let learner = r
        .reads()
        .entity(target)
        .is_some_and(|it| it.has::<crate::entity::Learner>());
    if dealt <= 0 || !learner {
        return;
    }
    let owed = u32::try_from(dealt).unwrap_or(0);
    let unwounded = match r.parts::<Hurt>(target) {
        Some(Hurt {
            wounds: Some(wounds),
        }) => {
            wounds.owed += owed;
            false
        }
        Some(Hurt { wounds: None }) => true,
        None => false,
    };
    if unwounded {
        r.give(target, Wounds { owed });
    }
    // Tempering: the blow's types name what answers them, and a bigger bite
    // of max health teaches more. Effect damage has no type; its effect's own
    // `Tempers` trained when it was given.
    let mut tempered: Vec<skill::SkillId> = {
        let book = r.skills();
        cause
            .types()
            .iter()
            .flat_map(|kind| book.tempered_by(kind).iter().copied())
            .collect()
    };
    tempered.sort();
    tempered.dedup();
    if !tempered.is_empty() {
        let max = r
            .reads()
            .part::<Health>(target)
            .map_or(1, |health| health.max)
            .max(1);
        let share = u32::try_from(i64::from(dealt) * 100 / i64::from(max)).unwrap_or(0);
        let xp = skill_book::BASE_XP * (10 + share) / 10;
        skill_book::train_resolve(r, target, &tempered, source, xp);
    }
    refresh(r, target);
}
