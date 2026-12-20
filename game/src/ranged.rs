//! Flight of a thrown or fired thing (ADR 0013): the straight line it
//! travels, the first creature on it, and where it comes to rest. Only how
//! it meets the first creature is rolled.

use hecs::Entity;
use rand::RngExt;

use crate::action::{Action, Asked, Exit, How, On, Reach, Rules, Verb, rules_with_act};
use crate::ammo;
use crate::base::resolve::{Mutate, Resolve};
use crate::cell::Rgb;
use crate::combat::{Dice, Outcome, fire_strike, throw_strike};
use crate::command::Command;
use crate::cost;
use crate::effect::BASIS_POINTS;
use crate::entity::{Appearance, Dead, EquippedOn, FlightLook, Found, Health, Position, Throwable};
use crate::equipment;
use crate::fx::Fx;
use crate::grammar::{Subject, capitalize};
use crate::holding;
use crate::map::Tile;
use crate::means::{Means, MeansId};
use crate::reason::ReasonId;
use crate::side;
use crate::skill::Launch;
use crate::state::GameState;
use crate::strike::{Strike, Struck};
use crate::time::Tick;
use crate::verbs::Draw;

/// The tiles from `from` (not included) to `to` (included): Bresenham's
/// line, integer only. Empty when the two are the same tile.
pub fn line(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let (dx, dy) = ((to.0 - from.0).abs(), -(to.1 - from.1).abs());
    let (step_x, step_y) = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
    let (mut x, mut y) = from;
    let mut error = dx + dy;
    let mut tiles = Vec::new();
    while (x, y) != to {
        let doubled = 2 * error;
        if doubled >= dy {
            error += dy;
            x += step_x;
        }
        if doubled <= dx {
            error += dx;
            y += step_y;
        }
        tiles.push((x, y));
    }
    tiles
}

/// Taken off a missile's hit chance, or the chance a bolt is stopped, when
/// its target stands in cover (docs/plans/ranged.md).
pub(crate) const COVER_BP: i32 = 2_500;

/// Whether a missile from `from` to `at` crosses a boulder on the tile next to
/// `at`: the second-to-last tile of its line, the one `flight` follows. A
/// boulder beside the shooter costs it nothing, you loose over your own cover.
pub(crate) fn in_cover(state: &GameState, from: (i32, i32), at: (i32, i32)) -> bool {
    let tiles = line(from, at);
    tiles
        .len()
        .checked_sub(2)
        .and_then(|next| tiles.get(next))
        .is_some_and(|&(x, y)| state.map.get(x, y) == Some(&Tile::Boulder))
}

/// Tiles between two points as a flying thing counts them: diagonals cost
/// one, like a step.
pub fn distance(from: (i32, i32), to: (i32, i32)) -> i32 {
    (to.0 - from.0).abs().max((to.1 - from.1).abs())
}

/// Where a missile aimed at a tile goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flight {
    /// Every tile it passes, the landing tile last. Empty if it can't move.
    pub path: Vec<(i32, i32)>,
    /// Where it comes to rest: the creature's tile, the last open tile
    /// before a wall, or the end of its range.
    pub landing: (i32, i32),
    /// The first creature on the way, if any.
    pub hit: Option<Entity>,
}

/// `shooter`'s missile aimed at `to`, stopping after `range` tiles, at a
/// wall (it lands before it) or at the first living creature. The shooter's
/// own tile is never a target.
pub(crate) fn flight(
    state: &GameState,
    shooter: Entity,
    from: (i32, i32),
    to: (i32, i32),
    range: i32,
) -> Flight {
    let creatures: Vec<(Entity, (i32, i32))> = state
        .select::<(Entity, &Position, &Health)>()
        .without::<&Dead>()
        .iter()
        .filter(|&(entity, _, _)| entity != shooter)
        .map(|(entity, pos, _)| (entity, (pos.x, pos.y)))
        .collect();
    let mut path = Vec::new();
    let mut landing = from;
    for tile in line(from, to).into_iter().take(range.max(0) as usize) {
        if !Tile::is_clear(state.map.get(tile.0, tile.1)) {
            break;
        }
        path.push(tile);
        landing = tile;
        if let Some(&(hit, _)) = creatures.iter().find(|&&(_, at)| at == tile) {
            return Flight {
                path,
                landing,
                hit: Some(hit),
            };
        }
    }
    Flight {
        path,
        landing,
        hit: None,
    }
}

/// A missile's flight, left for the frontend to animate: how it looks and the
/// tiles it crossed. The world has already moved on by the time it is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trail {
    pub glyph: char,
    pub fg: Rgb,
    pub path: Vec<(i32, i32)>,
    /// What its flight carries besides the glyph (its `FlightLook`).
    pub look: FlightLook,
}

/// A missile ready to leave the shooter: what flies, how it hurts and how
/// far it goes. Built the same way for the command and for the aiming
/// preview, so they cannot disagree.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ready {
    pub missile: Entity,
    pub strike: Dice,
    pub range: i32,
    /// Thrown, or fired from which launcher: decides the skills it uses.
    pub launch: Launch,
    /// Where the missile comes from: a launcher or quiver, or `None` for
    /// the shooter's own hands (carried or equipped).
    container: Option<Entity>,
    verb: &'static str,
    /// Chance, out of 10 000, that it is lost when it hits a creature.
    break_bp: Option<u32>,
}

/// `actor` throwing `item`, which they must hold and which must be throwable.
pub(crate) fn ready_throw(state: &GameState, actor: Entity, item: Entity) -> Result<Ready, String> {
    let reads = state.reads();
    let held = holding::carried(reads, actor).contains(&item)
        || equipment::equipped(reads, actor)
            .iter()
            .any(|&(worn, _)| worn == item);
    if !held {
        return Err("You do not have that.".to_string());
    }
    let (Some(strike), Some(throwable)) = (
        throw_strike(reads, state.blueprints.skills(), actor, item),
        state.part::<Throwable>(item).map(|t| *t),
    ) else {
        return Err("You can't throw that.".to_string());
    };
    Ok(Ready {
        missile: item,
        strike,
        range: throwable.range,
        launch: Launch::Thrown,
        container: None,
        verb: "throw",
        break_bp: None,
    })
}

/// `actor` firing the launcher they wield with the arrow it would use: the
/// nocked one, else the next in an equipped quiver.
pub(crate) fn ready_fire(state: &GameState, actor: Entity) -> Result<Ready, String> {
    let stand = position(state, actor);
    ready_fire_from(state, actor, stand)
}

