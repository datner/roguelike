//! Remains (docs/plans/lineage-first.md, slice 3): the last life's body where it fell below.
//! The next character's first dive to reach that depth in that dungeon finds them on arrival,
//! holding what the gap left of the gear (`legacy::build_ruins`). Stood on, they are taken (the
//! gear, as found), buried (a small boon and a told line) or left, which keeps them for the
//! next dive there. A held landing's spent hold is a sign laid the same way. What is pending
//! lives on the character (`Kept.remains`, `Kept.signs`); the floor forgets the entity.

use hecs::Entity;

use crate::Place;
use crate::base::resolve::{Mutate, Resolve};
use crate::base::spawn::Spawn;
use crate::entity::{Note, Position, Remains};
use crate::input::RemainsChoice;
use crate::state::GameState;

/// How far from the arrival, in steps either way, remains and signs are laid: across the
/// floor's start, so they are come upon, not stood on.
const AWAY: i32 = 8;
/// The share of the burier's greatest health that burying restores, in percent: the boon.
pub const BURY_HEALS: i32 = 50;

/// Lays the pending remains and any sign of a held landing on the floor just entered, if this
/// is their depth in their dungeon. `near` is the floor reached from `arrival`, nearest first.
pub(crate) fn lay(state: &mut GameState, arrival: (i32, i32), near: &[(i32, i32)]) {
    let Place::Floor { dungeon, floor, .. } = state.place.clone() else {
        return;
    };
    let mut spots = near
        .iter()
        .copied()
        .filter(|&(x, y)| (x - arrival.0).abs().max((y - arrival.1).abs()) >= AWAY)
        .chain(near.iter().rev().copied());
    let fallen = state
        .kept()
        .remains
        .clone()
        .filter(|fallen| fallen.dungeon == dungeon && fallen.floor == floor);
    if let Some(fallen) = fallen
        && let Some((x, y)) = spots.next()
    {
        let mut remains = Spawn::blueprint("Remains")
            .at(x, y)
            .with(Note(format!("The remains of {}.", fallen.name)));
        if let Some(epitaph) = fallen.epitaph {
            remains = remains.with(epitaph);
        }
        match state.spawn(remains) {
            Ok(_) => state.beside().kept.met_remains += 1,
            Err(err) => state.log.push(format!("The remains are lost: {err}.")),
        }
    }
    let signed = state.kept().signs.contains(&(dungeon.clone(), floor));
    let hold = crate::dungeon::dungeon(&state.blueprints, &dungeon).and_then(|d| d.hold.clone());
    if signed
        && let Some(hold) = hold
        && let Some((x, y)) = spots.next()
    {
        match state.spawn(Spawn::blueprint(&hold).at(x, y)) {
            // Spent, as the hold was where it was fixed: a sign, and no start.
            Ok(sign) => {
                state.forget::<crate::entity::Hold>(sign);
                state.give(sign, crate::entity::Left);
                state.beside().kept.met_signs.insert((dungeon, floor));
            }
            Err(err) => state.log.push(format!("The sign is lost: {err}.")),
        }
    }
}

/// The remains `actor` stands on, if any.
pub fn under(state: &GameState, actor: Entity) -> Option<Entity> {
    let at = state.part::<Position>(actor)?;
    state
        .select::<(Entity, &Position, &Remains)>()
        .iter()
        .find(|(_, pos, _)| (pos.x, pos.y) == (at.x, at.y))
        .map(|(entity, ..)| entity)
}

/// Why `actor` cannot tend remains here, in words. One check, shared by the refused input and
/// the applier.
pub(crate) fn refusal(state: &GameState, actor: Entity) -> Option<&'static str> {
    if actor != state.player() || state.kept().remains.is_none() {
        return Some("There are no remains here.");
    }
    under(state, actor)
        .is_none()
        .then_some("There are no remains here.")
}

