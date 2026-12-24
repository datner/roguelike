//! What a spark brings, as rules over base's vocabulary. The vocabulary and
//! the table resolution stay in `base::spark`.

pub(crate) use crate::base::spark::*;

use hecs::Entity;

use crate::base::entity::{Dozing, Hostile, Position, Sparks};
use crate::base::resolve::Resolve;
use crate::base::skill::Domain;
use crate::base::state::GameState;
use crate::discovery;

/// Applies `Command::Spark`: the first candidate whose requirements hold and
/// whose grant `learner` lacks is given. Candidates, in order: the `Sparks`
/// of the strongest-rated creature faced, then of whatever `learner` has
/// attached (its wielded item, followed style, spells), then `domain`'s
/// table. An exhausted list gives the table's first unconditional `Xp`.
pub(crate) fn bring(r: &mut Resolve<'_>, learner: Entity, domain: Domain) {
    let mut entries: Vec<SparkEntry> = Vec::new();
    let mut sources: Vec<Entity> = strongest(r.state(), learner).into_iter().collect();
    sources.extend(crate::holding::attached(r.state().reads(), learner));
    for source in sources {
        if let Some(sparks) = r.state().part::<Sparks>(source) {
            entries.extend(sparks.0.iter().cloned());
        }
    }
    let table = crate::base::spark::sparks(&r.state().blueprints)
        .get(&domain)
        .cloned()
        .unwrap_or_default();
    // Parts were checked at load; one that fails here is skipped.
    let candidates: Vec<Gift> = entries
        .iter()
        .filter_map(|entry| resolve(entry, &r.state().blueprints).ok())
        .chain(table.iter().cloned())
        .collect();
    let pick = candidates
        .into_iter()
        .find(|gift| meets(r.state(), learner, gift) && !holds(r.state(), learner, gift))
        .or_else(|| {
            table
                .iter()
                .find(|gift| matches!(gift.given, Given::Xp(_)) && gift.requires.is_empty())
                .cloned()
        });
    let Some(gift) = pick else {
        return;
    };
    let what = match &gift.given {
        Given::Xp(xp) => xp
            .iter()
            .filter_map(|(skill, _)| r.state().blueprints.skills().get(*skill))
            .map(|def| def.name.to_lowercase())
            .collect::<Vec<_>>()
            .join(" and "),
        Given::Granted(said, _) => said.clone(),
    };
    r.beside().log.push_kind(
        format!("Something comes clear: {what}."),
        crate::base::state::LineKind::Growth,
    );
    let player = r.state().player();
    if learner == player {
        crate::base::fx::at(r, learner, |at| crate::base::fx::Fx::Spark { at });
    }
    match gift.given {
        Given::Xp(xp) => crate::skill::gain_on(r, learner, &xp, player),
        Given::Granted(name, granted) => {
            discovery::bestow(r, learner, &name, granted);
        }
    }
}

fn meets(state: &GameState, learner: Entity, gift: &Gift) -> bool {
    gift.requires
        .iter()
        .all(|&req| discovery::met(state, learner, req))
        && gift
            .phase
            .as_ref()
            .is_none_or(|key| discovery::in_phase(state, key))
}

pub(crate) fn holds(state: &GameState, learner: Entity, gift: &Gift) -> bool {
    match &gift.given {
        Given::Granted(_, granted) => discovery::holds(state, learner, granted),
        Given::Xp(_) => false,
    }
}

/// The strongest-rated awake hostile `learner`'s world shows (as
/// `rating::faced` counts them); ties go to the earliest spawned.
pub(crate) fn strongest(state: &GameState, learner: Entity) -> Option<Entity> {
    // `select` yields in `SpawnSeq` order, so the index is the spawn order.
    let seen: Vec<(Entity, usize)> = state
        .select::<(Entity, &Position)>()
        .with::<&Hostile>()
        .without::<&Dozing>()
        .iter()
        .filter(|&(creature, pos)| {
            creature != learner && state.ground.memory.visible.get(pos.x, pos.y) == Some(&true)
        })
        .map(|(creature, _)| creature)
        .enumerate()
        .map(|(seq, creature)| (creature, seq))
        .collect();
    seen.into_iter()
        .map(|(creature, seq)| {
            (
                crate::rating::rating(state, creature),
                std::cmp::Reverse(seq),
                creature,
            )
        })
        .max_by_key(|&(rating, seq, _)| (rating, seq))
        .map(|(_, _, creature)| creature)
}

/// The odds of the moment in basis points: every awake hostile `learner`'s
/// world shows, summed, against its own rating, clamped to the meter's band
/// (docs/plans/sparks.md, Decisions).
pub(crate) fn odds(state: &GameState, learner: Entity) -> u32 {
    use crate::base::skill_book::{SPARK_ODDS_CAP, SPARK_ODDS_FLOOR};
    let own = crate::rating::rating(state, learner).max(1);
    let faced = crate::rating::faced(state, learner);
    (faced * 10_000 / own).clamp(SPARK_ODDS_FLOOR, SPARK_ODDS_CAP)
}
