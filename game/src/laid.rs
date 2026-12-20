//! Laid things (docs/plans/finds.md): what a broken tool leaves on the ground
//! (`Lays`), how long it stays (`Lasts`, ADR 0006) and what it does to sight
//! (`Obscures`, read by `fov::update`).

use hecs::Entity;

use crate::entity::{Area, Hazard, Lasts, Lays, Obscures, Position, Shape};
use crate::map::{Grid, Tile};
use crate::spawn::Spawn;
use crate::state::GameState;

/// The ground a `Shatters` item's `Area` covers where it breaks at `at`: the
/// same disc its burst catches (`spell::blast_cover`).
pub(crate) fn ground(state: &GameState, area: Area, at: (i32, i32)) -> Vec<(i32, i32)> {
    let radius = match area.shape {
        Shape::Burst { radius } | Shape::Nova { radius } => radius,
        Shape::Cone | Shape::Beam => 0,
    };
    crate::area::tiles(&state.map, Shape::Burst { radius }, at, at, 0)
}

/// What `item` lays where it breaks, and over which `Area`: both or nothing.
pub(crate) fn lays_of(state: &GameState, item: Entity) -> Option<(String, Area)> {
    let lays = state.part::<Lays>(item)?.0.clone();
    let area = *state.part::<Area>(item)?;
    Some((lays, area))
}

/// Spawns one `blueprint` on each tile of `area` round `at` that is open and
/// holds no blocking thing, in footprint order. Called from `Land`'s Do.
/// `lay` through the applier's capability.
pub(crate) fn lay_resolve(
    r: &mut crate::base::resolve::Resolve<'_>,
    blueprint: &str,
    area: Area,
    at: (i32, i32),
) {
    for (x, y) in covered(r.state(), area, at) {
        let _ = r.spawn(Spawn::blueprint(blueprint).at(x, y));
    }
}

/// The tiles `lay` fills: `ground` less what is shut or blocked. The aim
/// preview marks these, so it and the laying agree.
pub(crate) fn covered(state: &GameState, area: Area, at: (i32, i32)) -> Vec<(i32, i32)> {
    ground(state, area, at)
        .into_iter()
        .filter(|&(x, y)| {
            Tile::is_open(state.map.get(x, y)) && !crate::command::thing_blocks(state, (x, y))
        })
        .collect()
}

/// A new thing's `Lasts` starts `now`, set in `builder` before it exists (`GameState::spawn`);
/// returns its end, for `spawn` to schedule `Timer::LastOut` once the entity does.
pub(crate) fn start(
    builder: &mut hecs::EntityBuilder,
    now: crate::time::Tick,
) -> Option<crate::time::Tick> {
    let lasts = builder.get_mut::<&mut Lasts>()?;
    lasts.start = now;
    Some(lasts.end())
}

/// `LastOut`'s Do: despawns `thing` once its `Lasts` has run out; a no-op
/// when it is gone or still lasts (a stale timer).
pub(crate) fn last_out(r: &mut crate::base::resolve::Resolve<'_>, thing: Entity) {
    use crate::base::resolve::Mutate;
    let lasts = r.state().part::<Lasts>(thing).map(|lasts| *lasts);
    if lasts.is_some_and(|lasts| !lasts.is_active(r.state().now)) {
        r.drop_entity(thing);
    }
}

/// Turns left before `thing`'s `Lasts` runs out, rounded up; `None` without one.
pub(crate) fn turns_left(state: &GameState, thing: Entity) -> Option<u64> {
    let lasts = *state.part::<Lasts>(thing)?;
    let ticks = lasts.end().since(state.now);
    Some(ticks.div_ceil(crate::cost::TICKS_PER_TURN))
}

/// The tiles that block sight for now (an active `Obscures` thing on them);
/// `None` when there are none, so a floor without smoke costs no grid.
pub(crate) fn obscured(state: &GameState) -> Option<Grid<bool>> {
    let mut grid: Option<Grid<bool>> = None;
    for (pos, _, lasts) in state
        .reads()
        .select::<(&Position, &Obscures, Option<&Lasts>)>()
        .iter()
    {
        if lasts.is_some_and(|lasts| !lasts.is_active(state.now)) {
            continue;
        }
        grid.get_or_insert_with(|| Grid::new(state.map.width, state.map.height, false))
            .set(pos.x, pos.y, true);
    }
    grid
}

