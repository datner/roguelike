//! Why an action is refused (ADR 0037): a name from `data/reasons.ron`, so a
//! new kind of refusal is data and a preview can word it. Names at load,
//! `ReasonId`s at runtime, never saved: a refusal lives only in the turn.

use std::path::Path;

use serde::Deserialize;

use crate::blueprint::{BlueprintError, ron_options};

/// A reason the bracket itself gives: the action is too many reactions deep
/// from its root (`action::MAX_REACTIONS`). Every reasons file must list it.
pub(crate) const EXHAUSTED: &str = "exhausted";
/// The other reason the bracket gives: a strike's target is beyond its reach.
/// A reasons file may word it; one that does not gets this default.
pub(crate) const OUT_OF_REACH: &str = "out_of_reach";
const OUT_OF_REACH_SAYS: &str = "It is out of reach.";
/// Why `Attempt<Cast>` is refused (`spell.rs`): the spell is recharging, the
/// pool is short, the caster holds too many summons, blood would kill, or no
/// discipline claims it. Every reasons file must list them, as the bracket's.
pub(crate) const NOT_READY: &str = "not_ready";
pub(crate) const NO_MANA: &str = "no_mana";
pub(crate) const NO_ROOM: &str = "no_room";
pub(crate) const FATAL: &str = "fatal";
pub(crate) const NO_WAY: &str = "no_way";

/// Every reason the game's own code names, with the words a reasons file
/// without one gets.
const OWN: [(&str, &str); 7] = [
    (EXHAUSTED, "Too much is happening at once."),
    (OUT_OF_REACH, OUT_OF_REACH_SAYS),
    (NOT_READY, "It is not ready."),
    (NO_MANA, "Not enough mana."),
    (NO_ROOM, "You can't hold any more summons."),
    (FATAL, "That would kill you."),
    (NO_WAY, "You have no way to cast that."),
];

/// Index into the reasons, in file order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ReasonId(u16);

#[derive(Debug, Clone, Deserialize)]
struct ReasonDef {
    name: String,
    /// How the preview words the refusal.
    says: String,
}

/// The reasons content gives, in file order.
#[derive(Debug, Clone)]
pub(crate) struct Reasons(Vec<ReasonDef>);

/// Content without a reasons file still has the bracket's own.
impl Default for Reasons {
    fn default() -> Self {
        Self(
            OWN.iter()
                .map(|&(name, says)| ReasonDef {
                    name: name.to_string(),
                    says: says.to_string(),
                })
                .collect(),
        )
    }
}

impl Reasons {
    /// The bracket's own reasons and `names`, worded as themselves: for tests
    /// whose parts refuse.
    #[cfg(test)]
    pub(crate) fn listing(names: &[&str]) -> Self {
        let mut reasons = Self::default();
        reasons.0.extend(names.iter().map(|&name| ReasonDef {
            name: name.to_string(),
            says: name.to_string(),
        }));
        reasons
    }

    /// The reason named `name`.
    pub(crate) fn id(&self, name: &str) -> Option<ReasonId> {
        let at = self.0.iter().position(|def| def.name == name)?;
        u16::try_from(at).ok().map(ReasonId)
    }

    /// The bracket's refusal of an action too deep in reactions.
    pub(crate) fn exhausted(&self) -> ReasonId {
        // Checked at load, and in the default.
        self.id(EXHAUSTED).unwrap_or(ReasonId(0))
    }

    /// The bracket's refusal of a strike beyond its reach.
    pub(crate) fn out_of_reach(&self) -> ReasonId {
        // Always listed: `read` adds it when the file does not.
        self.id(OUT_OF_REACH).unwrap_or(ReasonId(0))
    }

    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the preview names refusals from slice 5")
    )]
    pub(crate) fn name(&self, id: ReasonId) -> &str {
        self.0.get(usize::from(id.0)).map_or("", |def| &def.name)
    }

    /// What the player reads for a refusal.
    pub(crate) fn says(&self, id: ReasonId) -> &str {
        self.0.get(usize::from(id.0)).map_or("", |def| &def.says)
    }
}

/// Reads `data/reasons.ron`; without one, the bracket's own reasons.
pub(crate) fn read(data: &Path) -> Result<Reasons, BlueprintError> {
    let path = data.join("reasons.ron");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Reasons::default()),
        Err(err) => return Err(BlueprintError::Io(path, err)),
    };
    let list: Vec<ReasonDef> = ron_options()
        .from_str(&text)
        .map_err(|err| BlueprintError::Parse(path.clone(), Box::new(err)))?;
    let reasons = Reasons(list);
    check(&reasons)?;
    Ok(reasons)
}

fn check(reasons: &Reasons) -> Result<(), BlueprintError> {
    let bad = |why: String| Err(BlueprintError::BadReasons(why));
    if reasons.0.len() > usize::from(u16::MAX) {
        return bad("too many reasons".into());
    }
    for (at, def) in reasons.0.iter().enumerate() {
        if reasons.0[..at].iter().any(|other| other.name == def.name) {
            return bad(format!("{:?} is listed twice", def.name));
        }
        if def.says.is_empty() {
            return bad(format!("{:?} says nothing", def.name));
        }
    }
    for (own, _) in OWN {
        if reasons.id(own).is_none() {
            return bad(format!("{own:?}, the game's own, is missing"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_lists_the_brackets_own_reason() {
        let reasons = read(&crate::testkit::data()).expect("the data's reasons load");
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
}
