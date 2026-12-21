//! Spawning a blueprint's own parts and what it holds, into a bare `World`. They sit in `base` so
//! their holding calls do (no function outside `base` takes `&mut World` for holding); the type
//! stays in `blueprint` until 11b (`scripts/cut-edges.tsv`).

use hecs::{Entity, EntityBuilder, World};

use crate::base::blueprint::{BlueprintError, BlueprintId};
use crate::base::blueprints::Blueprints;
use crate::base::entity::Made;

impl Blueprints {
    /// Spawns blueprint `id`, and each piece of its equipment as a separate entity put on the
    /// owner's body part (`holding::put_on`). Only for `Scratch::spawn` and `GameState::spawn`'s
    /// held things, which register what this creates. Equipment cycles are rejected at load, so
    /// the recursion ends.
    #[expect(
        clippy::disallowed_methods,
        reason = "the blueprint half of Scratch::spawn, a throwaway world that is never registered"
    )]
    pub(crate) fn spawn_id(
        &self,
        world: &mut World,
        id: BlueprintId,
    ) -> Result<Entity, BlueprintError> {
        let mut builder = self.builder(id)?;
        let owner = world.spawn(builder.build());
        self.spawn_held(world, id, owner)?;
        Ok(owner)
    }

    /// Blueprint `id`'s own parts, unspawned: `GameState::spawn` adds what code gives a new
    /// entity (registration, the owners' start bundles) before it exists.
    pub(crate) fn builder(&self, id: BlueprintId) -> Result<EntityBuilder, BlueprintError> {
        let blueprint = self
            .by_id(id)
            .ok_or_else(|| BlueprintError::UnknownBlueprint(format!("{id:?}")))?;

        let mut builder = EntityBuilder::new();
        builder.add(Made(blueprint.name.clone()));
        for component in &blueprint.components {
            component.add_to(&mut builder);
        }
        if let Some(on_hit) = &blueprint.on_hit {
            builder.add(on_hit.clone());
        }
        if let Some(summon) = blueprint.summon {
            builder.add(summon);
        }
        if let Some(skills) = &blueprint.skills {
            builder.add(skills.clone());
        }
        if let Some(trains) = &blueprint.trains {
            builder.add(trains.clone());
        }
        if let Some(style) = &blueprint.style {
            builder.add(style.clone());
        }
        if let Some(lesson) = &blueprint.lesson {
            builder.add(lesson.clone());
        }
        if let Some(technique) = &blueprint.technique {
            builder.add(technique.clone());
        }
        if let Some(teaches) = &blueprint.teaches {
            builder.add(teaches.clone());
        }
        Ok(builder)
    }

    /// Spawns what blueprint `id` gives `owner` to hold: its equipment put on, its spells,
    /// techniques and followed style attached.
    pub(crate) fn spawn_held(
        &self,
        world: &mut World,
        id: BlueprintId,
        owner: Entity,
    ) -> Result<(), BlueprintError> {
        use super::holding;
        let blueprint = self
            .by_id(id)
            .ok_or_else(|| BlueprintError::UnknownBlueprint(format!("{id:?}")))?;
        for (&item, &part) in blueprint.equipment.iter().zip(&blueprint.equipped_on) {
            let item = self.spawn_id(world, item)?;
            holding::put_on(world, owner, item, part);
        }
        for &spell in &blueprint.spells {
            let spell = self.spawn_id(world, spell)?;
            holding::attach(world, owner, spell);
        }
        for &technique in &blueprint.techniques {
            let technique = self.spawn_id(world, technique)?;
            holding::attach(world, owner, technique);
        }
        if let Some(style) = blueprint.followed {
            let style = self.spawn_id(world, style)?;
            holding::attach(world, owner, style);
        }
        Ok(())
    }
}
