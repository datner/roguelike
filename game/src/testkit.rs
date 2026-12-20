//! Test-only additions to `spawn::Spawn`. Tests describe an ad-hoc entity by
//! what it is (`.item()`, `.armor(2)`, `.equipped_on(owner, 2)`), so a change
//! to how a component or a holding is stored is made here once, not in every
//! test.

use hecs::Entity;

use std::ops::ControlFlow;

use crate::cell::Rgb;
use crate::combat::CERTAIN;
use crate::entity::{
    Ammo, AmmoKind, Appearance, Area, Armor, DamageTypeId, DamageTypes, Energy, Equippable, Found,
    Health, Hits, Hostile, Item, Launcher, Melee, Name, PartKind, Projectile, Quiver, School,
    Shape, SpawnSeq, Speed, Spell, SpellDamage, Stat, Stats, Summoned, Throwable, Weapon,
};
use crate::event::{Ctx, EventRegistry};
use crate::prio;
use crate::spawn::{Held, Spawn};
use crate::state::GameState;
use crate::state::Reads;
use crate::strike::Strike;

/// The content tests load: the shipped `data/`, or `ROGUELIKE_TEST_DATA`
/// when set, so `scripts/nudge.sh` can run every test on a copy with its
/// numbers moved and catch a test that pins them.
pub(crate) fn data() -> std::path::PathBuf {
    std::env::var_os("ROGUELIKE_TEST_DATA").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data"),
        std::path::PathBuf::from,
    )
}

/// The full `Content` of `data()`, read from disk once per test binary and cloned (cheap: the
/// tables are shared), so a test that needs the content never reloads it.
pub(crate) fn content() -> crate::content::Content {
    static LOADED: std::sync::OnceLock<crate::content::Content> = std::sync::OnceLock::new();
    LOADED
        .get_or_init(|| {
            crate::content::Loader::all()
                .load(&crate::content::Dir::new(data()))
                .expect("the test content loads")
        })
        .clone()
}

/// The `Blueprints` of `content()`, built once per test binary and cloned.
pub(crate) fn blueprints() -> crate::blueprint::Blueprints {
    static BUILT: std::sync::OnceLock<crate::blueprint::Blueprints> = std::sync::OnceLock::new();
    BUILT
        .get_or_init(|| {
            crate::blueprint::Blueprints::from_content(&content()).expect("the test content builds")
        })
        .clone()
}

/// The seeds a sweep over shipped first dives runs: a few in the default test step, all fifty
/// under `scripts/nudge.sh` (which sets `ROGUELIKE_TEST_DATA`). Why: a fifty-seed dive sweep
/// takes about a minute in debug, and the slow step is where slow sweeps belong.
pub(crate) fn sweep() -> std::ops::Range<u64> {
    seeds(8, 50)
}

/// `few` seeds in the default test step, `all` under `scripts/nudge.sh`. For a cheap check swept
/// over many seeds only so that a rare case comes up: the seeds are fixed, so rerunning them all
/// on every test run finds nothing new until the code or data changes, and the nudge runs then.
pub(crate) fn seeds(few: u64, all: u64) -> std::ops::Range<u64> {
    if std::env::var_os("ROGUELIKE_TEST_DATA").is_some() {
        0..all
    } else {
        0..few
    }
}

/// The shipped camp's fixed first dive, which the tests of the one-armed man's vaults share.
pub(crate) fn first_dive(blueprints: &crate::blueprint::Blueprints) -> crate::camp::FirstDive {
    blueprints
        .camp()
        .and_then(|camp| camp.first_dive.clone())
        .expect("the shipped camp fixes the first dive")
}

/// An entity named `name` (the bare noun, as `Name` holds it).
pub(crate) fn thing(name: &str) -> Spawn {
    Spawn::blank().with(Name(name.to_string()))
}

/// An entity with nothing but what `GameState::spawn` registers.
pub(crate) fn blank() -> Spawn {
    Spawn::blank()
}

impl Spawn {
    /// `GameState::spawn`, unwrapped: a test's spawn failing is a test bug.
    pub(crate) fn make(self, state: &mut GameState) -> Entity {
        state.spawn(self).expect("test spawn")
    }

    pub(crate) fn look(self, glyph: char, fg: Rgb) -> Self {
        self.with(Appearance {
            glyph,
            fg,
            bg: Rgb(0, 0, 0),
            sprite: None,
        })
    }

    pub(crate) fn item(self) -> Self {
        self.with(Item)
    }

    pub(crate) fn found(self) -> Self {
        self.with(Found)
    }

    pub(crate) fn fits(self, part: PartKind) -> Self {
        self.with(Equippable { part })
    }

    pub(crate) fn weapon(self, min: i32, max: i32, stat: Stat) -> Self {
        self.with(Weapon {
            min,
            max,
            stat,
            types: DamageTypes::of(&[DamageTypeId::SLASHING]),
        })
    }

    pub(crate) fn throwable(
        self,
        range: i32,
        (min, max): (i32, i32),
        stat: Stat,
        types: &[DamageTypeId],
    ) -> Self {
        self.with(Throwable {
            range,
            min,
            max,
            stat,
            types: DamageTypes::of(types),
        })
    }

    pub(crate) fn spell(self, school: School, range: i32, power: i32) -> Self {
        self.with(Spell {
            school,
            range,
            power,
        })
    }

    pub(crate) fn spell_damage(self, min: i32, max: i32) -> Self {
        self.with(SpellDamage {
            min,
            max,
            types: DamageTypes::default(),
        })
    }

    pub(crate) fn area(self, shape: Shape, hits: Hits, falloff: i32) -> Self {
        self.with(Area {
            shape,
            hits,
            falloff,
        })
    }

    pub(crate) fn launcher(self, range: i32, ammo: AmmoKind, stat: Stat) -> Self {
        self.with(Launcher {
            range,
            ammo,
            stat,
            // Steady all the way: tests of range falloff set their own.
            steady: range,
        })
    }

