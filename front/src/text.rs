//! Text the player reads in panels, as rows of segments a frontend styles: the character sheet, the equipment list, an item's name. Built once here so every frontend says the same thing.

use game::{
    ExploreItems, GameState, Intent, IntentKind, ItemView, LineClass, LineKind, Mark, PhaseView,
    PlaceView, Rgb, Stat, capitalize, character_sheet, equipment_view, inspect, intents,
    place_view, styles,
};

/// A run of text and how to show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seg {
    Plain(String),
    /// Labels and asides: shown quieter than the values.
    Quiet(String),
    /// A name that heads its box: brighter than the values.
    Bright(String),
    /// The game speaking, as against what is simply there: what a hostile is
    /// about to do to you.
    Marked(String),
    /// What a style changes: a number its bonus moved, in its own colour.
    Styled(String),
    /// A thing's glyph in its own colour.
    Glyph(char, Rgb),
    /// A thing's name in its own colour, as `Glyph` is for one char.
    Coloured(String, Rgb),
    /// A word whose meaning picks its colour: an inventory section's name.
    Tone(String, Tone),
}

/// What a `Seg::Tone` means; the frontend picks its colour. One per
/// inventory section (`pack::Section`), and `New` for the tag on a thing
/// gained since the tab was last shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    New,
    Gear,
    Ammunition,
    Reading,
    Tools,
    Materials,
    Other,
}

impl From<crate::pack::Section> for Tone {
    fn from(section: crate::pack::Section) -> Self {
        use crate::pack::Section;
        match section {
            Section::Gear => Self::Gear,
            Section::Ammunition => Self::Ammunition,
            Section::Reading => Self::Reading,
            Section::Tools => Self::Tools,
            Section::Materials => Self::Materials,
            Section::Other => Self::Other,
        }
    }
}

pub type Row = Vec<Seg>;

fn plain(text: impl Into<String>) -> Seg {
    Seg::Plain(text.into())
}

fn quiet(text: impl Into<String>) -> Seg {
    Seg::Quiet(text.into())
}

/// A row's text without styling, for tests and plain text.
pub fn flat(row: &[Seg]) -> String {
    row.iter()
        .map(|seg| match seg {
            Seg::Plain(text)
            | Seg::Quiet(text)
            | Seg::Bright(text)
            | Seg::Marked(text)
            | Seg::Styled(text)
            | Seg::Coloured(text, _)
            | Seg::Tone(text, _) => text.clone(),
            Seg::Glyph(glyph, _) => glyph.to_string(),
        })
        .collect()
}

/// A phase in the camp's list: its name, and a quiet note on the one the
/// next dive will be in, or on why it can't be chosen.
pub fn phase(phase: &PhaseView) -> Row {
    let mut row = vec![Seg::Plain(capitalize(&phase.name))];
    if phase.chosen {
        row.push(Seg::Quiet("  (the next dive)".into()));
    }
    if let Some(why) = &phase.refused {
        row.push(Seg::Quiet(format!("  ({why})")));
    }
    row
}

/// What a phase does, a line each, for under the camp's list: its lean,
/// the rules it bends, its opposite and its bottom (what is known of it). The stillness has none.
pub fn phase_details(phase: &PhaseView) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some((element, lean)) = &phase.leans {
        lines.push(format!(
            "{} hits {lean}% harder, for everyone",
            capitalize(element)
        ));
    }
    lines.extend(phase.rules.iter().map(|&rule| match rule {
        game::Rule::LightReach(pct) => format!("Light reaches {pct}% farther"),
        game::Rule::StaminaRecovery(pct) => format!("Stamina comes back {pct}% slower"),
        game::Rule::RangedFalloff(pct) => format!("Missiles lose {pct}% to hit per tile"),
        game::Rule::MoveCost(pct) => format!("Each step costs {pct}% more"),
    }));
    if let Some(opposite) = &phase.opposite {
        lines.push(format!("Opposed to {opposite}"));
    }
    if lines.is_empty() {
        lines.push("Nothing leans".to_string());
    }
    lines.push(match (&phase.guardian, &phase.relic) {
        (None, None) => "Bottom: ?".to_string(),
        (Some(guardian), None) => format!("Bottom: {guardian}"),
        (None, Some(relic)) => format!("Bottom: ?, holding {relic}"),
        (Some(guardian), Some(relic)) => format!("Bottom: {guardian}, holding {relic}"),
    });
    lines
}

/// The name part of a pack row (indent, glyph, name, count, note, tag), in
/// chars: the verb column starts past the widest.
pub fn pack_width(row: &crate::pack::PackRow) -> usize {
    flat(&pack_name(row)).chars().count()
}

/// A pack row's indent, glyph, name, count, note and `new` tag. The name is
/// plain: colour on a row is kept for its glyph and its tag, so a row never
/// reads as a heading.
fn pack_name(row: &crate::pack::PackRow) -> Row {
    let item = &row.view;
    let mut segs = vec![
        plain("  "),
        Seg::Glyph(item.glyph, item.fg),
        plain(format!(" {}", item.name)),
    ];
    if row.count() > 1 {
        segs.push(quiet(format!(" \u{d7}{}", row.count())));
    }
    if let Some(note) = &item.note {
        segs.push(quiet(format!(" ({note})")));
    }
    if row.is_new() {
        segs.push(Seg::Tone(" new".to_string(), Tone::New));
    }
    segs
}

/// Spaces between the widest name and the verb column: wide enough that the
/// verbs read as their own column, not the name's tail.
pub const VERB_GAP: usize = 4;

/// One inventory row, indented under its heading: glyph, name, `×N`, its
/// note, its `new` tag, then its verbs in a quiet column `width` chars in.
pub fn pack_row(row: &crate::pack::PackRow, width: usize) -> Row {
    let mut segs = pack_name(row);
    let verbs = crate::pack::verbs(&row.view);
    if !verbs.is_empty() {
        let pad = width.saturating_sub(pack_width(row)) + VERB_GAP;
        segs.push(quiet(format!("{}{verbs}", " ".repeat(pad))));
    }
    segs
}

/// An inventory section's heading: its name in a rule of box characters
/// `width` chars wide, in the section's tone, so it reads as a divider, never
/// as a row.
pub fn pack_heading(section: crate::pack::Section, width: usize) -> Row {
    let name = format!("\u{2500}\u{2500} {} ", section.name());
    let rest = width.saturating_sub(name.chars().count()).max(2);
    vec![Seg::Tone(
        format!("{name}{}", "\u{2500}".repeat(rest)),
        Tone::from(section),
    )]
}

