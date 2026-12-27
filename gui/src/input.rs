//! Key bindings: the only place an egui key event becomes a `game::InputEvent` or a `front::input` value. Printable keys come from text events, so shifted symbols work on any layout.

use eframe::egui::{Event, Key};
use front::input::{AimInput, Input, MenuInput, NoticeInput, OverlayInput, SceneInput};
use game::{Dir, InputEvent};

/// One key press: a typed character, or a named key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Char(char),
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Tab,
    BackTab,
    Backspace,
    Delete,
    PageUp,
    PageDown,
    /// Shows sprites or glyphs: the window's own setting, no game key.
    F2,
    /// Turns every motion off or on: the window's own setting, no game key.
    F3,
    /// Mutes or unmutes the sound: the window's own setting, no game key.
    F4,
}

/// This frame's key presses, in order. Releases are ignored.
pub fn presses(events: &[Event]) -> Vec<Press> {
    let mut presses = Vec::new();
    for event in events {
        match event {
            Event::Text(text) => presses.extend(text.chars().map(Press::Char)),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => presses.extend(named(*key, modifiers.shift)),
            _ => {}
        }
    }
    presses
}

/// Whether this frame's key presses are all a held-down key's repeats: those
/// do not cut a blow's held frame, a fresh press does (docs/plans/motion.md,
/// Input never waits).
pub fn repeating(events: &[Event]) -> bool {
    let mut downs = events
        .iter()
        .filter_map(|event| match event {
            Event::Key {
                pressed: true,
                repeat,
                ..
            } => Some(*repeat),
            _ => None,
        })
        .peekable();
    downs.peek().is_some() && downs.all(|repeat| repeat)
}

/// Keys that type nothing; the rest arrive as text.
fn named(key: Key, shift: bool) -> Option<Press> {
    Some(match key {
        Key::ArrowUp => Press::Up,
        Key::ArrowDown => Press::Down,
        Key::ArrowLeft => Press::Left,
        Key::ArrowRight => Press::Right,
        Key::Enter => Press::Enter,
        Key::Escape => Press::Esc,
        Key::Tab if shift => Press::BackTab,
        Key::Tab => Press::Tab,
        Key::Backspace => Press::Backspace,
        Key::Delete => Press::Delete,
        Key::PageUp => Press::PageUp,
        Key::PageDown => Press::PageDown,
        Key::F2 => Press::F2,
        Key::F3 => Press::F3,
        Key::F4 => Press::F4,
        _ => return None,
    })
}

/// One key binding: the keys that do it, what it does, and a few words for
/// the help screen. The tables below are the one source of both the maps and
/// the help (docs/plans/first-hour.md, Decisions), so a key cannot move
/// without its help line moving.
pub struct Bind<A: 'static> {
    pub keys: &'static [Press],
    pub action: A,
    pub what: &'static str,
}

const fn bind<A>(keys: &'static [Press], action: A, what: &'static str) -> Bind<A> {
    Bind { keys, action, what }
}

use Press::{Char, Down, Left, Right, Up};

