use hecs::Entity;

use crate::base::command::Command;
use crate::base::entity::Telegraph;
use crate::base::grammar::Subject;
use crate::base::resolve::{Mutate, Resolve};
use crate::base::state::{GameState, Reads};
use crate::holding;

/// `actor` performs `technique`, which it knows, at the tile `at` (ADR 0024):
/// a verb (ADR 0037).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Perform {
    pub actor: Entity,
    pub technique: Entity,
    pub at: (i32, i32),
}

impl crate::base::action::Verb for Perform {
    const NAME: &'static str = "Perform";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.technique)]
    }
}

impl From<Perform> for Command {
    fn from(verb: Perform) -> Self {
        Command::Perform(verb, None)
    }
}

/// `actor`'s wind-up, if it has one under way.
pub(crate) fn winding_up(reads: Reads<'_>, actor: Entity) -> Option<Entity> {
    holding::attached(reads, actor)
        .into_iter()
        .find(|&effect| reads.part::<Telegraph>(effect).is_some())
}

/// Making `target` an opening, or moving it, while it winds up staggers it.
/// Returns whether there was a wind-up to break.
#[cfg(test)]
pub(crate) fn stagger(state: &mut GameState, target: Entity) -> bool {
    let Some(telegraph) = winding_up(state.reads(), target) else {
        return false;
    };
    state.detach(target, telegraph);
    state.drop_entity(telegraph);
    let subject = Subject::of(state.reads(), target);
    state
        .log
        .push_clause(&subject, subject.predicate("stagger", ""));
    true
}

/// `stagger` through the applier's capability.
pub(crate) fn stagger_resolve(r: &mut Resolve<'_>, target: Entity) -> bool {
    let Some(telegraph) = winding_up(r.reads(), target) else {
        return false;
    };
    r.detach(target, telegraph);
    r.drop_entity(telegraph);
    let subject = Subject::of(r.reads(), target);
    r.beside()
        .log
        .push_clause(&subject, subject.predicate("stagger", ""));
    true
}

/// Every tile a wind-up in view will strike, for drawing.
pub(crate) fn telegraphed(state: &GameState) -> Vec<(i32, i32)> {
    state
        .select::<&Telegraph>()
        .iter()
        .flat_map(|telegraph| telegraph.tiles.clone())
        .filter(|&(x, y)| state.memory.visible.get(x, y) == Some(&true))
        .collect()
}
