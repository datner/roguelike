//! Changes to an effect's duration, as a value, and the arithmetic applying one.

use crate::base::entity::Timed;
use crate::base::time::Tick;

/// 10 000 basis points = 100%.
pub const BASIS_POINTS: u64 = 10_000;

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

impl DurationChange {
    /// The new total duration of `timed` when this change is applied at `now`.
    pub fn apply(self, timed: Timed, now: Tick) -> u64 {
        match self {
            DurationChange::ScaleTotal(bp) => scale(timed.duration, bp),
            DurationChange::ScaleRemaining(bp) => {
                let elapsed = now.since(timed.start).min(timed.duration);
                elapsed + scale(timed.duration - elapsed, bp)
            }
            DurationChange::AddTicks(ticks) if ticks >= 0 => {
                timed.duration.saturating_add(ticks.unsigned_abs())
            }
            DurationChange::AddTicks(ticks) => timed.duration.saturating_sub(ticks.unsigned_abs()),
        }
    }
}

fn scale(ticks: u64, bp: u32) -> u64 {
    let scaled = u128::from(ticks) * u128::from(bp) / u128::from(BASIS_POINTS);
    u64::try_from(scaled).unwrap_or(u64::MAX)
}
