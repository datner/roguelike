/// How the player died (docs/plans/legibility.md): the chain, not just the
/// last blow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeathView {
    /// "the goblin's blow", "the fall into the chasm", "bleeding".
    pub killer: String,
    /// The damage that killed.
    pub amount: i32,
    /// Enemies beside you beyond the first, as you fell.
    pub outnumbered: u32,
    /// The rest budget left on the floor; `None` at camp.
    pub rest_left: Option<u32>,
    /// "The caves, floor 3".
    pub place: String,
    /// The dungeon's name and the floor, `None` at camp.
    pub floor: Option<(String, u32)>,
    /// Killed during a turn of rest.
    pub resting: bool,
    /// Not resting, but within a few turns of a rest's end.
    pub just_woken: bool,
    /// What the death leaves to be told (docs/plans/telling.md).
    pub facts: crate::base::telling::record::Facts,
}

pub use crate::base::input::ItemRef;
