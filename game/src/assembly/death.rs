use hecs::Entity;

use crate::base::resolve::{Mutate, Resolve};
use crate::entity::{Dead, Summoned};
use crate::fx;
use crate::grammar::Subject;
use crate::holding;
use crate::state::GameState;

use crate::command::Command;

/// Whether `entity` exists and is not yet marked `Dead`.
fn is_live(state: &GameState, entity: Entity) -> bool {
    state
        .entity(entity)
        .is_some_and(|view| !view.satisfies::<&Dead>())
}

/// The player is marked `Dead` and kept, so the frontend can still show
/// them; everything else is marked `Dead` too and despawned with its
/// attachments once the queue has drained (`apply_commands`).
pub(crate) fn die(r: &mut Resolve<'_>, entity: Entity) {
    // The corpse outlives the rest of the drain, so a second `Die` must not
    // log another death or leave a second set of yields.
    if !is_live(r.state(), entity) {
        return;
    }
    let state = r.state();
    let is_player = entity == state.player();
    if is_player {
        let game_core::fate::Hurt {
            by: killer, amount, ..
        } = state
            .last_hurt()
            .clone()
            .unwrap_or_else(game_core::fate::Hurt::unseen);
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
        let just_woken = !state.resting()
            && state.last_rest().is_some_and(|ended| {
                state.now.turn().saturating_sub(ended) <= crate::rest::JUST_WOKEN
            });
        let death = crate::view::DeathView {
            killer,
            amount,
            outnumbered: crate::combat::outnumbered(state, entity),
            rest_left: matches!(state.place, crate::dive::Place::Floor { .. })
                .then(|| crate::rest::budget(state))
                .flatten(),
            place,
            floor,
            resting: state.resting(),
            just_woken,
            facts: crate::telling::Facts::default(),
        };
        // `of_death` reads the death it completes.
        r.beside().fate.death = Some(death);
        let facts = crate::telling::facts::of_death(
            r.state(),
            crate::combat::outnumbered(r.state(), r.state().player()),
        );
        if let Some(death) = r.beside().fate.death.as_mut() {
            death.facts = facts;
        }
    }
    let dying = Subject::of(r.reads(), entity);
    r.beside().log.push(dying.sentence("die", ""));
    fx::died_resolve(r, entity);
    let summons: Vec<Entity> = r
        .state()
        .select::<(Entity, &Summoned)>()
        .iter()
        .filter(|&(_, summoned)| summoned.owner == entity)
        .map(|(summon, _)| summon)
        .collect();
    for summon in summons {
        r.push(Command::from(crate::verbs::Dismiss(summon)));
    }
    if is_player {
        r.beside().fate.over = true;
        r.give(entity, Dead);
        return;
    }
    crate::craft::leave_yields(r, entity);
    r.give(entity, Dead);
    r.push(Command::Reap(entity));
}

/// `Command::UseUp` applier.
pub(crate) fn use_up(r: &mut Resolve<'_>, holder: Entity, item: Entity) {
    if !holding::carried(r.reads(), holder).contains(&item) {
        return;
    }
    let used = Subject::of(r.reads(), item);
    r.beside().log.push(used.sentence("crumble", "to dust"));
    r.unstow(holder, item);
    r.drop_with_holdings(item);
}

/// `Command::Dismiss` applier.
pub(crate) fn dismiss(r: &mut Resolve<'_>, entity: Entity) {
    // A corpse (or one already dismissed) is out of play: no second line.
    if !is_live(r.state(), entity) {
        return;
    }
    let leaving = Subject::of(r.reads(), entity);
    r.beside().log.push(leaving.sentence("fade", "away"));
    r.give(entity, Dead);
    r.push(Command::Reap(entity));
}
