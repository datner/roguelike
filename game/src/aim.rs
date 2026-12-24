//! Aiming, for frontends (ADR 0013): which tiles are worth targeting and
//! what a shot at one would do, in plain data. Computed with the same
//! functions the commands use, so the preview cannot disagree with the shot.

use hecs::Entity;

use crate::action::Action;
use crate::ammo;
use crate::combat::{self, Dice};
use crate::entity::{DamageTypes, Dead, Health, Name, Position};
use crate::ranged::{check_range, distance, flight, point_blank, ready_fire, ready_throw};
use crate::side;
use crate::spell::{check_target, footprint, ready_cast};
use crate::state::GameState;
use crate::technique;
use crate::view::{ItemRef, castable, held, total_armor};

/// What the player is aiming with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shot {
    /// A carried or equipped throwable.
    Throw(ItemRef),
    /// The wielded launcher, with the arrow it would use.
    Fire,
    /// A known spell.
    Cast(ItemRef),
    /// A known technique (ADR 0024).
    Technique(ItemRef),
}

/// How far a shot reaches and what it hits for: the part of a missile's or
/// a spell's readiness that aiming needs.
struct Ready {
    range: i32,
    /// `None` for a spell that does no damage.
    strike: Option<Dice>,
    /// What strikes, by bare noun: the missile, the spell, the technique.
    what: String,
}

/// What a shot at one tile would do.
///
/// The facts are grouped by what they answer: where the shot goes
/// (`flight`), whom it would hit and how open that one is (`target`), what
/// the hit deals and how sure it is (`hit`), and what ground it sweeps or
/// fills (`ground`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aim {
    pub origin: (i32, i32),
    pub range: i32,
    pub flight: Flight,
    /// The creature it would hit first, by bare noun, and its opening.
    pub target: Option<Target>,
    pub hit: Hit,
    pub ground: Ground,
    /// Why the shot can't be taken, if it can't.
    pub problem: Option<String>,
    /// The foes whose free blow this shot would draw, with the odds of each
    /// (docs/plans/opportunity.md); empty when it provokes none or can't be taken.
    pub provokes: Vec<crate::opportunity::Threat>,
}

/// Where a shot goes: the tiles it passes and where it comes down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flight {
    /// Tiles the missile passes, the landing tile last.
    pub path: Vec<(i32, i32)>,
    pub landing: (i32, i32),
}

/// The one creature a shot would strike first, and its opening.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Its bare noun.
    pub name: String,
    /// Whether it is an opening, and what pays into it (ADR 0036), from the
    /// code the attack runs; `None` for an area or a spell that deals nothing.
    pub opening: Option<Opening>,
}

/// What a hit deals and how sure it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    /// Damage range after the target's armor (before, with no target).
    pub damage: (i32, i32),
    pub types: DamageTypes,
    /// How a missile would meet its target, from the odds the shot rolls
    /// (ADR 0017); `None` without a target, and for spells.
    pub chances: Option<Chances>,
    /// A launcher fired with an enemy alongside: its aim suffers
    /// (`ranged::POINT_BLANK`), already counted in `chances`.
    pub point_blank: bool,
    /// A shot loosed while the shooter's draw holds (`ranged::drawn`): already
    /// counted in `chances` and `damage`, named so a frontend can say "aimed".
    pub aimed: bool,
    /// A bolt whose first victim stands in cover: the chance, out of 10 000,
    /// that a boulder stops it; 0 otherwise. (A missile's cover is in `chances`.)
    pub cover_bp: u32,
}

/// The ground a shot sweeps or fills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ground {
    /// The tiles an area spell would cover, nearest its centre first; empty
    /// for anything that hits one creature.
    pub area: Vec<(i32, i32)>,
    /// How many creatures it would affect.
    pub caught: usize,
    /// Where a summoning would put its creatures; the preview draws from a
    /// clone of the stream the cast uses, so they agree.
    pub summons: Vec<(i32, i32)>,
}

