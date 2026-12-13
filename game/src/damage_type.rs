//! How a blow or a spell harms (ADR 0012, 0037): a damage type is an entry in
//! `data/damage.ron`, so a new one (psychic) is data, not code. Names in data
//! and saves, `DamageTypeId`s at runtime (as skills, ADR 0017).
//!
//! Components that hold types (`Weapon`, `Armor`, `Natural`…) are plain and
//! serialize straight from blueprints and into saves, so an id has to find its
//! name with no table in its hand: the table of the content being read or
//! saved is set for that reading with `scoped` (`Blueprints::load`, the save
//! and load). Outside one there is no table, and reading or writing a type is
//! a serde error: a fallback to the game's own seven would work until content
//! added an eighth. Ids are file order, so one build's ids never reach a save.

use std::cell::RefCell;
use std::fmt;
use std::path::Path;

use serde::de::{self, EnumAccess, MapAccess, VariantAccess, Visitor};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::blueprint::{BlueprintError, ron_options};

/// How many types there are at most: a set of them is one `u16`, an `Armor`
/// one array.
pub const MAX: usize = 16;

/// The game's own: a file must list them first, in this order, so their ids
/// are fixed and code that names one (a natural blow is `BLUNT`, burning is
/// `FIRE`, the physical three weigh armor) needs no table. The last three are
/// elements, which spells carry (ADR 0014); acid is the Mire's (phases).
pub(crate) const OWN: [&str; 7] = [
    "Slashing", "Blunt", "Piercing", "Fire", "Cold", "Shock", "Acid",
];

/// Index into the damage types, in file order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DamageTypeId(u8);

impl DamageTypeId {
    pub(crate) const SLASHING: Self = Self(0);
    pub(crate) const BLUNT: Self = Self(1);
    pub(crate) const PIERCING: Self = Self(2);
    pub(crate) const FIRE: Self = Self(3);
    #[cfg(test)]
    pub(crate) const COLD: Self = Self(4);
    #[cfg(test)]
    pub(crate) const SHOCK: Self = Self(5);
    #[cfg(test)]
    pub(crate) const ACID: Self = Self(6);

    pub(crate) fn index(self) -> usize {
        usize::from(self.0)
    }

    const fn bit(self) -> u16 {
        1 << self.0
    }
}

/// A name as serde wants a unit variant's: `&'static str`. Content's names are
/// few and fixed, so each is leaked once per thread.
fn interned(name: &str) -> &'static str {
    thread_local! {
        static NAMES: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }
    NAMES.with(|names| {
        let mut names = names.borrow_mut();
        if let Some(&known) = names.iter().find(|&&known| known == name) {
            return known;
        }
        let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
        names.push(leaked);
        leaked
    })
}

/// A damage type is written as a bare name, a unit variant to serde (`Slashing`
/// in `types: [Slashing]`), as it always was in blueprints.
impl Serialize for DamageTypeId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let name = with(|table| table.name(*self).map(interned))
            .map_err(serde::ser::Error::custom)?
            .ok_or_else(|| serde::ser::Error::custom("a damage type the content does not list"))?;
        serializer.serialize_unit_variant("DamageTypeId", u32::from(self.0), name)
    }
}

/// A bare name in the data (`Slashing`, a struct's field `slashing`), which
/// serde hands over as an identifier, not a string.
struct Name(String);

impl<'de> Deserialize<'de> for Name {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Ident;
        impl Visitor<'_> for Ident {
            type Value = Name;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a damage type's name")
            }

            fn visit_str<E: de::Error>(self, name: &str) -> Result<Name, E> {
                Ok(Name(name.to_string()))
            }
        }
        deserializer.deserialize_identifier(Ident)
    }
}

impl<'de> Deserialize<'de> for DamageTypeId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Named;
        impl<'de> Visitor<'de> for Named {
            type Value = DamageTypeId;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a damage type's name")
            }

            fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<DamageTypeId, A::Error> {
                let (Name(name), variant) = data.variant()?;
                variant.unit_variant()?;
                with(|table| table.id(&name))
                    .map_err(de::Error::custom)?
                    .ok_or_else(|| de::Error::custom(format!("unknown damage type {name:?}")))
            }
        }
        deserializer.deserialize_enum("DamageTypeId", &[], Named)
    }
}

