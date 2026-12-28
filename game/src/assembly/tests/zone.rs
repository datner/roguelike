use crate::base::curve::Amount;
use crate::base::zone::*;
use crate::map::{Grid, Terrain, Tile, floor_candidates};
use crate::rng::stream;
use rand_pcg::Pcg64;

fn corridor() -> Terrain {
    let mut terrain = Grid::new(12, 3, Tile::Wall);
    for x in 1..11 {
        terrain.set(x, 1, Tile::Floor);
    }
    terrain
}

#[test]
fn stairs_up_stand_beside_the_stairs_down() {
    let mut terrain = corridor();
    terrain.set(10, 1, Tile::StairsDown);
    assert_eq!(
        place_stairs_up(&mut terrain, (1, 1), Some((10, 1)), &[]),
        (8, 1)
    );
    assert_eq!(terrain.get(8, 1), Some(&Tile::StairsUp));
}

#[test]
fn stairs_up_on_the_bottom_are_farthest() {
    let mut terrain = corridor();
    assert_eq!(place_stairs_up(&mut terrain, (1, 1), None, &[]), (10, 1));
}

#[test]
fn stairs_up_keep_off_a_vault() {
    let mut terrain = corridor();
    terrain.set(10, 1, Tile::StairsDown);
    assert_eq!(
        place_stairs_up(&mut terrain, (1, 1), Some((10, 1)), &[(8, 1)]),
        (7, 1)
    );
}

#[test]
fn stairs_up_fall_back_to_the_arrival() {
    let mut lone = Grid::new(3, 3, Tile::Wall);
    lone.set(1, 1, Tile::Floor);
    assert_eq!(place_stairs_up(&mut lone, (1, 1), None, &[]), (1, 1));
    assert_eq!(lone.get(1, 1), Some(&Tile::StairsUp));
}

#[test]
fn the_stairs_down_are_the_farthest_floor_from_the_start() {
    let mut terrain = Grid::new(7, 3, Tile::Wall);
    for x in 1..6 {
        terrain.set(x, 1, Tile::Floor);
    }
    assert_eq!(place_stairs_down(&mut terrain, (2, 1)), Some((5, 1)));
    assert_eq!(terrain.get(5, 1), Some(&Tile::StairsDown));

    let mut lone = Grid::new(3, 3, Tile::Wall);
    lone.set(1, 1, Tile::Floor);
    assert_eq!(place_stairs_down(&mut lone, (1, 1)), None);
    assert_eq!(lone.get(1, 1), Some(&Tile::Floor));
}

fn warren_cave(warren: u32) -> CaveParams {
    CaveParams {
        wall_chance: Amount::Flat(52),
        warren: Amount::Flat(warren),
        ..test_cave()
    }
}

#[test]
fn a_warren_is_one_region() {
    for warren in 1..=6 {
        for seed in crate::testkit::seeds(2, 20) {
            let (terrain, _) = generate_cave(seed, &warren_cave(warren), 1);
            let arrival = start_position(&terrain).unwrap();
            let mut with_stairs = terrain.clone();
            let stairs = place_stairs_down(&mut with_stairs, arrival);
            let mut seen = Grid::new(terrain.width, terrain.height, false);
            let reached = region(&terrain, arrival, &mut seen);
            assert_eq!(
                reached.len(),
                floor_candidates(&terrain, &[]).len(),
                "warren {warren} seed {seed}"
            );
            assert!(stairs.is_none_or(|at| reached.contains(&at)));
        }
    }
}

#[test]
fn a_cave_with_no_warren_is_the_cave_it_was() {
    let absent = ron::from_str::<CaveParams>(
        "(wall_chance: 52, iterations: 5, wall_birth: 5, wall_survival: 4, min_floor_fraction: 0.35)",
    )
    .unwrap();
    let zero = CaveParams {
        warren: Amount::Flat(0),
        ..absent.clone()
    };
    for seed in 0..10 {
        let (a, rng_a) = generate_cave(seed, &absent, 1);
        let (b, rng_b) = generate_cave(seed, &zero, 1);
        assert_eq!(a.cells(), b.cells());
        assert_eq!(rng_a, rng_b);
    }
}

fn mirrored(mirror: u32) -> CaveParams {
    CaveParams {
        mirror: Amount::Flat(mirror),
        ..test_cave()
    }
}

#[test]
fn at_mirror_100_a_cave_is_its_own_mirror_image() {
    for seed in 0..20 {
        let (terrain, _) = generate_cave(seed, &mirrored(100), 1);
        for y in 0..terrain.height {
            for x in 0..terrain.width {
                assert_eq!(
                    terrain.get(x, y),
                    terrain.get(terrain.width - 1 - x, y),
                    "seed {seed} at ({x}, {y})"
                );
            }
        }
    }
}

