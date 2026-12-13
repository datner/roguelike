//! The message log: one line type, so a line's text, why, kind and mark can
//! never drift apart. Only the texts are saved.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::action::{ActionId, VerbId};
use crate::cell::Rgb;
use crate::grammar::{Subject, capitalize};

/// Saved as the plain list of texts it always was: a loaded log reads as
/// `Event`s, `Plain`, with no thread.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(from = "Vec<String>", into = "Vec<String>")]
pub struct MessageLog {
    lines: VecDeque<Line>,
    /// Lines ever pushed, never saved: a frontend that scrolls the log sees a
    /// new line by it moving, which `len` can't show once the log is full.
    pushed: u64,
    /// The action being resolved, set by `bracket` for the whole of it and
    /// restored after, so a nested bracket stamps its own lines.
    during: Option<Stamp>,
    /// Set by `apply_effect` while it makes an opening: whatever it logs is
    /// an `Opening`.
    opening: bool,
    /// The latest line pushed under each action of the turn or under any of
    /// its causes (by number, see `Mark::parent`); cleared with the turn.
    by_action: Vec<(ActionId, u64)>,
    /// The source the line being pushed names itself (`push_sourced`).
    named: Option<Source>,
    /// The player turn now being logged; bumped by `begin_turn`. Unsaved.
    turn: u64,
    /// The player's health when each of the newest turns began, `(turn,
    /// health)`, for the HP chip. Unsaved.
    health: Vec<(u64, i32)>,
    /// The player's health as the last turn left it. Unsaved.
    health_now: i32,
}

/// One line the player reads, with everything the log knows about it kept
/// together: the saved text, and the session's why, kind and mark.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Line {
    text: String,
    /// Why it happened, where it says (docs/plans/legibility.md).
    why: Option<String>,
    kind: LineKind,
    /// What it is about and what it follows from (docs/plans/log-colour.md).
    mark: Mark,
    /// The subject and what is said of it, when the line was pushed as a
    /// clause (`push_clause`): the parts a later clause joins onto.
    clause: Option<(String, String)>,
}

impl From<Vec<String>> for MessageLog {
    fn from(texts: Vec<String>) -> Self {
        Self {
            lines: texts
                .into_iter()
                .map(|text| Line {
                    text,
                    ..Line::default()
                })
                .collect(),
            ..Self::default()
        }
    }
}

impl From<MessageLog> for Vec<String> {
    fn from(log: MessageLog) -> Self {
        log.lines.into_iter().map(|line| line.text).collect()
    }
}

/// What a log line is about, decided at push time from the action that
/// resolves (docs/plans/log-colour.md); the gui alone gives it a colour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LineClass {
    #[default]
    Plain,
    /// Harm to the player.
    Hurt,
    /// Harm to anyone else.
    Struck,
    /// A blow that did not land, either side.
    Missed,
    /// An opening made: stagger, reeling, off-balance.
    Opening,
    /// An effect starts or ends.
    Status,
    Death,
    Growth,
    Hint,
    /// Said and scene lines.
    Speech,
}

/// How a line came about, drawn as a mark in the gutter (docs/plans/log-reading.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Melee,
    Ranged,
    Spell,
    Lasting,
    Ground,
    Speech,
    Growth,
    Hint,
}

impl LineClass {
    /// Which of two merged lines names the whole: the more serious one.
    fn weight(self) -> u8 {
        match self {
            Self::Death => 6,
            Self::Hurt => 5,
            Self::Opening => 4,
            Self::Struck => 3,
            Self::Status => 2,
            Self::Missed => 1,
            _ => 0,
        }
    }
}

impl Source {
    /// The word the `?` why row and the help legend use.
    pub fn word(self) -> &'static str {
        match self {
            Self::Melee => "melee",
            Self::Ranged => "ranged",
            Self::Spell => "spell",
            Self::Lasting => "lasting",
            Self::Ground => "ground",
            Self::Speech => "speech",
            Self::Growth => "growth",
            Self::Hint => "hint",
        }
    }
}

