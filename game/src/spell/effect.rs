use hecs::Entity;

use crate::action::{Action, ActionId, Asked, Cause, How, On, Reach, Rules, Verb};
use crate::area;
use crate::base::resolve::Resolve;
use crate::cell::Rgb;
use crate::combat::Dice;
use crate::effect;
use crate::entity::{
    Area, Blast, Delay, EffectTarget, Rider, Shape, SpellDamage, SpellRiders, Summon, Summoned,
    Timed,
};
use crate::fx::Fx;
use crate::grammar::Subject;
use crate::map::Tile;
use crate::means::{Means, MeansId};
use crate::ranged::{self, Trail};
use crate::reason::ReasonId;
use crate::spawn::Spawn;
use crate::state::{GameState, Reads};
use crate::strike::Strike;
use crate::technique::RiderDef;
use crate::verbs::Ride;

use super::caught;

/// Who a cast's or a rune's strikes come from, and how their damage falls
/// off with distance from `centre`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Caught {
    pub(super) caster: Entity,
    /// The spell; `None` for a rune's burst, which trains nothing.
    pub(super) via: Option<Entity>,
    pub(super) centre: (i32, i32),
    /// Damage taken off per tile from the centre.
    pub(super) falloff: i32,
    /// The cast or burst whose consequences the strikes are.
    pub(super) cause: ActionId,
}

/// One `Strike` at each of `targets` in turn, run now as a consequence of
/// the cast or burst: by its footprint, so it always lands (no odds rolled)
/// and only its damage is drawn. Riders follow a strike that landed, after
/// its damage and its spend, so a lance that spends an opening leaves its
/// target open again (ADR 0036); a strike a part refused carries none.
pub(super) fn strike_caught(
    state: &mut GameState,
    caught: Caught,
    dice: Dice,
    targets: &[Entity],
    riders: &[Rider],
) {
    for &target in targets {
        let away =
            ranged::position(state, target).map_or(0, |at| ranged::distance(caught.centre, at));
        // Off the bonus, before the floor at zero: the same as off the roll.
        let dice = Dice {
            bonus: dice.bonus - caught.falloff * away,
            ..dice
        };
        let strike = Strike::caught(caught.caster, target, dice, caught.via);
        if crate::strike::run(state, strike, Some(Cause::Consequence(caught.cause))).is_none() {
            continue;
        }
        for &rider in riders {
            state.commands.push_back(
                Ride {
                    actor: caught.caster,
                    target,
                    rider,
                }
                .into(),
            );
        }
    }
}

/// What `spell` does to each creature it damaged: its `SpellRiders`, with
/// effect names resolved to blueprints. Read here and nowhere else.
pub(super) fn spell_riders(state: &GameState, spell: Entity) -> Vec<Rider> {
    let Some(riders) = state.part::<SpellRiders>(spell) else {
        return Vec::new();
    };
    riders
        .0
        .iter()
        .filter_map(|rider| match rider {
            &RiderDef::Shove { tiles } => Some(Rider::Shove { tiles }),
            RiderDef::Effect(name) => state.blueprints.id(name).map(Rider::Effect),
        })
        .collect()
}

/// Fire spreading over `tiles` burns tall grass to floor
/// (docs/plans/fights.md).
pub(super) fn burn_grass(state: &mut GameState, tiles: &[(i32, i32)]) {
    let mut seen = false;
    for &(x, y) in tiles {
        if state.map.get(x, y) == Some(&Tile::Grass) {
            state.map.set(x, y, Tile::Floor);
            seen |= state.memory.visible.get(x, y) == Some(&true);
        }
    }
    if seen {
        state.log.push("The grass burns away.");
    }
}

/// Leaves a delayed spell's rune at `at`: a timed effect on `caster`
/// carrying the damage as rolled-for now, which bursts on expiry (`detonate`).
pub(super) fn lay_rune(
    state: &mut GameState,
    caster: Entity,
    at: (i32, i32),
    delay: Delay,
    strike: Dice,
    area: Area,
) {
    let blast = Blast {
        min: strike.min,
        max: strike.max,
        bonus: strike.bonus,
        types: strike.types,
        area,
    };
    let timed = Timed {
        start: state.now,
        duration: delay.ticks,
    };
    let spawn = Spawn::blueprint("Rune")
        .at(at.0, at.1)
        .with(timed)
        .with(EffectTarget(caster))
        .with(blast)
        .attached_to(caster);
    match state.spawn(spawn) {
        Ok(rune) => {
            state.log.push("A rune glows on the ground.");
            effect::schedule_expiry(state, rune);
        }
        Err(err) => {
            // Content is checked at load: a spawn of a named blueprint failing
            // here is a bug, said quietly to the player and loudly to tests.
            debug_assert!(false, "the Rune blueprint exists: {err}");
            state.log.push("The rune fails to settle.".to_string());
        }
    }
}

/// A rune's burst, from `effect::expire_effect`: its own action, the caster's,
/// with no cause (ADR 0037), since the cast that laid it is long over.
pub(crate) fn detonate(state: &mut GameState, caster: Entity, at: (i32, i32), blast: Blast) {
    let rune = true;
    crate::command::bracket_with::<_, BurstRules>(
        state,
        Burst {
            caster,
            at,
            blast,
            rune,
        },
        None,
    );
}

