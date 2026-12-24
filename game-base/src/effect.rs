//! Timed effects (ADR 0006): entities attached to a target, carrying
//! `Timed { start, duration }`. Whether an effect is active is always read
//! from those timestamps; timers only perform end-of-effect side effects and
//! periodic ticks, and each one re-checks the timestamps before acting.

use hecs::Entity;

use crate::base::resolve::{Mutate, Resolve};
use crate::blueprint::BlueprintId;
use crate::blueprints::ResolvedBlueprint;
use crate::command::{Command, DamageCause};
use crate::damage::Damage;
use crate::entity::{
    Binding, Blast, Bleeding, Braced, Duration, EffectTarget, Giver, Name, OffBalance, Position,
    Quiet, SpawnSeq, Timed,
};
use crate::grammar::Subject;
use crate::spawn::Spawn;
use crate::state::{GameState, Reads};
use crate::time::{Tick, Timer};
use crate::verbs::{ApplyEffect, BleedTick, ExpireEffect, ModifyDuration};

pub use crate::base::effect::{BASIS_POINTS, DurationChange};

/// Makes `creature` an opening: queues the `OffBalance` effect on it. The one
/// place the openings made by the ground, a shove and a deflected blow share;
/// re-applying does what `ApplyEffect` does for any effect.
#[cfg(any(test, feature = "testing"))]
pub fn unbalance(state: &mut GameState, creature: Entity) {
    if creature != state.player() {
        crate::hint::fire(state, crate::hint::Trigger::Opening);
    }
    if let Some(reeling) = state.blueprints.id("OffBalance") {
        state.commands_mut().push_back(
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
pub fn unbalance_resolve(r: &mut Resolve<'_>, creature: Entity) {
    if creature != r.state().player() {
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
pub fn openings(reads: Reads<'_>, creature: Entity, now: Tick) -> Vec<Entity> {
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
pub fn is_open(reads: Reads<'_>, creature: Entity, now: Tick) -> bool {
    !openings(reads, creature, now).is_empty()
        || crate::technique::perform::winding_up(reads, creature).is_some()
}

/// The `Braced` effects holding `creature`: active, or ended at this very
/// tick, so the shove a blow carries (queued after the damage that spent the
/// brace) still finds it.
pub fn braces(reads: Reads<'_>, creature: Entity, now: Tick) -> Vec<Entity> {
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
pub fn end_brace(state: &mut GameState, creature: Entity) {
    for effect in braces(state.reads(), creature, state.now) {
        modify_duration(state, effect, DurationChange::ScaleRemaining(0));
    }
}

/// How much more an attack that `spends` (its own `Spends`, or 0) deals if it
/// hits `creature` now: `None` when it is not open, else the larger of
/// `spends` and the opening's `bonus_pct` (a wind-up's is the one content's
/// `OffBalance` gives). Pure, so the odds, the aim and the attack agree.
pub fn bonus(state: &GameState, creature: Entity, spends: u32) -> Option<u32> {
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
pub fn pay_resolve(r: &mut Resolve<'_>, target: Entity, spends: u32) -> Option<u32> {
    let paid = bonus(r.state(), target, spends);
    if paid.is_some() {
        spend_resolve(r, target);
    }
    paid
}

/// `amount` of damage with `bonus` (from `bonus`) added, in percent: what
/// `Strike`'s Do adds for an opening, for tests to check it against.
#[cfg(any(test, feature = "testing"))]
pub fn paid(amount: i32, bonus: Option<u32>) -> i32 {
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
#[cfg(any(test, feature = "testing"))]
pub fn spend(state: &mut GameState, creature: Entity) {
    for effect in openings(state.reads(), creature, state.now) {
        modify_duration(state, effect, DurationChange::ScaleRemaining(0));
    }
}

/// `spend` through the applier's capability.
pub fn spend_resolve(r: &mut Resolve<'_>, creature: Entity) {
    let effects = openings(r.state().reads(), creature, r.state().now);
    for effect in effects {
        modify_duration_resolve(r, effect, DurationChange::ScaleRemaining(0));
    }
}

/// `ApplyEffect` applier: spawns `blueprint`, starts it now, and attaches it
/// to `target`. A target that is gone (e.g. killed by the hit that applied
/// the effect) is a silent no-op.
#[cfg(any(test, feature = "testing"))]
pub fn apply_effect(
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

#[cfg(any(test, feature = "testing"))]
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
        state.commands_mut().push_back(command);
    }
    let opening = state
        .blueprints
        .by_id(blueprint)
        .is_some_and(ResolvedBlueprint::is_opening);
    // Making an opening breaks a wind-up; plain damage does not (ADR 0036).
    if opening {
        crate::technique::perform::stagger(state, target);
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
        crate::skill_book::train(
            state,
            target,
            &tempered,
            giver.unwrap_or(effect),
            crate::skill_book::BASE_XP,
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
pub fn apply_effect_resolve(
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
        crate::technique::perform::stagger_resolve(r, target);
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
        crate::skill_book::train_resolve(
            r,
            target,
            &tempered,
            giver.unwrap_or(effect),
            crate::skill_book::BASE_XP,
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

crate::rules_with_act!(ApplyEffectRules for ApplyEffect, |verb, r, _action| {
    apply_effect_resolve(r, verb.target, verb.blueprint, verb.giver);
});

crate::rules_with_act!(BleedTickRules for BleedTick, |verb, r, _action| {
    bleed_tick(r, verb.0);
});

crate::rules_with_act!(ModifyDurationRules for ModifyDuration, |verb, r, _action| {
    modify_duration_resolve(r, verb.effect, verb.change);
});

// A wind-up's blow lands inside this action, so its `Strike` is caused by it.
crate::rules_with_act!(ExpireEffectRules for ExpireEffect, |verb, r, action| {
    expire_effect_resolve(r, verb.0, Some(crate::action::Cause::Consequence(action.id)));
});

/// `ModifyDuration` applier. Always schedules an expiry check at the new
/// end; any timer for the old end stays queued and fires as a no-op.
pub fn modify_duration(state: &mut GameState, effect: Entity, change: DurationChange) {
    let now = state.now;
    let Some(timed) = Mutate::parts::<&mut Timed>(state, effect) else {
        return;
    };
    timed.duration = change.apply(*timed, now);
    schedule_expiry(state, effect);
}

/// `ModifyDuration` on the applier's mutation capability.
pub fn modify_duration_resolve(r: &mut Resolve<'_>, effect: Entity, change: DurationChange) {
    let now = r.state().now;
    let Some(timed) = r.parts::<&mut Timed>(effect) else {
        return;
    };
    timed.duration = change.apply(*timed, now);
    schedule_expiry_resolve(r, effect);
}

/// Expire at the effect's current end, or right now if that has passed.
pub fn schedule_expiry(state: &mut GameState, effect: Entity) {
    let Some(at) = expiry_at(state.reads(), state.now, effect) else {
        return;
    };
    crate::time::schedule(state, at, Timer::ExpireEffect(effect));
}

/// `schedule_expiry` without handing the applier the whole world.
pub fn schedule_expiry_resolve(r: &mut Resolve<'_>, effect: Entity) {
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
#[cfg(any(test, feature = "testing"))]
pub fn expire_effect(state: &mut GameState, effect: Entity, cause: Option<crate::action::Cause>) {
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
            .commands_mut()
            .push_back(Command::from(crate::verbs::Dismiss(target)));
    }
    let hooks = state.hooks();
    if let Some(telegraph) = telegraph {
        (hooks.land)(&mut Resolve::new(state), target, &telegraph, cause);
    }
    if let (Some(blast), Some(at)) = (blast, at) {
        (hooks.detonate)(&mut Resolve::new(state), target, at, blast);
    }
}

/// `expire_effect` through the applier's capability.
pub fn expire_effect_resolve(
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
    let hooks = r.state().hooks();
    if let Some(telegraph) = telegraph {
        (hooks.land)(r, target, &telegraph, cause);
    }
    if let (Some(blast), Some(at)) = (blast, at) {
        (hooks.detonate)(r, target, at, blast);
    }
}

/// Holds `summon` in the world for `lifetime` ticks from now: a timed
/// `Binding` effect on it, which dismisses it on expiry. Being an effect,
/// `ModifyDuration` lengthens or shortens it like any other.
#[cfg(any(test, feature = "testing"))]
pub fn bind(state: &mut GameState, summon: Entity, lifetime: u64) {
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
pub fn bind_resolve(r: &mut Resolve<'_>, summon: Entity, lifetime: u64) {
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
pub fn bleed_tick(r: &mut Resolve, effect: Entity) {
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
