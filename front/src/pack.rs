//! The Inventory tab's rows (docs/plans/pack.md): equal carried things as
//! one stack, under a section, so the player sees what they have at a
//! glance. Stacks exist only here: the world keeps one entity per item
//! (ADR 0010), so saves and commands are untouched.

use std::collections::BTreeSet;

use game::{ItemRef, ItemView};

use crate::input::OverlayInput;

/// Where a row is listed, in the order the sections are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    Gear,
    Ammunition,
    Reading,
    Tools,
    Materials,
    Other,
}

impl Section {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gear => "Gear",
            Self::Ammunition => "Ammunition",
            Self::Reading => "Reading",
            Self::Tools => "Tools",
            Self::Materials => "Materials",
            Self::Other => "Other",
        }
    }

    /// The first section whose part the item has. Ammunition is asked
    /// before gear, so arrows are never counted as gear.
    fn of(view: &ItemView) -> Self {
        if view.ammo {
            Self::Ammunition
        } else if view.fits.is_some() {
            Self::Gear
        } else if view.lesson {
            Self::Reading
        } else if view.usable {
            Self::Tools
        } else if view.material {
            Self::Materials
        } else {
            Self::Other
        }
    }
}

/// One line of the Inventory tab: one or more equal carried things.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackRow {
    /// The stack's items, in pickup order; a key acts on the first.
    pub items: Vec<ItemRef>,
    /// The first item's view; every item in the stack has an equal one.
    pub view: ItemView,
    pub section: Section,
    /// Gained since the tab was last shown: tagged, and first in its section.
    pub new: bool,
}

impl PackRow {
    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn is_new(&self) -> bool {
        self.new
    }
}

/// The carried things as rows: stacked, sorted by section, new rows first
/// in their section, then pickup order (of each stack's first item). `new`
/// holds the items gained since the tab was last shown.
pub fn rows(items: &[ItemView], new: &BTreeSet<ItemRef>) -> Vec<PackRow> {
    let mut rows: Vec<PackRow> = Vec::new();
    for view in items {
        let is_new = new.contains(&view.item);
        if let Some(row) = rows
            .iter_mut()
            .find(|row| row.new == is_new && same_thing(&row.view, view))
        {
            row.items.push(view.item);
        } else {
            rows.push(PackRow {
                items: vec![view.item],
                view: view.clone(),
                section: Section::of(view),
                new: is_new,
            });
        }
    }
    // Stable: pickup order holds among equals.
    rows.sort_by_key(|row| (row.section, !row.new));
    rows
}

/// Equal in everything shown but which item it is.
fn same_thing(a: &ItemView, b: &ItemView) -> bool {
    ItemView {
        item: b.item,
        ..a.clone()
    } == *b
}

/// What can be done to a carried thing, as the inputs that do it: the Enter
/// menu, the hint line and the row's verbs all read this. Each comes from a
/// part the thing has, so a row never offers what the game would refuse;
/// Drop is always last.
pub fn item_actions(view: &ItemView) -> Vec<(&'static str, OverlayInput)> {
    use OverlayInput::{
        Claim, Deliver, Deposit, Drop, Nock, Quiver, Salvage, Select, Sell, Study, Use,
    };
    let mut actions = Vec::new();
    if view.ammo {
        actions.extend([("Nock", Nock), ("Put in quiver", Quiver)]);
    }
    if view.usable {
        actions.push(("Use", Use));
    }
    if view.lesson {
        actions.push(("Study", Study));
    }
    if view.fits.is_some() && !view.ammo {
        actions.push(("Equip", Select));
    }
    if view.salvage {
        actions.push(("Take apart", Salvage));
    }
    if view.sell {
        actions.push(("Sell", Sell));
    }
    if view.deliver {
        actions.push(("Deliver", Deliver));
    }
    if view.deposit {
        actions.push(("Leave at the inn", Deposit));
    }
    if view.claim {
        actions.push(("Claim the box", Claim));
    }
    actions.push(("Drop", Drop));
    actions
}

