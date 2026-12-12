//! The keys worth naming now, for the status line. `front` names the action and its verb; the frontend turns the action into the label of whatever key it bound to it, so no key lives here.

use game::{InputEvent, Underfoot};

use crate::input::{AimInput, Input, NoticeInput, OverlayInput, SceneInput};
use crate::session::Mode;

/// The most prompts the status line is offered.
pub const MOST: usize = 4;

/// One key worth pressing now: `action` is what the frontend finds the key of, `verb` what to call it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prompt {
    pub action: Input,
    pub verb: &'static str,
}

const fn prompt(action: Input, verb: &'static str) -> Prompt {
    Prompt { action, verb }
}

const fn game(event: InputEvent, verb: &'static str) -> Prompt {
    prompt(Input::Game(event), verb)
}

/// At most `MOST`, most useful first, chosen from the mode and from what is true where the player stands. In play, `help` is always among them: it is dropped last, so what is dropped is the least useful.
pub fn prompts(mode: &Mode, here: &Underfoot, dead: bool) -> Vec<Prompt> {
    if dead {
        return Vec::new();
    }
    match mode {
        Mode::Play => play(here),
        Mode::Aim(_) => cursor("take the shot"),
        Mode::Look(_) => cursor("walk there"),
        Mode::Help { .. } => vec![prompt(Input::List(OverlayInput::Close), "close")],
        Mode::Scene(_) => vec![
            prompt(Input::Scene(SceneInput::Continue), "continue"),
            prompt(Input::Scene(SceneInput::Skip), "skip"),
        ],
        Mode::Notice(_) => vec![
            prompt(Input::Notice(NoticeInput::Finish), "put away"),
            prompt(Input::Notice(NoticeInput::Dismiss), "dismiss"),
        ],
        _ => vec![
            prompt(Input::List(OverlayInput::Select), "choose"),
            prompt(Input::List(OverlayInput::Close), "close"),
        ],
    }
}

fn cursor(confirm: &'static str) -> Vec<Prompt> {
    vec![
        prompt(Input::Cursor(AimInput::Confirm), confirm),
        prompt(Input::Cursor(AimInput::Next), "next"),
        prompt(Input::Cursor(AimInput::Cancel), "stop"),
    ]
}

fn play(here: &Underfoot) -> Vec<Prompt> {
    let mut out = Vec::new();
    if here.stairs_down {
        out.push(game(
            InputEvent::Descend,
            if here.entrance { "enter" } else { "descend" },
        ));
    }
    if here.stairs_up {
        out.push(game(InputEvent::Ascend, "climb"));
    }
    if here.item {
        out.push(game(InputEvent::PickUp, "pick up"));
    }
    if here.at_camp && !here.entrance {
        out.push(game(InputEvent::WaitForPhase, "wait for a phase"));
    }
    if !here.hostile_in_view && !here.at_camp {
        out.push(game(InputEvent::Explore, "explore"));
    }
    out.push(game(InputEvent::Look, "look"));
    // Help is the last to go: cut what comes before it.
    out.truncate(MOST - 1);
    out.push(game(InputEvent::Help, "help"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here() -> Underfoot {
        Underfoot {
            stairs_down: false,
            stairs_up: false,
            entrance: false,
            item: false,
            hostile_in_view: false,
            at_camp: false,
        }
    }

    #[test]
    fn stairs_come_before_an_item_and_help_always_stays() {
        let prompts = play(&Underfoot {
            stairs_down: true,
            item: true,
            hostile_in_view: true,
            ..here()
        });
        assert_eq!(prompts[0].action, Input::Game(InputEvent::Descend));
        assert_eq!(prompts[1].action, Input::Game(InputEvent::PickUp));
        assert_eq!(prompts.len(), MOST);
        assert_eq!(prompts[MOST - 1].action, Input::Game(InputEvent::Help));
    }

    #[test]
    fn a_hostile_in_view_leaves_out_explore_and_nothing_to_do_says_it() {
        let hostile = play(&Underfoot {
            hostile_in_view: true,
            ..here()
        });
        assert!(
            !hostile
                .iter()
                .any(|p| p.action == Input::Game(InputEvent::Explore))
        );
        let quiet = play(&here());
        assert_eq!(quiet[0].action, Input::Game(InputEvent::Explore));
    }

    #[test]
    fn nothing_is_offered_when_dead() {
        assert!(prompts(&Mode::Play, &here(), true).is_empty());
    }
}
