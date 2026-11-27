//! Every event-handler priority in the game. Lower values run first.
//! Keeping them in one place makes the relative ordering reviewable.
//! Priorities must be unique per event type (`EventRegistry::on` panics
//! otherwise); they may repeat across different events.

/// `Attempt<Damage>`: flat armor reduction.
pub const ARMOR: i32 = 100;

/// `Done<Damage>`: roll the attacker's (and its equipment's) on-hit effects.
pub const ON_HIT: i32 = 100;

/// `CheckCast` and `PayCost`: the cooldown discipline.
pub const COOLDOWN: i32 = 100;

/// `CheckCast` and `PayCost`: the mana discipline. After cooldowns, though
/// the order only decides whose refusal is reported: a school is claimed by
/// one discipline (checked at blueprint load).
pub const MANA: i32 = 200;

/// `CheckCast`: a caster's summon limit. After the disciplines, so a
/// refused summoning still shows its price.
pub const SUMMON_LIMIT: i32 = 300;

/// `CheckCast` and `PayCost`: blood magic.
pub const BLOOD: i32 = 250;

/// `CheckCast` and `PayCost`: a scroll, which claims its own cast. First, so
/// nothing else prices a scroll.
pub const SCROLL: i32 = 10;

/// `ModifyCast`: a worn focus.
pub const FOCUS: i32 = 100;

/// `CastRisk`: the caster's chance to fizzle.
pub const FIZZLE: i32 = 100;

/// `Attempt<Strike>`: a defender's `Footwork` adds to its perfect-dodge chance.
/// (An opening's sure hit is no handler: `combat::odds_explained` settles it
/// after every part, ADR 0036.)
pub const FOOTWORK: i32 = 100;
/// `Attempt<Strike>`: a blow at a `Dozing` defender; after `FOOTWORK`.
pub const DOZING: i32 = 300;

/// `Attempt<Strike>`: a cornered fleer's last stand adds to its own blows; after
/// `DOZING`.
pub const DESPERATE: i32 = 400;

/// `Attempt<Move>`: a fleer's `Stumbles` gives its step a chance to fail.
pub const STUMBLES: i32 = 100;

/// `Done<Strike>`, a perfect dodge: a followed style's Riposte strikes back.
pub const RIPOSTE: i32 = 100;

/// `Attempt<Strike>`, tests only: `testkit::SureHits` makes every blow its
/// holder gives or takes land, after everything else has had its say.
#[cfg(test)]
pub const SURE_HITS: i32 = 10_000;

/// `Attempt<Strike>`, tests only: `testkit::SureDodges` makes every blow its
/// holder takes miss and be dodged perfectly, after `SURE_HITS`.
#[cfg(test)]
pub const SURE_DODGES: i32 = 10_100;

/// Any Attempt or Done, tests only: a test's own part (a refusal, a
/// rewrite, a reaction).
#[cfg(test)]
pub const TEST_PART: i32 = 500;

/// Any Attempt or Done, tests only: a test's watcher, which records what it
/// hears; after `TEST_PART`, so it sees what the part did.
#[cfg(test)]
pub const TEST_WATCH: i32 = 900;
