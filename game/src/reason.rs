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
pub(crate) const OUT_OF_REACH: &str = "out_of_reach";
/// Why `Consider<Cast>` is refused (`spell.rs`): the spell is recharging, the
/// pool is short, the caster holds too many summons, blood would kill, or no
/// discipline claims it. Every reasons file must list them, as the bracket's.
pub(crate) const NOT_READY: &str = "not_ready";
pub(crate) const NO_MANA: &str = "no_mana";
pub(crate) const NO_ROOM: &str = "no_room";
pub(crate) const FATAL: &str = "fatal";
pub(crate) const NO_WAY: &str = "no_way";
/// Why a technique is not ready (`technique.rs`): not known, nothing to strike
/// with, a need unmet, out of its chain, too little stamina.
pub(crate) const UNKNOWN: &str = "unknown";
pub(crate) const UNARMED: &str = "unarmed";
pub(crate) const UNMET: &str = "unmet";
pub(crate) const OUT_OF_STEP: &str = "out_of_step";
pub(crate) const NO_STAMINA: &str = "no_stamina";
/// Why a technique can't be aimed there (`technique::footprint`): no place to
/// act from, the performer's own tile, off the line, unseen, blocked, nothing
/// to strike, no room to dash back.
pub(crate) const NOWHERE: &str = "nowhere";
pub(crate) const AT_SELF: &str = "at_self";
pub(crate) const NOT_IN_LINE: &str = "not_in_line";
pub(crate) const UNSEEN: &str = "unseen";
pub(crate) const IN_THE_WAY: &str = "in_the_way";
pub(crate) const NO_ENEMY: &str = "no_enemy";
pub(crate) const NO_ROOM_BEHIND: &str = "no_room_behind";
/// Why a lineage's first dive is fixed (`camp::FirstDive`): another phase can't be waited for,
/// another entrance can't be taken.
pub(crate) const SKY_HOLDS: &str = "sky_holds";
pub(crate) const WAY_SHUT: &str = "way_shut";
/// Why a rope is not climbed (`climb.rs`): no chasm beside the climber, or no
/// floor below this one.
pub(crate) const NO_CHASM: &str = "no_chasm";
pub(crate) const NO_FLOOR_BELOW: &str = "no_floor_below";
/// Why a pinned creature's step or shot is not taken (`Held`, ADR 0038).
pub(crate) const PINNED: &str = "pinned";

/// Every reason the game's own code names, with the words a reasons file
/// without one gets.
const OWN: [(&str, &str); 24] = [
    (EXHAUSTED, "Too much is happening at once."),
    (OUT_OF_REACH, "That is out of reach."),
    (NOT_READY, "Your {with} is not ready."),
    (NO_MANA, "Not enough mana."),
    (NO_ROOM, "You can't hold any more summons."),
    (FATAL, "That would kill you."),
    (NO_WAY, "You have no way to cast that."),
    (UNKNOWN, "You don't know that technique."),
    (UNARMED, "You have nothing to strike with."),
    (UNMET, "Your {with} needs {need}."),
    (OUT_OF_STEP, "Your {with} only follows the step before it."),
    (NO_STAMINA, "Not enough stamina."),
    (NOWHERE, "You can't act from nowhere."),
    (AT_SELF, "You can't aim at yourself."),
    (NOT_IN_LINE, "Only in a straight line."),
    (UNSEEN, "You can't see that spot."),
    (IN_THE_WAY, "Something is in the way."),
    (NO_ENEMY, "No enemy in reach."),
    (NO_ROOM_BEHIND, "There is no room behind you."),
    (SKY_HOLDS, "The sky will not turn yet."),
    (WAY_SHUT, "That way is drifted shut."),
    (PINNED, "You are held where you stand."),
    (NO_CHASM, "There is no chasm beside you."),
    (NO_FLOOR_BELOW, "There is nothing below to climb down to."),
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

    /// The reason named `name`, one of the game's own (`OWN`, checked at load);
    /// the bracket's own if content somehow lacks it.
    pub(crate) fn own(&self, name: &str) -> ReasonId {
        self.id(name).unwrap_or_else(|| self.exhausted())
    }

    /// The bracket's refusal of a strike beyond its reach.
    pub(crate) fn out_of_reach(&self) -> ReasonId {
        // Checked at load, and in the default.
        self.id(OUT_OF_REACH).unwrap_or(ReasonId(0))
    }

    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the preview names refusals from slice 5")
    )]
    pub(crate) fn name(&self, id: ReasonId) -> &str {
        self.0.get(usize::from(id.0)).map_or("", |def| &def.name)
    }

    /// A refusal's words with its slots filled: `{with}` is what the action is
    /// done with, `{need}` the words for the first unmet need. The caller that
    /// words the refusal knows both, so `Why` carries no payload.
    pub(crate) fn words(&self, id: ReasonId, with: &str, need: &str) -> String {
        self.says(id)
            .replace("{with}", with)
            .replace("{need}", need)
    }

    /// What the player reads for a refusal, slots unfilled.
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

/// The first `{…}` in `says` that is not a slot `words` fills.
fn unknown_slot(says: &str) -> Option<&str> {
    let mut rest = says;
    while let Some(open) = rest.find('{') {
        let inner = &rest[open..];
        let end = inner.find('}').map_or(inner.len(), |close| close + 1);
        let slot = &inner[..end];
        if slot != "{with}" && slot != "{need}" {
            return Some(slot);
        }
        rest = &inner[end..];
    }
    None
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
        if let Some(slot) = unknown_slot(&def.says) {
            return bad(format!(
                "{:?} names the slot {slot:?}; only {{with}} and {{need}} exist",
                def.name
            ));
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
}