/// `ready_fire` as it would be from `stand`, where a technique steps before
/// it shoots (ADR 0024): point blank is judged there.
pub(crate) fn ready_fire_from(
    state: &GameState,
    actor: Entity,
    stand: Option<(i32, i32)>,
) -> Result<Ready, String> {
    let reads = state.reads();
    let Some((launcher, spec)) = ammo::wielded_launcher(reads, actor) else {
        return Err("You have nothing to fire.".to_string());
    };
    let Some((arrow, container)) = ammo::next_arrow(reads, actor, launcher, spec.ammo) else {
        return Err("You have no arrows.".to_string());
    };
    let Some((mut strike, break_bp)) = fire_strike(
        reads,
        state.blueprints.skills(),
        actor,
        (launcher, spec),
        arrow,
    ) else {
        return Err("You can't fire that.".to_string());
    };
    let steady = crate::style::has_principle(reads, actor, crate::entity::Does::SteadyClose);
    strike.point_blank = !steady && stand.is_some_and(|stand| point_blank_at(state, actor, stand));
    // A hand-nocked arrow was set before any step, so it is always steady.
    strike.snap = container != launcher && drawn_on_the_move(state, actor, stand);
    // A step to `stand` first loses the draw; a snap shot is never aimed.
    strike.aimed = !strike.snap && drawn(state, actor) && stand == position(state, actor);
    Ok(Ready {
        missile: arrow,
        strike,
        range: spec.range,
        launch: Launch::Fired(launcher),
        container: Some(container),
        verb: "shoot",
        break_bp: Some(break_bp),
    })
}

/// Whether `actor`'s draw holds: it drew after its last step and its last shot
/// (absent counts as earlier), so its next shot is aimed. Read from timestamps,
/// nothing expires (ADR 0006).
pub(crate) fn drawn(state: &GameState, actor: Entity) -> bool {
    let Some(drawn) = state.part::<crate::entity::Drawn>(actor).map(|d| d.at) else {
        return false;
    };
    let later = |at: Option<Tick>| at.is_none_or(|at| drawn > at);
    later(state.part::<crate::entity::Strode>(actor).map(|s| s.at))
        && later(state.part::<crate::entity::Loosed>(actor).map(|l| l.at))
}

/// Whether the player's draw holds, for the status line.
pub fn player_drawn(state: &GameState) -> bool {
    drawn(state, state.player)
}

rules_with_act!(DrawRules for Draw, |v, r, _action| {
    // Applies `Command::Draw`.
    if ready_fire(r.state(), v.0).is_err() {
        return;
    }
    let now = r.state().now;
    r.give(v.0, crate::entity::Drawn { at: now });
    let message = Subject::of(r.reads(), v.0).sentence("draw", "");
    r.beside().log.push(message);
});

/// Within this long of its last shot a shooter is still reloading; a step in
/// that time means the next arrow was drawn on the move.
pub(crate) const SETTLE: u64 = 200;

/// Whether `actor`'s next arrow, shot from `stand`, was drawn on the move:
/// it shot within `SETTLE` and has stepped since (or steps to `stand` first,
/// as a technique's dash does). The first shot of an encounter never is: the
/// shooter came in ready (docs/plans/fights.md).
fn drawn_on_the_move(state: &GameState, actor: Entity, stand: Option<(i32, i32)>) -> bool {
    let Some(loosed) = state.part::<crate::entity::Loosed>(actor).map(|l| l.at) else {
        return false;
    };
    if state.now.since(loosed) > SETTLE {
        return false;
    }
    let stepped = state
        .part::<crate::entity::Strode>(actor)
        .is_some_and(|strode| strode.at > loosed);
    stepped || stand.is_some_and(|stand| Some(stand) != position(state, actor))
}

/// Accuracy lost firing a launcher with an enemy next to the shooter: a
/// bow wants room to draw (docs/plans/bow-dancing.md). Thrown things are
/// not affected.
pub(crate) const POINT_BLANK: i32 = 4;

/// Whether a living enemy stands on any of the 8 tiles around `actor`.
pub fn point_blank(state: &GameState, actor: Entity) -> bool {
    position(state, actor).is_some_and(|at| point_blank_at(state, actor, at))
}

/// `point_blank` for `actor` standing on `(x, y)`.
pub(crate) fn point_blank_at(state: &GameState, actor: Entity, (x, y): (i32, i32)) -> bool {
    let reads = state.reads();
    let mut creatures = state
        .select::<(Entity, &Position, &Health)>()
        .without::<&Dead>();
    creatures.iter().any(|(other, pos, health)| {
        other != actor
            && health.current > 0
            && distance((x, y), (pos.x, pos.y)) == 1
            && side::enemies(reads, actor, other)
    })
}

/// Whether `ready` may be aimed at `at` right now. The player can only aim
/// at tiles in view.
pub(crate) fn check(
    state: &GameState,
    actor: Entity,
    ready: &Ready,
    at: (i32, i32),
) -> Result<(), String> {
    check_range(state, actor, ready.range, at)
}

/// `check` for anything that reaches `range` tiles, a spell as well as a missile.
pub(crate) fn check_range(
    state: &GameState,
    actor: Entity,
    range: i32,
    at: (i32, i32),
) -> Result<(), String> {
    let Some(from) = position(state, actor) else {
        return Err("You can't aim from nowhere.".to_string());
    };
    if from == at {
        return Err("You can't aim at yourself.".to_string());
    }
    if distance(from, at) > range {
        return Err("That is out of range.".to_string());
    }
    if actor == state.player
        && !state
            .memory
            .visible
            .get(at.0, at.1)
            .copied()
            .unwrap_or(false)
    {
        return Err("You can't see that spot.".to_string());
    }
    Ok(())
}

pub(crate) fn position(state: &GameState, entity: Entity) -> Option<(i32, i32)> {
    let at = state.part::<Position>(entity)?;
    Some((at.x, at.y))
}

/// Why `Throw` is refused, if it is.
pub(crate) fn check_throw(
    state: &GameState,
    actor: Entity,
    item: Entity,
    at: (i32, i32),
) -> Result<(), String> {
    check(state, actor, &ready_throw(state, actor, item)?, at)
}

/// Why `Fire` is refused, if it is.
pub(crate) fn check_fire(state: &GameState, actor: Entity, at: (i32, i32)) -> Result<(), String> {
    check(state, actor, &ready_fire(state, actor)?, at)
}

/// `Throw`'s rules: the Consider is the verb's own, the Do is here.
pub(crate) struct ThrowRules;

impl Rules<Throw> for ThrowRules {
    fn on(verb: &Throw, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &Throw, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &Throw, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &Throw, state: &GameState) {
        verb.ask(state);
    }
    fn settle(_verb: &Throw, _state: &GameState, _ask: ()) {}
    fn unreachable(
        _verb: &Throw,
        _state: &GameState,
        _action: &Action,
        _ask: &(),
    ) -> Option<ReasonId> {
        None
    }
    fn provokes(verb: &Throw, state: &GameState, ask: &()) -> Option<crate::opportunity::Provoked> {
        verb.provokes(state, ask)
    }
    /// Applies `Command::Throw`.
    fn act(verb: Throw, r: &mut Resolve<'_>, _action: &Action, _asked: Asked<()>) {
        if let Ok(ready) = ready_throw(r.state(), verb.actor, verb.item) {
            launch(r, verb.actor, ready, verb.at);
        }
    }
}

