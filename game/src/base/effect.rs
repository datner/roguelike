//! Changes to an effect's duration, as a value. Applying one stays in `effect`.

/// A change to an effect's duration. Integer math, rounding down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationChange {
    /// Scale the whole duration, measured from the start.
    ScaleTotal(u32),
    /// Scale only what is left at the current tick.
    ScaleRemaining(u32),
    /// Lengthen (or, negative, shorten) by a number of ticks; floors at 0.
    AddTicks(i64),
}