/// An aim with nothing found yet, reaching from `origin` to `range`: each of
/// `aim`, `aim_cast` and `aim_technique` fills in what its shot finds.
impl Aim {
    fn at(origin: (i32, i32), range: i32) -> Self {
        Self {
            origin,
            range,
            flight: Flight {
                path: Vec::new(),
                landing: origin,
            },
            target: None,
            hit: Hit {
                damage: (0, 0),
                types: DamageTypes::default(),
                chances: None,
                point_blank: false,
                aimed: false,
                cover_bp: 0,
            },
            ground: Ground {
                area: Vec::new(),
                caught: 0,
                summons: Vec::new(),
            },
            problem: None,
            provokes: Vec::new(),
        }
    }
}

/// The aimed-at creature's opening, as the attack would find it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    /// Not open: the attack pays nothing more.
    Shut,
    /// Open: the parts of the attack that pay into it, by bare noun, and the
    /// percent more each deals.
    Open { pays: Vec<String>, pct: u32 },
}

/// `target`'s opening as an attack named `what` that `spends` would find it.
fn opening(state: &GameState, target: Entity, what: String, spends: u32) -> Opening {
    match crate::effect::bonus(state, target, spends) {
        Some(pct) => Opening::Open {
            pays: vec![what],
            pct,
        },
        None => Opening::Shut,
    }
}

/// Chances, out of 10 000, of each way a shot can land that does damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chances {
    pub hit_bp: u32,
    /// Missed, not dodged perfectly, grazed and not deflected.
    pub graze_bp: u32,
}

/// The shot as it would go now, or why it can't; for the player.
fn ready(state: &GameState, shot: Shot) -> Result<Ready, String> {
    let (range, strike, what) = match shot {
        Shot::Throw(item) => {
            let item = item
                .find(state.reads(), &held(state))
                .ok_or_else(|| "You do not have that.".to_string())?;
            let ready = ready_throw(state, state.player(), item)?;
            (ready.range, Some(ready.strike), noun(state, item))
        }
        Shot::Fire => {
            let ready = ready_fire(state, state.player())?;
            (ready.range, Some(ready.strike), noun(state, ready.missile))
        }
        Shot::Cast(spell) => {
            let spell = spell
                .find(state.reads(), &castable(state))
                .ok_or_else(|| "You don't know that spell.".to_string())?;
            let ready = ready_cast(state, state.player(), spell)?;
            (ready.range, ready.strike, noun(state, spell))
        }
        Shot::Technique(technique) => {
            let technique = find_technique(state, technique)?;
            let ready = technique::ready(state, state.player(), technique)
                .map_err(|why| why.words(state, technique))?;
            (ready.reach, Some(ready.strike), noun(state, technique))
        }
    };
    Ok(Ready {
        range,
        strike,
        what,
    })
}

fn find_technique(state: &GameState, technique: ItemRef) -> Result<Entity, String> {
    technique
        .find(
            state.reads(),
            &technique::known(state.reads(), state.player()),
        )
        .ok_or_else(|| "You don't know that technique.".to_string())
}

fn origin(state: &GameState) -> Option<(i32, i32)> {
    let at = state.part::<Position>(state.player())?;
    Some((at.x, at.y))
}

/// What pressing "fire" should do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireStep {
    /// Aim with `Shot::Fire`.
    Aim,
    /// The bow has no arrow ready but the pack has one: nock it first (a
    /// turn), then fire.
    Nock(ItemRef),
    /// Can't shoot, and nothing to do about it.
    Cannot(&'static str),
}

pub fn fire_step(state: &GameState) -> FireStep {
    let Some((_, launcher)) = ammo::wielded_launcher(state.reads(), state.player()) else {
        return FireStep::Cannot("You have nothing to fire.");
    };
    if ready_fire(state, state.player()).is_ok() {
        return FireStep::Aim;
    }
    match ammo::loose_ammo(state.reads(), state.player(), launcher.ammo)
        .and_then(|a| ItemRef::of(state.reads(), a))
    {
        Some(arrow) => FireStep::Nock(arrow),
        None => FireStep::Cannot("You have no arrows."),
    }
}