/// The kinds of damage one blow carries: a set, so a thrown knife can be both
/// slashing and piercing. Serialized as a list of names (`[Slashing, Piercing]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "Vec<DamageTypeId>", into = "Vec<DamageTypeId>")]
pub struct DamageTypes(u16);

impl DamageTypes {
    pub(crate) const fn single(kind: DamageTypeId) -> Self {
        Self(kind.bit())
    }

    pub fn of(types: &[DamageTypeId]) -> Self {
        types.iter().copied().collect()
    }

    pub fn contains(self, kind: DamageTypeId) -> bool {
        self.0 & kind.bit() != 0
    }

    pub fn iter(self) -> impl Iterator<Item = DamageTypeId> {
        (0..MAX as u8)
            .map(DamageTypeId)
            .filter(move |&kind| self.contains(kind))
    }

    /// For reading: "slashing+piercing"; empty for none.
    pub fn words(self, table: &DamageTypeTable) -> String {
        self.iter()
            .filter_map(|kind| table.noun(kind))
            .collect::<Vec<_>>()
            .join("+")
    }
}

impl FromIterator<DamageTypeId> for DamageTypes {
    fn from_iter<I: IntoIterator<Item = DamageTypeId>>(iter: I) -> Self {
        Self(iter.into_iter().fold(0, |bits, kind| bits | kind.bit()))
    }
}

impl From<Vec<DamageTypeId>> for DamageTypes {
    fn from(types: Vec<DamageTypeId>) -> Self {
        types.into_iter().collect()
    }
}

impl From<DamageTypes> for Vec<DamageTypeId> {
    fn from(types: DamageTypes) -> Self {
        types.iter().collect()
    }
}

/// Flat damage reduction per kind of damage; worn pieces add up per kind.
/// Elemental kinds are resistances, read the same way. Serialized as a map of
/// each kind's noun to what it takes off (`Armor(slashing: 1, fire: 3)`), the
/// kinds it does not resist left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Armor([i32; MAX]);

impl Armor {
    /// `value` against every physical kind (the game's own three); no
    /// elemental resistance.
    pub fn uniform(value: i32) -> Self {
        Self::default()
            .with(DamageTypeId::SLASHING, value)
            .with(DamageTypeId::BLUNT, value)
            .with(DamageTypeId::PIERCING, value)
    }

    /// Resists `kind` by `value` and nothing else.
    pub fn only(kind: DamageTypeId, value: i32) -> Self {
        Self::default().with(kind, value)
    }

    /// This, with `kind` resisted by `value`.
    #[must_use]
    pub fn with(mut self, kind: DamageTypeId, value: i32) -> Self {
        if let Some(slot) = self.0.get_mut(kind.index()) {
            *slot = value;
        }
        self
    }

    /// How much of it there is to wear: the physical kinds summed, since
    /// resisting an element weighs nothing.
    pub fn weight(self) -> i32 {
        self.0[..3].iter().sum()
    }

    /// Each physical kind it resists, resisted `shift` more (never below
    /// nothing): the craft's quality.
    #[must_use]
    pub(crate) fn shifted_physical(mut self, shift: i32) -> Self {
        for value in self.0[..3].iter_mut().filter(|value| **value > 0) {
            *value = (*value + shift).max(0);
        }
        self
    }

    pub fn of(self, kind: DamageTypeId) -> i32 {
        self.0.get(kind.index()).copied().unwrap_or(0)
    }

    /// What this armor takes off a blow of `types`: the kind it resists
    /// *least*, so a blow carrying several kinds goes through the weakest
    /// spot (ADR 0012). A blow of no kind (effect damage) is not resisted.
    pub fn against(self, types: DamageTypes) -> i32 {
        types.iter().map(|kind| self.of(kind)).min().unwrap_or(0)
    }

    pub fn plus(self, other: Armor) -> Armor {
        let mut sum = self;
        for (mine, theirs) in sum.0.iter_mut().zip(other.0) {
            *mine += theirs;
        }
        sum
    }
}

