use hecs::Entity;

use crate::action::{Action, Asked, Cause, How, On, Reach, Rules, Verb};
use crate::base::resolve::Resolve;
use crate::combat;
use crate::entity::{Hits, Strikes, Weapon};
use crate::equipment;
use crate::map::Tile;
use crate::ranged;
use crate::spell;
use crate::state::GameState;
use crate::verbs::Ride;

use crate::command::Command;

pub(crate) use crate::base::attack::Attack;

impl Verb for Attack {
    const NAME: &'static str = "Attack";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.attacker
    }

    fn on(&self, _state: &GameState) -> On {
        On::Creature(self.target)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.attacker), Some(self.target)]
    }

    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) {}
}

pub(crate) struct AttackRules;

impl Rules<Attack> for AttackRules {
    fn on(verb: &Attack, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(_verb: &Attack, _state: &GameState) -> How {
        How {
            means: crate::means::Means::of(crate::means::MeansId::MELEE),
            reach: Reach::Contact,
            ..How::default()
        }
    }
    fn cost(verb: &Attack, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &Attack, state: &GameState) {
        verb.ask(state);
    }
    fn act(v: Attack, r: &mut Resolve<'_>, action: &Action, _asked: Asked<()>) {
        attack_resolve(r, action, v.attacker, v.target)
    }
}

impl From<Attack> for Command {
    fn from(verb: Attack) -> Self {
        Command::Attack(verb, None)
    }
}

/// `attack` through the applier's capability.
fn attack_resolve(
    r: &mut crate::base::resolve::Resolve<'_>,
    action: &Action,
    attacker: Entity,
    target: Entity,
) {
    let cause = Some(Cause::Consequence(action.id));
    let mods = combat::BlowMods::bump(r.state().reads(), attacker);
    let outcome = shaped_blow_resolve(r, attacker, target, &mods, None, cause);
    if let (Some(combat::Outcome::Hit), Some(Strikes::Back(tiles))) =
        (outcome, wielded_shape(r.state(), attacker))
    {
        r.push(
            Ride {
                actor: attacker,
                target,
                rider: crate::entity::Rider::Shove { tiles },
            }
            .into(),
        );
    }
}

/// A melee blow at `target` and at whoever the wielded weapon's shape strikes
/// besides (`shaped_victims`, from where `attacker` stands now): the one path
/// of a bump and of a one-creature technique's blow (ADR 0028). The second
/// victims take the same blow (`mods`, `via`) after the target's, each
/// `Reach::Shaped`; riders are the caller's and land on `target` only. An
/// unarmed blow has no weapon, so no shape. Returns how the target's landed.
/// `shaped_blow` through the applier's capability.
pub(crate) fn shaped_blow_resolve(
    r: &mut crate::base::resolve::Resolve<'_>,
    attacker: Entity,
    target: Entity,
    mods: &combat::BlowMods,
    via: Option<Entity>,
    cause: Option<Cause>,
) -> Option<combat::Outcome> {
    let victims = if mods.unarmed {
        Vec::new()
    } else {
        shaped_victims(r.state(), attacker, target)
    };
    let outcome = combat::blow_resolve(r, attacker, target, mods, via, cause);
    for victim in victims {
        let _ = combat::blow_reaching_resolve(r, attacker, victim, mods, via, cause, Reach::Shaped);
    }
    outcome
}

/// The `Strikes` of the weapon `combat::blow_strike` picks: the first one worn.
pub(crate) fn wielded_shape(state: &GameState, attacker: Entity) -> Option<Strikes> {
    let mut worn = equipment::equipped(state.reads(), attacker);
    worn.sort_by_key(|&(_, part)| part);
    let (weapon, _) = worn
        .into_iter()
        .find(|&(item, _)| state.part::<Weapon>(item).is_some())?;
    state.part::<Strikes>(weapon).map(|shape| *shape)
}

/// Who a melee blow's weapon shape strikes besides `target`, `attacker`
/// standing where it is now (`shaped_victims_from`).
pub(crate) fn shaped_victims(state: &GameState, attacker: Entity, target: Entity) -> Vec<Entity> {
    ranged::position(state, attacker)
        .map(|from| shaped_victims_from(state, attacker, from, target))
        .unwrap_or_default()
}

/// Who the wielded weapon's shape strikes besides `target` when `attacker`
/// strikes it from `from` (a technique's preview reads where its dash ends):
/// enemies of `attacker` on the tiles its `Strikes` covers, in `SpawnSeq`
/// order. Nothing unless the target is adjacent to `from`.
pub(crate) fn shaped_victims_from(
    state: &GameState,
    attacker: Entity,
    from: (i32, i32),
    target: Entity,
) -> Vec<Entity> {
    let Some(at) = ranged::position(state, target) else {
        return Vec::new();
    };
    let (dx, dy) = (at.0 - from.0, at.1 - from.1);
    if dx.abs().max(dy.abs()) != 1 {
        return Vec::new();
    }
    let Some(shape) = wielded_shape(state, attacker) else {
        return Vec::new();
    };
    let tiles = match shape {
        // Knocks back instead of striking a second creature.
        Strikes::Back(_) => return Vec::new(),
        Strikes::Through => vec![(at.0 + dx, at.1 + dy)],
        // The tiles beside the target (not diagonal to it) that the attacker
        // also touches: two, a sweep across the front.
        Strikes::Arc => [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .map(|(x, y)| (at.0 + x, at.1 + y))
            .filter(|&tile| tile != from && ranged::distance(tile, from) == 1)
            .collect(),
    };
    // A wall or a shut door stops the blow.
    let tiles: Vec<(i32, i32)> = tiles
        .into_iter()
        .filter(|&(x, y)| Tile::is_open(state.map.get(x, y)))
        .collect();
    spell::caught(state.reads(), attacker, Hits::Enemies, &tiles)
        .into_iter()
        .filter(|&victim| victim != target)
        .collect()
}
