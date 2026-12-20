use hecs::Entity;

use crate::entity::{Dead, Summoned};
use crate::fx;
use crate::grammar::Subject;
use crate::holding;
use crate::state::GameState;

use crate::command::Command;

/// The player is marked `Dead` and kept, so the frontend can still show
/// them; everything else is marked `Dead` too and despawned with its
/// attachments once the queue has drained (`apply_commands`).
pub(crate) fn die(state: &mut GameState, entity: Entity) {
    // The corpse outlives the rest of the drain, so a second `Die` must not
    // log another death or leave a second set of yields.
    if !state.world.contains(entity) || state.world.satisfies::<&Dead>(entity) {
        return;
    }
    if entity == state.player {
        let (killer, amount, ..) = state
            .last_hurt
            .clone()
            .unwrap_or_else(|| ("something unseen".to_string(), 0, false, false));
        let place = match crate::dive::place_view(state) {
            crate::dive::PlaceView::Camp { .. } => "camp".to_string(),
            crate::dive::PlaceView::Floor { dungeon, floor, .. } => {
                crate::grammar::capitalize(&format!("{dungeon}, floor {floor}"))
            }
        };
        let floor = match crate::dive::place_view(state) {
            crate::dive::PlaceView::Camp { .. } => None,
            crate::dive::PlaceView::Floor { dungeon, floor, .. } => Some((dungeon, floor)),
        };
        let just_woken = !state.resting
            && state.last_rest.is_some_and(|ended| {
                state.now.turn().saturating_sub(ended) <= crate::rest::JUST_WOKEN
            });
        state.death = Some(crate::view::DeathView {
            killer,
            amount,
            outnumbered: crate::combat::outnumbered(state, entity),
            rest_left: matches!(state.place, crate::dive::Place::Floor { .. })
                .then(|| crate::rest::budget(state))
                .flatten(),
            place,
            floor,
            resting: state.resting,
            just_woken,
            facts: crate::telling::Facts::default(),
        });
        let facts = crate::telling::facts::of_death(state);
        if let Some(death) = state.death.as_mut() {
            death.facts = facts;
        }
    }
    let dying = Subject::of(state.reads(), entity);
    state.log.push(dying.sentence("die", ""));
    fx::died(state, entity);
    let summons: Vec<Entity> = state
        .world
        .query::<(Entity, &Summoned)>()
        .iter()
        .filter(|&(_, summoned)| summoned.owner == entity)
        .map(|(summon, _)| summon)
        .collect();
    for summon in summons {
        state
            .commands
            .push_back(Command::from(crate::verbs::Dismiss(summon)));
    }
    if entity == state.player {
        state.game_over = true;
        state.give(entity, Dead);
        return;
    }
    crate::craft::leave_yields(state, entity);
    state.give(entity, Dead);
    state.reaping.push(entity);
}

/// `Command::UseUp` applier.
pub(crate) fn use_up(state: &mut GameState, holder: Entity, item: Entity) {
    if !holding::carried(state.reads(), holder).contains(&item) {
        return;
    }
    let used = Subject::of(state.reads(), item);
    state.log.push(used.sentence("crumble", "to dust"));
    holding::unstow(&mut state.world, holder, item);
    despawn_with_holdings(state, item);
}

/// `Command::Dismiss` applier.
pub(crate) fn dismiss(state: &mut GameState, entity: Entity) {
    // A corpse (or one already dismissed) is out of play: no second line.
    if !state.world.contains(entity) || state.world.satisfies::<&Dead>(entity) {
        return;
    }
    let leaving = Subject::of(state.reads(), entity);
    state.log.push(leaving.sentence("fade", "away"));
    state.give(entity, Dead);
    state.reaping.push(entity);
}

pub(crate) fn despawn_with_holdings(state: &mut GameState, entity: Entity) {
    let mut doomed = vec![entity];
    while let Some(next) = doomed.pop() {
        doomed.extend(holding::attached(state.reads(), next));
        doomed.extend(holding::carried(state.reads(), next));
        state.drop_entity(next);
    }
}