/// Playing: the map, no window open.
pub static GAME: &[Bind<InputEvent>] = &[
    bind(&[Up, Char('k')], InputEvent::Move(Dir::N), "step north"),
    bind(&[Down, Char('j')], InputEvent::Move(Dir::S), "step south"),
    bind(&[Left, Char('h')], InputEvent::Move(Dir::W), "step west"),
    bind(&[Right, Char('l')], InputEvent::Move(Dir::E), "step east"),
    bind(&[Char('y')], InputEvent::Move(Dir::NW), "step north-west"),
    bind(&[Char('u')], InputEvent::Move(Dir::NE), "step north-east"),
    bind(&[Char('b')], InputEvent::Move(Dir::SW), "step south-west"),
    bind(&[Char('n')], InputEvent::Move(Dir::SE), "step south-east"),
    bind(&[Char('.')], InputEvent::Wait, "wait a turn (draws a bow)"),
    bind(
        &[Char('x')],
        InputEvent::Explore,
        "explore on its own; again for the nooks",
    ),
    bind(
        &[Char('X')],
        InputEvent::CycleExploreItems,
        "change what explore does at items",
    ),
    bind(&[Char('>')], InputEvent::Descend, "take the stairs down"),
    bind(&[Char('<')], InputEvent::Ascend, "climb the stairs up"),
    bind(&[Char('R')], InputEvent::Rest, "rest until healed"),
    bind(&[Char('C')], InputEvent::Close, "close a door beside you"),
    bind(&[Char('Z')], InputEvent::Sprint, "start or stop sprinting"),
    bind(&[Char('L')], InputEvent::Light, "douse or light your light"),
    bind(&[Char('?')], InputEvent::Help, "this help"),
    bind(
        &[Char('/')],
        InputEvent::Why,
        "why the log's lines happened",
    ),
    bind(&[Char(';')], InputEvent::Look, "look around"),
    bind(
        &[Char('g'), Char(',')],
        InputEvent::PickUp,
        "pick up what is here",
    ),
    bind(&[Char('i')], InputEvent::Inventory, "inventory"),
    bind(&[Char('e')], InputEvent::Equipment, "equipment"),
    bind(&[Char('s')], InputEvent::Skills, "skills"),
    bind(&[Char('S')], InputEvent::Styles, "styles"),
    bind(&[Char('t')], InputEvent::Throw, "throw something"),
    bind(&[Char('f')], InputEvent::Fire, "fire the bow"),
    bind(&[Char('c')], InputEvent::Cast, "cast a spell"),
    bind(&[Char('a')], InputEvent::Techniques, "perform a technique"),
    bind(&[Char('m')], InputEvent::Craft, "make something"),
    bind(&[Press::PageUp], InputEvent::LogBack, "scroll the log back"),
    bind(
        &[Press::PageDown],
        InputEvent::LogForward,
        "scroll the log forward",
    ),
    bind(&[Char('q'), Press::Esc], InputEvent::Quit, "leave the game"),
];

/// A list or panel is open.
pub static LIST: &[Bind<OverlayInput>] = &[
    bind(&[Up, Char('k')], OverlayInput::Up, "previous row"),
    bind(&[Down, Char('j')], OverlayInput::Down, "next row"),
    bind(&[Left, Char('h')], OverlayInput::Left, "previous choice"),
    bind(&[Right, Char('l')], OverlayInput::Right, "next choice"),
    bind(&[Press::Enter], OverlayInput::Select, "choose the row"),
    bind(&[Press::Tab], OverlayInput::SwitchTab, "next view"),
    bind(
        &[Press::BackTab],
        OverlayInput::PreviousTab,
        "previous view",
    ),
    bind(
        &[Char('[')],
        OverlayInput::PreviousSection,
        "inventory: previous section",
    ),
    bind(
        &[Char(']')],
        OverlayInput::NextSection,
        "inventory: next section",
    ),
    bind(&[Char('d')], OverlayInput::Drop, "inventory: drop"),
    bind(&[Char('x')], OverlayInput::Salvage, "inventory: take apart"),
    bind(&[Char('u')], OverlayInput::Use, "inventory: use"),
    bind(&[Char('c')], OverlayInput::Sell, "inventory: sell for coin"),
    bind(
        &[Char('g')],
        OverlayInput::Deliver,
        "inventory: deliver to the site beside you",
    ),
    bind(
        &[Char('b')],
        OverlayInput::Deposit,
        "inventory: leave in your box at the inn",
    ),
    bind(
        &[Char('t')],
        OverlayInput::Claim,
        "inventory: give a tally for its box",
    ),
    bind(&[Char('n')], OverlayInput::Nock, "inventory: nock an arrow"),
    bind(
        &[Char('v')],
        OverlayInput::Quiver,
        "inventory: put an arrow in the quiver",
    ),
    bind(
        &[Char('r')],
        OverlayInput::Study,
        "inventory: study a manual",
    ),
    bind(
        &[Char('a')],
        OverlayInput::Batch,
        "recipes: make as many as fit",
    ),
    bind(&[Char('i')], OverlayInput::Inventory, "inventory view"),
    bind(&[Char('e')], OverlayInput::Equipment, "equipment view"),
    bind(&[Char('s')], OverlayInput::Skills, "skills view"),
    bind(&[Char('S')], OverlayInput::Styles, "styles view"),
    bind(&[Press::Esc, Char('q')], OverlayInput::Close, "close"),
];

