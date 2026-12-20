//! Spells (ADR 0014): what makes a cast possible and what it costs lives in
//! the caster's disciplines, what it does lives in the spell. A cast is the
//! `Cast` verb (ADR 0037): a discipline claims, prices or refuses it in
//! `Consider<Cast>`, and `Pay` takes that price, so a discipline is a part
//! with a handler and `cast` never learns which resources exist.

use hecs::Entity;
use rand::RngExt;

use crate::action::{Action, Asked, How, On, Reach, Rules, Verb};
use crate::base::resolve::Resolve;
use crate::cell::Rgb;
use crate::command::{Command, DamageCause};
use crate::damage::Damage;
use crate::entity::{Appearance, DamageTypes, Name, School, Scroll, Spell, Stat};
use crate::event::Ctx;
use crate::fx::Fx;
use crate::grammar::{Subject, capitalize};
use crate::means::MeansId;
use crate::ranged::Trail;
use crate::reason::ReasonId;
use crate::side;
use crate::skill;
use crate::state::GameState;
use crate::verbs::{AddHeat, Recharge, SpendMana, UseUp};
use crate::view::CostLine;

mod effect;
mod footprint;
mod handlers;
mod ready;
mod resources;

use effect::{Caught, burn_grass, call, lay_rune, spell_riders, strike_caught};
use handlers::{FIZZLE_CERTAIN, discipline_skill};
use ready::{knows, ready_from};

#[cfg(test)]
use crate::combat::Dice;
#[cfg(test)]
use crate::entity::{
    Blast, BloodCasting, Chain, CooldownCasting, Delay, Fizzle, Focus, Health, Heat, HeatCasting,
    Hits, Mana, ManaCasting, Pool, PoolRates, Position, Recharging, Shape, SpellDamage, Stats,
    Summon, SummonLimit, Summoned, Timed,
};
#[cfg(test)]
use crate::event::Side;
#[cfg(test)]
use crate::holding;
#[cfg(test)]
use crate::map::Tile;
#[cfg(test)]
use crate::prio;
#[cfg(test)]
use crate::ranged;
#[cfg(test)]
use crate::strike::Strike;
#[cfg(test)]
use rand_pcg::Pcg64;
#[cfg(test)]
use ready::strike;
#[cfg(test)]
use std::ops::ControlFlow;

#[expect(unused_imports, reason = "kept at its crate::spell path")]
pub(crate) use effect::Burst;
pub(crate) use effect::{blast_cover, blast_of, detonate, shatter};
#[expect(unused_imports, reason = "kept at its crate::spell path")]
pub(crate) use footprint::Footprint;
pub(crate) use footprint::{Cover, caught, cover, cover_bp, footprint, is_missile, occupied};
pub(crate) use handlers::register;
pub(crate) use ready::{Ready, check_cast, check_target, inspect_cast, name, ready_cast};
pub(crate) use resources::{add_heat, pool, recharge, spend_mana};

/// `actor` casts `spell` at the tile `at` (ADR 0014): a verb (ADR 0037).
/// Its Consider is where foci change the cast, a discipline claims and prices
/// it (or refuses it) and armor adds a fizzle chance; its Do pushes `Pay`,
/// rolls the fizzle, then strikes every creature its footprint catches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cast {
    pub actor: Entity,
    pub spell: Entity,
    pub at: (i32, i32),
}

/// What `Consider<Cast>` asks, in priority order: a worn focus changes
/// `range`, `power` and `damage` first (`prio::FOCUS`); then the discipline
/// for the spell's school claims it (`way`), names the `stat` it scales with,
/// describes its price in `costs` (even when it then refuses, so a list can
/// show it) and sets the `price` `Pay` takes; a cast already claimed (a
/// scroll pays its own way, from `ask`) is left alone. Last, what could make
/// it fizzle, out of 10 000.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Casting {
    /// `None` for something that is no spell.
    pub school: Option<School>,
    pub range: i32,
    pub power: i32,
    /// Added to the damage roll.
    pub damage: i32,
    pub stat: Option<Stat>,
    pub costs: Vec<CostLine>,
    /// How the claiming discipline takes its price; `None` while unclaimed.
    pub way: Option<Way>,
    /// What `Pay` takes, as the claiming discipline priced it.
    pub price: Option<Price>,
    pub fizzle_bp: u32,
}

