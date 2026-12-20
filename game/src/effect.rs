//! Timed effects (ADR 0006): entities attached to a target, carrying
//! `Timed { start, duration }`. Whether an effect is active is always read
//! from those timestamps; timers only perform end-of-effect side effects and
//! periodic ticks, and each one re-checks the timestamps before acting.

use hecs::Entity;

use crate::base::resolve::{Mutate, Resolve};
use crate::blueprint::BlueprintId;
use crate::blueprint::ResolvedBlueprint;
use crate::command::{Command, DamageCause};
use crate::damage::Damage;
use crate::entity::{
    Binding, Blast, Bleeding, Braced, Duration, EffectTarget, Giver, Name, OffBalance, Position,
    Quiet, SpawnSeq, Timed,
};
use crate::grammar::Subject;
use crate::spawn::Spawn;
use crate::spell;
use crate::state::{GameState, Reads};
use crate::time::{Tick, Timer};
use crate::verbs::{ApplyEffect, BleedTick, ExpireEffect, ModifyDuration};

/// 10 000 basis points = 100%.
pub const BASIS_POINTS: u64 = 10_000;

/// A change to an effect's duration. Integer math, rounding down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationChange {
    /// Scale the whole duration, measured from the start.
    ScaleTotal(u32),
    /// Scale only what is left at the current tick.
    ScaleRemaining(u32),
    /// Lengthen (or, negative, shorten) by a number of ticks; floors at 0.
    AddTicks(i64),
}

impl DurationChange {
    /// The new total duration of `timed` when this change is applied at `now`.
    pub fn apply(self, timed: Timed, now: Tick) -> u64 {
        match self {
            DurationChange::ScaleTotal(bp) => scale(timed.duration, bp),
            DurationChange::ScaleRemaining(bp) => {
                let elapsed = now.since(timed.start).min(timed.duration);
                elapsed + scale(timed.duration - elapsed, bp)
            }
            DurationChange::AddTicks(ticks) if ticks >= 0 => {
                timed.duration.saturating_add(ticks.unsigned_abs())
            }
            DurationChange::AddTicks(ticks) => timed.duration.saturating_sub(ticks.unsigned_abs()),
        }
    }
}

fn scale(ticks: u64, bp: u32) -> u64 {
    let scaled = u128::from(ticks) * u128::from(bp) / u128::from(BASIS_POINTS);
    u64::try_from(scaled).unwrap_or(u64::MAX)
}

/// Makes `creature` an opening: queues the `OffBalance` effect on it. The one
/// place the openings made by the ground, a shove and a deflected blow share;
/// re-applying does what `ApplyEffect` does for any effect.
#[cfg(test)]
pub(crate) fn unbalance(state: &mut GameState, creature: Entity) {
    if creature != state.player {
        crate::hint::fire(state, crate::hint::Trigger::Opening);
    }
    if let Some(reeling) = state.blueprints.id("OffBalance") {
        state.commands.push_back(
            ApplyEffect {
                target: creature,
                blueprint: reeling,
                giver: None,
            }
            .into(),
        );
    }
}

/// `unbalance` through the applier's capability.
pub(crate) fn unbalance_resolve(r: &mut Resolve<'_>, creature: Entity) {
    if creature != r.state().player {
        let fresh = crate::hint::fresh(r.state(), crate::hint::Trigger::Opening);
        let beside = r.beside();
        crate::hint::keep(beside.log, beside.kept, fresh);
    }
    if let Some(reeling) = r.state().blueprints.id("OffBalance") {
        r.push(
            ApplyEffect {
                target: creature,
                blueprint: reeling,
                giver: None,
            }
            .into(),
        );
    }
}

/// The `OffBalance` effects now holding `creature` open. A creature is open or
/// it is not: more than one is never made (`apply_effect` refreshes instead),
/// but every one found is spent.
pub(crate) fn openings(reads: Reads<'_>, creature: Entity, now: Tick) -> Vec<Entity> {
    reads
        .select::<(Entity, &EffectTarget, &Timed)>()
        .with::<&OffBalance>()
        .iter()
        .filter(|&(_, target, timed)| target.0 == creature && timed.is_active(now))
        .map(|(effect, ..)| effect)
        .collect()
}

/// Whether `creature` is open (ADR 0036): an active `OffBalance` on it, or a
/// wind-up under way. Everything that asks whether a creature is open asks
/// this.
pub(crate) fn is_open(reads: Reads<'_>, creature: Entity, now: Tick) -> bool {
    !openings(reads, creature, now).is_empty()
        || crate::technique::winding_up(reads, creature).is_some()
}

/// The `Braced` effects holding `creature`: active, or ended at this very
/// tick, so the shove a blow carries (queued after the damage that spent the
/// brace) still finds it.
pub(crate) fn braces(reads: Reads<'_>, creature: Entity, now: Tick) -> Vec<Entity> {
    reads
        .select::<(Entity, &EffectTarget, &Timed)>()
        .with::<&Braced>()
        .iter()
        .filter(|&(_, target, timed)| target.0 == creature && timed.end() >= now)
        .map(|(effect, ..)| effect)
        .collect()
}

/// Ends `creature`'s brace now (the same scaling `spend` uses), if it has one:
/// at its next action, or when the blow it was braced for lands.
pub(crate) fn end_brace(state: &mut GameState, creature: Entity) {
    for effect in braces(state.reads(), creature, state.now) {
        modify_duration(state, effect, DurationChange::ScaleRemaining(0));
    }
}

/// How much more an attack that `spends` (its own `Spends`, or 0) deals if it
/// hits `creature` now: `None` when it is not open, else the larger of
/// `spends` and the opening's `bonus_pct` (a wind-up's is the one content's
/// `OffBalance` gives). Pure, so the odds, the aim and the attack agree.
pub(crate) fn bonus(state: &GameState, creature: Entity, spends: u32) -> Option<u32> {
    if !is_open(state.reads(), creature, state.now) {
        return None;
    }
    let held = openings(state.reads(), creature, state.now)
        .into_iter()
        .filter_map(|effect| state.part::<OffBalance>(effect).map(|off| off.bonus_pct))
        .max();
    let opening = held.or_else(|| {
        let id = state.blueprints.id("OffBalance")?;
        state.blueprints.by_id(id)?.bonus_pct()
    });
    Some(opening.unwrap_or(0).max(spends))
}