impl Serialize for Armor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let named: Vec<(String, i32)> = with(|table| {
            self.0
                .iter()
                .enumerate()
                .filter(|&(_, &value)| value != 0)
                .filter_map(|(at, &value)| {
                    let kind = DamageTypeId(u8::try_from(at).ok()?);
                    Some((table.noun(kind)?.to_string(), value))
                })
                .collect()
        })
        .map_err(serde::ser::Error::custom)?;
        let mut armor = serializer.serialize_struct("Armor", named.len())?;
        for (noun, value) in &named {
            armor.serialize_field(interned(noun), value)?;
        }
        armor.end()
    }
}

impl<'de> Deserialize<'de> for Armor {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Resists;
        impl<'de> Visitor<'de> for Resists {
            type Value = Armor;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("damage types' nouns and what they resist")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Armor, A::Error> {
                let mut armor = Armor::default();
                while let Some((Name(noun), value)) = map.next_entry::<Name, i32>()? {
                    let kind = with(|table| table.by_noun(&noun))
                        .map_err(de::Error::custom)?
                        .ok_or_else(|| {
                            de::Error::custom(format!("armor resists unknown damage type {noun:?}"))
                        })?;
                    armor = armor.with(kind, value);
                }
                Ok(armor)
            }
        }
        deserializer.deserialize_struct("Armor", &[], Resists)
    }
}

#[derive(Debug, Clone, Deserialize)]
struct DamageDef {
    name: String,
    /// How it reads in the log and on an item ("slashing"); also the key an
    /// `Armor` names it by.
    noun: String,
    /// What the character sheet marks its armor with ("S"); a type without one
    /// is not on the sheet.
    #[serde(default)]
    abbr: Option<String>,
    /// The skill (by name) that striking with it trains, if any.
    #[serde(default)]
    trains: Option<String>,
    /// The skills (by name) being hurt by it trains.
    #[serde(default)]
    tempers: Vec<String>,
    /// What a blow of it does, third person: "cuts" (docs/plans/log-reading.md).
    /// A type without one reads "hurts".
    #[serde(default)]
    verb: Option<String>,
}

/// The game's own physical three, which temper Toughness without a file.
fn kind_physical(noun: &str) -> bool {
    matches!(noun, "slashing" | "blunt" | "piercing")
}

/// The damage types content gives, in file order.
#[derive(Debug, Clone)]
pub struct DamageTypeTable(Vec<DamageDef>);

/// Content without a damage file still has the game's own seven.
impl Default for DamageTypeTable {
    fn default() -> Self {
        let own = [
            ("slashing", Some("S"), Some("Slash"), "cuts"),
            ("blunt", Some("B"), Some("Blunt"), "bludgeons"),
            ("piercing", Some("P"), Some("Pierce"), "pierces"),
            ("fire", Some("F"), None, "burns"),
            ("cold", Some("C"), None, "chills"),
            ("shock", Some("E"), None, "shocks"),
            ("acid", None, None, "eats at"),
        ];
        Self(
            OWN.iter()
                .zip(own)
                .map(|(name, (noun, abbr, trains, verb))| DamageDef {
                    name: (*name).to_string(),
                    noun: noun.to_string(),
                    abbr: abbr.map(str::to_string),
                    trains: trains.map(str::to_string),
                    tempers: if kind_physical(noun) {
                        vec!["Toughness".to_string()]
                    } else {
                        Vec::new()
                    },
                    verb: Some(verb.to_string()),
                })
                .collect(),
        )
    }
}

impl DamageTypeTable {
    /// The game's own and `more` (a name, which is also its noun lowercased),
    /// as a file would list them: for tests of a type the content adds.
    #[cfg(test)]
    pub(crate) fn listing(more: &[&str]) -> Self {
        let mut table = Self::default();
        table.0.extend(more.iter().map(|name| DamageDef {
            name: (*name).to_string(),
            noun: name.to_lowercase(),
            abbr: None,
            trains: None,
            tempers: Vec::new(),
            verb: None,
        }));
        table
    }

    /// The type named `name`.
    pub fn id(&self, name: &str) -> Option<DamageTypeId> {
        let at = self.0.iter().position(|def| def.name == name)?;
        u8::try_from(at).ok().map(DamageTypeId)
    }

    fn by_noun(&self, noun: &str) -> Option<DamageTypeId> {
        let at = self.0.iter().position(|def| def.noun == noun)?;
        u8::try_from(at).ok().map(DamageTypeId)
    }

    pub fn name(&self, id: DamageTypeId) -> Option<&str> {
        self.0.get(id.index()).map(|def| def.name.as_str())
    }

