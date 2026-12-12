//! Training on purpose (ADR 0017): lessons, a big chunk of XP once per
//! kind of thing. It has no stakes, so it repeats no familiarity, trains no
//! style and inspires nothing. (Practice drills are gone: sparks plan.)

use hecs::Entity;

use crate::blueprint::{BlueprintId, ResolvedBlueprint};
use crate::entity::{
    Crumbles, Learner, Lesson, Memoir, Name, Note, Revealed, Reveals, Studied, Teaches,
};
use crate::grammar::Subject;
use crate::skill::{self, SkillId};
use crate::spawn::Spawn;
use crate::state::GameState;

/// Applies `Command::Study`: `actor` learns `item`'s lesson, unless they
/// already studied that kind of thing.
pub(crate) fn study(state: &mut GameState, actor: Entity, item: Entity) {
    let who = Subject::of(&state.world, actor);
    let what = Subject::of(&state.world, item);
    let lesson = state.world.get::<&Lesson>(item).ok().map(|l| l.0.clone());
    let teaches = state.world.get::<&Teaches>(item).ok().map(|t| t.0.clone());
    let memoir = state.world.get::<&Memoir>(item).ok().map(|m| m.0.clone());
    let reveals = state.world.get::<&Reveals>(item).ok().map(|r| r.0.clone());
    if lesson.is_none() && teaches.is_none() && memoir.is_none() && reveals.is_none() {
        state
            .log
            .push(who.sentence("find", &format!("nothing to learn in {}", what.noun())));
        return;
    }
    if !state.world.satisfies::<&Learner>(actor) {
        return;
    }
    let kind = state
        .world
        .get::<&Name>(item)
        .map_or_else(|_| "thing".to_string(), |name| name.0.clone());
    let mut studied = state
        .world
        .get::<&Studied>(actor)
        .map(|s| (*s).clone())
        .unwrap_or_default();
    if studied.0.contains(&kind) {
        state.log.push(who.sentence(
            "have",
            &format!("nothing more to learn from {}", what.noun()),
        ));
        return;
    }
    studied.0.push(kind);
    studied.0.sort();
    state.give(actor, studied);
    state.log.push(who.sentence("study", what.noun()));
    if let Ok(note) = state.world.get::<&Note>(item).map(|note| note.0.clone()) {
        state.log.push(note);
    }
    if let Some(lesson) = lesson {
        skill::gain(state, actor, &lesson);
    }
    if let Some(caps) = memoir {
        let gains = up_to(state, actor, &caps);
        skill::gain(state, actor, &gains);
    }
    for technique in teaches.into_iter().flatten() {
        learn(state, actor, technique);
    }
    let mut told = false;
    let mut any = false;
    for discovery in reveals.into_iter().flatten() {
        any = true;
        told |= reveal(state, actor, discovery);
    }
    if any && !told {
        state
            .log
            .push(who.sentence("read", "nothing you did not already know"));
    }
    if state.world.satisfies::<&Crumbles>(item) {
        state.log.push("It falls apart in your hands.".to_string());
        crate::holding::unstow(&mut state.world, actor, item);
        crate::command::despawn_with_holdings(state, item);
    }
}

/// The XP that raises each skill named in `caps` to its level, for skills
/// below it; one at or above it is left alone (docs/plans/legacy.md).
fn up_to(state: &GameState, learner: Entity, caps: &[(String, u32)]) -> Vec<(SkillId, u32)> {
    let book = state.blueprints.skills();
    caps.iter()
        .filter_map(|(name, cap)| {
            let id = book.id(name)?;
            let short = skill::xp_for(*cap).checked_sub(skill::xp(&state.world, learner, id))?;
            (short > 0).then_some((id, short))
        })
        .collect()
}

/// `learner` reads of `discovery`: `discovery::ideas` lists it with all its
/// requirements from now on. Inspiration still needs a use with stakes.
/// Whether it was news.
fn reveal(state: &mut GameState, learner: Entity, discovery: String) -> bool {
    let mut revealed = state
        .world
        .get::<&Revealed>(learner)
        .map(|r| (*r).clone())
        .unwrap_or_default();
    if revealed.0.contains(&discovery) {
        return false;
    }
    let message = Subject::of(&state.world, learner).sentence("read", &format!("of {discovery}"));
    state.log.push(message);
    revealed.0.push(discovery);
    revealed.0.sort();
    state.give(learner, revealed);
    true
}

/// `learner` comes to know the technique `blueprint` (ADR 0024), unless it
/// already knows one of that name.
fn learn(state: &mut GameState, learner: Entity, blueprint: BlueprintId) {
    let noun = state
        .blueprints
        .by_id(blueprint)
        .and_then(ResolvedBlueprint::noun)
        .unwrap_or("technique")
        .to_string();
    if crate::technique::knows(&state.world, learner, &noun)
        || state
            .spawn(Spawn::id(blueprint).attached_to(learner))
            .is_err()
    {
        return;
    }
    let message = Subject::of(&state.world, learner).sentence("learn", &format!("the {noun}"));
    state.log.push(message);
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::blueprint::Blueprints;
    use crate::entity::Skills;
    use crate::input::PlayerAction;
    use crate::spawn::Spawn;
    use crate::state::tests::bare_state_with;
    use crate::testkit::last_log;
    use crate::time::take_turn;
    use crate::view::{ItemRef, inventory_view};

    fn data() -> Blueprints {
        Blueprints::load(&crate::testkit::data()).unwrap()
    }

    fn learner(levels: &[(&str, u32)]) -> GameState {
        let mut state = bare_state_with(data());
        let player = state.player;
        let mut skills = Skills::default();
        for &(name, level) in levels {
            let id = state.blueprints.skills().id(name).unwrap();
            skills.set(id, skill::xp_for(level));
        }
        state.give_all(player, (Learner, skills));
        state
    }

    fn xp(state: &GameState, name: &str) -> u32 {
        let id = state.blueprints.skills().id(name).unwrap();
        skill::xp(&state.world, state.player, id)
    }

    fn study_a_manual(state: &mut GameState) {
        let manual = state.blueprints.id("FencingManual").unwrap();
        let player = state.player;
        state.spawn(Spawn::id(manual).carried_by(player)).unwrap();
        let item: ItemRef = inventory_view(state)
            .into_iter()
            .find(|item| item.lesson)
            .unwrap()
            .item;
        take_turn(state, PlayerAction::Study(item));
    }

    #[test]
    fn a_lesson_teaches_once_per_kind_and_never_inspires() {
        // One lesson short of discovering Fencing.
        let mut state = learner(&[("Melee", 3), ("One-handed", 3), ("Empty offhand", 3)]);
        let now = state.now;
        study_a_manual(&mut state);
        assert!(state.now > now, "studying takes time");
        assert_eq!((xp(&state, "Sword"), xp(&state, "Pierce")), (200, 100));
        assert!(
            state
                .log
                .recent(5)
                .any(|l| l == "You study the fencing manual.")
        );
        assert!(!state.log.recent(5).any(|l| l.starts_with("Inspiration")));

        study_a_manual(&mut state);
        assert_eq!(
            last_log(&state),
            "You have nothing more to learn from the fencing manual."
        );
        assert_eq!(xp(&state, "Sword"), 200);
    }
}
