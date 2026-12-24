//! Bottoms (docs/plans/bottoms.md): the guardians a lineage meets on a dungeon's bottom
//! floors. A guardian met is kept by the lineage, as a hint seen is, so the next life knows it.

use crate::dive::Place;
use crate::entity::{Dead, Made, Position};
use crate::state::GameState;

/// After the player's view is refreshed: on a bottom floor, every living guardian of the phase
/// in view is met. Sight only, as `lore::sight` is. The lineage keeps the blueprint name
/// (`Made`), never the display name.
/// The guardians of the phase in view on a bottom floor, by blueprint name.
pub(crate) fn look(state: &GameState) -> Vec<String> {
    let (dungeon, floor) = match &state.place {
        Place::Floor { dungeon, floor, .. } => (dungeon.clone(), *floor),
        _ => return Vec::new(),
    };
    let Some(phase) = crate::phase::current(state).map(|phase| phase.key.clone()) else {
        return Vec::new();
    };
    let Some(dungeon) = crate::dungeon::dungeon(&state.blueprints, &dungeon) else {
        return Vec::new();
    };
    if !dungeon.is_bottom(floor) {
        return Vec::new();
    }
    let guardians: Vec<String> = dungeon
        .bottom_guardians(&phase)
        .into_iter()
        .map(str::to_string)
        .collect();
    let player = state.player();
    state
        .select::<(hecs::Entity, &Position, &Made)>()
        .without::<&Dead>()
        .iter()
        .filter(|&(entity, pos, made)| {
            entity != player
                && state.ground.memory.visible.get(pos.x, pos.y) == Some(&true)
                && guardians.contains(&made.0)
        })
        .map(|(_, _, made)| made.0.clone())
        .collect()
}

/// Keeps the guardians `look` met: the lineage remembers them forever.
pub(crate) fn keep(kept: &mut crate::state::Kept, met: Vec<String>) {
    kept.met_guardians.extend(met);
}

/// `look` then `keep`, for a caller that holds the whole state (generation,
/// tests). Inside the bracket, call the two halves from `Resolve`.
#[cfg(test)]
pub(crate) fn meet(state: &mut GameState) {
    let met = look(state);
    keep(state.kept_mut(), met);
}

#[cfg(test)]
mod tests {
    use super::meet;
    use crate::dive::Place;
    use crate::entity::Position;
    use crate::state::GameState;

    /// A state on a bottom floor of the first dungeon (or floor 1 when `bottom` is false), in its
    /// first phase, with that phase's first guardian standing in view beside the player.
    fn guarded(bottom: bool) -> (GameState, String) {
        let blueprints = crate::assembly::content::load(&crate::testkit::data()).unwrap();
        let mut state = crate::start::bare(1, blueprints).unwrap();
        let dungeon_key = crate::dungeon::first(&state.blueprints)
            .unwrap()
            .to_string();
        let dungeon = crate::dungeon::dungeon(&state.blueprints, &dungeon_key)
            .unwrap()
            .clone();
        let phase = crate::phase::list(&state.blueprints)[0].key.clone();
        let guardian = dungeon.bottom_guardians(&phase)[0].to_string();
        let floor = if bottom {
            (1..).find(|&f| dungeon.is_bottom(f)).unwrap()
        } else {
            1
        };
        state.place = Place::Floor {
            dungeon: dungeon_key,
            phase,
            dive: 1,
            floor,
        };
        let player = state.player();
        let at = *state.part::<Position>(player).unwrap();
        state
            .spawn(crate::spawn::Spawn::blueprint(&guardian).at(at.x + 1, at.y))
            .unwrap();
        state.ground.memory.visible.set(at.x + 1, at.y, true);
        (state, guardian)
    }

    #[test]
    fn bottom_meet_remembers_a_guardian_on_the_bottom_for_the_next_life() {
        let (mut state, guardian) = guarded(true);
        meet(&mut state);
        assert!(state.kept().met_guardians.contains(&guardian));
        let mut record = crate::legacy::record(&state, "Ana");
        record.brought_home = vec!["Idol".into()];
        let blueprints = crate::assembly::content::load(&crate::testkit::data()).unwrap();
        let next = crate::start::new_in_lineage(1, blueprints, None, &[record]).unwrap();
        assert!(next.kept().met_guardians.contains(&guardian));
        assert!(next.kept().known_relics.contains("Idol"));
        assert!(next.kept().brought_home.is_empty());
    }

    #[test]
    fn bottom_meet_ignores_a_guardian_on_another_floor() {
        let (mut state, _) = guarded(false);
        meet(&mut state);
        assert!(state.kept().met_guardians.is_empty());
    }
}