/// Living enemies the player can see and the shot could reach, nearest
/// first (ties by row, then column): where a cursor should start and cycle.
pub fn aim_targets(state: &GameState, shot: Shot) -> Vec<(i32, i32)> {
    let (Ok(ready), Some(origin)) = (ready(state, shot), origin(state)) else {
        return Vec::new();
    };
    let mut targets: Vec<(i32, i32)> = state
        .select::<(Entity, &Position)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(entity, _)| side::enemies(state.reads(), state.player(), entity))
        .map(|(_, pos)| (pos.x, pos.y))
        .filter(|&at| {
            distance(origin, at) <= ready.range
                && state
                    .ground
                    .memory
                    .visible
                    .get(at.0, at.1)
                    .copied()
                    .unwrap_or(false)
                && !crate::fov::hidden_in_grass(state, Position { x: at.0, y: at.1 })
        })
        .filter(|&at| match shot {
            // Only what the technique could strike from here.
            Shot::Technique(technique) => {
                aim_technique(state, technique, at).is_some_and(|aim| aim.problem.is_none())
            }
            _ => true,
        })
        .collect();
    targets.sort_by_key(|&(x, y)| (distance(origin, (x, y)), y, x));
    targets
}

/// Where the player stands and how far `shot` reaches; `None` if the shot
/// is not available (no such item, no arrow).
pub fn aim_range(state: &GameState, shot: Shot) -> Option<((i32, i32), i32)> {
    Some((origin(state)?, ready(state, shot).ok()?.range))
}

/// What a shot at `at` would do; `None` if the shot is not available.
pub fn aim(state: &GameState, shot: Shot, at: (i32, i32)) -> Option<Aim> {
    match shot {
        Shot::Cast(spell) => return aim_cast(state, spell, at),
        Shot::Technique(technique) => return aim_technique(state, technique, at),
        Shot::Throw(_) | Shot::Fire => {}
    }
    let ready = ready(state, shot).ok()?;
    let strike = ready.strike?;
    let origin = origin(state)?;
    let flight = flight(state, state.player(), origin, at, ready.range);
    let (low, high) = strike.range();
    let resisted = flight.hit.map_or(0, |target| {
        total_armor(state.reads(), target).against(strike.types)
    });
    let problem = check_range(state, state.player(), ready.range, at).err();
    // The shot as `Action::of_verb` builds it, so the warning asks what the
    // Commit will (a bow dancer's shot gives no blow).
    let actor = state.player();
    let shot_action = match shot {
        Shot::Fire => Some(Action::of_verb::<_, crate::ranged::FireRules>(
            state,
            &crate::ranged::Fire { actor, at },
        )),
        Shot::Throw(item) => item.find(state.reads(), &held(state)).map(|item| {
            Action::of_verb::<_, crate::ranged::ThrowRules>(
                state,
                &crate::ranged::Throw { actor, item, at },
            )
        }),
        Shot::Cast(_) | Shot::Technique(_) => None,
    };
    // A flask breaks where the flight ends, so the preview marks its burst.
    let thrown = match shot {
        Shot::Throw(item) => item.find(state.reads(), &held(state)),
        _ => None,
    };
    let (area, burst_caught) = thrown_area(state, thrown, flight.landing);
    let provokes = match shot_action {
        Some(action) if problem.is_none() => crate::opportunity::shot_opportunists(state, &action),
        _ => Vec::new(),
    };
    let hit = flight.hit;
    Some(Aim {
        target: hit.map(|target| Target {
            name: noun(state, target),
            opening: Some(opening(state, target, ready.what.clone(), strike.spends)),
        }),
        hit: Hit {
            damage: ((low - resisted).max(0), (high - resisted).max(0)),
            types: strike.types,
            chances: hit.map(|target| {
                let odds = combat::odds(state, &strike, state.player(), target);
                Chances {
                    hit_bp: odds.hit_bp,
                    graze_bp: odds.graze_overall_bp(),
                }
            }),
            point_blank: matches!(shot, Shot::Fire) && point_blank(state, state.player()),
            aimed: strike.aimed,
            cover_bp: 0,
        },
        ground: Ground {
            area,
            caught: burst_caught.unwrap_or_else(|| usize::from(hit.is_some())),
            summons: Vec::new(),
        },
        problem,
        provokes,
        flight: Flight {
            path: flight.path,
            landing: flight.landing,
        },
        ..Aim::at(origin, ready.range)
    })
}

