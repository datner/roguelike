//! What an action is (ADR 0037): a means, named in `data/means.ron`, so a new
//! one (a psionic strike) is a data entry and parts, not code. Names at load,
//! `MeansId`s at runtime, never saved: an item names its means in `Delivers`.
//!
//! A means says only what the resolver needs to know about it: whether its
//! strikes roll odds, and what kind of damage cause they leave. Parts that
//! answer one means and not another ask the table (`melee`), never a reach.

use std::path::Path;

use hecs::{Entity, World};
use serde::Deserialize;

use crate::blueprint::{BlueprintError, Blueprints, ron_options};
use crate::entity::Delivers;

/// The three the game's own code builds strikes with: a means file must list
/// them first, in this order, so their ids are fixed and a `Strike` can name
/// one without the table.
pub(crate) const OWN: [&str; 3] = ["Melee", "Missile", "Spell"];

/// Index into the means, in file order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct MeansId(u16);

impl MeansId {
    /// A blow in hand.
    pub(crate) const MELEE: Self = Self(0);
    /// A shot or a throw.
    pub(crate) const MISSILE: Self = Self(1);
    /// A cast's or a rune's strike.
    pub(crate) const SPELL: Self = Self(2);
}

/// What an action is: a small set of means (nothing, for a step or a wait).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Means(Vec<MeansId>);

impl Means {
    pub(crate) fn of(id: MeansId) -> Self {
        Self(vec![id])
    }
}

/// The kind of damage cause a means' strikes leave: what the log and the
/// ledger call it, and whether a blow-answering part (`OnHit`, the riposte)
/// hears it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub(crate) enum HurtBy {
    /// Struck in hand.
    Blow,
    /// Sent along a line.
    Shot,
    /// Cast.
    Spell,
}

#[derive(Debug, Clone, Deserialize)]
struct MeansDef {
    name: String,
    /// Whether its strikes roll odds. One that does not always lands.
    rolls: bool,
    hurt: HurtBy,
}

/// The means content gives, in file order.
#[derive(Debug, Clone)]
pub(crate) struct MeansTable(Vec<MeansDef>);

/// Content without a means file still has the game's own three.
impl Default for MeansTable {
    fn default() -> Self {
        let own = [
            (OWN[0], true, HurtBy::Blow),
            (OWN[1], true, HurtBy::Shot),
            (OWN[2], false, HurtBy::Spell),
        ];
        Self(
            own.iter()
                .map(|&(name, rolls, hurt)| MeansDef {
                    name: name.to_string(),
                    rolls,
                    hurt,
                })
                .collect(),
        )
    }
}

impl MeansTable {
    /// The game's own and `more`, as a means file would list them: for tests
    /// of a means the content adds.
    #[cfg(test)]
    pub(crate) fn listing(more: &[(&str, bool, HurtBy)]) -> Self {
        let mut table = Self::default();
        table
            .0
            .extend(more.iter().map(|&(name, rolls, hurt)| MeansDef {
                name: name.to_string(),
                rolls,
                hurt,
            }));
        table
    }

    /// The means named `name`.
    pub(crate) fn id(&self, name: &str) -> Option<MeansId> {
        let at = self.0.iter().position(|def| def.name == name)?;
        u16::try_from(at).ok().map(MeansId)
    }

    /// The set `names` name; `None` if one is unknown (checked at load).
    pub(crate) fn set(&self, names: &[String]) -> Option<Means> {
        names
            .iter()
            .map(|name| self.id(name))
            .collect::<Option<Vec<_>>>()
            .map(Means)
    }

    fn defs<'a>(&'a self, means: &'a Means) -> impl Iterator<Item = &'a MeansDef> {
        means
            .0
            .iter()
            .filter_map(|id| self.0.get(usize::from(id.0)))
    }

    /// Whether a strike of this means rolls odds: any of its means does.
    pub(crate) fn rolls(&self, means: &Means) -> bool {
        self.defs(means).any(|def| def.rolls)
    }

    /// Whether this is a blow in hand: what a riposte answers and `OnHit`
    /// rides.
    pub(crate) fn melee(&self, means: &Means) -> bool {
        self.defs(means).any(|def| def.hurt == HurtBy::Blow)
    }

    /// The kind of cause its damage carries: the first means' that says one.
    pub(crate) fn hurt(&self, means: &Means) -> HurtBy {
        self.defs(means).next().map_or(HurtBy::Shot, |def| def.hurt)
    }
}

/// The means of an action done with `candidates` (the technique, the
/// launcher, the weapon…): the first that names some in `Delivers`, else
/// `default`, what its kind of action is unless a part says otherwise.
pub(crate) fn of(
    world: &World,
    blueprints: &Blueprints,
    candidates: &[Option<Entity>],
    default: MeansId,
) -> Means {
    candidates
        .iter()
        .flatten()
        .find_map(|&thing| {
            let delivers = world.get::<&Delivers>(thing).ok()?;
            blueprints.means().set(&delivers.0)
        })
        .unwrap_or_else(|| Means::of(default))
}

/// Reads `data/means.ron`; without one, the game's own three.
pub(crate) fn read(data: &Path) -> Result<MeansTable, BlueprintError> {
    let path = data.join("means.ron");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(MeansTable::default());
        }
        Err(err) => return Err(BlueprintError::Io(path, err)),
    };
    let list: Vec<MeansDef> = ron_options()
        .from_str(&text)
        .map_err(|err| BlueprintError::Parse(path.clone(), Box::new(err)))?;
    let table = MeansTable(list);
    check(&table)?;
    Ok(table)
}

fn check(table: &MeansTable) -> Result<(), BlueprintError> {
    let bad = |why: String| Err(BlueprintError::BadMeans(why));
    if table.0.len() > usize::from(u16::MAX) {
        return bad("too many means".into());
    }
    for (at, def) in table.0.iter().enumerate() {
        if table.0[..at].iter().any(|other| other.name == def.name) {
            return bad(format!("{:?} is listed twice", def.name));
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
        let table = read(&crate::testkit::data()).expect("the data's means load");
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
}