/// What a cast costs, set in its Consider by the discipline that claimed it,
/// and taken by `Pay`'s Do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Price {
    /// The spell recharges for this many ticks.
    Recharge(u64),
    Mana(u32),
    /// Heat banked on the caster, which may vent.
    Heat(u32),
    /// The caster's own health.
    Blood(i32),
    /// The scroll is used up.
    UseUp,
}

/// How a cast is paid for, set by the discipline that claims it. Decides
/// which discipline skill paying trains (ADR 0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    Cooldown,
    Mana,
    Heat,
    Blood,
    Scroll,
}

/// The caster's levels at paying, read from `ctx` by the handlers that need
/// them (events carry none): every 4 levels take a
/// point off that discipline's price (never below 1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Mastery {
    pub channeling: u32,
    pub bloodletting: u32,
}

/// The reason named `name`, which `reason::read` requires of every reasons
/// file (`reason::SPELL`); the bracket's own if content somehow lacks it.
fn reason(ctx: &Ctx<'_>, name: &str) -> ReasonId {
    let reasons = ctx.blueprints.reasons();
    reasons.id(name).unwrap_or_else(|| reasons.exhausted())
}

impl Verb for Cast {
    const NAME: &'static str = "Cast";
    type Ask = Casting;
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn on(&self, _state: &GameState) -> On {
        On::Tile(self.at.0, self.at.1)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.spell)]
    }

    fn how(&self, state: &GameState) -> How {
        How {
            means: crate::means::of(
                state.reads(),
                &state.blueprints,
                &[Some(self.spell)],
                MeansId::SPELL,
            ),
            reach: Reach::Footprint,
            skills: skill::cast(state.reads(), state.blueprints.skills(), self.spell),
            with: Some(self.spell),
        }
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        Some(crate::cost::CAST)
    }

    /// The spell as written. A scroll pays its own way: it is carried, so no
    /// part of it hears the caster's Consider, and a caster's discipline must
    /// never claim it.
    fn ask(&self, state: &GameState) -> Casting {
        let data = state.part::<Spell>(self.spell).map(|spell| *spell);
        let scroll = state.part::<Scroll>(self.spell).is_some();
        Casting {
            school: data.map(|data| data.school),
            range: data.map_or(0, |data| data.range),
            power: data.map_or(0, |data| data.power),
            damage: 0,
            stat: None,
            costs: if scroll {
                vec![CostLine {
                    resource: "scroll".to_string(),
                    amount: 1,
                }]
            } else {
                Vec::new()
            },
            way: scroll.then_some(Way::Scroll),
            price: scroll.then_some(Price::UseUp),
            fizzle_bp: 0,
        }
    }

    /// A cast no discipline claimed has no way to be paid for.
    fn unreachable(&self, state: &GameState, _action: &Action, ask: &Casting) -> Option<ReasonId> {
        let reasons = state.blueprints.reasons();
        (ask.way.is_none() || !knows(state.reads(), self.actor, self.spell)).then(|| {
            reasons
                .id(crate::reason::NO_WAY)
                .unwrap_or_else(|| reasons.exhausted())
        })
    }

    /// A bolt flies, so it provokes; an area, a touch or a summons does not.
    fn provokes(&self, state: &GameState, ask: &Casting) -> Option<crate::opportunity::Provoked> {
        let ready = ready_from(state, self.actor, self.spell, ask.clone());
        is_missile(&ready).then_some(crate::opportunity::Provoked::Shot)
    }
}

/// `Cast`'s rules: the Consider is the verb's own, the Do is here.
pub(crate) struct CastRules;

