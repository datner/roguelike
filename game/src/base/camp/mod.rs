//! Camp (docs/plans/dives.md, docs/specs/camp-generation.md): the safe place between dives. The
//! site is hand-drawn in `data/camp.ron` (`site`); what has grown on it is the stored layout the
//! lineage file keeps (`layout`); the one-armed man's scene and the first dive's fix are `scene`.
//! Each entrance is stairs down into a dungeon; a workbench is where things are made
//! (docs/plans/crafting.md).

pub mod back;
mod building;
pub mod check;
pub mod furnish;
pub mod household;
pub mod layout;
pub mod lots;
pub mod rooms;
mod scene;
pub mod shell;
mod site;
pub mod wear;

use rand_pcg::Pcg64;

use crate::base::resolve::Mutate;

pub(crate) use building::install as install_settlement;
pub use building::{
    Building, Door, Feature, Fill, Household, Piece, Room, Settlement, Slot, Strongbox, Takes,
    Tier, Trade, settlement,
};
pub use household::{Refusal, Tuning, rise, set_tuning, settle};
pub use layout::{CampLayout, CellSet, LotId};
pub use scene::{Beat, FirstDive, Scene};
pub(crate) use scene::{fix, words};
pub(crate) use site::CampFile;
pub(crate) use site::install as install_camp;
pub use site::{Camp, camp, with_camp};

/// The stream one camp operation draws from: placing household `household` in homecoming cycle
/// `cycle` (docs/specs/camp-generation.md, Determinism). Each operation seeds its own, so placing
/// one household never shifts another's draws.
pub fn seed(world_seed: u64, cycle: u64, household: layout::HouseholdId) -> Pcg64 {
    let seed = crate::zone::mix(crate::zone::mix(world_seed, cycle), u64::from(household));
    Pcg64::new(u128::from(seed), crate::rng::stream::CAMP)
}

/// Gives a game the camp its lineage has grown (docs/specs/camp-generation.md, The stored camp),
/// which a homecoming builds the camp floor from.
pub fn set_layout(state: &mut crate::base::state::GameState, layout: CampLayout) {
    state.beside().given.insert(layout);
}

/// The camp the game was given, or an ungrown one.
pub fn layout(state: &crate::base::state::GameState) -> CampLayout {
    state
        .given()
        .get::<CampLayout>()
        .cloned()
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
    pub(crate) use super::site::tests::test_camp;

    /// A fresh lineage's camp has grown nothing, and the file keeps that through a write and a
    /// read.
    #[test]
    fn an_empty_layout_round_trips_the_lineage_file() {
        let blueprints = crate::testkit::blueprints();
        let site = &crate::base::camp::camp(&blueprints)
            .expect("a camp ships")
            .map;
        let lineage = crate::base::legacy::Lineage {
            camp: super::CampLayout::empty(site.width, site.height),
            ..Default::default()
        };
        let text = crate::base::legacy::to_ron(&lineage).unwrap();
        let read = crate::base::legacy::from_ron(&text).unwrap();
        assert_eq!(read.camp, lineage.camp);
        assert_eq!(read.version, crate::base::legacy::LINEAGE_VERSION);
        // A file from before the camp grew reads as nothing grown.
        let old = "(version: 2, records: [])";
        assert_eq!(
            crate::base::legacy::from_ron(old).unwrap().camp,
            super::CampLayout::default()
        );
    }

    /// With nothing grown, the camp a fresh lineage starts in is the site as drawn.
    #[test]
    fn a_fresh_lineages_camp_floor_is_the_site() {
        let blueprints = crate::testkit::blueprints();
        let site = crate::base::camp::camp(&blueprints)
            .expect("a camp ships")
            .map
            .clone();
        let lineage = crate::base::legacy::Lineage {
            camp: super::CampLayout::empty(site.width, site.height),
            ..Default::default()
        };
        let state = crate::start::new_of(3, blueprints, None, &lineage).unwrap();
        assert_eq!(state.place, crate::base::dive::Place::Camp);
        assert_eq!(state.board.terrain, site);
        assert_eq!((site.width, site.height), (160, 60));
    }

    /// A grown camp's furniture stands on the camp floor, each piece where the layout put it.
    #[test]
    fn a_grown_camps_furniture_stands_on_its_floor() {
        let (_, layout, settled) = super::household::grow(4, 6);
        assert!(settled > 0);
        let pieces: Vec<((i32, i32), String)> = layout
            .households
            .iter()
            .flat_map(|s| &s.buildings)
            .flat_map(|b| b.pieces.clone())
            .collect();
        assert!(!pieces.is_empty());
        let lineage = crate::base::legacy::Lineage {
            camp: layout,
            ..Default::default()
        };
        let state = crate::start::new_of(3, crate::testkit::blueprints(), None, &lineage).unwrap();
        let furniture: Vec<(i32, i32)> = state
            .select::<(&crate::entity::Position, &crate::entity::Furniture)>()
            .iter()
            .map(|(at, _)| (at.x, at.y))
            .collect();
        for (at, id) in &pieces {
            assert!(furniture.contains(at), "the {id} at {at:?} was not spawned");
        }
    }

    /// A camp grown by `grow(n)` comes back from the save's sidecar unchanged and writes the same
    /// text again, and the text stays small: run-packed, not a line a word or cell.
    #[test]
    fn a_grown_camp_survives_the_sidecar() {
        let (_, layout, settled) = super::household::grow(4, 12);
        assert!(settled > 0);
        let lineage = crate::base::legacy::Lineage {
            camp: layout.clone(),
            ..Default::default()
        };
        let blueprints = crate::testkit::blueprints;
        let state = crate::start::new_of(3, blueprints(), None, &lineage).unwrap();
        let text = crate::save::camp_to_ron(&state).unwrap();
        let read = crate::save::camp_from_ron(&text).expect("the sidecar reads");
        assert_eq!(read, layout);
        let mut again = crate::start::new_of(3, blueprints(), None, &Default::default()).unwrap();
        super::set_layout(&mut again, read);
        crate::testkit::same_save(&crate::save::camp_to_ron(&again).unwrap(), &text);
        assert!(text.len() < 100_000, "the sidecar is {} bytes", text.len());
        // Another version, or nonsense, is no camp rather than a wrong one.
        assert!(crate::save::camp_from_ron(&text.replacen('1', "9", 1)).is_none());
        assert!(crate::save::camp_from_ron("junk").is_none());
    }

    #[test]
    fn each_operation_draws_its_own_stream() {
        use rand::Rng;
        let draw = |cycle, household| super::seed(7, cycle, household).next_u64();
        assert_eq!(draw(1, 2), draw(1, 2));
        assert_ne!(draw(1, 2), draw(1, 3));
        assert_ne!(draw(1, 2), draw(2, 2));
    }
}
