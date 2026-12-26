//! The stored camp (docs/specs/camp-generation.md, The stored camp): the lots, lanes, households
//! and wear the camp has grown on its site, kept in the lineage file. It is history, never
//! regenerated from seeds: a content change (a wider smithy) must not move a standing building.
//! Pure data over the site's cells, outside the ECS; `dive::camp_floor` turns it into a floor.

use serde::{Deserialize, Serialize};

/// A lot's index in `CampLayout::lots`; lots are never removed or renumbered.
pub type LotId = usize;

/// A settled household's id: monotonic, never reused, so the CAMP stream seeded from it
/// (`camp::seed`) is the household's alone.
pub type HouseholdId = u32;

/// A set of the site's cells, as bits in row-major order. Lot cells, lanes and occupancy are set
/// operations done thousands of times per placement; camplab's `BTreeSet`s and per-call
/// `Vec<bool>`s were most of its slowness.
///
/// Stored as `(width, height, runs)`, a run being `(start, len)` over row-major cell indices
/// (sorted and maximal, so one set has one text): a lot is a handful of runs, where the bitset's
/// words were a line each, 150 of them, however small the lot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CellSet {
    width: i32,
    height: i32,
    bits: Vec<u64>,
}

type Packed = (i32, i32, Vec<(u32, u32)>);

impl Serialize for CellSet {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for (x, y) in self.iter() {
            let i = u32::try_from(y * self.width + x).unwrap_or(0);
            match runs.last_mut() {
                Some((start, len)) if *start + *len == i => *len += 1,
                _ => runs.push((i, 1)),
            }
        }
        (self.width, self.height, runs).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for CellSet {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (width, height, runs) = Packed::deserialize(deserializer)?;
        let mut set = CellSet::new(width, height);
        let w = i64::from(set.width.max(1));
        for (start, len) in runs {
            for i in i64::from(start)..i64::from(start) + i64::from(len) {
                if let (Ok(x), Ok(y)) = (i32::try_from(i % w), i32::try_from(i / w)) {
                    set.insert((x, y));
                }
            }
        }
        Ok(set)
    }
}

/// `wear` as `(value, count)` runs: a camp's paths are a few worn strips on 9,600 cells.
mod wear_runs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(wear: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        let mut runs: Vec<(u8, u32)> = Vec::new();
        for &value in wear {
            match runs.last_mut() {
                Some((last, count)) if *last == value => *count += 1,
                _ => runs.push((value, 1)),
            }
        }
        runs.serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let runs = Vec::<(u8, u32)>::deserialize(deserializer)?;
        Ok(runs
            .into_iter()
            .flat_map(|(value, count)| {
                std::iter::repeat_n(value, usize::try_from(count).unwrap_or(0))
            })
            .collect())
    }
}

impl CellSet {
    /// No cells, over a `width`×`height` site.
    pub fn new(width: i32, height: i32) -> Self {
        let cells = usize::try_from(width.max(0) * height.max(0)).unwrap_or(0);
        Self {
            width: width.max(0),
            height: height.max(0),
            bits: vec![0; cells.div_ceil(64)],
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    /// The bit of `(x, y)`, `None` off the site.
    fn index(&self, (x, y): (i32, i32)) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        usize::try_from(y * self.width + x).ok()
    }

    pub fn contains(&self, at: (i32, i32)) -> bool {
        self.index(at).is_some_and(|i| {
            self.bits
                .get(i / 64)
                .is_some_and(|word| word >> (i % 64) & 1 == 1)
        })
    }

    /// Adds `at`; a cell off the site is ignored.
    pub fn insert(&mut self, at: (i32, i32)) {
        if let Some(i) = self.index(at)
            && let Some(word) = self.bits.get_mut(i / 64)
        {
            *word |= 1 << (i % 64);
        }
    }

    pub fn remove(&mut self, at: (i32, i32)) {
        if let Some(i) = self.index(at)
            && let Some(word) = self.bits.get_mut(i / 64)
        {
            *word &= !(1 << (i % 64));
        }
    }

    pub fn len(&self) -> usize {
        self.bits
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum()
    }

    pub fn is_empty(&self) -> bool {
        self.bits.iter().all(|&word| word == 0)
    }

    /// Adds every cell of `other` (a set over the same site).
    pub fn union_with(&mut self, other: &Self) {
        for (word, theirs) in self.bits.iter_mut().zip(&other.bits) {
            *word |= theirs;
        }
    }

    /// Keeps only the cells `other` also has.
    pub fn intersect_with(&mut self, other: &Self) {
        for (word, theirs) in self.bits.iter_mut().zip(&other.bits) {
            *word &= theirs;
        }
    }

    /// Drops every cell of `other`.
    pub fn difference_with(&mut self, other: &Self) {
        for (word, theirs) in self.bits.iter_mut().zip(&other.bits) {
            *word &= !theirs;
        }
    }

    /// Whether the two share a cell.
    pub fn intersects(&self, other: &Self) -> bool {
        self.bits
            .iter()
            .zip(&other.bits)
            .any(|(word, theirs)| word & theirs != 0)
    }

    /// The cells in row-major order, so ties broken by iteration order break on cell order
    /// (docs/specs/camp-generation.md, Determinism).
    pub fn iter(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        let width = self.width.max(1);
        self.bits.iter().enumerate().flat_map(move |(w, &word)| {
            let mut rest = word;
            std::iter::from_fn(move || {
                if rest == 0 {
                    return None;
                }
                let bit = rest.trailing_zeros();
                rest &= rest - 1;
                let i = i32::try_from(w * 64).ok()? + i32::try_from(bit).ok()?;
                Some((i % width, i / width))
            })
        })
    }
}

/// The camp grown on its site, as the lineage file keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampLayout {
    /// Index is `LotId`; never removed or renumbered.
    pub lots: Vec<Lot>,
    /// Every cut's alley: reserved access, shown only where a door's walk wears it.
    pub lanes: CellSet,
    pub households: Vec<Settled>,
    /// How worn each site cell is, row-major.
    #[serde(with = "wear_runs")]
    pub wear: Vec<u8>,
    /// Newcomers' staked lots whose buildings have not opened (docs/plans/prosperity.md, A
    /// newcomer's interest becomes a site).
    #[serde(default)]
    pub sites: Vec<Site>,
    /// Water a walk has bridged: rubble from then on (`lay`), drawn as a bridge.
    #[serde(default)]
    pub bridges: CellSet,
}

