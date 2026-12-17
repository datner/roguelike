//! The still look of floor, wall and chasm (docs/plans/terrain-look.md): which
//! glyph and how bright a tile draws, as a function of the map and the tile's
//! position. A hash of the position and a salt gives the variety, so the same
//! floor always looks the same and no stream is drawn from.

use serde::Deserialize;

use crate::map::{Map, Tile};

/// How a dungeon's walls are drawn (docs/plans/terrain-look.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub enum Walls {
    /// `#` at a varying shade: a cave's rough edge.
    #[default]
    Rock,
    /// Box-drawing lines that join their neighbours: built stone.
    Masonry,
    /// `#` at one shade, no variation: the deep Caves' rock, as ordered as it is laid out
    /// (docs/plans/strata.md). No new glyph, so the wrong detail stays unremarked.
    Even,
}

/// The one shade `Walls::Even` draws at.
const EVEN_SHADE: u8 = 92;

/// A tile's still look: its glyph, and the share of its colour it draws at.
pub(crate) struct Look {
    pub glyph: char,
    /// Percent, 0..=100.
    pub shade: u8,
}

/// The salt and walls of where the player is. The place is the salt, so two
/// floors don't share a pattern.
pub(crate) fn of_place(state: &crate::state::GameState) -> (u64, Walls) {
    use crate::dive::Place;
    match &state.place {
        Place::Camp => (
            0,
            state
                .blueprints
                .camp()
                .map(|camp| camp.walls)
                .unwrap_or_default(),
        ),
        Place::Floor {
            dungeon,
            dive,
            floor,
            ..
        } => (
            u64::from(*dive) * 1000 + u64::from(*floor),
            state
                .blueprints
                .dungeon(dungeon)
                .and_then(|d| d.walls.at(*floor).copied())
                .unwrap_or_default(),
        ),
    }
}

/// The look of floor, wall and chasm at `at`; `None` for every other tile,
/// which draws as `render_ground` says.
pub(crate) fn look(map: &Map, at: (i32, i32), salt: u64, walls: Walls) -> Option<Look> {
    let (x, y) = at;
    let h = hash(at, salt);
    match map.get(x, y)? {
        Tile::Floor => {
            let glyph = if h % 100 < 85 { '.' } else { '·' };
            let mut shade = 80 + (h >> 8) % 21;
            if around(map, at, false).any(|t| t == Some(&Tile::Wall) || t.is_none()) {
                shade = shade * 80 / 100;
            }
            if around(map, at, true).any(|t| t == Some(&Tile::DeepWater)) {
                shade = shade * 85 / 100;
            }
            Some(Look {
                glyph,
                shade: shade as u8,
            })
        }
        Tile::Wall => Some(match walls {
            Walls::Rock => Look {
                glyph: rock(map, at),
                shade: (85 + (h >> 8) % 16) as u8,
            },
            Walls::Masonry => Look {
                glyph: masonry(map, at),
                shade: 100,
            },
            // The middle of Rock's range, so the rock is no brighter or darker, only even.
            Walls::Even => Look {
                glyph: rock(map, at),
                shade: EVEN_SHADE,
            },
        }),
        Tile::Chasm => {
            let rim = around(map, at, true)
                .any(|t| t.is_some_and(|t| !matches!(t, Tile::Chasm | Tile::Wall)));
            Some(Look {
                glyph: if rim { ':' } else { ' ' },
                shade: 100,
            })
        }
        _ => None,
    }
}

/// The neighbours of `at`: the 4 orthogonal ones, or all 8 with `diagonals`.
/// Off the map is `None`.
fn around(map: &Map, (x, y): (i32, i32), diagonals: bool) -> impl Iterator<Item = Option<&Tile>> {
    (-1..=1)
        .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
        .filter(move |&(dx, dy)| (dx, dy) != (0, 0) && (diagonals || dx == 0 || dy == 0))
        .map(move |(dx, dy)| map.get(x + dx, y + dy))
}

/// A wall with at least one of its 8 neighbours not a wall; off the map
/// counts as wall.
fn is_face(map: &Map, at: (i32, i32)) -> bool {
    map.get(at.0, at.1) == Some(&Tile::Wall)
        && around(map, at, true).any(|t| t.is_some_and(|t| *t != Tile::Wall))
}

