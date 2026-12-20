//! The plain verbs: each non-combat action that asks its parts nothing yet
//! (ADR 0037), so each is a struct, its participants, its price and a Do that
//! calls the one function that mutates. `Move` and `Wait` live in `command.rs`;
//! a verb with something to ask or to report gets its own module (`add-command`).

use hecs::Entity;

use crate::action::{Action, Asked, On, Verb, rules_with_act};
use crate::command;
use crate::cost;
use crate::effect::DurationChange;
use crate::state::GameState;

/// Implements `Verb` for a verb that asks and reports nothing. `$v` names the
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
        plain_rules!($name, $label, |$v, $s| {
            actor: $actor,
            on: $on,
            who: $who,
            cost: $cost,
        });
        rules_with_act!($rules for $name, |$v, r, _action| {
            let $s = r.state_mut();
            $act
        });
    };
    (
        $name:ident, $label:literal, |$v:ident, $s:ident| {
            actor: $actor:expr,
            on: $on:expr,
            who: $who:expr,
            cost: $cost:expr,
            act: $act:expr $(,)?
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

            fn act(self, $s: &mut GameState, _action: &Action, _asked: Asked<()>) {
                let $v = self;
                $act
            }
        }

        impl From<$name> for command::Command {
            fn from(verb: $name) -> Self {
                command::Command::$name(verb, None)
            }
        }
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

        impl From<$name> for command::Command {
            fn from(verb: $name) -> Self {
                command::Command::$name(verb, None)
            }
        }
    };
}

/// Take every floor item on the actor's tile into their `Inventory`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PickUp(pub Entity);
plain!(PickUp, PickUpRules, "PickUp", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::PICK_UP),
    act: command::pick_up(s, v.0),
});

/// Put `item` from the actor's `Inventory` down on their tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Drop {
    pub actor: Entity,
    pub item: Entity,
}
plain!(Drop, DropRules, "Drop", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::DROP),
    act: command::drop_item(s, v.actor, v.item),
});

/// Move `item` from the actor's `Inventory` onto a body part: `part`, or the
/// first that fits. Whatever was there goes back to the inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Equip {
    pub actor: Entity,
    pub item: Entity,
    pub part: Option<u32>,
}
plain!(Equip, EquipRules, "Equip", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::EQUIP),
    act: crate::equipment::equip(s, v.actor, v.item, v.part),
});

/// Move an equipped `item` back into the actor's `Inventory`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unequip {
    pub actor: Entity,
    pub item: Entity,
}
plain!(Unequip, UnequipRules, "Unequip", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::UNEQUIP),
    act: crate::equipment::unequip(s, v.actor, v.item),
});

/// Draw the wielded launcher: the next shot, if the draw holds (no step
/// between), is aimed (docs/plans/ranged.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Draw(pub Entity);
plain!(Draw, DrawRules, "Draw", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::DRAW),
    act: crate::ranged::draw(s, v.0),
});

/// Put `arrow` from the pack on the wielded launcher (a turn, even with a
/// quiver: a special arrow overrides the quiver, ADR 0013).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Nock {
    pub actor: Entity,
    pub arrow: Entity,
}
plain!(Nock, NockRules, "Nock", |v, s| {
    actor: v.actor,
    on: On::Item(v.arrow),
    who: [Some(v.actor), Some(v.arrow)],
    cost: Some(cost::NOCK),
    act: crate::ammo::nock(s, v.actor, v.arrow),
});

/// Move loose ammunition from the pack into an equipped quiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Quiver {
    pub actor: Entity,
    pub arrow: Entity,
}
plain!(Quiver, QuiverRules, "Quiver", |v, s| {
    actor: v.actor,
    on: On::Item(v.arrow),
    who: [Some(v.actor), Some(v.arrow)],
    cost: Some(cost::QUIVER),
    act: crate::ammo::quiver(s, v.actor, v.arrow),
});

/// `actor` studies `item`'s lesson (ADR 0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Study {
    pub actor: Entity,
    pub item: Entity,
}
plain!(Study, StudyRules, "Study", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::STUDY),
    act: crate::training::study(s, v.actor, v.item),
});

/// Make recipe `recipe` (an index into `Blueprints::recipes`), each slot from
/// its chosen material or, if none, the first that fits (`craft::ready`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Craft {
    pub actor: Entity,
    pub recipe: u32,
    pub inputs: [Option<Entity>; crate::craft::MAX_SLOTS],
}
plain!(Craft, "Craft", |v, s| {
    actor: v.actor,
    on: On::Nothing,
    who: [Some(v.actor), None],
    cost: Some(cost::CRAFT),
    act: crate::craft::craft(s, v.actor, v.recipe, v.inputs),
});

/// `actor` takes `item` apart (`craft::salvage`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Salvage {
    pub actor: Entity,
    pub item: Entity,
}
plain!(Salvage, "Salvage", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::SALVAGE),
    act: crate::craft::salvage(s, v.actor, v.item),
});

/// Close an open door beside the actor (`command::close_door`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Close(pub Entity);
plain!(Close, CloseRules, "Close", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::CLOSE),
    act: command::close_door(s, v.0),
});

/// Forced into a chasm (`command::fall`): a consequence of a shove.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fall(pub Entity);
plain!(Fall, FallRules, "Fall", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
    act: command::fall(s, v.0),
});

/// Forced into deep water (`command::sink`): a consequence of a shove.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sink(pub Entity);
plain!(Sink, SinkRules, "Sink", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
    act: command::sink(s, v.0),
});

