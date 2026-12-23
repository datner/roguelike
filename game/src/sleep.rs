//! Sleepers (docs/plans/encounters.md): a `Dozing` creature does nothing until
//! something wakes it. Three things do: it perceives an enemy within its
//! `Sleeps.hears` (doubled for a sprinter: running past is loud), a blow, a
//! shove, damage or an effect resolves on it, or a creature of its side raises
//! the alarm. Nothing here reads `Encounter`: whether a creature starts asleep
//! is the encounter's business, what sleep does is this module's.

use std::ops::ControlFlow;

use hecs::Entity;

use crate::action::Consider;
use crate::ai;
use crate::base::resolve::{Mutate, Resolve};
use crate::command::Command;
use crate::entity::{Dead, Dozing, Fleeing, Health, Noted, Position, Sleeps, SpawnSeq};
use crate::event::EventRegistry;
use crate::grammar::Subject;
use crate::prio;
use crate::side;
use crate::state::GameState;
use crate::strike::Strike;
use crate::verbs::{ApplyEffect, Wake};

/// How far a creature's first sighting of a quarry carries: every sleeper of
/// its side within this many tiles wakes. Proximity, not group ids, so a
/// roamer passing a den wakes it too.
pub(crate) const ALARM_RADIUS: i32 = 8;

/// How far, by walking, a creature that breaks looks for kin to run to.
pub(crate) const RALLY_RADIUS: i32 = 16;

fn chebyshev(a: Position, b: Position) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

/// The wake-up `actor` is due before it acts, if it is asleep and perceives an
/// enemy close enough to hear (`ai::perceives`, so tall grass still hides).
pub(crate) fn stir(state: &GameState, actor: Entity) -> Option<Command> {
    let reads = state.reads();
    if !reads.entity(actor).is_some_and(|view| view.has::<Dozing>()) {
        return None;
    }
    let hears = reads.part::<Sleeps>(actor).map_or(0, |sleeps| sleeps.hears);
    let me = reads.part::<Position>(actor).map(|p| *p)?;
    let enemies: Vec<(Entity, Position)> = reads
        .select::<(Entity, &Position)>()
        .with::<&Health>()
        .without::<&Dead>()
        .iter()
        .filter(|&(other, _)| {
            other != actor
                && (side::enemies(reads, actor, other)
                    // A fleeing ally rouses it as an enemy would (docs/plans/hostiles.md).
                    || side::side(reads, actor) == side::side(reads, other)
                        && reads.entity(other).is_some_and(|view| view.has::<Fleeing>()))
        })
        .map(|(other, at)| (other, *at))
        .collect();
    enemies
        .into_iter()
        .any(|(other, at)| {
            let reach = if crate::sprint::is_sprinting(state, other) {
                hears * 2
            } else {
                hears
            };
            chebyshev(me, at) <= reach && ai::perceives(&state.sight(), actor, me, other, at)
        })
        .then_some(
            Wake {
                actor,
                harmed: false,
            }
            .into(),
        )
}

/// Something aimed at `target` has resolved (a blow, hit or miss, a shot, a
/// shove, damage, an effect): if it sleeps, it wakes. Only ever from the real
/// resolution, never from odds or previews.
pub(crate) fn harmed(state: &GameState, target: Entity) -> Option<Command> {
    state
        .entity(target)
        .is_some_and(|view| view.has::<Dozing>())
        .then(|| {
            Wake {
                actor: target,
                harmed: true,
            }
            .into()
        })
}

// `Wake`'s rules: free, and it acts on itself.
crate::action::rules_with_act!(WakeRules for crate::verbs::Wake, |verb, r, _action| {
    wake(r, verb.actor, verb.harmed);
});

/// `Command::Wake` applier. Woken by harm it starts `OffBalance`, so the
/// second blow keeps the edge the first had.
pub(crate) fn wake(r: &mut Resolve<'_>, actor: Entity, harmed: bool) {
    if r.take::<Dozing>(actor).is_none() {
        return;
    }
    if ai::in_view(&r.state().sight(), actor) {
        let sleeper = Subject::of(r.reads(), actor);
        r.beside().log.push(sleeper.sentence("wake", ""));
    }
    let reeling = r.state().blueprints.id("OffBalance");
    if harmed && let Some(reeling) = reeling {
        r.push(
            ApplyEffect {
                target: actor,
                blueprint: reeling,
                giver: None,
            }
            .into(),
        );
    }
}