/// `Fire`'s rules: the Consider is the verb's own, the Do is here.
pub(crate) struct FireRules;

impl Rules<Fire> for FireRules {
    fn on(verb: &Fire, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &Fire, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &Fire, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &Fire, state: &GameState) {
        verb.ask(state);
    }
    fn settle(_verb: &Fire, _state: &GameState, _ask: ()) {}
    fn unreachable(
        _verb: &Fire,
        _state: &GameState,
        _action: &Action,
        _ask: &(),
    ) -> Option<ReasonId> {
        None
    }
    fn provokes(verb: &Fire, state: &GameState, ask: &()) -> Option<crate::opportunity::Provoked> {
        verb.provokes(state, ask)
    }
    /// Applies `Command::Fire`.
    fn act(verb: Fire, r: &mut Resolve<'_>, _action: &Action, _asked: Asked<()>) {
        if let Ok(ready) = ready_fire(r.state(), verb.actor) {
            launch(r, verb.actor, ready, verb.at);
        }
    }
}

/// Sends `ready` toward `at`: it leaves its holder and comes to rest where
/// `flight` says, and whoever is first in line takes `Damage`. The
/// damage roll is one combat-stream draw, made only when something is hit;
/// ammunition then makes a second, for breaking.
pub(crate) fn launch(r: &mut Resolve<'_>, actor: Entity, ready: Ready, at: (i32, i32)) {
    let Some(from) = position(r.state(), actor) else {
        return;
    };
    if matches!(ready.launch, Launch::Fired(_)) {
        let now = r.state().now;
        r.give(actor, crate::entity::Loosed { at: now });
    }
    let item = ready.missile;
    let flight = flight(r.state(), actor, from, at, ready.range);
    if !flight.path.is_empty() {
        let (glyph, fg) = r
            .reads()
            .part::<Appearance>(item)
            .map_or(('*', Rgb(220, 220, 220)), |look| (look.glyph, look.fg));
        let look = r
            .reads()
            .part::<FlightLook>(item)
            .map(|look| (*look).clone())
            .unwrap_or_default();
        r.beside().fx.push(Fx::Flight(Trail {
            glyph,
            fg,
            path: flight.path.clone(),
            look,
        }));
    }

    match ready.container {
        Some(container) => r.unstow(container, item),
        None if r
            .reads()
            .entity(item)
            .is_some_and(|it| it.has::<EquippedOn>()) =>
        {
            r.take_off(actor, item);
        }
        None => r.unstow(actor, item),
    }

    let what = Subject::of(r.reads(), item);
    let aimed = flight.hit.map_or_else(String::new, |target| {
        format!(" at {}", Subject::of(r.reads(), target).noun())
    });
    let message =
        Subject::of(r.reads(), actor).sentence(ready.verb, &format!("{}{aimed}", what.noun()));
    r.beside().log.push(message);

    // The flight is RNG-free; only how it meets its target is rolled, by the
    // `Strike` pushed here. A miss or a dodge comes to rest at the target's
    // feet, so the path the aim preview drew stays true. The queue order, the
    // strike (outcome, damage roll), then `Land` (break roll), then the
    // strike's `Damage`, keeps the draws a shot always made.
    if let Some(target) = flight.hit {
        r.push(Strike::flown(actor, target, ready.strike, ready.launch).into());
    }
    r.push(
        Land {
            shooter: actor,
            missile: item,
            at: flight.landing,
            target: flight.hit,
            break_bp: ready.break_bp,
        }
        .into(),
    );
}

/// A missile comes to rest after its flight: on the floor where the flight
/// ended, found, or broken if it struck a creature and its chance came up.
/// Its own verb, never a hook in `Strike` (ADR 0037, Split, never hook): it
/// finds the `Strike` its `Fire` or `Throw` pushed beside it (the latest one
/// with its own cause, from `shooter` at `target`) and reads how it landed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Land {
    pub shooter: Entity,
    pub missile: Entity,
    /// Where the flight ended.
    pub at: (i32, i32),
    /// The creature the flight hit, so there is a strike to read.
    pub target: Option<Entity>,
    /// Chance, out of 10 000, that it is lost when it struck a creature.
    pub break_bp: Option<u32>,
}

impl Verb for Land {
    const NAME: &'static str = "Land";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.shooter
    }

    fn on(&self, _state: &GameState) -> On {
        On::Tile(self.at.0, self.at.1)
    }

    /// Only the missile: it lands even if the shooter died on the way.
    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.missile), None]
    }

    fn how(&self, state: &GameState) -> How {
        How {
            means: crate::means::of(
                state.reads(),
                &state.blueprints,
                &[Some(self.missile)],
                MeansId::MISSILE,
            ),
            reach: Reach::Flight,
            with: Some(self.missile),
            ..How::default()
        }
    }

    /// A consequence: the shot or throw that sent it has paid.
    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) {}
}

/// `Land`'s rules: the Consider is the verb's own, the Do is here.
pub(crate) struct LandRules;

impl Rules<Land> for LandRules {
    fn on(verb: &Land, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &Land, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &Land, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &Land, state: &GameState) {
        verb.ask(state);
    }
    fn settle(_verb: &Land, _state: &GameState, _ask: ()) {}
    fn unreachable(
        _verb: &Land,
        _state: &GameState,
        _action: &Action,
        _ask: &(),
    ) -> Option<ReasonId> {
        None
    }
    fn provokes(
        _verb: &Land,
        _state: &GameState,
        _ask: &(),
    ) -> Option<crate::opportunity::Provoked> {
        None
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "11e: shatter/lay still take GameState; tracked by scripts/state-mut.tsv"
    )]
    fn act(verb: Land, r: &mut Resolve<'_>, action: &Action, _asked: Asked<()>) {
        if r.reads()
            .entity(verb.missile)
            .is_some_and(|it| it.has::<crate::entity::Shatters>())
        {
            let blast = crate::spell::blast_of(r.reads(), verb.missile);
            let lays = crate::laid::lays_of(r.state(), verb.missile);
            let what = Subject::of(r.reads(), verb.missile);
            r.drop_entity(verb.missile);
            r.beside()
                .log
                .push(format!("{} shatters.", capitalize(what.noun())));
            // The burst and the laid things are spell and laid-ground rules not yet on `Resolve`.
            if let Some(blast) = blast {
                crate::spell::shatter(r.state_mut(), verb.shooter, verb.at, blast, action.id);
            }
            if let Some((blueprint, area)) = lays {
                crate::laid::lay(r.state_mut(), &blueprint, area, verb.at);
            }
            return;
        }
        let struck = verb.target.is_some_and(|target| {
            matches!(
                r.state()
                    .turn
                    .latest_exit::<Strike>(action.cause, |strike| {
                        strike.actor == verb.shooter && strike.on == On::Creature(target)
                    }),
                Some(Exit::Did(Struck {
                    outcome: Outcome::Hit | Outcome::Graze | Outcome::Deflected(_),
                    ..
                }))
            )
        });
        let breaks = struck
            && verb.break_bp.is_some_and(|chance| {
                r.beside().rngs.combat.random_range(0..BASIS_POINTS) < u64::from(chance)
            });
        if breaks {
            let what = Subject::of(r.reads(), verb.missile);
            r.drop_entity(verb.missile);
            r.beside()
                .log
                .push(format!("{} breaks.", capitalize(what.noun())));
        } else {
            let (x, y) = verb.at;
            r.give_all(verb.missile, (Position { x, y }, Found));
        }
    }
}