/// Start or stop sprinting (`sprint::toggle`). Free: the steps pay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sprint(pub Entity);
plain!(Sprint, SprintRules, "Sprint", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
    act: crate::sprint::toggle(s, v.0),
});

/// Douse the held light, or light it again (`light::douse`). A turn each;
/// `reject_input` refuses it when nothing held gives light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Douse(pub Entity);
plain!(Douse, DouseRules, "Douse", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::LIGHT),
    act: crate::light::douse(s, v.0),
});

/// `actor` wakes from sleep (`sleep::wake`): it perceived an enemy, a fellow
/// raised the alarm, or, `harmed`, something was aimed at it. It ends `Dozing`,
/// a fact in the world, so a part can refuse it. Free, and it acts on itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wake {
    pub actor: Entity,
    pub harmed: bool,
}
plain!(Wake, WakeRules, "Wake", |v, s| {
    actor: v.actor,
    on: On::Nothing,
    who: [Some(v.actor), None],
    cost: None,
    act: crate::sleep::wake(s, v.actor, v.harmed),
});

/// Take the stairs down to the next floor (`dive::descend`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Descend(pub Entity);
plain!(Descend, DescendRules, "Descend", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::STAIRS),
    act: crate::dive::descend(s, v.0),
});

/// Start a dive at camp's entrance on `floor`: floor 1 or a landing held there (`fix::starts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Start {
    pub actor: Entity,
    pub floor: u32,
}
plain!(Start, StartRules, "Start", |v, s| {
    actor: v.actor,
    on: On::Nothing,
    who: [Some(v.actor), None],
    cost: Some(cost::STAIRS),
    act: crate::dive::descend_to(s, v.actor, v.floor),
});

/// Fix a hold on the way-landing the actor stands on (`fix::fix`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fix {
    pub actor: Entity,
    pub item: Entity,
}
plain!(Fix, FixRules, "Fix", |v, s| {
    actor: v.actor,
    on: On::Item(v.item),
    who: [Some(v.actor), Some(v.item)],
    cost: Some(cost::DROP),
    act: crate::fix::fix(s, v.actor, v.item),
});

/// Take the stairs up, back to camp (`dive::ascend`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ascend(pub Entity);
plain!(Ascend, AscendRules, "Ascend", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: Some(cost::STAIRS),
    act: crate::dive::ascend(s, v.0),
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
plain!(Recharge, RechargeRules, "Recharge", |v, s| {
    actor: v.spell,
    on: On::Nothing,
    who: [Some(v.spell), None],
    cost: None,
    act: crate::spell::recharge(s, v.spell, v.duration),
});

/// `item`, which `holder` carries, is used up (a read scroll).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UseUp {
    pub holder: Entity,
    pub item: Entity,
}
plain!(UseUp, UseUpRules, "UseUp", |v, s| {
    actor: v.holder,
    on: On::Item(v.item),
    who: [Some(v.holder), Some(v.item)],
    cost: None,
    act: command::use_up(s, v.holder, v.item),
});

/// `entity` dies (`command::die`): pushed by the `Damage` that killed it, a
/// fall or a drowning. The player is marked `Dead` and kept; the rest despawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Die {
    pub entity: Entity,
}
plain!(Die, DieRules, "Die", |v, s| {
    actor: v.entity,
    on: On::Nothing,
    who: [Some(v.entity), None],
    cost: None,
    act: command::die(s, v.entity),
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
plain!(Ride, RideRules, "Ride", |v, s| {
    actor: v.actor,
    on: On::Creature(v.target),
    who: [Some(v.actor), Some(v.target)],
    cost: None,
    act: crate::technique::ride(s, v.actor, v.target, v.rider),
});

/// Take `amount` from `caster`'s mana pool (`spell::spend_mana`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SpendMana {
    pub caster: Entity,
    pub amount: u32,
}
plain!(SpendMana, SpendManaRules, "SpendMana", |v, s| {
    actor: v.caster,
    on: On::Nothing,
    who: [Some(v.caster), None],
    cost: None,
    act: crate::spell::spend_mana(s, v.caster, v.amount),
});

/// Bank `amount` heat on `caster` (`spell::add_heat`), venting it as a fire
/// backlash if that crosses the limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AddHeat {
    pub caster: Entity,
    pub amount: u32,
}
plain!(AddHeat, AddHeatRules, "AddHeat", |v, s| {
    actor: v.caster,
    on: On::Nothing,
    who: [Some(v.caster), None],
    cost: None,
    act: crate::spell::add_heat(s, v.caster, v.amount),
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
plain!(Regenerate, RegenerateRules, "Regenerate", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
    act: crate::rest::regenerate(s, v.0),
});

/// A laid thing's `Lasts` is due (`laid::last_out`): the thing is its actor,
/// and the scheduler's, so it costs no one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LastOut(pub Entity);
plain!(LastOut, LastOutRules, "LastOut", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
    act: crate::laid::last_out(s, v.0),
});

/// A summon leaves: its binding ran out or its owner died. Despawned with
/// what it holds, like a death but without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Dismiss(pub Entity);
plain!(Dismiss, DismissRules, "Dismiss", |v, s| {
    actor: v.0,
    on: On::Nothing,
    who: [Some(v.0), None],
    cost: None,
    act: command::dismiss(s, v.0),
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

impl From<ExpireEffect> for command::Command {
    fn from(verb: ExpireEffect) -> Self {
        command::Command::ExpireEffect(verb, None)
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
