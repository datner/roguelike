//! The cache (docs/plans/finds.md): a vault that offers three finds and lets the
//! player keep one. Each is an item with `Offered(group)`; picking one up
//! (`command::pick_up`) pushes `Forfeit`, which loses the others of its group
//! that still lie on the floor.

use hecs::Entity;

use crate::action::{Action, Asked, How, On, Rules, Verb};
use crate::base::resolve::{Mutate, Resolve};
use crate::entity::{Offered, Position};
use crate::fx::Fx;
use crate::reason::ReasonId;
use crate::state::GameState;

/// `actor` took `item`, one of a cache's offered finds: the rest of its group are lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Forfeit {
    pub actor: Entity,
    pub item: Entity,
}

impl From<Forfeit> for crate::command::Command {
    fn from(verb: Forfeit) -> Self {
        crate::command::Command::Forfeit(verb, None)
    }
}

impl Verb for Forfeit {
    const NAME: &'static str = "Forfeit";
    type Ask = ();
    type Result = ();

    fn actor(&self) -> Entity {
        self.actor
    }

    fn on(&self, _state: &GameState) -> On {
        On::Item(self.item)
    }

    fn participants(&self) -> [Option<Entity>; 2] {
        [Some(self.actor), Some(self.item)]
    }

    /// A consequence of the pick-up, which paid.
    fn cost(&self, _state: &GameState) -> Option<i64> {
        None
    }

    fn ask(&self, _state: &GameState) {}
}

/// `Forfeit`'s rules: everything but the Do is the verb's own.
pub(crate) struct ForfeitRules;

impl Rules<Forfeit> for ForfeitRules {
    fn on(verb: &Forfeit, state: &GameState) -> On {
        verb.on(state)
    }
    fn how(verb: &Forfeit, state: &GameState) -> How {
        verb.how(state)
    }
    fn cost(verb: &Forfeit, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &Forfeit, state: &GameState) {
        verb.ask(state);
    }
    fn settle(_verb: &Forfeit, _state: &GameState, _ask: ()) {}
    fn unreachable(
        _verb: &Forfeit,
        _state: &GameState,
        _action: &Action,
        _ask: &(),
    ) -> Option<ReasonId> {
        None
    }
    fn provokes(
        _verb: &Forfeit,
        _state: &GameState,
        _ask: &(),
    ) -> Option<crate::opportunity::Provoked> {
        None
    }

    fn act(verb: Forfeit, r: &mut Resolve<'_>, _action: &Action, _asked: Asked<()>) {
        let Some(group) = r
            .reads()
            .part::<Offered>(verb.item)
            .map(|offered| offered.0)
        else {
            return;
        };
        // The one kept is a plain find from now on: dropped and taken again, it forfeits nothing.
        r.forget::<Offered>(verb.item);
        // `select` yields in `SpawnSeq` order, so the loss and its effects are deterministic.
        let lost: Vec<Entity> = r
            .reads()
            .select::<(Entity, &Offered, &Position)>()
            .iter()
            .filter(|(_, offered, _)| offered.0 == group)
            .map(|(entity, ..)| entity)
            .collect();
        for &entity in &lost {
            let glyph = crate::state::glyph_of(r.state(), entity);
            let at = r
                .reads()
                .part::<Position>(entity)
                .map(|position| (position.x, position.y));
            if let (Some(glyph), Some(at)) = (glyph, at) {
                let beside = r.beside();
                // Effects show no more than the map does: only what the player sees.
                if beside.memory.visible.get(at.0, at.1) == Some(&true) {
                    beside.fx.push(Fx::Vanish { at, glyph });
                }
            }
            r.drop_with_holdings(entity);
        }
        if !lost.is_empty() {
            r.beside().log.push(CRUMBLE);
        }
    }
}

/// Forfeit's line, a string in code like `ClimbDown`'s. `[Claude] draft`.
const CRUMBLE: &str = "The others crumble to dust.";

#[cfg(test)]
mod tests {
    use hecs::Entity;

    use super::*;
    use crate::blueprint::Blueprints;
    use crate::entity::{Name, SpawnSeq, Stat};
    use crate::find::{FindDef, FindRoll};
    use crate::map::Tile;
    use crate::rarity::{Rarities, Rarity};
    use crate::vault::{Placed, Thing};

    fn entry(blueprint: &str, tag: &str) -> FindDef {
        FindDef {
            blueprint: Some(blueprint.into()),
            recipe: None,
            rarity: Some("uncommon".into()),
            weight: None,
            dungeons: vec![],
            floors: (1, u32::MAX),
            phases: vec![],
            tags: vec![tag.into()],
        }
    }

    /// The test content's three items, each under its own tag.
    fn blueprints() -> Blueprints {
        let r = |name: &str, odds| Rarity {
            name: name.into(),
            odds,
        };
        crate::state::tests::test_blueprints()
            .with_unchecked(
                "Trinket",
                vec![
                    crate::blueprint::ComponentDef::Name(Name("trinket".into())),
                    crate::blueprint::ComponentDef::Item,
                ],
            )
            .with_rarities(
                Rarities::new(vec![r("rare", 5), r("uncommon", 20), r("common", 75)])
                    .expect("odds sum"),
            )
            .with_finds(vec![
                entry("Shiv", "blade"),
                entry("Trinket", "charm"),
                entry("LeatherArmor", "tool"),
            ])
            .expect("table loads")
    }

