//! Who holds what: the owner-side lists `Attachments` (in use, so its parts
//! fire) and `Inventory` (carried, inert). Every change to either list goes
//! through here, so how holding is stored can change in one place.

use hecs::{Entity, World};

use crate::entity::{Attachments, EquippedOn, Inventory};
use crate::state::Reads;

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

pub(crate) fn attach(world: &mut World, owner: Entity, thing: Entity) {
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

pub(crate) fn detach(world: &mut World, owner: Entity, thing: Entity) {
    if let Ok(mut attachments) = world.get::<&mut Attachments>(owner) {
        attachments.0.retain(|&other| other != thing);
    }
}

pub(crate) fn stow(world: &mut World, owner: Entity, item: Entity) {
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

pub(crate) fn unstow(world: &mut World, owner: Entity, item: Entity) {
    if let Ok(mut inventory) = world.get::<&mut Inventory>(owner) {
        inventory.0.retain(|&other| other != item);
    }
}

/// Equipped = attached and marked with the body part it occupies (ADR 0010).
pub(crate) fn put_on(world: &mut World, owner: Entity, item: Entity, part: u32) {
    attach(world, owner, item);
    debug_assert!(world.contains(item), "put on a gone item");
    #[expect(
        clippy::disallowed_methods,
        reason = "takes a bare World so its callers keep their borrow; GameState::give is the checked form for code holding a state"
    )]
    let _ = world.insert_one(item, EquippedOn(part));
}

pub(crate) fn take_off(world: &mut World, owner: Entity, item: Entity) {
    detach(world, owner, item);
    #[expect(
        clippy::disallowed_methods,
        reason = "takes a bare World so its callers keep their borrow; an item with nothing on it is no error"
    )]
    let _ = world.remove_one::<EquippedOn>(item);
}