impl From<Land> for Command {
    fn from(verb: Land) -> Self {
        Command::Land(verb, None)
    }
}

/// The skills a shot or throw of `ready` uses, as its `Strike` will; none for
/// one that cannot leave the hand.
fn shot_skills(state: &GameState, ready: Option<Ready>) -> Vec<crate::skill::SkillId> {
    ready.map_or_else(Vec::new, |ready| {
        crate::skill::missile(
            state.reads(),
            state.blueprints.skills(),
            ready.launch,
            &ready.strike,
        )
    })
}

/// `actor` hurls `item`, carried or equipped, at the tile `at`: it flies to
/// the first creature or wall on the line (ADR 0013) and comes to rest there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Throw {
    pub actor: Entity,
    pub item: Entity,
    pub at: (i32, i32),
}

impl Verb for Throw {
    const NAME: &'static str = "Throw";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn on(&self, _state: &GameState) -> On {
        On::Tile(self.at.0, self.at.1)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.item)]
    }

    fn how(&self, state: &GameState) -> How {
        How {
            means: crate::means::of(
                state.reads(),
                &state.blueprints,
                &[Some(self.item)],
                MeansId::MISSILE,
            ),
            reach: Reach::Flight,
            skills: shot_skills(state, ready_throw(state, self.actor, self.item).ok()),
            with: Some(self.item),
        }
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        Some(cost::THROW)
    }

    fn ask(&self, _state: &GameState) {}

    /// Only a throw that will leave the hand: a refused one is none.
    fn provokes(&self, state: &GameState, _ask: &()) -> Option<crate::opportunity::Provoked> {
        ready_throw(state, self.actor, self.item)
            .and_then(|ready| check(state, self.actor, &ready, self.at))
            .is_ok()
            .then_some(crate::opportunity::Provoked::Shot)
    }
}

impl From<Throw> for Command {
    fn from(verb: Throw) -> Self {
        Command::Throw(verb, None)
    }
}

/// `actor` shoots the launcher it wields at the tile `at`, with the nocked
/// arrow or else the next one in an equipped quiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fire {
    pub actor: Entity,
    pub at: (i32, i32),
}

impl Verb for Fire {
    const NAME: &'static str = "Fire";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn on(&self, _state: &GameState) -> On {
        On::Tile(self.at.0, self.at.1)
    }

    /// Its skills are its arrow's strike's (`skill::missile`), so a style's
    /// principle that answers the shot (bow dancing's `ShootsFree`) scopes to
    /// the launcher in hand, as a strike's does to the weapon.
    fn how(&self, state: &GameState) -> How {
        How {
            means: Means::of(MeansId::MISSILE),
            reach: Reach::Flight,
            skills: shot_skills(state, ready_fire(state, self.actor).ok()),
            ..How::default()
        }
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        Some(cost::FIRE)
    }

    fn ask(&self, _state: &GameState) {}

    /// Only a shot that will be loosed: a refused one (`fire` logs why) is none.
    fn provokes(&self, state: &GameState, _ask: &()) -> Option<crate::opportunity::Provoked> {
        ready_fire(state, self.actor)
            .and_then(|ready| check(state, self.actor, &ready, self.at))
            .is_ok()
            .then_some(crate::opportunity::Provoked::Shot)
    }
}