/// What an attack that `spends` and has just hit `target` pays into an
/// opening (`bonus`), read at the hit; an open target's opening is spent here
/// (ADR 0036). Every attack's hit calls it once per creature: a blow, a shot,
/// a spell's damage at each creature it catches.
/// `pay` through the applier's capability.
pub(crate) fn pay_resolve(r: &mut Resolve<'_>, target: Entity, spends: u32) -> Option<u32> {
    let paid = bonus(r.state(), target, spends);
    if paid.is_some() {
        spend_resolve(r, target);
    }
    paid
}

/// `amount` of damage with `bonus` (from `bonus`) added, in percent: what
/// `Strike`'s Do adds for an opening, for tests to check it against.
#[cfg(test)]
pub(crate) fn paid(amount: i32, bonus: Option<u32>) -> i32 {
    amount * (100 + i32::try_from(bonus.unwrap_or(0)).unwrap_or(0)) / 100
}

/// Ends `creature`'s opening now, through `ModifyDuration`'s own rule: what is
/// left of it is scaled to nothing, and its expiry follows at once. A wind-up
/// is open but not spent: it goes on.
///
/// An opening is spent by an action, not by a hit (ADR 0036): the action reads
/// whether a creature is open when it first hits it (`bonus`) and spends it
/// there, before any rider, so a rider that reopens it lands on a creature
/// that is no longer open. No action has an identity yet: today every action
/// hits a creature at most once and nothing echoes, so reading openness at
/// the hit is deciding once per action. The first action that hits one
/// creature twice, or echoes, needs the action id ADR 0036 describes.
#[cfg(test)]
pub(crate) fn spend(state: &mut GameState, creature: Entity) {
    for effect in openings(state.reads(), creature, state.now) {
        modify_duration(state, effect, DurationChange::ScaleRemaining(0));
    }
}

/// `spend` through the applier's capability.
pub(crate) fn spend_resolve(r: &mut Resolve<'_>, creature: Entity) {
    let effects = openings(r.state().reads(), creature, r.state().now);
    for effect in effects {
        modify_duration_resolve(r, effect, DurationChange::ScaleRemaining(0));
    }
}

/// `ApplyEffect` applier: spawns `blueprint`, starts it now, and attaches it
/// to `target`. A target that is gone (e.g. killed by the hit that applied
/// the effect) is a silent no-op.
#[cfg(test)]
pub(crate) fn apply_effect(
    state: &mut GameState,
    target: Entity,
    blueprint: BlueprintId,
    giver: Option<Entity>,
) {
    // Every line an opening makes (the stagger, the effect's start) is an
    // `Opening` to the log.
    let opening = state
        .blueprints
        .by_id(blueprint)
        .is_some_and(ResolvedBlueprint::is_opening);
    state.log.making_opening(opening);
    make_effect(state, target, blueprint, giver);
    state.log.making_opening(false);
}

#[cfg(test)]
fn make_effect(
    state: &mut GameState,
    target: Entity,
    blueprint: BlueprintId,
    giver: Option<Entity>,
) {
    if state.entity(target).is_none() {
        return;
    }
    if let Some(command) = crate::sleep::harmed(state, target) {
        state.commands.push_back(command);
    }
    let opening = state
        .blueprints
        .by_id(blueprint)
        .is_some_and(ResolvedBlueprint::is_opening);
    // Making an opening breaks a wind-up; plain damage does not (ADR 0036).
    if opening {
        crate::technique::stagger(state, target);
        if let Some(who) = state
            .part::<crate::entity::SpawnSeq>(target)
            .map(|who| *who)
        {
            crate::fx::at(state, target, |at| crate::fx::Fx::Opened { who, at });
        }
    }
    // One opening, not two: re-applying `OffBalance` renews the one it has, so
    // its odds count once and one blow spends it all.
    if opening && let Some(&held) = openings(state.reads(), target, state.now).first() {
        let elapsed = state
            .part::<Timed>(held)
            .map_or(0, |timed| state.now.since(timed.start));
        let renewed = i64::try_from(elapsed).unwrap_or(i64::MAX);
        modify_duration(state, held, DurationChange::AddTicks(renewed));
        return;
    }
    // On-hit effects are checked for a `Duration` at load.
    let duration = state
        .blueprints
        .by_id(blueprint)
        .and_then(ResolvedBlueprint::duration);
    debug_assert!(
        duration.is_some(),
        "effect blueprint {blueprint:?} has no Duration"
    );
    let Some(duration) = duration else {
        return;
    };
    let timed = Timed {
        start: state.now,
        duration,
    };
    let mut spawn = Spawn::id(blueprint)
        .with(timed)
        .with(EffectTarget(target))
        .attached_to(target);
    if let Some(giver) = giver
        && let Some(seq) = state.part::<SpawnSeq>(giver).map(|seq| seq.0)
    {
        let name = state
            .part::<Name>(giver)
            .map_or_else(|| "something".to_string(), |name| name.0.clone());
        spawn = spawn.with(Giver { seq, name });
    }
    let effect = match state.spawn(spawn) {
        Ok(effect) => effect,
        Err(err) => {
            state.log.push(format!("Error: cannot apply effect: {err}"));
            return;
        }
    };
    // Its length now lives in `Timed`.
    state.forget::<Duration>(effect);

    // Tempering: a learner given a harmful effect trains what answers it.
    // Only a learner: `refresh` below would also reset the max health a
    // bench scenario raised by hand on a creature that no longer learns.
    let learns = has(state, target, |view| {
        view.satisfies::<&crate::entity::Learner>()
    });
    let tempered: Vec<crate::skill::SkillId> = state
        .part::<crate::entity::Tempers>(effect)
        .map(|tempers| {
            let book = state.blueprints.skills();
            tempers.0.iter().filter_map(|name| book.id(name)).collect()
        })
        .unwrap_or_default();
    if learns && !tempered.is_empty() {
        crate::skill::train(
            state,
            target,
            &tempered,
            giver.unwrap_or(effect),
            crate::skill::BASE_XP,
        );
        crate::health::refresh(state, target);
    }

    // The name completes the sentence, as in the expiry message.
    let name = state.part::<Name>(effect).map(|n| n.0.clone());
    if let Some(name) = name
        && !has(state, effect, |view| view.has::<Quiet>())
    {
        let subject = Subject::of(state.reads(), target);
        state
            .log
            .push_clause(&subject, subject.predicate("start", &name));
    }

    let interval = state
        .part::<Bleeding>(effect)
        .map(|bleeding| bleeding.interval);
    if let Some(interval) = interval {
        // A zero interval would fire forever within one tick.
        let at = state.now.after(interval.max(1));
        crate::time::schedule(state, at, Timer::BleedTick(effect));
    }
    schedule_expiry(state, effect);
}

