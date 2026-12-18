//! `Command` and `apply_commands`: the only place the world is mutated during play (ADR 0002).

use hecs::Entity;

use crate::action::Cause;
use crate::cache;
use crate::climb;
use crate::damage::Damage;
use crate::entity::DamageTypes;
use crate::ranged;
use crate::spell;
use crate::state::GameState;
use crate::strike::Strike;
use crate::verbs;

mod apply;
mod attack;
mod death;
mod movement;
mod screen;

#[cfg(test)]
use crate::entity::{Dead, Energy, Found, Health, Position, Strikes, Weapon};
#[cfg(test)]
use crate::input::Dir;
#[cfg(test)]
use crate::map::Tile;
#[cfg(test)]
use crate::verbs::Die;
#[cfg(test)]
use crate::{cost, equipment, fx, holding};

pub(crate) use apply::bracket;
#[cfg(test)]
pub(crate) use apply::dispatch;
use apply::drain;
pub(crate) use attack::{Attack, shaped_blow, shaped_victims, shaped_victims_from, wielded_shape};
pub(crate) use death::{despawn_with_holdings, die, dismiss, use_up};
#[cfg(test)]
pub(crate) use movement::Step;
pub(crate) use movement::{
    Move, Wait, close_door, drop_item, fall, fightable_at, floor_items_under, pick_up, place,
    relocate, sink, thing_blocks, walks_to,
};
pub(crate) use screen::reject_input;

/// Upper bound on commands applied per `apply_commands` call, so a handler
/// feedback loop degrades into an error message instead of a hang. Each
/// scheduler step (one action, one timer firing, one clock jump) drains the
/// queue in its own call, so the budget is per step: a crowd of actors
/// between two player turns never shares it.
pub const MAX_COMMANDS_PER_STEP: usize = 1000;

/// Where a hit came from. Only `Melee` hits trigger on-hit effects, so an
/// effect's own damage can never re-apply effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DamageCause {
    Melee {
        attacker: Entity,
        types: DamageTypes,
        /// A graze, not a full hit: `Done<Damage>`'s on-hit parts read it (ADR 0017).
        graze: bool,
        /// The blow spent an opening on its target: a heavy blow
        /// (`fx::Weight`).
        opened: bool,
    },
    /// Thrown or fired: armored against like a blow, but not an on-hit
    /// source, so a missile never triggers its thrower's on-hit parts.
    Ranged {
        attacker: Entity,
        types: DamageTypes,
    },
    /// A spell, resisted by armor of its kinds (none for raw force), and not
    /// an on-hit source.
    Spell {
        caster: Entity,
        types: DamageTypes,
    },
    Effect {
        effect: Entity,
    },
    /// Falling into a chasm: of no kind, so armor doesn't help.
    Fall,
}

impl DamageCause {
    /// What armor can resist. Effect damage is of no kind, so it passes.
    pub(crate) fn types(self) -> DamageTypes {
        match self {
            Self::Melee { types, .. } | Self::Ranged { types, .. } | Self::Spell { types, .. } => {
                types
            }
            Self::Effect { .. } | Self::Fall => DamageTypes::default(),
        }
    }

    /// Whether it is a graze, not a full hit.
    pub(crate) fn grazed(self) -> bool {
        matches!(self, Self::Melee { graze: true, .. })
    }
}