/// The item's glyph, name and note.
pub fn item(item: &ItemView) -> Row {
    let mut row = vec![
        Seg::Glyph(item.glyph, item.fg),
        plain(format!(" {}", item.name)),
    ];
    if let Some(note) = &item.note {
        row.push(quiet(format!(" ({note})")));
    }
    row
}

/// The status line while playing: the place, the phase, what is left of rest
/// (on a floor), and the turn, each label quiet ("The Caves, floor 2 of 9
/// Phase the embers, leaning fire  Rest 18  Turn 40"). Being outnumbered and
/// sprinting are added while they hold.
pub fn status(state: &GameState) -> Row {
    let mut row = Row::new();
    let item = |row: &mut Row, label: &str, value: String| {
        if !row.is_empty() {
            row.push(plain(STATUS_GAP));
        }
        if !label.is_empty() {
            row.push(quiet(format!("{label} ")));
        }
        row.push(plain(value));
    };
    match place_view(state) {
        PlaceView::Camp { .. } => item(&mut row, "", "Camp".to_string()),
        PlaceView::Floor {
            dungeon,
            floor,
            of,
            phase,
            leans,
            ..
        } => {
            item(
                &mut row,
                "",
                format!("{}, floor {floor} of {of}", capitalize(&dungeon)),
            );
            let leans = leans.map_or_else(String::new, |element| format!(", leaning {element}"));
            item(&mut row, "Phase", format!("{phase}{leans}"));
            if let Some(left) = game::rest::budget(state) {
                item(&mut row, "Rest", left.to_string());
            }
        }
    }
    match game::outnumbered(state) {
        0 => {}
        extra => item(&mut row, "Outnumbered", extra.to_string()),
    }
    if game::sprinting(state) {
        item(&mut row, "", "Sprinting".to_string());
    }
    if game::ranged::player_drawn(state) {
        item(&mut row, "", "Drawn".to_string());
    }
    item(&mut row, "Turn", state.now.turn().to_string());
    row
}

/// Between the status line's items.
const STATUS_GAP: &str = "    ";

/// Lines one PageUp scrolls the log: the box's rows minus one, so one line
/// overlaps. `gui` keeps it in step with its `LOG_LINES` (it asserts them so).
pub const LOG_PAGE: usize = 4;

/// How many lines lie before the first one `log_rows` shows for the same arguments.
pub fn log_older(state: &GameState, rows: usize, width: usize, why: bool, back: usize) -> usize {
    let shown = log_blocks(state, rows, width, why, back).0.len();
    state.log.len().saturating_sub(back + shown)
}

/// Lines `LOG_ROWS` rows show at `back`.
fn log_shown(state: &GameState, width: usize, why: bool, back: usize) -> usize {
    log_blocks(state, LOG_ROWS, width, why, back).0.len()
}

/// `back` after PageUp: the lines shown minus one, so one overlaps and a page
/// of wrapped lines skips none; stops where the oldest line is at the top.
pub fn log_page_back(state: &GameState, width: usize, why: bool, back: usize) -> usize {
    let step = log_shown(state, width, why, back).saturating_sub(1).max(1);
    let len = state.log.len();
    let oldest = (0..len)
        .find(|&b| b + log_shown(state, width, why, b) >= len)
        .unwrap_or(0);
    (back + step).min(oldest.max(back))
}

/// `back` after PageDown: the largest step that still keeps the line that was
/// newest on the page in view.
pub fn log_page_forward(state: &GameState, width: usize, why: bool, back: usize) -> usize {
    let mut step = log_shown(state, width, why, back)
        .saturating_sub(1)
        .clamp(1, back.max(1))
        .min(back);
    while step > 1 {
        let to = back - step;
        if (to + log_shown(state, width, why, to)).saturating_sub(1) >= back {
            break;
        }
        step -= 1;
    }
    back - step
}

/// Cells the rail takes from the strip: three lanes and a space.
pub const RAIL_CELLS: usize = 4;
/// Rows the log box holds.
pub const LOG_ROWS: usize = LOG_PAGE + 1;
/// The strip's width before a frontend says (`Session::set_log_width`).
pub const LOG_WIDTH: usize = 120;

/// One cell of the rail. It names a shape or an actor's glyph, never a colour:
/// the frontend styles shapes quietly and draws an actor in its own colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rail {
    Blank,
    Shape(char),
    Actor(char, Rgb),
}

/// A row of the log as drawn: lanes 1 to 3 (lasting thread, chain, reactions),
/// the class its line has, whether the line is new since the player's last
/// input, and the text (a wrapped line's rows each carry the class).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRow {
    pub rail: [Rail; 3],
    pub class: LineClass,
    pub fresh: bool,
    pub text: Row,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Head,
    Cont,
    Why,
}

struct Block {
    number: u64,
    mark: Mark,
    rows: Vec<(Part, Row)>,
}

/// `text` broken at spaces into rows of at most `width` cells; a word longer
/// than a row is split. Every row after the first starts with `indent`.
pub fn wrap(text: &str, width: usize, indent: &str) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut len = 0;
    for word in text.split_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        loop {
            let room = if out.is_empty() {
                width
            } else {
                width.saturating_sub(indent.chars().count()).max(1)
            };
            if len == 0 {
                if word.len() <= room {
                    len = word.len();
                    cur.extend(word);
                    break;
                }
                out.push(word.drain(..room).collect());
            } else if len + 1 + word.len() <= room {
                len += 1 + word.len();
                cur.push(' ');
                cur.extend(word);
                break;
            } else {
                out.push(std::mem::take(&mut cur));
                len = 0;
            }
        }
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur);
    }
    let mut rows = out.into_iter();
    let first = rows.next().unwrap_or_default();
    std::iter::once(first)
        .chain(rows.map(|row| format!("{indent}{row}")))
        .collect()
}

