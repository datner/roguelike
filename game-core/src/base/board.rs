//! The board: the map a floor or the camp is laid on, and everything that is true of it only.
//! One struct, so entering a new floor or camp replaces it whole and no field of the old one
//! can be left stale (`explore_slivers` once had to be reset by hand beside the map).

use crate::base::floor::Placed;
use crate::base::state::Memory;
use crate::map::Terrain;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Board {
    #[serde(with = "crate::base::save::saved_runs")]
    pub terrain: Terrain,
    /// What the player sees now and remembers of this map.
    pub memory: Memory,
    /// The vaults stamped here (`vault.rs`): their things are placed, and their footprints
    /// kept clear of encounters.
    pub vaults: Vec<Placed>,
    /// The halls dug here (`figure::Laid`), each its disc: where a `Spot::Hall` group stands.
    /// Empty in an old save.
    #[serde(default)]
    pub halls: Vec<Vec<(i32, i32)>>,
    /// Whether auto-explore has ended its first pass here, which leaves slivers once the
    /// stairs are known: from then on it explores them too.
    pub explore_slivers: bool,
}

impl Board {
    /// A player who has seen nothing of `map`, with no vaults or halls yet.
    pub fn new(terrain: Terrain) -> Self {
        Self {
            memory: Memory::unseen(&terrain),
            terrain,
            vaults: Vec::new(),
            halls: Vec::new(),
            explore_slivers: false,
        }
    }

    /// Steps onto a new map: the old board and all it held are gone.
    pub fn enter(&mut self, terrain: Terrain, vaults: Vec<Placed>, halls: Vec<Vec<(i32, i32)>>) {
        *self = Self {
            vaults,
            halls,
            ..Self::new(terrain)
        };
    }
}