/// The source a verb names by itself.
fn source_of(verb: &str) -> Option<Source> {
    match verb {
        "Attack" | "Strike" | "FreeBlow" => Some(Source::Melee),
        "Fire" | "Throw" => Some(Source::Ranged),
        "Cast" | "Burst" | "Pay" | "Resist" | "Perform" => Some(Source::Spell),
        "BleedTick" | "ExpireEffect" => Some(Source::Lasting),
        "Land" | "ClimbDown" => Some(Source::Ground),
        _ => None,
    }
}

/// A line's place in the cause chain. A line's number is `pushed` as it
/// stood after the line was pushed (the newest line's is `pushed()`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mark {
    pub class: LineClass,
    /// The number of the line this one follows from; `None` starts a chain.
    pub parent: Option<u64>,
    /// How it came about; `None` for a move, a wait, bookkeeping.
    pub source: Option<Source>,
    /// The root actor's glyph and colour, on every line (never inferred from
    /// the line above); `None` where nothing with a look acted.
    pub who: Option<(char, Rgb)>,
    /// The player turn it was pushed in.
    pub turn: u64,
    /// How many equal lines in a row this stands for (1 at push).
    pub count: u32,
}

/// What `bracket` tells the log about the action it resolves.
#[derive(Debug, Clone)]
pub(crate) struct Stamp {
    pub id: ActionId,
    /// Its causes, nearest first.
    pub ancestors: Vec<ActionId>,
    pub verb: VerbId,
    /// Whether the player is what it acts on.
    pub to_player: bool,
    /// The root actor's, read now so a dead actor still has one.
    pub root_glyph: Option<(char, Rgb)>,
    /// Whether this action is an effect's own doing (a bleed's damage, its
    /// expiry): its lines read as `Lasting`.
    pub lasting: bool,
    /// The root action's verb, for the source when this one names none.
    pub root_verb: VerbId,
    /// A missile's strike (`Fire`/`Throw` is among its causes).
    pub missile: bool,
}

/// What a log line is, for a frontend to draw: most are `Event`s, plain; a
/// `Growth` line (a skill's rise, an inspiration, a style's lesson) is drawn
/// bright, so the player finds it (docs/plans/growth-felt.md). A `Hint` line
/// (`hint.rs`) explains a thing the first time it happens, drawn quiet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LineKind {
    #[default]
    Event,
    Growth,
    Hint,
    /// Said and scene lines: no band, a warm colour.
    Speech,
}

/// Logs are the same when their texts are: the whys are for now.
impl PartialEq for MessageLog {
    fn eq(&self, other: &Self) -> bool {
        self.lines
            .iter()
            .map(|line| &line.text)
            .eq(other.lines.iter().map(|line| &line.text))
    }
}

impl MessageLog {
    /// How many lines are kept.
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// How many lines were ever pushed (not saved): it moves with each new one.
    pub fn pushed(&self) -> u64 {
        self.pushed
    }

    pub fn push(&mut self, message: impl Into<String>) {
        self.push_why(message, None);
    }

    /// `push`, with why it happened.
    pub fn push_with(&mut self, message: impl Into<String>, why: impl Into<String>) {
        self.push_why(message, Some(why.into()));
    }

    /// `push`, of a given kind.
    pub fn push_kind(&mut self, message: impl Into<String>, kind: LineKind) {
        self.push_line(message, None, kind);
    }