/// A broken tool's burst (`ranged::Land`), caused by the landing: the same
/// `Burst` a rune makes, so the two cannot differ in what they catch.
pub(crate) fn shatter(
    state: &mut GameState,
    caster: Entity,
    at: (i32, i32),
    blast: Blast,
    cause: ActionId,
) {
    let burst = Burst {
        caster,
        at,
        blast,
        rune: false,
    };
    crate::command::bracket_with::<_, BurstRules>(state, burst, Some(Cause::Consequence(cause)));
}

/// What a `Shatters` item bursts into: its own `SpellDamage` over its `Area`,
/// fixed at no bonus (a thrown flask is not a cast).
pub(crate) fn blast_of(reads: Reads<'_>, item: Entity) -> Option<Blast> {
    if !reads.part::<crate::entity::Shatters>(item).is_some() {
        return None;
    }
    let damage = *reads.part::<SpellDamage>(item)?;
    let area = *reads.part::<Area>(item)?;
    Some(Blast {
        min: damage.min,
        max: damage.max,
        bonus: 0,
        types: damage.types,
        area,
    })
}

/// The ground a blast covers when it goes off at `at` and who stands on it:
/// one answer for the burst and for the aim preview.
pub(crate) fn blast_cover(
    state: &GameState,
    caster: Entity,
    blast: &Blast,
    at: (i32, i32),
) -> (Vec<(i32, i32)>, Vec<Entity>) {
    let radius = match blast.area.shape {
        Shape::Burst { radius } | Shape::Nova { radius } => radius,
        Shape::Cone | Shape::Beam => 0,
    };
    let tiles = area::tiles(&state.map, Shape::Burst { radius }, at, at, 0);
    let caught = caught(state.reads(), caster, blast.area.hits, &tiles);
    (tiles, caught)
}

/// A rune bursting at `at` for `caster`: the same as an area cast centred on
/// the rune. A cone or beam has no direction left, so it bursts on the rune's
/// tile alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Burst {
    pub caster: Entity,
    pub at: (i32, i32),
    pub blast: Blast,
    /// A rune says so in the log; a broken tool was already told by its landing.
    pub rune: bool,
}

impl Verb for Burst {
    const NAME: &'static str = "Burst";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.caster
    }

    fn on(&self, _state: &GameState) -> On {
        On::Tile(self.at.0, self.at.1)
    }

    fn how(&self, _state: &GameState) -> How {
        How {
            means: Means::of(MeansId::SPELL),
            reach: Reach::Footprint,
            ..How::default()
        }
    }

    /// Nobody's turn: it goes off on its own.
    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) {}
}

/// `Burst`'s rules: the Consider is the verb's own, the Do is here.
pub(crate) struct BurstRules;

impl Rules<Burst> for BurstRules {
    fn on(verb: &Burst, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &Burst, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &Burst, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(_verb: &Burst, _state: &GameState) {}
    fn settle(_verb: &Burst, _state: &GameState, _ask: ()) {}
    fn unreachable(
        _verb: &Burst,
        _state: &GameState,
        _action: &Action,
        _ask: &(),
    ) -> Option<ReasonId> {
        None
    }
    fn provokes(
        _verb: &Burst,
        _state: &GameState,
        _ask: &(),
    ) -> Option<crate::opportunity::Provoked> {
        None
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "11e: Burst's strike chain still takes GameState; tracked by scripts/state-mut.tsv"
    )]
    fn act(verb: Burst, r: &mut Resolve<'_>, action: &Action, _asked: Asked<()>) {
        burst(r.state_mut(), action, verb);
    }
}

/// `Burst`'s Do: strikes everyone the blast catches, as `strike_caught` does
/// for a cast.
fn burst(state: &mut GameState, action: &Action, verb: Burst) {
    let Burst {
        caster,
        at,
        blast,
        rune,
    } = verb;
    let (tiles, caught) = blast_cover(state, caster, &blast, at);
    if rune {
        state.log.push("The rune bursts.");
    }
    if blast.types.contains(crate::entity::DamageTypeId::FIRE) && !rune {
        burn_grass(state, &tiles);
    }
    state.fx.push(Fx::Flight(Trail {
        glyph: '*',
        fg: Rgb(255, 90, 20),
        path: tiles,
        look: crate::entity::FlightLook::default(),
    }));
    let strike = Dice {
        min: blast.min,
        max: blast.max,
        bonus: blast.bonus,
        types: blast.types,
        weapon: None,
        level: 0,
        accuracy: 0,
        steady: None,
        point_blank: false,
        snap: false,
        aimed: false,
        spends: 0,
    };
    let from = Caught {
        caster,
        via: None,
        centre: at,
        falloff: blast.area.falloff,
        cause: action.id,
    };
    strike_caught(state, from, strike, &caught, &[]);
}

/// Spawns `summon`'s creatures on `tiles`, on `caster`'s side, each held by
/// a `Binding` for the summon's lifetime.
pub(super) fn call(state: &mut GameState, caster: Entity, summon: Summon, tiles: &[(i32, i32)]) {
    if tiles.is_empty() {
        state.log.push("Nothing answers: there is no room.");
    }
    for &(x, y) in tiles {
        let spawn = Spawn::id(summon.blueprint)
            .at(x, y)
            .with(Summoned { owner: caster });
        match state.spawn(spawn) {
            Ok(creature) => {
                let message = Subject::of(state.reads(), creature).sentence("appear", "");
                state.log.push(message);
                effect::bind(state, creature, summon.lifetime);
            }
            Err(err) => {
                // The summon's blueprint was resolved at load: this is a bug.
                debug_assert!(false, "a summon's blueprint is known: {err}");
                state.log.push("The summon does not come.".to_string());
            }
        }
    }
}