/// The window's lines, oldest first, each as its rows; and the marks of the
/// `back` newer lines left off.
fn log_blocks(
    state: &GameState,
    rows: usize,
    width: usize,
    why: bool,
    back: usize,
) -> (Vec<Block>, Vec<Mark>) {
    let mut blocks: Vec<Block> = Vec::new();
    let mut below = Vec::new();
    if rows == 0 {
        return (blocks, below);
    }
    let pushed = state.log.pushed();
    let width = width.saturating_sub(RAIL_CELLS).max(1);
    let mut used = 0;
    for (i, (line, because, kind, mark)) in state.log.recent_with_mark(usize::MAX).enumerate() {
        if i < back {
            below.push(mark);
            continue;
        }
        let mut body: Vec<(Part, Row)> = wrap(line, width, "")
            .into_iter()
            .enumerate()
            .map(|(n, text)| {
                let seg = match kind {
                    LineKind::Growth => Seg::Bright(text),
                    LineKind::Event => Seg::Plain(text),
                    LineKind::Hint => Seg::Quiet(text),
                };
                (if n == 0 { Part::Head } else { Part::Cont }, vec![seg])
            })
            .collect();
        if why && let Some(because) = because {
            for text in wrap(because, width.saturating_sub(2), "") {
                body.push((Part::Why, vec![Seg::Quiet(format!("  {text}"))]));
            }
        }
        if used + body.len() > rows {
            if !blocks.is_empty() {
                break;
            }
            // Too long for the whole box: its last rows, the rest above.
            body.drain(..body.len() - rows);
        }
        used += body.len();
        blocks.push(Block {
            number: pushed.saturating_sub(i as u64),
            mark,
            rows: body,
        });
        if used >= rows {
            break;
        }
    }
    blocks.reverse();
    (blocks, below)
}

fn actor(mark: &Mark) -> Rail {
    mark.glyph.map_or(Rail::Shape('\u{2022}'), |(glyph, rgb)| {
        Rail::Actor(glyph, rgb)
    })
}

/// The window's rail (docs/plans/log-colour.md). Built from the window alone:
/// a parent above it enters from the top, a child below it (`below`, the
/// marks of the newer lines left off) leaves through the bottom.
fn rail_rows(blocks: &[Block], below: &[Mark], settled: bool, seen: u64) -> Vec<LogRow> {
    // The chain of each line: its root's number, or the parent's when the root
    // lies above the window.
    let mut chain: Vec<u64> = Vec::with_capacity(blocks.len());
    for (k, block) in blocks.iter().enumerate() {
        chain.push(match block.mark.parent {
            None => block.number,
            Some(p) => blocks[..k]
                .iter()
                .position(|other| other.number == p)
                .map_or(p, |j| chain[j]),
        });
    }
    let goes_on = |k: usize| {
        chain[k + 1..].contains(&chain[k])
            || below.iter().any(|m| {
                m.parent.is_some_and(|p| {
                    blocks
                        .iter()
                        .enumerate()
                        .any(|(j, o)| chain[j] == chain[k] && o.number == p)
                })
            })
    };
    // A reaction's run: its first line has the reactor's glyph, the rest none.
    let run_first = |k: usize| {
        blocks[k].mark.glyph.is_some()
            || !(k > 0 && blocks[k - 1].mark.reaction && chain[k - 1] == chain[k])
    };
    let run_goes_on = |k: usize| {
        blocks.get(k + 1).is_some_and(|next| {
            next.mark.reaction && next.mark.glyph.is_none() && chain[k + 1] == chain[k]
        })
    };
    // Lane 1: the newest lasting thread in the window.
    let chosen = blocks.iter().filter_map(|b| b.mark.lasting).max();
    let opener = chosen.and_then(|t| blocks.iter().position(|b| b.number == t));
    let last_join = chosen.and_then(|t| blocks.iter().rposition(|b| b.mark.lasting == Some(t)));
    let leaves = chosen.is_some_and(|t| below.iter().any(|m| m.lasting == Some(t)));

    let pipe = Rail::Shape('\u{2502}');
    let mut out = Vec::new();
    for (k, block) in blocks.iter().enumerate() {
        let m = &block.mark;
        for (part, text) in &block.rows {
            let head = *part == Part::Head;
            let lane1 = match chosen {
                Some(t) if head && m.lasting == Some(t) => {
                    let ends = Some(k) == last_join && !leaves && m.class == LineClass::Status;
                    Rail::Shape(if ends { '\u{256f}' } else { '\u{2524}' })
                }
                Some(t) if head && block.number == t => Rail::Shape('\u{256d}'),
                _ if head && m.lasting.is_some() => Rail::Shape('\u{2506}'),
                Some(_)
                    if opener.is_none_or(|o| k > o || (k == o && !head))
                        && (leaves || last_join.is_some_and(|l| k < l)) =>
                {
                    pipe
                }
                _ => Rail::Blank,
            };
            let on = if goes_on(k) { pipe } else { Rail::Blank };
            let (lane2, lane3) = match (m.reaction, head) {
                (true, true) => {
                    let first = run_first(k);
                    let lane2 = if first { Rail::Shape('\u{2570}') } else { on };
                    let lane3 = if first {
                        actor(m)
                    } else if run_goes_on(k) {
                        pipe
                    } else {
                        Rail::Shape('\u{256f}')
                    };
                    (lane2, lane3)
                }
                (false, true) => {
                    let node = if m.parent.is_none() {
                        actor(m)
                    } else {
                        Rail::Shape(if goes_on(k) { '\u{251c}' } else { '\u{2514}' })
                    };
                    (node, Rail::Blank)
                }
                (true, false) => (on, if run_goes_on(k) { pipe } else { Rail::Blank }),
                (false, false) => (on, Rail::Blank),
            };
            out.push(LogRow {
                rail: [lane1, lane2, lane3],
                class: m.class,
                fresh: settled && block.number > seen,
                text: text.clone(),
            });
        }
    }
    out
}

/// The log's last `rows` rows as drawn, oldest first, wrapped to `width` cells
/// (the rail's `RAIL_CELLS` included); `seen` is `pushed` at the player's last
/// input, which decides `fresh`. With `why`, each line that says why it
/// happened is followed by that, indented and quiet. `back` lines are left off
/// the newest end (the scrolled log); 0 is the newest.
pub fn log_rows(
    state: &GameState,
    rows: usize,
    width: usize,
    why: bool,
    back: usize,
    seen: u64,
) -> Vec<LogRow> {
    let (blocks, below) = log_blocks(state, rows, width, why, back);
    rail_rows(&blocks, &below, back == 0, seen)
}

