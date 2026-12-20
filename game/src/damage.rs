//! The `Damage` verb: what a blow, a shot, a spell, an effect or a fall does to
//! a creature's health (ADR 0037). Its Consider is where parts shape the damage
//! (armor), its Do subtracts health through `health::take` (which queues `Die` at
//! 0), and its Done is where
//! parts answer what was dealt (on-hit effects).

use hecs::Entity;

use crate::action::{Action, Asked, How, On, Rules, Verb};
use crate::base::resolve::{Mutate, Resolve};
use crate::command::{Command, DamageCause};
use crate::entity::{Armor, DamageTypes, Health, Ripples};
use crate::fx::{self, Fx};
use crate::grammar::{Subject, capitalize};
use crate::reason::ReasonId;
use crate::state::{GameState, Source};

/// `amount` of `cause` at `target`. Its own module, not `verbs.rs`, because it
/// asks and reports (the `Taken` and the damage dealt) and has handlers on both
/// its Consider and its Done (`combat::register`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Damage {
    pub target: Entity,
    pub amount: i32,
    pub cause: DamageCause,
}

/// What `Consider<Damage>` asks: the amount, leaned by the phase first
/// (docs/plans/phases.md), and the resistance parts add, which `dealt` sums
/// against this blow's kinds. The one place that sum is made, so a real hit and
/// a preview agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Taken {
    pub amount: i32,
    pub armor: Armor,
    pub types: DamageTypes,
}

impl Taken {
    /// What gets through: `amount` less the gathered armor against this blow's
    /// kinds, never negative.
    pub fn dealt(&self) -> i32 {
        (self.amount - self.armor.against(self.types)).max(0)
    }
}

impl Verb for Damage {
    const NAME: &'static str = "Damage";
    type Ask = Taken;
    /// The damage dealt, after armor.
    type Result = i32;

    /// Whoever did it. A fall has none, so the victim: it is its own.
    fn actor(&self) -> Entity {
        match self.cause {
            DamageCause::Melee { attacker, .. } | DamageCause::Ranged { attacker, .. } => attacker,
            DamageCause::Spell { caster, .. } => caster,
            DamageCause::Effect { effect } => effect,
            DamageCause::Fall => self.target,
        }
    }

    fn on(&self, _state: &GameState) -> On {
        On::Creature(self.target)
    }

    /// Only the victim: a blow lands whether or not its giver still lives, and
    /// an effect's own entity may be gone.
    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.target), None]
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, state: &GameState) -> Taken {
        let types = self.cause.types();
        Taken {
            amount: crate::phase::leaned(state, self.amount, types),
            armor: Armor::default(),
            types,
        }
    }
}

/// `Damage`'s rules: everything but the Do is the verb's own.
pub(crate) struct DamageRules;

impl Rules<Damage> for DamageRules {
    fn on(verb: &Damage, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &Damage, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &Damage, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &Damage, state: &GameState) -> Taken {
        verb.ask(state)
    }
    fn settle(_verb: &Damage, _state: &GameState, ask: Taken) -> Taken {
        ask
    }
    fn unreachable(
        _verb: &Damage,
        _state: &GameState,
        _action: &Action,
        _ask: &Taken,
    ) -> Option<ReasonId> {
        None
    }
    fn provokes(
        _verb: &Damage,
        _state: &GameState,
        _ask: &Taken,
    ) -> Option<crate::opportunity::Provoked> {
        None
    }

    // `fx`, `sleep` and `telling` are other pieces': they take the state until those convert.
    fn act(verb: Damage, r: &mut Resolve<'_>, _: &Action, asked: Asked<Taken>) -> i32 {
        let Damage { target, cause, .. } = verb;
        if !r
            .reads()
            .entity(target)
            .is_some_and(|it| it.has::<Health>())
        {
            return 0;
        }

        // The wake is queued like any other consequence; `sleep` still owns its applier.
        if r.reads()
            .entity(target)
            .is_some_and(|it| it.has::<crate::entity::Dozing>())
        {
            r.push(
                crate::verbs::Wake {
                    actor: target,
                    harmed: true,
                }
                .into(),
            );
        }
        // What the blow carries once the phase has leaned it: "blocked" is
        // measured from here.
        let amount = asked.ask.amount;
        let dealt = asked.ask.dealt();
        let victim = Subject::of(r.reads(), target);
        // A melee blow's contact, once armor has said how much got through.
        if let DamageCause::Melee {
            attacker,
            graze,
            opened,
            ..
        } = cause
            && let Some(health) = r.reads().part::<Health>(target).map(|health| *health)
        {
            fx::strike_resolve(r, attacker, target, fx::weigh(dealt, health, graze, opened));
        }
        // Anything aimed at it counts, not a bleed or a fall. The effect
        // carries its tile, so a killing blow still ripples.
        let hit = match cause {
            DamageCause::Melee { graze, opened, .. } => Some((graze, opened)),
            DamageCause::Ranged { .. } | DamageCause::Spell { .. } => Some((false, false)),
            DamageCause::Effect { .. } | DamageCause::Fall => None,
        };
        if let Some((graze, opened)) = hit
            && r.reads()
                .entity(target)
                .is_some_and(|it| it.has::<Ripples>())
            && let Some(health) = r.reads().part::<Health>(target).map(|health| *health)
        {
            let weight = fx::weigh(dealt, health, graze, opened);
            fx::at_resolve(r, target, |at| Fx::Ripple { at, weight });
        }
        if dealt == 0 {
            if amount > 0 {
                fx::at_resolve(r, target, |at| Fx::Outcome {
                    at,
                    kind: fx::Outcome::Absorbed,
                });
            }
            r.beside().log.push(if amount > 0 {
                capitalize(&format!("{} armor absorbs the blow.", victim.possessive()))
            } else {
                victim.sentence("be", "unharmed")
            });
            return 0;
        }

        // Checked above; handlers cannot remove components. At 0, `take` queues
        // `Die` before anything the hit triggers, so a kill shot's on-hit
        // effects on the victim fizzle: `Done<Damage>` fires after this Do.
        let _ = crate::health::take(r, target, dealt);
        let blocked = amount - dealt;
        let to_player = target == r.state().player;
        if to_player {
            let bled = matches!(cause, DamageCause::Effect { effect }
                if r.reads().entity(effect).is_some_and(|it| it.has::<crate::entity::Bleeding>()));
            let hurt = (
                hurt_by(r.state(), cause),
                dealt,
                matches!(cause, DamageCause::Fall),
                bled,
            );
            *r.beside().last_hurt = Some(hurt);
        }
        crate::telling::ledger::damage_resolve(r, target, dealt, cause);
        fx::at_resolve(r, target, |at| Fx::Damage {
            at,
            amount: dealt,
            blocked,
            to_player,
        });
        let line = harm_line(r.state(), &victim, cause, dealt, blocked);
        r.beside().log.push_sourced(line, harm_source(cause));

        crate::health::hurt(r, target, cause, dealt);
        dealt
    }
}

