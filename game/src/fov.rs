//! Sight lives in `game-base` (docs/plans/base-lift.md); its tests stay here, where `testkit` and
//! the assembled game live.

pub use game_base::fov::*;

#[cfg(test)]
mod tests {
    use rand::RngExt;

    use super::*;
    use crate::assembly::tests::map::room;
    use crate::map::{Grid, Terrain, Tile, floor_candidates};
    use crate::rng::Rngs;

    fn sees(view: &Grid<bool>, (x, y): (i32, i32)) -> bool {
        view.get(x, y) == Some(&true)
    }

    /// The test room with interior walls scattered from the seed's map
    /// stream, so each seed gives different shadows.
    fn scattered_map(seed: u64) -> Terrain {
        let mut rng = Rngs::new(seed, seed).map;
        let mut map = room();
        for _ in 0..80 {
            let x = rng.random_range(1..map.width - 1);
            let y = rng.random_range(1..map.height - 1);
            map.set(x, y, Tile::Wall);
        }
        map
    }

    #[test]
    fn tall_grass_is_seen_but_hides_what_is_past_it() {
        let mut state = crate::testkit::bare_state();
        state.board.terrain.set(3, 1, Tile::Grass);
        state.run(crate::command::Command::UpdateFov);
        assert_eq!(state.board.memory.visible.get(3, 1), Some(&true));
        assert_eq!(state.board.memory.visible.get(5, 1), Some(&false));
    }

    #[test]
    fn visibility_between_floor_tiles_is_symmetric() {
        for seed in 0..6 {
            let map = scattered_map(seed);
            let floors = floor_candidates(&map, &[]);
            let views: Vec<_> = floors.iter().map(|&at| compute(&map, at, RADIUS)).collect();
            let mut hidden_pairs = 0;
            for (i, &a) in floors.iter().enumerate() {
                for (j, &b) in floors.iter().enumerate().skip(i + 1) {
                    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
                    if dx * dx + dy * dy > RADIUS * RADIUS {
                        continue;
                    }
                    let (a_sees_b, b_sees_a) = (sees(&views[i], b), sees(&views[j], a));
                    assert_eq!(a_sees_b, b_sees_a, "seed {seed}: {a:?} <-> {b:?}");
                    hidden_pairs += usize::from(!a_sees_b);
                }
            }
            assert!(hidden_pairs > 0, "seed {seed}: the walls shadow something");
        }
    }

    /// An 11×11 walled room, viewer in the middle, one pillar two tiles
    /// north of it.
    fn pillar_room() -> (Terrain, (i32, i32)) {
        let mut map = Grid::new(11, 11, Tile::Floor);
        for i in 0..11 {
            for (x, y) in [(i, 0), (i, 10), (0, i), (10, i)] {
                map.set(x, y, Tile::Wall);
            }
        }
        map.set(5, 3, Tile::Wall);
        (map, (5, 5))
    }

    #[test]
    fn a_pillar_shadows_the_tiles_behind_it() {
        let (map, origin) = pillar_room();
        let view = compute(&map, origin, RADIUS);
        assert!(sees(&view, (5, 4)));
        assert!(sees(&view, (5, 3)), "the pillar itself");
        for behind in [(5, 2), (5, 1), (5, 0)] {
            assert!(!sees(&view, behind), "{behind:?}");
        }
        assert!(sees(&view, (4, 1)), "beside the shadow");
    }

    #[test]
    fn walls_bounding_the_view_are_visible() {
        let (map, origin) = pillar_room();
        let view = compute(&map, origin, RADIUS);
        for wall in [(0, 5), (10, 5), (5, 10), (0, 0), (10, 10), (2, 0)] {
            assert!(sees(&view, wall), "{wall:?}");
        }
        assert!(!sees(&view, (-1, 5)), "nothing off the map");
    }

    #[test]
    fn the_sight_radius_is_circular() {
        let map = Grid::new(30, 30, Tile::Floor);
        let view = compute(&map, (10, 10), RADIUS);
        assert!(sees(&view, (10 + RADIUS, 10)));
        assert!(!sees(&view, (11 + RADIUS, 10)));
        // Chebyshev 6, but 6² + 6² > 8².
        assert!(!sees(&view, (16, 16)));
        assert!(sees(&view, (15, 15)));
    }
}
