//! How the player's life is ending: what last hurt them, whether they are resting, and the
//! death once it comes. One struct, so that these are read and written together is in the type.

use crate::base::view::DeathView;

/// What kind of thing last hurt the player, taken when the damage landed: the cause's entity
/// may be gone by the time the death is told, so a kind is copied, never a reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HurtKind {
    /// A creature's blow, shot or spell, or anything else aimed at them.
    Blow,
    /// A fall: something the character did to themselves.
    Fall,
    /// The `Bleeding` effect's tick.
    Bleed,
    /// Any other effect's tick.
    Effect,
}

/// What last hurt the player: what it reads as ("the goblin's blow"), how much, and its kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hurt {
    pub by: String,
    pub amount: i32,
    pub kind: HurtKind,
}

impl Hurt {
    /// What a death names when nothing hurt the player that the state saw.
    pub fn unseen() -> Self {
        Self {
            by: "something unseen".to_string(),
            amount: 0,
            kind: HurtKind::Blow,
        }
    }
}

/// Only `over` is saved: the rest is bookkeeping of one session's turns, empty after a load,
/// and a dead character's save is gone.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Fate {
    /// Set when the player dies; the scheduler stops and input is ignored.
    pub over: bool,
    /// What last hurt the player: what a death names (docs/plans/legibility.md).
    #[serde(skip)]
    pub hurt: Option<Hurt>,
    /// Whether a turn of rest (`rest::rest_step`) is being taken.
    #[serde(skip)]
    pub resting: bool,
    /// The turn the last rest ended: what a death says of rest (`DeathView`).
    #[serde(skip)]
    pub last_rest: Option<u64>,
    /// How the player died, once they have.
    #[serde(skip)]
    pub death: Option<DeathView>,
}
