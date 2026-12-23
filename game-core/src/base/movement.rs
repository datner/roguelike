//! The step, wait and move payloads. The rules that move and resolve them stay in
//! `assembly::movement`, which re-exports these.

use hecs::Entity;

use crate::base::action::{On, Verb};
use crate::base::input::Dir;
use crate::base::state::GameState;
use crate::cost;

/// Doing nothing for a standard action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wait {
    pub actor: Entity,
}

impl Verb for Wait {
    const NAME: &'static str = "Wait";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }
}

impl Wait {
    pub fn on(&self, _state: &GameState) -> On {
        On::Nothing
    }

    pub fn cost(&self, _state: &GameState) -> Option<i64> {
        Some(cost::WAIT)
    }

    pub fn ask(&self, _state: &GameState) {}
}

/// A step one tile `dir`ward, or a bump at what is there: a door opens, a
/// creature is attacked, your own summon trades places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Move {
    pub actor: Entity,
    pub dir: Dir,
}

impl Verb for Move {
    const NAME: &'static str = "Move";
    type Ask = Step;
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub to: Option<(i32, i32)>,
    pub stumble_bp: Option<u32>,
}
