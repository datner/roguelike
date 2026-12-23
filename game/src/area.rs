//! Kept path: this module lives in `game-base` now; its tests stay here, where the test room is.

pub use game_base::area::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assembly::tests::map::room;
    use crate::entity::Shape;

    #[test]
    fn a_radius_one_burst_is_the_block_around_it_centre_first() {
        let tiles = tiles(&room(), Shape::Burst { radius: 1 }, (1, 1), (20, 10), 6);
        assert_eq!(tiles.len(), 9);
        assert_eq!(tiles[0], (20, 10));
        assert_eq!(&tiles[1..5], [(20, 9), (19, 10), (21, 10), (20, 11)]);
    }

    #[test]
    fn larger_bursts_are_round() {
        let tiles = tiles(&room(), Shape::Burst { radius: 2 }, (1, 1), (20, 10), 6);
        assert!(tiles.contains(&(22, 11)));
        assert!(!tiles.contains(&(22, 12)), "corners are cut");
        assert_eq!(tiles.len(), 21);
    }

    #[test]
    fn walls_stop_a_burst_and_are_never_in_it() {
        // The room's wall runs down x = 8 from y = 3 to 5.
        let tiles = tiles(&room(), Shape::Burst { radius: 2 }, (1, 1), (7, 4), 6);
        assert!(tiles.contains(&(6, 4)));
        assert!(!tiles.contains(&(8, 4)), "the wall itself");
        assert!(!tiles.contains(&(9, 4)), "behind the wall");
    }

    #[test]
    fn a_burst_at_the_room_edge_stays_inside() {
        let tiles = tiles(&room(), Shape::Burst { radius: 1 }, (5, 5), (1, 1), 6);
        assert_eq!(tiles, [(1, 1), (2, 1), (1, 2), (2, 2)]);
    }

    #[test]
    fn a_cone_spreads_45_degrees_each_side_and_not_behind() {
        let tiles = tiles(&room(), Shape::Cone, (20, 10), (21, 10), 3);
        assert!(tiles.contains(&(23, 10)), "straight ahead, at range");
        assert!(tiles.contains(&(22, 12)), "on the 45° edge");
        assert!(!tiles.contains(&(21, 12)), "past the edge");
        assert!(!tiles.contains(&(19, 10)), "behind");
        assert!(!tiles.contains(&(20, 10)), "the caster");
        assert!(!tiles.contains(&(24, 10)), "out of range");
    }

    #[test]
    fn a_cone_aimed_at_the_caster_covers_nothing() {
        assert!(tiles(&room(), Shape::Cone, (20, 10), (20, 10), 3).is_empty());
    }

    #[test]
    fn a_beam_runs_past_the_aimed_tile_to_its_range_or_a_wall() {
        let open = tiles(&room(), Shape::Beam, (20, 10), (21, 10), 4);
        assert_eq!(open, [(21, 10), (22, 10), (23, 10), (24, 10)]);
        let walled = tiles(&room(), Shape::Beam, (5, 4), (6, 4), 8);
        assert_eq!(walled, [(6, 4), (7, 4)]);
    }

    #[test]
    fn a_nova_surrounds_the_caster_wherever_it_aims() {
        let nova = tiles(&room(), Shape::Nova { radius: 1 }, (20, 10), (30, 2), 6);
        assert_eq!(nova.len(), 9);
        assert_eq!(nova[0], (20, 10));
        assert_eq!(
            centre(Shape::Nova { radius: 1 }, (20, 10), (30, 2)),
            (20, 10)
        );
    }
}