    fn offered(tag: &str) -> Thing {
        Thing {
            find: Some(FindRoll {
                least: Some("uncommon".into()),
                tags: vec![tag.into()],
            }),
            offered: true,
            ..Default::default()
        }
    }

    /// A floor with nothing on it but the player and `caches` caches of three.
    fn cache_floor(caches: usize) -> GameState {
        let mut state = GameState::new(3, blueprints()).expect("a new game");
        let others: Vec<Entity> = state
            .world
            .iter()
            .map(|e| e.entity())
            .filter(|&e| e != state.player)
            .collect();
        for entity in others {
            state.drop_entity(entity);
        }
        let me = *state.part::<Position>(state.player).expect("placed");
        let mut open = Vec::new();
        for y in 0..state.map.height {
            for x in 0..state.map.width {
                if (x, y) != (me.x, me.y) && Tile::is_open(state.map.get(x, y)) {
                    open.push((x, y));
                }
            }
        }
        let mut open = open.into_iter();
        state.vaults = (0..caches)
            .map(|_| {
                let things: Vec<_> = ["blade", "charm", "tool"]
                    .into_iter()
                    .map(|tag| (open.next().expect("room for a cache"), offered(tag)))
                    .collect();
                Placed {
                    key: "Cache".into(),
                    footprint: things.iter().map(|(at, _)| *at).collect(),
                    things,
                }
            })
            .collect();
        state.populate().expect("populates");
        state
    }

    /// The offered finds of `group` still lying on the floor, in `SpawnSeq` order.
    fn lying(state: &GameState, group: u32) -> Vec<Entity> {
        let mut lying: Vec<(SpawnSeq, Entity)> = state
            .world
            .query::<(Entity, &Offered, &SpawnSeq, &Position)>()
            .iter()
            .filter(|(_, offered, _, _)| offered.0 == group)
            .map(|(entity, _, seq, _)| (*seq, entity))
            .collect();
        lying.sort();
        lying.into_iter().map(|(_, entity)| entity).collect()
    }

    /// The player steps onto `item` and picks it up.
    fn take(state: &mut GameState, item: Entity) {
        let at = *state.part::<Position>(item).expect("lying");
        state.give(state.player, at);
        state.run(crate::verbs::PickUp(state.player).into());
    }

    #[test]
    fn a_cache_floor_holds_three_offered_finds() {
        let state = cache_floor(1);
        let three = lying(&state, 0);
        assert_eq!(three.len(), 3);
        let names: std::collections::BTreeSet<String> = three
            .iter()
            .map(|&e| state.part::<Name>(e).expect("named").0.clone())
            .collect();
        assert_eq!(names.len(), 3, "each pedestal asks for its own tag");
        let facts = crate::view::facts(&state, three[0]);
        assert!(
            facts.iter().any(|fact| fact.contains("one of three")),
            "{facts:?}"
        );
    }

    #[test]
    fn taking_one_keeps_it_and_loses_the_others() {
        let mut state = cache_floor(1);
        let three = lying(&state, 0);
        take(&mut state, three[1]);
        let kept = three[1];
        assert!(state.world.get::<&Position>(kept).is_err(), "carried");
        assert!(!state.world.satisfies::<&Offered>(kept), "a plain find now");
        for &other in [three[0], three[2]].iter() {
            assert!(!state.world.contains(other), "the others are gone");
        }
        assert_eq!(crate::testkit::last_log(&state), CRUMBLE);
    }

    #[test]
    fn throwing_one_forfeits_nothing() {
        let mut state = cache_floor(1);
        crate::testkit::see_everything(&mut state);
        let three = lying(&state, 0);
        let dart = crate::testkit::thing("dart")
            .item()
            .throwable(99, (1, 1), Stat::Agility, &[])
            .with(Offered(0))
            .carried_by(state.player)
            .make(&mut state);
        let at = *state.part::<Position>(three[0]).expect("lying");
        state.run(
            crate::ranged::Throw {
                actor: state.player,
                item: dart,
                at: (at.x, at.y),
            }
            .into(),
        );
        assert!(state.world.get::<&Position>(dart).is_ok(), "thrown");
        for &one in &three {
            assert!(state.world.get::<&Position>(one).is_ok(), "still lying");
        }
        assert!(
            !state
                .log
                .recent(state.log.len())
                .any(|line| line == CRUMBLE)
        );
    }

    #[test]
    fn a_second_cache_is_its_own_group() {
        let mut state = cache_floor(2);
        let first = lying(&state, 0);
        take(&mut state, first[0]);
        assert!(lying(&state, 0).is_empty());
        assert_eq!(lying(&state, 1).len(), 3);
    }

    #[test]
    fn a_cache_seen_and_saved_is_taken_the_same() {
        let state = cache_floor(1);
        let text = crate::save::to_ron(&state).expect("saves");
        let mut back = crate::save::from_ron(&text, blueprints()).expect("loads");
        let three = lying(&back, 0);
        assert_eq!(three.len(), 3);
        take(&mut back, three[2]);
        assert!(lying(&back, 0).is_empty());
        assert_eq!(crate::testkit::last_log(&back), CRUMBLE);
    }
}