/// The row's verbs, as shown beside its name: every action but Drop, which
/// every row has, lowercased.
pub fn verbs(view: &ItemView) -> String {
    item_actions(view)
        .into_iter()
        .filter(|&(_, input)| input != OverlayInput::Drop)
        .map(|(label, _)| label.to_lowercase())
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

#[cfg(test)]
mod tests {
    use game::{PartKind, Rgb, SpawnSeq};

    use super::*;

    fn view(seq: u64, name: &str) -> ItemView {
        ItemView {
            item: ItemRef(SpawnSeq(seq)),
            name: name.to_string(),
            glyph: '?',
            fg: Rgb(200, 200, 200),
            fits: None,
            ammo: false,
            note: None,
            trains: Vec::new(),
            lesson: false,
            salvage: false,
            sell: false,
            deliver: false,
            deposit: false,
            claim: false,
            usable: false,
            material: false,
            facts: Vec::new(),
        }
    }

    fn sapling(seq: u64) -> ItemView {
        ItemView {
            material: true,
            ..view(seq, "sapling")
        }
    }

    fn bow(seq: u64) -> ItemView {
        ItemView {
            fits: Some(PartKind::Hand),
            salvage: true,
            ..view(seq, "crude bow")
        }
    }

    #[test]
    fn equal_items_stack_and_keep_pickup_order() {
        let items = [sapling(1), bow(2), sapling(3), sapling(4)];
        let rows = rows(&items, &BTreeSet::new());
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].view.name, "crude bow");
        assert_eq!(rows[1].section, Section::Materials);
        assert_eq!(rows[1].items, [1, 3, 4].map(|seq| ItemRef(SpawnSeq(seq))));
        assert_eq!(rows[1].count(), 3);
    }

    #[test]
    fn a_new_item_does_not_stack_with_an_old_one() {
        let items = [sapling(1), sapling(2)];
        let new = BTreeSet::from([ItemRef(SpawnSeq(2))]);
        let rows = rows(&items, &new);
        assert_eq!(rows.len(), 2);
        assert!(rows[0].is_new());
        assert_eq!(rows[0].items, [ItemRef(SpawnSeq(2))]);
    }

    #[test]
    fn sections_follow_the_first_matching_part() {
        let arrow = ItemView {
            ammo: true,
            fits: Some(PartKind::Back),
            ..view(1, "arrow")
        };
        let memoir = ItemView {
            lesson: true,
            salvage: true,
            ..view(2, "memoir")
        };
        let rope = ItemView {
            usable: true,
            ..view(3, "rope")
        };
        let items = [arrow, memoir, rope, sapling(4), bow(5), view(6, "silver")];
        let new = BTreeSet::from([ItemRef(SpawnSeq(5))]);
        let sections: Vec<(String, Section, bool)> = rows(&items, &new)
            .into_iter()
            .map(|row| (row.view.name, row.section, row.new))
            .collect();
        // The new bow is tagged and stays in its own section.
        let expected = [
            ("crude bow", Section::Gear, true),
            ("arrow", Section::Ammunition, false),
            ("memoir", Section::Reading, false),
            ("rope", Section::Tools, false),
            ("sapling", Section::Materials, false),
            ("silver", Section::Other, false),
        ]
        .map(|(name, section, new)| (name.to_string(), section, new));
        assert_eq!(sections, expected);
    }

    #[test]
    fn quivers_with_different_loads_stay_apart() {
        let quiver = |seq, note: &str| ItemView {
            fits: Some(PartKind::Back),
            note: Some(note.to_string()),
            ..view(seq, "quiver")
        };
        let rows = rows(&[quiver(1, "12/20"), quiver(2, "20/20")], &BTreeSet::new());
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn verbs_name_every_action_but_drop() {
        assert_eq!(verbs(&bow(1)), "equip \u{b7} take apart");
        assert_eq!(verbs(&sapling(1)), "");
    }

    #[test]
    fn a_thing_with_worth_at_camp_offers_sell_before_drop() {
        let ore = ItemView {
            sell: true,
            ..view(1, "ironstone")
        };
        let labels: Vec<_> = item_actions(&ore).into_iter().map(|(l, _)| l).collect();
        assert_eq!(labels, ["Sell", "Drop"]);
        assert_eq!(verbs(&ore), "sell");
    }
}