/// The box-drawing glyph of the wall at `at`: joined toward each orthogonal
/// neighbour that is a face or a door. A wall that is no face keeps `#`.
fn masonry(map: &Map, at: (i32, i32)) -> char {
    if !is_face(map, at) {
        return '#';
    }
    let is_door = |p: (i32, i32)| matches!(map.get(p.0, p.1), Some(Tile::Door | Tile::DoorOpen));
    // A wall beside a door ends at it: the corridor's walls beyond are out of
    // sight, and a join toward them would show as a stray tick. Both ends of a
    // join agree, so a corridor wall never reaches back to the flank either.
    let by_door = |p: (i32, i32), dx: i32| {
        let across = if dx == 0 {
            [(1, 0), (-1, 0)]
        } else {
            [(0, 1), (0, -1)]
        };
        across.iter().any(|&(ax, ay)| is_door((p.0 + ax, p.1 + ay)))
    };
    let joins = |dx: i32, dy: i32| {
        let to = (at.0 + dx, at.1 + dy);
        is_door(to) || (is_face(map, to) && !by_door(at, dx) && !by_door(to, dx))
    };
    let (n, e, s, w) = (joins(0, -1), joins(1, 0), joins(0, 1), joins(-1, 0));
    match (n, e, s, w) {
        (false, false, false, false) => '■',
        (true, false, false, false) | (false, false, true, false) | (true, false, true, false) => {
            '║'
        }
        (false, true, false, false) | (false, false, false, true) | (false, true, false, true) => {
            '═'
        }
        (true, true, false, false) => '╚',
        (true, false, false, true) => '╝',
        (false, true, true, false) => '╔',
        (false, false, true, true) => '╗',
        (true, true, true, false) => '╠',
        (true, false, true, true) => '╣',
        (false, true, true, true) => '╦',
        (true, true, false, true) => '╩',
        (true, true, true, true) => '╬',
    }
}

/// The glyph of a cave wall at `at`: a face is a solid block, except an outer
/// corner (open ground on two adjacent orthogonal sides, wall on the other
/// two), which is the triangle filled toward its walls, so the dug staircase
/// reads as a slope. A wall that is no face keeps `#` (never in view).
fn rock(map: &Map, at: (i32, i32)) -> char {
    if !is_face(map, at) {
        return '#';
    }
    let open = |dx: i32, dy: i32| {
        map.get(at.0 + dx, at.1 + dy)
            .is_some_and(|t| *t != Tile::Wall)
    };
    match (open(0, -1), open(1, 0), open(0, 1), open(-1, 0)) {
        (true, true, false, false) => '◣',
        (false, true, true, false) => '◤',
        (false, false, true, true) => '◥',
        (true, false, false, true) => '◢',
        _ => '█',
    }
}

