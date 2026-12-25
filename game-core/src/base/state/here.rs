//! A tile and what stands on it: the one handle for "what is here", over the terrain (`map`) and
//! who stands where (`stands`), so a question about a tile is a lookup and not a scan.

use hecs::Entity;

use crate::base::components::{BlocksMovement, Dead};
use crate::base::health::Health;
use crate::base::side;
use crate::base::state::GameState;
use crate::map::Tile;

/// Read-only: it holds `&GameState`, so a change still goes through a command.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    state: &'a GameState,
    at: (i32, i32),
}

impl GameState {
    /// The tile `at` and what stands on it.
    pub fn at(&self, at: (i32, i32)) -> Here<'_> {
        Here { state: self, at }
    }

    /// The tile `entity` stands on; none for a carried or stowed thing.
    pub fn tile_of(&self, entity: Entity) -> Option<(i32, i32)> {
        self.stands.tile_of(entity)
    }
}

impl<'a> Here<'a> {
    pub fn pos(&self) -> (i32, i32) {
        self.at
    }

    /// The terrain, `None` off the map.
    pub fn tile(&self) -> Option<&'a Tile> {
        self.state.board.terrain.get(self.at.0, self.at.1)
    }

    /// Everything standing here, corpses and items too, in no order anything may depend on.
    pub fn things(&self) -> impl Iterator<Item = Entity> + 'a {
        self.state.stands[self.at].iter().copied()
    }

    /// The living creature here: it has `Health` and is not `Dead`.
    pub fn creature(&self) -> Option<Entity> {
        self.things().find(|&e| {
            self.state
                .entity(e)
                .is_some_and(|view| view.has::<Health>() && !view.has::<Dead>())
        })
    }

    /// A thing that blocks movement stands here.
    pub fn blocker(&self) -> bool {
        self.things().any(|e| {
            self.state
                .entity(e)
                .is_some_and(|view| view.has::<BlocksMovement>() && !view.has::<Dead>())
        })
    }

    /// A living creature or a blocker stands here: what a shape's tiles and a shove's landing
    /// both stop at.
    pub fn occupied(&self) -> bool {
        self.creature().is_some() || self.blocker()
    }

    /// Open ground with nobody on it.
    pub fn can_enter(&self) -> bool {
        Tile::is_open(self.tile()) && !self.occupied()
    }

    /// The living enemy of `actor` here, if there is one.
    pub fn enemy_of(&self, actor: Entity) -> Option<Entity> {
        self.creature()
            .filter(|&e| e != actor && side::enemies(self.state.reads(), actor, e))
    }

    /// The tiles exactly `r` away by Chebyshev distance (the square ring), `r = 0` being this
    /// tile alone. Walked outward, it is nearest first.
    pub fn ring(&self, r: i32) -> impl Iterator<Item = Here<'a>> + 'a {
        let (state, (cx, cy)) = (self.state, self.at);
        let mut offsets = Vec::new();
        if r == 0 {
            offsets.push((0, 0));
        } else {
            for d in -r..=r {
                offsets.extend([(d, -r), (d, r)]);
            }
            for d in -r + 1..r {
                offsets.extend([(-r, d), (r, d)]);
            }
        }
        offsets.into_iter().map(move |(dx, dy)| Here {
            state,
            at: (cx + dx, cy + dy),
        })
    }
}

impl GameState {
    /// An enemy on one of the eight tiles around `actor`.
    pub fn adjacent_enemy(&self, actor: Entity) -> Option<Entity> {
        self.enemy_within(actor, 1)
    }

    /// An enemy no further than `range` tiles from `actor`, a nearer one before a farther one.
    /// Two at one distance: whichever the ring walk meets first, so ask `nearest_enemy` when the
    /// choice matters.
    pub fn enemy_within(&self, actor: Entity, range: i32) -> Option<Entity> {
        let here = self.at(self.tile_of(actor)?);
        (1..=range).find_map(|r| here.ring(r).find_map(|tile| tile.enemy_of(actor)))
    }
}
