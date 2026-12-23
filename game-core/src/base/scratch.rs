//! `Scratch`: a throwaway world for previews (the bench's ratings, blueprint tests) that must
//! never reach a `GameState`. Nothing here registers, schedules or saves; it exists so no code
//! outside `base` makes a bare `World`.

use hecs::{Entity, World};

use crate::base::blueprint::{BlueprintError, BlueprintId};
use crate::base::blueprints::Blueprints;
use crate::base::state::Reads;

pub struct Scratch {
    world: World,
}

impl Default for Scratch {
    fn default() -> Self {
        Self::new()
    }
}

impl Scratch {
    pub fn new() -> Self {
        Self {
            world: World::new(),
        }
    }

    /// Spawns blueprint `id` with its held things, as the spawner builds it, but unregistered.
    pub fn spawn(
        &mut self,
        blueprints: &Blueprints,
        id: BlueprintId,
    ) -> Result<Entity, BlueprintError> {
        blueprints.spawn_id(&mut self.world, id)
    }

    pub fn reads(&self) -> Reads<'_> {
        Reads::of(&self.world)
    }

    pub fn clear(&mut self) {
        self.world.clear();
    }
}