/// A newcomer's interest: its lot staked and its buildings placed by `settle`, held back from
/// `households` (so nothing is laid, charged or worn) until every slot of its list is filled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    /// The household as it will stand once it opens.
    pub settled: Settled,
    /// Outside its front door: where its pile lies and the newcomer camps.
    pub at: (i32, i32),
    /// Each slot's state, in its household's slot order.
    pub slots: Vec<SlotState>,
    /// What has been delivered, by name, oldest first: goods stay, never sold.
    pub pile: Vec<String>,
}

/// How far one slot of a site's list has come.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotState {
    /// Worth of finds delivered to it.
    pub delivered: u32,
    /// Cycles until its order arrives, once the purse has paid for it.
    pub ordered: Option<u32>,
    /// How it was filled, once it is.
    pub filled: Option<Filled>,
}

/// What filled a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Filled {
    Found,
    Bought,
}

impl CampLayout {
    /// `site` with what has grown on it: each standing building's shell. A furnished piece, a
    /// lot's back and worn paths are laid by the slices that make them (docs/plans/camp-growth.md).
    pub fn lay(&self, site: &crate::map::Terrain) -> crate::map::Terrain {
        use crate::map::Tile;
        let mut terrain = site.clone();
        for (x, y) in self.bridges.iter() {
            terrain.set(x, y, crate::map::Tile::Rubble);
        }
        let standing = self
            .households
            .iter()
            .flat_map(|settled| &settled.buildings);
        for &((x, y), tile) in standing.flat_map(|building| &building.tiles) {
            let tile = match tile {
                ShellTile::Wall | ShellTile::Fence => Tile::Wall,
                ShellTile::Door => Tile::Door,
                ShellTile::Floor | ShellTile::OpenSide | ShellTile::Yard => Tile::Floor,
            };
            terrain.set(x, y, tile);
        }
        terrain
    }

    /// Nothing grown yet on a `width`×`height` site: what a fresh lineage starts from.
    pub fn empty(width: i32, height: i32) -> Self {
        let cells = usize::try_from(width.max(0) * height.max(0)).unwrap_or(0);
        Self {
            lots: Vec::new(),
            lanes: CellSet::new(width, height),
            households: Vec::new(),
            wear: vec![0; cells],
            sites: Vec::new(),
            bridges: CellSet::new(width, height),
        }
    }
}

/// Land a household may take.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lot {
    pub cells: CellSet,
    pub taken: Option<HouseholdId>,
}

/// A household on its lot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settled {
    pub id: HouseholdId,
    /// Its id in `data/camp/households.ron`.
    pub kind: String,
    /// `None` for the inn, which stands on the camp's held ground (`Camp.inn`), never a lot.
    pub lot: Option<LotId>,
    /// Front first.
    pub buildings: Vec<Standing>,
    pub back: Vec<((i32, i32), BackTile)>,
}

/// A building as it stands, flattened to site cells when it was stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    /// Its id in `data/camp/buildings/`.
    pub kind: String,
    pub tiles: Vec<((i32, i32), ShellTile)>,
    /// The blueprint of each furniture tile.
    pub pieces: Vec<((i32, i32), String)>,
    /// The cell outside its door its paths start from.
    pub door_out: (i32, i32),
    pub stage: Stage,
    /// Each room's kind and floor cells (row-major), the common room its door opens into first.
    /// Empty for a building with one undivided floor.
    #[serde(default)]
    pub rooms: Vec<(String, Vec<(i32, i32)>)>,
}

/// What a building's shell lays on a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShellTile {
    Wall,
    Floor,
    Door,
    /// The side of a workshop left open to its yard.
    OpenSide,
    Fence,
    Yard,
}

/// What the back of a lot lays on a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackTile {
    Garden,
    Coop,
    Pen,
    /// The lot's edge where it meets a neighbour, so a homestead reads as one (never along a
    /// way: that side stays open).
    Fence,
}

/// How a building is doing (docs/plans/prosperity.md); only stored here, its looks per stage are
/// prosperity's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    #[default]
    Thriving,
    Struggling,
    Shuttered,
    Ruin,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_set_holds_its_cells_in_row_major_order() {
        let mut set = CellSet::new(160, 60);
        for at in [(5, 2), (0, 0), (159, 59), (70, 1)] {
            set.insert(at);
        }
        set.insert((160, 0));
        assert_eq!(
            set.iter().collect::<Vec<_>>(),
            vec![(0, 0), (70, 1), (5, 2), (159, 59)]
        );
        assert_eq!(set.len(), 4);
        set.remove((70, 1));
        assert!(!set.contains((70, 1)));
        let mut other = CellSet::new(160, 60);
        other.insert((5, 2));
        assert!(set.intersects(&other));
        set.difference_with(&other);
        assert!(!set.intersects(&other));
    }
}
