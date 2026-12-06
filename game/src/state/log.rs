//! The message log: one line type, so a line's text, why, kind and mark can
//! never drift apart. Only the texts are saved.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::action::{ActionId, VerbId};
use crate::cell::Rgb;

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
    /// Lasting effects (their `SpawnSeq`) against the line that opened them.
    threads: Vec<(u64, u64)>,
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
}

/// A line's place in the cause chain. A line's number is `pushed` as it
/// stood after the line was pushed (the newest line's is `pushed()`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mark {
    pub class: LineClass,
    /// The number of the line this one follows from; `None` starts a chain.
    pub parent: Option<u64>,
    /// Set off as a reaction (a riposte) to the line it follows.
    pub reaction: bool,
    /// The glyph and colour of whoever started the chain (or the reactor, for
    /// a reaction's first line); `None` where nothing with a look did.
    pub glyph: Option<(char, Rgb)>,
    /// The number of the line that opened the effect this line comes from.
    pub lasting: Option<u64>,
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
    /// The nearest of it and its causes that was set off as a reaction: it
    /// and all it causes are the reaction's.
    pub reaction_root: Option<ActionId>,
    /// The root actor's, read now so a dead actor still has one.
    pub root_glyph: Option<(char, Rgb)>,
    /// The reaction root's actor's.
    pub reactor_glyph: Option<(char, Rgb)>,
    /// The `SpawnSeq` of the effect this action is the doing of, if it is.
    pub lasting: Option<u64>,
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

    /// Remembers that the newest line opened the effect `seq`.
    pub(crate) fn opened(&mut self, seq: u64) {
        if self.pushed > 0 {
            self.threads.push((seq, self.pushed));
        }
    }

    /// The turn is over: its actions' ids mean nothing now.
    pub(crate) fn end_turn(&mut self) {
        self.by_action.clear();
    }

    fn mark_for(&self, kind: LineKind, number: u64) -> Mark {
        let kept = match kind {
            LineKind::Growth => Some(LineClass::Growth),
            LineKind::Hint => Some(LineClass::Hint),
            LineKind::Event => None,
        };
        let opening = self.opening.then_some(LineClass::Opening);
        let Some(stamp) = &self.during else {
            return Mark {
                class: kept.or(opening).unwrap_or_default(),
                ..Mark::default()
            };
        };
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
        let glyph = if parent.is_none() {
            stamp.root_glyph
        } else if stamp
            .reaction_root
            .is_some_and(|root| follows(root).is_none())
        {
            stamp.reactor_glyph
        } else {
            None
        };
        let oldest = number.saturating_sub(499);
        let lasting = stamp.lasting.and_then(|seq| {
            self.threads
                .iter()
                .rev()
                .find(|&&(opened, line)| opened == seq && line >= oldest)
                .map(|&(_, line)| line)
        });
        Mark {
            class: kept.or(opening).unwrap_or(class),
            parent,
            reaction: stamp.reaction_root.is_some(),
            glyph,
            lasting,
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
        let mark = self.mark_for(kind, self.pushed + 1);
        self.lines.push_back(Line {
            text: message.into(),
            why,
            kind,
            mark,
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
            let oldest = self.pushed - self.lines.len() as u64 + 1;
            self.threads.retain(|&(_, line)| line >= oldest);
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