/// `apply_effect` through the applier's capability.
pub(crate) fn apply_effect_resolve(
    r: &mut Resolve<'_>,
    target: Entity,
    blueprint: BlueprintId,
    giver: Option<Entity>,
) {
    let opening = r
        .state()
        .blueprints
        .by_id(blueprint)
        .is_some_and(ResolvedBlueprint::is_opening);
    r.beside().log.making_opening(opening);
    make_effect_resolve(r, target, blueprint, giver);
    r.beside().log.making_opening(false);
}

fn make_effect_resolve(
    r: &mut Resolve<'_>,
    target: Entity,
    blueprint: BlueprintId,
    giver: Option<Entity>,
) {
    if r.state().entity(target).is_none() {
        return;
    }
    if let Some(command) = crate::sleep::harmed(r.state(), target) {
        r.push(command);
    }
    let opening = r
        .state()
        .blueprints
        .by_id(blueprint)
        .is_some_and(ResolvedBlueprint::is_opening);
    if opening {
        crate::technique::stagger_resolve(r, target);
        if let Some(who) = r
            .state()
            .part::<crate::entity::SpawnSeq>(target)
            .map(|who| *who)
        {
            crate::fx::at(r, target, |at| crate::fx::Fx::Opened { who, at });
        }
    }
    if opening && let Some(&held) = openings(r.state().reads(), target, r.state().now).first() {
        let elapsed = r
            .state()
            .part::<Timed>(held)
            .map_or(0, |timed| r.state().now.since(timed.start));
        let renewed = i64::try_from(elapsed).unwrap_or(i64::MAX);
        modify_duration_resolve(r, held, DurationChange::AddTicks(renewed));
        return;
    }
    let duration = r
        .state()
        .blueprints
        .by_id(blueprint)
        .and_then(ResolvedBlueprint::duration);
    debug_assert!(
        duration.is_some(),
        "effect blueprint {blueprint:?} has no Duration"
    );
    let Some(duration) = duration else {
        return;
    };
    let timed = Timed {
        start: r.state().now,
        duration,
    };
    let mut spawn = Spawn::id(blueprint)
        .with(timed)
        .with(EffectTarget(target))
        .attached_to(target);
    if let Some(giver) = giver
        && let Some(seq) = r.state().part::<SpawnSeq>(giver).map(|seq| seq.0)
    {
        let name = r
            .state()
            .part::<Name>(giver)
            .map_or_else(|| "something".to_string(), |name| name.0.clone());
        spawn = spawn.with(Giver { seq, name });
    }
    let effect = match r.spawn(spawn) {
        Ok(effect) => effect,
        Err(err) => {
            r.beside()
                .log
                .push(format!("Error: cannot apply effect: {err}"));
            return;
        }
    };
    r.forget::<Duration>(effect);

    let learns = has(r.state(), target, |view| {
        view.satisfies::<&crate::entity::Learner>()
    });
    let tempered: Vec<crate::skill::SkillId> = r
        .state()
        .part::<crate::entity::Tempers>(effect)
        .map(|tempers| {
            let book = r.state().blueprints.skills();
            tempers.0.iter().filter_map(|name| book.id(name)).collect()
        })
        .unwrap_or_default();
    if learns && !tempered.is_empty() {
        crate::skill::train_resolve(
            r,
            target,
            &tempered,
            giver.unwrap_or(effect),
            crate::skill::BASE_XP,
        );
        crate::health::refresh(r, target);
    }

    let name = r.state().part::<Name>(effect).map(|n| n.0.clone());
    if let Some(name) = name
        && !has(r.state(), effect, |view| view.has::<Quiet>())
    {
        let subject = Subject::of(r.state().reads(), target);
        r.beside()
            .log
            .push_clause(&subject, subject.predicate("start", &name));
    }

    let interval = r
        .state()
        .part::<Bleeding>(effect)
        .map(|bleeding| bleeding.interval);
    if let Some(interval) = interval {
        let at = r.state().now.after(interval.max(1));
        r.schedule(at, Timer::BleedTick(effect));
    }
    schedule_expiry_resolve(r, effect);
}

crate::action::rules_with_act!(ApplyEffectRules for ApplyEffect, |verb, r, _action| {
    apply_effect_resolve(r, verb.target, verb.blueprint, verb.giver);
});

crate::action::rules_with_act!(BleedTickRules for BleedTick, |verb, r, _action| {
    bleed_tick(r, verb.0);
});

crate::action::rules_with_act!(ModifyDurationRules for ModifyDuration, |verb, r, _action| {
    modify_duration_resolve(r, verb.effect, verb.change);
});

