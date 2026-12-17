use hecs::{Entity, World};

use crate::action::{Action, Asked, Cause, How, On, Reach, Verb};
use crate::combat::{self, Outcome};
use crate::command::Command;
use crate::entity::{Position, Stamina, Telegraph, WindUp};
use crate::grammar::Subject;
use crate::holding;
use crate::ranged;
use crate::reason::{self, ReasonId};
use crate::side;
use crate::state::GameState;
use crate::verbs::Ride;

use super::aim::{fired, footprint, refusal};
use super::name;
use super::ready::{Refusal, close_chain, inspect, ready, stamina, steps_of};

/// `actor` performs `technique`, which it knows, at the tile `at` (ADR 0024):
/// a verb (ADR 0037). Its blows are `Strike`s caused by it, and a loosed
/// shot's `Strike` and `Land` are its consequences too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Perform {
    pub actor: Entity,
    pub technique: Entity,
    pub at: (i32, i32),
}

impl Verb for Perform {
    const NAME: &'static str = "Perform";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn on(&self, _state: &GameState) -> On {
        On::Tile(self.at.0, self.at.1)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.technique)]
    }

    /// Its footprint finds what it strikes; its skills are its blows' own
    /// (`Strike::how_in`), named when each strikes.
    fn how(&self, state: &GameState) -> How {
        How {
            means: crate::means::of(
                &state.world,
                &state.blueprints,
                &[Some(self.technique)],
                crate::means::MeansId::MELEE,
            ),
            reach: Reach::Footprint,
            with: Some(self.technique),
            ..How::default()
        }
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        Some(crate::cost::PERFORM)
    }

    fn ask(&self, _state: &GameState) {}

    /// What `refusal` finds: the technique isn't ready, or can't be aimed
    /// there. A shot's own refusal (`ranged`, no reasons yet) is `not_ready`.
    fn unreachable(&self, state: &GameState, _action: &Action, _ask: &()) -> Option<ReasonId> {
        Some(match refusal(state, self.actor, self.technique, self.at)? {
            Refusal::Reason { reason, .. } => reason,
            Refusal::Shot(_) => state.blueprints.reasons().own(reason::NOT_READY),
        })
    }

    /// A technique that looses a shot provokes as a shot, its own step back
    /// with it (`PartingShot`): both are one action, begun inside reach. A
    /// melee technique never provokes.
    fn provokes(&self, state: &GameState, _ask: &()) -> Option<crate::opportunity::Provoked> {
        ready(state, self.actor, self.technique)
            .ok()
            .filter(|ready| ready.loose)
            .map(|_| crate::opportunity::Provoked::Shot)
    }

    fn act(self, state: &mut GameState, action: &Action, _asked: Asked<()>) {
        perform(state, action, self);
    }
}

impl From<Perform> for Command {
    fn from(verb: Perform) -> Self {
        Command::Perform(verb, None)
    }
}

/// `Perform`'s Do: pays, moves the performer if it dashes, strikes, and
/// starts the recharge.
fn perform(state: &mut GameState, action: &Action, verb: Perform) {
    let Perform {
        actor,
        technique,
        at,
    } = verb;
    let Ok(ready) = ready(state, actor, technique) else {
        return;
    };
    let Ok(footprint) = footprint(state, actor, &ready, at) else {
        return;
    };
    if ready.stamina > 0
        && let Some((pool, rates)) = stamina(state, actor)
    {
        let spent = pool.spend(ready.stamina, rates, state.now);
        state.give(actor, Stamina(spent));
    }
    // A step of a form recharges nothing itself: the opener recharges when
    // the chain ends (`close_chain`).
    if let Some(performed) = ready.performed.clone() {
        let group = performed.group.clone();
        let step = performed.step;
        state.give(actor, performed);
        if !steps_of(&state.world, actor, &group)
            .iter()
            .any(|&(other, _)| other > step)
        {
            close_chain(state, actor, &group);
        }
    } else if ready.recharge > 0 {
        state
            .commands
            .push_back(Command::from(crate::verbs::Recharge {
                spell: technique,
                duration: ready.recharge,
            }));
    }
    crate::command::relocate(state, actor, footprint.stand, crate::fx::Moved::Leapt);
    if actor == state.player && ranged::position(state, actor) != Some(at) {
        state.commands.push_back(Command::FindItems(actor));
    }
    if let Ok(wind_up) = state.world.get::<&WindUp>(technique).map(|w| *w) {
        let tiles = if footprint.area.is_empty() {
            footprint
                .targets
                .iter()
                .filter_map(|&target| ranged::position(state, target))
                .collect()
        } else {
            footprint.area.clone()
        };
        wind(state, actor, technique, tiles, wind_up);
        return;
    }
    if ready.loose {
        // The shot logs, lands, breaks and trains as a plain shot does.
        if let Ok(shot) = fired(state, actor, &ready, footprint.stand) {
            ranged::launch(state, actor, shot, at);
        }
        return;
    }
    // Content always gives a technique its `Verb` (checked at load).
    let (verb, at_target) = state
        .world
        .get::<&crate::entity::Verb>(technique)
        .map_or_else(
            |_| (name(&state.world, technique), false),
            |verb| (verb.word.clone(), verb.at),
        );
    let aimed = match footprint.targets.as_slice() {
        [target] if ready.area.is_none() => {
            let target = Subject::of(&state.world, *target).noun().to_string();
            if at_target {
                format!("at {target}")
            } else {
                target
            }
        }
        _ => String::new(),
    };
    let message = Subject::of(&state.world, actor).sentence(&verb, &aimed);
    state.log.push(message);
    if ready.reach == 0 {
        // Done to oneself: its effects fall on the performer, with no blow.
        for rider in &ready.riders {
            if let crate::entity::Rider::Effect(blueprint) = *rider {
                state.commands.push_back(
                    crate::verbs::ApplyEffect {
                        target: actor,
                        blueprint,
                        giver: None,
                    }
                    .into(),
                );
            }
        }
        return;
    }
    let one = ready.area.is_none();
    for target in footprint.targets {
        // Riders follow a full hit's damage in the queue, so a target the
        // blow kills is neither shoved nor affected. A one-creature blow
        // also strikes what the weapon's shape catches, riderless; an area's
        // footprint is already its shape (ADR 0028).
        let cause = Some(Cause::Consequence(action.id));
        let via = Some(technique);
        let outcome = if one {
            crate::command::shaped_blow(state, actor, target, &ready.mods, via, cause)
        } else {
            combat::blow(state, actor, target, &ready.mods, via, cause)
        };
        if outcome == Some(Outcome::Hit) {
            for rider in &ready.riders {
                state.commands.push_back(
                    Ride {
                        actor,
                        target,
                        rider: *rider,
                    }
                    .into(),
                );
            }
        }
    }
}

