//! The verb payloads: what each action carries (ADR 0037).
//!
//! They live in `base` now (docs/plans/game-split.md). This module keeps the old
//! path.

pub(crate) use crate::base::verbs::*;

use crate::action::rules_with_act;
use crate::command;

rules_with_act!(PickUpRules for PickUp, |v, s, _action| {
command::pick_up(s, v.0)
});

rules_with_act!(DropRules for Drop, |v, s, _action| {
command::drop_item(s, v.actor, v.item)
});

rules_with_act!(StudyRules for Study, |v, s, _action| {
crate::training::study(s, v.actor, v.item)
});

rules_with_act!(SellRules for Sell, |v, s, _action| {
crate::base::prosperity::sell(s, v.actor, v.item)
});

rules_with_act!(DeliverRules for Deliver, |v, s, _action| {
crate::base::prosperity::deliver(s, v.actor, v.item)
});

rules_with_act!(DepositRules for Deposit, |v, s, _action| {
crate::base::prosperity::deposit(s, v.actor, v.item)
});

rules_with_act!(ClaimRules for Claim, |v, s, _action| {
crate::base::prosperity::claim(s, v.actor, v.item)
});

rules_with_act!(CloseRules for Close, |v, s, _action| {
command::close_door(s, v.0)
});

rules_with_act!(FallRules for Fall, |v, s, _action| {
command::fall(s, v.0)
});

rules_with_act!(SinkRules for Sink, |v, s, _action| {
command::sink(s, v.0)
});

rules_with_act!(DescendRules for Descend, |v, s, _action| {
s.push(crate::command::Command::EnterFloor(crate::dive::FloorEntry::Next(v.0)))
});

rules_with_act!(StartRules for Start, |v, s, _action| {
s.push(crate::command::Command::EnterFloor(crate::dive::FloorEntry::Start { actor: v.actor, floor: v.floor }))
});

rules_with_act!(FixRules for Fix, |v, s, _action| {
crate::fix::fix(s, v.actor, v.item)
});

rules_with_act!(TendRules for Tend, |v, s, _action| {
crate::remains::tend(s, v.actor, v.choice)
});

rules_with_act!(AscendRules for Ascend, |v, s, _action| {
s.push(crate::command::Command::EnterFloor(crate::dive::FloorEntry::Camp(v.0)))
});

rules_with_act!(RechargeRules for Recharge, |v, s, _action| {
crate::spell::recharge_resolve(s, v.spell, v.duration)
});

rules_with_act!(UseUpRules for UseUp, |v, s, _action| {
command::use_up(s, v.holder, v.item)
});

rules_with_act!(DieRules for Die, |v, s, _action| {
command::die(s, v.entity)
});

rules_with_act!(RideRules for Ride, |v, s, _action| {
crate::technique::ride(s, v.actor, v.target, v.rider)
});

rules_with_act!(SpendManaRules for SpendMana, |v, s, _action| {
crate::spell::spend_mana_resolve(s, v.caster, v.amount)
});

rules_with_act!(AddHeatRules for AddHeat, |v, s, _action| {
crate::spell::add_heat_resolve(s, v.caster, v.amount)
});

rules_with_act!(LastOutRules for LastOut, |v, s, _action| {
crate::laid::last_out(s, v.0)
});

rules_with_act!(DismissRules for Dismiss, |v, s, _action| {
command::dismiss(s, v.0)
});