/// The log box's title: `Log`, or with `back` > 0 how many lines are older.
pub fn log_title(back: usize, older: usize) -> String {
    if back == 0 {
        "Log".to_string()
    } else {
        format!("Log  \u{2191} {older} older")
    }
}

/// The death screen's text (docs/glossary.md, account): a dead character's
/// life told from outside, so the name and the third person, never "you".
/// Each field is a paragraph or a line; the frontend sets them in the box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// "Ana is dead."
    pub heading: String,
    /// "A wanderer."
    pub origin: Option<String>,
    /// The death as the narrator tells it from its facts. Names no mechanic.
    pub told: String,
    /// How far they got and what they were known for, told (`telling` occasion `Life`);
    /// empty when the account has neither to say.
    pub life: String,
    /// The exact numbers, the one place a mechanic is named: "Blow 5.
    /// Outnumbered by 2. Rest 0."
    pub numbers: String,
    /// The line about the camp, under the hairline.
    pub camp: String,
}

/// "an" before a vowel, else "a".
fn with_article(noun: &str) -> String {
    let an = noun.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U']);
    format!("{} {noun}", if an { "an" } else { "a" })
}

/// Why a style is unmet, in words, for the Styles tab's details: the one place
/// that words an `Unmet`.
pub(crate) fn unmet_words(why: &game::Unmet) -> String {
    match why {
        game::Unmet::OffhandHolds(item) => format!("your other hand holds {}", with_article(item)),
        game::Unmet::NoWeapon => "you hold no weapon".to_string(),
        game::Unmet::BlowLacks { with, skill } => {
            format!("a blow with your {with} uses no {}", skill.to_lowercase())
        }
        game::Unmet::NotWielding(skill) => format!("it needs a {} in hand", skill.to_lowercase()),
    }
}

/// The account of a dead character. `death` is how they died, `life` the record the
/// lineage keeps, which holds the death's telling (`telling::tell`, docs/plans/telling.md);
/// the numbers line is the one place a mechanic is named.
pub fn account(name: &str, death: Option<&game::DeathView>, life: &game::LifeView) -> Account {
    let heading = format!("{name} is dead.");
    let origin = life.origin.as_ref().map(|origin| {
        let mut chars = origin.chars();
        let lowered: String = chars
            .next()
            .map(|first| first.to_lowercase().chain(chars).collect())
            .unwrap_or_default();
        format!("{}.", capitalize(&with_article(&lowered)))
    });
    // The same telling the Fallen list takes its first sentence from; only content with no
    // telling data has nothing, and then the killer is all there is to say.
    let mut told = life.told.join(" ");
    let mut numbers = Vec::new();
    if let Some(death) = death {
        if told.is_empty() {
            told = format!("{name} died to {}.", death.killer);
        }
        let blow = match death.killer.rsplit_once(' ') {
            Some((_, kind @ ("blow" | "shot" | "spell"))) => capitalize(kind),
            _ => capitalize(death.killer.strip_prefix("the ").unwrap_or(&death.killer)),
        };
        numbers.push(format!("{blow} {}.", death.amount));
        if death.outnumbered > 0 {
            numbers.push(format!("Outnumbered by {}.", death.outnumbered));
        }
        if let Some(left) = death.rest_left {
            numbers.push(format!("Rest {left}."));
        }
    }
    Account {
        heading,
        origin,
        told,
        life: life.life.clone().unwrap_or_default(),
        numbers: numbers.join(" "),
        camp: "The camp will be ruins by the time anyone else comes.".to_string(),
    }
}

/// A life in one line, for the Fallen list: the first sentence of its telling ("Ana, Pit
/// fighter: The goblin's blow did for Ana on the third floor of the Caves. Turn 812. Best:
/// Bow 8, Dodge 4."); a life with none says how it ended and where.
pub fn life(life: &game::LifeView) -> String {
    let origin = life
        .origin
        .as_ref()
        .map_or_else(String::new, |origin| format!(", {origin}"));
    let best: Vec<String> = life
        .best
        .iter()
        .map(|(skill, level)| format!("{skill} {level}"))
        .collect();
    let best = if best.is_empty() {
        String::new()
    } else {
        format!(" Best: {}.", best.join(", "))
    };
    match life.told.first() {
        Some(first) => format!("{}{origin}: {first} Turn {}.{best}", life.name, life.turn),
        None => format!(
            "{}{origin}: {} in {}, turn {}.{best}",
            life.name, life.ending, life.place, life.turn
        ),
    }
}

/// The side panel's account of where you are and what comes next.
pub fn whereabouts(state: &GameState) -> Vec<Row> {
    let plain = |text: String| Seg::Plain(text);
    let quiet = |text: &str| Seg::Quiet(text.to_string());
    match place_view(state) {
        PlaceView::Camp { next_phase } => vec![
            vec![Seg::Bright("Camp".into())],
            vec![quiet("Next dive  "), plain(next_phase)],
            vec![quiet("W waits for another phase")],
        ],
        PlaceView::Floor {
            dungeon,
            floor,
            of,
            way_back,
            phase,
            leans,
        } => {
            let leans = leans.map_or_else(String::new, |element| format!(", leaning {element}"));
            // A landing's stairs up are across the floor, so "here" is only true
            // while standing on them.
            let back = if way_back == floor {
                if game::underfoot(state).stairs_up {
                    "here, on the stairs up".to_string()
                } else if floor == of {
                    "this floor, across it".to_string()
                } else {
                    "this floor, by the stairs down".to_string()
                }
            } else {
                format!("floor {way_back}")
            };
            let keys = match (floor == of, way_back == floor) {
                (true, _) => "The bottom  < back to camp",
                (false, true) => "> deeper  < back to camp",
                (false, false) => "> deeper",
            };
            vec![
                vec![
                    Seg::Bright(capitalize(&dungeon)),
                    plain(format!(", floor {floor} of {of}")),
                ],
                vec![quiet("Phase  "), plain(format!("{phase}{leans}"))],
                vec![quiet("Way back  "), plain(back)],
                vec![quiet(keys)],
            ]
        }
    }
}

