//! The help screen: every bound key by mode, straight from the key tables in `input.rs`, so it cannot go stale.

use eframe::egui;

use crate::input::{HelpRow, help};
use crate::modes::{NARROW, centred_window};
use crate::theme::{self, BRIGHT, DIM, FG, boxed};

/// Rows shown at once.
pub const VISIBLE: usize = 20;
/// Cells the keys column takes.
const KEYS: usize = 12;

/// How far the help can scroll: what `Session::set_help_extent` is told.
pub fn extent() -> usize {
    help().len().saturating_sub(VISIBLE)
}

/// The window, `scroll` rows down.
pub fn window(ui: &egui::Ui, scroll: usize) {
    let rows = help();
    let scroll = scroll.min(rows.len().saturating_sub(VISIBLE));
    centred_window(ui, "help", NARROW, |ui| {
        boxed(
            ui,
            theme::title("Help"),
            Some("↑↓ scroll  Esc close"),
            |ui| {
                for row in rows.iter().skip(scroll).take(VISIBLE) {
                    match row {
                        HelpRow::Heading(title) => ui.label(theme::line(title, BRIGHT)),
                        HelpRow::Key { keys, what } => {
                            ui.label(theme::line(&format!("  {keys:<KEYS$}{what}"), FG))
                        }
                    };
                }
                // A steady height, so the box does not jump at the end.
                for _ in rows.len().saturating_sub(scroll).min(VISIBLE)..VISIBLE {
                    ui.label(theme::line("", DIM));
                }
            },
        );
    });
}