/// A `Hazard` strikes whoever steps onto its tile, from where it lies
/// (`Reach::Place`) and without a roll, as a spell does (`MeansId::SPELL`);
/// with `opens`, the mover is left off balance. Only a step is heard here: a
/// shove (`relocate`) is no `Move`.
pub(crate) fn register(registry: &mut crate::event::EventRegistry) {
    registry.on::<crate::action::Done<crate::command::Move>, Hazard>(
        crate::prio::HAZARD,
        crate::event::Side::On,
        |ctx, hazard, ev| {
            if let crate::action::Exit::Did(_) = ev.exit {
                let (trap, mover) = (ctx.holder, ev.verb.actor);
                let dice = crate::combat::Dice {
                    min: hazard.min,
                    max: hazard.max,
                    bonus: 0,
                    types: hazard.types,
                    weapon: None,
                    level: 0,
                    accuracy: 0,
                    steady: None,
                    point_blank: false,
                    snap: false,
                    aimed: false,
                    spends: 0,
                };
                ctx.out.react(
                    crate::strike::Strike {
                        reach: crate::action::Reach::Place,
                        means: crate::means::MeansId::SPELL,
                        ..crate::strike::Strike::of(trap, mover, dice)
                    }
                    .into(),
                );
                if hazard.opens
                    && let Some(reeling) = ctx.blueprints.id("OffBalance")
                {
                    // A reaction after the strike's, so the strike does not
                    // spend the opening it leaves.
                    ctx.out.react(
                        crate::verbs::ApplyEffect {
                            target: mover,
                            blueprint: reeling,
                            giver: None,
                        }
                        .into(),
                    );
                }
            }
            std::ops::ControlFlow::Continue(ev)
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::bare_state;
    use crate::testkit::thing;
    use crate::time::Tick;

    /// Smoke lasting `turns` turns from now at `at`.
    fn smoke(state: &mut GameState, at: (i32, i32), turns: u64) -> Entity {
        thing("smoke")
            .with(Obscures)
            .with(Lasts {
                start: Tick(0),
                duration: turns * crate::cost::TICKS_PER_TURN,
            })
            .at(at.0, at.1)
            .make(state)
    }

    fn sees(state: &GameState, at: (i32, i32)) -> bool {
        state.memory.visible.get(at.0, at.1) == Some(&true)
    }

    #[test]
    fn smoke_is_seen_but_not_what_lies_behind_it() {
        let mut state = bare_state();
        crate::fov::update(&mut state);
        assert!(sees(&state, (5, 1)), "the room is open before the smoke");
        smoke(&mut state, (2, 1), 5);
        crate::fov::update(&mut state);
        assert!(sees(&state, (2, 1)), "the smoke itself is seen");
        assert!(!sees(&state, (5, 1)), "nothing is seen through it");
    }

    /// An archer behind the smoke stands on ground the player cannot see, and
    /// creatures see the player through that same view (ADR 0007).
    #[test]
    fn an_archer_behind_smoke_does_not_see_the_player_until_it_lasts_out() {
        let mut state = bare_state();
        let archer = thing("archer")
            .health(10)
            .hostile()
            .at(5, 1)
            .make(&mut state);
        let puff = smoke(&mut state, (3, 1), 2);
        crate::fov::update(&mut state);
        assert!(!crate::ai::can_see_player(&state.sight(), archer));
        state.now = Tick(crate::cost::TICKS_PER_TURN);
        state.run(crate::verbs::LastOut(puff).into());
        assert!(
            state.reads().entity(puff).is_some(),
            "still lasting: a stale timer is a no-op"
        );
        assert_eq!(turns_left(&state, puff), Some(1));
        state.now = Tick(2 * crate::cost::TICKS_PER_TURN);
        state.run(crate::verbs::LastOut(puff).into());
        assert!(state.reads().entity(puff).is_none(), "it lasts out");
        crate::fov::update(&mut state);
        assert!(crate::ai::can_see_player(&state.sight(), archer));
    }

    /// The shipped smoke pot in the player's pack, in the hand-built room.
    fn pot_state() -> (GameState, crate::ItemRef) {
        let blueprints = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::tests::bare_state_with(blueprints);
        let player = state.player;
        let pot = state
            .spawn(Spawn::blueprint("SmokePot").carried_by(player))
            .unwrap();
        let item = crate::ItemRef::of(state.reads(), pot).unwrap();
        (state, item)
    }

    fn smoke_tiles(state: &GameState) -> Vec<(i32, i32)> {
        let mut tiles: Vec<(i32, i32)> = state
            .reads()
            .select::<(&Position, &Obscures)>()
            .iter()
            .map(|(at, _)| (at.x, at.y))
            .collect();
        tiles.sort_unstable();
        tiles
    }

    fn throw_pot(state: &mut GameState, item: crate::ItemRef, at: (i32, i32)) {
        let held = crate::view::held(state);
        let pot = item.find(state.reads(), &held).unwrap();
        state.run(
            crate::ranged::Throw {
                actor: state.player,
                item: pot,
                at,
            }
            .into(),
        );
    }

    #[test]
    fn a_thrown_smoke_pot_lays_smoke_where_the_preview_marked() {
        let (mut state, item) = pot_state();
        let at = (6, 1);
        let aim = crate::aim::aim(&state, crate::aim::Shot::Throw(item), at).unwrap();
        assert!(
            !aim.ground.area.is_empty(),
            "the preview marks the smoke's disc"
        );
        throw_pot(&mut state, item, at);
        let mut marked = aim.ground.area.clone();
        marked.sort_unstable();
        assert_eq!(smoke_tiles(&state), marked);
    }

    #[test]
    fn the_same_seed_lays_the_same_smoke() {
        let lay_one = || {
            let (mut state, item) = pot_state();
            throw_pot(&mut state, item, (6, 1));
            (smoke_tiles(&state), state.timers.next_due())
        };
        assert_eq!(lay_one(), lay_one());
        assert!(!lay_one().0.is_empty());
    }

    /// The shipped bag of caltrops in the player's pack, shipped content.
    fn bag_state() -> (GameState, crate::ItemRef) {
        let blueprints = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::tests::bare_state_with(blueprints);
        let player = state.player;
        let bag = state
            .spawn(Spawn::blueprint("CaltropBag").carried_by(player))
            .unwrap();
        let item = crate::ItemRef::of(state.reads(), bag).unwrap();
        (state, item)
    }

    fn caltrop_tiles(state: &GameState) -> Vec<(i32, i32)> {
        let mut tiles: Vec<(i32, i32)> = state
            .reads()
            .select::<(&Position, &Hazard)>()
            .iter()
            .map(|(at, _)| (at.x, at.y))
            .collect();
        tiles.sort_unstable();
        tiles
    }

    #[test]
    fn a_bag_lays_caltrops_on_the_nine_open_tiles() {
        let (mut state, item) = bag_state();
        // Within the bag's throw range of the player at (1, 1).
        throw_pot(&mut state, item, (4, 3));
        let nine: Vec<(i32, i32)> = (3..=5).flat_map(|x| (2..=4).map(move |y| (x, y))).collect();
        assert_eq!(caltrop_tiles(&state), nine);
    }

    #[test]
    fn a_bag_lays_none_on_a_wall_or_a_boulder() {
        let (mut state, item) = bag_state();
        thing("boulder")
            .with(crate::entity::BlocksMovement)
            .at(4, 1)
            .make(&mut state);
        // Row 0 is wall: of the nine tiles round (3, 1), three are wall and
        // one holds the boulder.
        throw_pot(&mut state, item, (3, 1));
        assert_eq!(
            caltrop_tiles(&state),
            [(2, 1), (2, 2), (3, 1), (3, 2), (4, 2)]
        );
    }

    fn goblin_at_caltrops() -> (GameState, Entity) {
        let blueprints = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::tests::bare_state_with(blueprints);
        state.spawn(Spawn::blueprint("Caltrops").at(3, 1)).unwrap();
        let goblin = thing("goblin")
            .health(100)
            .hostile()
            .at(2, 1)
            .make(&mut state);
        (state, goblin)
    }

    fn health_of(state: &GameState, who: Entity) -> i32 {
        state.part::<crate::entity::Health>(who).unwrap().current
    }

    #[test]
    fn a_goblin_that_steps_onto_caltrops_is_hurt_and_off_balance() {
        let (mut state, goblin) = goblin_at_caltrops();
        state.run(
            crate::command::Move {
                actor: goblin,
                dir: crate::input::Dir::E,
            }
            .into(),
        );
        assert!(health_of(&state, goblin) < 100, "the caltrops hurt it");
        assert!(
            !crate::effect::openings(state.reads(), goblin, state.now).is_empty(),
            "and it is off balance"
        );
    }

    #[test]
    fn a_goblin_shoved_onto_caltrops_is_not_hurt() {
        let (mut state, goblin) = goblin_at_caltrops();
        state.run(
            crate::verbs::Ride {
                actor: state.player,
                target: goblin,
                rider: crate::entity::Rider::Shove { tiles: 1 },
            }
            .into(),
        );
        let at = *state.part::<Position>(goblin).unwrap();
        assert_eq!((at.x, at.y), (3, 1), "it was shoved onto them");
        assert_eq!(health_of(&state, goblin), 100);
    }

    #[test]
    fn looking_at_a_patch_of_caltrops_says_it_hurts() {
        let blueprints = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
        let mut state = crate::state::tests::bare_state_with(blueprints);
        state.spawn(Spawn::blueprint("Caltrops").at(3, 1)).unwrap();
        let seen = crate::lore::inspect(&state, (3, 1)).unwrap();
        assert!(
            seen.lines.iter().any(|line| line.contains("hurts")),
            "{:?}",
            seen.lines
        );
    }

    #[test]
    fn spawning_a_lasting_thing_schedules_its_end() {
        let mut state = bare_state();
        state.now = Tick(50);
        let puff = smoke(&mut state, (3, 1), 1);
        let lasts = *state.part::<Lasts>(puff).unwrap();
        assert_eq!(lasts.start, Tick(50));
        assert_eq!(state.timers.next_due(), Some(lasts.end()));
    }
}
