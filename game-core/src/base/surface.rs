use serde::Deserialize;

/// How a dungeon's walls are drawn (docs/plans/terrain-look.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub enum Walls {
    /// `#` at a varying shade: a cave's rough edge.
    #[default]
    Rock,
    /// Box-drawing lines that join their neighbours: built stone.
    Masonry,
    /// `#` at one shade, no variation: the deep Caves' rock, as ordered as it is laid out
    /// (docs/plans/strata.md). No new glyph, so the wrong detail stays unremarked.
    Even,
}