/// `caller` has just noticed a quarry for the first time: every sleeper on
/// its side within `ALARM_RADIUS` wakes.
pub(crate) fn alarm(r: &mut Resolve<'_>, caller: Entity) {
    let (mut sleepers, shout) = {
        let reads = r.state().reads();
        let Some(at) = reads.part::<Position>(caller).map(|p| *p) else {
            return;
        };
        let side = side::side(reads, caller);
        let sleepers: Vec<(SpawnSeq, Entity)> = reads
            .select::<(Entity, &Position, &SpawnSeq)>()
            .with::<&Dozing>()
            .without::<&Dead>()
            .iter()
            .filter(|&(other, pos, _)| {
                chebyshev(at, *pos) <= ALARM_RADIUS && side::side(reads, other) == side
            })
            .map(|(other, _, seq)| (*seq, other))
            .collect();
        let shout = (!sleepers.is_empty() && ai::in_view(&r.state().sight(), caller))
            .then(|| Subject::of(r.state().reads(), caller).sentence("shout", ""));
        (sleepers, shout)
    };
    if sleepers.is_empty() {
        return;
    }
    sleepers.sort_unstable();
    if let Some(line) = shout {
        r.beside().log.push(line);
    }
    for (_, sleeper) in sleepers {
        r.push(
            Wake {
                actor: sleeper,
                harmed: false,
            }
            .into(),
        );
    }
}

/// The sleepers the player can see, where each lies and how far it hears:
/// what looking marks. With `remembered`, also those on ground they have seen
/// (not in grass) or have noted (`Noted`, even if the ground was only in view
/// and never marked seen) but no longer see, which is what exploring keeps clear of:
/// a sleeper doesn't move, and forgetting it the moment it left view would
/// turn a run back and forth at the edge of sight.
pub(crate) fn seen_sleepers(state: &GameState, remembered: bool) -> Vec<(Entity, Position, i32)> {
    let mut seen: Vec<(SpawnSeq, Entity, Position, i32)> = state
        .select::<(Entity, &Position, &SpawnSeq, Option<&Sleeps>)>()
        .with::<&Dozing>()
        .without::<&Dead>()
        .iter()
        .filter(|&(entity, pos, _, _)| {
            let in_view = state.memory.visible.get(pos.x, pos.y) == Some(&true)
                && !crate::fov::hidden_in_grass(state, *pos);
            in_view
                || (remembered
                    && (state.entity(entity).is_some_and(|view| view.has::<Noted>())
                        || state.memory.seen.get(pos.x, pos.y) == Some(&true)
                            && state.map.get(pos.x, pos.y) != Some(&crate::map::Tile::Grass)))
        })
        .map(|(entity, pos, seq, sleeps)| (*seq, entity, *pos, sleeps.map_or(0, |s| s.hears)))
        .collect();
    seen.sort_unstable_by_key(|&(seq, ..)| seq);
    seen.into_iter()
        .map(|(_, entity, pos, hears)| (entity, pos, hears))
        .collect()
}

/// Says "The goblin is asleep." the first time each sleeper is in view, once
/// ever (`Noted`), so exploring can stop on it and the player knows why it
/// walks round.
fn look(state: &GameState) -> Vec<Entity> {
    seen_sleepers(state, false)
        .into_iter()
        .map(|(entity, ..)| entity)
        .filter(|&entity| !state.entity(entity).is_some_and(|view| view.has::<Noted>()))
        .collect()
}

fn keep(m: &mut impl Mutate, fresh: Vec<Entity>) {
    for entity in fresh {
        m.give(entity, Noted);
        let line = Subject::of(m.reads(), entity).sentence("be", "asleep");
        m.beside().log.push(line);
    }
}

#[cfg(test)]
pub(crate) fn note(state: &mut GameState) {
    let fresh = look(state);
    let any = !fresh.is_empty();
    keep(state, fresh);
    if any {
        crate::hint::fire(state, crate::hint::Trigger::SleeperSeen);
    }
}

pub(crate) fn note_in(r: &mut Resolve<'_>) {
    let fresh = look(r.state());
    let any = !fresh.is_empty();
    keep(r, fresh);
    if any {
        crate::hint::fire_in(r, crate::hint::Trigger::SleeperSeen);
    }
}

