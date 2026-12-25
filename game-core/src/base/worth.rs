//! What a find is worth (docs/plans/prosperity.md): the part that makes a
//! thing a valuable rather than junk. A find has it only if it passes one of
//! the three uses (feed the camp, show it, trade it out); the surface-common
//! has none, and junk is fine.

use serde::{Deserialize, Serialize};

/// What kind of worth: decides which use of the camp takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tag {
    Ore,
    Food,
    Trophy,
    Goods,
}

/// Coin by kind of worth: one homecoming's sales.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sales {
    pub ore: u64,
    pub food: u64,
    pub trophy: u64,
    pub goods: u64,
}

impl Sales {
    pub fn add(&mut self, worth: Worth) {
        let value = u64::from(worth.value);
        let slot = match worth.tag {
            Tag::Ore => &mut self.ore,
            Tag::Food => &mut self.food,
            Tag::Trophy => &mut self.trophy,
            Tag::Goods => &mut self.goods,
        };
        *slot = slot.saturating_add(value);
    }

    pub fn of(&self, tag: Tag) -> u64 {
        match tag {
            Tag::Ore => self.ore,
            Tag::Food => self.food,
            Tag::Trophy => self.trophy,
            Tag::Goods => self.goods,
        }
    }

    pub fn total(&self) -> u64 {
        self.ore
            .saturating_add(self.food)
            .saturating_add(self.trophy)
            .saturating_add(self.goods)
    }
}

/// The camp's coin (docs/plans/prosperity.md): one number for many pockets, a concession that
/// stays. The purse carries over, so a big haul is worth more than a small one; income, the
/// last few homecomings' sales, is what newcomers judge the camp by. The lineage keeps it
/// (`Lineage.purse`), never a single life.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Purse {
    pub coin: u64,
    /// Sold since the last homecoming; closed into `income` by the next cycle.
    pub sold: Sales,
    /// Each recent homecoming's sales, newest first, at most `Prosperity.window` long.
    pub income: Vec<Sales>,
}

/// A value and the kind it counts as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worth {
    pub value: u32,
    pub tag: Tag,
}
