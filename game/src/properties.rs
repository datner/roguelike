//! Properties over generated play (docs/plans/content-free-tests.md): what
//! the architecture promises, checked on many games instead of a few
//! examples. A game is a seed and a list of `Act`s played through the real
//! turn loop, so every state checked is one play can reach, and a failure
//! shrinks to a short list.

use std::sync::OnceLock;

use proptest::prelude::*;

use crate::aim::{Shot, aim, aim_targets};
use crate::blueprint::Blueprints;
use crate::command::Command;
use crate::craft::MAX_SLOTS;
use crate::entity::{BlocksMovement, Dead, Dozing, Health, Position, Quarry, Route};
use crate::fx::{Fx, take_fx};
use crate::input::{Dir, PlayerAction};
use crate::map::Tile;
use crate::save::{from_ron, to_ron};
use crate::state::GameState;
use crate::time::take_turn;

/// One thing the player does, resolved against the state it is done in:
/// indices pick among what is there (a direction, a target in range, a known
/// spell), so any list of them is playable.
#[derive(Debug, Clone)]
enum Act {
    Move(usize),
    Wait,
    Draw,
    PickUp,
    Close,
    Sprint,
    Fire(usize),
    Throw(usize, usize),
    Cast(usize, usize),
    Perform(usize, usize),
    /// A recipe, and maybe a carried thing for its first slot (fitting or not).
    Craft(usize, Option<usize>),
    /// A carried thing by index, salvageable or not, so refusals are exercised.
    Salvage(usize),
    /// A carried thing by index, usable or not (a knotted rope, beside a chasm).
    Use(usize),
}

/// Hostile kinds a forecast is checked on: a bumper, a shover, an archer, a
/// caster, a winder-up, a roamer, a holder, a charger and the dead.
const HOSTILES: [&str; 11] = [
    "Goblin",
    "GoblinArcher",
    "GoblinShaman",
    "GoblinBrute",
    "GoblinScout",
    "Rat",
    "CaveBear",
    "Boar",
    "HollowSentry",
    "Mourner",
    "BoneArcher",
];

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        4 => (0..8usize).prop_map(Act::Move),
        1 => Just(Act::Wait),
        2 => Just(Act::Draw),
        1 => Just(Act::PickUp),
        1 => Just(Act::Close),
        1 => Just(Act::Sprint),
        2 => any::<usize>().prop_map(Act::Fire),
        1 => (any::<usize>(), any::<usize>()).prop_map(|(a, b)| Act::Throw(a, b)),
        2 => (any::<usize>(), any::<usize>()).prop_map(|(a, b)| Act::Cast(a, b)),
        2 => (any::<usize>(), any::<usize>()).prop_map(|(a, b)| Act::Perform(a, b)),
        2 => (any::<usize>(), any::<Option<usize>>()).prop_map(|(a, b)| Act::Craft(a, b)),
        1 => any::<usize>().prop_map(Act::Salvage),
        1 => any::<usize>().prop_map(Act::Use),
    ]
}

fn acts() -> impl Strategy<Value = Vec<Act>> {
    proptest::collection::vec(act(), 0..40)
}

/// Cases per property: 64 in `check.sh`, more with `PROPTEST_CASES`.
fn config() -> ProptestConfig {
    let cases = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(64);
    ProptestConfig::with_cases(cases)
}

/// The test content, loaded once; games start on the first floor, not camp.
fn blueprints() -> Blueprints {
    static LOADED: OnceLock<Blueprints> = OnceLock::new();
    LOADED
        .get_or_init(|| {
            Blueprints::load(&crate::testkit::data())
                .unwrap()
                .with_camp(None)
        })
        .clone()
}

fn pick<T: Clone>(list: &[T], index: usize) -> Option<T> {
    (!list.is_empty()).then(|| list[index % list.len()].clone())
}

/// The shot `act` takes and where, if there is anything to take it with.
fn shot(state: &GameState, act: &Act) -> Option<(Shot, (i32, i32))> {
    let (shot, at) = match *act {
        Act::Fire(at) => (Shot::Fire, at),
        Act::Throw(item, at) => {
            let items = crate::view::throwables(state);
            (Shot::Throw(pick(&items, item)?.item), at)
        }
        Act::Cast(spell, at) => {
            let spells = crate::view::spells(state);
            (Shot::Cast(pick(&spells, spell)?.spell), at)
        }
        Act::Perform(technique, at) => {
            let techniques = crate::technique::techniques(state);
            (Shot::Technique(pick(&techniques, technique)?.technique), at)
        }
        _ => return None,
    };
    let targets = aim_targets(state, shot);
    Some((shot, pick(&targets, at)?))
}

