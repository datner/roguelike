//! The plain verbs: each non-combat action that asks its parts nothing yet
//! (ADR 0037), so each is a struct, its participants, its price and a Do that
//! calls the one function that mutates. `Move` and `Wait` live in `command.rs`;
//! a verb with something to ask or to report gets its own module (`add-command`).

use hecs::Entity;

use crate::action::{On, Verb, rules_with_act};
use crate::cost;
use crate::effect::DurationChange;
use crate::state::GameState;

/// verb and `$s` the state in every expression, which are its own.
macro_rules! plain {
    // A verb with its own `$rules` type here: the Do runs on it through `rules_with_act!`.
    (
        $name:ident, $rules:ident, $label:literal, |$v:ident, $s:ident| {
            actor: $actor:expr,
            on: $on:expr,
            who: $who:expr,
            cost: $cost:expr,
            act: $act:expr $(,)?
        }
    ) => {
        plain_rules!($name, $label, |$v, s| {
            actor: $actor,
            on: $on,
            who: $who,
            cost: $cost,
        });
        rules_with_act!(
            $rules for $name, |$v, $s, _action| {
            $act
        });
    };
}

/// The same for a verb whose Do lives on its `<Verb>Rules` (`rules_with_act!`): no `act` here.
macro_rules! plain_rules {
    (
        $name:ident, $label:literal, |$v:ident, $s:ident| {
            actor: $actor:expr,
            on: $on:expr,
            who: $who:expr,
            cost: $cost:expr $(,)?
        }
    ) => {
        #[allow(
            unused_variables,
            reason = "a plain verb names itself and the state in its expressions; not every one uses both"
        )]
        impl Verb for $name {
            const NAME: &'static str = $label;
            type Ask = ();
            type Result = ();

            fn actor(&self) -> Entity {
                let $v = self;
                $actor
            }

            fn on(&self, $s: &GameState) -> On {
                let $v = self;
                $on
            }

            fn participants(&self) -> [Option<Entity>; 2] {
                let $v = self;
                $who
            }

            fn cost(&self, $s: &GameState) -> Option<i64> {
                let $v = self;
                $cost
            }

            fn ask(&self, _state: &GameState) {}
        }

        impl From<$name> for crate::base::command::Command {
            fn from(verb: $name) -> Self {
                crate::base::command::Command::$name(verb, None)
            }
        }
    };
}

/// Take every floor item on the actor's tile into their `Inventory`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PickUp(pub Entity);
plain_rules!(PickUp, "PickUp", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::PICK_UP),
});

/// Put `item` from the actor's `Inventory` down on their tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Drop {
    pub actor: Entity,
    pub item: Entity,
}
plain_rules!(Drop, "Drop", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::DROP),
});

/// Move `item` from the actor's `Inventory` onto a body part: `part`, or the
/// first that fits. Whatever was there goes back to the inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Equip {
    pub actor: Entity,
    pub item: Entity,
    pub part: Option<u32>,
}
plain_rules!(Equip, "Equip", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::EQUIP),
});

/// Move an equipped `item` back into the actor's `Inventory`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unequip {
    pub actor: Entity,
    pub item: Entity,
}
plain_rules!(Unequip, "Unequip", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::UNEQUIP),
});

/// Draw the wielded launcher: the next shot, if the draw holds (no step
/// between), is aimed (docs/plans/ranged.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Draw(pub Entity);
plain_rules!(Draw, "Draw", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::DRAW),
});

/// Put `arrow` from the pack on the wielded launcher (a turn, even with a
/// quiver: a special arrow overrides the quiver, ADR 0013).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Nock {
    pub actor: Entity,
    pub arrow: Entity,
}
plain_rules!(Nock, "Nock", |v, s| {
    actor: v.actor,
    on: On::Item(v.arrow),
    who: [Some(v.actor), Some(v.arrow)],
    cost: Some(cost::NOCK),
});

/// Move loose ammunition from the pack into an equipped quiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Quiver {
    pub actor: Entity,
    pub arrow: Entity,
}
plain_rules!(Quiver, "Quiver", |v, s| {
    actor: v.actor,
    on: On::Item(v.arrow),
    who: [Some(v.actor), Some(v.arrow)],
    cost: Some(cost::QUIVER),
});

/// `actor` studies `item`'s lesson (ADR 0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Study {
    pub actor: Entity,
    pub item: Entity,
}
plain_rules!(Study, "Study", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::STUDY),
});

/// Make recipe `recipe` (an index into `Blueprints::recipes`), each slot from
/// its chosen material or, if none, the first that fits (`craft::ready`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Craft {
    pub actor: Entity,
    pub recipe: u32,
    pub inputs: [Option<Entity>; crate::craft::MAX_SLOTS],
}
plain_rules!(Craft, "Craft", |v, s| {
    actor: v.actor,
    on: On::Nothing,
    who: [Some(v.actor), None],
    cost: Some(cost::CRAFT),
});

