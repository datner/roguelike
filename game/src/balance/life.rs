//! One whole life of the competent bot, from a lineage and back into it (docs/plans/lineage-first.md,
//! slice 6): dive, come home from a landing, fix the holds it finds, dive again deeper, until it
//! dies or has had its dives. The bench plays several in a row through `legacy::end`.

use super::floors::{CAMP_STEPS, enter_at, floor};
use super::*;
use crate::dive::Place;
use crate::explore::{ExploreItems, travel_step};
use crate::input::PlayerAction;
use crate::legacy::Lineage;
use crate::rest::{rest_refusal, rest_step};
use crate::time::take_turn;

/// The most dives a life takes before the bot gives it up at camp: the GDD's full life is 8-15.
const DIVES: u32 = 8;
/// The most goes at walking to a tile, fights between them included.
const WALKS: u32 = 200;

/// What one life met of what earlier ones left, and how it went.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LifeRun {
    pub dives: u32,
    pub homecomings: u32,
    pub died: bool,
    /// The deepest floor it stood on.
    pub deepest: u32,
    /// It reached the depth where the last life's remains lay.
    pub met_remains: bool,
    /// The last life's spent holds it reached.
    pub met_signs: u32,
    /// Dives it began on a landing it had fixed.
    pub held_starts: u32,
}

/// Lives one life of `build` in `dungeon` on `seed`, begun from `lineage` (its records, camp,
/// purse and signs), and ends it into `lineage` under `name`.
pub fn life(
    blueprints: &Blueprints,
    (build, level): (&Build, Level),
    dungeon: &str,
    seed: u64,
    name: &str,
    lineage: &mut Lineage,
) -> Result<LifeRun, String> {
    let fail = |err: String| format!("{name}: {err}");
    let mut state =
        crate::start::new_of(seed, blueprints.clone(), build.origin.as_deref(), lineage)
            .map_err(|err| fail(err.to_string()))?;
    dress(&mut state, build, level).map_err(fail)?;
    state.explore_items = ExploreItems::PickUp;
    let found = crate::dungeon::dungeon(blueprints, dungeon)
        .ok_or_else(|| fail(format!("unknown dungeon {dungeon:?}")))?
        .clone();
    // The first landing below `from`.
    let landing_below = |from: u32| {
        (from + 1..=found.floors)
            .find(|&floor| found.is_landing(floor))
            .unwrap_or(found.floors)
    };
    let mut run = LifeRun::default();
    let mut target = landing_below(1);
    'life: while run.dives < DIVES {
        rest_up(&mut state);
        let start = crate::fix::starts(&state, dungeon)
            .last()
            .copied()
            .unwrap_or(1);
        if start >= target {
            target = landing_below(start);
        }
        enter_at(&mut state, dungeon, start).map_err(fail)?;
        run.dives += 1;
        run.held_starts += u32::from(start > 1);
        loop {
            let (_, end) = floor(&mut state, build);
            let Place::Floor { floor: at, .. } = state.place else {
                return Err(fail("the bot left the dungeon unasked".into()));
            };
            run.deepest = run.deepest.max(at);
            if matches!(end, Some(End::Died | End::Stuck)) {
                break 'life;
            }
            let bottom = found.is_bottom(at);
            if found.is_landing(at) {
                let home = bottom || at >= target;
                let hold = (!bottom && !state.kept().held.contains(&(dungeon.to_string(), at)))
                    .then(|| carried_hold(&state))
                    .flatten();
                if home || hold.is_some() {
                    let down = position(&state, state.player());
                    if !walk(&mut state, build, Tile::StairsUp) {
                        break 'life;
                    }
                    if let Some(item) = hold {
                        let actor = state.player();
                        time::submit(&mut state, Command::from(crate::verbs::Fix { actor, item }));
                    }
                    if home {
                        take_turn(&mut state, PlayerAction::Ascend);
                        if state.place != Place::Camp {
                            return Err(fail("the stairs up did not lead home".into()));
                        }
                        run.homecomings += 1;
                        target = landing_below(target);
                        break;
                    }
                    if down.is_some() && !walk(&mut state, build, Tile::StairsDown) {
                        break 'life;
                    }
                }
            }
            take_turn(&mut state, PlayerAction::Descend);
        }
    }
    run.died = state.fate.over;
    run.met_remains = state.kept().met_remains > 0;
    run.met_signs = u32::try_from(state.kept().met_signs.len()).map_err(|err| err.to_string())?;
    crate::legacy::end(lineage, &state, name);
    // The camp the life grew is the lineage's, as a front's `bury` keeps it.
    lineage.camp = crate::camp::layout(&state);
    Ok(run)
}