/// A verb's variant holds the verb (`verbs.rs`, `Move` and `Wait` here) and the
/// action that caused it (`None` for a root), and runs through `bracket`
/// (ADR 0037). The rest run as before until their verb moves:
/// `Cast` and `Perform` cost their actor energy (see `cost::of`) and the other
/// consequences of those, and bookkeeping, have no verb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    /// Step, or bump what is in the way.
    Move(Move, Option<Cause>),
    /// Do nothing for a standard action.
    Wait(Wait, Option<Cause>),
    PickUp(verbs::PickUp, Option<Cause>),
    Drop(verbs::Drop, Option<Cause>),
    Equip(verbs::Equip, Option<Cause>),
    Unequip(verbs::Unequip, Option<Cause>),
    /// Hurl `item`, carried or equipped, at the tile `at`. It flies to the
    /// first creature or wall on the line (ADR 0013) and comes to rest there.
    Throw(ranged::Throw, Option<Cause>),
    /// Shoot the launcher `actor` wields at the tile `at`, with the nocked
    /// arrow or else the next one in an equipped quiver.
    Fire(ranged::Fire, Option<Cause>),
    /// A missile comes to rest, or breaks, after its flight (`Fire`'s or
    /// `Throw`'s consequence, with its `Strike`).
    Land(ranged::Land, Option<Cause>),
    Draw(verbs::Draw, Option<Cause>),
    Nock(verbs::Nock, Option<Cause>),
    Quiver(verbs::Quiver, Option<Cause>),
    /// Cast `spell`, which `actor` knows, at the tile `at` (ADR 0014).
    Cast(spell::Cast, Option<Cause>),
    /// A cast's price, taken (`Cast`'s first consequence).
    Pay(spell::Pay, Option<Cause>),
    /// Perform `technique`, which `actor` knows, at the tile `at` (ADR 0024).
    Perform(crate::technique::Perform, Option<Cause>),
    /// An opportunist's free blow at a mover, its answer to the mover's
    /// Commit (`opportunity.rs`).
    FreeBlow(crate::opportunity::FreeBlow, Option<Cause>),
    /// Test verbs (`testkit`, the proof that a new verb is contained): a
    /// creature eats; a creature resists another.
    #[cfg(test)]
    Eat(crate::testkit::Eat, Option<Cause>),
    #[cfg(test)]
    Resist(crate::testkit::Resist, Option<Cause>),
    Ride(verbs::Ride, Option<Cause>),
    Recharge(verbs::Recharge, Option<Cause>),
    Study(verbs::Study, Option<Cause>),
    Salvage(verbs::Salvage, Option<Cause>),
    Craft(verbs::Craft, Option<Cause>),
    Close(verbs::Close, Option<Cause>),
    Fall(verbs::Fall, Option<Cause>),
    Sink(verbs::Sink, Option<Cause>),
    Sprint(verbs::Sprint, Option<Cause>),
    Douse(verbs::Douse, Option<Cause>),
    Descend(verbs::Descend, Option<Cause>),
    /// Start a dive at camp's entrance on a chosen floor (`fix::starts`).
    Start(verbs::Start, Option<Cause>),
    /// Fix a hold on a way-landing (`fix`).
    Fix(verbs::Fix, Option<Cause>),
    /// Use a knotted rope beside a chasm: climb down to the next floor.
    ClimbDown(climb::ClimbDown, Option<Cause>),
    Forfeit(cache::Forfeit, Option<Cause>),
    Ascend(verbs::Ascend, Option<Cause>),
    FollowStyle(verbs::FollowStyle, Option<Cause>),
    SpendMana(verbs::SpendMana, Option<Cause>),
    AddHeat(verbs::AddHeat, Option<Cause>),
    Attack(Attack, Option<Cause>),
    Strike(Strike, Option<Cause>),
    Damage(Damage, Option<Cause>),
    Die(verbs::Die, Option<Cause>),
    UseUp(verbs::UseUp, Option<Cause>),
    Dismiss(verbs::Dismiss, Option<Cause>),
    ApplyEffect(verbs::ApplyEffect, Option<Cause>),
    ModifyDuration(verbs::ModifyDuration, Option<Cause>),
    ExpireEffect(verbs::ExpireEffect, Option<Cause>),
    BleedTick(verbs::BleedTick, Option<Cause>),
    Regenerate(verbs::Regenerate, Option<Cause>),
    LastOut(verbs::LastOut, Option<Cause>),
    Wake(verbs::Wake, Option<Cause>),
    /// Scheduler only: `actor` remembers where it last saw an enemy, or
    /// forgets (`None`). Queued before it decides (`ai::notice`).
    Notice {
        actor: Entity,
        at: Option<(i32, i32)>,
    },
    /// Scheduler only: a shaken `actor` breaks and flees (`ai::morale`).
    Break(Entity),
    /// Scheduler only: a fleer with no step farther from the enemy at its
    /// elbow turns on it (`ai::morale`).
    Stand(Entity),
    /// Scheduler only: a fleer that ran for kin has reached them: it raises the
    /// alarm, hands them its quarry and steadies (`ai::morale`).
    Rally(Entity),
    /// Scheduler only: a fleeing `actor` perceives an enemy now, so it is
    /// still being chased (`ai::morale`).
    Chased(Entity),
    /// Scheduler only: a fleer unchased for `Morale.calm` steadies
    /// (`ai::morale`).
    Steady(Entity),
    /// Scheduler only: a roamer sets off for `to` (`ai::route`).
    SetRoute {
        actor: Entity,
        to: (i32, i32),
    },
    /// The player arrived on a tile: the floor items there become `Found`.
    FindItems(Entity),
    /// Scheduler only: move the clock forward and grant actors energy.
    AdvanceClock {
        ticks: u64,
    },
    /// Scheduler only: recompute the player's field of view and remember
    /// what it shows. Queued once per player turn (ADR 0007).
    UpdateFov,
    /// Scheduler only: the player's `Ledger` notes the turn just taken
    /// (`telling::ledger::keep`). Queued once per player turn.
    KeepLedger(Entity),
    /// A use with stakes filled `learner`'s spark meter: what `domain`
    /// charged most is what the spark is for (docs/plans/sparks.md);
    /// `spark::bring` gives it.
    Spark {
        learner: Entity,
        domain: crate::skill::Domain,
    },
}