// A wind-up's blow lands inside this action, so its `Strike` is caused by it.
crate::action::rules_with_act!(ExpireEffectRules for ExpireEffect, |verb, r, action| {
    expire_effect_resolve(r, verb.0, Some(crate::action::Cause::Consequence(action.id)));
});

/// `ModifyDuration` applier. Always schedules an expiry check at the new
/// end; any timer for the old end stays queued and fires as a no-op.
pub(crate) fn modify_duration(state: &mut GameState, effect: Entity, change: DurationChange) {
    let now = state.now;
    let Some(timed) = Mutate::parts::<&mut Timed>(state, effect) else {
        return;
    };
    timed.duration = change.apply(*timed, now);
    schedule_expiry(state, effect);
}

/// `ModifyDuration` on the applier's mutation capability.
pub(crate) fn modify_duration_resolve(r: &mut Resolve<'_>, effect: Entity, change: DurationChange) {
    let now = r.state().now;
    let Some(timed) = r.parts::<&mut Timed>(effect) else {
        return;
    };
    timed.duration = change.apply(*timed, now);
    schedule_expiry_resolve(r, effect);
}

/// Expire at the effect's current end, or right now if that has passed.
pub(crate) fn schedule_expiry(state: &mut GameState, effect: Entity) {
    let Some(at) = expiry_at(state.reads(), state.now, effect) else {
        return;
    };
    crate::time::schedule(state, at, Timer::ExpireEffect(effect));
}

/// `schedule_expiry` without handing the applier the whole world.
pub(crate) fn schedule_expiry_resolve(r: &mut Resolve<'_>, effect: Entity) {
    let Some(at) = expiry_at(r.state().reads(), r.state().now, effect) else {
        return;
    };
    r.schedule(at, Timer::ExpireEffect(effect));
}

fn expiry_at(reads: Reads<'_>, now: Tick, effect: Entity) -> Option<Tick> {
    let timed = *reads.part::<Timed>(effect)?;
    Some(timed.end().max(now))
}

/// `ExpireEffect` applier: a no-op unless `effect` still exists and its end
/// has passed.
#[cfg(test)]
pub(crate) fn expire_effect(
    state: &mut GameState,
    effect: Entity,
    cause: Option<crate::action::Cause>,
) {
    let Some((timed, target)) = timed_target(state, effect) else {
        return;
    };
    if timed.is_active(state.now) {
        return;
    }

    let name = state.part::<Name>(effect).map(|n| n.0.clone());
    if let Some(name) = name
        && !has(state, effect, |view| view.has::<Quiet>())
    {
        let subject = Subject::of(state.reads(), target);
        state.log.push(subject.sentence("stop", &name));
    }
    let binding = has(state, effect, |view| view.has::<Binding>());
    let telegraph = state
        .part::<crate::entity::Telegraph>(effect)
        .map(|t| (*t).clone());
    let blast = state.part::<Blast>(effect).map(|blast| *blast);
    let at = state.part::<Position>(effect).map(|pos| (pos.x, pos.y));
    state.detach(target, effect);
    state.drop_entity(effect);
    if binding {
        state
            .commands
            .push_back(Command::from(crate::verbs::Dismiss(target)));
    }
    if let Some(telegraph) = telegraph {
        crate::technique::land(state, target, &telegraph, cause);
    }
    if let (Some(blast), Some(at)) = (blast, at) {
        spell::detonate(state, target, at, blast);
    }
}

/// `expire_effect` through the applier's capability.
pub(crate) fn expire_effect_resolve(
    r: &mut Resolve<'_>,
    effect: Entity,
    cause: Option<crate::action::Cause>,
) {
    let Some((timed, target)) = timed_target(r.state(), effect) else {
        return;
    };
    if timed.is_active(r.state().now) {
        return;
    }
    let name = r.state().part::<Name>(effect).map(|n| n.0.clone());
    if let Some(name) = name
        && !has(r.state(), effect, |view| view.has::<Quiet>())
    {
        let subject = Subject::of(r.state().reads(), target);
        r.beside().log.push(subject.sentence("stop", &name));
    }
    let binding = has(r.state(), effect, |view| view.has::<Binding>());
    let telegraph = r
        .state()
        .part::<crate::entity::Telegraph>(effect)
        .map(|t| (*t).clone());
    let blast = r.state().part::<Blast>(effect).map(|blast| *blast);
    let at = r.state().part::<Position>(effect).map(|pos| (pos.x, pos.y));
    r.detach(target, effect);
    r.drop_entity(effect);
    if binding {
        r.push(Command::from(crate::verbs::Dismiss(target)));
    }
    if let Some(telegraph) = telegraph {
        crate::technique::land_resolve(r, target, &telegraph, cause);
    }
    if let (Some(blast), Some(at)) = (blast, at) {
        spell::detonate_resolve(r, target, at, blast);
    }
}

/// Holds `summon` in the world for `lifetime` ticks from now: a timed
/// `Binding` effect on it, which dismisses it on expiry. Being an effect,
/// `ModifyDuration` lengthens or shortens it like any other.
#[cfg(test)]
pub(crate) fn bind(state: &mut GameState, summon: Entity, lifetime: u64) {
    let timed = Timed {
        start: state.now,
        duration: lifetime,
    };
    let spawn = Spawn::blueprint("Binding")
        .with(timed)
        .with(EffectTarget(summon))
        .with(Binding)
        .attached_to(summon);
    match state.spawn(spawn) {
        Ok(effect) => schedule_expiry(state, effect),
        Err(err) => state.log.push(format!("Error: cannot bind summon: {err}")),
    }
}

/// `bind` through the applier's capability.
pub(crate) fn bind_resolve(r: &mut Resolve<'_>, summon: Entity, lifetime: u64) {
    let timed = Timed {
        start: r.state().now,
        duration: lifetime,
    };
    let spawn = Spawn::blueprint("Binding")
        .with(timed)
        .with(EffectTarget(summon))
        .with(Binding)
        .attached_to(summon);
    match r.spawn(spawn) {
        Ok(effect) => schedule_expiry_resolve(r, effect),
        Err(err) => r
            .beside()
            .log
            .push(format!("Error: cannot bind summon: {err}")),
    }
}