    /// A sentence told as its subject and what is said of it. When the action
    /// it comes from follows the newest line, and that line is about the same
    /// subject, it joins it ("The goblin staggers and starts reeling.") and
    /// the line takes the more serious class; else it is a line of its own.
    /// A line pushed as a plain string never merges.
    pub(crate) fn push_clause(&mut self, subject: &Subject, predicate: String) {
        let mark = self.mark_for(LineKind::Event);
        let noun = subject.noun().to_string();
        let follows_newest = mark.parent.is_some_and(|line| line == self.pushed);
        if follows_newest
            && let Some(last) = self.lines.back_mut()
            && let Some((said, then)) = &mut last.clause
            && *said == noun
        {
            then.push_str(" and ");
            then.push_str(&predicate);
            last.text = capitalize(&format!("{said} {then}."));
            if mark.class.weight() > last.mark.class.weight() {
                last.mark.class = mark.class;
            }
            return;
        }
        self.push_line(
            capitalize(&format!("{noun} {predicate}.")),
            None,
            LineKind::Event,
        );
        if let Some(last) = self.lines.back_mut() {
            last.clause = Some((noun, predicate));
        }
    }

    /// `push`, of a line that knows how it came about (a harm line knows its
    /// cause), so the mark never rests on a guess from the verb.
    pub fn push_sourced(&mut self, message: impl Into<String>, source: Source) {
        self.named = Some(source);
        self.push_line(message, None, LineKind::Event);
        self.named = None;
    }

    fn push_why(&mut self, message: impl Into<String>, why: Option<String>) {
        self.push_line(message, why, LineKind::Event);
    }

    /// Runs `bracket`: the stamp for what resolves now, and the one before.
    pub(crate) fn stamp(&mut self, stamp: Option<Stamp>) -> Option<Stamp> {
        std::mem::replace(&mut self.during, stamp)
    }

    /// While `apply_effect` makes an opening, its lines are `Opening`s.
    pub(crate) fn making_opening(&mut self, on: bool) {
        self.opening = on;
    }

    /// The turn is over: its actions' ids mean nothing now.
    pub(crate) fn end_turn(&mut self) {
        self.by_action.clear();
    }

    /// The player's turn begins at `health`: later lines carry the next turn.
    pub fn begin_turn(&mut self, health: i32) {
        self.turn += 1;
        self.health.push((self.turn, health));
        if self.health.len() > 64 {
            self.health.remove(0);
        }
    }

    /// The player's turn is over: `health` is where it left them.
    pub fn settle(&mut self, health: i32) {
        self.health_now = health;
    }

    /// The player's health as the last turn left it.
    pub fn health_now(&self) -> i32 {
        self.health_now
    }

    /// The player's health when `turn` began, if it is still kept.
    pub fn health_at(&self, turn: u64) -> Option<i32> {
        self.health
            .iter()
            .find(|&&(t, _)| t == turn)
            .map(|&(_, h)| h)
    }

    /// The player turn now being logged.
    pub fn turn(&self) -> u64 {
        self.turn
    }

    fn mark_for(&self, kind: LineKind) -> Mark {
        let kept = match kind {
            LineKind::Growth => Some(LineClass::Growth),
            LineKind::Hint => Some(LineClass::Hint),
            LineKind::Speech => Some(LineClass::Speech),
            LineKind::Event => None,
        };
        let kind_source = match kind {
            LineKind::Growth => Some(Source::Growth),
            LineKind::Hint => Some(Source::Hint),
            LineKind::Speech => Some(Source::Speech),
            LineKind::Event => None,
        };
        let opening = self.opening.then_some(LineClass::Opening);
        let Some(stamp) = &self.during else {
            return Mark {
                class: kept.or(opening).unwrap_or_default(),
                source: kind_source.or(self.named),
                turn: self.turn,
                count: 1,
                ..Mark::default()
            };
        };
        let source = kind_source
            .or(self.named)
            .or(stamp.lasting.then_some(Source::Lasting))
            .or(stamp.missile.then_some(Source::Ranged))
            .or_else(|| source_of(stamp.verb.0))
            .or_else(|| source_of(stamp.root_verb.0));
        let class = match stamp.verb.0 {
            "Damage" if stamp.to_player => LineClass::Hurt,
            "Damage" => LineClass::Struck,
            "Strike" => LineClass::Missed,
            "ApplyEffect" | "ExpireEffect" => LineClass::Status,
            "Die" => LineClass::Death,
            _ => LineClass::Plain,
        };
        let follows = |id: ActionId| {
            self.by_action
                .iter()
                .find(|&&(action, _)| action == id)
                .map(|&(_, line)| line)
        };
        let own = follows(stamp.id);
        let parent = own.or_else(|| stamp.ancestors.iter().find_map(|&id| follows(id)));
        Mark {
            class: kept.or(opening).unwrap_or(class),
            parent,
            source,
            who: stamp.root_glyph,
            turn: self.turn,
            count: 1,
        }
    }

