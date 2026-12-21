//! What an action does that may give a foe its free blow. The rules that answer it stay in
//! `opportunity`, which re-exports this.

/// What an action does that may give a foe its free blow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Provoked {
    /// A step to `to`: only a foe whose reach `to` leaves strikes.
    Step { to: (i32, i32) },
    /// A shot, throw or bolt loosed: every foe in reach strikes.
    Shot,
}