/// `BleedTick` applier: damages the target and queues the next tick, but
/// only while the effect is active. Rescheduling even when the next tick
/// falls past the current end keeps bleeding going if the effect is extended.
pub(crate) fn bleed_tick(r: &mut Resolve, effect: Entity) {
    let Some((timed, target)) = r
        .parts::<(&Timed, &EffectTarget)>(effect)
        .map(|(timed, target)| (*timed, target.0))
    else {
        return;
    };
    let Some(bleeding) = r.parts::<&Bleeding>(effect).copied() else {
        return;
    };
    let now = r.state().now;
    if !timed.is_active(now) {
        return;
    }
    r.push(
        Damage {
            target,
            amount: bleeding.damage,
            cause: DamageCause::Effect { effect },
        }
        .into(),
    );
    // A zero interval would fire forever within one tick.
    let at = now.after(bleeding.interval.max(1));
    r.schedule(at, Timer::BleedTick(effect));
}

/// Whether `entity` is there and `view` says yes of it.
fn has(
    state: &GameState,
    entity: Entity,
    view: impl FnOnce(crate::state::EntityView<'_>) -> bool,
) -> bool {
    state.entity(entity).is_some_and(view)
}

fn timed_target(state: &GameState, effect: Entity) -> Option<(Timed, Entity)> {
    let timed = *state.part::<Timed>(effect)?;
    let target = state.part::<EffectTarget>(effect)?.0;
    Some((timed, target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Attack;
    use crate::entity::{Energy, Health, Melee, OnHit, OnHitEntry};
    use crate::holding;
    use crate::state::tests::bare_state;
    use crate::testkit::{last_log, sure_hits, thing};
    use crate::time::{Step, step};
    use crate::verbs::Die;

    /// Bare state with an unscheduled player, so only timers move the clock.
    fn quiet_state() -> GameState {
        let mut state = bare_state();
        state.take::<Energy>(state.player).unwrap();
        state
    }

    fn apply_bleeding(state: &mut GameState) -> Entity {
        let target = state.player;
        apply_bleeding_to(state, target)
    }

    fn apply_bleeding_to(state: &mut GameState, target: Entity) -> Entity {
        let blueprint = state.blueprints.id("Bleeding").unwrap();
        state.run(
            ApplyEffect {
                target,
                blueprint,
                giver: None,
            }
            .into(),
        );
        *holding::attached(state.reads(), target).last().unwrap()
    }

    /// Fires every timer due up to and including `tick`, then sets the
    /// clock there.
    fn run_until(state: &mut GameState, tick: u64) {
        while state.timers.next_due().is_some_and(|due| due <= Tick(tick)) {
            assert_ne!(step(state), Step::GameOver, "the scheduler has stopped");
        }
        state.now = state.now.max(Tick(tick));
    }

    fn modify(state: &mut GameState, effect: Entity, change: DurationChange) {
        state.run(Command::from(crate::verbs::ModifyDuration {
            effect,
            change,
        }));
    }

    fn timed(state: &GameState, effect: Entity) -> Timed {
        *state.part::<Timed>(effect).unwrap()
    }

    fn health(state: &GameState) -> i32 {
        state.part::<Health>(state.player).unwrap().current
    }

    #[test]
    fn applying_an_effect_starts_it_now_and_attaches_it() {
        let mut state = quiet_state();
        state.now = Tick(40);
        let effect = apply_bleeding(&mut state);
        assert_eq!(
            timed(&state, effect),
            Timed {
                start: Tick(40),
                duration: 500
            }
        );
        assert_eq!(state.part::<EffectTarget>(effect).unwrap().0, state.player);
        assert!(!state.entity(effect).unwrap().has::<Duration>());
    }

    #[test]
    fn applying_an_effect_to_a_despawned_target_does_nothing() {
        let mut state = quiet_state();
        let target = thing("dummy").make(&mut state);
        state.drop_entity(target);
        let (entities, log) = (state.reads().len(), state.log.clone());
        let blueprint = state.blueprints.id("Bleeding").unwrap();
        state.run(
            ApplyEffect {
                target,
                blueprint,
                giver: None,
            }
            .into(),
        );
        assert_eq!(state.reads().len(), entities);
        assert_eq!(state.log, log);
        assert!(state.timers.is_empty());
    }

    #[test]
    fn applying_an_effect_is_announced() {
        let mut state = quiet_state();
        apply_bleeding(&mut state);
        assert_eq!(last_log(&state), "You start bleeding.");
    }

    #[test]
    fn an_effect_expires_at_its_end_with_a_message() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        run_until(&mut state, 499);
        assert!(state.entity(effect).is_some());
        run_until(&mut state, 500);
        assert!(state.entity(effect).is_none());
        assert!(holding::attached(state.reads(), state.player).is_empty());
        assert!(state.log.recent(3).any(|m| m == "You stop bleeding."));
    }

    #[test]
    fn activity_is_read_from_timestamps_before_the_expiry_timer_runs() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        state.now = Tick(500);
        assert!(state.entity(effect).is_some(), "no timer has run");
        assert!(!timed(&state, effect).is_active(state.now));
        state.now = Tick(499);
        assert!(timed(&state, effect).is_active(state.now));
    }

    #[test]
    fn an_extended_effect_outlives_its_old_end() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        run_until(&mut state, 200);
        modify(&mut state, effect, DurationChange::AddTicks(300));
        run_until(&mut state, 799);
        assert!(state.entity(effect).is_some(), "old end (500) passed");
        run_until(&mut state, 800);
        assert!(state.entity(effect).is_none());
    }

    #[test]
    fn a_shortened_effect_expires_early_and_the_old_timer_is_a_no_op() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        run_until(&mut state, 100);
        modify(&mut state, effect, DurationChange::AddTicks(-200));
        run_until(&mut state, 299);
        assert!(state.entity(effect).is_some());
        run_until(&mut state, 300);
        assert!(state.entity(effect).is_none());

        let log = state.log.clone();
        assert_eq!(state.timers.next_due(), Some(Tick(500)));
        run_until(&mut state, 500);
        assert_eq!(state.log, log);
        assert!(state.timers.is_empty());
    }

    #[test]
    fn shortening_past_elapsed_time_expires_in_the_same_step() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        run_until(&mut state, 300);
        modify(&mut state, effect, DurationChange::ScaleTotal(5_000));
        assert!(state.entity(effect).is_none());
        assert_eq!(last_log(&state), "You stop bleeding.");
    }

    #[test]
    fn shortening_to_zero_expires_before_later_queued_commands() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        state.commands.push_back(
            crate::verbs::ModifyDuration {
                effect,
                change: DurationChange::ScaleTotal(0),
            }
            .into(),
        );
        state.commands.push_back(
            Die {
                entity: state.player,
            }
            .into(),
        );
        crate::command::apply_commands(&mut state);

        assert!(state.entity(effect).is_none());
        assert!(
            state
                .entity(state.player)
                .unwrap()
                .has::<crate::entity::Dead>()
        );
        let log: Vec<_> = state.log.recent(6).collect();
        let stopped = log
            .iter()
            .position(|line| line.as_str() == "You stop bleeding.");
        let died = log.iter().position(|line| line.contains("die"));
        assert!(
            stopped.is_some_and(|stop| died.is_some_and(|death| stop > death)),
            "{log:?}"
        );
    }

    #[test]
    fn spending_an_opening_expires_it_before_later_commands() {
        let mut state = crate::state::tests::bare_state_with(crate::testkit::blueprints());
        let target = thing("goblin").health(100).at(2, 1).make(&mut state);
        let blueprint = state.blueprints.id("OffBalance").unwrap();
        state.run(
            ApplyEffect {
                target,
                blueprint,
                giver: None,
            }
            .into(),
        );
        spend(&mut state, target);
        state.commands.push_back(Die { entity: target }.into());
        crate::command::apply_commands(&mut state);

        let log: Vec<_> = state.log.recent(6).collect();
        let stopped = log.iter().position(|line| line.contains("stops reeling"));
        let died = log.iter().position(|line| line.contains("dies"));
        assert!(
            stopped.is_some_and(|stop| died.is_some_and(|death| stop > death)),
            "{log:?}"
        );
    }

    #[test]
    fn a_stale_timer_does_not_expire_a_newer_effect_of_the_same_kind() {
        let mut state = quiet_state();
        let old = apply_bleeding(&mut state);
        run_until(&mut state, 100);
        modify(&mut state, old, DurationChange::ScaleTotal(0));
        assert!(state.entity(old).is_none());

        let new = apply_bleeding(&mut state);
        run_until(&mut state, 500);
        assert!(
            state.entity(new).is_some(),
            "old effect's timer fired at 500"
        );
        run_until(&mut state, 600);
        assert!(state.entity(new).is_none());
    }

    #[test]
    fn scale_total_and_scale_remaining_round_down() {
        // Started at 0, 999 long, applied at 400: 400 elapsed, 599 left.
        let timed = Timed {
            start: Tick(0),
            duration: 999,
        };
        let now = Tick(400);
        // 999 × 1/3 = 332.9…
        assert_eq!(DurationChange::ScaleTotal(3_333).apply(timed, now), 332);
        // 400 + 599 × 1/3 = 400 + 199.6…
        assert_eq!(DurationChange::ScaleRemaining(3_333).apply(timed, now), 599);
        assert_eq!(DurationChange::ScaleTotal(20_000).apply(timed, now), 1998);
        assert_eq!(
            DurationChange::ScaleRemaining(20_000).apply(timed, now),
            1598
        );
        assert_eq!(DurationChange::AddTicks(-5_000).apply(timed, now), 0);
    }

    #[test]
    fn scale_total_and_scale_remaining_mid_effect() {
        let mut state = quiet_state();
        let total = apply_bleeding(&mut state);
        let remaining = apply_bleeding(&mut state);
        run_until(&mut state, 200);
        modify(&mut state, total, DurationChange::ScaleTotal(15_000));
        modify(
            &mut state,
            remaining,
            DurationChange::ScaleRemaining(15_000),
        );
        assert_eq!(timed(&state, total).end(), Tick(750));
        assert_eq!(timed(&state, remaining).end(), Tick(650));

        run_until(&mut state, 650);
        assert!(state.entity(remaining).is_none());
        assert!(state.entity(total).is_some());
        run_until(&mut state, 750);
        assert!(state.entity(total).is_none());
    }

    #[test]
    fn bleeding_hurts_every_interval_and_stops_exactly_at_the_end() {
        let mut state = quiet_state();
        apply_bleeding(&mut state);
        let mut damage_ticks = Vec::new();
        let mut last = health(&state);
        for tick in 1..=1000 {
            run_until(&mut state, tick);
            if health(&state) < last {
                damage_ticks.push(tick);
                last = health(&state);
            }
        }
        assert_eq!(damage_ticks, [100, 200, 300, 400]);
        assert_eq!(health(&state), 16);
        assert!(state.timers.is_empty());
    }

    #[test]
    fn extended_bleeding_keeps_hurting() {
        let mut state = quiet_state();
        let effect = apply_bleeding(&mut state);
        run_until(&mut state, 450);
        modify(&mut state, effect, DurationChange::AddTicks(200));
        run_until(&mut state, 2000);
        // Ticks at 100..=600; the end is 700.
        assert_eq!(health(&state), 14);
    }

    #[test]
    fn bleeding_dies_with_its_target() {
        let mut state = quiet_state();
        let dummy = thing("dummy").health(10).make(&mut state);
        let effect = apply_bleeding_to(&mut state, dummy);
        state.run(Die { entity: dummy }.into());
        assert!(state.entity(effect).is_none());
        let log = state.log.clone();
        run_until(&mut state, 1000);
        assert_eq!(state.log, log, "orphaned timers are no-ops");
        assert!(state.timers.is_empty());
    }

    /// A 100-HP dummy, and a player whose every damaging hit (exactly 1)
    /// makes the victim bleed.
    fn bleeding_striker() -> (GameState, Entity) {
        let mut state = quiet_state();
        let player = state.player;
        sure_hits(&mut state, player);
        let dummy = thing("dummy").health(100).make(&mut state);
        let certain_bleed = OnHit(vec![OnHitEntry {
            effect: state.blueprints.id("Bleeding").unwrap(),
            chance_bp: 10_000,
            on_graze: false,
        }]);
        let player = state.player;
        state.give_all(player, (Melee { min: 1, max: 1 }, certain_bleed));
        (state, dummy)
    }

    fn player_hits(state: &mut GameState, target: Entity) {
        let attacker = state.player;
        state.run(Attack { attacker, target }.into());
    }

    fn attachments(state: &GameState, entity: Entity) -> Vec<Entity> {
        holding::attached(state.reads(), entity)
    }

    #[test]
    fn each_successful_hit_applies_an_independent_instance() {
        let (mut state, dummy) = bleeding_striker();
        player_hits(&mut state, dummy);
        run_until(&mut state, 200);
        player_hits(&mut state, dummy);

        let [first, second] = attachments(&state, dummy)[..] else {
            panic!("expected two bleeds");
        };
        assert_eq!(timed(&state, first).start, Tick(0));
        assert_eq!(timed(&state, second).start, Tick(200));

        run_until(&mut state, 500);
        assert_eq!(attachments(&state, dummy), [second]);
        run_until(&mut state, 700);
        assert!(attachments(&state, dummy).is_empty());
        // Two hits, then four ticks from each bleed.
        assert_eq!(state.part::<Health>(dummy).unwrap().current, 90);
    }

    #[test]
    fn bleed_damage_does_not_trigger_on_hit_effects() {
        let (mut state, dummy) = bleeding_striker();
        // On the victim too, so neither side of a bleed tick may fire it.
        let on_hit = OnHit::clone(&state.part::<OnHit>(state.player).unwrap());
        state.give(dummy, on_hit);
        player_hits(&mut state, dummy);
        for tick in 1..=1000 {
            run_until(&mut state, tick);
            assert!(attachments(&state, dummy).len() <= 1, "tick {tick}");
        }
        assert_eq!(state.part::<Health>(dummy).unwrap().current, 95);
    }

    /// The trigger of docs/plans/log-reading.md: a bleed's start is a status
    /// line; its tick and its end are the effect's own, so they read as
    /// lasting.
    #[test]
    fn a_bleeds_lines_are_lasting_and_name_the_effect() {
        use crate::state::LineClass;
        let mut state = quiet_state();
        apply_bleeding(&mut state);
        let start = crate::testkit::marked(&state).pop().expect("a start line");
        assert_eq!(start.2.class, LineClass::Status);

        run_until(&mut state, 100);
        let tick = crate::testkit::marked(&state).pop().expect("a tick line");
        assert_eq!(tick.2.class, LineClass::Hurt, "{tick:?}");
        assert_eq!(tick.2.source, Some(crate::state::Source::Lasting));

        run_until(&mut state, 1000);
        let end = crate::testkit::marked(&state).pop().expect("a stop line");
        assert_eq!(end.2.class, LineClass::Status, "{end:?}");
        assert_eq!(end.2.source, Some(crate::state::Source::Lasting));
    }

    #[test]
    fn a_loaded_log_reads_plain_with_no_thread() {
        use crate::state::LineClass;
        let mut state = quiet_state();
        apply_bleeding(&mut state);
        let saved = ron::to_string(&state.log).expect("it saves");
        let loaded: crate::state::MessageLog = ron::from_str(&saved).expect("it loads");
        let lines = loaded.recent_with_mark(usize::MAX / 2).collect::<Vec<_>>();
        assert!(!lines.is_empty());
        assert!(
            lines
                .iter()
                .all(|(_, _, _, mark)| *mark == crate::state::Mark::default()
                    && mark.class == LineClass::Plain)
        );
    }
}