/// Rests in camp until whole, as a person would before going down again.
fn rest_up(state: &mut GameState) {
    for _ in 0..CAMP_STEPS {
        let whole = state
            .part::<crate::entity::Health>(state.player())
            .is_none_or(|health| health.current >= health.max);
        if whole || rest_refusal(state).is_some() {
            return;
        }
        rest_step(state);
    }
}

/// A hold in the player's pack, if there is one.
fn carried_hold(state: &GameState) -> Option<Entity> {
    crate::holding::carried(state.reads(), state.player())
        .into_iter()
        .find(|&item| state.part::<crate::entity::Hold>(item).is_some())
}

/// Walks to the floor's `tile` (its stairs), fighting what stands in the way. Whether it got
/// there.
fn walk(state: &mut GameState, build: &Build, tile: Tile) -> bool {
    let terrain = &state.board.terrain;
    let Some(to) = (0..terrain.height)
        .flat_map(|y| (0..terrain.width).map(move |x| (x, y)))
        .find(|&(x, y)| terrain.get(x, y) == Some(&tile))
    else {
        return false;
    };
    for _ in 0..WALKS {
        if state.fate.over {
            return false;
        }
        if position(state, state.player()) == Some(to) {
            return true;
        }
        let before = state.now;
        if !travel_step(state, to) && state.now == before {
            floor(state, build);
        }
        fx::take_fx(state);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Caves cut down to four small floors, each a way-landing with a hold lying on it and only
    /// the last with foes, more than a starting hero can beat. A life there goes the same way in a
    /// fraction of the steps: it fixes holds, comes home, starts from them, and dies at the bottom.
    fn short_caves() -> Blueprints {
        use crate::dungeon::{Amount, Encounter, Scatter};
        let mut caves = crate::dungeon::dungeon(&crate::testkit::blueprints(), "Caves")
            .unwrap()
            .clone();
        (caves.floors, caves.landing_every) = (4, 1);
        for amount in [
            &mut caves.chasms,
            &mut caves.water,
            &mut caves.grass,
            &mut caves.rubble,
            &mut caves.barricades,
            &mut caves.boulders,
            &mut caves.figures,
            &mut caves.vaults,
        ] {
            *amount = Amount::Flat(0);
        }
        caves.approach_stairs = 0;
        caves.fixtures.clear();
        caves.encounters = vec![Encounter {
            bottom: true,
            ..Encounter::of(&[("Goblin", 8)], 1)
        }];
        caves.items = vec![Scatter {
            count: Amount::Flat(1),
            phases: Vec::new(),
            blueprint: caves.hold.clone(),
            bottom: false,
        }];
        let mut dungeons: std::collections::BTreeMap<_, _> =
            crate::dungeon::all(&crate::testkit::blueprints())
                .map(|(key, dungeon)| (key.to_string(), dungeon.clone()))
                .collect();
        dungeons.insert("Caves".into(), caves);
        // Unchecked: no shipped dungeon may be this bare.
        let mut content = crate::testkit::blueprints();
        content.insert_table(crate::dungeon::Dungeons(dungeons));
        crate::testkit::with_small_floors(content, (30, 16))
    }

    /// The shipped bot dies before the hold's floor, so nothing else drives the fix, the held
    /// start or the sign.
    #[test]
    fn a_lineage_fixes_holds_and_starts_from_them() {
        let data = short_caves();
        let build: Build = ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
            .from_str(include_str!("../../../bench/builds/sabre_competent.ron"))
            .unwrap();
        let mut lineage = Lineage::default();
        let mut live = |name: &str| {
            let hero = (&build, Level::Start);
            life(&data, hero, "Caves", 1, name, &mut lineage).unwrap()
        };
        let first = live("Ana");
        assert!(first.homecomings > 0, "it comes home: {first:?}");
        assert!(
            first.held_starts > 0,
            "it starts on a held landing: {first:?}"
        );
        assert!(first.died && first.deepest == 4, "{first:?}");
        let heir = live("Bo");
        assert!(heir.met_remains, "the heir reaches the remains: {heir:?}");
        assert!(heir.met_signs > 0, "and the fixed holds: {heir:?}");
        assert!(!lineage.signs.is_empty(), "it leaves its own behind it");
    }
}
