//! What an action is, as a value: a small set of `MeansId`s. The table that names them from
//! `data/means.ron` and every rule over them stay in `means`, which re-exports these.

/// Index into the means, in file order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct MeansId(pub(crate) u16);

impl MeansId {
    /// A blow in hand.
    pub(crate) const MELEE: Self = Self(0);
    /// A shot or a throw.
    pub(crate) const MISSILE: Self = Self(1);
    /// A cast's or a rune's strike.
    pub(crate) const SPELL: Self = Self(2);
}

/// What an action is: a small set of means (nothing, for a step or a wait).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Means(pub(crate) Vec<MeansId>);

impl Means {
    pub(crate) fn of(id: MeansId) -> Self {
        Self(vec![id])
    }
}