/// `actor` takes `item` apart (`craft::salvage`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Salvage {
    pub actor: Entity,
    pub item: Entity,
}
plain_rules!(Salvage, "Salvage", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::SALVAGE),
});

/// Close an open door beside the actor (`command::close_door`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Close(pub Entity);
plain_rules!(Close, "Close", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::CLOSE),
});

/// Forced into a chasm (`command::fall`): a consequence of a shove.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fall(pub Entity);
plain_rules!(Fall, "Fall", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
});

/// Forced into deep water (`command::sink`): a consequence of a shove.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sink(pub Entity);
plain_rules!(Sink, "Sink", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
});

/// Start or stop sprinting (`sprint::toggle`). Free: the steps pay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sprint(pub Entity);
plain_rules!(Sprint, "Sprint", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
});

/// Douse the held light, or light it again (`light::douse`). A turn each;
/// `reject_input` refuses it when nothing held gives light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Douse(pub Entity);
plain_rules!(Douse, "Douse", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::LIGHT),
});

/// `actor` wakes from sleep (`sleep::wake`): it perceived an enemy, a fellow
/// raised the alarm, or, `harmed`, something was aimed at it. It ends `Dozing`,
/// a fact in the world, so a part can refuse it. Free, and it acts on itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wake {
    pub actor: Entity,
    pub harmed: bool,
}
plain_rules!(Wake, "Wake", |v, s| {
    actor: v.actor,
    on: On::Nothing,
    who: [Some(v.actor), None],
    cost: None,
});

/// Take the stairs down to the next floor (`dive::descend`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Descend(pub Entity);
plain_rules!(Descend, "Descend", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::STAIRS),
});

/// Start a dive at camp's entrance on `floor`: floor 1 or a landing held there (`fix::starts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Start {
    pub actor: Entity,
    pub floor: u32,
}
plain_rules!(Start, "Start", |v, s| {
    actor: v.actor,
    on: On::Nothing,
    who: [Some(v.actor), None],
    cost: Some(cost::STAIRS),
});

/// Fix a hold on the way-landing the actor stands on (`fix::fix`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fix {
    pub actor: Entity,
    pub item: Entity,
}
plain_rules!(Fix, "Fix", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::DROP),
});

/// Take the stairs up, back to camp (`dive::ascend`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ascend(pub Entity);
plain_rules!(Ascend, "Ascend", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::STAIRS),
});

/// Take up a style `actor` knows, or set aside the one they follow
/// (ADR 0019).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FollowStyle {
    pub actor: Entity,
    pub style: Entity,
}
plain_rules!(FollowStyle, "FollowStyle", |v, s| {
    actor: v.actor,
    on: On::Item(v.style),
    who: [Some(v.actor), Some(v.style)],
    cost: Some(cost::FOLLOW_STYLE),
});

/// Start `spell`'s (or a technique's) recharge: it cannot be used for
/// `duration` ticks. The spell is its actor, and a consequence of the cast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Recharge {
    pub spell: Entity,
    pub duration: u64,
}
plain_rules!(Recharge, "Recharge", |v, s| {
    actor: v.spell,
    on: On::Nothing,
    who: [Some(v.spell), None],
    cost: None,
});

/// `item`, which `holder` carries, is used up (a read scroll).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UseUp {
    pub holder: Entity,
    pub item: Entity,
}
plain_rules!(UseUp, "UseUp", |v, s| {
    actor: v.holder,
    on: On::Item(v.item),
    who: [Some(v.holder), Some(v.item)],
    cost: None,
});

pub(crate) use crate::base::health::Die;
plain_rules!(Die, "Die", |v, s| {
    actor: v.entity,
    on: On::Nothing,
    who: [Some(v.entity), None],
    cost: None,
});

/// Spawn the effect `blueprint` (which must carry a `Duration`), start it now,
/// and attach it to `target` (`effect::apply_effect`). The target is its actor;
/// `giver` is who caused it (a `Giver` on the effect, so a bleed's death can
/// name them), `None` when nothing did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ApplyEffect {
    pub target: Entity,
    pub blueprint: crate::blueprint::BlueprintId,
    pub giver: Option<Entity>,
}
plain_rules!(ApplyEffect, "ApplyEffect", |v, s| {
    actor: v.target,
    on: On::Nothing,
    who: [Some(v.target), None],
    cost: None,
});

/// What `actor`'s technique does to `target` after a full hit's damage, if the
/// target lived (`technique::ride`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ride {
    pub actor: Entity,
    pub target: Entity,
    pub rider: crate::entity::Rider,
}
plain_rules!(Ride, "Ride", |v, s| {
    actor: v.actor,
    on: On::Creature(v.target),
    who: [Some(v.actor), Some(v.target)],
    cost: None,
});

