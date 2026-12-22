use crate::base::entity::{Hostile, Summoned};
use crate::base::side::*;
use crate::base::state::Reads;
use crate::testkit::bare_state;
use crate::testkit::thing;
use hecs::Entity;

#[test]
fn a_summon_takes_its_owners_side() {
    let mut state = bare_state();
    let player = state.player;
    let shaman = thing("shaman").health(5).hostile().make(&mut state);
    let wolf = thing("wolf").health(5).summoned_by(player).make(&mut state);
    let imp = thing("imp").health(5).summoned_by(shaman).make(&mut state);
    let world = &state.world;
    assert_eq!(side(Reads::of(world), wolf), Side::Player);
    assert_eq!(side(Reads::of(world), imp), Side::Hostile);
    assert!(enemies(Reads::of(world), wolf, imp));
    assert!(!enemies(Reads::of(world), player, wolf));
    assert!(enemies(Reads::of(world), player, shaman));
}