/// The Heat row, when the player casts by heat: what is banked of its limit,
/// and how fast it cools.
fn heat_row(heat: Option<(u32, u32)>, decay_ticks: Option<u64>) -> Option<Row> {
    let (heat, limit) = heat?;
    let mut row = vec![quiet("Heat "), plain(format!("{heat}/{limit}"))];
    if let Some(ticks) = decay_ticks.filter(|&ticks| ticks > 0) {
        let tenths = (ticks * 10).div_ceil(game::cost::TICKS_PER_TURN);
        row.push(quiet(format!(
            "  -1 per {}.{} turns",
            tenths / 10,
            tenths % 10
        )));
    }
    Some(row)
}

/// Health, mana, stats, armor, damage and the rest of the player's sheet.
pub fn character(state: &GameState) -> Vec<Row> {
    let sheet = character_sheet(state);
    let mut rows: Vec<Row> = sheet
        .origin
        .iter()
        .map(|origin| vec![Seg::Bright(origin.clone())])
        .collect();
    rows.push(vec![
        quiet("HP "),
        plain(format!("{}/{}", sheet.health, sheet.max_health)),
    ]);
    if let Some((mana, max)) = sheet.mana {
        let mut row = vec![quiet("MP "), plain(format!("{mana}/{max}"))];
        // Turns per point, to a tenth: the pace Willpower buys.
        if let Some(ticks) = sheet.mana_regen_ticks.filter(|&ticks| ticks > 0) {
            let tenths = (ticks * 10).div_ceil(game::cost::TICKS_PER_TURN);
            row.push(quiet(format!(
                "  +1 per {}.{} turns",
                tenths / 10,
                tenths % 10
            )));
        }
        rows.push(row);
    }
    if let Some(row) = heat_row(sheet.heat, sheet.heat_decay_ticks) {
        rows.push(row);
    }
    if let Some(stats) = sheet.stats {
        let stat = |which: Stat| {
            vec![
                quiet(format!("{} ", which.abbr())),
                plain(format!(
                    "{} ({:+})",
                    stats.score(which),
                    stats.modifier(which)
                )),
            ]
        };
        let pair = |left: Stat, right: Stat| {
            let mut row = stat(left);
            row.push(plain("  "));
            row.extend(stat(right));
            row
        };
        rows.push(pair(Stat::Strength, Stat::Agility));
        rows.push(pair(Stat::Intelligence, Stat::Willpower));
    }
    let damage = sheet
        .damage
        .map_or_else(|| "-".to_string(), |(min, max)| format!("{min}-{max}"));
    let kinds = sheet.damage_types.clone();
    let marks = |kinds: &[(String, i32)]| {
        kinds
            .iter()
            .map(|(mark, value)| format!("{mark}{value}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    // The physical three, then the elements: shown only if one is resisted.
    let (physical, elements) = sheet.armor_marks.split_at(sheet.armor_marks.len().min(3));
    rows.push(vec![quiet("Armor "), plain(marks(physical))]);
    if elements.iter().any(|&(_, value)| value != 0) {
        rows.push(vec![quiet("Resist "), plain(marks(elements))]);
    }
    rows.push(vec![quiet("Dmg "), plain(format!("{damage} {kinds}"))]);
    let wielding = sheet.wielding.unwrap_or_else(|| "bare hands".to_string());
    rows.push(vec![quiet("Wielding "), plain(wielding)]);
    let followed: Vec<game::StyleView> = styles(state)
        .into_iter()
        .filter(|style| style.followed)
        .collect();
    if !followed.is_empty() {
        let names: Vec<String> = followed
            .iter()
            .map(|style| format!("{} {}", style.name, style.level))
            .collect();
        let mut row = vec![quiet("Style "), plain(names.join(", "))];
        if followed.iter().any(|style| style.fit != game::Fit::Met) {
            row.push(quiet("  unmet"));
        }
        rows.push(row);
    }
    rows.push(vec![quiet("Speed "), plain(sheet.speed.to_string())]);
    let explore = match state.explore_items {
        ExploreItems::Find => "note items",
        ExploreItems::Stop => "stop at items",
        ExploreItems::PickUp => "pick up items",
    };
    rows.push(vec![quiet("Explore "), plain(explore)]);
    rows
}

/// What the player can tell about the tile at `at` (`game::inspect`): the
/// thing's name, then one row per thing their lore reads.
pub fn inspection(state: &GameState, at: (i32, i32)) -> Vec<Row> {
    match inspect(state, at) {
        None => vec![vec![quiet("You see nothing there.")]],
        Some(seen) => {
            let mut rows = vec![vec![plain(capitalize(&seen.name))]];
            // One statement of it: a hostile's intent says it sleeps, so the
            // old "asleep" row stays only for what has no intent.
            match &seen.intent {
                Some(intent) => rows.push(vec![quiet(format!("Next: {}.", words(intent)))]),
                None if seen.asleep => rows.push(vec![quiet("asleep")]),
                None => {}
            }
            rows.extend(seen.lines.into_iter().map(|line| vec![quiet(line)]));
            rows
        }
    }
}

/// The foes with their odds and what each blow does past damage: "the goblin
/// 70% and the brute 50%, pins".
pub fn blows(opportunists: &[game::Threat]) -> String {
    opportunists
        .iter()
        .map(|foe| {
            let answers: String = foe
                .answers
                .iter()
                .map(|answer| match answer {
                    game::Answer::Pins => ", pins",
                    game::Answer::Opens => ", opens",
                    game::Answer::Shot => ", a shot",
                })
                .collect();
            format!("{} {}%{answers}", foe.name, foe.hit_pct)
        })
        .collect::<Vec<_>>()
        .join(" and ")
}

/// The warning for a step (`step`) or a shot that gives free blows: shown once
/// a fight for each kind, then the same key goes through.
pub fn provoke_warning(opportunists: &[game::Threat], step: bool) -> String {
    let (doing, again) = if step {
        ("Stepping away", "Step again")
    } else {
        ("Shooting from here", "Do it again")
    };
    format!(
        "{doing} gives a free blow to {}. {again} to go anyway.",
        blows(opportunists)
    )
}

/// What a hostile will do next, as a status line reads it: plain, lower case.
/// A technique takes the log's own verb (`Intent::verb`), else "Name: target".
pub fn words(intent: &Intent) -> String {
    let target = intent.target.as_ref().map_or("", |who| who.noun());
    let name = intent.name.as_deref().unwrap_or_default();
    // A step out of a foe's reach gives that foe a free blow: say so over the
    // gait's own word.
    if intent.provokes {
        return "steps away (provokes)".into();
    }
    match intent.kind {
        IntentKind::Asleep => "asleep".into(),
        IntentKind::Unaware => "has not seen you".into(),
        IntentKind::OnRound => "on its round".into(),
        IntentKind::Returning => "returning to its ground".into(),
        IntentKind::Searching => "searching".into(),
        IntentKind::Closing => "closing".into(),
        IntentKind::Fleeing => "fleeing".into(),
        IntentKind::Rallying => "running for help".into(),
        IntentKind::BackingOff => "backing off".into(),
        IntentKind::TakingCover => "taking cover".into(),
        IntentKind::OpensDoor => "opens the door".into(),
        IntentKind::Strikes => format!("strikes {target}"),
        IntentKind::Technique => match &intent.verb {
            Some(verb) => format!("{verb} {target}"),
            None => format!("{}: {target}", capitalize(name)),
        },
        IntentKind::Spell => format!("casts {name} at {target}"),
        IntentKind::Drawing => format!("draws on {target}"),
        IntentKind::WindingUp => format!("winding up its {name}"),
        IntentKind::Watched => "still while watched".into(),
        IntentKind::Waiting => "waiting".into(),
    }
}

/// The "In sight" box: one row per hostile the player sees, nearest first, name
/// then what it will do next, in at most `room` rows: when there are more
/// hostiles than that, the last row is "and n more". What a hostile is doing
/// to you is marked, the rest quiet. Empty when none is in view (the box is
/// not drawn).
pub fn in_sight(state: &GameState, room: usize) -> Vec<Row> {
    let sighted = intents(state);
    // With one row of room the nearest hostile is worth more than a count.
    let named = if sighted.len() > room {
        room.saturating_sub(1).max(room.min(1))
    } else {
        sighted.len()
    };
    let mut rows: Vec<Row> = sighted
        .iter()
        .take(named)
        .map(|seen| {
            let name = seen.who.noun();
            let name = name.strip_prefix("the ").unwrap_or(name);
            let doing = words(&seen.intent);
            let against_you = matches!(
                seen.intent.kind,
                IntentKind::Strikes
                    | IntentKind::Technique
                    | IntentKind::Spell
                    | IntentKind::Drawing
                    | IntentKind::WindingUp
            );
            vec![
                plain(name),
                if against_you {
                    Seg::Marked(format!("  {doing}"))
                } else {
                    quiet(format!("  {doing}"))
                },
            ]
        })
        .collect();
    if sighted.len() > named && named < room {
        rows.push(vec![quiet(format!("and {} more", sighted.len() - named))]);
    }
    rows
}

/// One row per body part: its name, padded to line up, and what is on it.
pub fn equipment(state: &GameState) -> Vec<Row> {
    let parts = equipment_view(state);
    if parts.is_empty() {
        return vec![vec![quiet("no body parts")]];
    }
    let width = parts
        .iter()
        .map(|part| part.name.chars().count())
        .max()
        .unwrap_or(0);
    parts
        .into_iter()
        .map(|part| {
            let mut row = vec![quiet(format!("{:<width$} ", part.name))];
            match &part.item {
                Some(held) => row.extend(item(held)),
                None => row.push(quiet("-")),
            }
            row
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::state;

    /// A hostile awake in view at each open tile of the eight directions,
    /// at reach `reach` (stacking on one tile fails, so each takes its own).
    fn crowd(state: &mut GameState, name: &str, count: usize) -> usize {
        let mut placed = 0;
        'reaches: for reach in 1..=6 {
            for dir in [
                (1, 0),
                (-1, 0),
                (0, 1),
                (0, -1),
                (1, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
            ] {
                if placed == count {
                    break 'reaches;
                }
                if game::testing::hostile_along(state, name, dir, reach).is_some() {
                    placed += 1;
                }
            }
        }
        placed
    }

    #[test]
    fn a_hostile_in_view_has_its_row_and_none_means_no_box() {
        let mut state = state();
        assert!(in_sight(&state, 6).is_empty());
        assert!(crowd(&mut state, "Goblin", 1) == 1);
        let rows = in_sight(&state, 6);
        assert_eq!(rows.len(), 1);
        let row = flat(&rows[0]);
        assert!(row.starts_with("goblin "), "{row}");
    }

    #[test]
    fn more_in_view_than_there_is_room_for_end_in_and_n_more() {
        let mut state = state();
        assert_eq!(crowd(&mut state, "Goblin", 7), 7);
        let rows = in_sight(&state, 6);
        assert_eq!(rows.len(), 6, "never more rows than the room");
        assert_eq!(flat(&rows[5]), "and 2 more");
        assert_eq!(in_sight(&state, 7).len(), 7, "all fit");
        let one = in_sight(&state, 1);
        assert_eq!(one.len(), 1, "one row of room names the nearest");
        assert!(flat(&one[0]).starts_with("goblin "));
        assert!(in_sight(&state, 0).is_empty());
    }

    #[test]
    fn the_look_box_says_what_a_hostile_does_next_and_nothing_of_you() {
        let mut state = state();
        let at = game::testing::hostile_along(&mut state, "Goblin", (1, 0), 3).unwrap();
        let rows = inspection(&state, at);
        let next = rows
            .iter()
            .map(|row| flat(row))
            .find(|r| r.starts_with("Next: "));
        assert!(next.is_some_and(|line| line.ends_with('.')));
        let me = *game::look_targets(&state).last().unwrap();
        let own = inspection(&state, me);
        assert!(own.iter().all(|row| !flat(row).starts_with("Next: ")));
    }

    #[test]
    fn a_provoking_step_says_so_and_the_warning_names_the_odds() {
        let intent = Intent {
            kind: IntentKind::BackingOff,
            target: None,
            name: None,
            verb: None,
            tiles: vec![],
            provokes: true,
        };
        assert_eq!(words(&intent), "steps away (provokes)");
        let foes = [game::Threat {
            name: "the goblin".into(),
            hit_pct: 70,
            answers: vec![],
        }];
        assert_eq!(
            provoke_warning(&foes, true),
            "Stepping away gives a free blow to the goblin 70%. Step again to go anyway."
        );
    }

    #[test]
    fn a_blow_that_does_more_than_harm_says_so() {
        let threat = |name: &str, answers| game::Threat {
            name: name.into(),
            hit_pct: 70,
            answers,
        };
        let foes = [
            threat("the brute", vec![game::Answer::Pins]),
            threat("the fencer", vec![game::Answer::Opens]),
            threat("the archer", vec![game::Answer::Shot]),
            threat("the goblin", vec![]),
        ];
        assert_eq!(
            blows(&foes),
            "the brute 70%, pins and the fencer 70%, opens and the archer 70%, a shot \
             and the goblin 70%"
        );
    }

    #[test]
    fn each_kind_has_its_words() {
        let intent =
            |kind, target: Option<game::Subject>, name: Option<&str>, verb: Option<&str>| Intent {
                kind,
                target,
                name: name.map(String::from),
                verb: verb.map(String::from),
                tiles: vec![],
                provokes: false,
            };
        let you = || Some(game::Subject::you());
        let cases = [
            (intent(IntentKind::Asleep, None, None, None), "asleep"),
            (
                intent(IntentKind::Unaware, None, None, None),
                "has not seen you",
            ),
            (
                intent(IntentKind::OnRound, None, None, None),
                "on its round",
            ),
            (intent(IntentKind::Searching, None, None, None), "searching"),
            (intent(IntentKind::Closing, None, None, None), "closing"),
            (intent(IntentKind::Fleeing, None, None, None), "fleeing"),
            (
                intent(IntentKind::Rallying, None, None, None),
                "running for help",
            ),
            (
                intent(IntentKind::BackingOff, None, None, None),
                "backing off",
            ),
            (
                intent(IntentKind::TakingCover, None, None, None),
                "taking cover",
            ),
            (
                intent(IntentKind::OpensDoor, None, None, None),
                "opens the door",
            ),
            (
                intent(IntentKind::Strikes, you(), None, None),
                "strikes you",
            ),
            (
                intent(IntentKind::Technique, you(), Some("shove"), Some("shoves")),
                "shoves you",
            ),
            (
                intent(IntentKind::Technique, you(), Some("trip"), None),
                "Trip: you",
            ),
            (
                intent(IntentKind::Spell, you(), Some("blood bolt"), None),
                "casts blood bolt at you",
            ),
            (
                intent(IntentKind::Drawing, you(), None, None),
                "draws on you",
            ),
            (
                intent(IntentKind::WindingUp, None, Some("heavy swing"), None),
                "winding up its heavy swing",
            ),
            (intent(IntentKind::Waiting, None, None, None), "waiting"),
        ];
        for (intent, words_read) in cases {
            assert_eq!(words(&intent), words_read);
        }
    }

    #[test]
    fn a_phases_details_say_its_lean_rules_opposite_and_bottom_and_the_stillness_nothing() {
        let state = crate::tests::state();
        let all = game::phases(&state);
        assert_eq!(phase_details(&all[0]), ["Nothing leans", "Bottom: ?"]);
        assert_eq!(
            phase_details(&all[4]),
            [
                "Acid hits 50% harder, for everyone",
                "Each step costs 25% more",
                "Opposed to the Tempest",
                "Bottom: ?",
            ]
        );
    }

    #[test]
    fn a_named_bottom_says_its_guardian_and_what_it_holds() {
        let mut view = game::phases(&crate::tests::state()).remove(0);
        view.guardian = Some("Sentinel".into());
        assert_eq!(
            phase_details(&view).last().map(String::as_str),
            Some("Bottom: Sentinel")
        );
        view.relic = Some("Hourglass".into());
        assert_eq!(
            phase_details(&view).last().map(String::as_str),
            Some("Bottom: Sentinel, holding Hourglass")
        );
        view.guardian = None;
        assert_eq!(
            phase_details(&view).last().map(String::as_str),
            Some("Bottom: ?, holding Hourglass")
        );
    }

    fn death_of(rest_left: Option<u32>) -> game::DeathView {
        game::DeathView {
            killer: "the goblin's blow".into(),
            amount: 5,
            outnumbered: 2,
            rest_left,
            place: "The Caves, floor 3".into(),
            floor: Some(("the Caves".into(), 3)),
            resting: false,
            just_woken: false,
            facts: game::Facts::default(),
        }
    }

    /// A life lost to a goblin on the third floor of the Caves, with these facts kept.
    fn record(facts: Option<game::Facts>, seed: u64) -> game::Record {
        game::Record {
            name: "Ana".into(),
            pronoun: game::Pronoun::She,
            origin: Some("Wanderer".into()),
            turn: 9,
            ending: game::legacy::Ending::Died {
                by: "the goblin's blow".into(),
            },
            place: game::Place::Floor {
                dungeon: "Caves".into(),
                phase: "stillness".into(),
                dive: 1,
                floor: 3,
            },
            skills: vec![("Bow".into(), 4)],
            styles: vec![],
            techniques: vec![],
            discoveries: vec![],
            gear: vec![],
            stash: vec![],
            facts,
            seed,
            bar: vec![],
            recent: vec![],
            hints: vec![],
            brought_home: vec![],
            met_guardians: vec![],
        }
    }

    fn facts() -> game::Facts {
        let weighed = |fact, weight| game::Weighed { fact, weight };
        game::Facts(vec![
            weighed(
                game::Fact::Blow {
                    by: "the goblin's blow".into(),
                    amount: 5,
                    who: Some("goblin".into()),
                    fall: false,
                    bled: false,
                },
                60,
            ),
            weighed(game::Fact::Numbers(2), 70),
            weighed(
                game::Fact::Spent(vec![game::telling::ledger::Pool::Stamina]),
                80,
            ),
        ])
    }

    fn life_of(record: &game::Record) -> game::LifeView {
        game::summary(&crate::tests::state().blueprints, record)
    }

    #[test]
    fn a_dungeon_is_told_by_its_name_as_content_spells_it() {
        let mut facts = facts();
        facts.0.push(game::Weighed {
            fact: game::Fact::Depth {
                dungeon: "Caves".into(),
                floor: 1,
                deepest: false,
            },
            weight: 100,
        });
        let told = life_of(&record(Some(facts), 7)).told.join(" ");
        assert!(told.contains("floor of the Caves"), "{told}");
    }

    #[test]
    fn an_account_is_the_telling_over_the_numbers_line_and_names_no_mechanic() {
        let life = life_of(&record(Some(facts()), 7));
        assert!(!life.told.is_empty());
        let account = account("Ana", Some(&death_of(Some(0))), &life);
        assert_eq!(account.heading, "Ana is dead.");
        assert_eq!(account.origin.as_deref(), Some("A wanderer."));
        assert_eq!(account.told, life.told.join(" "));
        assert!(account.told.contains("Ana"), "{}", account.told);
        assert_eq!(account.life, "");
        let mut facts = facts();
        facts.0.extend([
            game::Weighed {
                fact: game::Fact::Depth {
                    dungeon: "Caves".into(),
                    floor: 3,
                    deepest: false,
                },
                weight: 10,
            },
            game::Weighed {
                fact: game::Fact::Skill {
                    name: "Bow".into(),
                    level: 4,
                    kind: game::SkillKind::Ranged,
                },
                weight: 10,
            },
        ]);
        let known = life_of(&record(Some(facts), 7));
        let told = self::account("Ana", Some(&death_of(Some(0))), &known).life;
        assert_eq!(Some(&told), known.life.as_ref());
        assert!(
            !told.is_empty(),
            "the life is told when it has something to say"
        );
        assert!(!told.contains("Bow"), "{told}");
        assert_eq!(account.numbers, "Blow 5. Outnumbered by 2. Rest 0.");
        let spare = self::account("Ana", Some(&death_of(Some(9))), &life);
        assert_eq!(spare.numbers, "Blow 5. Outnumbered by 2. Rest 9.");
        assert!(!account.told.contains("you"), "{}", account.told);
    }

    #[test]
    fn the_death_screen_and_the_fallen_list_are_the_same_telling() {
        let life = life_of(&record(Some(facts()), 7));
        let account = account("Ana", Some(&death_of(Some(0))), &life);
        let first = life.told.first().unwrap();
        assert!(account.told.starts_with(first.as_str()));
        assert!(
            self::life(&life).contains(first.as_str()),
            "{}",
            self::life(&life)
        );
    }

    #[test]
    fn the_same_seed_and_facts_give_the_same_account_and_the_seed_changes_it() {
        let told = |seed| life_of(&record(Some(facts()), seed)).told;
        assert_eq!(told(7), told(7));
        assert!(
            (0..40).any(|seed| told(seed) != told(7)),
            "the seed changes nothing"
        );
    }

    #[test]
    fn a_record_without_facts_shows_the_plain_line() {
        let life = life_of(&record(None, 7));
        assert_eq!(life.told.len(), 1, "{:?}", life.told);
        assert!(life.told[0].contains("Ana"), "{:?}", life.told);
        assert!(life.told[0].contains("goblin"), "{:?}", life.told);
        let abandoned = game::Record {
            ending: game::legacy::Ending::Abandoned,
            ..record(None, 7)
        };
        assert!(life_of(&abandoned).told.is_empty());
    }

    #[test]
    fn the_place_is_named_by_its_content() {
        let camp = state();
        assert_eq!(flat(&status(&camp)), "Camp    Turn 0");
        assert_eq!(flat(&whereabouts(&camp)[1]), "Next dive  the Stillness");

        let data = crate::tests::data();
        let blueprints = game::Blueprints::load(&data).unwrap().with_camp(None);
        let floor = GameState::new(3, blueprints).unwrap();
        assert_eq!(
            flat(&status(&floor)),
            "The Castle, floor 1 of 12    Phase the Stillness    Rest 27    Turn 0"
        );
        let rows: Vec<String> = whereabouts(&floor).iter().map(|row| flat(row)).collect();
        assert_eq!(rows[2], "Way back  floor 3");
        assert_eq!(rows[3], "> deeper", "no way back between landings");

        let mut landing = floor;
        let at = |floor| game::dive::Place::Floor {
            dungeon: "Castle".into(),
            phase: "Stillness".into(),
            dive: 1,
            floor,
        };
        landing.place = at(3);
        let rows: Vec<String> = whereabouts(&landing).iter().map(|row| flat(row)).collect();
        assert_eq!(rows[2], "Way back  this floor, by the stairs down");
        assert_eq!(rows[3], "> deeper  < back to camp");
        let (x, y) = (0..landing.map.height)
            .flat_map(|y| (0..landing.map.width).map(move |x| (x, y)))
            .find(|&(x, y)| landing.map.get(x, y) == Some(&game::Tile::Floor))
            .unwrap();
        landing.map.set(x, y, game::Tile::StairsUp);
        game::testing::put_player(&mut landing, (x, y));
        let rows: Vec<String> = whereabouts(&landing).iter().map(|row| flat(row)).collect();
        assert_eq!(rows[2], "Way back  here, on the stairs up");
        landing.place = at(12);
        let rows: Vec<String> = whereabouts(&landing).iter().map(|row| flat(row)).collect();
        assert_eq!(rows[2], "Way back  here, on the stairs up");
        assert_eq!(rows[3], "The bottom  < back to camp");
        landing.map.set(x, y, game::Tile::Floor);
        let rows: Vec<String> = whereabouts(&landing).iter().map(|row| flat(row)).collect();
        assert_eq!(rows[2], "Way back  this floor, across it");
    }

    #[test]
    fn the_sheet_lines_up_labels_and_values() {
        let rows: Vec<String> = character(&state()).iter().map(|row| flat(row)).collect();
        assert_eq!(rows[0], "Wanderer", "the origin heads the sheet");
        assert!(rows[1].starts_with("HP 22/22"), "{rows:?}");
        assert!(rows.iter().any(|row| row.starts_with("STR ")), "{rows:?}");
        assert!(
            rows.iter().any(|row| row == "Explore note items"),
            "{rows:?}"
        );
    }

    #[test]
    fn the_heat_row_states_what_is_banked_and_how_fast_it_cools() {
        let row = heat_row(Some((8, 12)), Some(100)).unwrap();
        assert_eq!(flat(&row), "Heat 8/12  -1 per 1.0 turns");
        assert!(heat_row(None, Some(100)).is_none());
    }

    #[test]
    fn equipment_shows_each_part_and_what_it_holds() {
        let rows: Vec<String> = equipment(&state()).iter().map(|row| flat(row)).collect();
        assert!(rows.iter().any(|row| row.contains("short bow")), "{rows:?}");
        assert!(rows.iter().any(|row| row.ends_with('-')), "{rows:?}");
    }
}
