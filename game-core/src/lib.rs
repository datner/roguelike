//! The kernel, the closed lists and the core vocabulary (docs/plans/core-lift.md).

/// Hard ceiling on any single loop over dynamic data or iterator.
pub const MAX_ITERATIONS: usize = 1_000_000;
/// Hard ceiling on recursive nesting depth.
pub const MAX_DEPTH: usize = 256;

pub mod base;
pub use base::blueprints::Blueprints;
pub use base::cell::Rgb;
pub use base::entity::FlightLook;
pub use base::input::Dir;
pub use base::*;
