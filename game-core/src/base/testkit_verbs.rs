//! The test-only verbs `Command::Eat` and `Resist` carry: payloads and their
//! `Verb` data, so the closed list names nothing outside `base`. Their rules
//! (`EatRules`, `ResistRules`) stay in `testkit`.

use hecs::Entity;

use crate::base::action::Verb;

/// Marks food that has been eaten. `Eat`'s Do leaves the food in the world,
/// so `Done<Eat>` still reaches it (a despawned entity has no holders).
#[derive(Debug, Clone, Copy)]
pub struct Eaten;

/// The one verb a new kind of action takes: a type and its `impl Verb`, with
/// a `Command` variant (`add-command`). `actor` eats `food`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eat {
    pub actor: Entity,
    pub food: Entity,
}

/// The three answers `EatRules` (in `game`'s testkit) forwards to: inherent here, because an
/// inherent impl can't sit in another crate than its type.
impl Eat {
    pub fn on(&self, _state: &crate::base::state::GameState) -> crate::base::action::On {
        crate::base::action::On::Item(self.food)
    }

    pub fn cost(&self, _state: &crate::base::state::GameState) -> Option<i64> {
        Some(crate::base::cost::WAIT)
    }

    pub fn ask(&self, _state: &crate::base::state::GameState) {}
}

impl Verb for Eat {
    const NAME: &'static str = "Eat";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.food)]
    }
}

/// What `Consider<Resist>` asks: the chance, out of 10 000, that it passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pass {
    pub pass_bp: u32,
}

/// A check: `who` resists `against`. Its Do rolls (one draw on the combat
/// stream, as a Consider may not draw) and reports whether it passed, so a
/// part on `Done<Resist>` answers either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resist {
    pub who: Entity,
    pub against: Entity,
}

impl Verb for Resist {
    const NAME: &'static str = "Resist";
    type Ask = Pass;
    /// Whether it passed.
    type Result = bool;

    fn actor(&self) -> Entity {
        self.who
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.who), Some(self.against)]
    }
}
