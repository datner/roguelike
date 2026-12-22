use crate::base::means::{Means, MeansId};
use crate::base::means_table::*;

#[test]
fn the_data_lists_the_game_s_own_first() {
    let table = crate::testkit::table::<MeansTable>(&crate::testkit::data())
        .expect("the data's means load");
    assert_eq!(table.id("Melee"), Some(MeansId::MELEE));
    assert_eq!(table.id("Missile"), Some(MeansId::MISSILE));
    assert_eq!(table.id("Spell"), Some(MeansId::SPELL));
}

#[test]
fn a_file_missing_one_of_the_own_is_refused() {
    let mut table = MeansTable::default();
    table.0.remove(1);
    assert!(check(&table).is_err());
}

#[test]
fn a_means_is_listed_once() {
    let mut table = MeansTable::default();
    let again = table.0[0].clone();
    table.0.push(again);
    assert!(check(&table).is_err());
}

#[test]
fn only_a_blow_is_melee_and_a_spell_does_not_roll() {
    let table = MeansTable::default();
    assert!(table.melee(&Means::of(MeansId::MELEE)));
    assert!(!table.melee(&Means::of(MeansId::MISSILE)));
    assert!(!table.melee(&Means::of(MeansId::SPELL)));
    assert!(table.rolls(&Means::of(MeansId::MISSILE)));
    assert!(!table.rolls(&Means::of(MeansId::SPELL)));
    assert!(!table.rolls(&Means::default()));
}