    /// A line with the mark given, as if a resolving action had stamped it:
    /// lets `front`'s tests draw a thread without playing the fight.
    pub fn push_marked(&mut self, message: impl Into<String>, why: Option<&str>, mark: Mark) {
        self.push_line(message, why.map(str::to_string), LineKind::Event);
        if let Some(last) = self.lines.back_mut() {
            last.mark = mark;
        }
    }

    fn push_line(&mut self, message: impl Into<String>, why: Option<String>, kind: LineKind) {
        // A loaded log has its texts but a `pushed` of 0 (never saved):
        // count what it holds as pushed, so line numbers stay above the
        // oldest kept line and the cap's `oldest` below can't underflow.
        self.pushed = self.pushed.max(self.lines.len() as u64);
        let mark = self.mark_for(kind);
        let message = message.into();
        // Repeats fold: equal text, class and source as the newest line.
        if let Some(last) = self.lines.back_mut()
            && last.text == message
            && last.mark.class == mark.class
            && last.mark.source == mark.source
            && last.mark.turn == mark.turn
            && last.kind == kind
        {
            last.mark.count += 1;
            return;
        }
        self.lines.push_back(Line {
            text: message,
            why,
            kind,
            mark,
            clause: None,
        });
        self.pushed += 1;
        if let Some(stamp) = &self.during {
            for id in std::iter::once(stamp.id).chain(stamp.ancestors.iter().copied()) {
                match self.by_action.iter_mut().find(|(action, _)| *action == id) {
                    Some(entry) => entry.1 = self.pushed,
                    None => self.by_action.push((id, self.pushed)),
                }
            }
        }
        // Scroll-back (docs/plans/log-scroll.md) reaches what is kept here; a
        // saved log is a list of strings, so the cap needs no format bump.
        if self.lines.len() > 500 {
            self.lines.pop_front();
        }
    }

    /// Most recent message first.
    pub fn recent(&self, n: usize) -> impl Iterator<Item = &String> {
        self.lines.iter().rev().take(n).map(|line| &line.text)
    }

    /// Most recent message first, each with its why, if it has one.
    pub fn recent_with_why(&self, n: usize) -> impl Iterator<Item = (&String, Option<&str>)> {
        self.lines
            .iter()
            .rev()
            .take(n)
            .map(|line| (&line.text, line.why.as_deref()))
    }

    /// Most recent message first, each with its why and its kind.
    pub fn recent_with_kind(
        &self,
        n: usize,
    ) -> impl Iterator<Item = (&String, Option<&str>, LineKind)> {
        self.lines
            .iter()
            .rev()
            .take(n)
            .map(|line| (&line.text, line.why.as_deref(), line.kind))
    }

    /// Most recent message first, each with its why, its kind and its mark
    /// (a line without one, from a loaded log, is `Plain` with no thread).
    pub fn recent_with_mark(
        &self,
        n: usize,
    ) -> impl Iterator<Item = (&String, Option<&str>, LineKind, Mark)> {
        self.lines
            .iter()
            .rev()
            .take(n)
            .map(|line| (&line.text, line.why.as_deref(), line.kind, line.mark))
    }
}
