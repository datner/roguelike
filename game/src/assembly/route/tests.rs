use super::*;
use crate::entity::{Dead, Fleeing, Found, Quarry, Route};
use crate::testkit::Kit;
use crate::testkit::bare_state;
use crate::testkit::thing;

/// The number of log lines, the newest first; a bookkeeping command that
/// logs would grow it.
fn log_len(state: &GameState) -> usize {
    state.log.recent_with_kind(usize::MAX / 2).count()
}

#[test]
fn bookkeeping_on_a_dead_actor_changes_nothing() {
    let mut state = bare_state();
    let goblin = thing("goblin").at(3, 3).make(&mut state);
    state.give(goblin, Dead);

    let commands = [
        Command::SetRoute {
            actor: goblin,
            to: (3, 3),
        },
        Command::Notice {
            actor: goblin,
            at: Some((3, 3)),
        },
        Command::Break(goblin),
        Command::Stand(goblin),
        Command::Rally(goblin),
        Command::Chased(goblin),
        Command::Steady(goblin),
        Command::FindItems(goblin),
        Command::KeepLedger(goblin),
    ];
    for command in commands {
        let before = log_len(&state);
        state.run(command);
        let view = state.entity(goblin).unwrap();
        assert!(!view.satisfies::<&Route>(), "{command:?}");
        assert!(!view.satisfies::<&Quarry>(), "{command:?}");
        assert!(!view.satisfies::<&Fleeing>(), "{command:?}");
        assert!(!view.satisfies::<&Found>(), "{command:?}");
        assert_eq!(log_len(&state), before, "{command:?}");
    }
}