/// Where the sleepers in view lie, for drawing their mark.
pub fn sleepers(state: &GameState) -> Vec<(i32, i32)> {
    seen_sleepers(state, false)
        .into_iter()
        .map(|(_, pos, _)| (pos.x, pos.y))
        .collect()
}

/// The tiles in view the sleeper at `at` hears across, for looking at it
/// (like a telegraph's tiles); none if no sleeper in view lies there.
pub fn hearing(state: &GameState, at: (i32, i32)) -> Vec<(i32, i32)> {
    let Some((_, _, hears)) = seen_sleepers(state, false)
        .into_iter()
        .find(|&(_, pos, _)| (pos.x, pos.y) == at)
    else {
        return Vec::new();
    };
    let mut tiles = Vec::new();
    for (x, y) in crate::map::rect((at.0 - hears, at.1 - hears), (at.0 + hears, at.1 + hears)) {
        if (x, y) != at && state.memory.visible.get(x, y) == Some(&true) {
            tiles.push((x, y));
        }
    }
    tiles
}

pub(crate) fn register(registry: &mut EventRegistry) {
    // A blow at a sleeper is the existing opening: it lands more often, and
    // the sleeper can't dodge perfectly. Named "asleep" in the preview.
    registry.on::<Consider<Strike>, Dozing>(
        prio::DOZING,
        crate::event::Side::On,
        |ctx, _, mut ev| {
            if let Some(sleeps) = ctx.reads.part::<Sleeps>(ev.verb.target) {
                ev.ask.hit_bp = ev.ask.hit_bp.saturating_add(sleeps.hit_bp);
                ev.ask.perfect_bp = 0;
            }
            ControlFlow::Continue(ev)
        },
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai;
    use crate::base::resolve::Mutate;
    use crate::combat;
    use crate::command::DamageCause;
    use crate::command::{Attack, Wait};
    use crate::damage::Damage;
    use crate::entity::{OffBalance, Roams, Sprinting, Summoned};
    use crate::input::{Dir, PlayerAction};
    use crate::map::Tile;
    use crate::spawn::Spawn;
    use crate::testkit::Kit;
    use crate::testkit::{bare_state, bare_state_with, test_blueprints};
    use crate::testkit::{last_log, see_everything, thing};
    use crate::time::take_turn;

    const SLEEPS: Sleeps = Sleeps {
        hears: 4,
        hit_bp: 2_000,
    };

    /// The real content's goblin and effects, the player at (1, 1).
    fn state() -> GameState {
        let data = crate::testkit::blueprints();
        let mut state = bare_state_with(data);
        see_everything(&mut state);
        state
    }

    fn goblin(state: &mut GameState, x: i32, y: i32) -> Entity {
        state.spawn(Spawn::blueprint("Goblin").at(x, y)).unwrap()
    }

    fn sleeper(state: &mut GameState, x: i32, y: i32) -> Entity {
        let goblin = goblin(state, x, y);
        state.give_all(goblin, (SLEEPS, Dozing));
        goblin
    }

    fn dozing(state: &GameState, who: Entity) -> bool {
        state.entity(who).is_some_and(|view| view.has::<Dozing>())
    }

    fn reeling(state: &GameState) -> usize {
        state.select::<&OffBalance>().iter().count()
    }

    #[test]
    fn a_dozer_neither_notices_roams_nor_acts() {
        let mut state = state();
        let goblin = sleeper(&mut state, 2, 1);
        state.give(goblin, Roams);
        assert_eq!(ai::notice(&state, goblin), None);
        assert_eq!(ai::route(&state, goblin), None);
        assert_eq!(
            ai::decide(&state, goblin),
            Command::from(Wait { actor: goblin })
        );
        state.take::<Dozing>(goblin).unwrap();
        assert_ne!(
            ai::decide(&state, goblin),
            Command::from(Wait { actor: goblin })
        );
    }

    #[test]
    fn it_wakes_when_it_perceives_an_enemy_within_hearing() {
        let mut state = state();
        let near = sleeper(&mut state, 5, 1);
        let far = sleeper(&mut state, 6, 3);
        assert_eq!(
            stir(&state, near),
            Some(
                Wake {
                    actor: near,
                    harmed: false
                }
                .into()
            )
        );
        assert_eq!(stir(&state, far), None, "five tiles off, past its hearing");
        state.run(stir(&state, near).unwrap());
        assert!(!dozing(&state, near));
        assert_eq!(last_log(&state), "The goblin wakes.");
        assert_eq!(reeling(&state), 0, "not harmed, so not off balance");
    }

    #[test]
    fn a_sprinter_is_heard_twice_as_far() {
        let mut state = state();
        let goblin = sleeper(&mut state, 8, 1);
        assert_eq!(stir(&state, goblin), None);
        state.give(state.player(), Sprinting);
        assert!(stir(&state, goblin).is_some());
        let farther = sleeper(&mut state, 10, 1);
        assert_eq!(stir(&state, farther), None, "nine tiles is past even that");
    }

    #[test]
    fn grass_beyond_the_next_tile_hides_you_from_it() {
        let mut state = state();
        let goblin = sleeper(&mut state, 4, 1);
        assert!(stir(&state, goblin).is_some());
        state.map.set(1, 1, Tile::Grass);
        assert_eq!(stir(&state, goblin), None);
        *state.parts::<&mut Position>(goblin).unwrap() = Position { x: 2, y: 1 };
        assert!(
            stir(&state, goblin).is_some(),
            "beside you, grass hides nothing"
        );
    }

    #[test]
    fn what_cannot_sleep_is_never_woken_or_harmed_into_waking() {
        let mut state = state();
        let goblin = goblin(&mut state, 2, 1);
        assert_eq!(stir(&state, goblin), None);
        assert!(harmed(&state, goblin).is_none());
        assert!(state.commands().is_empty());
        state.run(
            Wake {
                actor: goblin,
                harmed: true,
            }
            .into(),
        );
        assert_eq!(reeling(&state), 0);
    }

    #[test]
    fn a_preview_does_not_wake_it() {
        let mut state = state();
        let goblin = sleeper(&mut state, 2, 1);
        let strike =
            combat::strike(state.reads(), state.blueprints.skills(), state.player()).unwrap();
        let _ = combat::odds_explained(&state, &strike, state.player(), goblin);
        assert!(crate::view::hit_chance(&state, (2, 1)).is_some());
        assert!(dozing(&state, goblin));
        assert!(state.commands().is_empty());
    }

    #[test]
    fn damage_an_effect_or_a_blow_wakes_it_and_leaves_it_reeling() {
        let mut state = state();
        let goblin = sleeper(&mut state, 2, 1);
        state.run(
            Damage {
                target: goblin,
                amount: 1,
                cause: DamageCause::Fall,
            }
            .into(),
        );
        assert!(!dozing(&state, goblin), "damage");
        assert_eq!(reeling(&state), 1);

        let mut state = self::state();
        let goblin = sleeper(&mut state, 2, 1);
        let blueprint = state.blueprints.id("OffBalance").unwrap();
        state.run(
            ApplyEffect {
                target: goblin,
                blueprint,
                giver: None,
            }
            .into(),
        );
        assert!(!dozing(&state, goblin), "an effect");

        let mut state = self::state();
        let goblin = sleeper(&mut state, 2, 1);
        state.run(
            Attack {
                attacker: state.player(),
                target: goblin,
            }
            .into(),
        );
        assert!(!dozing(&state, goblin), "a blow, hit or miss");
    }

    #[test]
    fn bumping_a_sleeper_wakes_it_and_the_log_says_so() {
        let mut state = state();
        let goblin = sleeper(&mut state, 2, 1);
        take_turn(&mut state, PlayerAction::Move(Dir::E));
        assert!(!dozing(&state, goblin));
        assert!(
            state.log.recent(20).any(|line| line == "The goblin wakes."),
            "the log says it woke"
        );
    }

    #[test]
    fn a_blow_at_a_sleeper_has_better_odds_and_says_why() {
        let mut state = state();
        let goblin = goblin(&mut state, 2, 1);
        let strike =
            combat::strike(state.reads(), state.blueprints.skills(), state.player()).unwrap();
        let (awake, reasons) = combat::odds_explained(&state, &strike, state.player(), goblin);
        assert!(reasons.iter().all(|r| r.what != "asleep"));
        state.give_all(goblin, (SLEEPS, Dozing));
        let (asleep, reasons) = combat::odds_explained(&state, &strike, state.player(), goblin);
        assert_eq!(asleep.hit_bp, awake.hit_bp + SLEEPS.hit_bp);
        assert_eq!(asleep.perfect_bp, 0);
        assert!(
            reasons
                .iter()
                .any(|r| r.what == "asleep" && r.bp == i32::try_from(SLEEPS.hit_bp).unwrap()),
            "{reasons:?}"
        );
    }

    #[test]
    fn a_first_sighting_wakes_sleepers_of_its_side_within_the_radius() {
        let mut state = state();
        let caller = goblin(&mut state, 10, 5);
        let near = sleeper(&mut state, 10 + ALARM_RADIUS, 5);
        let far = sleeper(&mut state, 10 + ALARM_RADIUS + 1, 6);
        let player = state.player();
        // A summon of the player's sleeping beside it is on the other side.
        let ally = sleeper(&mut state, 11, 5);
        state.give(ally, Summoned { owner: player });
        state.run(Command::Notice {
            actor: caller,
            at: Some((1, 1)),
        });
        assert!(!dozing(&state, near), "at the radius");
        assert!(dozing(&state, far), "past it");
        assert!(dozing(&state, ally), "not its side");
        let mut lines: Vec<_> = state.log.recent(2).map(String::as_str).collect();
        lines.reverse();
        assert_eq!(lines, ["The goblin shouts.", "The goblin wakes."]);
        assert_eq!(reeling(&state), 0);
        // Only the first sighting shouts.
        let again = sleeper(&mut state, 11, 6);
        state.run(Command::Notice {
            actor: caller,
            at: Some((2, 1)),
        });
        assert!(dozing(&state, again));
    }

    #[test]
    fn sleep_survives_a_round_trip() {
        let mut state = bare_state();
        thing("goblin")
            .health(5)
            .hostile()
            .with(SLEEPS)
            .with(Dozing)
            .at(5, 5)
            .make(&mut state);
        let saved = crate::save::to_ron(&state).unwrap();
        let loaded = crate::save::from_ron(&saved, test_blueprints()).unwrap();
        let mut sleepers = loaded.select::<(&Sleeps, &Dozing)>();
        let found: Vec<_> = sleepers.iter().map(|(sleeps, _)| *sleeps).collect();
        assert_eq!(found, [SLEEPS]);
    }

    #[test]
    fn a_dozer_wakes_on_its_own_turn_when_the_player_comes_near() {
        let mut state = state();
        let near = sleeper(&mut state, 3, 1);
        let far = sleeper(&mut state, 30, 15);
        take_turn(&mut state, PlayerAction::Wait);
        assert!(!dozing(&state, near));
        assert!(dozing(&state, far));
    }

    #[test]
    fn looking_at_a_sleeper_says_so_and_marks_what_it_hears() {
        let mut state = state();
        let goblin = sleeper(&mut state, 6, 6);
        assert!(crate::lore::inspect(&state, (6, 6)).unwrap().asleep);
        assert_eq!(sleepers(&state), [(6, 6)]);
        let heard = hearing(&state, (6, 6));
        assert_eq!(heard.len(), 9 * 9 - 1, "the square its hearing covers");
        assert!(
            heard
                .iter()
                .all(|&(x, y)| (x - 6).abs().max((y - 6).abs()) <= 4)
        );
        assert!(hearing(&state, (7, 7)).is_empty(), "no sleeper there");
        state.take::<Dozing>(goblin).unwrap();
        assert!(!crate::lore::inspect(&state, (6, 6)).unwrap().asleep);
        assert!(sleepers(&state).is_empty());
        assert!(hearing(&state, (6, 6)).is_empty());
    }

    #[test]
    fn a_sleeper_coming_into_view_is_noted_once_ever() {
        let mut state = state();
        let goblin = sleeper(&mut state, 5, 1);
        note(&mut state);
        assert_eq!(last_log(&state), "The goblin is asleep.");
        assert!(state.entity(goblin).unwrap().has::<Noted>());
        let lines = state.log.recent(50).count();
        note(&mut state);
        assert_eq!(
            state.log.recent(50).count(),
            lines,
            "a second sight says nothing"
        );
        // Wakes, dozes off again: still noted, so silent.
        state.take::<Dozing>(goblin).unwrap();
        state.give(goblin, Dozing);
        note(&mut state);
        assert_eq!(state.log.recent(50).count(), lines);
    }

    #[test]
    fn a_sleeper_hidden_in_grass_is_not_noted() {
        let mut state = state();
        let goblin = sleeper(&mut state, 5, 1);
        state.map.set(5, 1, Tile::Grass);
        let lines = state.log.recent(50).count();
        note(&mut state);
        assert!(!state.entity(goblin).unwrap().has::<Noted>());
        assert_eq!(state.log.recent(50).count(), lines);
    }
}
