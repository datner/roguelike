//! Training on purpose (ADR 0017): lessons, a big chunk of XP once per
//! kind of thing. It has no stakes, so it repeats no familiarity, trains no
//! style and inspires nothing. (Practice drills are gone: sparks plan.)

use hecs::Entity;

use crate::base::resolve::{Mutate, Resolve};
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
pub(crate) fn study(r: &mut Resolve<'_>, actor: Entity, item: Entity) {
    let who = Subject::of(r.reads(), actor);
    let what = Subject::of(r.reads(), item);
    let lesson = r.parts::<&Lesson>(item).map(|l| l.0.clone());
    let teaches = r.parts::<&Teaches>(item).map(|t| t.0.clone());
    let memoir = r.parts::<&Memoir>(item).map(|m| m.0.clone());
    let reveals = r.parts::<&Reveals>(item).map(|r| r.0.clone());
    if lesson.is_none() && teaches.is_none() && memoir.is_none() && reveals.is_none() {
        r.beside()
            .log
            .push(who.sentence("find", &format!("nothing to learn in {}", what.noun())));
        return;
    }
    if r.parts::<&Learner>(actor).is_none() {
        return;
    }
    let kind = r
        .parts::<&Name>(item)
        .map_or_else(|| "thing".to_string(), |name| name.0.clone());
    let mut studied = r
        .parts::<&Studied>(actor)
        .map(|s| (*s).clone())
        .unwrap_or_default();
    if studied.0.contains(&kind) {
        r.beside().log.push(who.sentence(
            "have",
            &format!("nothing more to learn from {}", what.noun()),
        ));
        return;
    }
    studied.0.push(kind);
    studied.0.sort();
    r.give(actor, studied);
    r.beside().log.push(who.sentence("study", what.noun()));
    if let Some(note) = r.parts::<&Note>(item).map(|note| note.0.clone()) {
        r.beside().log.push(note);
    }
    if let Some(lesson) = lesson {
        skill::gain_on(r, actor, &lesson, r.state().player());
    }
    if let Some(caps) = memoir {
        let gains = up_to(r.state(), actor, &caps);
        skill::gain_on(r, actor, &gains, r.state().player());
    }
    for technique in teaches.into_iter().flatten() {
        learn(r, actor, technique);
    }
    let mut told = false;
    let mut any = false;
    for discovery in reveals.into_iter().flatten() {
        any = true;
        told |= reveal(r, actor, discovery);
    }
    if any && !told {
        r.beside()
            .log
            .push(who.sentence("read", "nothing you did not already know"));
    }
    if r.parts::<&Crumbles>(item).is_some() {
        r.beside()
            .log
            .push("It falls apart in your hands.".to_string());
        r.unstow(actor, item);
        r.drop_with_holdings(item);
    }
}

/// The XP that raises each skill named in `caps` to its level, for skills
/// below it; one at or above it is left alone (docs/plans/legacy.md).
fn up_to(state: &GameState, learner: Entity, caps: &[(String, u32)]) -> Vec<(SkillId, u32)> {
    let book = state.blueprints.skills();
    caps.iter()
        .filter_map(|(name, cap)| {
            let id = book.id(name)?;
            let short = skill::xp_for(*cap).checked_sub(skill::xp(state.reads(), learner, id))?;
            (short > 0).then_some((id, short))
        })
        .collect()
}

/// `learner` reads of `discovery`: `discovery::ideas` lists it with all its
/// requirements from now on. Inspiration still needs a use with stakes.
/// Whether it was news.
fn reveal(r: &mut Resolve<'_>, learner: Entity, discovery: String) -> bool {
    let mut revealed = r
        .parts::<&Revealed>(learner)
        .map(|r| (*r).clone())
        .unwrap_or_default();
    if revealed.0.contains(&discovery) {
        return false;
    }
    let message = Subject::of(r.reads(), learner).sentence("read", &format!("of {discovery}"));
    r.beside().log.push(message);
    revealed.0.push(discovery);
    revealed.0.sort();
    r.give(learner, revealed);
    true
}

/// `learner` comes to know the technique `blueprint` (ADR 0024), unless it
/// already knows one of that name.
fn learn(r: &mut Resolve<'_>, learner: Entity, blueprint: BlueprintId) {
    let noun = r
        .state()
        .blueprints
        .by_id(blueprint)
        .and_then(ResolvedBlueprint::noun)
        .unwrap_or("technique")
        .to_string();
    if crate::technique::knows(r.reads(), learner, &noun)
        || r.spawn(Spawn::id(blueprint).attached_to(learner)).is_err()
    {
        return;
    }
    let message = Subject::of(r.reads(), learner).sentence("learn", &format!("the {noun}"));
    r.beside().log.push(message);
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::blueprint::Blueprints;
    use crate::entity::Skills;
    use crate::input::PlayerAction;
    use crate::spawn::Spawn;
    use crate::testkit::bare_state_with;
    use crate::testkit::last_log;
    use crate::time::take_turn;
    use crate::view::{ItemRef, inventory_view};

    fn data() -> Blueprints {
        crate::testkit::blueprints()
    }

    fn learner(levels: &[(&str, u32)]) -> GameState {
        let mut state = bare_state_with(data());
        let player = state.player();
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
        skill::xp(state.reads(), state.player(), id)
    }

    fn study_a_manual(state: &mut GameState) {
        let manual = state.blueprints.id("FencingManual").unwrap();
        let player = state.player();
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