/// A cursor is on the map: looking or aiming.
pub static CURSOR: &[Bind<AimInput>] = &[
    bind(&[Up, Char('k')], AimInput::Move(Dir::N), "move north"),
    bind(&[Down, Char('j')], AimInput::Move(Dir::S), "move south"),
    bind(&[Left, Char('h')], AimInput::Move(Dir::W), "move west"),
    bind(&[Right, Char('l')], AimInput::Move(Dir::E), "move east"),
    bind(&[Char('y')], AimInput::Move(Dir::NW), "move north-west"),
    bind(&[Char('u')], AimInput::Move(Dir::NE), "move north-east"),
    bind(&[Char('b')], AimInput::Move(Dir::SW), "move south-west"),
    bind(&[Char('n')], AimInput::Move(Dir::SE), "move south-east"),
    bind(&[Press::Tab], AimInput::Next, "next creature in view"),
    bind(
        &[Press::BackTab],
        AimInput::Previous,
        "previous creature in view",
    ),
    bind(
        &[Press::Enter, Char(' ')],
        AimInput::Confirm,
        "confirm: walk there, or take the shot",
    ),
    bind(&[Char('f')], AimInput::Fire, "fire"),
    bind(&[Press::Esc, Char('q')], AimInput::Cancel, "stop"),
];

/// The title menu (its text fields take every printable key as text).
pub static MENU: &[Bind<MenuInput>] = &[
    bind(&[Up, Char('k')], MenuInput::Up, "previous"),
    bind(&[Down, Char('j')], MenuInput::Down, "next"),
    bind(&[Press::Enter], MenuInput::Select, "choose"),
    bind(&[Press::Esc, Char('q')], MenuInput::Back, "back"),
    bind(
        &[Char('d'), Press::Delete],
        MenuInput::Delete,
        "load: delete a save",
    ),
    bind(&[Char('r')], MenuInput::Rename, "load: rename a save"),
];

fn lookup<A: Copy>(table: &[Bind<A>], press: Press) -> Option<A> {
    table
        .iter()
        .find(|bind| bind.keys.contains(&press))
        .map(|bind| bind.action)
}

pub fn map_game(press: Press) -> Option<InputEvent> {
    lookup(GAME, press)
}

pub fn map_list(press: Press) -> Option<OverlayInput> {
    lookup(LIST, press)
}

pub fn map_cursor(press: Press) -> Option<AimInput> {
    lookup(CURSOR, press)
}

/// While a scene plays every key moves it on, and Esc skips what is left.
pub fn map_scene(press: Press) -> SceneInput {
    match press {
        Press::Esc => SceneInput::Skip,
        _ => SceneInput::Continue,
    }
}

/// While a notice is up every key finishes it (the words, then the box), and
/// Esc puts it away at once.
pub fn map_notice(press: Press) -> NoticeInput {
    match press {
        Press::Esc => NoticeInput::Dismiss,
        _ => NoticeInput::Finish,
    }
}

/// `typing` is true while a text field has focus: every printable key is
/// then text, so `j` or `q` type a letter instead of navigating.
pub fn map_menu(press: Press, typing: bool) -> Option<MenuInput> {
    match press {
        Press::Backspace if typing => Some(MenuInput::Backspace),
        Press::Char(c) if typing => Some(MenuInput::Char(c)),
        Press::Tab if typing => Some(MenuInput::Pronoun),
        _ => lookup(MENU, press),
    }
}

/// How a key is named on the help screen.
pub fn label(press: Press) -> String {
    match press {
        Press::Char(' ') => "Space".into(),
        Press::Char(c) => c.to_string(),
        Press::Up => "↑".into(),
        Press::Down => "↓".into(),
        Press::Left => "←".into(),
        Press::Right => "→".into(),
        Press::Enter => "Enter".into(),
        Press::Esc => "Esc".into(),
        Press::Tab => "Tab".into(),
        Press::BackTab => "Shift-Tab".into(),
        Press::Backspace => "Backspace".into(),
        Press::Delete => "Del".into(),
        Press::PageUp => "PgUp".into(),
        Press::PageDown => "PgDn".into(),
        Press::F2 => "F2".into(),
        Press::F3 => "F3".into(),
        Press::F4 => "F4".into(),
    }
}

