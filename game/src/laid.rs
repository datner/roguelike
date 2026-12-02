//! Laid things (docs/plans/finds.md): what a broken tool leaves on the ground
//! (`Lays`), how long it stays (`Lasts`, ADR 0006) and what it does to sight
//! (`Obscures`, read by `fov::update`).

use hecs::Entity;

use crate::entity::{Area, Lasts, Lays, Obscures, Position, Shape};
use crate::map::{Grid, Tile};
use crate::spawn::Spawn;
use crate::state::GameState;
use crate::time::Timer;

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
    let lays = state.world.get::<&Lays>(item).ok()?.0.clone();
    let area = *state.world.get::<&Area>(item).ok()?;
    Some((lays, area))
}

/// Spawns one `blueprint` on each tile of `area` round `at` that is open and
/// holds no blocking thing, in footprint order. Called from `Land`'s Do.
pub(crate) fn lay(state: &mut GameState, blueprint: &str, area: Area, at: (i32, i32)) {
    for (x, y) in covered(state, area, at) {
        let _ = state.spawn(Spawn::blueprint(blueprint).at(x, y));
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

/// A new thing's `Lasts` starts now, and its end is scheduled (`spawn`).
pub(crate) fn start(state: &mut GameState, entity: Entity) {
    let now = state.now;
    let end = {
        let Ok(mut lasts) = state.world.get::<&mut Lasts>(entity) else {
            return;
        };
        lasts.start = now;
        lasts.end()
    };
    state.timers.schedule(end, Timer::LastOut(entity));
}

/// `LastOut`'s Do: despawns `thing` once its `Lasts` has run out; a no-op
/// when it is gone or still lasts (a stale timer).
pub(crate) fn last_out(state: &mut GameState, thing: Entity) {
    let lasts = state.world.get::<&Lasts>(thing).ok().map(|lasts| *lasts);
    if lasts.is_some_and(|lasts| !lasts.is_active(state.now)) {
        let _ = state.world.despawn(thing);
    }
}

/// Turns left before `thing`'s `Lasts` runs out, rounded up; `None` without one.
pub(crate) fn turns_left(state: &GameState, thing: Entity) -> Option<u64> {
    let lasts = *state.world.get::<&Lasts>(thing).ok()?;
    let ticks = lasts.end().since(state.now);
    Some(ticks.div_ceil(crate::cost::TICKS_PER_TURN))
}

/// The tiles that block sight for now (an active `Obscures` thing on them);
/// `None` when there are none, so a floor without smoke costs no grid.
pub(crate) fn obscured(state: &GameState) -> Option<Grid<bool>> {
    let mut grid: Option<Grid<bool>> = None;
    for (pos, _, lasts) in state
        .world
        .query::<(&Position, &Obscures, Option<&Lasts>)>()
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
        state.visible.get(at.0, at.1) == Some(&true)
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
        last_out(&mut state, puff);
        assert!(
            state.world.contains(puff),
            "still lasting: a stale timer is a no-op"
        );
        assert_eq!(turns_left(&state, puff), Some(1));
        state.now = Tick(2 * crate::cost::TICKS_PER_TURN);
        state.run(crate::verbs::LastOut(puff).into());
        assert!(!state.world.contains(puff), "it lasts out");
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
        let item = crate::ItemRef::of(&state.world, pot).unwrap();
        (state, item)
    }

    fn smoke_tiles(state: &GameState) -> Vec<(i32, i32)> {
        let mut tiles: Vec<(i32, i32)> = state
            .world
            .query::<(&Position, &Obscures)>()
            .iter()
            .map(|(at, _)| (at.x, at.y))
            .collect();
        tiles.sort_unstable();
        tiles
    }

    fn throw_pot(state: &mut GameState, item: crate::ItemRef, at: (i32, i32)) {
        let held = crate::view::held(state);
        let pot = item.find(&state.world, &held).unwrap();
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
        assert!(!aim.area.is_empty(), "the preview marks the smoke's disc");
        throw_pot(&mut state, item, at);
        let mut marked = aim.area.clone();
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

    #[test]
    fn spawning_a_lasting_thing_schedules_its_end() {
        let mut state = bare_state();
        state.now = Tick(50);
        let puff = smoke(&mut state, (3, 1), 1);
        let lasts = *state.world.get::<&Lasts>(puff).unwrap();
        assert_eq!(lasts.start, Tick(50));
        assert_eq!(state.timers.next_due(), Some(lasts.end()));
    }
}
