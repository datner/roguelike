//! Every event-handler priority in the game. Lower values run first.
//! Keeping them in one place makes the relative ordering reviewable.
//! Priorities must be unique per event type (`EventRegistry::on` panics
//! otherwise); they may repeat across different events.

/// `Consider<Damage>`: flat armor reduction.
pub const ARMOR: i32 = 100;

/// `Consider<Damage>`: a brace doubles the armor gathered at `ARMOR`, so it
/// follows it. `Done<Damage>`: it ends with the blow, after the on-hit parts.
pub const BRACE: i32 = 150;

/// `Done<Damage>`: roll the attacker's (and its equipment's) on-hit effects.
pub const ON_HIT: i32 = 100;

/// `Consider<Cast>`: the cooldown discipline. Every discipline comes after a
/// focus, so it prices the cast the focus changed. (A scroll is claimed
/// before any part, by `Cast::ask`, so no discipline prices one.)
pub const COOLDOWN: i32 = 100;

/// `Consider<Cast>`: the mana discipline. After cooldowns, though the order
/// only decides whose refusal is reported: a school is claimed by one
/// discipline (checked at blueprint load).
pub const MANA: i32 = 200;

/// `Consider<Cast>`: the heat discipline. Like the others it only decides
/// whose claim is read first; it refuses nothing.
pub const HEAT: i32 = 225;

/// `Consider<Cast>`: a caster's summon limit. After the disciplines, so a
/// refused summoning still shows its price.
pub const SUMMON_LIMIT: i32 = 300;

/// `Consider<Cast>`: blood magic.
pub const BLOOD: i32 = 250;

/// `Consider<Cast>`: a worn focus. First, so every discipline prices the
/// changed cast.
pub const FOCUS: i32 = 10;

/// `Consider<Cast>`: the caster's chance to fizzle. Before the disciplines,
/// so a refused cast still shows it.
pub const FIZZLE: i32 = 20;

/// `Consider<Strike>`: a defender's `Footwork` adds to its perfect-dodge chance.
/// (An opening's sure hit is no handler: `combat::odds_explained` settles it
/// after every part, ADR 0036.)
pub const FOOTWORK: i32 = 100;
/// `Consider<Strike>`: a blow at a `Dozing` defender; after `FOOTWORK`.
pub const DOZING: i32 = 300;

/// `Consider<Strike>`: a cornered fleer's last stand adds to its own blows; after
/// `DOZING`.
pub const DESPERATE: i32 = 400;

/// `Consider<Move>`: a fleer's `Stumbles` gives its step a chance to fail.
pub const STUMBLES: i32 = 100;

/// `Done<Move>` at `On`: a `Hazard` strikes whoever stepped onto its tile.
pub const HAZARD: i32 = 100;

/// `Done<Strike>`, a perfect dodge: a followed style's Riposte strikes back.
pub const RIPOSTE: i32 = 100;

/// `Done<Strike>`, a blocked blow: a followed style's Shield-blow shoves the
/// striker back.
pub const SHIELD_BLOW: i32 = 110;

/// `Commit<Any>` at `Near`: an `Opportunist` foe answers a mover's intent to
/// step out of its reach or shoot inside it with its free blow.
pub const OPPORTUNIST: i32 = 100;

/// `Attempt<Any>`: a `Held` creature's action that provokes is refused.
pub const HELD: i32 = 100;

/// `Consider<Strike>`, tests only: `testkit::SureHits` makes every blow its
/// holder gives or takes land, after everything else has had its say.
#[cfg(any(test, feature = "testing"))]
pub const SURE_HITS: i32 = 10_000;

/// `Consider<Strike>`, tests only: `testkit::SureDodges` makes every blow its
/// holder takes miss and be dodged perfectly, after `SURE_HITS`.
#[cfg(any(test, feature = "testing"))]
pub const SURE_DODGES: i32 = 10_100;

/// Any Consider or Done, tests only: a test's own part (a refusal, a
/// rewrite, a reaction).
#[cfg(any(test, feature = "testing"))]
pub const TEST_PART: i32 = 500;

/// Any Consider or Done, tests only: a test's watcher, which records what it
/// hears; after `TEST_PART`, so it sees what the part did.
#[cfg(any(test, feature = "testing"))]
pub const TEST_WATCH: i32 = 900;