impl Rules<Cast> for CastRules {
    fn on(verb: &Cast, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &Cast, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &Cast, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &Cast, state: &GameState) -> Casting {
        verb.ask(state)
    }
    fn settle(_verb: &Cast, _state: &GameState, ask: Casting) -> Casting {
        ask
    }
    fn unreachable(
        verb: &Cast,
        state: &GameState,
        action: &Action,
        ask: &Casting,
    ) -> Option<ReasonId> {
        verb.unreachable(state, action, ask)
    }
    fn provokes(
        verb: &Cast,
        state: &GameState,
        ask: &Casting,
    ) -> Option<crate::opportunity::Provoked> {
        verb.provokes(state, ask)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "11e: cast's skill/lore/strike helpers still take GameState; tracked by scripts/state-mut.tsv"
    )]
    fn act(verb: Cast, r: &mut Resolve<'_>, action: &Action, asked: Asked<Casting>) {
        let ready = ready_from(r.state(), verb.actor, verb.spell, asked.ask);
        cast(r.state_mut(), action, verb, ready);
    }
}

impl From<Cast> for Command {
    fn from(verb: Cast) -> Self {
        Command::Cast(verb, None)
    }
}

/// `caster` pays for a cast what the discipline that claimed it priced in
/// `Consider<Cast>`: the cast's first consequence, its own action so a part
/// may answer it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pay {
    pub caster: Entity,
    pub spell: Entity,
    pub price: Price,
}

impl Verb for Pay {
    const NAME: &'static str = "Pay";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.caster
    }

    fn on(&self, _state: &GameState) -> On {
        On::Item(self.spell)
    }

    fn how(&self, state: &GameState) -> How {
        How {
            means: crate::means::of(
                state.reads(),
                &state.blueprints,
                &[Some(self.spell)],
                MeansId::SPELL,
            ),
            with: Some(self.spell),
            ..How::default()
        }
    }

    /// A consequence: the cast has paid its energy.
    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) {}
}

/// `Pay`'s rules: the Consider is the verb's own, the Do is here.
pub(crate) struct PayRules;