    pub(crate) fn quiver(self, ammo: AmmoKind, capacity: u32) -> Self {
        self.with(Quiver { ammo, capacity })
    }

    pub(crate) fn ammo(self, kind: AmmoKind) -> Self {
        self.with(Ammo(kind))
    }

    pub(crate) fn projectile(
        self,
        min: i32,
        max: i32,
        types: &[DamageTypeId],
        break_bp: u32,
    ) -> Self {
        self.with(Projectile {
            min,
            max,
            types: DamageTypes::of(types),
            break_bp,
        })
    }

    pub(crate) fn armor(self, av: i32) -> Self {
        self.with(Armor::uniform(av))
    }

    /// At full health.
    pub(crate) fn health(self, max: i32) -> Self {
        self.with(Health { current: max, max })
    }

    pub(crate) fn melee(self, min: i32, max: i32) -> Self {
        self.with(Melee { min, max })
    }

    pub(crate) fn stats(self, strength: i32, agility: i32) -> Self {
        self.with(Stats {
            strength,
            agility,
            ..Stats::AVERAGE
        })
    }

    pub(crate) fn summoned_by(self, owner: Entity) -> Self {
        self.with(Summoned { owner })
    }

    pub(crate) fn hostile(self) -> Self {
        self.with(Hostile)
    }

    /// A `Body` with one hand: it opens doors.
    pub(crate) fn hands(self) -> Self {
        self.with(crate::entity::Body(vec![crate::entity::BodyPart {
            kind: PartKind::Hand,
            name: "hand".into(),
        }]))
    }

    /// Registration gives it `Energy(0)`, as for any actor.
    pub(crate) fn speed(self, speed: u32) -> Self {
        self.with(Speed(speed))
    }

    pub(crate) fn energy(mut self, energy: i64) -> Self {
        self.overrides.add(Energy(energy));
        self
    }

    /// Replaces the registered `SpawnSeq`, for scheduler tie-break tests.
    pub(crate) fn seq(mut self, seq: u64) -> Self {
        self.overrides.add(SpawnSeq(seq));
        self
    }

    /// Equipped by `owner` on body part `part`.
    pub(crate) fn equipped_on(mut self, owner: Entity, part: u32) -> Self {
        self.held = Some(Held::Equipped(owner, part));
        self
    }
}

/// Moves the player onto the floor's first stairs up (row-major): a landing's
/// way back is across the floor from where you arrive, not under your feet.
pub(crate) fn to_stairs_up(state: &mut GameState) {
    let at = (0..state.map.height)
        .flat_map(|y| (0..state.map.width).map(move |x| (x, y)))
        .find(|&(x, y)| state.map.get(x, y) == Some(&crate::map::Tile::StairsUp));
    if let (Some((x, y)), Ok(mut pos)) = (
        at,
        state
            .world
            .get::<&mut crate::entity::Position>(state.player),
    ) {
        *pos = crate::entity::Position { x, y };
    }
}

/// The newest log message that is not a hint, or `""` if there is none: a test about what
/// happened reads past the hint the shipped content may add after it (`hint.rs`).
pub(crate) fn last_log(state: &GameState) -> &str {
    state
        .log
        .recent_with_kind(usize::MAX / 2)
        .find(|(_, _, kind)| *kind != crate::state::LineKind::Hint)
        .map_or("", |(line, ..)| line.as_str())
}

/// The mark of the newest log line that is not a hint: what a test of how
/// a thing was caused reads, so it never pins the words (`last_log` is for the
/// few tests of the words themselves).
pub(crate) fn last_mark(state: &GameState) -> crate::state::Mark {
    state
        .log
        .recent_with_mark(usize::MAX / 2)
        .find(|(_, _, kind, _)| *kind != crate::state::LineKind::Hint)
        .map_or_else(Default::default, |(.., mark)| mark)
}

/// Everything on the map is in the player's view, in line and lit: every
/// creature sees every other as far as its eyes make a lit one out.
pub(crate) fn see_everything(state: &mut GameState) {
    let (width, height) = (state.memory.visible.width, state.memory.visible.height);
    for y in 0..height {
        for x in 0..width {
            state.memory.visible.set(x, y, true);
            state.memory.los.set(x, y, true);
            state.memory.lit.set(x, y, true);
        }
    }
}

/// Nothing is in line of the player: nobody sees them, they see nobody.
pub(crate) fn see_nothing(state: &mut GameState) {
    let (width, height) = (state.map.width, state.map.height);
    state.memory.visible = crate::map::Grid::new(width, height, false);
    state.memory.los = crate::map::Grid::new(width, height, false);
}

/// `at` is out of the player's line: what stands there and the player do not
/// see each other.
pub(crate) fn hide(state: &mut GameState, at: (i32, i32)) {
    state.memory.visible.set(at.0, at.1, false);
    state.memory.los.set(at.0, at.1, false);
}

/// Test part: every blow its holder gives or takes lands, for tests about
/// what a hit does rather than whether it lands (ADR 0017).
#[derive(Debug, Clone, Copy)]
pub(crate) struct SureHits;

pub(crate) fn register(events: &mut EventRegistry) {
    events.on(
        prio::SURE_HITS,
        crate::event::Side::Both,
        |_: &mut Ctx<'_>, _: &SureHits, mut ev: crate::action::Consider<Strike>| {
            ev.ask.hit_bp = CERTAIN;
            ControlFlow::Continue(ev)
        },
    );
    register_sure_dodges(events);
}

/// Test part: every blow its holder takes is dodged perfectly, for tests about
/// what a perfect dodge sets off.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SureDodges;

fn register_sure_dodges(events: &mut EventRegistry) {
    events.on(
        prio::SURE_DODGES,
        crate::event::Side::On,
        |_: &mut Ctx<'_>, _: &SureDodges, mut ev: crate::action::Consider<Strike>| {
            ev.ask.hit_bp = 0;
            ev.ask.perfect_bp = CERTAIN;
            ControlFlow::Continue(ev)
        },
    );
}