/// `Tend` applier: takes the gear into the pack or buries the remains; either way they are
/// gone, from the floor and from what the character has pending.
pub(crate) fn tend(r: &mut Resolve<'_>, actor: Entity, choice: RemainsChoice) {
    if refusal(r.state(), actor).is_some() {
        return;
    }
    let (Some(remains), Some(fallen)) = (under(r.state(), actor), r.state().kept().remains.clone())
    else {
        return;
    };
    match choice {
        RemainsChoice::Take => {
            let mut taken = Vec::new();
            for name in &fallen.gear {
                if r.state().blueprints.id(name).is_none() {
                    continue;
                }
                if let Ok(item) = r.spawn(Spawn::blueprint(name).carried_by(actor)) {
                    let what = crate::Subject::of(r.state().reads(), item);
                    taken.push(what.noun().to_string());
                }
            }
            if fallen.tally
                && let Ok(item) =
                    r.spawn(Spawn::blueprint(crate::base::prosperity::OLD_TALLY).carried_by(actor))
            {
                let what = crate::Subject::of(r.state().reads(), item);
                taken.push(what.noun().to_string());
            }
            r.beside().log.push(if taken.is_empty() {
                format!("Nothing lasted with {}.", fallen.name)
            } else {
                format!(
                    "You take what lay with {}: {}.",
                    fallen.name,
                    taken.join(", ")
                )
            });
        }
        RemainsChoice::Bury => {
            let max = r
                .state()
                .part::<crate::entity::Health>(actor)
                .map_or(0, |health| health.max);
            crate::health::heal(r, actor, max * BURY_HEALS / 100);
            r.beside()
                .log
                .push(format!("You bury {}. It steadies you.", fallen.name));
            // The told line: the same facts, told again as they go into the ground.
            if let Some(epitaph) = &fallen.epitaph {
                let words = crate::telling::telling(&r.state().blueprints);
                let line = crate::base::telling::epitaph::tell_on(
                    epitaph,
                    words,
                    crate::telling::Occasion::Remains,
                    epitaph.seed.wrapping_add(1),
                )
                .text();
                if !line.is_empty() {
                    r.beside().log.push(line);
                }
            }
        }
    }
    r.lift(remains);
    r.drop_entity(remains);
    r.beside().kept.remains = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::legacy::{Ending, Gap, Legacy, Record};
    use crate::input::PlayerAction;
    use crate::testkit::{blueprints, last_log};
    use crate::time::take_turn;

    /// A life that died on floor 2 of the Caves with `gear`.
    fn fell(gear: &[&str]) -> Record {
        let state = crate::start::new(1, blueprints()).unwrap();
        let mut facts = crate::base::telling::Facts::default();
        facts.add(
            crate::base::telling::facts::Fact::Blow {
                by: "the goblin's blow".into(),
                amount: 4,
                who: Some("goblin".into()),
                fall: false,
                bled: false,
            },
            100,
        );
        Record {
            facts: Some(facts),
            gear: gear.iter().map(|s| s.to_string()).collect(),
            place: Place::Floor {
                dungeon: "Caves".into(),
                phase: "Stillness".into(),
                dive: 1,
                floor: 2,
            },
            ending: Ending::Died {
                by: "the goblin's blow".into(),
            },
            ..crate::base::legacy::record(&state, "Ana")
        }
    }

    /// The next character, made with one gap that keeps `survives`% of what lasts.
    fn next_of(record: Record, survives: u32, seed: u64) -> GameState {
        let legacy = Legacy {
            keep: 3,
            per: 0,
            gaps: vec![Gap {
                name: "a season".into(),
                weight: 1,
                survives,
                lesson: 50,
                journal: true,
                turn: (0, 0),
                ..Gap::default()
            }],
        };
        let data = crate::base::legacy::with_legacy(blueprints(), legacy).unwrap();
        crate::start::new_in_lineage(seed, data, Some("PitFighter"), &[record]).unwrap()
    }

    fn down_to(state: &mut GameState, floor: u32) {
        crate::dive::go(state, "Caves".into(), "Stillness".into(), 1, floor);
    }

    fn laid(state: &GameState) -> Option<(i32, i32)> {
        state
            .select::<(Entity, &Position, &Remains)>()
            .iter()
            .map(|(_, at, _)| (at.x, at.y))
            .next()
    }

    /// Down to the remains' floor and onto them.
    fn on_them(state: &mut GameState) {
        down_to(state, 2);
        let at = laid(state).expect("laid");
        let player = state.player();
        state.stand(player, at);
    }

    fn carried(state: &GameState) -> Vec<String> {
        crate::holding::carried(state.reads(), state.player())
            .into_iter()
            .filter_map(|item| state.part::<crate::entity::Made>(item).map(|m| m.0.clone()))
            .collect()
    }

    #[test]
    fn the_gap_takes_what_survives_says() {
        let gear = ["Torch"; 20];
        let all = next_of(fell(&gear), 100, 3);
        assert_eq!(all.kept().remains.as_ref().unwrap().gear.len(), 20);
        let none = next_of(fell(&gear), 0, 3);
        assert!(none.kept().remains.as_ref().unwrap().gear.is_empty());
        let some = next_of(fell(&gear), 50, 3);
        let kept = some.kept().remains.as_ref().unwrap().gear.len();
        assert!((1..20).contains(&kept), "about half lasts: {kept}");
        let fallen = some.kept().remains.clone().unwrap();
        assert_eq!((fallen.dungeon.as_str(), fallen.floor), ("Caves", 2));
    }

    #[test]
    fn a_death_at_camp_leaves_no_remains() {
        let record = Record {
            place: Place::Camp,
            ..fell(&["Torch"])
        };
        assert!(next_of(record, 100, 3).kept().remains.is_none());
    }

    #[test]
    fn remains_lie_at_their_depth_away_from_the_arrival() {
        let mut state = next_of(fell(&["Torch"]), 100, 3);
        down_to(&mut state, 1);
        assert!(laid(&state).is_none(), "not on another floor");
        down_to(&mut state, 2);
        assert_eq!(state.kept().met_remains, 1, "the lineage bot's count");
        let at = laid(&state).expect("on their floor");
        let arrival = state
            .part::<Position>(state.player())
            .map(|p| (p.x, p.y))
            .unwrap();
        assert!(
            (at.0 - arrival.0).abs().max((at.1 - arrival.1).abs()) >= AWAY,
            "{at:?} from {arrival:?}"
        );
        let looked = crate::lore::inspect(&state, at).unwrap();
        assert!(
            looked.lines.iter().any(|l| l == "The remains of Ana."),
            "{:?}",
            looked.lines
        );
        assert!(
            looked.lines.len() > 1 && !looked.lines[0].is_empty(),
            "told first: {:?}",
            looked.lines
        );
    }

    #[test]
    fn taking_puts_the_gear_in_the_pack_and_clears_them() {
        let mut state = next_of(fell(&["Torch", "Torch"]), 100, 3);
        on_them(&mut state);
        let before = carried(&state).iter().filter(|n| *n == "Torch").count();
        take_turn(&mut state, PlayerAction::Tend(RemainsChoice::Take));
        let after = carried(&state).iter().filter(|n| *n == "Torch").count();
        assert_eq!(after, before + 2);
        assert!(last_log(&state).starts_with("You take what lay with Ana"));
        assert!(laid(&state).is_none());
        assert!(state.kept().remains.is_none());
        down_to(&mut state, 2);
        assert!(laid(&state).is_none(), "gone for good");
    }

    #[test]
    fn burying_heals_tells_a_line_and_clears_them() {
        let mut state = next_of(fell(&["Torch"]), 100, 3);
        on_them(&mut state);
        let player = state.player();
        let max = state.part::<crate::entity::Health>(player).unwrap().max;
        state
            .parts::<&mut crate::entity::Health>(player)
            .unwrap()
            .current = 1;
        let logged = state.log.pushed();
        take_turn(&mut state, PlayerAction::Tend(RemainsChoice::Bury));
        let new = usize::try_from(state.log.pushed() - logged).unwrap();
        let health = *state.part::<crate::entity::Health>(player).unwrap();
        // At least the boon: the burial takes turns, and rest may add a little more.
        assert!(health.current > max * BURY_HEALS / 100, "{health:?}");
        let lines: Vec<String> = state.log.recent(new).cloned().collect();
        assert!(
            lines.iter().any(|l| l == "You bury Ana. It steadies you."),
            "{lines:?}"
        );
        assert!(lines.len() >= 2, "a told line: {lines:?}");
        assert!(
            carried(&state).iter().all(|n| n != "Torch"),
            "the gear goes down with them"
        );
        assert!(laid(&state).is_none());
        assert!(state.kept().remains.is_none());
    }

    #[test]
    fn leaving_keeps_them_for_the_next_dive_there() {
        let mut state = next_of(fell(&["Torch"]), 100, 3);
        down_to(&mut state, 2);
        assert!(laid(&state).is_some());
        down_to(&mut state, 3);
        crate::dive::go(&mut state, "Caves".into(), "Stillness".into(), 2, 2);
        assert!(laid(&state).is_some(), "there again on a later dive");
        assert!(state.kept().remains.is_some());
    }

    #[test]
    fn tending_nothing_is_refused() {
        let mut state = next_of(fell(&["Torch"]), 100, 3);
        down_to(&mut state, 2);
        let before = state.now;
        take_turn(&mut state, PlayerAction::Tend(RemainsChoice::Take));
        assert_eq!(last_log(&state), "There are no remains here.");
        assert_eq!(state.now, before);
        assert!(state.kept().remains.is_some());
    }

    #[test]
    fn a_held_landing_shows_its_spent_hold_to_the_next_character() {
        let mut first = crate::start::new(1, blueprints()).unwrap();
        first.kept_mut().held.insert(("Caves".into(), 3));
        let mut lineage = crate::base::legacy::Lineage::default();
        crate::base::legacy::end(&mut lineage, &first, "Ana");
        assert_eq!(lineage.signs, [("Caves".to_string(), 3)]);
        let mut state =
            crate::start::new_of(5, blueprints(), Some("PitFighter"), &lineage).unwrap();
        assert!(
            state.kept().held.is_empty(),
            "a hold dies with its character"
        );
        down_to(&mut state, 3);
        let signs: Vec<Entity> = state
            .select::<(Entity, &Position, &crate::entity::Made)>()
            .iter()
            .filter(|(_, _, made)| made.0 == "IronPiton")
            .map(|(entity, ..)| entity)
            .collect();
        assert_eq!(signs.len(), 1, "one sign");
        assert_eq!(state.kept().met_signs.len(), 1);
        assert!(
            !state.entity(signs[0]).unwrap().has::<crate::entity::Hold>(),
            "spent"
        );
        assert_eq!(crate::fix::starts(&state, "Caves"), vec![1], "no start");
    }
}
