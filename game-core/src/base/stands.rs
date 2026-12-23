//! Who stands where, both ways: a tile's things and a thing's tile. Derived from `Position`,
//! never saved (`save::read` rebuilds it), and written only where `Position` is: `GameState`'s
//! spawn and `drop_entity`, and the owner's `place`, `lift` and `relocate`
//! (`assembly/movement.rs`, the `position-owner` rule, ADR 0043).

use std::ops::Index;

use hecs::Entity;

use crate::base::entity::Position;
use crate::base::state::Reads;

/// Only looked up, inserted into and removed from, never iterated, so the per-process order that
/// bans `HashMap` from `game` (ADR 0005) cannot reach the state.
#[expect(
    clippy::disallowed_types,
    reason = "keyed access only; no method returns an iterator over a table"
)]
type Table<K, V> = std::collections::HashMap<K, V>;

#[derive(Default)]
pub struct Stands {
    by_tile: Table<(i32, i32), Vec<Entity>>,
    by_entity: Table<Entity, (i32, i32)>,
}

impl Stands {
    /// Built from the world: a load.
    pub fn of(reads: Reads<'_>) -> Self {
        let mut stands = Self::default();
        for (entity, at) in reads.select::<(Entity, &Position)>().iter() {
            stands.put(entity, (at.x, at.y));
        }
        stands
    }

    /// Where `entity` stands, if it stands anywhere (a carried thing does not).
    pub fn tile_of(&self, entity: Entity) -> Option<(i32, i32)> {
        self.by_entity.get(&entity).copied()
    }

    /// Puts `entity` on `to`, off whatever tile it was on; returns that tile.
    pub fn put(&mut self, entity: Entity, to: (i32, i32)) -> Option<(i32, i32)> {
        let from = self.leave(entity);
        self.by_tile.entry(to).or_default().push(entity);
        self.by_entity.insert(entity, to);
        from
    }

    /// Takes `entity` off its tile; returns it. The thing says where it was, so no caller does.
    pub fn leave(&mut self, entity: Entity) -> Option<(i32, i32)> {
        let tile = self.by_entity.remove(&entity)?;
        if let Some(here) = self.by_tile.get_mut(&tile) {
            here.retain(|&other| other != entity);
            if here.is_empty() {
                self.by_tile.remove(&tile);
            }
        }
        Some(tile)
    }
}

impl Index<(i32, i32)> for Stands {
    type Output = [Entity];

    /// What stands on `tile`: nothing where nothing does, so this never panics. The order is
    /// the order they arrived in, which nothing may depend on.
    fn index(&self, tile: (i32, i32)) -> &[Entity] {
        self.by_tile.get(&tile).map_or(&[], Vec::as_slice)
    }
}

impl Index<Position> for Stands {
    type Output = [Entity];

    fn index(&self, at: Position) -> &[Entity] {
        &self[(at.x, at.y)]
    }
}
