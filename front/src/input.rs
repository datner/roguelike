//! What a frontend sends a `Session` or `Menu`, once its own key bindings have decided what a key means. Each mode reads one of these; `Mode::keys` says which.

use game::{Dir, InputEvent};

/// Input while a list is up: the hovering panel (`overlay`) or a chooser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayInput {
    Up,
    Down,
    Select,
    Drop,
    /// Nock the selected arrow on the wielded bow.
    Nock,
    /// Put the selected arrow in an equipped quiver.
    Quiver,
    /// Study the selected item's lesson.
    Study,
    /// Take the selected item apart.
    Salvage,
    /// Sell the selected item at the inn, at camp.
    Sell,
    /// Deliver the selected item to the building site beside you, at camp.
    Deliver,
    /// Put the selected item in your box at the inn, at camp.
    Deposit,
    /// Give up the selected tally at the inn for its box.
    Claim,
    /// Use the selected item on the spot (a rope, beside a chasm).
    Use,
    Close,
    /// Show the inventory view, or close if it is showing.
    Inventory,
    /// Show the equipment view, or close if it is showing.
    Equipment,
    /// Show the skills view, or close if it is showing.
    Skills,
    /// Show the styles view, or close if it is showing.
    Styles,
    SwitchTab,
    /// The tab before this one.
    PreviousTab,
    /// Focus this row of the list: a pointer on it.
    Focus(usize),
    /// The previous or next choice for the selected row (a slot's material).
    Left,
    Right,
    /// Make as many as the materials allow, as a run.
    Batch,
    /// The first row of the section before or after this row's (the
    /// inventory's).
    PreviousSection,
    NextSection,
}

/// Input while a cursor is on the map: aiming or looking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AimInput {
    /// Nudge the cursor one tile.
    Move(Dir),
    /// Jump to the next or previous target in view.
    Next,
    Previous,
    /// Put the cursor on this world tile: a pointer hovering the map.
    Set((i32, i32)),
    Confirm,
    /// `f` again while aiming a launcher shot: the same as `Confirm`; any other shot ignores it.
    Fire,
    Cancel,
}

/// Input while the camp's scene plays (`session::Mode::Scene`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneInput {
    /// On to the next beat; after the last, play.
    Continue,
    /// Straight to play.
    Skip,
}

/// Input while a notice is up (`session::Mode::Notice`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeInput {
    /// Any key: finishes the words while they type (the frontend's), then puts it away.
    Finish,
    /// Puts it away at once.
    Dismiss,
}

/// Title-menu input. Menus are a frontend concern, so this never reaches `game`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuInput {
    Up,
    Down,
    Select,
    Back,
    Delete,
    Rename,
    Char(char),
    Backspace,
    /// Changes a new character's pronoun while naming them.
    Pronoun,
}

/// Input to a `Session`, already mapped by the frontend for the current
/// mode (`Mode::keys`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Game(InputEvent),
    List(OverlayInput),
    Cursor(AimInput),
    Scene(SceneInput),
    Notice(NoticeInput),
    /// Walk to this known world tile: a pointer clicking the map.
    TravelTo((i32, i32)),
    /// Any key at all: what the game-over screen waits for.
    Any,
}
