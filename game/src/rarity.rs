//! Rarity (docs/plans/vaults.md, Decisions): the odds a rolled thing has, drawn by one roll that
//! anything placed by rarity shares. The rarity is drawn first, so each one's odds are exactly its
//! number; the entry is drawn second, by weight, among that rarity's entries that apply here.

use std::path::Path;

use rand::RngExt;
use rand_pcg::Pcg64;
use serde::Deserialize;

use crate::blueprint::{BlueprintError, ron_options};

/// One rarity: its name and its odds in percent (docs/plans/vaults.md).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rarity {
    pub name: String,
    pub odds: u32,
}

/// The rarities, rarest first, their odds summing to 100.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rarities(Vec<Rarity>);

impl Default for Rarities {
    /// Content without `data/rarity.ron` has one rarity, which every entry has.
    fn default() -> Self {
        Self(vec![Rarity {
            name: "common".into(),
            odds: 100,
        }])
    }
}

impl Rarities {
    /// Refused at load, before any roll: a table whose bands would not cover 0..100 exactly
    /// would roll wrong odds without anyone noticing.
    pub(crate) fn new(list: Vec<Rarity>) -> Result<Self, BlueprintError> {
        if list.is_empty() {
            return Err(BlueprintError::BadRarity("lists no rarity".into()));
        }
        for (at, rarity) in list.iter().enumerate() {
            if list[..at].iter().any(|other| other.name == rarity.name) {
                return Err(BlueprintError::BadRarity(format!(
                    "{:?} is listed twice",
                    rarity.name
                )));
            }
        }
        if let Some(rarity) = list.iter().find(|rarity| rarity.odds == 0) {
            return Err(BlueprintError::BadRarity(format!(
                "{:?} has odds 0",
                rarity.name
            )));
        }
        let sum = list
            .iter()
            .fold(0u32, |sum, rarity| sum.saturating_add(rarity.odds));
        if sum != 100 {
            return Err(BlueprintError::BadRarity(format!(
                "the odds sum to {sum}, not 100"
            )));
        }
        Ok(Self(list))
    }

    pub fn all(&self) -> &[Rarity] {
        &self.0
    }

    pub fn knows(&self, name: &str) -> bool {
        self.0.iter().any(|rarity| rarity.name == name)
    }

    /// The last, most common: what an entry that names none has.
    pub fn commonest(&self) -> &str {
        self.0.last().map_or("", |rarity| rarity.name.as_str())
    }
}

/// Reads `data/rarity.ron`; content without one has `Rarities::default()`.
pub(crate) fn read(data: &Path) -> Result<Rarities, BlueprintError> {
    let path = data.join("rarity.ron");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Rarities::default());
        }
        Err(err) => return Err(BlueprintError::Io(path, err)),
    };
    let list: Vec<Rarity> = ron_options()
        .from_str(&text)
        .map_err(|err| BlueprintError::Parse(path.clone(), Box::new(err)))?;
    Rarities::new(list)
}

