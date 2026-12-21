use crate::base::entity::SpawnSeq;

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
    pub facts: crate::base::telling::Facts,
}

/// A frontend's handle on an item: its `SpawnSeq`, which is unique, stable
/// across saves, and says nothing about hecs ids. Public, since a made-up
/// one is harmless: `take_turn` only resolves refs to items the player holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemRef(pub SpawnSeq);