/// The ground a thrown thing marks where its flight ends: a breaking flask's
/// burst and how many it catches, or what a pot that only lays (smoke) fills.
fn thrown_area(
    state: &GameState,
    thrown: Option<Entity>,
    landing: (i32, i32),
) -> (Vec<(i32, i32)>, Option<usize>) {
    let Some(item) = thrown else {
        return (Vec::new(), None);
    };
    if let Some(blast) = crate::spell::blast_of(state.reads(), item) {
        let (tiles, caught) = crate::spell::blast_cover(state, state.player(), &blast, landing);
        return (tiles, Some(caught.len()));
    }
    if state
        .entity(item)
        .is_some_and(|view| view.has::<crate::entity::Shatters>())
        && let Some((_, lays)) = crate::laid::lays_of(state, item)
    {
        return (crate::laid::covered(state, lays, landing), None);
    }
    (Vec::new(), None)
}

/// A spell's `aim`, from the footprint its cast would use. A bolt's damage
/// is shown after its target's resistance, as a missile's is after armor;
/// an area's before, since each creature caught resists on its own.
fn aim_cast(state: &GameState, spell: ItemRef, at: (i32, i32)) -> Option<Aim> {
    let spell = spell.find(state.reads(), &castable(state))?;
    let ready = ready_cast(state, state.player(), spell).ok()?;
    let footprint = footprint(
        state,
        state.player(),
        &ready,
        at,
        &mut state.rngs.spell.clone(),
    )?;
    let opening = match (ready.strike, ready.area, footprint.caught.first()) {
        (Some(strike), None, Some(&target)) => {
            Some(opening(state, target, noun(state, spell), strike.spends))
        }
        _ => None,
    };
    let problem = check_target(state, state.player(), &ready, at).err();
    let provokes = if problem.is_none() && crate::spell::is_missile(&ready) {
        let cast = crate::spell::Cast {
            actor: state.player(),
            spell,
            at,
        };
        crate::opportunity::shot_opportunists(
            state,
            &Action::of_verb::<_, crate::spell::CastRules>(state, &cast),
        )
    } else {
        Vec::new()
    };
    Some(Aim {
        target: footprint.caught.first().map(|&target| Target {
            name: noun(state, target),
            opening,
        }),
        hit: Hit {
            damage: ready.strike.map_or((0, 0), |strike| {
                let (low, high) = strike.range();
                let resisted = match (ready.area, footprint.caught.first()) {
                    (None, Some(&target)) => {
                        total_armor(state.reads(), target).against(strike.types)
                    }
                    _ => 0,
                };
                ((low - resisted).max(0), (high - resisted).max(0))
            }),
            types: ready
                .strike
                .map_or_else(DamageTypes::default, |strike| strike.types),
            chances: None,
            point_blank: false,
            aimed: false,
            cover_bp: crate::spell::cover_bp(state, state.player(), &ready, &footprint),
        },
        ground: Ground {
            area: footprint.area,
            caught: footprint.caught.len(),
            summons: footprint.placed,
        },
        problem,
        provokes,
        flight: Flight {
            path: footprint.path,
            landing: footprint.landing,
        },
        ..Aim::at(origin(state)?, ready.range)
    })
}

