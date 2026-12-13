//! Windowed frontend on eframe/egui (ADR 0020): maps keys to `front`'s inputs and draws, keyboard first, the mouse a shortcut onto the same flows. No game or flow rules here.

pub mod app;
pub mod dust;
pub mod embers;
pub mod fx;
pub mod ground;
pub mod help;
pub mod input;
pub mod map_view;
pub mod menu_view;
pub mod modes;
pub mod panels;
pub mod ripple;
pub mod scene;
pub mod sound;
pub mod speech;
pub mod sprites;
pub mod theme;

mod hash;

#[cfg(test)]
mod testing;