#[test]
fn at_mirror_0_a_cave_is_the_cave_it_was() {
    let absent = ron::from_str::<CaveParams>(
        "(wall_chance: 45, iterations: 5, wall_birth: 5, wall_survival: 4, min_floor_fraction: 0.35)",
    )
    .unwrap();
    let by_curve = CaveParams {
        mirror: Amount::Curve(vec![(6, 0), (7, 90), (9, 100)]),
        ..absent.clone()
    };
    for seed in 0..10 {
        let (a, rng_a) = generate_cave(seed, &absent, 1);
        let (b, rng_b) = generate_cave(seed, &mirrored(0), 1);
        let (c, rng_c) = generate_cave(seed, &by_curve, 6);
        assert_eq!(a.cells(), b.cells());
        assert_eq!(a.cells(), c.cells());
        assert_eq!(rng_a, rng_b);
        assert_eq!(rng_a, rng_c);
    }
}

#[test]
fn a_partial_mirror_is_between_none_and_whole() {
    let matching = |terrain: &Terrain| {
        (0..terrain.height)
            .flat_map(|y| (0..terrain.width).map(move |x| (x, y)))
            .filter(|&(x, y)| terrain.get(x, y) == terrain.get(terrain.width - 1 - x, y))
            .count()
    };
    let (none, half) = (0..10).fold((0, 0), |(none, half), seed| {
        (
            none + matching(&generate_cave(seed, &mirrored(0), 1).0),
            half + matching(&generate_cave(seed, &mirrored(90), 1).0),
        )
    });
    assert!(half > none, "{half} > {none}");
}

/// A warren floor with at least one tunnel mouth.
fn a_warren_floor() -> Terrain {
    (0..40)
        .map(|seed| generate_cave(seed, &warren_cave(6), 1).0)
        .find(|terrain| {
            (0..terrain.height).any(|y| (0..terrain.width).any(|x| is_mouth(terrain, x, y)))
        })
        .expect("some warren has a tunnel mouth")
}

#[test]
fn a_barricade_lies_across_a_tunnel_and_can_be_walked() {
    let mut terrain = a_warren_floor();
    let arrival = start_position(&terrain).unwrap();
    let floor = floor_candidates(&terrain, &[]).len();
    let mut rng = Pcg64::new(1, stream::MAP);
    crate::dive::barricade(&mut terrain, &mut rng, 1, arrival);
    let rubble: Vec<_> = (0..terrain.height)
        .flat_map(|y| (0..terrain.width).map(move |x| (x, y)))
        .filter(|&(x, y)| terrain.get(x, y) == Some(&Tile::Rubble))
        .collect();
    assert_eq!(rubble.len(), 1);
    let (x, y) = rubble[0];
    let walled = |dx: i32, dy: i32| terrain.get(x + dx, y + dy) == Some(&Tile::Wall);
    assert!((walled(0, -1) && walled(0, 1)) || (walled(-1, 0) && walled(1, 0)));
    // Rubble is walked through, so the floor is still one region.
    let mut seen = Grid::new(terrain.width, terrain.height, false);
    assert_eq!(region(&terrain, arrival, &mut seen).len(), floor - 1);
    assert!(Tile::is_open(terrain.get(x, y)));
}

#[test]
fn a_mouth_is_inside_a_chamber_beside_a_tunnel() {
    let terrain = a_warren_floor();
    let spots = crate::base::dungeon::Spot::Mouth.candidates(&terrain);
    assert!(!spots.is_empty());
    for (x, y) in spots {
        assert_eq!(terrain.get(x, y), Some(&Tile::Floor));
        assert!(open_around(&terrain, x, y) >= 6);
        assert!((-2..=2).any(|dy| (-2..=2).any(|dx| is_mouth(&terrain, x + dx, y + dy))));
    }
}

/// Same values as the shipped caves, inline so retuning the data file
/// can't break tests that only need some cave.
pub(crate) fn test_cave() -> CaveParams {
    CaveParams {
        wall_chance: Amount::Flat(45),
        warren: Amount::Flat(0),
        mirror: Amount::Flat(0),
        iterations: 5,
        wall_birth: 5,
        wall_survival: 4,
        min_floor_fraction: 0.35,
        width: ZONE_WIDTH,
        height: ZONE_HEIGHT,
    }
}

#[test]
fn generator_size_cave_follows_its_params() {
    let params = CaveParams {
        width: 90,
        height: 40,
        ..test_cave()
    };
    let terrain = generate_cave(7, &params, 1).0;
    assert_eq!((terrain.width, terrain.height), (90, 40));
    for x in 0..90 {
        assert_eq!(terrain.get(x, 0), Some(&Tile::Wall));
        assert_eq!(terrain.get(x, 39), Some(&Tile::Wall));
    }
    for y in 0..40 {
        assert_eq!(terrain.get(0, y), Some(&Tile::Wall));
        assert_eq!(terrain.get(89, y), Some(&Tile::Wall));
    }
}