/// The label of the first key bound to `action`, looked up in the same tables
/// the maps and the help read: what the status line shows for a `Prompt`.
pub fn key_of(action: Input) -> Option<String> {
    fn first<A: PartialEq>(table: &[Bind<A>], action: A) -> Option<String> {
        let bind = table.iter().find(|bind| bind.action == action)?;
        bind.keys.first().map(|&key| label(key))
    }
    match action {
        Input::Game(event) => first(GAME, event),
        Input::List(input) => first(LIST, input),
        Input::Cursor(input) => first(CURSOR, input),
        // Any key continues, so no one key is named.
        Input::Scene(SceneInput::Continue) => Some("any key".into()),
        Input::Scene(SceneInput::Skip) => Some(label(Press::Esc)),
        Input::Notice(NoticeInput::Finish) => Some("any key".into()),
        Input::Notice(NoticeInput::Dismiss) => Some(label(Press::Esc)),
        Input::TravelTo(_) | Input::Any => None,
    }
}

/// The help screen's rows, by mode: a heading, then a line per binding with
/// its keys and what it does.
pub fn help() -> Vec<HelpRow> {
    fn section<A>(rows: &mut Vec<HelpRow>, title: &'static str, table: &[Bind<A>]) {
        rows.push(HelpRow::Heading(title));
        rows.extend(table.iter().map(|bind| {
            HelpRow::Key {
                keys: bind
                    .keys
                    .iter()
                    .map(|&key| label(key))
                    .collect::<Vec<_>>()
                    .join(" "),
                what: bind.what,
            }
        }));
    }
    let mut rows = Vec::new();
    section(&mut rows, "Playing", GAME);
    rows.push(HelpRow::Key {
        keys: "F2".into(),
        what: "window: glyphs or sprites",
    });
    rows.push(HelpRow::Key {
        keys: "F3".into(),
        what: "window: motion off or on",
    });
    rows.push(HelpRow::Key {
        keys: "F4".into(),
        what: "window: sound off or on",
    });
    section(&mut rows, "In a list or panel", LIST);
    section(&mut rows, "With a cursor (looking, aiming)", CURSOR);
    // `map_scene` has no table: every key but one does the same.
    rows.push(HelpRow::Heading("While a scene plays"));
    rows.push(HelpRow::Key {
        keys: "any key".into(),
        what: "finish the line, then the next",
    });
    rows.push(HelpRow::Key {
        keys: label(Press::Esc),
        what: "skip the scene",
    });
    rows.push(HelpRow::Heading("While a notice is up"));
    rows.push(HelpRow::Key {
        keys: "any key".into(),
        what: "finish the words, then put it away",
    });
    rows.push(HelpRow::Key {
        keys: label(Press::Esc),
        what: "put the notice away",
    });
    section(&mut rows, "On the title menu", MENU);
    rows
}