    /// How it reads: "slashing".
    pub fn noun(&self, id: DamageTypeId) -> Option<&str> {
        self.0.get(id.index()).map(|def| def.noun.as_str())
    }

    /// What a blow of `id` does to what it hits: "cuts".
    pub fn verb(&self, id: DamageTypeId) -> &str {
        self.0
            .get(id.index())
            .and_then(|def| def.verb.as_deref())
            .unwrap_or("hurts")
    }

    /// Every type, in file order.
    pub fn ids(&self) -> impl Iterator<Item = DamageTypeId> + use<> {
        (0..self.0.len()).filter_map(|at| u8::try_from(at).ok().map(DamageTypeId))
    }

    /// What the sheet marks its armor with, if it shows it.
    pub fn abbr(&self, id: DamageTypeId) -> Option<&str> {
        self.0.get(id.index())?.abbr.as_deref()
    }

    /// The names of the skills being hurt by `id` trains.
    pub(crate) fn tempers(&self, id: DamageTypeId) -> &[String] {
        self.0
            .get(id.index())
            .map_or(&[], |def| def.tempers.as_slice())
    }

    /// The name of the skill striking with `id` trains.
    pub(crate) fn trains(&self, id: DamageTypeId) -> Option<&str> {
        self.0.get(id.index())?.trains.as_deref()
    }
}

thread_local! {
    static SCOPE: RefCell<Option<DamageTypeTable>> = const { RefCell::new(None) };
}

/// Puts the previous table back, even if what ran under `scoped` panics.
struct Restore(Option<DamageTypeTable>);

impl Drop for Restore {
    fn drop(&mut self) {
        SCOPE.with(|scope| *scope.borrow_mut() = self.0.take());
    }
}

/// Runs `read` with `table` as the one ids are named by: for reading blueprints
/// and for saving and loading a game.
pub(crate) fn scoped<T>(table: &DamageTypeTable, read: impl FnOnce() -> T) -> T {
    let _restore = Restore(SCOPE.with(|scope| scope.replace(Some(table.clone()))));
    read()
}

/// What `read` finds in the table in scope. Outside `scoped` there is none, so
/// reading or writing a damage type is an error, not a fallback to the game's
/// own seven: that would work until content added an eighth.
fn with<T>(read: impl FnOnce(&DamageTypeTable) -> T) -> Result<T, &'static str> {
    SCOPE.with(|scope| match &*scope.borrow() {
        Some(table) => Ok(read(table)),
        None => Err("a damage type read outside a content scope"),
    })
}

/// Reads `data/damage.ron`; without one, the game's own seven.
pub(crate) fn read(data: &Path) -> Result<DamageTypeTable, BlueprintError> {
    let path = data.join("damage.ron");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(DamageTypeTable::default());
        }
        Err(err) => return Err(BlueprintError::Io(path, err)),
    };
    let list: Vec<DamageDef> = ron_options()
        .from_str(&text)
        .map_err(|err| BlueprintError::Parse(path.clone(), Box::new(err)))?;
    let table = DamageTypeTable(list);
    check(&table)?;
    Ok(table)
}

fn check(table: &DamageTypeTable) -> Result<(), BlueprintError> {
    let bad = |why: String| Err(BlueprintError::BadDamageType(why));
    if table.0.len() > MAX {
        return bad(format!("{} types, at most {MAX}", table.0.len()));
    }
    for (at, def) in table.0.iter().enumerate() {
        if table.0[..at].iter().any(|other| other.name == def.name) {
            return bad(format!("{:?} is listed twice", def.name));
        }
        if table.0[..at].iter().any(|other| other.noun == def.noun) {
            return bad(format!("the noun {:?} is used twice", def.noun));
        }
    }
    for (at, own) in OWN.iter().enumerate() {
        if table.0.get(at).is_none_or(|def| def.name != *own) {
            return bad(format!("{own:?}, the game's own, must be entry {at}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_lists_the_game_s_own_first() {
        let table = read(&crate::testkit::data()).expect("the data's damage types load");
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
            ron_options().from_str("Armor(slashing: 1, fire: 3)")
        })
        .expect("reads");
        assert_eq!(
            armor,
            Armor::only(DamageTypeId::SLASHING, 1).with(DamageTypeId::FIRE, 3)
        );
    }
}