/// The recipe `act` crafts and its first slot's choice, if it is a craft and
/// any recipe is known.
fn craft(state: &GameState, act: &Act) -> Option<(u32, [Option<hecs::Entity>; MAX_SLOTS])> {
    let Act::Craft(recipe, pick) = *act else {
        return None;
    };
    let recipes = state.blueprints.recipes().len();
    let recipe = u32::try_from(recipe % recipes.max(1))
        .ok()
        .filter(|_| recipes > 0)?;
    let carried = crate::holding::carried(&state.world, state.player);
    let mut chosen = [None; MAX_SLOTS];
    chosen[0] = pick.and_then(|i| pick_one(&carried, i));
    Some((recipe, chosen))
}

fn pick_one(list: &[hecs::Entity], index: usize) -> Option<hecs::Entity> {
    (!list.is_empty()).then(|| list[index % list.len()])
}

fn action(state: &GameState, act: &Act) -> PlayerAction {
    if let Some((recipe, chosen)) = craft(state, act) {
        let inputs = chosen.map(|thing| {
            thing.and_then(|thing| {
                state
                    .world
                    .get::<&crate::entity::SpawnSeq>(thing)
                    .ok()
                    .map(|seq| crate::view::ItemRef(*seq))
            })
        });
        return PlayerAction::Craft { recipe, inputs };
    }
    if let Some((shot, at)) = shot(state, act) {
        return match shot {
            Shot::Fire => PlayerAction::Fire { at },
            Shot::Throw(item) => PlayerAction::Throw { item, at },
            Shot::Cast(spell) => PlayerAction::Cast { spell, at },
            Shot::Technique(technique) => PlayerAction::Perform { technique, at },
        };
    }
    match *act {
        Act::Move(dir) => PlayerAction::Move(Dir::ALL[dir % Dir::ALL.len()]),
        Act::Draw => PlayerAction::Draw,
        Act::PickUp => PlayerAction::PickUp,
        Act::Close => PlayerAction::Close,
        Act::Sprint => PlayerAction::Sprint,
        Act::Salvage(thing) => {
            let carried = crate::holding::carried(&state.world, state.player);
            match pick_one(&carried, thing).and_then(|t| crate::view::ItemRef::of(&state.world, t))
            {
                Some(item) => PlayerAction::Salvage(item),
                None => PlayerAction::Wait,
            }
        }
        Act::Use(thing) => {
            let carried = crate::holding::carried(&state.world, state.player);
            match pick_one(&carried, thing).and_then(|t| crate::view::ItemRef::of(&state.world, t))
            {
                Some(item) => PlayerAction::Use(item),
                None => PlayerAction::Wait,
            }
        }
        _ => PlayerAction::Wait,
    }
}

fn alive(state: &GameState) -> bool {
    !state.world.satisfies::<&Dead>(state.player)
}

/// Plays `acts` from where `state` is, stopping if the player dies, checking
/// `each` after every turn.
fn play(
    state: &mut GameState,
    acts: &[Act],
    mut each: impl FnMut(&GameState) -> Result<(), TestCaseError>,
) -> Result<(), TestCaseError> {
    for act in acts {
        if !alive(state) {
            break;
        }
        take_turn(state, action(state, act));
        each(state)?;
    }
    Ok(())
}

fn new_game(seed: u64) -> GameState {
    GameState::new(seed, blueprints()).unwrap()
}