/// Take `amount` from `caster`'s mana pool (`spell::spend_mana`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SpendMana {
    pub caster: Entity,
    pub amount: u32,
}
plain_rules!(SpendMana, "SpendMana", |v, s| {
    actor: v.caster,
    on: On::Nothing,
    who: [Some(v.caster), None],
    cost: None,
});

/// Bank `amount` heat on `caster` (`spell::add_heat`), venting it as a fire
/// backlash if that crosses the limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AddHeat {
    pub caster: Entity,
    pub amount: u32,
}
plain_rules!(AddHeat, "AddHeat", |v, s| {
    actor: v.caster,
    on: On::Nothing,
    who: [Some(v.caster), None],
    cost: None,
});

/// A bleeding effect's tick: the effect acts, on its holder (`effect::bleed_tick`).
/// The scheduler's, so it costs no one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BleedTick(pub Entity);
plain_rules!(BleedTick, "BleedTick", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
});

/// A `Regeneration` holder's tick (`rest::regenerate`): the holder acts. The
/// scheduler's, so it costs no one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Regenerate(pub Entity);
plain_rules!(Regenerate, "Regenerate", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
});

/// A laid thing's `Lasts` is due (`laid::last_out`): the thing is its actor,
/// and the scheduler's, so it costs no one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LastOut(pub Entity);
plain_rules!(LastOut, "LastOut", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
});

/// A summon leaves: its binding ran out or its owner died. Despawned with
/// what it holds, like a death but without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Dismiss(pub Entity);
plain_rules!(Dismiss, "Dismiss", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
});

/// An effect's end is due (`effect::expire_effect`): the effect is its actor,
/// and the scheduler's own, so it costs no one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ExpireEffect(pub Entity);
impl Verb for ExpireEffect {
    const NAME: &'static str = "ExpireEffect";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.0
    }

    fn on(&self, _state: &GameState) -> On {
        On::Nothing
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) {}
}

impl From<ExpireEffect> for crate::base::command::Command {
    fn from(verb: ExpireEffect) -> Self {
        crate::base::command::Command::ExpireEffect(verb, None)
    }
}

/// The only way an effect's duration changes (ADR 0006).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ModifyDuration {
    pub effect: Entity,
    pub change: DurationChange,
}
plain_rules!(ModifyDuration, "ModifyDuration", |v, s| {
    actor: v.effect,
    on: On::Nothing,
    who: [Some(v.effect), None],
    cost: None,
});

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::{Dead, Energy, Position};
    use crate::prio;
    use crate::reason::Reasons;
    use crate::state::tests::bare_state;
    use crate::testkit::thing;

    struct Numb;

    fn floor_knife(state: &mut GameState) -> Entity {
        let at = *state.part::<Position>(state.player).unwrap();
        thing("knife").item().at(at.x, at.y).make(state)
    }

    #[test]
    fn a_plain_verb_runs_in_its_bracket_and_pays_its_price() {
        let mut state = bare_state();
        let player = state.player;
        let knife = floor_knife(&mut state);
        state.give(player, Energy(cost::PICK_UP));

        state.run(PickUp(player).into());

        assert!(state.part::<Position>(knife).is_none(), "it is carried");
        assert_eq!(state.part::<Energy>(player).unwrap().0, 0);
        assert!(state.turn.is_empty(), "the turn drained");
    }

    #[test]
    fn a_part_refusing_a_plain_verb_leaves_the_world_and_the_energy_alone() {
        let mut state = bare_state();
        let player = state.player;
        let knife = floor_knife(&mut state);
        state.give(player, Energy(cost::PICK_UP));
        state.blueprints = state
            .blueprints
            .clone()
            .with_reasons(Reasons::listing(&["numb"]));
        thing("numbness")
            .with(Numb)
            .attached_to(player)
            .make(&mut state);
        state.events.on::<crate::action::Consider<PickUp>, Numb>(
            prio::TEST_PART,
            crate::event::Side::Actor,
            |ctx, _, ev| ev.refuse(ctx.blueprints.reasons().id("numb").unwrap()),
        );

        state.run(PickUp(player).into());

        assert!(
            state.part::<Position>(knife).is_some(),
            "still on the floor"
        );
        assert_eq!(state.part::<Energy>(player).unwrap().0, cost::PICK_UP);
    }

    #[test]
    fn a_dead_actors_plain_verb_is_interrupted() {
        let mut state = bare_state();
        let player = state.player;
        let knife = floor_knife(&mut state);
        state.give(player, Dead);

        state.run(PickUp(player).into());

        assert!(state.part::<Position>(knife).is_some());
    }
}