impl Command {
    /// A verb's command with `cause` as its cause, unless it names its own
    /// (a handler may push an action caused by another, ADR 0037's succubus).
    /// Other commands are no actions and have none.
    pub(crate) fn caused_by(self, cause: Option<Cause>) -> Self {
        match self {
            Command::Move(verb, None) => Command::Move(verb, cause),
            Command::Wait(verb, None) => Command::Wait(verb, cause),
            Command::Attack(verb, None) => Command::Attack(verb, cause),
            Command::PickUp(verb, None) => Command::PickUp(verb, cause),
            Command::Drop(verb, None) => Command::Drop(verb, cause),
            Command::Equip(verb, None) => Command::Equip(verb, cause),
            Command::Unequip(verb, None) => Command::Unequip(verb, cause),
            Command::Draw(verb, None) => Command::Draw(verb, cause),
            Command::Nock(verb, None) => Command::Nock(verb, cause),
            Command::Quiver(verb, None) => Command::Quiver(verb, cause),
            Command::Study(verb, None) => Command::Study(verb, cause),
            Command::Craft(verb, None) => Command::Craft(verb, cause),
            Command::Salvage(verb, None) => Command::Salvage(verb, cause),
            Command::Close(verb, None) => Command::Close(verb, cause),
            Command::Fall(verb, None) => Command::Fall(verb, cause),
            Command::Sink(verb, None) => Command::Sink(verb, cause),
            Command::Sprint(verb, None) => Command::Sprint(verb, cause),
            Command::Douse(verb, None) => Command::Douse(verb, cause),
            Command::Descend(verb, None) => Command::Descend(verb, cause),
            Command::Start(verb, None) => Command::Start(verb, cause),
            Command::Fix(verb, None) => Command::Fix(verb, cause),
            Command::ClimbDown(verb, None) => Command::ClimbDown(verb, cause),
            Command::Forfeit(verb, None) => Command::Forfeit(verb, cause),
            Command::Ascend(verb, None) => Command::Ascend(verb, cause),
            Command::FollowStyle(verb, None) => Command::FollowStyle(verb, cause),
            Command::Recharge(verb, None) => Command::Recharge(verb, cause),
            Command::UseUp(verb, None) => Command::UseUp(verb, cause),
            Command::Dismiss(verb, None) => Command::Dismiss(verb, cause),
            Command::ExpireEffect(verb, None) => Command::ExpireEffect(verb, cause),
            Command::ModifyDuration(verb, None) => Command::ModifyDuration(verb, cause),
            Command::Ride(verb, None) => Command::Ride(verb, cause),
            Command::SpendMana(verb, None) => Command::SpendMana(verb, cause),
            Command::AddHeat(verb, None) => Command::AddHeat(verb, cause),
            Command::Strike(verb, None) => Command::Strike(verb, cause),
            Command::Throw(verb, None) => Command::Throw(verb, cause),
            Command::Fire(verb, None) => Command::Fire(verb, cause),
            Command::Land(verb, None) => Command::Land(verb, cause),
            Command::Damage(verb, None) => Command::Damage(verb, cause),
            Command::Die(verb, None) => Command::Die(verb, cause),
            Command::ApplyEffect(verb, None) => Command::ApplyEffect(verb, cause),
            Command::BleedTick(verb, None) => Command::BleedTick(verb, cause),
            Command::Regenerate(verb, None) => Command::Regenerate(verb, cause),
            Command::LastOut(verb, None) => Command::LastOut(verb, cause),
            Command::Wake(verb, None) => Command::Wake(verb, cause),
            Command::Cast(verb, None) => Command::Cast(verb, cause),
            Command::Pay(verb, None) => Command::Pay(verb, cause),
            Command::Perform(verb, None) => Command::Perform(verb, cause),
            Command::FreeBlow(verb, None) => Command::FreeBlow(verb, cause),
            #[cfg(test)]
            Command::Eat(verb, None) => Command::Eat(verb, cause),
            #[cfg(test)]
            Command::Resist(verb, None) => Command::Resist(verb, cause),
            other => other,
        }
    }
}

impl GameState {
    /// Queues `command` and applies it with everything it triggers. A
    /// method, so arguments may read `self` (`state.run(Wait(state.player))`).
    pub(crate) fn run(&mut self, command: Command) {
        self.commands.push_back(command);
        apply_commands(self);
    }
}

/// Drains the command queue. This is the only code that mutates the world.
pub(crate) fn apply_commands(state: &mut GameState) {
    drain(state);
    // Every command that could name a corpse has run: reap, in queue order.
    for entity in std::mem::take(&mut state.reaping) {
        death::despawn_with_holdings(state, entity);
    }
    // Both queues are empty: the turn's actions have all resolved.
    state.turn.clear();
    state.log.end_turn();
}

#[cfg(test)]
pub(crate) mod tests;