/// What must hold after any turn.
fn invariants(state: &GameState) -> Result<(), TestCaseError> {
    for health in state.world.query::<&Health>().iter() {
        prop_assert!(
            health.current <= health.max,
            "health over its max: {health:?}"
        );
    }
    let mut standing: Vec<(i32, i32)> = state
        .world
        .query::<&Position>()
        .with::<&BlocksMovement>()
        .without::<&Dead>()
        .iter()
        .map(|position| (position.x, position.y))
        .collect();
    for &(x, y) in &standing {
        prop_assert!(
            Tile::is_open(state.map.get(x, y)),
            "a creature stands in {:?} at ({x}, {y})",
            state.map.get(x, y)
        );
    }
    // A sleeper never acts: it has no quarry to hunt and no route to walk.
    for (quarry, route) in state
        .world
        .query::<(Option<&Quarry>, Option<&Route>)>()
        .with::<&Dozing>()
        .iter()
    {
        prop_assert!(
            quarry.is_none() && route.is_none(),
            "a sleeper hunts or patrols"
        );
    }
    standing.sort_unstable();
    let before = standing.len();
    standing.dedup();
    prop_assert_eq!(standing.len(), before, "two creatures share a tile");
    // A hint is shown once in a life (`hint.rs`).
    let mut hints: Vec<&String> = state
        .log
        .recent_with_kind(usize::MAX / 2)
        .filter(|(_, _, kind)| *kind == crate::state::LineKind::Hint)
        .map(|(line, ..)| line)
        .collect();
    hints.sort_unstable();
    let shown = hints.len();
    hints.dedup();
    prop_assert_eq!(hints.len(), shown, "a hint was logged twice");
    Ok(())
}