impl From<Fire> for Command {
    fn from(verb: Fire) -> Self {
        Command::Fire(verb, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::Rgb;
    use crate::combat;
    use crate::command::{Move, Wait};
    use crate::entity::{AmmoKind, Armor, DamageTypeId, OnHit, OnHitEntry, Stat};
    use crate::fx::take_fx;
    use crate::input::PlayerAction;
    use crate::state::tests::bare_state;
    use crate::testkit::{last_log, sure_hits, thing};
    use crate::time::take_turn;
    use crate::view::ItemRef;

    #[test]
    fn a_line_ends_on_its_target_and_skips_its_start() {
        assert_eq!(line((1, 1), (4, 1)), [(2, 1), (3, 1), (4, 1)]);
        assert_eq!(line((1, 1), (3, 3)), [(2, 2), (3, 3)]);
        assert_eq!(line((1, 1), (1, 1)), []);
    }

    #[test]
    fn a_line_has_one_tile_per_step_of_the_longer_axis() {
        for to in [(9, 4), (-3, 7), (0, -5), (6, -6), (2, 9)] {
            let tiles = line((0, 0), to);
            assert_eq!(tiles.len() as i32, distance((0, 0), to), "{to:?}");
            assert_eq!(tiles.last(), Some(&to));
        }
    }

    #[test]
    fn a_line_is_connected_and_deterministic() {
        let tiles = line((2, 2), (11, 6));
        assert_eq!(tiles, line((2, 2), (11, 6)));
        let mut previous = (2, 2);
        for tile in tiles {
            assert_eq!(distance(previous, tile), 1);
            previous = tile;
        }
    }

    #[test]
    fn a_missile_lands_at_the_end_of_its_range() {
        let state = bare_state();
        let flight = flight(&state, state.player, (1, 1), (9, 1), 4);
        assert_eq!((flight.landing, flight.hit), ((5, 1), None));
        assert_eq!(flight.path.len(), 4);
    }

    #[test]
    fn a_missile_stops_at_the_first_creature() {
        let mut state = bare_state();
        let near = thing("near").at(3, 1).health(5).make(&mut state);
        thing("far").at(5, 1).health(5).make(&mut state);
        let flight = flight(&state, state.player, (1, 1), (5, 1), 8);
        assert_eq!((flight.landing, flight.hit), ((3, 1), Some(near)));
    }

    #[test]
    fn a_missile_lands_before_a_wall() {
        let mut state = bare_state();
        state.map.set(4, 1, Tile::Wall);
        let flight = flight(&state, state.player, (1, 1), (7, 1), 8);
        assert_eq!((flight.landing, flight.hit), ((3, 1), None));
    }

    #[test]
    fn the_dead_and_the_shooter_are_not_in_the_way() {
        let mut state = bare_state();
        let corpse = thing("corpse").at(3, 1).health(5).make(&mut state);
        state.give(corpse, Dead);
        let flight = flight(&state, state.player, (1, 1), (4, 1), 8);
        assert_eq!((flight.landing, flight.hit), ((4, 1), None));
    }

    const CUTS_AND_PIERCES: [DamageTypeId; 2] = [DamageTypeId::SLASHING, DamageTypeId::PIERCING];

    /// A knife in the player's pack that always rolls 3.
    fn knife(state: &mut GameState) -> Entity {
        thing("throwing knife")
            .item()
            .throwable(6, (3, 3), Stat::Agility, &CUTS_AND_PIERCES)
            .carried_by(state.player)
            .make(state)
    }

    fn goblin(state: &mut GameState, x: i32) -> Entity {
        thing("goblin").at(x, 1).health(10).hostile().make(state)
    }

    fn throw_at(state: &mut GameState, item: Entity, at: (i32, i32)) {
        state.run(
            Throw {
                actor: state.player,
                item,
                at,
            }
            .into(),
        );
    }

    fn health(state: &GameState, entity: Entity) -> i32 {
        state.part::<Health>(entity).unwrap().current
    }

    fn position(state: &GameState, entity: Entity) -> Option<(i32, i32)> {
        let at = state.part::<Position>(entity)?;
        Some((at.x, at.y))
    }

    #[test]
    fn a_shot_into_an_opening_hits_for_sure_pays_and_spends_it() {
        let mut state = bare_state();
        let first = knife(&mut state);
        let second = knife(&mut state);
        let target = goblin(&mut state, 4);
        crate::testkit::open(&mut state, target);
        throw_at(&mut state, first, (4, 1));
        let pct = i32::try_from(crate::testkit::OPEN_PCT).unwrap();
        assert_eq!(health(&state, target), 10 - 3 * (100 + pct) / 100);
        assert!(!crate::effect::is_open(state.reads(), target, state.now));

        // The next action finds it spent: no bonus.
        let before = health(&state, target);
        let player = state.player;
        sure_hits(&mut state, player);
        throw_at(&mut state, second, (4, 1));
        assert_eq!(health(&state, target), before - 3);
    }

    #[test]
    fn a_thrown_knife_hits_the_first_creature_and_lands_there() {
        let mut state = bare_state();
        let player = state.player;
        sure_hits(&mut state, player);
        let knife = knife(&mut state);
        let near = goblin(&mut state, 4);
        let far = goblin(&mut state, 6);
        throw_at(&mut state, knife, (6, 1));
        assert_eq!((health(&state, near), health(&state, far)), (7, 10));
        assert_eq!(position(&state, knife), Some((4, 1)));
        assert!(holding::carried(state.reads(), state.player).is_empty());
        assert!(state.entity(knife).is_some_and(|it| it.has::<Found>()));
        let log: Vec<_> = state.log.recent(2).cloned().collect();
        assert_eq!(log[1], "You throw the throwing knife at the goblin.");
        assert_eq!(
            crate::testkit::last_mark(&state).source,
            Some(crate::state::Source::Ranged)
        );
    }

    /// A flask in the player's pack: a blunt 1 on a creature, then fire 3 to
    /// all within 1 of where it breaks.
    fn flask(state: &mut GameState) -> Entity {
        use crate::entity::{Area, Hits, Shape, Shatters, SpellDamage};
        thing("flask")
            .item()
            .throwable(5, (1, 1), Stat::Agility, &[DamageTypeId::BLUNT])
            .with(Shatters)
            .with(SpellDamage {
                min: 3,
                max: 3,
                types: crate::entity::DamageTypes::of(&[DamageTypeId::FIRE]),
            })
            .with(Area {
                shape: Shape::Burst { radius: 1 },
                hits: Hits::All,
                falloff: 0,
            })
            .carried_by(state.player)
            .make(state)
    }

    #[test]
    fn a_missile_thrown_through_smoke_lands_beyond_it() {
        let mut state = bare_state();
        thing("smoke")
            .with(crate::entity::Obscures)
            .with(crate::entity::Lasts {
                start: crate::time::Tick(0),
                duration: 10_000,
            })
            .at(3, 1)
            .make(&mut state);
        let knife = thing("knife")
            .item()
            .throwable(5, (1, 1), Stat::Agility, &[DamageTypeId::BLUNT])
            .carried_by(state.player)
            .make(&mut state);
        throw_at(&mut state, knife, (5, 1));
        assert_eq!(
            state.part::<Position>(knife).map(|pos| *pos),
            Some(Position { x: 5, y: 1 })
        );
    }

    #[test]
    fn a_flask_breaks_on_a_creature_and_burns_its_neighbours() {
        let mut state = bare_state();
        let player = state.player;
        sure_hits(&mut state, player);
        let flask = flask(&mut state);
        let hit = goblin(&mut state, 4);
        let beside = goblin(&mut state, 5);
        let far = goblin(&mut state, 9);
        throw_at(&mut state, flask, (4, 1));
        assert_eq!(
            (
                health(&state, hit),
                health(&state, beside),
                health(&state, far)
            ),
            (10 - 1 - 3, 10 - 3, 10)
        );
        assert!(
            state.part::<Position>(flask).is_none(),
            "the flask is gone, not resting"
        );
        assert!(!holding::carried(state.reads(), player).contains(&flask));
    }

    #[test]
    fn a_flask_at_an_empty_tile_bursts_there() {
        let mut state = bare_state();
        let flask = flask(&mut state);
        let near = goblin(&mut state, 5);
        let far = goblin(&mut state, 8);
        throw_at(&mut state, flask, (4, 1));
        assert_eq!((health(&state, near), health(&state, far)), (7, 10));
        assert!(state.part::<Found>(flask).is_none());
    }

    #[test]
    fn the_aim_preview_of_a_flask_marks_the_tiles_it_bursts_over() {
        use crate::aim::{Shot, aim};
        let mut state = bare_state();
        let flask = flask(&mut state);
        let first = goblin(&mut state, 4);
        let second = goblin(&mut state, 5);
        let far = goblin(&mut state, 8);
        crate::testkit::see_everything(&mut state);
        let shot = Shot::Throw(crate::ItemRef::of(state.reads(), flask).unwrap());
        let preview = aim(&state, shot, (4, 1)).unwrap();
        assert_eq!(preview.flight.landing, (4, 1));
        assert_eq!(preview.ground.caught, 2);
        let tiles = crate::area::tiles(
            &state.map,
            crate::entity::Shape::Burst { radius: 1 },
            (4, 1),
            (4, 1),
            0,
        );
        assert_eq!(preview.ground.area, tiles);
        let before = [first, second, far].map(|goblin| health(&state, goblin));
        throw_at(&mut state, flask, (4, 1));
        let hurt = [first, second, far].map(|goblin| health(&state, goblin) < before[0]);
        assert_eq!(hurt, [true, true, false]);
    }

    #[test]
    fn throwing_a_flask_trains_thrown() {
        let mut state = bare_state();
        let player = state.player;
        state.give(player, crate::entity::Learner);
        sure_hits(&mut state, player);
        let flask = flask(&mut state);
        let dummy = thing("dummy")
            .health(1000)
            .hostile()
            .at(3, 1)
            .make(&mut state);
        crate::testkit::see_everything(&mut state);
        throw_at(&mut state, flask, (3, 1));
        assert!(dummy_hurt(&state, dummy));
        let thrown = state.blueprints.skills().id("Thrown").unwrap();
        assert!(crate::skill::xp(state.reads(), player, thrown) > 0);
    }

    fn dummy_hurt(state: &GameState, dummy: Entity) -> bool {
        health(state, dummy) < 1000
    }

    #[test]
    fn a_launch_leaves_a_trail_for_the_frontend_once() {
        let mut state = bare_state();
        let knife = knife(&mut state);
        state.give(
            knife,
            crate::entity::Appearance {
                glyph: '\\',
                fg: Rgb(1, 2, 3),
                bg: Rgb(0, 0, 0),
                sprite: None,
            },
        );
        let look = FlightLook {
            halo: 10,
            wake: 2,
            wake_glyph: Some('.'),
            shine: 50,
        };
        state.give(knife, look.clone());
        throw_at(&mut state, knife, (4, 1));
        let flights: Vec<Fx> = take_fx(&mut state)
            .into_iter()
            .filter(|fx| matches!(fx, Fx::Flight(_)))
            .collect();
        assert_eq!(
            flights,
            [Fx::Flight(Trail {
                glyph: '\\',
                fg: Rgb(1, 2, 3),
                path: vec![(2, 1), (3, 1), (4, 1)],
                look,
            })]
        );
        assert!(take_fx(&mut state).is_empty());
    }

    #[test]
    fn a_missile_that_goes_nowhere_leaves_no_trail() {
        let mut state = bare_state();
        let knife = knife(&mut state);
        state.map.set(2, 1, Tile::Wall);
        throw_at(&mut state, knife, (5, 1));
        assert!(
            !take_fx(&mut state)
                .iter()
                .any(|fx| matches!(fx, Fx::Flight(_)))
        );
    }

    #[test]
    fn a_throw_at_an_empty_tile_lands_there_and_hurts_nobody() {
        let mut state = bare_state();
        let knife = knife(&mut state);
        let bystander = goblin(&mut state, 9);
        throw_at(&mut state, knife, (5, 1));
        assert_eq!(position(&state, knife), Some((5, 1)));
        assert_eq!(health(&state, bystander), 10);
        assert_eq!(last_log(&state), "You throw the throwing knife.");
    }

    #[test]
    fn a_throw_into_a_wall_lands_before_it() {
        let mut state = bare_state();
        let knife = knife(&mut state);
        state.map.set(4, 1, Tile::Wall);
        throw_at(&mut state, knife, (6, 1));
        assert_eq!(position(&state, knife), Some((3, 1)));
    }

    #[test]
    fn an_equipped_item_can_be_thrown() {
        let mut state = bare_state();
        let knife = thing("throwing knife")
            .item()
            .throwable(6, (3, 3), Stat::Agility, &CUTS_AND_PIERCES)
            .equipped_on(state.player, 3)
            .make(&mut state);
        throw_at(&mut state, knife, (4, 1));
        assert!(equipment::equipped(state.reads(), state.player).is_empty());
        assert!(!state.entity(knife).is_some_and(|it| it.has::<EquippedOn>()));
        assert_eq!(position(&state, knife), Some((4, 1)));
    }

    #[test]
    fn armor_resists_the_weakest_kind_of_a_thrown_blow() {
        let target = |slashing, piercing| {
            let mut state = bare_state();
            let player = state.player;
            sure_hits(&mut state, player);
            let knife = knife(&mut state);
            let goblin = goblin(&mut state, 4);
            thing("mail")
                .with(
                    Armor::only(DamageTypeId::SLASHING, slashing)
                        .with(DamageTypeId::PIERCING, piercing),
                )
                .attached_to(goblin)
                .make(&mut state);
            throw_at(&mut state, knife, (4, 1));
            10 - health(&state, goblin)
        };
        // Both kinds armored: the lesser counts. One kind open: it all gets in.
        assert_eq!((target(2, 2), target(2, 1), target(2, 0)), (1, 2, 3));
    }

    #[test]
    fn a_thrown_blow_never_triggers_the_throwers_on_hit_parts() {
        let mut state = bare_state();
        let knife = knife(&mut state);
        let target = goblin(&mut state, 4);
        let bleed = OnHit(vec![OnHitEntry {
            effect: state.blueprints.id("Bleeding").unwrap(),
            chance_bp: 10_000,
            on_graze: false,
        }]);
        state.give(state.player, bleed);
        throw_at(&mut state, knife, (4, 1));
        assert!(holding::attached(state.reads(), target).is_empty());
    }

    #[test]
    fn the_player_cannot_throw_what_is_not_throwable_and_loses_no_time() {
        let mut state = bare_state();
        let rock = thing("lump")
            .item()
            .carried_by(state.player)
            .make(&mut state);
        let item = ItemRef::of(state.reads(), rock).unwrap();
        let before = state.now;
        take_turn(&mut state, PlayerAction::Throw { item, at: (3, 1) });
        assert_eq!(last_log(&state), "You can't throw that.");
        assert_eq!(state.now, before);
        assert_eq!(holding::carried(state.reads(), state.player), [rock]);
    }

    #[test]
    fn throwing_takes_a_turn_and_is_refused_out_of_range_or_out_of_sight() {
        let mut state = bare_state();
        let knife = knife(&mut state);
        let item = ItemRef::of(state.reads(), knife).unwrap();
        let before = state.now;
        take_turn(&mut state, PlayerAction::Throw { item, at: (10, 1) });
        assert_eq!(last_log(&state), "That is out of range.");
        take_turn(&mut state, PlayerAction::Throw { item, at: (1, 1) });
        assert_eq!(last_log(&state), "You can't aim at yourself.");
        assert_eq!(state.now, before);

        take_turn(&mut state, PlayerAction::Throw { item, at: (4, 1) });
        assert!(state.now > before);
        assert_eq!(position(&state, knife), Some((4, 1)));
    }

    #[test]
    fn a_throw_is_deterministic_per_seed() {
        let run = |seed| {
            let mut state = crate::state::tests::bare_state_seeded(seed);
            let item = thing("knife")
                .item()
                .throwable(6, (1, 9), Stat::Agility, &CUTS_AND_PIERCES)
                .carried_by(state.player)
                .make(&mut state);
            let target = goblin(&mut state, 4);
            throw_at(&mut state, item, (4, 1));
            health(&state, target)
        };
        assert_eq!(run(7), run(7));
        assert!((1..30).map(run).any(|health| health != run(7)));
    }
    fn bow(state: &mut GameState) -> Entity {
        thing("bow")
            .item()
            .launcher(8, AmmoKind::Arrow, Stat::Agility)
            .equipped_on(state.player, 3)
            .make(state)
    }

    fn quiver(state: &mut GameState) -> Entity {
        thing("quiver")
            .item()
            .quiver(AmmoKind::Arrow, 10)
            .equipped_on(state.player, 2)
            .make(state)
    }

    /// An arrow that always rolls `damage` and breaks with chance `break_bp`.
    fn arrow(damage: i32, break_bp: u32) -> crate::spawn::Spawn {
        thing("arrow").item().ammo(AmmoKind::Arrow).projectile(
            damage,
            damage,
            &[DamageTypeId::PIERCING],
            break_bp,
        )
    }

    fn stocked_quiver(state: &mut GameState, arrows: usize) -> (Entity, Vec<Entity>) {
        let quiver = quiver(state);
        let loaded = (0..arrows)
            .map(|_| {
                let arrow = arrow(2, 0).make(state);
                state.stow(quiver, arrow);
                arrow
            })
            .collect();
        (quiver, loaded)
    }

    fn fire_at(state: &mut GameState, at: (i32, i32)) {
        state.run(
            Fire {
                actor: state.player,
                at,
            }
            .into(),
        );
    }

    #[test]
    fn firing_uses_the_quiver_and_the_arrow_lands_where_it_hit() {
        let mut state = bare_state();
        let player = state.player;
        sure_hits(&mut state, player);
        bow(&mut state);
        let (quiver, arrows) = stocked_quiver(&mut state, 2);
        let target = goblin(&mut state, 4);
        fire_at(&mut state, (4, 1));
        assert_eq!(health(&state, target), 8);
        assert_eq!(position(&state, arrows[0]), Some((4, 1)));
        assert_eq!(holding::carried(state.reads(), quiver), [arrows[1]]);
        let log: Vec<_> = state.log.recent(2).cloned().collect();
        assert_eq!(log[1], "You shoot the arrow at the goblin.");
        assert_eq!(
            crate::testkit::last_mark(&state).source,
            Some(crate::state::Source::Ranged)
        );
    }

    #[test]
    fn a_nocked_arrow_overrides_the_quiver_and_is_used_first() {
        let mut state = bare_state();
        let player = state.player;
        sure_hits(&mut state, player);
        let bow = bow(&mut state);
        let (quiver, arrows) = stocked_quiver(&mut state, 2);
        let special = arrow(5, 0).carried_by(state.player).make(&mut state);
        state.run(Command::from(crate::verbs::Nock {
            actor: state.player,
            arrow: special,
        }));
        let target = goblin(&mut state, 4);

        fire_at(&mut state, (4, 1));
        assert_eq!(health(&state, target), 5);
        assert!(holding::carried(state.reads(), bow).is_empty());
        assert_eq!(holding::carried(state.reads(), quiver), arrows);

        fire_at(&mut state, (4, 1));
        assert_eq!(health(&state, target), 3);
    }

    #[test]
    fn the_shooters_stat_adds_to_the_arrows_dice() {
        let mut state = bare_state();
        let player = state.player;
        sure_hits(&mut state, player);
        bow(&mut state);
        stocked_quiver(&mut state, 1);
        state.give(
            state.player,
            crate::entity::Stats {
                strength: 16,
                agility: 20,
                ..crate::entity::Stats::AVERAGE
            },
        );
        let target = goblin(&mut state, 4);
        fire_at(&mut state, (4, 1));
        assert_eq!(health(&state, target), 6, "2 + 2 Agility");
    }

    #[test]
    fn an_arrow_that_hits_may_break_and_one_that_misses_never_does() {
        let mut state = bare_state();
        let player = state.player;
        sure_hits(&mut state, player);
        bow(&mut state);
        let quiver = quiver(&mut state);
        let doomed = arrow(2, 10_000).make(&mut state);
        let spared = arrow(2, 10_000).make(&mut state);
        state.stow(quiver, doomed);
        state.stow(quiver, spared);
        let target = goblin(&mut state, 4);

        fire_at(&mut state, (4, 1));
        assert!(state.entity(doomed).is_none());
        assert_eq!(health(&state, target), 8, "a breaking arrow still hurts");
        assert!(state.log.recent(3).any(|line| line == "The arrow breaks."));

        fire_at(&mut state, (1, 5));
        assert_eq!(position(&state, spared), Some((1, 5)));
    }

    #[test]
    fn arrows_are_resisted_by_piercing_armor() {
        let mut state = bare_state();
        let player = state.player;
        sure_hits(&mut state, player);
        bow(&mut state);
        stocked_quiver(&mut state, 1);
        let target = goblin(&mut state, 4);
        thing("plate")
            .with(Armor::only(DamageTypeId::PIERCING, 1))
            .attached_to(target)
            .make(&mut state);
        fire_at(&mut state, (4, 1));
        assert_eq!(health(&state, target), 9);
    }

    #[test]
    fn firing_is_refused_without_a_bow_or_arrows_and_costs_no_time() {
        let mut state = bare_state();
        let before = state.now;
        take_turn(&mut state, PlayerAction::Fire { at: (4, 1) });
        assert_eq!(last_log(&state), "You have nothing to fire.");

        bow(&mut state);
        take_turn(&mut state, PlayerAction::Fire { at: (4, 1) });
        assert_eq!(last_log(&state), "You have no arrows.");

        stocked_quiver(&mut state, 1);
        take_turn(&mut state, PlayerAction::Fire { at: (20, 1) });
        assert_eq!(last_log(&state), "That is out of range.");
        assert_eq!(state.now, before);

        take_turn(&mut state, PlayerAction::Fire { at: (4, 1) });
        assert!(state.now > before);
    }

    #[test]
    fn nocking_costs_a_turn_even_with_a_full_quiver() {
        let mut state = bare_state();
        bow(&mut state);
        stocked_quiver(&mut state, 3);
        let special = arrow(5, 0).carried_by(state.player).make(&mut state);
        let item = ItemRef::of(state.reads(), special).unwrap();
        let before = state.now;
        take_turn(&mut state, PlayerAction::Nock(item));
        assert!(state.now > before);
        assert_eq!(last_log(&state), "You nock the arrow.");
    }
    /// A bow and a quiver of arrows that roll 4, the real content (so an opening
    /// can be made), and a goblin at (4, 1).
    fn archery() -> (GameState, Entity) {
        let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::tests::bare_state_with(data);
        bow(&mut state);
        let quiver = quiver(&mut state);
        for _ in 0..3 {
            let arrow = arrow(4, 0).make(&mut state);
            state.stow(quiver, arrow);
        }
        let target = thing("goblin")
            .at(4, 1)
            .health(100)
            .hostile()
            .make(&mut state);
        crate::testkit::see_everything(&mut state);
        (state, target)
    }

    fn odds_now(state: &GameState, target: Entity) -> (u32, Vec<combat::Reason>) {
        let ready = ready_fire(state, state.player).unwrap();
        let (odds, reasons) = combat::odds_explained(state, &ready.strike, state.player, target);
        (odds.hit_bp, reasons)
    }

    fn draw_now(state: &mut GameState) {
        state.run(Command::from(crate::verbs::Draw(state.player)));
        state.now = state.now.after(1);
    }

    #[test]
    fn a_draw_then_a_loose_is_aimed_and_the_preview_agrees() {
        let (mut state, target) = archery();
        let (plain, reasons) = odds_now(&state, target);
        assert!(reasons.iter().all(|r| r.what != "aimed"));
        let dmg = |state: &GameState| ready_fire(state, state.player).unwrap().strike.range();
        let plain_damage = dmg(&state);

        draw_now(&mut state);
        assert_eq!(last_log(&state), "You draw.");
        assert!(drawn(&state, state.player));
        let (aimed, reasons) = odds_now(&state, target);
        assert!(aimed > plain, "{aimed} vs {plain}");
        assert!(
            reasons
                .iter()
                .any(|r| r.what == "aimed" && r.bp == combat::AIMED_BP)
        );
        let aimed_damage = dmg(&state);
        assert!(aimed_damage.1 > plain_damage.1, "{aimed_damage:?}");
        let preview = crate::aim::aim(&state, crate::aim::Shot::Fire, (4, 1)).unwrap();
        assert!(preview.hit.aimed);
        assert_eq!(preview.hit.chances.unwrap().hit_bp, aimed);
        assert_eq!(preview.hit.damage, aimed_damage);
    }

    #[test]
    fn a_step_loses_the_draw_a_wait_keeps_it_and_a_loose_spends_it() {
        let (mut state, target) = archery();
        draw_now(&mut state);
        state.run(Command::from(Wait {
            actor: state.player,
        }));
        state.now = state.now.after(1);
        assert!(drawn(&state, state.player), "a wait keeps it");

        state.run(Command::from(Move {
            actor: state.player,
            dir: crate::input::Dir::S,
        }));
        state.now = state.now.after(1);
        assert!(!drawn(&state, state.player), "a step loses it");

        draw_now(&mut state);
        assert!(drawn(&state, state.player));
        fire_at(&mut state, (4, 1));
        state.now = state.now.after(1);
        assert!(!drawn(&state, state.player), "the next loose is plain");
        assert!(odds_now(&state, target).1.iter().all(|r| r.what != "aimed"));
    }

    #[test]
    fn a_shot_from_a_step_ahead_is_not_aimed_and_a_snap_never_is() {
        let (mut state, _) = archery();
        draw_now(&mut state);
        let from = Some((1, 2));
        let ready = ready_fire_from(&state, state.player, from).unwrap();
        assert!(!ready.strike.aimed, "a technique's step loses the draw");
    }

    #[test]
    fn drawing_without_arrows_is_refused() {
        let mut state = bare_state();
        bow(&mut state);
        let before = state.now;
        take_turn(&mut state, PlayerAction::Draw);
        assert_eq!(last_log(&state), "You have no arrows.");
        assert!(!drawn(&state, state.player));
        assert_eq!(state.now, before);
    }

    /// Fires at the goblin once the next roll would come up `want`.
    fn fire_when(state: &mut GameState, target: Entity, want: Outcome) {
        for _ in 0..500 {
            let (odds, _) = {
                let ready = ready_fire(state, state.player).unwrap();
                combat::odds_explained(state, &ready.strike, state.player, target)
            };
            let mut ahead = state.rngs.combat.clone();
            if combat::resolve(&mut ahead, &odds) == want {
                fire_at(state, (4, 1));
                return;
            }
            let _ = state.rngs.combat.random_range(0..BASIS_POINTS);
        }
        panic!("never rolled {want:?}");
    }

    fn reeling(state: &GameState, target: Entity) -> bool {
        !crate::effect::openings(state.reads(), target, state.now).is_empty()
    }

    #[test]
    fn an_aimed_full_hit_leaves_the_target_reeling_and_a_graze_does_not() {
        let (mut state, target) = archery();
        draw_now(&mut state);
        fire_when(&mut state, target, Outcome::Graze);
        state.now = state.now.after(1);
        assert!(!reeling(&state, target), "a graze makes no opening");

        draw_now(&mut state);
        fire_when(&mut state, target, Outcome::Hit);
        assert!(reeling(&state, target), "an aimed hit does");
    }

    #[test]
    fn a_plain_hit_makes_no_opening() {
        let (mut state, target) = archery();
        fire_when(&mut state, target, Outcome::Hit);
        assert!(!reeling(&state, target));
    }
}

#[cfg(test)]
mod odds_tests {
    use super::*;
    use crate::entity::{Learner, Stat};
    use crate::input::PlayerAction;
    use crate::state::MessageLog;
    use crate::state::tests::bare_state;
    use crate::testkit::thing;
    use crate::time::take_turn;
    use crate::view::ItemRef;

    /// Throws a fresh knife at a dummy two tiles east until a throw logs
    /// `marker`; returns what that throw cost the dummy, and the knife.
    fn throw_until(state: &mut GameState, dummy: Entity, marker: &str) -> (i32, Entity) {
        for _ in 0..500 {
            let player = state.player;
            let knife = thing("knife")
                .item()
                .throwable(
                    6,
                    (2, 2),
                    Stat::Agility,
                    &[crate::entity::DamageTypeId::PIERCING],
                )
                .carried_by(player)
                .make(state);
            let before = state.part::<Health>(dummy).unwrap().current;
            state.log = MessageLog::default();
            let seq = ItemRef::of(state.reads(), knife).unwrap();
            take_turn(
                state,
                PlayerAction::Throw {
                    item: seq,
                    at: (3, 1),
                },
            );
            if state
                .log
                .recent(usize::MAX)
                .any(|line| line.contains(marker))
            {
                return (before - state.part::<Health>(dummy).unwrap().current, knife);
            }
        }
        panic!("never saw {marker:?}");
    }

    #[test]
    fn a_missile_that_misses_lands_at_its_targets_feet_and_a_graze_halves() {
        let mut state = bare_state();
        let dummy = thing("dummy")
            .health(1000)
            .hostile()
            .at(3, 1)
            .make(&mut state);
        crate::testkit::see_everything(&mut state);
        let (lost, knife) = throw_until(&mut state, dummy, "You miss the dummy.");
        assert_eq!(lost, 0);
        assert_eq!(position(&state, knife), Some((3, 1)));
        let (lost, _) = throw_until(&mut state, dummy, "You graze the dummy.");
        assert_eq!(lost, 1);
    }

    #[test]
    fn throwing_at_an_enemy_trains_thrown_and_the_kind_of_damage() {
        let mut state = bare_state();
        let player = state.player;
        state.give(player, Learner);
        let dummy = thing("dummy")
            .health(1000)
            .hostile()
            .at(3, 1)
            .make(&mut state);
        crate::testkit::see_everything(&mut state);
        throw_until(&mut state, dummy, "dummy");
        let book = state.blueprints.skills();
        for skill in ["Thrown", "Pierce"] {
            let id = book.id(skill).unwrap();
            assert!(crate::skill::xp(state.reads(), player, id) > 0, "{skill}");
        }
        let melee = book.id("Melee").unwrap();
        assert_eq!(crate::skill::xp(state.reads(), player, melee), 0);
    }
}