/// A technique's `aim`, from the footprint its performance would use: the
/// ground its performer crosses, whom it strikes, the damage after armor and
/// the odds of the blow.
fn aim_technique(state: &GameState, technique: ItemRef, at: (i32, i32)) -> Option<Aim> {
    let technique = find_technique(state, technique).ok()?;
    let ready = technique::ready(state, state.player(), technique).ok()?;
    let origin = origin(state)?;
    let footprint = technique::footprint(state, state.player(), &ready, at);
    let targets = footprint
        .as_ref()
        .map_or_else(|_| Vec::new(), |footprint| footprint.targets.clone());
    // What the weapon's shape strikes besides a one-creature blow, as the Do
    // strikes it (ADR 0028).
    let shaped = footprint.as_ref().map_or(0, |footprint| {
        technique::shaped(state, state.player(), &ready, footprint).len()
    });
    // One blow is shown after its target's armor and with its odds; an area's
    // before, since each creature caught meets the blow on its own.
    let single = targets.first().copied().filter(|_| ready.area.is_none());
    // A shot is previewed from where it would fly, as `perform` fires it.
    let stand = footprint.as_ref().ok().map(|footprint| footprint.stand);
    let shot = stand
        .filter(|_| ready.loose)
        .and_then(|stand| technique::fired(state, state.player(), &ready, stand).ok());
    let strike = shot.as_ref().map_or(ready.strike, |shot| shot.strike);
    let scale = |amount| match shot {
        Some(_) => amount,
        None => ready.mods.scale(amount),
    };
    let (low, high) = strike.range();
    let resisted = single.map_or(0, |target| {
        total_armor(state.reads(), target).against(strike.types)
    });
    let step = ((at.0 - origin.0).signum(), (at.1 - origin.1).signum());
    let path = match (ready.area, &shot, stand) {
        (Some(_), ..) => Vec::new(),
        (None, Some(shot), Some(stand)) => {
            flight(state, state.player(), stand, at, shot.range).path
        }
        (None, ..) => (1..=distance(origin, at).min(ready.reach))
            .map(|k| (origin.0 + step.0 * k, origin.1 + step.1 * k))
            .collect(),
    };
    let problem = footprint
        .as_ref()
        .err()
        .map(|refusal| refusal.words(state, technique));
    let provokes = if footprint.is_ok() && ready.loose {
        let perform = technique::Perform {
            actor: state.player(),
            technique,
            at,
        };
        crate::opportunity::shot_opportunists(
            state,
            &Action::of_verb::<_, crate::technique::PerformRules>(state, &perform),
        )
    } else {
        Vec::new()
    };
    Some(Aim {
        target: targets.first().map(|&target| Target {
            name: noun(state, target),
            opening: single
                .map(|target| opening(state, target, noun(state, technique), strike.spends)),
        }),
        hit: Hit {
            damage: (
                (scale(low) - resisted).max(0),
                (scale(high) - resisted).max(0),
            ),
            types: strike.types,
            chances: single.map(|target| {
                let odds = combat::odds(state, &strike, state.player(), target);
                Chances {
                    hit_bp: odds.hit_bp,
                    graze_bp: odds.graze_overall_bp(),
                }
            }),
            aimed: shot.as_ref().is_some_and(|shot| shot.strike.aimed),
            point_blank: shot.is_some()
                && stand.is_some_and(|stand| {
                    crate::ranged::point_blank_at(state, state.player(), stand)
                }),
            cover_bp: 0,
        },
        ground: Ground {
            area: footprint.map_or_else(|_| Vec::new(), |footprint| footprint.area),
            caught: targets.len() + shaped,
            summons: Vec::new(),
        },
        problem,
        provokes,
        flight: Flight { path, landing: at },
        ..Aim::at(origin, ready.reach)
    })
}

fn noun(state: &GameState, entity: Entity) -> String {
    state
        .part::<Name>(entity)
        .map_or_else(|| "creature".to_string(), |name| name.0.clone())
}

#[cfg(test)]
mod tests;
