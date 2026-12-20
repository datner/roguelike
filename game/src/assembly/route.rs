//! The routing: the exhaustive `match` from each `Command` to its verb's rules, so a new
//! variant is a compile error here (game-split, Cutting the giant).

use crate::action::{Cause, Rules, Verb, ViaVerb};
use crate::ammo;
use crate::base::resolve::Resolve;
#[cfg(test)]
use crate::event::{Ctx, Out};
use crate::fov;
use crate::state::GameState;
#[cfg(test)]
use crate::state::Reads;
use crate::time;
#[cfg(test)]
use hecs::Entity;

use super::movement::find_items;
use crate::base::command::bracket::{self, Routing, bookkeeping};
use crate::command::Command;

pub(crate) const ROUTING: Routing = Routing {
    route,
    gathered: ammo::gather,
};

/// `bracket` under the verb's own rules (`ViaVerb`) until its group slice gives it `<Verb>Rules`.
pub(crate) fn bracket_via<V: Verb>(state: &mut GameState, verb: V, cause: Option<Cause>) {
    bracket::bracket::<V, ViaVerb>(state, verb, cause, ROUTING);
}

/// `bracket` under `R`, the verb's own rules type, for a Do run inside another's.
pub(crate) fn bracket_with<V: Verb, R: Rules<V>>(
    state: &mut GameState,
    verb: V,
    cause: Option<Cause>,
) {
    bracket::bracket::<V, R>(state, verb, cause, ROUTING);
}

impl GameState {
    /// Queues `command` and applies it with everything it triggers. A
    /// method, so arguments may read `self` (`state.run(Wait(state.player))`).
    pub(crate) fn run(&mut self, command: Command) {
        self.commands.push_back(command);
        apply_commands(self);
    }
}

/// Applies the queue with everything it triggers.
pub(crate) fn apply_commands(state: &mut GameState) {
    bracket::apply_commands(state, ROUTING);
}

