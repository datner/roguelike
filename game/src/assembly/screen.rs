use crate::ammo;
use crate::entity::Position;
use crate::equipment;
use crate::grammar::Subject;
use crate::map::Tile;
use crate::ranged::{self, Fire, Throw};
use crate::spell;
use crate::state::GameState;
use crate::verbs::{
    Ascend, Close, Craft, Descend, Douse, Draw, Equip, Fix, Nock, PickUp, Quiver, Salvage, Sprint,
    Start, Unequip,
};

use super::movement::{
    Move, closable, destination, fightable_at, floor_items_under, is_wall, log_wall_bump,
    thing_blocks,
};
use crate::command::Command;

/// Screens the player's input before it becomes an action. A move into a
/// wall (any wall, seen or not, for now), a pick-up with nothing to take,
/// or an equip or unequip that can't happen is refused with a message: nothing is queued, no energy is spent and no
/// time passes. Returns whether the input was refused.
pub(crate) fn reject_input(state: &mut GameState, command: &Command) -> bool {
    match *command {
        Command::Move(Move { actor: entity, dir }, _) => {
            let Some(to) = destination(state, entity, dir) else {
                return false;
            };
            if is_wall(state, to) {
                log_wall_bump(state, entity, to);
            } else if thing_blocks(state, to) {
                // A fixture or other blocking thing: refused like a wall, for free.
                let mover = Subject::of(state.reads(), entity);
                state
                    .log
                    .push(format!("Something blocks {} way.", mover.possessive()));
            } else if crate::sprint::is_sprinting(state, entity) && fightable_at(state, entity, to)
            {
                state.log.push("You can't attack while sprinting.");
            } else {
                return false;
            }
        }
        Command::Sprint(Sprint(entity), _) => {
            let Some(why) = crate::sprint::refusal(state, entity) else {
                return false;
            };
            state.log.push(why);
        }
        Command::Douse(Douse(entity), _) => {
            if crate::fov::light_item(state.reads(), entity).is_some() {
                return false;
            }
            state.log.push("You hold no light.");
        }
        Command::Close(Close(entity), _) => {
            if closable(state, entity).is_some() {
                return false;
            }
            state.log.push("There is no open door beside you to close.");
        }
        Command::PickUp(PickUp(entity), _) => {
            if !floor_items_under(state, entity).is_empty() {
                return false;
            }
            state.log.push("There is nothing here to pick up.");
        }
        Command::Sell(crate::verbs::Sell { actor, item }, _) => {
            match crate::base::prosperity::sellable(state, actor, item) {
                Ok(_) => return false,
                Err(why) => state.log.push(why),
            }
        }
        Command::Deliver(crate::verbs::Deliver { actor, item }, _) => {
            match crate::base::prosperity::deliverable(state, actor, item) {
                Ok(_) => return false,
                Err(why) => state.log.push(why),
            }
        }
        Command::Deposit(crate::verbs::Deposit { actor, item }, _) => {
            match crate::base::prosperity::depositable(state, actor, item) {
                Ok(_) => return false,
                Err(why) => why.tell(state),
            }
        }
        Command::Claim(crate::verbs::Claim { actor, item }, _) => {
            match crate::base::prosperity::claimable(state, actor, item) {
                Ok(()) => return false,
                Err(why) => why.tell(state),
            }
        }
        Command::Salvage(Salvage { actor, item }, _) => {
            match crate::craft::salvageable(state, actor, item) {
                Ok(()) => return false,
                Err(why) => state.log.push(why),
            }
        }
        Command::Craft(
            Craft {
                actor,
                recipe,
                inputs,
            },
            _,
        ) => match crate::craft::ready(state, actor, recipe, inputs) {
            Ok(_) => return false,
            Err(why) => state.log.push(why),
        },
        Command::Descend(Descend(entity), _) | Command::Ascend(Ascend(entity), _) => {
            let (stairs, refusal) = match *command {
                Command::Descend(..) => (Tile::StairsDown, "There are no stairs down here."),
                _ => (Tile::StairsUp, "There are no stairs up here."),
            };
            let on_stairs = state.part::<Position>(entity).is_some_and(|at| {
                let here = state.board.terrain.get(at.x, at.y);
                here == Some(&stairs) || (stairs == Tile::StairsUp && here == Some(&Tile::Rope))
            });
            if on_stairs {
                if matches!(*command, Command::Descend(..))
                    && let Some(why) = crate::dive::fixed_entrance_refusal(state, entity)
                {
                    state.log.push(why);
                    return true;
                }
                return false;
            }
            state.log.push(refusal);
        }
        Command::Tend(crate::verbs::Tend { actor, .. }, _) => {
            let Some(why) = crate::remains::refusal(state, actor) else {
                return false;
            };
            state.log.push(why);
        }
        Command::Fix(Fix { actor, item }, _) => {
            let Some(why) = crate::fix::refusal(state, actor, item) else {
                return false;
            };
            state.log.push(why);
        }
        Command::Start(Start { actor, floor }, _) => {
            let Some(dungeon) = crate::fix::entrance(state) else {
                state.log.push("These stairs lead nowhere.");
                return true;
            };
            if !crate::fix::starts(state, &dungeon).contains(&floor) {
                state.log.push("You hold no landing there.");
            } else if let Some(why) = crate::dive::fixed_entrance_refusal(state, actor) {
                state.log.push(why);
            } else {
                return false;
            }
        }
        Command::ClimbDown(verb, _) => {
            let Some(why) =
                crate::action::preview::<_, crate::climb::ClimbDownRules>(state, verb).refused
            else {
                return false;
            };
            let words = state.blueprints.reasons().words(why.reason, "", "");
            state.log.push(words);
        }
        Command::Equip(Equip { actor, item, part }, _) => {
            let Err(message) = equipment::plan_equip(state, actor, item, part) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Unequip(Unequip { actor, item }, _) => {
            let Err(message) = equipment::check_unequip(state, actor, item) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Throw(Throw { actor, item, at }, _) => {
            let Err(message) = ranged::check_throw(state, actor, item, at) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Cast(spell::Cast { actor, spell, at }, _) => {
            let Err(message) = spell::check_cast(state, actor, spell, at) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Perform(
            crate::technique::Perform {
                actor,
                technique,
                at,
            },
            _,
        ) => {
            let verb = crate::technique::Perform {
                actor,
                technique,
                at,
            };
            let Some(why) =
                crate::action::preview::<_, crate::technique::PerformRules>(state, verb).refused
            else {
                return false;
            };
            // The same world the Consider read, so `refusal` finds what it did;
            // a part's own refusal has no `Refusal`, only its reason.
            let message = match crate::technique::refusal(state, actor, technique, at) {
                Some(refusal) => refusal.words(state, technique),
                None => {
                    let with = crate::technique::name(state.reads(), technique);
                    state.blueprints.reasons().words(why.reason, &with, "")
                }
            };
            state.log.push(message);
        }
        Command::Fire(Fire { actor, at }, _) => {
            let Err(message) = ranged::check_fire(state, actor, at) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Draw(Draw(actor), _) => {
            let Err(message) = ranged::ready_fire(state, actor).map(|_| ()) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Nock(Nock { actor, arrow }, _) => {
            let Err(message) = ammo::check_nock(state, actor, arrow) else {
                return false;
            };
            state.log.push(message);
        }
        Command::Quiver(Quiver { actor, arrow }, _) => {
            let Err(message) = ammo::check_quiver(state, actor, arrow) else {
                return false;
            };
            state.log.push(message);
        }
        _ => return false,
    }
    true
}
