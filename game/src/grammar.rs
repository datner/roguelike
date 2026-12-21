//! Log-message grammar: every sentence about an entity goes through a
//! `Subject`, so the player reads "You take 3 damage." and everyone else
//! "The goblin takes 3 damage."

pub use crate::base::grammar::{Subject, capitalize};

#[cfg(test)]
use crate::entity::{Name, Player};
#[cfg(test)]
use crate::state::Reads;

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "grammar tests on a bare World; never a GameState, never saved"
)]
mod tests {
    use super::*;
    use hecs::World;

    #[test]
    fn player_and_non_player_subjects_agree_with_their_verbs() {
        assert_eq!(
            Subject::you().sentence("take", "3 damage"),
            "You take 3 damage."
        );
        assert_eq!(
            Subject::the("goblin").sentence("take", "3 damage"),
            "The goblin takes 3 damage."
        );
    }

    #[test]
    fn irregular_and_spelling_rules() {
        let you = Subject::you();
        let goblin = Subject::the("goblin");
        for (base, second, third) in [
            ("be", "are", "is"),
            ("have", "have", "has"),
            ("die", "die", "dies"),
            ("bump", "bump", "bumps"),
            ("catch", "catch", "catches"),
            ("miss", "miss", "misses"),
            ("go", "go", "goes"),
            ("fly", "fly", "flies"),
            ("stay", "stay", "stays"),
        ] {
            assert_eq!(you.verb(base), second, "you {base}");
            assert_eq!(goblin.verb(base), third, "goblin {base}");
        }
    }

    #[test]
    fn possessives() {
        assert_eq!(Subject::you().possessive(), "your");
        assert_eq!(Subject::the("goblin").possessive(), "the goblin's");
    }

    #[test]
    fn subjects_come_from_the_world() {
        let mut world = World::new();
        let player = world.spawn((Player, Name("player".into())));
        let goblin = world.spawn((Name("goblin".into()),));
        let blob = world.spawn(());
        assert_eq!(Subject::of(Reads::of(&world), player), Subject::you());
        assert_eq!(
            Subject::of(Reads::of(&world), goblin),
            Subject::the("goblin")
        );
        assert_eq!(
            Subject::of(Reads::of(&world), blob).sentence("die", ""),
            "Something dies."
        );
    }
}
