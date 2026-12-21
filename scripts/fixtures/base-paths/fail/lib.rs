mod base;
mod rules;

// An inline module re-exporting a file module: base may reach it by path.
pub mod shim {
    pub use crate::rules::*;
}
