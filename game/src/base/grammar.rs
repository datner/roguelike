//! Log-message grammar: every sentence about an entity goes through a
//! `Subject`. The rest of the grammar stays in `grammar`, which re-exports this.

use hecs::Entity;

use crate::base::entity::{Name, Player};
use crate::base::state::Reads;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    /// "you", "the goblin", or "something" for an unnamed entity.
    noun: String,
    second_person: bool,
}

impl Subject {
    /// The player is "you"; anything with a `Name` is "the <name>".
    pub(crate) fn of(reads: Reads<'_>, entity: Entity) -> Self {
        if reads.part::<Player>(entity).is_some() {
            return Self::you();
        }
        match reads.part::<Name>(entity) {
            Some(name) => Self::the(&name.0),
            None => Self {
                noun: "something".to_string(),
                second_person: false,
            },
        }
    }

    pub fn you() -> Self {
        Self {
            noun: "you".to_string(),
            second_person: true,
        }
    }

    pub fn the(name: &str) -> Self {
        Self {
            noun: format!("the {name}"),
            second_person: false,
        }
    }

    /// "you" / "the goblin".
    pub fn noun(&self) -> &str {
        &self.noun
    }

    /// "your" / "the goblin's".
    pub fn possessive(&self) -> String {
        if self.second_person {
            "your".to_string()
        } else {
            format!("{}'s", self.noun)
        }
    }

    /// `base` ("take", "be") conjugated to agree with this subject.
    pub fn verb(&self, base: &str) -> String {
        if self.second_person {
            match base {
                "be" => "are".to_string(),
                _ => base.to_string(),
            }
        } else {
            third_person_singular(base)
        }
    }

    /// What is said of this subject: "takes 3 damage". A sentence is a
    /// subject and one of these; the log joins several under one subject.
    pub fn predicate(&self, verb: &str, rest: &str) -> String {
        let mut out = self.verb(verb);
        if !rest.is_empty() {
            out.push(' ');
            out.push_str(rest);
        }
        out
    }

    /// "<Subject> <verb>[ <rest>]." — e.g. `sentence("take", "3 damage")`.
    pub fn sentence(&self, verb: &str, rest: &str) -> String {
        capitalize(&format!("{} {}.", self.noun, self.predicate(verb, rest)))
    }
}

fn third_person_singular(base: &str) -> String {
    match base {
        "be" => return "is".to_string(),
        "have" => return "has".to_string(),
        _ => {}
    }
    if ["s", "sh", "ch", "x", "z", "o"]
        .iter()
        .any(|end| base.ends_with(end))
    {
        return format!("{base}es");
    }
    if let Some(stem) = base.strip_suffix('y')
        && !stem.ends_with(['a', 'e', 'i', 'o', 'u'])
    {
        return format!("{stem}ies");
    }
    format!("{base}s")
}

/// Uppercases the first character.
pub fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
