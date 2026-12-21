mod base;
mod rules;

// An inline module re-exporting a file module: a test may reach it, base may not.
pub mod shim {
    pub use crate::rules::*;
}