impl Rules<Pay> for PayRules {
    fn on(verb: &Pay, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &Pay, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &Pay, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(_verb: &Pay, _state: &GameState) {}
    fn settle(_verb: &Pay, _state: &GameState, _ask: ()) {}
    fn unreachable(
        _verb: &Pay,
        _state: &GameState,
        _action: &Action,
        _ask: &(),
    ) -> Option<ReasonId> {
        None
    }
    fn provokes(
        _verb: &Pay,
        _state: &GameState,
        _ask: &(),
    ) -> Option<crate::opportunity::Provoked> {
        None
    }

    fn act(verb: Pay, r: &mut Resolve<'_>, _action: &Action, _asked: Asked<()>) {
        let Pay {
            caster,
            spell,
            price,
        } = verb;
        let command = match price {
            Price::Recharge(duration) => Command::from(Recharge { spell, duration }),
            Price::Mana(amount) => SpendMana { caster, amount }.into(),
            Price::Heat(amount) => AddHeat { caster, amount }.into(),
            Price::Blood(amount) => Damage {
                target: caster,
                amount,
                cause: DamageCause::Spell {
                    caster,
                    types: DamageTypes::default(),
                },
            }
            .into(),
            Price::UseUp => UseUp {
                holder: caster,
                item: spell,
            }
            .into(),
        };
        r.push(command);
    }
}

impl From<Pay> for Command {
    fn from(verb: Pay) -> Self {
        Command::Pay(verb, None)
    }
}

/// `cast`'s Do: works out the footprint, pushes `Pay`, then strikes every
/// creature caught (`strike_caught`). Each strike takes one combat-stream
/// roll, in `SpawnSeq` order, less the area's falloff for its distance from
/// the centre; a bolt that hits nothing draws nothing.
fn cast(state: &mut GameState, action: &Action, verb: Cast, ready: Ready) {
    let Cast { actor, spell, at } = verb;
    let mut rng = state.rngs.spell.clone();
    let footprint = footprint(state, actor, &ready, at, &mut rng);
    state.rngs.spell = rng;
    let Some(footprint) = footprint else {
        return;
    };
    if let Some(price) = ready.price {
        state.commands.push_back(
            Pay {
                caster: actor,
                spell,
                price,
            }
            .into(),
        );
    }

    let name = state
        .part::<Name>(spell)
        .map_or_else(|| "spell".to_string(), |name| name.0.clone());
    // One spell-stream draw, and only when there is a chance at all, so
    // casters who never fizzle leave the stream untouched.
    if ready.fizzle_bp > 0 && state.rngs.spell.random_range(0..FIZZLE_CERTAIN) < ready.fizzle_bp {
        let caster = Subject::of(state.reads(), actor);
        state.log.push(format!(
            "{} {name} fizzles.",
            capitalize(&caster.possessive())
        ));
        return;
    }

    // A bolt across a boulder beside its victim may be stopped: a casting
    // chance like the fizzle, rolled only when covered.
    let stop = cover_bp(state, actor, &ready, &footprint);
    if stop > 0 && state.rngs.spell.random_range(0..FIZZLE_CERTAIN) < stop {
        let spell_says = Subject::of(state.reads(), spell).sentence("strike", "the boulder");
        state.log.push(spell_says);
        return;
    }

    // The flight, then the area spreading from its centre; a delayed spell
    // only flies now.
    let (glyph, fg) = state
        .part::<Appearance>(spell)
        .map_or(('*', Rgb(255, 140, 40)), |look| (look.glyph, look.fg));
    let look = state
        .part::<crate::entity::FlightLook>(spell)
        .map(|look| (*look).clone())
        .unwrap_or_default();
    let spreads = if ready.delay.is_some() {
        Vec::new()
    } else {
        footprint.area.clone()
    };
    for path in [&footprint.path, &spreads, &footprint.placed] {
        if !path.is_empty() {
            state.fx.push(Fx::Flight(Trail {
                glyph,
                fg,
                path: path.clone(),
                look: look.clone(),
            }));
        }
    }

    let aimed = match (ready.area, footprint.caught.first()) {
        (None, Some(&target)) => format!(" at {}", Subject::of(state.reads(), target).noun()),
        _ => String::new(),
    };
    let message = Subject::of(state.reads(), actor).sentence("cast", &format!("{name}{aimed}"));
    state.log.push(message);
    crate::lore::first_cast(state, actor, spell);

    if let (Some(delay), Some(strike), Some(area)) = (ready.delay, ready.strike, ready.area) {
        lay_rune(state, actor, footprint.landing, delay, strike, area);
        return;
    }
    if let Some(strike) = ready.strike {
        let falloff = ready.area.map_or(0, |area| area.falloff);
        let riders = spell_riders(state, spell);
        let caught = Caught {
            caster: actor,
            via: Some(spell),
            centre: footprint.centre,
            falloff,
            cause: action.id,
        };
        strike_caught(state, caught, strike, &footprint.caught, &riders);
    }
    if let Some(strike) = ready.strike
        && strike.types.contains(crate::entity::DamageTypeId::FIRE)
    {
        burn_grass(state, &footprint.area);
    }
    if let Some(summon) = ready.summon {
        call(state, actor, summon, &footprint.placed);
    }
    // A cast teaches when it catches an enemy, named by the first one.
    let enemy = footprint
        .caught
        .iter()
        .copied()
        .find(|&target| side::enemies(state.reads(), actor, target));
    if let Some(enemy) = enemy {
        // Paying for a cast that counted trains the discipline too.
        let mut trained = ready.skills.clone();
        trained.extend(
            ready
                .way
                .and_then(|way| discipline_skill(&state.blueprints, way)),
        );
        trained.sort();
        skill::train(state, actor, &trained, enemy, skill::BASE_XP);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod paying_tests;

#[cfg(test)]
mod complex_tests;
