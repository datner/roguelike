use crate::base::map::*;
use crate::rng::Rngs;

/// A hand-built 40×20 room: walled border and a short interior wall at
/// x = 8, y = 3..6. Tests that aren't about generation use this, so
/// generator tuning can't break them.
pub(crate) fn room() -> Terrain {
    let (width, height) = (40, 20);
    let mut grid = Grid::new(width, height, Tile::Floor);
    for x in 0..width {
        grid.set(x, 0, Tile::Wall);
        grid.set(x, height - 1, Tile::Wall);
    }
    for y in 0..height {
        grid.set(0, y, Tile::Wall);
        grid.set(width - 1, y, Tile::Wall);
    }
    for y in 3..6 {
        grid.set(8, y, Tile::Wall);
    }
    grid
}

#[test]
fn the_player_sees_through_a_slit_but_never_walks_onto_one() {
    use crate::command::{Command, Move};
    let mut state = crate::testkit::bare_state();
    state.board.terrain.set(2, 1, Tile::Slit);
    state.run(Command::UpdateFov);
    assert_eq!(state.board.memory.visible.get(5, 1), Some(&true));
    state.run(Command::from(Move {
        actor: state.player(),
        dir: crate::Dir::E,
    }));
    let at = state
        .part::<crate::base::entity::Position>(state.player())
        .unwrap();
    assert_eq!((at.x, at.y), (1, 1));
}

#[test]
fn an_arrow_loosed_across_a_slit_lands_beyond_it() {
    let mut state = crate::testkit::bare_state();
    state.board.terrain.set(3, 1, Tile::Slit);
    let flight = crate::ranged::flight(&state, state.player(), (1, 1), (6, 1), 8);
    assert_eq!((flight.landing, flight.hit), ((6, 1), None));
}

#[test]
fn a_creature_paths_round_a_slit() {
    use crate::base::spawn::Spawn;
    let mut state = crate::testkit::bare_state();
    for y in 1..=2 {
        state.board.terrain.set(3, y, Tile::Slit);
    }
    assert!(!Tile::is_way(state.board.terrain.get(3, 1)));
    let goblin = state.spawn(Spawn::blueprint("Goblin").at(4, 1)).unwrap();
    let from = crate::base::entity::Position { x: 4, y: 1 };
    let dir = crate::ai::path_step(&state, goblin, from, (2, 1)).expect("a way round");
    let (dx, dy) = dir.delta();
    assert_ne!(
        state.board.terrain.get(from.x + dx, from.y + dy),
        Some(&Tile::Slit)
    );
}

#[test]
fn a_rope_is_open_ground() {
    assert!(Tile::is_open(Some(&Tile::Rope)));
}

#[test]
fn grid_get_set_respects_bounds() {
    let mut grid = Grid::new(3, 2, Tile::Floor);
    grid.set(2, 1, Tile::Wall);
    assert_eq!(grid.get(2, 1), Some(&Tile::Wall));
    assert_eq!(grid.get(0, 0), Some(&Tile::Floor));
    assert_eq!(grid.get(3, 0), None);
    assert_eq!(grid.get(-1, 0), None);
}

#[test]
fn same_seed_produces_same_spawn_position() {
    let grid = room();
    let pos_a = choose_spawn_position(&grid, &[], (1, 1), 0, &mut Rngs::new(7, 7).spawn);
    let pos_b = choose_spawn_position(&grid, &[], (1, 1), 0, &mut Rngs::new(7, 7).spawn);
    assert_eq!(pos_a, pos_b);
}

#[test]
fn spawn_positions_are_free_floor_tiles_far_enough_away() {
    let grid = room();
    let mut occupied = vec![(1, 1)];
    let mut rng = Rngs::new(1, 1).spawn;
    while let Some(pos) = choose_spawn_position(&grid, &occupied, (1, 1), 10, &mut rng) {
        assert_eq!(grid.get(pos.0, pos.1), Some(&Tile::Floor));
        assert!(!occupied.contains(&pos));
        assert!(pos.0 >= 11 || pos.1 >= 11, "{pos:?} is too close");
        occupied.push(pos);
    }
    let far = floor_candidates(&grid, &[])
        .into_iter()
        .filter(|&(x, y)| x >= 11 || y >= 11)
        .count();
    assert_eq!(occupied.len() - 1, far);
}