/// What makes an opening besides a technique: a blow turned aside, rubble
/// underfoot, a shove that hits something solid.
#[cfg(test)]
mod openings {
    use super::*;
    use crate::combat::CERTAIN;
    use crate::command::Attack;
    use crate::entity::{Deflect, Melee, OffBalance, Rider};
    use crate::input::Dir;
    use crate::map::Tile;
    use crate::state::tests::bare_state_with;
    use crate::testkit::thing;
    use crate::verbs::Ride;

    /// The real content, the player at (1, 1).
    fn state() -> GameState {
        let data = crate::testkit::blueprints();
        bare_state_with(data)
    }

    /// How long `who`'s off balance lasts, or `None` if it isn't off balance.
    fn reeling_for(state: &GameState, who: Entity) -> Option<u64> {
        state
            .select::<(&EffectTarget, &Timed, &OffBalance)>()
            .iter()
            .find(|(target, _, _)| target.0 == who)
            .map(|(_, timed, _)| timed.duration)
    }

    fn shipped_duration(state: &GameState) -> u64 {
        let id = state.blueprints.id("OffBalance").unwrap();
        state
            .blueprints
            .by_id(id)
            .and_then(ResolvedBlueprint::duration)
            .unwrap()
    }

    fn shove(state: &mut GameState, target: Entity, tiles: i32) {
        let actor = state.player;
        state.run(
            Ride {
                actor,
                target,
                rider: Rider::Shove { tiles },
            }
            .into(),
        );
    }

