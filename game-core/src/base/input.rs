//! The rendering seam's input (ADR 0001): frontends translate raw keys into `InputEvent`.

use hecs::Entity;

use crate::base::entity::SpawnSeq;
use crate::base::state::Reads;

/// The most slots a recipe has, so a craft's choices fit in a `Command`.
pub const MAX_SLOTS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
}

impl Dir {
    /// Clockwise from north. Wherever a choice among directions must be
    /// deterministic, ties go to the earlier entry.
    pub const ALL: [Dir; 8] = [
        Dir::N,
        Dir::NE,
        Dir::E,
        Dir::SE,
        Dir::S,
        Dir::SW,
        Dir::W,
        Dir::NW,
    ];

    /// (dx, dy) to add to a position to move one step in this direction.
    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::N => (0, -1),
            Dir::S => (0, 1),
            Dir::E => (1, 0),
            Dir::W => (-1, 0),
            Dir::NE => (1, -1),
            Dir::NW => (-1, -1),
            Dir::SE => (1, 1),
            Dir::SW => (-1, 1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    Move(Dir),
    Wait,
    PickUp,
    /// Repeat `explore::explore_step` until it stops.
    Explore,
    /// `explore::cycle_explore_items`: what auto-explore does at items.
    CycleExploreItems,
    /// Frontend only: a cursor to look at what is in view. No game effect.
    Look,
    /// Close an open door beside you: `PlayerAction::Close`.
    Close,
    /// Start or stop sprinting: `PlayerAction::Sprint`.
    Sprint,
    /// Douse or light the held light: `PlayerAction::Light`.
    Light,
    /// Frontend only: show why the latest log lines happened, until the next
    /// key (docs/plans/legibility.md).
    Why,
    /// Frontend only: scroll the log back a page (docs/plans/log-scroll.md).
    /// Costs no turn; any other key returns to the newest line.
    LogBack,
    /// Frontend only: scroll the log forward a page.
    LogForward,
    /// Frontend only: open the help screen (docs/plans/first-hour.md).
    Help,
    /// Frontend only: rest until healed, the floor's budget is spent or an
    /// enemy comes into view, repeating `rest::rest_step`.
    Rest,
    /// Frontend only, like `Quit`: open the inventory, equipment or skills
    /// view. No game effect.
    Inventory,
    Equipment,
    Skills,
    Styles,
    /// Frontend only: pick a throwable and aim it. The throw itself is
    /// `PlayerAction::Throw`.
    Throw,
    /// Frontend only: fire the wielded launcher. The shot is `PlayerAction::Fire`.
    Fire,
    /// Frontend only: pick a known spell and aim it. The cast is
    /// `PlayerAction::Cast`.
    Cast,
    /// Frontend only: pick a known technique and aim it. Performing it is
    /// `PlayerAction::Perform`.
    Techniques,
    /// Frontend only: the recipe list (docs/plans/crafting.md). Making one is
    /// `PlayerAction::Craft`.
    Craft,
    /// Take the stairs down: `PlayerAction::Descend`.
    Descend,
    /// Take the stairs up: `PlayerAction::Ascend`.
    Ascend,
    Quit,
}

/// A frontend's handle on an item: its `SpawnSeq`, which is unique, stable
/// across saves, and says nothing about hecs ids. Public, since a made-up
/// one is harmless: `take_turn` only resolves refs to items the player holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemRef(pub SpawnSeq);

impl ItemRef {
    pub fn of(reads: Reads<'_>, item: Entity) -> Option<Self> {
        reads.part::<SpawnSeq>(item).map(|seq| Self(*seq))
    }

    /// The entity among `candidates` this refers to.
    pub fn find(self, reads: Reads<'_>, candidates: &[Entity]) -> Option<Entity> {
        candidates.iter().copied().find(|&item| {
            reads
                .part::<SpawnSeq>(item)
                .is_some_and(|seq| *seq == self.0)
        })
    }
}

/// What the player chose to do with their turn: the actions among
/// `InputEvent`s. `take_turn` resolves the actor and the commands, so a
/// frontend sends intent only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerAction {
    Move(Dir),
    Wait,
    /// Draw the wielded launcher (docs/plans/ranged.md); a frontend's wait key
    /// becomes it through `take_turn` when a bow is ready and a foe in view.
    Draw,
    PickUp,
    Drop(ItemRef),
    /// `part` indexes `equipment_view`; `None` picks the first that fits.
    Equip {
        item: ItemRef,
        part: Option<u32>,
    },
    Unequip(ItemRef),
    /// Hurl a carried or equipped throwable at a map tile.
    Throw {
        item: ItemRef,
        at: (i32, i32),
    },
    /// Shoot the wielded launcher at a map tile.
    Fire {
        at: (i32, i32),
    },
    /// Nock a carried arrow on the wielded launcher.
    Nock(ItemRef),
    /// Put carried ammunition in an equipped quiver.
    Quiver(ItemRef),
    /// Cast a known spell at a map tile (ADR 0014).
    Cast {
        spell: ItemRef,
        at: (i32, i32),
    },
    /// Perform a known technique at a map tile (ADR 0024).
    Perform {
        technique: ItemRef,
        at: (i32, i32),
    },
    /// Take up a known style, or set aside the one followed (ADR 0019).
    FollowStyle(ItemRef),
    /// Study a carried item's lesson (ADR 0017).
    Study(ItemRef),
    /// Take a carried item apart (`craft::salvage`): it is used up, what it returns
    /// is carried, and its recipe is learned the first time.
    Salvage(ItemRef),
    /// Sell a carried item with worth at the inn, at camp (`prosperity`).
    Sell(ItemRef),
    /// Deliver a carried find to the building site beside you, at camp (`prosperity`).
    Deliver(ItemRef),
    /// Put a carried thing in your box at the inn, at camp (`prosperity`).
    Deposit(ItemRef),
    /// Give up a tally at the inn for what its box holds (`prosperity`).
    Claim(ItemRef),
    /// Use a carried item that is used on the spot (a knotted rope, beside a chasm).
    Use(ItemRef),
    /// Close an open door beside you.
    Close,
    /// Start or stop sprinting (`sprint`).
    Sprint,
    /// Douse the held light, or light it again (`light::douse`).
    Light,
    /// Take the stairs down (`dive`).
    Descend,
    /// At a dungeon's entrance: start the dive on this floor, one of `fix::starts`.
    Start(u32),
    /// Take the stairs up, back to camp (`dive`).
    Ascend,
    /// Take or bury the last life's remains, stood on (`remains`).
    Tend(RemainsChoice),
    /// Make a known recipe, an index into `craft::recipes`; a slot's chosen
    /// carried material, or `None` for the first that fits
    /// (docs/plans/crafting.md).
    Craft {
        recipe: u32,
        inputs: [Option<ItemRef>; MAX_SLOTS],
    },
}

/// What is done with the last life's remains (docs/plans/lineage-first.md, slice 3). Leaving
/// them is doing nothing: they wait for the next dive there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemainsChoice {
    /// The gear, as found, into the pack.
    Take,
    /// Laid to rest: a small boon and a told line.
    Bury,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposite_directions_have_opposite_deltas() {
        assert_eq!(Dir::N.delta(), (0, -1));
        assert_eq!(Dir::S.delta(), (0, 1));
        assert_eq!(Dir::NE.delta(), (1, -1));
        assert_eq!(Dir::SW.delta(), (-1, 1));
    }
}