/// One line of the help screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelpRow {
    Heading(&'static str),
    Key { keys: String, what: &'static str },
}

#[cfg(test)]
mod tests {
    use eframe::egui::Modifiers;

    use super::*;

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn page_keys_scroll_the_log() {
        let events = [
            key(Key::PageUp, Modifiers::NONE),
            key(Key::PageDown, Modifiers::NONE),
        ];
        let got: Vec<_> = presses(&events).into_iter().map(map_game).collect();
        assert_eq!(
            got,
            [Some(InputEvent::LogBack), Some(InputEvent::LogForward)]
        );
    }

    #[test]
    fn text_gives_characters_and_named_keys_the_rest() {
        let events = [
            key(Key::X, Modifiers::SHIFT),
            Event::Text("X".into()),
            key(Key::Tab, Modifiers::SHIFT),
            key(Key::Escape, Modifiers::NONE),
            Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ];
        assert_eq!(
            presses(&events),
            [Press::Char('X'), Press::BackTab, Press::Esc]
        );
    }

    #[test]
    fn game_keys_match_the_terminal() {
        let cases = [
            (Press::Char('k'), InputEvent::Move(Dir::N)),
            (Press::Down, InputEvent::Move(Dir::S)),
            (Press::Char('y'), InputEvent::Move(Dir::NW)),
            (Press::Char('n'), InputEvent::Move(Dir::SE)),
            (Press::Char('.'), InputEvent::Wait),
            (Press::Char(','), InputEvent::PickUp),
            (Press::Char(';'), InputEvent::Look),
            (Press::Char('x'), InputEvent::Explore),
            (Press::Char('X'), InputEvent::CycleExploreItems),
            (Press::Char('?'), InputEvent::Help),
            (Press::Char('/'), InputEvent::Why),
            (Press::Char('S'), InputEvent::Styles),
            (Press::Char('>'), InputEvent::Descend),
            (Press::Char('<'), InputEvent::Ascend),
            (Press::Char('c'), InputEvent::Cast),
            (Press::Esc, InputEvent::Quit),
        ];
        for (press, event) in cases {
            assert_eq!(map_game(press), Some(event), "{press:?}");
        }
        assert_eq!(map_game(Press::Enter), None);
    }

    /// Every key a mode maps appears in the help rows of that mode, with a
    /// line saying what it does: the check that keeps help from going stale.
    #[test]
    fn every_bound_key_is_in_the_help() {
        let mut presses: Vec<Press> = (' '..='~').map(Press::Char).collect();
        presses.extend([
            Press::Up,
            Press::Down,
            Press::Left,
            Press::Right,
            Press::Enter,
            Press::Esc,
            Press::Tab,
            Press::BackTab,
            Press::Delete,
        ]);
        let rows = help();
        let listed = |section: &str, press: Press| {
            let mut in_section = false;
            rows.iter().any(|row| match row {
                HelpRow::Heading(title) => {
                    in_section = *title == section;
                    false
                }
                HelpRow::Key { keys, what } => {
                    in_section && !what.is_empty() && keys.split(' ').any(|key| key == label(press))
                }
            })
        };
        for press in presses {
            for (section, bound) in [
                ("Playing", map_game(press).is_some()),
                ("In a list or panel", map_list(press).is_some()),
                (
                    "With a cursor (looking, aiming)",
                    map_cursor(press).is_some(),
                ),
                ("On the title menu", map_menu(press, false).is_some()),
            ] {
                assert_eq!(bound, listed(section, press), "{press:?} in {section}");
            }
        }
    }

    #[test]
    fn list_and_cursor_keys_match_the_terminal() {
        assert_eq!(map_list(Press::Enter), Some(OverlayInput::Select));
        assert_eq!(map_list(Press::Tab), Some(OverlayInput::SwitchTab));
        assert_eq!(map_list(Press::BackTab), Some(OverlayInput::PreviousTab));
        assert_eq!(map_list(Press::Char('v')), Some(OverlayInput::Quiver));
        assert_eq!(map_list(Press::Char(']')), Some(OverlayInput::NextSection));
        assert_eq!(map_cursor(Press::BackTab), Some(AimInput::Previous));
        assert_eq!(map_cursor(Press::Char(' ')), Some(AimInput::Confirm));
        assert_eq!(map_cursor(Press::Char('f')), Some(AimInput::Fire));
        assert_eq!(map_cursor(Press::Char('u')), Some(AimInput::Move(Dir::NE)));
    }

    #[test]
    fn typing_in_the_menu_takes_letters_as_text() {
        assert_eq!(map_menu(Press::Char('j'), false), Some(MenuInput::Down));
        assert_eq!(map_menu(Press::Char('j'), true), Some(MenuInput::Char('j')));
        assert_eq!(map_menu(Press::Backspace, false), None);
        assert_eq!(map_menu(Press::Esc, true), Some(MenuInput::Back));
        assert_eq!(map_menu(Press::Tab, true), Some(MenuInput::Pronoun));
        assert_eq!(map_menu(Press::Tab, false), None);
    }
}
