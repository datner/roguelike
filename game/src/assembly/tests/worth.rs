use crate::testkit;
use serde::{Deserialize, Serialize};

#[test]
fn every_worth_is_positive() {
    let blueprints = testkit::blueprints();
    let worths = blueprints.worths();
    assert!(!worths.is_empty(), "no blueprint has a Worth");
    for (id, worth) in worths {
        assert!(worth.value > 0, "{id:?} has a worth of 0");
    }
}
