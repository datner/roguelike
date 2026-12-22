//! The technique list's row, as a value; `technique::techniques` fills it.

use crate::base::entity::Shape;
use crate::base::input::ItemRef;

/// One technique the player knows, for the technique list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TechniqueView {
    pub technique: ItemRef,
    /// Bare noun, e.g. "lunge".
    pub name: String,
    pub reach: i32,
    /// The ground it sweeps; `None` for one blow.
    pub shape: Option<Shape>,
    /// Damage range before the target's defences.
    pub damage: (i32, i32),
    /// Turns until it can be performed again; 0 when ready.
    pub recharging: u64,
    /// Turns it recharges for once performed.
    pub recharge: u64,
    /// Percent more it deals into an opening, and it ends one; 0 if it spends none.
    pub spends: u32,
    /// The styles whose bonuses it has now, by name.
    pub styled: Vec<String>,
    /// What each style it has now changes, so a list can say what the note
    /// "with Bow dancing" is worth.
    pub changes: Vec<StyleChange>,
    /// For a step of a form: which, of how many the player knows; `None`
    /// unless they know two steps or more of it.
    pub step: Option<(u32, u32)>,
    /// From the player's origin, never learned (ADR 0025).
    pub ability: bool,
    /// Why it can't be performed now, if it can't.
    pub blocked: Option<String>,
}

/// What one style's bonus changes in a technique, by the style's name. Each
/// number is a change (percent, or points of accuracy), 0 where it changes
/// nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleChange {
    pub style: String,
    pub accuracy: i32,
    pub damage_pct: i32,
    pub recharge_pct: i32,
    pub stamina_pct: i32,
    /// It adds an effect to the full hit.
    pub rider: bool,
}
