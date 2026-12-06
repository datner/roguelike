//! The `Damage` verb: what a blow, a shot, a spell, an effect or a fall does to
//! a creature's health (ADR 0037). Its Consider is where parts shape the damage
//! (armor), its Do subtracts health and pushes `Die`, and its Done is where
//! parts answer what was dealt (on-hit effects).

use hecs::Entity;

use crate::action::{Action, Asked, On, Verb};
use crate::command::{Command, DamageCause};
use crate::entity::{Armor, DamageTypes, Health, Ripples};
use crate::fx::{self, Fx};
use crate::grammar::{Subject, capitalize};
use crate::state::GameState;
use crate::verbs::Die;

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

    fn act(self, state: &mut GameState, _: &Action, asked: Asked<Taken>) -> i32 {
        let Damage { target, cause, .. } = self;
        if !state.world.satisfies::<&Health>(target) {
            return 0;
        }

        crate::sleep::harmed(state, target);
        // What the blow carries once the phase has leaned it: "blocked" is
        // measured from here.
        let amount = asked.ask.amount;
        let dealt = asked.ask.dealt();
        let victim = Subject::of(&state.world, target);
        // A melee blow's contact, once armor has said how much got through.
        if let DamageCause::Melee {
            attacker,
            graze,
            opened,
            ..
        } = cause
            && let Ok(health) = state.world.get::<&Health>(target).map(|health| *health)
        {
            fx::strike(
                state,
                attacker,
                target,
                fx::weigh(dealt, health, graze, opened),
            );
        }
        // Anything aimed at it counts, not a bleed or a fall. The effect
        // carries its tile, so a killing blow still ripples.
        let hit = match cause {
            DamageCause::Melee { graze, opened, .. } => Some((graze, opened)),
            DamageCause::Ranged { .. } | DamageCause::Spell { .. } => Some((false, false)),
            DamageCause::Effect { .. } | DamageCause::Fall => None,
        };
        if let Some((graze, opened)) = hit
            && state.world.satisfies::<&Ripples>(target)
            && let Ok(health) = state.world.get::<&Health>(target).map(|health| *health)
        {
            let weight = fx::weigh(dealt, health, graze, opened);
            fx::at(state, target, |at| Fx::Ripple { at, weight });
        }
        if dealt == 0 {
            if amount > 0 {
                fx::at(state, target, |at| Fx::Outcome {
                    at,
                    kind: fx::Outcome::Absorbed,
                });
            }
            state.log.push(if amount > 0 {
                capitalize(&format!("{} armor absorbs the blow.", victim.possessive()))
            } else {
                victim.sentence("be", "unharmed")
            });
            return 0;
        }

        let remaining = {
            let mut health = state
                .world
                .get::<&mut Health>(target)
                .expect("checked above; handlers cannot remove components");
            health.current -= dealt;
            health.current
        };
        let blocked = amount - dealt;
        let to_player = target == state.player;
        if to_player {
            let bled = matches!(cause, DamageCause::Effect { effect }
                if state.world.satisfies::<&crate::entity::Bleeding>(effect));
            state.last_hurt = Some((
                hurt_by(state, cause),
                dealt,
                matches!(cause, DamageCause::Fall),
                bled,
            ));
        }
        crate::telling::ledger::damage(state, target, dealt, cause);
        fx::at(state, target, |at| Fx::Damage {
            at,
            amount: dealt,
            blocked,
            to_player,
        });
        state.log.push(if blocked > 0 {
            victim.sentence("take", &format!("{dealt} damage ({blocked} blocked)"))
        } else {
            victim.sentence("take", &format!("{dealt} damage"))
        });

        crate::health::hurt(state, target, cause, dealt);
        // Death is queued before anything the hit triggers, so a kill shot's
        // on-hit effects on the victim fizzle instead of being announced
        // first: `Done<Damage>` fires after this Do.
        if remaining <= 0 {
            state.commands.push_back(Die { entity: target }.into());
        }
        dealt
    }
}

impl From<Damage> for Command {
    fn from(verb: Damage) -> Self {
        Command::Damage(verb, None)
    }
}

/// What `cause` reads as in a death's chain: "the goblin's blow".
fn hurt_by(state: &GameState, cause: DamageCause) -> String {
    let of =
        |who: Entity, what: &str| format!("{} {what}", Subject::of(&state.world, who).possessive());
    match cause {
        DamageCause::Melee { attacker, .. } => of(attacker, "blow"),
        DamageCause::Ranged { attacker, .. } => of(attacker, "shot"),
        DamageCause::Spell { caster, .. } => of(caster, "spell"),
        DamageCause::Effect { effect } => state
            .world
            .get::<&crate::entity::Name>(effect)
            .map_or_else(|_| "something".to_string(), |name| name.0.clone()),
        DamageCause::Fall => "the fall into the chasm".to_string(),
    }
}

/// `Damage` previewed: what would get through, with nothing drawn or changed.
/// Tests use it (through `combat::preview_damage`); no frontend previews damage yet.
#[cfg(test)]
pub(crate) fn preview_dealt(state: &GameState, damage: Damage) -> i32 {
    crate::action::preview(state, damage).ask.dealt()
}