proptest! {
    #![proptest_config(config())]

    /// ADR 0005: the same seed and the same inputs make the same game.
    #[test]
    fn the_same_seed_and_acts_make_the_same_game(seed in 0..10_000u64, acts in acts()) {
        let mut first = new_game(seed);
        play(&mut first, &acts, |_| Ok(()))?;
        let mut second = new_game(seed);
        play(&mut second, &acts, |_| Ok(()))?;
        prop_assert_eq!(to_ron(&first).unwrap(), to_ron(&second).unwrap());
    }

    /// ADR 0008: a save loads into the same game, and that game goes on as
    /// the unsaved one would.
    #[test]
    fn a_save_loads_into_the_same_game(
        seed in 0..10_000u64,
        before in acts(),
        after in acts(),
    ) {
        let mut kept = new_game(seed);
        play(&mut kept, &before, |_| Ok(()))?;
        let saved = to_ron(&kept).unwrap();
        let mut loaded = from_ron(&saved, blueprints()).unwrap();
        prop_assert_eq!(&to_ron(&loaded).unwrap(), &saved, "save, load, save");
        play(&mut kept, &after, |_| Ok(()))?;
        play(&mut loaded, &after, |_| Ok(()))?;
        prop_assert_eq!(to_ron(&kept).unwrap(), to_ron(&loaded).unwrap(), "played on");
    }

    /// ADR 0013, 0014, 0024: a preview with no problem is an action that
    /// happens, one with a problem is refused and costs no time; a missile
    /// flies the previewed path and deals no more than the previewed damage.
    #[test]
    fn a_preview_says_what_the_action_does(seed in 0..10_000u64, acts in acts()) {
        let mut state = new_game(seed);
        for act in &acts {
            if !alive(&state) {
                break;
            }
            // A craft goes ahead exactly when `craft::ready` says it can.
            if let Some((recipe, chosen)) = craft(&state, act) {
                let ready = crate::craft::ready(&state, state.player, recipe, chosen);
                let before = state.now;
                let action = action(&state, act);
                take_turn(&mut state, action);
                prop_assert_eq!(state.now > before, ready.is_ok(), "{:?}: {:?}", act, ready);
                continue;
            }
            let Some((shot, at)) = shot(&state, act) else {
                let action = action(&state, act);
                take_turn(&mut state, action);
                continue;
            };
            let Some(preview) = aim(&state, shot, at) else {
                let action = action(&state, act);
            take_turn(&mut state, action);
                continue;
            };
            take_fx(&mut state);
            let before = state.now;
            let action = action(&state, act);
            take_turn(&mut state, action);
            let fx = take_fx(&mut state);
            prop_assert_eq!(
                state.now > before,
                preview.problem.is_none(),
                "{:?} at {:?}: previewed {:?}, last log {:?}",
                shot, at, preview.problem, crate::testkit::last_log(&state)
            );
            if preview.problem.is_some() || !matches!(shot, Shot::Fire | Shot::Throw(_)) {
                continue;
            }
            if let Some(Fx::Flight(trail)) = fx.first() {
                prop_assert_eq!(&trail.path, &preview.flight.path, "the flight");
            }
            if preview.target.is_some()
                && let Some(&Fx::Damage { amount, .. }) = fx
                    .iter()
                    .find(|fx| matches!(fx, Fx::Damage { at, .. } if *at == preview.flight.landing))
            {
                // An opening pays more than the range shown; the preview names it
                // apart (`opening`, ADR 0036).
                let most = match preview.target.as_ref().and_then(|target| target.opening.as_ref())
                {
                    Some(crate::aim::Opening::Open { pct, .. }) => {
                        crate::effect::paid(preview.hit.damage.1, Some(*pct))
                    }
                    _ => preview.hit.damage.1,
                };
                prop_assert!(
                    amount <= most,
                    "{} over {:?}",
                    amount,
                    preview.hit.damage
                );
            }
        }
    }

    /// What must hold after every turn of any game.
    #[test]
    fn every_turn_keeps_the_invariants(seed in 0..10_000u64, acts in acts()) {
        let mut state = new_game(seed);
        invariants(&state)?;
        play(&mut state, &acts, invariants)?;
    }

    /// ADR 0030: showing the intents changes nothing: the saved state and
    /// every rng stream are as they were. The rngs and the clock are checked
    /// every turn; the whole save, which costs a serialization each side, only
    /// at the end: `intents` borrows the state shared, so a change it made
    /// would have to stay in it.
    #[test]
    fn showing_intents_changes_nothing(seed in 0..10_000u64, acts in acts()) {
        let mut state = new_game(seed);
        play(&mut state, &acts, |state| {
            let (rngs, now) = (state.rngs.clone(), state.now);
            let shown = crate::ai::intents(state);
            prop_assert_eq!(&state.rngs, &rngs, "an rng stream moved");
            prop_assert_eq!(state.now, now);
            prop_assert_eq!(crate::ai::intents(state), shown, "the same twice");
            Ok(())
        })?;
        let saved = to_ron(&state).unwrap();
        crate::ai::intents(&state);
        prop_assert_eq!(to_ron(&state).unwrap(), saved, "the state changed");
    }

    /// ADR 0030: a lone hostile with the player waiting does what its intent
    /// said: the same kind of command, at the same target, with the same
    /// technique or spell. Scoped to a hostile whose turn starts with nothing
    /// to stir or route, and no quarry to forget (those run before `decide`
    /// and can change what it does): the forecast is `decide`'s answer, not
    /// theirs.
    #[test]
    fn a_lone_hostile_does_what_its_intent_said(
        seed in 0..10_000u64,
        acts in acts(),
        kind in 0..HOSTILES.len(),
        (dx, dy) in (-8..=8i32, -8..=8i32),
        hurt in any::<bool>(),
        unseen in any::<bool>(),
    ) {
        use crate::ai::IntentKind as K;
        let mut state = new_game(seed);
        play(&mut state, &acts, |_| Ok(()))?;
        // Generated floors seldom put an awake hostile in view, so one is
        // placed: a kind, a spot near the player, hurt or not.
        let Ok(player) = state.world.get::<&Position>(state.player).map(|p| *p) else {
            return Ok(());
        };
        let spot = Position { x: player.x + dx, y: player.y + dy };
        let taken = crate::spell::occupied(&state.world, (spot.x, spot.y));
        if !Tile::is_open(state.map.get(spot.x, spot.y)) || taken {
            return Ok(());
        }
        let hostile = state
            .spawn(crate::spawn::Spawn::blueprint(HOSTILES[kind]).with(spot))
            .unwrap();
        if hurt {
            state.world.get::<&mut Health>(hostile).unwrap().current = 1;
        }
        let others: Vec<hecs::Entity> = state
            .world
            .query::<hecs::Entity>()
            .with::<&Health>()
            .iter()
            .filter(|&other| other != hostile && other != state.player)
            .collect();
        for other in others {
            state.world.despawn(other).unwrap();
        }
        if unseen {
            state.memory.visible = crate::map::Grid::new(state.map.width, state.map.height, false);
        } else {
            crate::testkit::see_everything(&mut state);
        }
        let Some(said) = crate::ai::intent(&state, hostile) else {
            return Ok(());
        };
        // With an enemy perceived, `notice` only records where it stands, which
        // `decide` ignores; with none, it can forget a quarry first.
        let blind = matches!(
            said.kind,
            K::Unaware
                | K::Searching
                | K::OnRound
                | K::Returning
                | K::Waiting
                | K::Looking
                | K::Shunning
        );
        if crate::sleep::stir(&state, hostile).is_some()
            || crate::ai::route(&state, hostile).is_some()
            || blind && crate::ai::notice(&state, hostile).is_some()
        {
            return Ok(());
        }
        let command = crate::time::next_command(&mut state, hostile);
        let flight = (said.kind == K::Fleeing).then_some(command);
        let world = &state.world;
        match (said.kind, command) {
            (
                K::Asleep | K::Unaware | K::Waiting | K::WindingUp | K::Watched,
                Command::Wait(..),
            ) => {}
            (
                K::Closing
                | K::Fleeing
                | K::Rallying
                | K::BackingOff
                | K::TakingCover
                | K::OpensDoor
                | K::Searching
                | K::Looking
                | K::Shunning
                | K::Returning
                | K::OnRound,
                Command::Move(..),
            ) => {}
            (K::Strikes, Command::Move(..)) => {}
            (K::Technique, Command::Perform(crate::technique::Perform { technique, .. }, _)) => {
                prop_assert_eq!(said.name, Some(crate::technique::name(world, technique)));
            }
            (K::Spell, Command::Cast(crate::spell::Cast { spell, .. }, _)) => {
                prop_assert_eq!(said.name, Some(crate::spell::name(world, spell)));
            }
            (K::Drawing, Command::Draw(..)) => {}
            (kind, command) => prop_assert!(false, "said {kind:?}, did {command:?}"),
        }
        if matches!(said.kind, K::Strikes | K::Technique | K::Spell | K::Drawing) {
            prop_assert_eq!(said.target, Some(crate::grammar::Subject::you()));
        }
        // A creature in flight never ends a step nearer what it runs from.
        if let Some(step) = flight {
            let quarry = state
                .world
                .get::<&crate::entity::Quarry>(hostile)
                .map_or((player.x, player.y), |quarry| quarry.at);
            // Stepping out of a foe's reach gives it a free blow (opportunity),
            // which can kill the fleer: a dead one is nowhere nearer.
            let gap = |state: &GameState| {
                let at = state.world.get::<&Position>(hostile).map(|p| *p).ok()?;
                Some((at.x - quarry.0).abs().max((at.y - quarry.1).abs()))
            };
            let before = gap(&state).unwrap_or(0);
            state.run(step);
            if let Some(after) = gap(&state) {
                prop_assert!(after >= before, "a fleer stepped nearer its quarry");
            }
        }
    }

    /// docs/plans/finds.md: a signature find is what a crafter would have
    /// made, so `craft` and `make` give the same thing from the same
    /// materials, for every recipe and any materials that fit it.
    #[test]
    fn crafting_and_making_give_the_same_thing(
        recipe in 0..64usize,
        picks in proptest::collection::vec(0..64usize, MAX_SLOTS),
    ) {
        let blueprints = blueprints();
        let recipes = blueprints.recipes();
        prop_assume!(!recipes.is_empty());
        let index = recipe % recipes.len();
        let def = recipes[index].clone();
        // A working makes a stock, not a named product (`makes` is empty).
        prop_assume!(def.shapes.is_none());
        let mut materials = Vec::new();
        for (slot, &pick) in def.slots.iter().zip(&picks) {
            let fitting: Vec<_> = blueprints
                .all()
                .filter(|(_, blueprint)| {
                    crate::craft::fits(&def, slot, &crate::craft::Fitting::of_blueprint(blueprint))
                })
                .map(|(id, _)| id)
                .collect();
            prop_assume!(!fitting.is_empty());
            materials.push(fitting[pick % fitting.len()]);
        }

        let mut crafted = crate::state::tests::bare_state_with(blueprints.clone());
        let player = crafted.player;
        crafted.map.set(2, 2, Tile::Workbench);
        let _ = crafted
            .world
            .insert_one(player, crate::entity::Recipes(vec![def.name.clone()]));
        let mut chosen = [None; MAX_SLOTS];
        for (choice, &id) in chosen.iter_mut().zip(&materials) {
            let name = blueprints.by_id(id).map(|b| b.name.clone()).unwrap_or_default();
            *choice = Some(
                crafted
                    .spawn(crate::spawn::Spawn::blueprint(&name).carried_by(player))
                    .unwrap(),
            );
        }
        crate::craft::craft(&mut crafted, player, u32::try_from(index).unwrap(), chosen);
        let product = crate::holding::carried(&crafted.world, player)
            .into_iter()
            .find(|&thing| {
                crafted
                    .world
                    .get::<&crate::entity::Made>(thing)
                    .is_ok_and(|made| made.0 == def.makes)
            });
        let product = product.expect("the craft made its product");
        let quality = *crafted.world.get::<&crate::entity::Quality>(product).unwrap();

        let mut made = crate::state::tests::bare_state_with(blueprints.clone());
        let found = crate::craft::make(&mut made, &def, &materials, quality, None);
        let found = found.expect("make made its product");
        prop_assert_eq!(what_it_is(&crafted, product), what_it_is(&made, found));
    }

    /// docs/plans/finds.md: looking at any find says what it does. Every
    /// entry of the find table, made in any dungeon and phase, has a look
    /// line for each of its mechanical parts (and for what it lays).
    #[test]
    fn every_find_says_what_it_does(seed in 0..10_000u64) {
        let mut state = new_game(seed);
        let table = state.blueprints.finds().to_vec();
        let dungeons: Vec<String> = state.blueprints.dungeons().map(|(key, _)| key.to_string()).collect();
        let phases: Vec<String> = state.blueprints.phases().iter().map(|p| p.key.clone()).collect();
        for def in &table {
            for dungeon in &dungeons {
                for phase in &phases {
                    let here = crate::find::Here {
                        dungeon: dungeon.clone(),
                        floor: 2,
                        phase: phase.clone(),
                    };
                    let Some(item) = crate::find::make(&mut state, def, &here, (2, 2)) else {
                        continue;
                    };
                    let lines = crate::view::facts(&state, item).join("\n");
                    let name = what_it_is(&state, item);
                    for (has, word) in finds_parts(&state, item) {
                        prop_assert!(
                            !has || lines.contains(word),
                            "{name} has no look line with {word:?}:\n{lines}"
                        );
                    }
                }
            }
        }
    }
}

