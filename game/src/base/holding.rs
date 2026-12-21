//! Who holds what: the owner-side lists `Attachments` (in use, so its parts
//! fire) and `Inventory` (carried, inert). Every change to either list goes
//! through here, so how holding is stored can change in one place.

use hecs::{Entity, World};

use crate::base::entity::{Attachments, EquippedOn, Inventory};
use crate::base::resolve::Mutate;
use crate::base::state::{GameState, Reads};

/// What `owner` has attached, in attachment order.
pub(crate) fn attached(reads: Reads<'_>, owner: Entity) -> Vec<Entity> {
    reads
        .part::<Attachments>(owner)
        .map(|attachments| attachments.0.clone())
        .unwrap_or_default()
}

/// What `owner` carries, in the order it was stowed.
pub(crate) fn carried(reads: Reads<'_>, owner: Entity) -> Vec<Entity> {
    reads
        .part::<Inventory>(owner)
        .map(|inventory| inventory.0.clone())
        .unwrap_or_default()
}

/// Despawns `entity` and everything it holds, attached and carried, all the way down: the one
/// walk of the holding relation that ends things, so no system calls upward to consume an item.
pub(crate) fn drop_with_holdings(on: &mut impl Mutate, entity: Entity) {
    let mut doomed = vec![entity];
    while let Some(next) = doomed.pop() {
        doomed.extend(attached(on.reads(), next));
        doomed.extend(carried(on.reads(), next));
        on.drop_entity(next);
    }
}

pub(super) fn attach(world: &mut World, owner: Entity, thing: Entity) {
    if let Ok(mut attachments) = world.get::<&mut Attachments>(owner) {
        attachments.0.push(thing);
        return;
    }
    debug_assert!(world.contains(owner), "attach to a gone owner");
    #[expect(
        clippy::disallowed_methods,
        reason = "takes a bare World so its callers keep their borrow; GameState::give is the checked form for code holding a state"
    )]
    let _ = world.insert_one(owner, Attachments(vec![thing]));
}

pub(super) fn detach(world: &mut World, owner: Entity, thing: Entity) {
    if let Ok(mut attachments) = world.get::<&mut Attachments>(owner) {
        attachments.0.retain(|&other| other != thing);
    }
}

pub(super) fn stow(world: &mut World, owner: Entity, item: Entity) {
    if let Ok(mut inventory) = world.get::<&mut Inventory>(owner) {
        inventory.0.push(item);
        return;
    }
    debug_assert!(world.contains(owner), "stow into a gone owner");
    #[expect(
        clippy::disallowed_methods,
        reason = "takes a bare World so its callers keep their borrow; GameState::give is the checked form for code holding a state"
    )]
    let _ = world.insert_one(owner, Inventory(vec![item]));
}

pub(super) fn unstow(world: &mut World, owner: Entity, item: Entity) {
    if let Ok(mut inventory) = world.get::<&mut Inventory>(owner) {
        inventory.0.retain(|&other| other != item);
    }
}

/// Equipped = attached and marked with the body part it occupies (ADR 0010).
pub(super) fn put_on(world: &mut World, owner: Entity, item: Entity, part: u32) {
    attach(world, owner, item);
    debug_assert!(world.contains(item), "put on a gone item");
    #[expect(
        clippy::disallowed_methods,
        reason = "takes a bare World so its callers keep their borrow; GameState::give is the checked form for code holding a state"
    )]
    let _ = world.insert_one(item, EquippedOn(part));
}

pub(super) fn take_off(world: &mut World, owner: Entity, item: Entity) {
    detach(world, owner, item);
    #[expect(
        clippy::disallowed_methods,
        reason = "takes a bare World so its callers keep their borrow; an item with nothing on it is no error"
    )]
    let _ = world.remove_one::<EquippedOn>(item);
}

/// The mutators as primitives beside `give`; `Resolve` and `Building` delegate here, so there is
/// one implementation and no caller passes a bare `World`.
impl GameState {
    /// Puts `thing` in use by `owner`, so its parts fire.
    pub(crate) fn attach(&mut self, owner: Entity, thing: Entity) {
        attach(&mut self.world, owner, thing);
    }

    pub(crate) fn detach(&mut self, owner: Entity, thing: Entity) {
        detach(&mut self.world, owner, thing);
    }

    /// Puts `item` in `owner`'s inventory, inert.
    pub(crate) fn stow(&mut self, owner: Entity, item: Entity) {
        stow(&mut self.world, owner, item);
    }

    pub(crate) fn unstow(&mut self, owner: Entity, item: Entity) {
        unstow(&mut self.world, owner, item);
    }

    /// Attaches `item` and marks the body part it occupies.
    pub(crate) fn put_on(&mut self, owner: Entity, item: Entity, part: u32) {
        put_on(&mut self.world, owner, item, part);
    }

    pub(crate) fn take_off(&mut self, owner: Entity, item: Entity) {
        take_off(&mut self.world, owner, item);
    }
}