    fn goblin(state: &mut GameState, x: i32, y: i32) -> Entity {
        thing("goblin").health(100).hostile().at(x, y).make(state)
    }

    #[test]
    fn a_deflected_blow_leaves_its_attacker_reeling_for_what_the_data_says() {
        let mut state = state();
        let player = state.player;
        state.give(player, Melee { min: 1, max: 1 });
        let dummy = goblin(&mut state, 2, 1);
        thing("buckler")
            .with(Deflect(CERTAIN))
            .equipped_on(dummy, 2)
            .make(&mut state);
        for _ in 0..500 {
            // A hit may shove it out of reach (a strike beyond reach is
            // refused): stand it beside the player again.
            state.give(dummy, crate::entity::Position { x: 2, y: 1 });
            state.run(
                Attack {
                    attacker: player,
                    target: dummy,
                }
                .into(),
            );
            if state.log.recent(usize::MAX).any(|l| l.contains("turns")) {
                break;
            }
        }
        assert_eq!(reeling_for(&state, player), Some(shipped_duration(&state)));
        assert_eq!(reeling_for(&state, dummy), None);
    }

    #[test]
    fn blows_that_are_not_deflected_leave_no_one_reeling() {
        let mut state = state();
        let player = state.player;
        state.give(player, Melee { min: 1, max: 1 });
        let dummy = goblin(&mut state, 2, 1);
        for _ in 0..60 {
            state.run(
                Attack {
                    attacker: player,
                    target: dummy,
                }
                .into(),
            );
        }
        assert_eq!(reeling_for(&state, player), None, "hits, grazes, misses");
    }

