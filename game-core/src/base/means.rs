//! What an action is, as a value: a small set of `MeansId`s. The table that names them from
//! `data/means.ron` and every rule over them stay in `means`, which re-exports these.

/// Index into the means, in file order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MeansId(pub u16);

impl MeansId {
    /// A blow in hand.
    pub const MELEE: Self = Self(0);
    /// A shot or a throw.
    pub const MISSILE: Self = Self(1);
    /// A cast's or a rune's strike.
    pub const SPELL: Self = Self(2);
}

/// What an action is: a small set of means (nothing, for a step or a wait).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Means(pub Vec<MeansId>);

impl Means {
    pub fn of(id: MeansId) -> Self {
        Self(vec![id])
    }
}
