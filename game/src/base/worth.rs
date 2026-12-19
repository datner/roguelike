//! What a find is worth (docs/plans/prosperity.md): the part that makes a
//! thing a valuable rather than junk. A find has it only if it passes one of
//! the three uses (feed the camp, show it, trade it out); the surface-common
//! has none, and junk is fine.

use serde::{Deserialize, Serialize};

/// What kind of worth: decides which use of the camp takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tag {
    Ore,
    Food,
    Trophy,
    Goods,
}

/// A value and the kind it counts as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worth {
    pub value: u32,
    pub tag: Tag,
}

#[cfg(test)]
mod tests {
    use crate::testkit;

    #[test]
    fn every_worth_is_positive() {
        let blueprints = testkit::blueprints();
        let worths = blueprints.worths();
        assert!(!worths.is_empty(), "no blueprint has a Worth");
        for (id, worth) in worths {
            assert!(worth.value > 0, "{id:?} has a worth of 0");
        }
    }
}
