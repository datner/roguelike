use crate::base::blueprint::BlueprintError;
use crate::base::damage_type::*;
use serde::de::{self, EnumAccess, MapAccess, VariantAccess, Visitor};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::cell::RefCell;
use std::fmt;

#[test]
fn the_data_lists_the_game_s_own_first() {
    let table = crate::content::table::<DamageTypeTable>(&crate::testkit::data())
        .expect("the data's damage types load");
    for (at, name) in OWN.iter().enumerate() {
        assert_eq!(table.id(name).map(DamageTypeId::index), Some(at));
    }
}

#[test]
fn a_file_missing_one_of_the_own_or_listing_one_twice_is_refused() {
    let mut table = DamageTypeTable::default();
    let again = table.0[0].clone();
    table.0.push(again);
    assert!(check(&table).is_err());
    let mut table = DamageTypeTable::default();
    table.0.remove(2);
    assert!(check(&table).is_err());
}

#[test]
fn armor_and_sets_are_saved_by_name_and_read_back_by_the_table_in_scope() {
    let table = DamageTypeTable::listing(&["Psychic"]);
    let psychic = table.id("Psychic").expect("listed");
    let armor = Armor::uniform(1).with(psychic, 4);
    let types = DamageTypes::of(&[DamageTypeId::FIRE, psychic]);
    scoped(&table, || {
        let text = ron::to_string(&(armor, types)).expect("saves");
        assert!(
            text.contains("psychic") && text.contains("Psychic"),
            "{text}"
        );
        let back: (Armor, DamageTypes) = ron::from_str(&text).expect("loads");
        assert_eq!(back, (armor, types));
    });
    // Under a table that does not list it, the name is refused.
    let text = scoped(&table, || ron::to_string(&types).expect("saves"));
    let own = DamageTypeTable::default();
    scoped(&own, || {
        assert!(ron::from_str::<DamageTypes>(&text).is_err())
    });
}

#[test]
fn a_damage_type_outside_a_content_scope_is_an_error() {
    let armor = Armor::uniform(1);
    let err = ron::to_string(&armor).expect_err("no table, no writing");
    assert!(err.to_string().contains("outside a content scope"), "{err}");
    assert!(ron::to_string(&DamageTypeId::FIRE).is_err());
    assert!(ron::from_str::<DamageTypes>("[Fire]").is_err());
    let own = DamageTypeTable::default();
    scoped(&own, || {
        let text = ron::to_string(&armor).expect("saves");
        assert_eq!(ron::from_str::<Armor>(&text).expect("loads"), armor);
    });
}

#[test]
fn armor_reads_the_struct_syntax_content_writes() {
    let armor: Armor = scoped(&DamageTypeTable::default(), || {
        crate::blueprint::ron_options().from_str("Armor(slashing: 1, fire: 3)")
    })
    .expect("reads");
    assert_eq!(
        armor,
        Armor::only(DamageTypeId::SLASHING, 1).with(DamageTypeId::FIRE, 3)
    );
}