/// Makes every blow `entity` takes a perfect dodge (`SureDodges`).
pub(crate) fn sure_dodges(state: &mut GameState, entity: Entity) {
    state
        .world
        .insert_one(entity, SureDodges)
        .expect("entity exists");
}

/// The log's kept lines, oldest first, each with its number and mark.
pub(crate) fn marked(state: &GameState) -> Vec<(u64, String, crate::state::Mark)> {
    let pushed = state.log.pushed();
    let mut lines: Vec<_> = state
        .log
        .recent_with_mark(usize::MAX / 2)
        .take(state.log.len())
        .enumerate()
        .map(|(back, (line, _, _, mark))| (pushed - back as u64, line.clone(), mark))
        .collect();
    lines.reverse();
    lines
}

/// Makes `entity`'s blows, given and taken, land (`SureHits`).
pub(crate) fn sure_hits(state: &mut GameState, entity: Entity) {
    state
        .world
        .insert_one(entity, SureHits)
        .expect("entity exists");
}

/// What an opening made by `open` pays, in percent: the tests' own number.
pub(crate) const OPEN_PCT: u32 = 50;

/// Makes `creature` an opening by hand: an `OffBalance` effect on it that has
/// just started, with no blueprint needed. For tests about what an opening
/// does, not about how one is made.
pub(crate) fn open(state: &mut GameState, creature: Entity) -> Entity {
    thing("reeling")
        .with(crate::entity::OffBalance {
            bonus_pct: OPEN_PCT,
        })
        .with(crate::entity::Timed {
            start: state.now,
            duration: 300,
        })
        .with(crate::entity::EffectTarget(creature))
        .attached_to(creature)
        .make(state)
}

// The proof that a new part, means or verb is a contained change (ADR 0037,
// docs/plans/modular-resolution.md): the two verbs it needs, here,
// and each worked case in `tests` below. Nothing in `combat`, `ranged`,
// `spell`, `strike`, `damage` or `action` is touched: a case that needed it
// would be a missing hook.

use crate::action::{Action, Asked, On, Verb};
use crate::cost;

/// Marks food that has been eaten. `Eat`'s Do leaves the food in the world,
/// so `Done<Eat>` still reaches it (a despawned entity has no holders).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Eaten;

/// The one verb a new kind of action takes: a type and its `impl Verb`, with
/// a `Command` variant (`add-command`). `actor` eats `food`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Eat {
    pub actor: Entity,
    pub food: Entity,
}

impl Verb for Eat {
    const NAME: &'static str = "Eat";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn on(&self, _state: &GameState) -> On {
        On::Item(self.food)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.food)]
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        Some(cost::WAIT)
    }

    fn ask(&self, _state: &GameState) {}
}

crate::action::rules_with_act!(EatRules for Eat, |v, r, _action| {
    r.state_mut().give(v.food, Eaten)
});

impl From<Eat> for crate::command::Command {
    fn from(verb: Eat) -> Self {
        crate::command::Command::Eat(verb, None)
    }
}

/// What `Consider<Resist>` asks: the chance, out of 10 000, that it passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pass {
    pub pass_bp: u32,
}

/// A check: `who` resists `against`. Its Do rolls (one draw on the combat
/// stream, as a Consider may not draw) and reports whether it passed, so a
/// part on `Done<Resist>` answers either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Resist {
    pub who: Entity,
    pub against: Entity,
}

impl Verb for Resist {
    const NAME: &'static str = "Resist";
    type Ask = Pass;
    /// Whether it passed.
    type Result = bool;

    fn actor(&self) -> Entity {
        self.who
    }

    fn on(&self, _state: &GameState) -> On {
        On::Creature(self.against)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.who), Some(self.against)]
    }

    /// A consequence of the strike that called for it.
    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) -> Pass {
        Pass { pass_bp: 5_000 }
    }
}

/// `Resist`'s rules: everything but the Do is the verb's own.
pub(crate) struct ResistRules;

impl crate::action::Rules<Resist> for ResistRules {
    fn on(verb: &Resist, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &Resist, state: &GameState) -> crate::action::How {
        verb.how(state)
    }
    fn cost(verb: &Resist, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &Resist, state: &GameState) -> Pass {
        verb.ask(state)
    }
    fn settle(_verb: &Resist, _state: &GameState, ask: Pass) -> Pass {
        ask
    }
    fn unreachable(
        _verb: &Resist,
        _state: &GameState,
        _action: &Action,
        _ask: &Pass,
    ) -> Option<crate::reason::ReasonId> {
        None
    }
    fn provokes(
        _verb: &Resist,
        _state: &GameState,
        _ask: &Pass,
    ) -> Option<crate::opportunity::Provoked> {
        None
    }
    fn act(
        _verb: Resist,
        r: &mut crate::base::resolve::Resolve<'_>,
        _action: &Action,
        asked: Asked<Pass>,
    ) -> bool {
        use rand::RngExt;
        r.state_mut()
            .rngs
            .combat
            .random_range(0..crate::effect::BASIS_POINTS)
            < u64::from(asked.ask.pass_bp)
    }
}