/// splitmix64 of the position and salt packed into one word.
fn hash((x, y): (i32, i32), salt: u64) -> u64 {
    let packed = (u64::from(x as u16) << 48) ^ (u64::from(y as u16) << 32) ^ salt;
    let mut z = packed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Grid;

    /// A map from rows: `#` wall, `.` floor, `+` door, `~` deep water, `:` chasm.
    fn rows(rows: &[&str]) -> Map {
        let mut map = Grid::new(
            rows[0].chars().count() as i32,
            rows.len() as i32,
            Tile::Floor,
        );
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let tile = match c {
                    '#' => Tile::Wall,
                    '+' => Tile::Door,
                    '~' => Tile::DeepWater,
                    ':' => Tile::Chasm,
                    _ => Tile::Floor,
                };
                map.set(x as i32, y as i32, tile);
            }
        }
        map
    }

    fn glyph(map: &Map, at: (i32, i32)) -> char {
        look(map, at, 0, Walls::Masonry).unwrap().glyph
    }

    #[test]
    fn masonry_corners_and_sides_join() {
        let map = rows(&["######", "#....#", "#....#", "######"]);
        assert_eq!(
            [(0, 0), (5, 0), (0, 3), (5, 3)].map(|at| glyph(&map, at)),
            ['╔', '╗', '╚', '╝']
        );
        assert_eq!(glyph(&map, (2, 0)), '═');
        assert_eq!(glyph(&map, (3, 3)), '═');
        assert_eq!(glyph(&map, (0, 1)), '║');
        assert_eq!(glyph(&map, (5, 2)), '║');
    }

    #[test]
    fn a_wall_beside_a_door_ends_at_it() {
        // A corridor's walls run up from the door; the flanks must not tee
        // toward them (a tick the viewer cannot place), nor they back.
        let map = rows(&[".#.#.", ".#.#.", "##+##", "....."]);
        assert_eq!(glyph(&map, (1, 2)), '═');
        assert_eq!(glyph(&map, (3, 2)), '═');
        assert_eq!(glyph(&map, (1, 1)), '║');
        assert_eq!(glyph(&map, (3, 1)), '║');
        // A door in a side wall, the same way.
        let side = rows(&["#...", "#...", "+...", "#...", "#..."]);
        assert_eq!(glyph(&side, (0, 1)), '║');
        assert_eq!(glyph(&side, (0, 3)), '║');
    }

    #[test]
    fn masonry_joins_a_door() {
        // Floor beyond both ends: only the door gives each face a neighbour.
        let map = rows(&[".#+#.", "....."]);
        assert_eq!(glyph(&map, (1, 0)), '═');
        assert_eq!(glyph(&map, (3, 0)), '═');
    }

    #[test]
    fn an_inner_wall_meets_the_outer_one_in_a_tee() {
        let map = rows(&["#######", "#..#..#", "#..#..#", "#.....#", "#######"]);
        assert_eq!(glyph(&map, (3, 0)), '╦');
        assert_eq!(glyph(&map, (3, 1)), '║');
    }

    #[test]
    fn rock_shade_varies_but_is_still() {
        let map = Grid::new(60, 1, Tile::Wall);
        let shade = |x: i32| look(&map, (x, 0), 7, Walls::Rock).unwrap().shade;
        let shades: Vec<u8> = (0..50).map(shade).collect();
        assert!(shades.iter().any(|&s| s != shades[0]));
        assert!(shades.iter().all(|s| (85..=100).contains(s)));
        assert_eq!(shade(1), shade(1));
    }

    #[test]
    fn even_walls_draw_one_shade() {
        let map = Grid::new(60, 3, Tile::Wall);
        for salt in [0, 7, 9001] {
            for x in 0..60 {
                for y in 0..3 {
                    let look = look(&map, (x, y), salt, Walls::Even).unwrap();
                    assert_eq!((look.glyph, look.shade), ('#', EVEN_SHADE));
                }
            }
        }
    }

    #[test]
    fn a_cave_block_draws_slopes_on_its_corners() {
        let map = rows(&[".....", ".###.", ".###.", ".###.", "....."]);
        for walls in [Walls::Rock, Walls::Even] {
            let g = |at| look(&map, at, 3, walls).unwrap().glyph;
            assert_eq!(
                [(1, 1), (3, 1), (1, 3), (3, 3)].map(g),
                ['◢', '◣', '◥', '◤']
            );
            assert_eq!([(2, 1), (1, 2), (3, 2), (2, 3)].map(g), ['█'; 4]);
            assert_eq!(g((2, 2)), '#');
        }
        let even = |at| look(&map, at, 3, Walls::Even).unwrap().shade;
        assert_eq!(even((1, 1)), even((2, 1)));
    }

    #[test]
    fn a_straight_cave_wall_draws_only_the_face_glyph() {
        let map = rows(&["#####", "#####", ".....", "....."]);
        for x in 0..5 {
            assert_eq!(look(&map, (x, 1), 3, Walls::Rock).unwrap().glyph, '█');
        }
    }

    #[test]
    fn floor_against_a_wall_and_by_water_is_darker() {
        let shade = |map: &Map| look(map, (3, 3), 5, Walls::Rock).unwrap().shade;
        let mut map = Grid::new(7, 7, Tile::Floor);
        let open = shade(&map);
        map.set(2, 2, Tile::DeepWater);
        let damp = shade(&map);
        assert!(damp < open);
        map.set(4, 3, Tile::Wall);
        assert!(shade(&map) < damp);
    }

    #[test]
    fn a_chasm_is_rimmed_and_hollow() {
        let mut map = Grid::new(7, 7, Tile::Floor);
        for y in 1..=5 {
            for x in 1..=5 {
                map.set(x, y, Tile::Chasm);
            }
        }
        let at = |x, y| look(&map, (x, y), 0, Walls::Rock).unwrap().glyph;
        assert_eq!(at(1, 1), ':');
        assert_eq!(at(3, 1), ':');
        assert_eq!(at(3, 3), ' ');
    }
}