/// One popped command: a verb through its bracket, anything else as bookkeeping.
fn route(state: &mut GameState, command: Command) {
    match command {
        Command::Move(verb, cause) => bracket_via(state, verb, cause),
        Command::Wait(verb, cause) => bracket_via(state, verb, cause),
        Command::Attack(verb, cause) => bracket_via(state, verb, cause),
        Command::PickUp(verb, cause) => {
            bracket_with::<_, crate::verbs::PickUpRules>(state, verb, cause);
        }
        Command::Drop(verb, cause) => {
            bracket_with::<_, crate::verbs::DropRules>(state, verb, cause);
        }
        Command::Equip(verb, cause) => {
            bracket_with::<_, crate::equipment::EquipRules>(state, verb, cause);
        }
        Command::Unequip(verb, cause) => {
            bracket_with::<_, crate::equipment::UnequipRules>(state, verb, cause);
        }
        Command::Draw(verb, cause) => {
            bracket_with::<_, crate::ranged::DrawRules>(state, verb, cause);
        }
        Command::Nock(verb, cause) => {
            bracket_with::<_, crate::ammo::NockRules>(state, verb, cause);
        }
        Command::Quiver(verb, cause) => {
            bracket_with::<_, crate::ammo::QuiverRules>(state, verb, cause);
        }
        Command::Study(verb, cause) => {
            bracket_with::<_, crate::verbs::StudyRules>(state, verb, cause);
        }
        Command::Craft(verb, cause) => {
            bracket::bracket::<_, crate::craft::CraftRules>(state, verb, cause, ROUTING);
        }
        Command::Salvage(verb, cause) => {
            bracket::bracket::<_, crate::craft::SalvageRules>(state, verb, cause, ROUTING);
        }
        Command::Close(verb, cause) => {
            bracket_with::<_, crate::verbs::CloseRules>(state, verb, cause);
        }
        Command::Fall(verb, cause) => {
            bracket_with::<_, crate::verbs::FallRules>(state, verb, cause);
        }
        Command::Sink(verb, cause) => {
            bracket_with::<_, crate::verbs::SinkRules>(state, verb, cause);
        }
        Command::Sprint(verb, cause) => {
            bracket_with::<_, crate::sprint::SprintRules>(state, verb, cause);
        }
        Command::Douse(verb, cause) => {
            bracket_with::<_, crate::light::DouseRules>(state, verb, cause);
        }
        Command::Descend(verb, cause) => {
            bracket_with::<_, crate::verbs::DescendRules>(state, verb, cause);
        }
        Command::Start(verb, cause) => {
            bracket_with::<_, crate::verbs::StartRules>(state, verb, cause);
        }
        Command::Fix(verb, cause) => {
            bracket_with::<_, crate::verbs::FixRules>(state, verb, cause);
        }
        Command::ClimbDown(verb, cause) => {
            bracket_with::<_, crate::climb::ClimbDownRules>(state, verb, cause);
        }
        Command::Forfeit(verb, cause) => {
            bracket::bracket::<_, crate::cache::ForfeitRules>(state, verb, cause, ROUTING);
        }
        Command::Ascend(verb, cause) => {
            bracket_with::<_, crate::verbs::AscendRules>(state, verb, cause);
        }
        Command::FollowStyle(verb, cause) => {
            bracket_with::<_, crate::style::FollowStyleRules>(state, verb, cause);
        }
        Command::Recharge(verb, cause) => {
            bracket_with::<_, crate::verbs::RechargeRules>(state, verb, cause);
        }
        Command::UseUp(verb, cause) => {
            bracket_with::<_, crate::verbs::UseUpRules>(state, verb, cause);
        }
        Command::Dismiss(verb, cause) => {
            bracket_with::<_, crate::verbs::DismissRules>(state, verb, cause);
        }
        Command::ExpireEffect(verb, cause) => {
            bracket_with::<_, crate::effect::ExpireEffectRules>(state, verb, cause);
        }
        Command::ModifyDuration(verb, cause) => {
            bracket_with::<_, crate::effect::ModifyDurationRules>(state, verb, cause);
        }
        Command::Ride(verb, cause) => {
            bracket_with::<_, crate::verbs::RideRules>(state, verb, cause);
        }
        Command::SpendMana(verb, cause) => {
            bracket_with::<_, crate::verbs::SpendManaRules>(state, verb, cause);
        }
        Command::AddHeat(verb, cause) => {
            bracket_with::<_, crate::verbs::AddHeatRules>(state, verb, cause);
        }
        Command::Strike(verb, cause) => {
            bracket_with::<_, crate::strike::StrikeRules>(state, verb, cause);
        }
        Command::Throw(verb, cause) => {
            bracket_with::<_, crate::ranged::ThrowRules>(state, verb, cause);
        }
        Command::Fire(verb, cause) => {
            bracket_with::<_, crate::ranged::FireRules>(state, verb, cause);
        }
        Command::Land(verb, cause) => {
            bracket_with::<_, crate::ranged::LandRules>(state, verb, cause);
        }
        Command::Damage(verb, cause) => {
            bracket_with::<_, crate::damage::DamageRules>(state, verb, cause);
        }
        Command::Die(verb, cause) => {
            bracket_with::<_, crate::verbs::DieRules>(state, verb, cause);
        }
        Command::ApplyEffect(verb, cause) => {
            bracket_with::<_, crate::effect::ApplyEffectRules>(state, verb, cause);
        }
        Command::BleedTick(verb, cause) => {
            bracket_with::<_, crate::effect::BleedTickRules>(state, verb, cause);
        }
        Command::Regenerate(verb, cause) => {
            bracket_with::<_, crate::rest::RegenerateRules>(state, verb, cause);
        }
        Command::LastOut(verb, cause) => {
            bracket_with::<_, crate::verbs::LastOutRules>(state, verb, cause);
        }
        Command::Wake(verb, cause) => {
            bracket_with::<_, crate::sleep::WakeRules>(state, verb, cause);
        }
        Command::Cast(verb, cause) => {
            bracket_with::<_, crate::spell::CastRules>(state, verb, cause);
        }
        Command::Pay(verb, cause) => {
            bracket_with::<_, crate::spell::PayRules>(state, verb, cause);
        }
        Command::Perform(verb, cause) => {
            bracket_with::<_, crate::technique::PerformRules>(state, verb, cause);
        }
        Command::FreeBlow(verb, cause) => {
            bracket_with::<_, crate::opportunity::FreeBlowRules>(state, verb, cause);
        }
        #[cfg(test)]
        Command::Eat(verb, cause) => bracket_via(state, verb, cause),
        #[cfg(test)]
        Command::Resist(verb, cause) => bracket_via(state, verb, cause),
        _ => bookkeeping(state, command, apply_bookkeeping),
    }
}