/// Rolls one entry: a rarity by its odds (one draw), then an entry of that rarity by weight
/// (a second draw). A rarity with no entry here falls to the next commoner one, never a rarer;
/// with none left, nothing, and no second draw.
#[allow(
    dead_code,
    reason = "the stamping slice (vaults 5) is roll's first caller"
)]
pub(crate) fn roll<'a, T>(
    rarities: &Rarities,
    entries: &'a [T],
    rarity_of: impl Fn(&T) -> &str,
    weight_of: impl Fn(&T) -> u32,
    rng: &mut Pcg64,
) -> Option<&'a T> {
    let band = rng.random_range(0..100u32);
    let mut sum = 0;
    let start = rarities.all().iter().position(|rarity| {
        sum += rarity.odds;
        sum > band
    })?;
    let name = rarities.all()[start..]
        .iter()
        .map(|rarity| rarity.name.as_str())
        .find(|name| entries.iter().any(|entry| rarity_of(entry) == *name))?;
    let total: u32 = entries
        .iter()
        .filter(|entry| rarity_of(entry) == name)
        .map(&weight_of)
        .sum();
    if total == 0 {
        // Weights above 0 are checked where entries are loaded; a bare zero has nothing to draw.
        return None;
    }
    let mut pick = rng.random_range(0..total);
    for entry in entries {
        if rarity_of(entry) != name {
            continue;
        }
        let weight = weight_of(entry);
        if pick < weight {
            return Some(entry);
        }
        pick -= weight;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (rarity, weight, name)
    type Entry = (&'static str, u32, &'static str);

    const ROLLS: usize = 10_000;

    fn rarity_of(entry: &Entry) -> &str {
        entry.0
    }

    fn weight_of(entry: &Entry) -> u32 {
        entry.1
    }

    fn table(list: &[(&str, u32)]) -> Rarities {
        let list: Vec<Rarity> = list
            .iter()
            .map(|&(name, odds)| Rarity {
                name: name.to_string(),
                odds,
            })
            .collect();
        Rarities::new(list).unwrap()
    }

    fn usual() -> Rarities {
        table(&[("rare", 10), ("uncommon", 30), ("common", 60)])
    }

    fn rng(seed: u128) -> Pcg64 {
        Pcg64::new(seed, crate::rng::stream::MAP)
    }

    /// The name each roll gives, `"none"` for no entry.
    fn draws(
        rarities: &Rarities,
        entries: &[Entry],
        rolls: usize,
        rng: &mut Pcg64,
    ) -> Vec<&'static str> {
        (0..rolls)
            .map(|_| {
                roll(rarities, entries, rarity_of, weight_of, rng).map_or("none", |entry| entry.2)
            })
            .collect()
    }

    fn count(names: &[&str], name: &str) -> usize {
        names.iter().filter(|n| **n == name).count()
    }

    fn within(got: usize, want: usize) -> bool {
        got.abs_diff(want) <= 200
    }

    #[test]
    fn each_rarity_comes_at_its_odds() {
        let entries = [
            ("rare", 1, "rare"),
            ("uncommon", 1, "uncommon"),
            ("common", 1, "common"),
        ];
        let names = draws(&usual(), &entries, ROLLS, &mut rng(7));
        assert!(within(count(&names, "rare"), 1_000));
        assert!(within(count(&names, "uncommon"), 3_000));
        assert!(within(count(&names, "common"), 6_000));
    }

    #[test]
    fn more_entries_in_one_rarity_leave_the_others_alone() {
        let few = [("common", 1, "one"), ("rare", 1, "r"), ("uncommon", 1, "u")];
        let many = [
            ("common", 1, "one"),
            ("common", 1, "two"),
            ("common", 1, "three"),
            ("common", 1, "four"),
            ("common", 1, "five"),
            ("common", 1, "six"),
            ("rare", 1, "r"),
            ("uncommon", 1, "u"),
        ];
        let a = draws(&usual(), &few, ROLLS, &mut rng(7));
        let b = draws(&usual(), &many, ROLLS, &mut rng(7));
        assert_eq!(count(&a, "r"), count(&b, "r"));
        assert_eq!(count(&a, "u"), count(&b, "u"));
    }

    #[test]
    fn weights_split_a_rarity() {
        let entries = [("common", 1, "a"), ("common", 3, "b")];
        let names = draws(&table(&[("common", 100)]), &entries, ROLLS, &mut rng(7));
        assert!(within(count(&names, "b"), 7_500));
    }

    #[test]
    fn an_empty_rarity_falls_to_the_next_commoner() {
        let entries = [("rare", 1, "r"), ("common", 1, "c")];
        let names = draws(&usual(), &entries, ROLLS, &mut rng(7));
        assert!(within(count(&names, "r"), 1_000));
        assert!(within(count(&names, "c"), 9_000));
    }

    #[test]
    fn an_empty_rarity_never_falls_to_a_rarer() {
        let entries = [("rare", 1, "r")];
        let names = draws(&usual(), &entries, ROLLS, &mut rng(7));
        assert!(within(count(&names, "r"), 1_000));
        assert_eq!(count(&names, "none"), ROLLS - count(&names, "r"));
    }

    #[test]
    fn nothing_to_roll_is_none() {
        let none: [Entry; 0] = [];
        assert!(roll(&usual(), &none, rarity_of, weight_of, &mut rng(7)).is_none());
    }

    #[test]
    fn the_same_seed_rolls_the_same() {
        let entries = [("rare", 1, "r"), ("common", 1, "c")];
        let a = draws(&usual(), &entries, 100, &mut rng(7));
        let b = draws(&usual(), &entries, 100, &mut rng(7));
        assert_eq!(a, b);
    }

    #[test]
    fn a_bad_table_is_refused() {
        let refused = |list: &[(&str, u32)], why: &str| {
            let list: Vec<Rarity> = list
                .iter()
                .map(|&(name, odds)| Rarity {
                    name: name.to_string(),
                    odds,
                })
                .collect();
            let err = Rarities::new(list).unwrap_err();
            assert!(err.to_string().contains(why), "{err}");
        };
        refused(&[], "lists no rarity");
        refused(&[("rare", 10), ("rare", 90)], "\"rare\" is listed twice");
        refused(&[("rare", 0), ("common", 100)], "\"rare\" has odds 0");
        refused(
            &[("rare", 10), ("common", 80)],
            "the odds sum to 90, not 100",
        );
    }

    #[test]
    fn no_file_means_one_common() {
        assert_eq!(read(Path::new("no/such/dir")).unwrap(), Rarities::default());
    }
}
