//! The assembly: routing, `GameState`'s constructors and the render, which name every system.

pub(crate) mod attack;
pub mod content;
pub(crate) mod death;
pub(crate) mod movement;
mod new;
pub(crate) use new::event_registry;
mod populate;
pub(crate) mod render;
pub(crate) mod route;
pub(crate) mod screen;