impl From<Damage> for Command {
    fn from(verb: Damage) -> Self {
        Command::Damage(verb, None)
    }
}

/// The log's line for `dealt` harm to `victim`, naming its source
/// (docs/plans/log-reading.md): "The goblin's knife cuts you for 1.", "You
/// bleed for 1."; a source with nothing to name keeps "You take 1 damage.".
fn harm_line(
    state: &GameState,
    victim: &Subject,
    cause: DamageCause,
    dealt: i32,
    blocked: i32,
) -> String {
    let table = state.blueprints.damage_types();
    let by = |who: Entity, what: String, types: DamageTypes| {
        let verb = types.iter().next().map_or("hurts", |kind| table.verb(kind));
        let owner = Subject::of(state.reads(), who).possessive();
        (format!("{owner} {what} {verb} {}", victim.noun()), dealt)
    };
    let named = match cause {
        DamageCause::Melee {
            attacker, types, ..
        } => Some(by(attacker, wielded_name(state, attacker), types)),
        DamageCause::Ranged { attacker, types } => Some(by(attacker, "shot".to_string(), types)),
        DamageCause::Spell { caster, types } => Some(by(caster, "spell".to_string(), types)),
        DamageCause::Effect { effect } => state.part::<crate::entity::Verb>(effect).map(|verb| {
            (
                format!("{} {}", victim.noun(), victim.verb(&verb.word)),
                dealt,
            )
        }),
        DamageCause::Fall => None,
    };
    let blocked = if blocked > 0 {
        format!(" ({blocked} blocked)")
    } else {
        String::new()
    };
    match named {
        Some((lead, dealt)) => capitalize(&format!("{lead} for {dealt}{blocked}.")),
        None => victim.sentence("take", &format!("{dealt} damage{blocked}")),
    }
}

/// How `cause` reads in the gutter: a fall, or harm with no one behind it, is
/// the ground's.
fn harm_source(cause: DamageCause) -> Source {
    match cause {
        DamageCause::Melee { .. } => Source::Melee,
        DamageCause::Ranged { .. } => Source::Ranged,
        DamageCause::Spell { .. } => Source::Spell,
        DamageCause::Effect { .. } => Source::Lasting,
        DamageCause::Fall => Source::Ground,
    }
}

/// What the attacker's blow is called: the name of what it wields, else "blow".
fn wielded_name(state: &GameState, attacker: Entity) -> String {
    crate::equipment::equipped(state.reads(), attacker)
        .into_iter()
        .find(|&(item, _)| {
            state
                .entity(item)
                .is_some_and(|it| it.has::<crate::entity::Weapon>())
        })
        .and_then(|(item, _)| state.part::<crate::entity::Name>(item))
        .map_or_else(|| "blow".to_string(), |name| name.0.clone())
}

/// What `cause` reads as in a death's chain: "the goblin's blow".
fn hurt_by(state: &GameState, cause: DamageCause) -> String {
    let of = |who: Entity, what: &str| {
        format!("{} {what}", Subject::of(state.reads(), who).possessive())
    };
    match cause {
        DamageCause::Melee { attacker, .. } => of(attacker, "blow"),
        DamageCause::Ranged { attacker, .. } => of(attacker, "shot"),
        DamageCause::Spell { caster, .. } => of(caster, "spell"),
        DamageCause::Effect { effect } => state
            .part::<crate::entity::Name>(effect)
            .map_or_else(|| "something".to_string(), |name| name.0.clone()),
        DamageCause::Fall => "the fall into the chasm".to_string(),
    }
}

/// `Damage` previewed: what would get through, with nothing drawn or changed.
/// Tests use it (through `combat::preview_damage`); no frontend previews damage yet.
#[cfg(test)]
pub(crate) fn preview_dealt(state: &GameState, damage: Damage) -> i32 {
    crate::action::preview(state, damage).ask.dealt()
}
