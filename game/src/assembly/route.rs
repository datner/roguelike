//! The routing: the exhaustive `match` from each `Command` to its verb's rules, so a new
//! variant is a compile error here (game-split, Cutting the giant).

use crate::action::{Cause, Rules, Verb};
use crate::ammo;
use crate::base::resolve::{Mutate, Resolve};
use crate::fov;
use crate::state::GameState;
use crate::time;
use crate::{health, laid, rest};

use super::movement::find_items;
use crate::base::command::bracket::{self, Hooks, Routing, bookkeeping};
use crate::command::Command;

pub(crate) const ROUTING: Routing = Routing {
    route,
    gathered: ammo::gather,
    starts,
    started,
    odds: crate::spark::odds,
    hooks: Hooks {
        following: crate::base::style::following,
        thriving: crate::base::style::thriving,
        invent: crate::base::style::invent_resolve,
        inspire: crate::base::discovery::inspire_resolve,
        attuning: crate::base::phase::attuning,
        unmet: crate::base::style::unmet_followed,
        style_unmet: crate::style::style_unmet,
        land: crate::technique::land_resolve,
        detonate: crate::spell::detonate_resolve,
    },
};

/// The bundles a spawned thing's parts' owners build, and the tick the last
/// one ends at.
fn starts(
    builder: &mut hecs::EntityBuilder,
    book: &crate::SkillBook,
    now: time::Tick,
) -> Option<time::Tick> {
    if let Some(hardy) = health::start(builder, book.core().map(|core| core.toughness)) {
        builder.add_bundle(hardy);
    }
    if let Some(budget) = rest::start(builder, book) {
        builder.add(budget);
    }
    laid::start(builder, now)
}

/// What runs once the entity has an id.
fn started(state: &mut GameState, entity: hecs::Entity) {
    rest::schedule(state, entity);
}

/// `bracket` under `R`, the verb's own rules type, for a Do run inside another's.
pub(crate) fn bracket_with<V: Verb, R: Rules<V>>(
    state: &mut GameState,
    verb: V,
    cause: Option<Cause>,
) {
    bracket::bracket::<V, R>(state, verb, cause, ROUTING);
}

/// Applies the queue with everything it triggers.
#[cfg(test)]
pub(crate) fn apply_commands(state: &mut GameState) {
    bracket::apply_commands(state, ROUTING);
}

/// One popped command: a verb through its bracket, anything else as bookkeeping.
fn route(state: &mut GameState, command: Command) {
    match command {
        Command::Move(verb, cause) => {
            bracket_with::<_, super::movement::MoveRules>(state, verb, cause);
        }
        Command::Wait(verb, cause) => {
            bracket_with::<_, super::movement::WaitRules>(state, verb, cause);
        }
        Command::Attack(verb, cause) => {
            bracket_with::<_, super::attack::AttackRules>(state, verb, cause);
        }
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
        Command::Sell(verb, cause) => {
            bracket_with::<_, crate::verbs::SellRules>(state, verb, cause);
        }
        Command::Deposit(verb, cause) => {
            bracket_with::<_, crate::verbs::DepositRules>(state, verb, cause);
        }
        Command::Claim(verb, cause) => {
            bracket_with::<_, crate::verbs::ClaimRules>(state, verb, cause);
        }
        Command::Deliver(verb, cause) => {
            bracket_with::<_, crate::verbs::DeliverRules>(state, verb, cause);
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
        Command::EnterFloor(request) => crate::dive::apply(state, request),
        Command::Start(verb, cause) => {
            bracket_with::<_, crate::verbs::StartRules>(state, verb, cause);
        }
        Command::Fix(verb, cause) => {
            bracket_with::<_, crate::verbs::FixRules>(state, verb, cause);
        }
        Command::Tend(verb, cause) => {
            bracket_with::<_, crate::verbs::TendRules>(state, verb, cause);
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
        Command::Eat(verb, cause) => {
            bracket_with::<_, crate::testkit::EatRules>(state, verb, cause);
        }
        #[cfg(test)]
        Command::Resist(verb, cause) => {
            bracket_with::<_, crate::testkit::ResistRules>(state, verb, cause);
        }
        _ => bookkeeping(state, command, apply_bookkeeping),
    }
}

/// What a bookkeeping command does; `state_mut` is the accessor slice 12 deletes.
fn apply_bookkeeping(r: &mut Resolve<'_>, command: Command) {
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
        | Command::Sell(..)
        | Command::Deliver(..)
        | Command::Deposit(..)
        | Command::Claim(..)
        | Command::Close(..)
        | Command::Fall(..)
        | Command::Sink(..)
        | Command::Sprint(..)
        | Command::Douse(..)
        | Command::Descend(..)
        | Command::EnterFloor(..)
        | Command::Start(..)
        | Command::Fix(..)
        | Command::Tend(..)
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
        | Command::FreeBlow(..)
        // The clock and the reaping list are the drain's own (ADR 0006, 0048); these arms never run.
        | Command::AdvanceClock { .. }
        | Command::Reap(..) => {}
        Command::Eat(..) | Command::Resist(..) => {}
        // Slice 4 of docs/plans/sparks.md says what a spark brings.
        Command::Spark { learner, domain } => crate::spark::bring(r, learner, domain),
        Command::Notice { actor, at } => crate::ai::remember(r, actor, at),
        Command::Break(actor) => crate::ai::break_off(r, actor),
        Command::Stand(actor) => crate::ai::stand(r, actor),
        Command::Rally(actor) => crate::ai::rally(r, actor),
        Command::Chased(actor) => crate::ai::chased(r, actor),
        Command::Steady(actor) => crate::ai::steady(r, actor),
        Command::SetRoute { actor, to } => {
            r.give(actor, crate::entity::Route { to });
        }
        Command::UpdateFov => {
            let view = fov::look(r.state());
            fov::keep(&mut r.beside().board.memory, view);
            let met = crate::bottom::look(r.state());
            crate::bottom::keep(r.beside().kept, met);
            crate::sleep::note_in(r);
            crate::hint::sight(r);
            crate::lore::sight(r);
        }
        Command::FindItems(finder) => find_items(r, finder),
        Command::KeepLedger(_) => crate::telling::ledger::keep(r),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use crate::base::command::bracket::dispatch;