/// Winds `technique` up: a `Telegraph` effect on `actor` marking `tiles`,
/// which lands when it expires (`land`).
fn wind(
    state: &mut GameState,
    actor: Entity,
    technique: Entity,
    tiles: Vec<(i32, i32)>,
    wind_up: WindUp,
) {
    let timed = crate::entity::Timed {
        start: state.now,
        duration: wind_up.ticks,
    };
    let spawn = crate::spawn::Spawn::blueprint("Telegraph")
        .with(timed)
        .with(crate::entity::EffectTarget(actor))
        .with(Telegraph { technique, tiles })
        .attached_to(actor);
    match state.spawn(spawn) {
        Ok(telegraph) => {
            let what = name(&state.world, technique);
            let message =
                Subject::of(&state.world, actor).sentence("wind", &format!("up a {what}"));
            state.log.push(message);
            crate::effect::schedule_expiry(state, telegraph);
        }
        Err(err) => {
            // Content is checked at load: a spawn of a named blueprint failing
            // here is a bug, said quietly to the player and loudly to tests.
            debug_assert!(false, "the Telegraph blueprint exists: {err}");
            state.log.push("The wind-up comes to nothing.".to_string());
        }
    }
}

/// A wind-up's blow, from `effect::expire_effect`: an ordinary blow (the
/// technique's, as it stands now) on every enemy standing in the marked
/// tiles. Whoever stepped out is spared.
pub(crate) fn land(
    state: &mut GameState,
    actor: Entity,
    telegraph: &Telegraph,
    cause: Option<Cause>,
) {
    if state.world.satisfies::<&crate::entity::Dead>(actor) {
        return;
    }
    let Ok((ready, _)) = inspect(state, actor, telegraph.technique) else {
        return;
    };
    let verb = state
        .world
        .get::<&crate::entity::Verb>(telegraph.technique)
        .map_or_else(
            |_| name(&state.world, telegraph.technique),
            |verb| verb.word.clone(),
        );
    let message = Subject::of(&state.world, actor).sentence(&verb, "");
    state.log.push(message);
    let mut struck: Vec<(crate::entity::SpawnSeq, Entity)> = state
        .world
        .query::<(Entity, &Position, &crate::entity::SpawnSeq)>()
        .with::<&crate::entity::Health>()
        .without::<&crate::entity::Dead>()
        .iter()
        .filter(|&(other, pos, _)| {
            telegraph.tiles.contains(&(pos.x, pos.y)) && side::enemies(&state.world, actor, other)
        })
        .map(|(other, _, seq)| (*seq, other))
        .collect();
    struck.sort();
    for (_, target) in struck {
        if combat::blow(
            state,
            actor,
            target,
            &ready.mods,
            Some(telegraph.technique),
            cause,
        ) == Some(Outcome::Hit)
        {
            for rider in &ready.riders {
                state.commands.push_back(
                    Ride {
                        actor,
                        target,
                        rider: *rider,
                    }
                    .into(),
                );
            }
        }
    }
}

/// `actor`'s wind-up, if it has one under way.
pub(crate) fn winding_up(world: &World, actor: Entity) -> Option<Entity> {
    holding::attached(world, actor)
        .into_iter()
        .find(|&effect| world.satisfies::<&Telegraph>(effect))
}

/// Making `target` an opening, or moving it, while it winds up staggers it.
/// Returns whether there was a wind-up to break.
pub(crate) fn stagger(state: &mut GameState, target: Entity) -> bool {
    let Some(telegraph) = winding_up(&state.world, target) else {
        return false;
    };
    holding::detach(&mut state.world, target, telegraph);
    state.drop_entity(telegraph);
    let subject = Subject::of(&state.world, target);
    state
        .log
        .push_clause(&subject, subject.predicate("stagger", ""));
    true
}

/// Every tile a wind-up in view will strike, for drawing.
pub(crate) fn telegraphed(state: &GameState) -> Vec<(i32, i32)> {
    let mut query = state.world.query::<&Telegraph>();
    query
        .iter()
        .flat_map(|telegraph| telegraph.tiles.iter().copied())
        .filter(|&(x, y)| state.memory.visible.get(x, y) == Some(&true))
        .collect()
}
