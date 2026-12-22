use crate::base::blueprint::BlueprintError;
use crate::base::spawn::{Held, Source, Spawn};
use crate::base::state::GameState;
use crate::holding;
use crate::save::parts_of;
use hecs::Entity;

/// What `GameState::spawn` gives a creature, a laid thing and a player: the bundles their
/// owners build must add exactly what the `start` calls after spawning added.
#[test]
fn a_spawn_carries_the_same_parts_as_before_bundles() {
    let mut state = crate::start::new_as(1, crate::testkit::blueprints(), Some("Duelist")).unwrap();
    let player = state.player;
    state.now = state.now.after(500);
    let goblin = state.spawn(Spawn::blueprint("Goblin").at(2, 1)).unwrap();
    let duelist = state.spawn(Spawn::blueprint("Duelist").at(4, 1)).unwrap();
    let smoke = state.spawn(Spawn::blueprint("Smoke").at(3, 1)).unwrap();
    let kinds = |entity| -> Vec<String> {
        let mut kinds: Vec<String> = parts_of(&state, entity)
            .into_iter()
            .map(|part| {
                let inner = part.split([' ', ')']).next().unwrap_or_default();
                inner.split('(').take(2).collect::<Vec<_>>().join("(")
            })
            .collect();
        kinds.sort();
        kinds
    };
    // The part sets the `start` calls after spawning gave, captured before bundles: the code
    // half (`SpawnSeq`, `Energy`, `BaseHealth`, `RestBudget`, `Spark`) on top of the data's.
    let set = |list: &str| -> Vec<String> {
        let mut kinds: Vec<String> = list.split(' ').map(str::to_string).collect();
        kinds.sort();
        kinds
    };
    let goblin_was = "Name(Name Appearance(Appearance Health(Health Melee(Melee Speed(Speed \
         Body(Body Stats(Stats Morale(Morale Yields(Yields Sparks(Sparks Sleeps(Sleeps \
         Eyes(Eyes Glimpse(Glimpse Position(Position Energy(Energy SpawnSeq(SpawnSeq \
         Made(Made BlocksMovement Hostile TechniqueAi Rallies Opportunist Custom(Skills \
         Custom(Attachments";
    let duelist_was = "Name(Name Appearance(Appearance Health(Health Melee(Melee Speed(Speed \
         Body(Body Stats(Stats SummonLimit(SummonLimit Fizzle(Fizzle \
         ManaCasting(ManaCasting HeatCasting(HeatCasting Heat(Heat Mana(Mana \
         Regeneration(Regeneration Hardiness(Hardiness Stamina(Stamina Eyes(Eyes \
         Position(Position Energy(Energy SpawnSeq(SpawnSeq RestBudget(RestBudget \
         BaseHealth(BaseHealth Made(Made Spark(Spark BlocksMovement Player Learner \
         Opportunist Custom(Skills Custom(Attachments";
    let smoke_was = "Name(Name Appearance(Appearance Lasts(Lasts Position(Position \
         SpawnSeq(SpawnSeq Made(Made Obscures";
    assert_eq!(kinds(goblin), set(goblin_was));
    assert_eq!(kinds(duelist), set(duelist_was));
    assert_eq!(kinds(smoke), set(smoke_was));
    assert_eq!(
        state
            .part::<crate::entity::BaseHealth>(duelist)
            .map(|b| b.0),
        state.part::<crate::entity::Health>(duelist).map(|h| h.max),
    );
    assert_eq!(
        state
            .part::<crate::entity::RestBudget>(duelist)
            .map(|b| b.left),
        state
            .part::<crate::entity::RestBudget>(player)
            .map(|b| b.left),
    );
    assert_eq!(
        state.part::<crate::entity::Lasts>(smoke).map(|l| l.start),
        Some(state.now)
    );
    let seqs: Vec<u64> = [player, goblin, duelist, smoke]
        .iter()
        .filter_map(|&e| state.part::<crate::entity::SpawnSeq>(e).map(|s| s.0))
        .collect();
    assert!(
        seqs.windows(2).all(|w| w[0] < w[1]),
        "spawn order: {seqs:?}"
    );
    let timers: Vec<_> = state.timers.queue.values().copied().collect();
    assert!(timers.contains(&crate::time::Timer::Regenerate(duelist)));
    assert!(timers.contains(&crate::time::Timer::LastOut(smoke)));
}