/// Each mechanical part of `item` (and of what it lays) with the words its
/// look lines must carry.
fn finds_parts(state: &GameState, item: hecs::Entity) -> Vec<(bool, &'static str)> {
    use crate::blueprint::ComponentDef;
    use crate::entity as e;
    let world = &state.world;
    let mut parts = vec![
        (world.satisfies::<&e::Weapon>(item), "melee"),
        (world.satisfies::<&e::Focus>(item), "a focus for"),
        (world.satisfies::<&e::Throwable>(item), "thrown"),
        (world.satisfies::<&e::Shatters>(item), "Thrown, it breaks"),
        (world.satisfies::<&e::Descends>(item), "climb down"),
        (world.satisfies::<&e::Offered>(item), "one of three"),
        (
            world.get::<&e::Armor>(item).is_ok_and(|armor| {
                state
                    .blueprints
                    .damage_types()
                    .ids()
                    .any(|k| armor.of(k) != 0)
            }),
            "armor:",
        ),
        (
            world
                .get::<&e::OnHit>(item)
                .is_ok_and(|on_hit| !on_hit.0.is_empty()),
            "its blows",
        ),
    ];
    if let Ok(lays) = world.get::<&e::Lays>(item) {
        let laid = state.blueprints.get(&lays.0);
        let laid = laid.map_or(&[][..], |laid| laid.components.as_slice());
        for part in laid {
            match part {
                ComponentDef::Hazard(_) => parts.push((true, "whoever steps there")),
                ComponentDef::Obscures => parts.push((true, "blocks sight")),
                _ => {}
            }
        }
    }
    parts
}

/// The parts of a made thing that a property or quality can change.
fn what_it_is(state: &GameState, thing: hecs::Entity) -> String {
    let world = &state.world;
    format!(
        "{:?}",
        (
            world
                .get::<&crate::entity::Name>(thing)
                .ok()
                .map(|n| n.0.clone()),
            world.get::<&crate::entity::Quality>(thing).ok().map(|q| *q),
            world.get::<&crate::entity::Weapon>(thing).ok().map(|w| *w),
            world.get::<&crate::entity::Armor>(thing).ok().map(|a| *a),
            world.get::<&crate::entity::Focus>(thing).ok().map(|f| *f),
            world
                .get::<&crate::entity::OnHit>(thing)
                .ok()
                .map(|o| o.0.clone()),
            world
                .get::<&crate::entity::Projectile>(thing)
                .ok()
                .map(|p| *p),
        )
    )
}
