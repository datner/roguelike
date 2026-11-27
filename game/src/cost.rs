//! Every action's energy cost, in one place so relative costs are
//! reviewable. See ADR 0006 for the energy model.

use hecs::Entity;

use crate::command::Command;

/// `Speed` of a normal actor: it gains this much energy per tick.
pub const NORMAL_SPEED: u32 = 100;

/// Ticks between a normal actor's standard actions; also one displayed turn.
pub const TICKS_PER_TURN: u64 = 100;

/// A standard action: a normal-speed actor affords one every
/// `TICKS_PER_TURN` ticks.
pub const STANDARD: i64 = NORMAL_SPEED as i64 * TICKS_PER_TURN as i64;

pub const MOVE: i64 = STANDARD;
/// A step onto rubble (docs/plans/fights-2.md): it slows, both ways.
pub const RUBBLE_STEP: i64 = 2 * MOVE;
/// Hauling out after being shoved into deep water (docs/plans/fights-2.md).
pub const FLOUNDER: i64 = STANDARD;
pub const WAIT: i64 = STANDARD;
pub const PICK_UP: i64 = STANDARD;
pub const DROP: i64 = STANDARD;
pub const EQUIP: i64 = STANDARD;
pub const UNEQUIP: i64 = STANDARD;
pub const THROW: i64 = STANDARD;
pub const FIRE: i64 = STANDARD;
/// Drawing a launcher to aim the next shot (docs/plans/ranged.md).
pub const DRAW: i64 = STANDARD;
pub const CAST: i64 = STANDARD;
pub const PERFORM: i64 = STANDARD;
/// Taking up or setting aside a style: a change of mind, but a turn.
pub const FOLLOW_STYLE: i64 = STANDARD;
/// Studying a lesson takes a while.
pub const STUDY: i64 = 5 * STANDARD;
pub const PRACTICE: i64 = STANDARD;
/// Making one thing (docs/plans/crafting.md); a batch is a run of them.
pub const CRAFT: i64 = 2 * STANDARD;
/// Taking a thing apart: shorter than study (nothing is read), long enough
/// that nobody does it next to a goblin (docs/plans/salvage.md).
pub const SALVAGE: i64 = 3 * STANDARD;
/// Closing a door.
pub const CLOSE: i64 = STANDARD;
/// Opening one, the move into it: a turn and a half, so a pursuer that opens
/// what you closed has lost half a turn on you each time (docs/plans/hostiles.md).
pub const OPEN_DOOR: i64 = STANDARD + STANDARD / 2;
/// Taking the stairs, either way: a step.
pub const STAIRS: i64 = MOVE;
/// Waiting for a phase: one action, however long the wait (time is neutral).
pub const WAIT_FOR_PHASE: i64 = STANDARD;
/// Fetching a special arrow from the pack: the price of overriding the
/// quiver (ADR 0013).
pub const NOCK: i64 = STANDARD;
pub const QUIVER: i64 = STANDARD;

/// The actor that pays for `command`, and how much. `None` for commands that
/// are consequences of an action (`Attack` from a bump, damage, death…)
/// rather than actions themselves, so a bump-attack costs one move. Every
/// variant is named, so a new command fails to compile until it is priced. A
/// verb that has moved onto `bracket` is priced by its `Verb::cost`; only
/// `Throw`, `Fire`, `Cast` and `Perform` are priced here until their slices.
pub(crate) fn of(command: &Command) -> Option<(Entity, i64)> {
    match *command {
        Command::Throw { actor, .. } => Some((actor, THROW)),
        Command::Fire { actor, .. } => Some((actor, FIRE)),
        Command::Cast { actor, .. } => Some((actor, CAST)),
        Command::Perform { actor, .. } => Some((actor, PERFORM)),
        // Bracketed: priced by their `Verb::cost`.
        Command::Move(..)
        | Command::Wait(..)
        | Command::PickUp(..)
        | Command::Drop(..)
        | Command::Equip(..)
        | Command::Unequip(..)
        | Command::Draw(..)
        | Command::Nock(..)
        | Command::Quiver(..)
        | Command::Study(..)
        | Command::Practice(..)
        | Command::Craft(..)
        | Command::Salvage(..)
        | Command::Close(..)
        | Command::Fall(..)
        | Command::Sink(..)
        | Command::Sprint(..)
        | Command::Descend(..)
        | Command::Ascend(..)
        | Command::WaitForPhase(..)
        | Command::FollowStyle(..)
        | Command::Recharge(..)
        | Command::UseUp(..)
        | Command::Dismiss(..)
        | Command::ExpireEffect(..)
        | Command::ModifyDuration(..)
        | Command::Ride(..)
        | Command::SpendMana(..)
        | Command::Strike(..)
        | Command::Damage(..)
        | Command::Die(..)
        | Command::ApplyEffect(..)
        | Command::BleedTick(..)
        | Command::Regenerate(..) => None,
        // Consequences of an action, already paid for by it.
        Command::Attack { .. } | Command::FindItems(_) => None,
        // The scheduler's and timers' own, done by no one.
        Command::Notice { .. }
        | Command::Break(_)
        | Command::Stand(_)
        | Command::Rally(_)
        | Command::Chased(_)
        | Command::Steady(_)
        | Command::Wake { .. }
        | Command::SetRoute { .. }
        | Command::AdvanceClock { .. }
        | Command::UpdateFov
        | Command::KeepLedger(_) => None,
    }
}