/// What a bookkeeping command does; `state_mut` is the accessor slice 12 deletes.
fn apply_bookkeeping(r: &mut Resolve<'_>, command: Command) {
    let state = r.state_mut();
    match command {
        // Bracketed, by `apply_commands`.
        Command::Move(..)
        | Command::Wait(..)
        | Command::Attack(..)
        | Command::PickUp(..)
        | Command::Drop(..)
        | Command::Equip(..)
        | Command::Unequip(..)
        | Command::Draw(..)
        | Command::Nock(..)
        | Command::Quiver(..)
        | Command::Study(..)
        | Command::Craft(..)
        | Command::Salvage(..)
        | Command::Close(..)
        | Command::Fall(..)
        | Command::Sink(..)
        | Command::Sprint(..)
        | Command::Douse(..)
        | Command::Descend(..)
        | Command::Start(..)
        | Command::Fix(..)
        | Command::ClimbDown(..)
        | Command::Forfeit(..)
        | Command::Ascend(..)
        | Command::FollowStyle(..)
        | Command::Recharge(..)
        | Command::UseUp(..)
        | Command::Dismiss(..)
        | Command::ExpireEffect(..)
        | Command::ModifyDuration(..)
        | Command::Ride(..)
        | Command::SpendMana(..)
        | Command::AddHeat(..)
        | Command::Strike(..)
        | Command::Throw(..)
        | Command::Fire(..)
        | Command::Land(..)
        | Command::Damage(..)
        | Command::Die(..)
        | Command::ApplyEffect(..)
        | Command::BleedTick(..)
        | Command::Regenerate(..)
        | Command::LastOut(..)
        | Command::Wake(..)
        | Command::Cast(..)
        | Command::Pay(..)
        | Command::Perform(..)
        | Command::FreeBlow(..) => {}
        #[cfg(test)]
        Command::Eat(..) | Command::Resist(..) => {}
        // Slice 4 of docs/plans/sparks.md says what a spark brings.
        Command::Spark { learner, domain } => crate::spark::bring(state, learner, domain),
        Command::Notice { actor, at } => crate::ai::remember(state, actor, at),
        Command::Break(actor) => crate::ai::break_off(state, actor),
        Command::Stand(actor) => crate::ai::stand(state, actor),
        Command::Rally(actor) => crate::ai::rally(state, actor),
        Command::Chased(actor) => crate::ai::chased(r, actor),
        Command::Steady(actor) => crate::ai::steady(state, actor),
        Command::SetRoute { actor, to } => {
            state.give(actor, crate::entity::Route { to });
        }
        Command::AdvanceClock { ticks } => time::advance_clock(state, ticks),
        Command::UpdateFov => {
            fov::update(state);
            crate::lore::sight(state);
            crate::bottom::meet(state);
            crate::sleep::note(state);
            crate::hint::sight(state);
        }
        Command::FindItems(finder) => find_items(state, finder),
        Command::KeepLedger(_) => crate::telling::ledger::keep(state),
    }
}

#[cfg(test)]
mod tests;

/// Fires `ev` at `target` on side `at`, outside any bracket, and queues what
/// the handlers push (`react` to `set_off`): for tests that tell a part one
/// Done by hand. Every action is bracketed, so play never fires outside one.
#[cfg(test)]
pub(crate) fn dispatch<E: 'static>(
    state: &mut GameState,
    target: Entity,
    at: crate::event::Side,
    ev: E,
) -> std::ops::ControlFlow<E, E> {
    let mut out = Out::default();
    let mut ctx = Ctx {
        reads: Reads::of(&state.world),
        map: &state.map,
        visible: &state.memory.visible,
        los: &state.memory.los,
        lit: &state.memory.lit,
        player: state.player,
        blueprints: &state.blueprints,
        now: state.now,
        during: None,
        turn: &state.turn,
        holder: Entity::DANGLING,
        rngs: &mut state.rngs,
        out: &mut out,
    };
    let flow = state.events.fire(&mut ctx, target, at, ev);
    let (pushed, reacted) = out.into_parts();
    state.commands.extend(pushed);
    state.set_off.extend(reacted);
    flow
}