#[test]
fn generator_size_defaults_to_a_zone() {
    let params = ron::from_str::<CaveParams>(
        "(wall_chance: 45, iterations: 5, wall_birth: 5, wall_survival: 4, min_floor_fraction: 0.35)",
    )
    .unwrap();
    assert_eq!((params.width, params.height), (ZONE_WIDTH, ZONE_HEIGHT));
}

#[test]
fn generator_size_too_small_is_refused() {
    let params = CaveParams {
        width: 10,
        ..test_cave()
    };
    assert!(params.check().is_err());
}

fn cave(world_seed: u64, zone: ZoneCoord) -> Terrain {
    generate_cave(zone_seed(world_seed, zone), &test_cave(), 1).0
}

#[test]
fn the_same_seed_gives_the_same_cave_and_stream() {
    let seed = zone_seed(42, ZoneCoord::START);
    let (map_a, rng_a) = generate_cave(seed, &test_cave(), 1);
    let (map_b, rng_b) = generate_cave(seed, &test_cave(), 1);
    assert_eq!(map_a.cells(), map_b.cells());
    assert_eq!(rng_a, rng_b);
}

#[test]
fn other_zone_coordinates_give_other_caves() {
    let start = cave(42, ZoneCoord::START);
    for zone in [
        ZoneCoord { x: 1, y: 0 },
        ZoneCoord { x: 0, y: 1 },
        ZoneCoord { x: -1, y: 0 },
    ] {
        assert_ne!(start, cave(42, zone), "{zone:?}");
    }
    assert_ne!(
        zone_seed(42, ZoneCoord { x: 1, y: 2 }),
        zone_seed(42, ZoneCoord { x: 2, y: 1 })
    );
    assert_ne!(start, cave(43, ZoneCoord::START));
}

#[test]
fn caves_are_walled_connected_and_big_enough() {
    let params = test_cave();
    for world_seed in 0..8 {
        let terrain = cave(world_seed, ZoneCoord::START);
        assert_eq!((terrain.width, terrain.height), (ZONE_WIDTH, ZONE_HEIGHT));
        for x in 0..terrain.width {
            assert_eq!(terrain.get(x, 0), Some(&Tile::Wall));
            assert_eq!(terrain.get(x, terrain.height - 1), Some(&Tile::Wall));
        }
        for y in 0..terrain.height {
            assert_eq!(terrain.get(0, y), Some(&Tile::Wall));
            assert_eq!(terrain.get(terrain.width - 1, y), Some(&Tile::Wall));
        }

        let floor = floor_candidates(&terrain, &[]);
        let start = start_position(&terrain).unwrap();
        let mut seen = Grid::new(terrain.width, terrain.height, false);
        let reachable = region(&terrain, start, &mut seen);
        assert_eq!(reachable.len(), floor.len(), "seed {world_seed}");
        assert!(
            floor.len() as f64 >= params.min_floor_fraction * f64::from(ZONE_WIDTH * ZONE_HEIGHT),
            "seed {world_seed}: {} floor tiles",
            floor.len()
        );
    }
}

#[test]
fn an_unreachable_minimum_still_yields_a_connected_cave() {
    let params = CaveParams {
        min_floor_fraction: 1.0,
        ..test_cave()
    };
    let (terrain, _) = generate_cave(7, &params, 1);
    let floor = floor_candidates(&terrain, &[]);
    let mut seen = Grid::new(terrain.width, terrain.height, false);
    assert!(!floor.is_empty());
    assert_eq!(region(&terrain, floor[0], &mut seen).len(), floor.len());
}

#[test]
fn a_zone_that_fills_solid_still_has_a_floor_tile() {
    let params = CaveParams {
        wall_chance: Amount::Flat(100),
        ..test_cave()
    };
    let (terrain, _) = generate_cave(7, &params, 1);
    assert_eq!(
        floor_candidates(&terrain, &[]),
        [(ZONE_WIDTH / 2, ZONE_HEIGHT / 2)]
    );
}

#[test]
fn start_ties_break_to_the_first_in_row_major_order() {
    let mut terrain = Grid::new(5, 5, Tile::Wall);
    for (x, y) in [(2, 1), (1, 2), (3, 2), (2, 3)] {
        terrain.set(x, y, Tile::Floor);
    }
    assert_eq!(start_position(&terrain), Some((2, 1)));
}

#[test]
fn out_of_range_parameters_are_refused() {
    let mut params = test_cave();
    assert_eq!(params.check(), Ok(()));
    params.wall_chance = Amount::Flat(150);
    assert!(params.check().is_err());
    params = test_cave();
    params.wall_birth = 9;
    assert!(params.check().is_err());
}