    #[test]
    fn a_step_onto_rubble_leaves_the_stepper_reeling_but_floor_does_not() {
        let mut state = state();
        let player = state.player;
        state.map.set(3, 1, Tile::Rubble);
        state.run(Command::from(crate::command::Move {
            actor: player,
            dir: Dir::E,
        }));
        assert_eq!(reeling_for(&state, player), None, "floor");
        state.run(Command::from(crate::command::Move {
            actor: player,
            dir: Dir::E,
        }));
        assert_eq!(reeling_for(&state, player), Some(shipped_duration(&state)));
    }

    #[test]
    fn a_shove_that_hits_a_wall_a_creature_or_a_door_leaves_the_target_reeling() {
        for blocker in ["wall", "creature", "door", "boulder"] {
            let mut state = state();
            let target = goblin(&mut state, 2, 1);
            match blocker {
                "wall" => state.map.set(4, 1, Tile::Wall),
                "door" => state.map.set(4, 1, Tile::Door),
                "boulder" => state.map.set(4, 1, Tile::Boulder),
                _ => {
                    goblin(&mut state, 4, 1);
                }
            }
            shove(&mut state, target, 3);
            assert_eq!(
                reeling_for(&state, target),
                Some(shipped_duration(&state)),
                "{blocker}"
            );
        }
    }

    #[test]
    fn a_shove_that_runs_its_length_leaves_no_opening() {
        let mut state = state();
        let target = goblin(&mut state, 2, 1);
        shove(&mut state, target, 2);
        assert_eq!(reeling_for(&state, target), None);
    }

    fn reel(state: &mut GameState, target: Entity) {
        let blueprint = state.blueprints.id("OffBalance").unwrap();
        state.run(
            ApplyEffect {
                target,
                blueprint,
                giver: None,
            }
            .into(),
        );
    }

    fn opened(state: &mut GameState) -> Vec<crate::fx::Fx> {
        crate::fx::take_fx(state)
            .into_iter()
            .filter(|fx| matches!(fx, crate::fx::Fx::Opened { .. }))
            .collect()
    }

    fn drawn_open(state: &GameState, who: Entity) -> bool {
        let seq = *state.part::<crate::entity::SpawnSeq>(who).unwrap();
        crate::state::creatures(state, 40, 20)
            .iter()
            .find(|creature| creature.who == seq)
            .unwrap()
            .open
    }

    #[test]
    fn making_an_opening_in_view_says_so_once_at_the_creatures_tile() {
        let mut state = state();
        crate::testkit::see_everything(&mut state);
        let target = goblin(&mut state, 3, 1);
        let who = *state.part::<crate::entity::SpawnSeq>(target).unwrap();
        reel(&mut state, target);
        assert_eq!(
            opened(&mut state),
            [crate::fx::Fx::Opened { who, at: (3, 1) }]
        );
        // Renewed, it says so again.
        reel(&mut state, target);
        assert_eq!(opened(&mut state).len(), 1);
    }

    #[test]
    fn an_opening_out_of_view_says_nothing() {
        let mut state = state();
        crate::testkit::see_everything(&mut state);
        let target = goblin(&mut state, 3, 1);
        state.memory.visible.set(3, 1, false);
        reel(&mut state, target);
        assert!(opened(&mut state).is_empty());
    }

    #[test]
    fn a_creature_is_drawn_open_while_its_opening_lasts_and_not_a_moment_after() {
        let mut state = state();
        crate::testkit::see_everything(&mut state);
        let target = thing("goblin")
            .health(100)
            .hostile()
            .look('g', crate::cell::Rgb(0, 200, 0))
            .at(3, 1)
            .make(&mut state);
        assert!(!drawn_open(&state, target));
        reel(&mut state, target);
        assert!(drawn_open(&state, target));
        spend(&mut state, target);
        assert!(!drawn_open(&state, target), "spent");

        reel(&mut state, target);
        assert!(drawn_open(&state, target));
        state.now = Tick(state.now.0 + shipped_duration(&state));
        assert!(!drawn_open(&state, target), "run out");
    }

    #[test]
    fn looking_at_a_reeling_creature_says_off_balance_until_it_is_spent() {
        let mut state = state();
        crate::testkit::see_everything(&mut state);
        let target = goblin(&mut state, 3, 1);
        let says = |state: &GameState| {
            crate::lore::inspect(state, (3, 1))
                .unwrap()
                .lines
                .iter()
                .any(|line| line == "off balance")
        };
        assert!(!says(&state));
        reel(&mut state, target);
        assert!(says(&state));
        spend(&mut state, target);
        assert!(!says(&state));
    }
}
