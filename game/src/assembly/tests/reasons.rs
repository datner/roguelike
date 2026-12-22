use crate::base::blueprint::BlueprintError;
use crate::base::reason::ReasonId;
use crate::base::reasons::*;
use serde::Deserialize;

#[test]
fn the_data_lists_the_brackets_own_reason() {
    let reasons =
        crate::content::table::<Reasons>(&crate::testkit::data()).expect("the data's reasons load");
    assert_eq!(reasons.name(reasons.exhausted()), EXHAUSTED);
}

#[test]
fn a_reason_listed_twice_is_refused() {
    let def = |name: &str| ReasonDef {
        name: name.into(),
        says: "No.".into(),
    };
    let own = || OWN.map(|(name, _)| def(name));
    let twice = Reasons([own().to_vec(), vec![def("shield"), def("shield")]].concat());
    assert!(matches!(check(&twice), Err(BlueprintError::BadReasons(_))));
    assert!(check(&Reasons(vec![def(EXHAUSTED), def("shield")])).is_err());
    assert!(check(&Reasons([own().to_vec(), vec![def("shield")]].concat())).is_ok());
}

#[test]
fn words_fill_both_slots() {
    let slotted = Reasons(vec![ReasonDef {
        name: "x".into(),
        says: "Your {with} needs {need}.".into(),
    }]);
    assert_eq!(
        slotted.words(ReasonId(0), "Kick", "feet"),
        "Your Kick needs feet."
    );
}

#[test]
fn a_slot_nobody_fills_is_refused() {
    let def = |says: &str| ReasonDef {
        name: "shield".into(),
        says: says.into(),
    };
    let with = |says: &str| {
        let own = OWN.map(|(name, says)| ReasonDef {
            name: name.into(),
            says: says.into(),
        });
        check(&Reasons([own.to_vec(), vec![def(says)]].concat()))
    };
    assert!(with("Your {with} needs {need}.").is_ok());
    assert!(with("Your {whom} is hurt.").is_err());
    assert!(with("Your {with is hurt.").is_err());
    assert!(with("{}").is_err());
}
