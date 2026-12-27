//! Resolving the player's input (ADR 0001): what a `PlayerAction` names (an
//! item by its reference, a spell, a technique, a style) found among what the
//! player has, and the command it asks for. Kept apart from `time`, which only
//! schedules: the scheduler need not know crafting's slots or which styles
//! the player knows.

use hecs::Entity;

use crate::command::{Command, Move, Wait};
use crate::equipment::equipped;
use crate::input::PlayerAction;
use crate::state::GameState;
use crate::view::{carried, castable, held};

/// Whether the wait key draws instead: a ready launcher, a hostile in view,
/// and the player not already drawn.
fn waiting_draws(state: &GameState) -> bool {
    crate::ranged::ready_fire(state, state.player()).is_ok()
        && !crate::ranged::drawn(state, state.player())
        && !crate::ai::sighted(state).is_empty()
}

/// `item` among `things`, or `not` logged and `None`: the one shape every item
/// a player action names goes through.
fn find_or(
    state: &mut GameState,
    item: crate::view::ItemRef,
    things: Vec<Entity>,
    not: &str,
) -> Option<Entity> {
    let found = item.find(state.reads(), &things);
    if found.is_none() {
        state.log.push(not);
    }
    found
}

/// The command `action` asks of the player, or `None` with the reason
/// logged when it names something the player does not have or know.
pub(crate) fn command(state: &mut GameState, action: PlayerAction) -> Option<Command> {
    let player = state.player();
    let command = match action {
        PlayerAction::Move(dir) => Command::from(Move { actor: player, dir }),
        // Holding still with a bow is aiming (docs/plans/ranged.md): the wait key
        // draws when a launcher is ready, a hostile is in view and no draw holds.
        PlayerAction::Wait if waiting_draws(state) => Command::from(crate::verbs::Draw(player)),
        PlayerAction::Wait => Command::from(Wait { actor: player }),
        PlayerAction::Draw => Command::from(crate::verbs::Draw(player)),
        PlayerAction::PickUp => Command::from(crate::verbs::PickUp(player)),
        PlayerAction::Drop(item) => {
            let item = find_or(state, item, carried(state), "You do not carry that.")?;
            Command::from(crate::verbs::Drop {
                actor: player,
                item,
            })
        }
        PlayerAction::Equip { item, part } => {
            let item = find_or(state, item, carried(state), "You do not carry that.")?;
            Command::from(crate::verbs::Equip {
                actor: player,
                item,
                part,
            })
        }
        PlayerAction::Unequip(item) => {
            let worn: Vec<_> = equipped(state.reads(), player)
                .into_iter()
                .map(|(item, _)| item)
                .collect();
            let item = find_or(state, item, worn, "You do not have that equipped.")?;
            Command::from(crate::verbs::Unequip {
                actor: player,
                item,
            })
        }
        PlayerAction::Fire { at } => crate::ranged::Fire { actor: player, at }.into(),
        PlayerAction::Nock(arrow) | PlayerAction::Quiver(arrow) => {
            let found = find_or(state, arrow, carried(state), "You do not carry that.")?;
            if matches!(action, PlayerAction::Nock(_)) {
                Command::from(crate::verbs::Nock {
                    actor: player,
                    arrow: found,
                })
            } else {
                Command::from(crate::verbs::Quiver {
                    actor: player,
                    arrow: found,
                })
            }
        }
        PlayerAction::Cast { spell, at } => {
            let spell = find_or(state, spell, castable(state), "You don't know that spell.")?;
            Command::from(crate::spell::Cast {
                actor: player,
                spell,
                at,
            })
        }
        PlayerAction::Perform { technique, at } => {
            let known = crate::technique::known(state.reads(), player);
            let technique = find_or(state, technique, known, "You don't know that technique.")?;
            Command::from(crate::technique::Perform {
                actor: player,
                technique,
                at,
            })
        }
        PlayerAction::Study(item) => {
            let item = find_or(state, item, carried(state), "You do not carry that.")?;
            Command::from(crate::verbs::Study {
                actor: player,
                item,
            })
        }
        PlayerAction::Salvage(item) => {
            let item = find_or(state, item, carried(state), "You do not carry that.")?;
            Command::from(crate::verbs::Salvage {
                actor: player,
                item,
            })
        }
        PlayerAction::Sell(item) => {
            let item = find_or(state, item, carried(state), "You do not carry that.")?;
            Command::from(crate::verbs::Sell {
                actor: player,
                item,
            })
        }
        PlayerAction::Deliver(item) => {
            let item = find_or(state, item, carried(state), "You do not carry that.")?;
            Command::from(crate::verbs::Deliver {
                actor: player,
                item,
            })
        }
        PlayerAction::Deposit(item) => {
            let item = find_or(state, item, carried(state), "You do not carry that.")?;
            Command::from(crate::verbs::Deposit {
                actor: player,
                item,
            })
        }
        PlayerAction::Claim(item) => {
            let item = find_or(state, item, carried(state), "You do not carry that.")?;
            Command::from(crate::verbs::Claim {
                actor: player,
                item,
            })
        }
        PlayerAction::Use(item) => {
            let item = find_or(state, item, carried(state), "You do not carry that.")?;
            if state
                .entity(item)
                .is_some_and(|e| e.has::<crate::entity::Hold>())
            {
                return Some(Command::from(crate::verbs::Fix {
                    actor: player,
                    item,
                }));
            }
            if !state
                .entity(item)
                .is_some_and(|e| e.has::<crate::entity::Descends>())
            {
                state.log.push("You can't use that.");
                return None;
            }
            Command::from(crate::climb::ClimbDown {
                actor: player,
                item,
            })
        }
        PlayerAction::Craft { recipe, inputs } => {
            let mut found = [None; crate::craft::MAX_SLOTS];
            for (slot, choice) in found.iter_mut().zip(inputs) {
                let Some(choice) = choice else { continue };
                let thing = find_or(state, choice, carried(state), "You do not carry that.")?;
                *slot = Some(thing);
            }
            Command::from(crate::verbs::Craft {
                actor: player,
                recipe,
                inputs: found,
            })
        }
        PlayerAction::Close => Command::from(crate::verbs::Close(player)),
        PlayerAction::Sprint => Command::from(crate::verbs::Sprint(player)),
        PlayerAction::Light => Command::from(crate::verbs::Douse(player)),
        PlayerAction::Descend => Command::from(crate::verbs::Descend(player)),
        PlayerAction::Start(floor) => Command::from(crate::verbs::Start {
            actor: player,
            floor,
        }),
        PlayerAction::Ascend => Command::from(crate::verbs::Ascend(player)),
        PlayerAction::Tend(choice) => Command::from(crate::verbs::Tend {
            actor: player,
            choice,
        }),
        PlayerAction::FollowStyle(style) => {
            let known = crate::style::known(state.reads(), player);
            let style = find_or(state, style, known, "You know no such style.")?;
            Command::from(crate::verbs::FollowStyle {
                actor: player,
                style,
            })
        }
        PlayerAction::Throw { item, at } => {
            let item = find_or(state, item, held(state), "You do not have that.")?;
            crate::ranged::Throw {
                actor: player,
                item,
                at,
            }
            .into()
        }
    };
    Some(command)
}