impl From<Resist> for crate::command::Command {
    fn from(verb: Resist) -> Self {
        crate::command::Command::Resist(verb, None)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::ops::ControlFlow::Continue;
    use std::rc::Rc;

    use super::*;
    use crate::action::{Consider, Done, Exit, Reach, VerbId, Why, preview};
    use crate::combat::{self, Outcome};
    use crate::command::{Command, Move, Wait};
    use crate::damage::Damage;
    use crate::effect::DurationChange;
    use crate::entity::{Bleeding, CooldownCasting, Dead, Delivers, EffectTarget, Position, Timed};
    use crate::event::Side;
    use crate::holding;
    use crate::input::Dir;
    use crate::means::{HurtBy, MeansTable};
    use crate::reason::Reasons;
    use crate::skill::{Domain, SkillId};
    use crate::spell::Cast;
    use crate::state::tests::{bare_state, bare_state_with};
    use crate::strike::Struck;
    use crate::time::{Tick, step};
    use crate::verbs::{ApplyEffect, BleedTick, ModifyDuration};

    /// The priorities a case's parts take, per event type (`prio`: unique per
    /// event type, so a case with two parts on one event takes both).
    const PART: i32 = prio::TEST_PART;
    const PART_THEN: i32 = prio::TEST_PART + 1;
    const WATCH: i32 = prio::TEST_WATCH;

    /// Test part: lets a case hear what its holder hears.
    #[derive(Debug, Clone, Copy)]
    struct Heard;

    /// Records `seen(ctx, ev)` each time `E` reaches a `Heard` holder on
    /// `side`.
    fn hear<E: 'static, T: 'static>(
        state: &mut GameState,
        side: Side,
        seen: impl Fn(&Ctx<'_>, &E) -> T + 'static,
    ) -> Rc<RefCell<Vec<T>>> {
        let heard = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&heard);
        state.events.on::<E, Heard>(WATCH, side, move |ctx, _, ev| {
            log.borrow_mut().push(seen(ctx, &ev));
            Continue(ev)
        });
        heard
    }

    fn health(state: &GameState, who: Entity) -> i32 {
        state.part::<Health>(who).expect("has health").current
    }

    /// `attacker`'s plain blow at `target`, as `combat::blow` builds it.
    fn blow(state: &GameState, attacker: Entity, target: Entity) -> Strike {
        let dice = combat::strike(state.reads(), state.blueprints.skills(), attacker)
            .expect("it can strike");
        Strike::of(attacker, target, dice)
    }

    /// Whether `who` holds a bleeding effect.
    fn bleeding(state: &GameState, who: Entity) -> bool {
        holding::attached(state.reads(), who)
            .into_iter()
            .any(|effect| state.world.satisfies::<&Bleeding>(effect))
    }

    /// The player, with a 4-4 blow of their own, in a room where everything
    /// is in view.
    fn arena() -> GameState {
        let mut state = bare_state();
        see_everything(&mut state);
        let player = state.player;
        state
            .world
            .insert_one(player, Melee { min: 4, max: 4 })
            .expect("the player exists");
        state
    }

    fn dummy(state: &mut GameState, at: (i32, i32)) -> Entity {
        thing("dummy")
            .health(1000)
            .hostile()
            .at(at.0, at.1)
            .make(state)
    }

    /// The player knows pyromancy under the cooldown discipline, as the spell
    /// tests have them.
    fn pyromancer(state: &mut GameState) {
        let player = state.player;
        state
            .world
            .insert_one(
                player,
                CooldownCasting {
                    school: School::Pyromancy,
                    ticks_per_power: 300,
                    stat: Stat::Willpower,
                },
            )
            .expect("the player exists");
    }

    /// A bolt the player knows: 10 damage, its means `delivers` if named.
    fn bolt(state: &mut GameState, delivers: Option<&str>) -> Entity {
        let player = state.player;
        let mut spell = thing("bolt")
            .spell(School::Pyromancy, 6, 2)
            .spell_damage(10, 10)
            .attached_to(player);
        if let Some(means) = delivers {
            spell = spell.with(Delivers(vec![means.into()]));
        }
        spell.make(state)
    }

    fn cast(state: &mut GameState, spell: Entity, at: (i32, i32)) {
        let player = state.player;
        state.run(Command::from(Cast {
            actor: player,
            spell,
            at,
        }));
    }

    /// A means the content adds that does not roll odds (`data/means.ron`
    /// would list it; a test builds the table).
    fn psionic(state: &mut GameState) {
        state
            .blueprints
            .set_means(MeansTable::listing(&[("Psionic", false, HurtBy::Spell)]));
    }

    // 1. A means is data and a part scopes by it.

    /// Test part: halves what its holder takes.
    #[derive(Debug, Clone, Copy)]
    struct Helm;

    #[test]
    fn a_psionic_spell_never_rolls_and_a_helm_halves_it() {
        let mut state = arena();
        pyromancer(&mut state);
        psionic(&mut state);
        // Both targets dodge every blow that rolls: a psionic cast ignores it.
        let bare = dummy(&mut state, (3, 1));
        let helmed = dummy(&mut state, (1, 3));
        state.world.insert_one(helmed, Helm).expect("it exists");
        sure_dodges(&mut state, bare);
        sure_dodges(&mut state, helmed);
        state
            .events
            .on::<Consider<Damage>, Helm>(PART, Side::On, |_, _, mut ev| {
                ev.ask.amount /= 2;
                Continue(ev)
            });
        let (first, second) = (
            bolt(&mut state, Some("Psionic")),
            bolt(&mut state, Some("Psionic")),
        );

        cast(&mut state, first, (3, 1));
        cast(&mut state, second, (1, 3));

        let (lost_bare, lost_helmed) = (1000 - health(&state, bare), 1000 - health(&state, helmed));
        assert!(lost_bare > 0, "it landed on a perfect dodger");
        assert_eq!(lost_helmed, lost_bare / 2, "the helm halved it");
    }

    #[test]
    fn a_psionic_blade_lands_where_the_same_blade_is_dodged() {
        let mut state = arena();
        psionic(&mut state);
        let player = state.player;
        let blade = thing("mind blade")
            .item()
            .weapon(5, 5, Stat::Strength)
            .with(Delivers(vec!["Psionic".into()]))
            .equipped_on(player, 2)
            .make(&mut state);
        let target = dummy(&mut state, (2, 1));
        sure_dodges(&mut state, target);

        state.run(blow(&state, player, target).into());
        let lost = 1000 - health(&state, target);
        assert!(lost > 0, "a psionic blow ignores the dodge");

        // The same blade with no means named is a blow that rolls: dodged.
        let _ = state.world.remove_one::<Delivers>(blade);
        state.run(blow(&state, player, target).into());
        assert_eq!(1000 - health(&state, target), lost, "the second was dodged");
    }

    // 2. A hazard: a part on `Done<Move>` that reacts with a `Place` strike.
    //
    // A step acts on `On::Tile`, whose `On` side is what stands there but the
    // mover (ADR 0037, A handler names its side).

    /// Test part: whoever steps onto its holder's tile is struck by it, from
    /// where it lies (`Reach::Place`). A marker: the lava is `ctx.holder`.
    #[derive(Debug, Clone, Copy)]
    struct Lava;

    #[test]
    fn lava_strikes_whoever_steps_onto_it() {
        let mut state = arena();
        let player = state.player;
        state
            .events
            .on::<Done<Move>, Lava>(PART, Side::On, |ctx, _, ev| {
                let lava = ctx.holder;
                if let Exit::Did(_) = ev.exit
                    && let Some(dice) = combat::strike(ctx.reads, ctx.blueprints.skills(), lava)
                {
                    let strike = Strike {
                        reach: Reach::Place,
                        ..Strike::of(lava, ev.verb.actor, dice)
                    };
                    ctx.out.react(strike.into());
                }
                Continue(ev)
            });
        let reaches = hear(&mut state, Side::On, |ctx, _: &Done<Strike>| {
            ctx.during.map(|action| action.reach)
        });
        state.world.insert_one(player, Heard).expect("it exists");
        let lava = thing("lava")
            .at(2, 1)
            .with(Melee { min: 3, max: 3 })
            .make(&mut state);
        state.world.insert_one(lava, Lava).expect("it exists");
        sure_hits(&mut state, lava);
        let before = health(&state, player);

        state.run(
            Move {
                actor: player,
                dir: Dir::E,
            }
            .into(),
        );

        let at = *state.part::<Position>(player).expect("it lives");
        assert_eq!((at.x, at.y), (2, 1), "the lava did not block the step");
        assert!(health(&state, player) < before, "the lava struck the mover");
        assert_eq!(*reaches.borrow(), [Some(Reach::Place)]);

        // A step elsewhere is not the lava's to hear.
        let after = health(&state, player);
        state.run(
            Move {
                actor: player,
                dir: Dir::S,
            }
            .into(),
        );
        assert_eq!(health(&state, player), after, "off the lava, unharmed");
    }

    // 3. A new verb, and a part on its Done that starts a poison.

    /// Test part: eaten, it poisons whoever ate it with the effect `0`
    /// names (a blueprint in content).
    #[derive(Debug, Clone)]
    struct Tainted(String);

    #[test]
    fn tainted_food_poisons_its_eater_with_ticks_that_act_as_the_effect() {
        let mut state = bare_state();
        let player = state.player;
        // Only timers move the clock.
        state.world.remove_one::<Energy>(player).expect("it acts");
        state
            .events
            .on::<Done<Eat>, Tainted>(PART, Side::On, |ctx, tainted, ev| {
                if let Exit::Did(()) = ev.exit
                    && let Some(poison) = ctx.blueprints.id(&tainted.0)
                {
                    ctx.out.push(
                        ApplyEffect {
                            target: ev.verb.actor,
                            blueprint: poison,
                            giver: None,
                        }
                        .into(),
                    );
                }
                Continue(ev)
            });
        let whole = thing("bread").item().make(&mut state);
        let stale = thing("stale bread")
            .item()
            .with(Tainted("Bleeding".into()))
            .make(&mut state);

        state.run(
            Eat {
                actor: player,
                food: whole,
            }
            .into(),
        );
        assert!(state.world.satisfies::<&Eaten>(whole));
        assert!(!bleeding(&state, player), "plain food is harmless");

        // What caused the poison is the meal.
        let causes = hear(&mut state, Side::Actor, |ctx, _: &Done<ApplyEffect>| {
            let cause = ctx.during.and_then(|action| action.cause);
            cause.and_then(|id| ctx.turn.action(id)).map(|a| a.verb)
        });
        state.world.insert_one(player, Heard).expect("it exists");
        state.run(
            Eat {
                actor: player,
                food: stale,
            }
            .into(),
        );
        assert!(state.world.satisfies::<&Eaten>(stale));
        assert!(bleeding(&state, player));
        assert_eq!(*causes.borrow(), [Some(VerbId("Eat"))]);

        // Its ticks are actions of the effect itself, reaching only itself.
        let effect = *holding::attached(state.reads(), player)
            .last()
            .expect("the poison");
        state.world.insert_one(effect, Heard).expect("it exists");
        let ticks = hear(&mut state, Side::Actor, |ctx, ev: &Done<BleedTick>| {
            let during = ctx.during.expect("a Done has its action");
            (during.actor, during.reach, ev.verb.0)
        });
        let before = health(&state, player);
        while state.timers.next_due().is_some_and(|due| due <= Tick(150)) {
            let _ = step(&mut state);
        }
        assert_eq!(*ticks.borrow(), [(effect, Reach::Own, effect)]);
        assert!(health(&state, player) < before);
    }

    // 4. Crit chance for spell means only.

    /// Test part: its holder's spells always crit, for half again the damage.
    #[derive(Debug, Clone, Copy)]
    struct Spellwise;

    /// Test part: its holder's every blow crits.
    #[derive(Debug, Clone, Copy)]
    struct Keen;

    fn spellwise(state: &mut GameState) {
        state
            .events
            .on::<Consider<Strike>, Spellwise>(PART_THEN, Side::Actor, |ctx, _, mut ev| {
                let spell = ctx
                    .during
                    .is_some_and(|a| ctx.blueprints.means().hurt(&a.means) == HurtBy::Spell);
                if spell {
                    ev.ask.crit_bp = CERTAIN;
                    ev.ask.crit_pct = 50;
                }
                Continue(ev)
            });
    }

    fn crits(state: &mut GameState) -> Rc<RefCell<Vec<Option<bool>>>> {
        state
            .world
            .insert_one(state.player, Heard)
            .expect("it exists");
        hear(state, Side::Actor, |_, ev: &Done<Strike>| match ev.exit {
            Exit::Did(Struck { crit, .. }) => Some(crit),
            _ => None,
        })
    }

    #[test]
    fn a_spell_crit_part_answers_spells_and_not_blows() {
        let mut state = arena();
        pyromancer(&mut state);
        let player = state.player;
        sure_hits(&mut state, player);
        let (target, other) = (dummy(&mut state, (3, 3)), dummy(&mut state, (2, 1)));
        state
            .world
            .insert_one(player, Spellwise)
            .expect("it exists");
        spellwise(&mut state);
        let heard = crits(&mut state);
        let spell = bolt(&mut state, None);

        cast(&mut state, spell, (3, 3));
        state.run(blow(&state, player, other).into());

        assert_eq!(*heard.borrow(), [Some(true), Some(false)]);
        // 10 and a half again; the blow is its plain 4.
        assert_eq!(1000 - health(&state, other), 4);
        assert!(1000 - health(&state, target) > 10, "the crit added to it");
    }

    // 5. An effect on any crit.

    /// Test part: any critical hit its holder lands makes its target bleed.
    #[derive(Debug, Clone, Copy)]
    struct Cutting;

    fn cutting(state: &mut GameState) {
        state
            .events
            .on::<Done<Strike>, Cutting>(PART, Side::Actor, |ctx, _, ev| {
                if let Exit::Did(Struck { crit: true, .. }) = ev.exit
                    && let Some(blueprint) = ctx.blueprints.id("Bleeding")
                {
                    ctx.out.push(
                        ApplyEffect {
                            target: ev.verb.target,
                            blueprint,
                            giver: None,
                        }
                        .into(),
                    );
                }
                Continue(ev)
            });
        state
            .events
            .on::<Consider<Strike>, Keen>(PART, Side::Actor, |_, _, mut ev| {
                ev.ask.crit_bp = CERTAIN;
                ev.ask.crit_pct = 100;
                Continue(ev)
            });
    }

    /// docs/plans/log-colour.md: what a blow logs is `Struck` when it lands
    /// on a foe, `Missed` when it does not.
    #[test]
    fn a_blow_logs_struck_when_it_lands_and_missed_when_it_does_not() {
        use crate::state::LineClass;
        let mut state = arena();
        let player = state.player;
        sure_hits(&mut state, player);
        let hit = dummy(&mut state, (2, 1));
        let dodger = dummy(&mut state, (1, 2));
        sure_dodges(&mut state, dodger);

        state.run(blow(&state, player, hit).into());
        let (_, _, landed) = marked(&state).pop().expect("a line");
        assert_eq!(landed.class, LineClass::Struck);

        let before = state.log.pushed();
        state.run(blow(&state, player, dodger).into());
        let lines = marked(&state);
        assert!(state.log.pushed() > before, "a dodge says so");
        let (_, _, missed) = lines.last().expect("a line");
        assert_eq!(missed.class, LineClass::Missed);
    }

    #[test]
    fn a_crit_of_any_means_makes_its_target_bleed() {
        let mut state = arena();
        pyromancer(&mut state);
        let player = state.player;
        sure_hits(&mut state, player);
        state.world.insert_one(player, Cutting).expect("it exists");
        cutting(&mut state);
        let (plain, keen, cursed) = (
            dummy(&mut state, (2, 1)),
            dummy(&mut state, (1, 2)),
            dummy(&mut state, (3, 3)),
        );

        // A blow that does not crit does not cut.
        state.run(blow(&state, player, plain).into());
        assert!(!bleeding(&state, plain));

        // A blow that crits does.
        state.world.insert_one(player, Keen).expect("it exists");
        state.run(blow(&state, player, keen).into());
        assert!(bleeding(&state, keen));
        let _ = state.world.remove_one::<Keen>(player);

        // So does a spell that crits, by another part.
        state
            .world
            .insert_one(player, Spellwise)
            .expect("it exists");
        spellwise(&mut state);
        let spell = bolt(&mut state, None);
        cast(&mut state, spell, (3, 3));
        assert!(bleeding(&state, cursed));
    }

    // 6. A style-scoped part that skips unless its style is followed.

    /// Test part, on a style: a hit that follows its skill makes the target
    /// bleed.
    #[derive(Debug, Clone, Copy)]
    struct Duelist(SkillId);

    #[test]
    fn a_style_part_skips_what_does_not_follow_its_skill() {
        let mut state = bare_state_with(crate::testkit::blueprints());
        let skills = state.blueprints.skills();
        let fencing = skills.id("Fencing").expect("a style skill");
        let bow_dancing = skills.id("Bow dancing").expect("another");
        state
            .events
            .on::<Done<Strike>, Duelist>(PART, Side::Actor, |ctx, duelist, ev| {
                let follows = ctx
                    .during
                    .is_some_and(|action| action.follows.contains(&duelist.0));
                if follows
                    && let Exit::Did(Struck {
                        outcome: Outcome::Hit,
                        ..
                    }) = ev.exit
                    && let Some(blueprint) = ctx.blueprints.id("Bleeding")
                {
                    ctx.out.push(
                        ApplyEffect {
                            target: ev.verb.target,
                            blueprint,
                            giver: None,
                        }
                        .into(),
                    );
                }
                Continue(ev)
            });
        // Two duelists, each with the part on a followed style: one whose
        // style asks only for what a blow is, one whose style also asks for
        // a skill this blow does not use.
        let mut duelist = |at: (i32, i32), follows: Vec<SkillId>, target_at: (i32, i32)| {
            let who = thing("duelist")
                .health(1000)
                .melee(4, 4)
                .at(at.0, at.1)
                .make(&mut state);
            sure_hits(&mut state, who);
            thing("style")
                .with(crate::entity::Style {
                    domains: vec![Domain::Martial],
                    skill: fencing,
                    follows,
                    wielding: Vec::new(),
                    principles: Vec::new(),
                    invents: Vec::new(),
                    thrives: Vec::new(),
                })
                .with(Duelist(fencing))
                .attached_to(who)
                .make(&mut state);
            let target = dummy(&mut state, target_at);
            (who, target)
        };
        let (follower, hit) = duelist((1, 2), Vec::new(), (2, 2));
        let (stranger, spared) = duelist((10, 10), vec![bow_dancing], (11, 10));

        state.run(blow(&state, follower, hit).into());
        state.run(blow(&state, stranger, spared).into());

        assert!(health(&state, hit) < 1000 && health(&state, spared) < 1000);
        assert!(bleeding(&state, hit), "the blow followed the style");
        assert!(!bleeding(&state, spared), "this one did not");
    }

    // 7. A shield that stops one attack.

    const SHIELDED: &str = "a shield stands in the way";

    /// Test part, on an effect: refuses a strike at its wearer unless this
    /// turn has already refused one, and ends the effect once it has.
    #[derive(Debug, Clone, Copy)]
    struct Shield;

    /// Test part: when its holder waits, it strikes `0` twice.
    #[derive(Debug, Clone, Copy)]
    struct Volley(Entity);

    #[test]
    fn a_shield_stops_one_strike_of_two_and_is_gone() {
        let mut state = arena();
        state.blueprints = state
            .blueprints
            .clone()
            .with_reasons(Reasons::listing(&[SHIELDED]));
        let player = state.player;
        sure_hits(&mut state, player);
        let target = dummy(&mut state, (2, 1));
        let shield = thing("shield")
            .with(Shield)
            .with(Timed {
                start: state.now,
                duration: 1000,
            })
            .with(EffectTarget(target))
            .attached_to(target)
            .make(&mut state);
        state
            .world
            .insert_one(player, Volley(target))
            .expect("it exists");
        state.world.insert_one(target, Heard).expect("it exists");

        // The check is pure: it reads the turn for a strike it already refused.
        state
            .events
            .on::<Consider<Strike>, Shield>(PART, Side::On, |ctx, _, ev| {
                let Some(during) = ctx.during else {
                    return Continue(ev);
                };
                let shielded = ctx.blueprints.reasons().id(SHIELDED).expect("listed");
                let spent = ctx
                    .turn
                    .latest_exit::<Strike>(during.cause, |earlier| {
                        earlier.id != during.id && earlier.on == during.on
                    })
                    .is_some_and(
                        |exit| matches!(exit, Exit::Refused(why) if why.reason == shielded),
                    );
                if spent {
                    Continue(ev)
                } else {
                    ev.refuse(shielded)
                }
            });
        // The spending is a Do: its end is pushed by its own refusal's Done.
        state
            .events
            .on::<Done<Strike>, Shield>(PART, Side::On, |ctx, _, ev| {
                let shielded = ctx.blueprints.reasons().id(SHIELDED).expect("listed");
                if let Exit::Refused(Why { by, reason }) = ev.exit
                    && reason == shielded
                    && by == ctx.holder
                {
                    ctx.out.push(
                        ModifyDuration {
                            effect: by,
                            change: DurationChange::ScaleTotal(0),
                        }
                        .into(),
                    );
                }
                Continue(ev)
            });
        state
            .events
            .on::<Done<Wait>, Volley>(PART, Side::Actor, |ctx, volley, ev| {
                let attacker = ev.verb.actor;
                if let Some(dice) = combat::strike(ctx.reads, ctx.blueprints.skills(), attacker) {
                    for _ in 0..2 {
                        ctx.out.push(Strike::of(attacker, volley.0, dice).into());
                    }
                }
                Continue(ev)
            });
        let exits = hear(&mut state, Side::On, |_, ev: &Done<Strike>| {
            ev.exit.map(|_| ())
        });

        state.run(Wait { actor: player }.into());

        let shielded = state.blueprints.reasons().id(SHIELDED).expect("listed");
        assert_eq!(
            *exits.borrow(),
            [
                Exit::Refused(Why {
                    by: shield,
                    reason: shielded
                }),
                Exit::Did(())
            ]
        );
        assert_eq!(1000 - health(&state, target), 4, "one blow got through");
        assert!(!state.world.contains(shield), "the shield is spent");
    }

    // 8. A beguiling part and the check it asks for.

    const TESTED: &str = "she tests your will before the blow";

    /// Test part: a strike at its holder is refused unless a `Resist`
    /// against it passed first; a refusal asks for one, and its outcome
    /// lets the blow through or turns it. The effect it lays on a charmed
    /// attacker is a blueprint named in content.
    #[derive(Debug, Clone)]
    struct Beguiling {
        charm: String,
    }

    /// Test part: its holder's will, as the chance out of 10 000 that it
    /// passes a `Resist`.
    #[derive(Debug, Clone, Copy)]
    struct Willful(u32);

    /// The creatures within a step of `who`, itself included, but not
    /// `not`, in the order they were made.
    fn near(reads: Reads<'_>, who: Entity, not: Entity) -> Vec<Entity> {
        let Some(at) = reads.part::<Position>(who).map(|at| *at) else {
            return Vec::new();
        };
        reads
            .select::<(Entity, &Position, &Health)>()
            .iter()
            .filter(|(entity, pos, _)| {
                *entity != not
                    && reads.part::<Dead>(*entity).is_none()
                    && (pos.x - at.x).abs().max((pos.y - at.y).abs()) <= 1
            })
            .map(|(entity, _, _)| entity)
            .collect()
    }

    fn beguile(state: &mut GameState) {
        state.blueprints = state
            .blueprints
            .clone()
            .with_reasons(Reasons::listing(&[TESTED]));
        state
            .events
            .on::<Consider<Strike>, Beguiling>(PART, Side::On, |ctx, _, ev| {
                let Some(during) = ctx.during else {
                    return Continue(ev);
                };
                // Let through only a strike a passed `Resist` of the same two
                // called for.
                let tested = during.cause.is_some_and(|cause| {
                    ctx.turn.exit::<Resist>(cause) == Some(Exit::Did(true))
                        && ctx.turn.action(cause).is_some_and(|resist| {
                            resist.actor == during.actor && resist.on == during.on
                        })
                });
                if tested {
                    Continue(ev)
                } else {
                    ev.refuse(ctx.blueprints.reasons().id(TESTED).expect("listed"))
                }
            });
        state
            .events
            .on::<Done<Strike>, Beguiling>(PART, Side::On, |ctx, _, ev| {
                if let Exit::Refused(Why { by, reason }) = ev.exit
                    && Some(reason) == ctx.blueprints.reasons().id(TESTED)
                {
                    ctx.out.push(
                        Resist {
                            who: ev.verb.attacker,
                            against: by,
                        }
                        .into(),
                    );
                }
                Continue(ev)
            });
        state
            .events
            .on::<Done<Resist>, Beguiling>(PART, Side::On, |ctx, beguiling, ev| {
                let Resist { who, against } = ev.verb;
                let Some(dice) = combat::strike(ctx.reads, ctx.blueprints.skills(), who) else {
                    return Continue(ev);
                };
                match ev.exit {
                    // Passed: the blow, caused by the check, so her Consider
                    // lets it through.
                    Exit::Did(true) => ctx.out.push(Strike::of(who, against, dice).into()),
                    // Failed: charmed, and the blow goes astray, to whoever
                    // is beside the attacker, itself among them.
                    Exit::Did(false) => {
                        if let Some(blueprint) = ctx.blueprints.id(&beguiling.charm) {
                            ctx.out.push(
                                ApplyEffect {
                                    target: who,
                                    blueprint,
                                    giver: None,
                                }
                                .into(),
                            );
                        }
                        let victims = near(ctx.reads, who, against);
                        if !victims.is_empty() {
                            use rand::RngExt;
                            let at = ctx
                                .rng(crate::rng::Stream::Combat)
                                .random_range(0..victims.len());
                            ctx.out.push(Strike::of(who, victims[at], dice).into());
                        }
                    }
                    Exit::Refused(_) | Exit::Interrupted => {}
                }
                Continue(ev)
            });
        state
            .events
            .on::<Consider<Resist>, Willful>(PART, Side::Actor, |_, will, mut ev| {
                ev.ask.pass_bp = will.0;
                Continue(ev)
            });
    }

    /// The player, a succubus beside them and a bystander on their other
    /// side, all on sure ground.
    fn temptation(will: u32) -> (GameState, Entity, Entity) {
        let mut state = arena();
        let player = state.player;
        sure_hits(&mut state, player);
        state
            .world
            .insert_one(player, Willful(will))
            .expect("it exists");
        let succubus = thing("succubus")
            .health(1000)
            .hostile()
            .with(Beguiling {
                charm: "Bleeding".into(),
            })
            .at(2, 1)
            .make(&mut state);
        let bystander = dummy(&mut state, (1, 2));
        beguile(&mut state);
        (state, succubus, bystander)
    }

    #[test]
    fn the_preview_names_the_check_before_the_blow() {
        let (state, succubus, _) = temptation(CERTAIN);
        let asked = preview(&state, blow(&state, state.player, succubus));
        let why = asked.refused.expect("she refuses the blow as it stands");
        assert_eq!(why.by, succubus);
        assert_eq!(state.blueprints.reasons().says(why.reason), TESTED);
    }

    #[test]
    fn a_passed_check_lets_the_blow_through() {
        let (mut state, succubus, bystander) = temptation(CERTAIN);
        let player = state.player;

        state.run(blow(&state, player, succubus).into());

        assert_eq!(1000 - health(&state, succubus), 4, "the blow landed");
        assert_eq!(health(&state, bystander), 1000);
        assert!(holding::attached(state.reads(), player).is_empty());
    }

    #[test]
    fn a_failed_check_charms_the_attacker_and_turns_the_blow() {
        let (mut state, succubus, bystander) = temptation(0);
        let player = state.player;
        let before = health(&state, player);

        state.run(blow(&state, player, succubus).into());

        assert_eq!(health(&state, succubus), 1000, "she was not struck");
        assert!(bleeding(&state, player), "the attacker is charmed");
        // The blow went to the bystander or to the attacker itself.
        let struck = (1000 - health(&state, bystander)) + (before - health(&state, player));
        assert!(struck >= 4, "someone beside the attacker took the blow");
    }

    // 9. A sleeper that cannot be woken.

    const SOUND: &str = "she sleeps like the dead";

    /// Test part: its holder's `Wake` is refused.
    #[derive(Debug, Clone, Copy)]
    struct Deep;

    #[test]
    fn a_part_can_refuse_a_wake_and_the_sleeper_keeps_dozing() {
        let mut state = arena();
        state.blueprints = state
            .blueprints
            .clone()
            .with_reasons(Reasons::listing(&[SOUND]));
        let sleeper = dummy(&mut state, (3, 1));
        state
            .world
            .insert(sleeper, (crate::entity::Dozing, Deep, Heard))
            .expect("it exists");
        state
            .events
            .on::<Consider<crate::verbs::Wake>, Deep>(PART, Side::Actor, |ctx, _, ev| {
                ev.refuse(ctx.blueprints.reasons().id(SOUND).expect("listed"))
            });
        let exits = hear(
            &mut state,
            Side::Actor,
            |_, ev: &Done<crate::verbs::Wake>| ev.exit.map(|_| ()),
        );

        crate::sleep::harmed(&mut state, sleeper);
        crate::command::apply_commands(&mut state);

        let sound = state.blueprints.reasons().id(SOUND).expect("listed");
        assert_eq!(
            *exits.borrow(),
            [Exit::Refused(Why {
                by: sleeper,
                reason: sound
            })]
        );
        assert!(state.world.satisfies::<&crate::entity::Dozing>(sleeper));
    }
}
