//! Who stands where, both ways: a tile's things and a thing's tile. Derived from `Position`,
//! never saved (`save::read` rebuilds it), and written only where `Position` is: `GameState`'s
//! spawn and `drop_entity`, and the owner's `place`, `lift` and `relocate`
//! (`assembly/movement.rs`, the `position-owner` rule, ADR 0043).

use std::ops::Index;

use hecs::Entity;

use crate::base::entity::{Position, SpawnSeq};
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
    /// The tile and the spawn seq, which orders a tile's list.
    by_entity: Table<Entity, ((i32, i32), SpawnSeq)>,
}

impl Stands {
    /// Built from the world: a load.
    pub fn of(reads: Reads<'_>) -> Self {
        let mut stands = Self::default();
        for (entity, seq, at) in reads.select::<(Entity, &SpawnSeq, &Position)>().iter() {
            stands.put(entity, *seq, (at.x, at.y));
        }
        stands
    }

    /// Where `entity` stands, if it stands anywhere (a carried thing does not).
    pub fn tile_of(&self, entity: Entity) -> Option<(i32, i32)> {
        self.by_entity.get(&entity).map(|&(tile, _)| tile)
    }

    /// Puts `entity` on `to`, off whatever tile it was on; returns that tile. The tile's list
    /// stays in `SpawnSeq` order, so what a tile lists never depends on who arrived first (a
    /// load rebuilds it in that order too).
    pub fn put(&mut self, entity: Entity, seq: SpawnSeq, to: (i32, i32)) -> Option<(i32, i32)> {
        let from = self.leave(entity);
        let by_entity = &self.by_entity;
        let here = self.by_tile.entry(to).or_default();
        let at = here.partition_point(|other| by_entity.get(other).is_some_and(|&(_, s)| s < seq));
        here.insert(at, entity);
        self.by_entity.insert(entity, (to, seq));
        from
    }

    /// Takes `entity` off its tile; returns it. The thing says where it was, so no caller does.
    pub fn leave(&mut self, entity: Entity) -> Option<(i32, i32)> {
        let (tile, _) = self.by_entity.remove(&entity)?;
        if let Some(here) = self.by_tile.get_mut(&tile) {
            here.retain(|&other| other != entity);
            if here.is_empty() {
                self.by_tile.remove(&tile);
            }
        }
        Some(tile)
    }
}

impl Stands {
    /// Whether the index says what `Position` says: every entity with a `Position` is at that
    /// tile in both tables and the index holds nothing else. Walks `select`, never the tables.
    pub fn agrees(&self, reads: Reads<'_>) -> Result<(), String> {
        let mut count = 0;
        for (entity, at) in reads.select::<(Entity, &Position)>().iter() {
            let tile = (at.x, at.y);
            count += 1;
            if self.tile_of(entity) != Some(tile) {
                return Err(format!(
                    "stands: {entity:?} is at {tile:?} but the index says {:?}",
                    self.tile_of(entity)
                ));
            }
            if !self[tile].contains(&entity) {
                return Err(format!("stands: {entity:?} is not listed on {tile:?}"));
            }
        }
        if self.by_entity.len() != count {
            return Err(format!(
                "stands: the index holds {} things, {count} have a Position",
                self.by_entity.len()
            ));
        }
        Ok(())
    }
}

impl Index<(i32, i32)> for Stands {
    type Output = [Entity];

    /// What stands on `tile`: nothing where nothing does, so this never panics. In `SpawnSeq`
    /// order.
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
