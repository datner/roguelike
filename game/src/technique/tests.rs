use super::*;
use crate::damage::Damage;
use crate::entity::{DamageTypeId, DamageTypes, Health, Learner, Stat, Weapon};
use crate::input::{Dir, PlayerAction};
use crate::state::tests::bare_state;
use crate::testkit::{last_log, see_everything, sure_hits, thing};
use crate::time::take_turn;

/// A lunge as `Lunge.ron` has it, needing what `needs` names.
fn lunge(stamina: u32, needs: Vec<Need>) -> Technique {
    Technique {
        domain: Domain::Martial,
        reach: 2,
        recharge: 500,
        stamina,
        requires: needs,
        riders: Vec::new(),
        uses: None,
        bonuses: Vec::new(),
        combo: None,
    }
}

fn pierce(state: &GameState) -> SkillId {
    state.blueprints.skills().id("Pierce").unwrap()
}

/// A bare room, everything in view, the player holding a thrusting blade
/// in the right hand and knowing a lunge that needs Pierce.
fn lunger() -> (GameState, Entity) {
    let mut state = bare_state();
    see_everything(&mut state);
    wield(&mut state, &[DamageTypeId::PIERCING]);
    let needs = vec![Need::Wielding(vec![pierce(&state)])];
    let technique = learn(&mut state, lunge(0, needs), Blow::default());
    (state, technique)
}

fn wield(state: &mut GameState, kinds: &[DamageTypeId]) -> Entity {
    let player = state.player;
    thing("blade")
        .item()
        .with(Weapon {
            min: 2,
            max: 2,
            stat: Stat::Agility,
            types: DamageTypes::of(kinds),
        })
        .equipped_on(player, 2)
        .make(state)
}

fn learn(state: &mut GameState, technique: Technique, blow: Blow) -> Entity {
    let player = state.player;
    thing("lunge")
        .with(technique)
        .with(crate::entity::Verb {
            word: "lunge".to_string(),
            at: true,
        })
        .with(Dash {
            tiles: 1,
            away: false,
        })
        .with(blow)
        .attached_to(player)
        .make(state)
}

fn goblin(state: &mut GameState, at: (i32, i32)) -> Entity {
    thing("goblin")
        .at(at.0, at.1)
        .health(10)
        .hostile()
        .make(state)
}

fn perform(state: &mut GameState, technique: Entity, at: (i32, i32)) {
    let technique = ItemRef::of(&state.world, technique).unwrap();
    take_turn(state, PlayerAction::Perform { technique, at });
}

fn at(state: &GameState, who: Entity) -> (i32, i32) {
    ranged::position(state, who).unwrap()
}

fn health(state: &GameState, who: Entity) -> i32 {
    state.world.get::<&Health>(who).unwrap().current
}

/// The real brute and a player beside it, from the data.
fn brute_beside_player() -> (GameState, Entity) {
    let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
    let mut state = crate::state::tests::bare_state_with(data);
    let brute = state
        .spawn(crate::spawn::Spawn::blueprint("GoblinBrute").at(2, 1))
        .unwrap();
    crate::testkit::see_everything(&mut state);
    (state, brute)
}

fn swing(state: &mut GameState, brute: Entity) {
    let swing = known(&state.world, brute)[0];
    state.run(Command::from(Perform {
        actor: brute,
        technique: swing,
        at: (1, 1),
    }));
}

fn player_health(state: &GameState) -> i32 {
    state
        .world
        .get::<&crate::entity::Health>(state.player)
        .unwrap()
        .current
}

#[test]
fn a_wind_up_marks_its_tiles_and_lands_when_it_ends() {
    let (mut state, brute) = brute_beside_player();
    crate::testkit::sure_hits(&mut state, brute);
    let before = player_health(&state);
    swing(&mut state, brute);
    assert!(telegraphed(&state).contains(&(1, 1)), "your tile is marked");
    let (view, _) = crate::light::render_layers(
        &state,
        state.map.width,
        state.map.height,
        crate::light::Flicker::REST,
    )
    .flat();
    let me = state
        .world
        .get::<&Position>(state.player)
        .map(|p| *p)
        .unwrap();
    let camera = crate::camera::Camera::follow(
        (me.x, me.y),
        (state.map.width, state.map.height),
        (state.map.width, state.map.height),
    );
    let (sx, sy) = camera.world_to_screen((1, 1));
    assert_eq!(
        view.get(sx, sy).unwrap().bg,
        crate::state::TELEGRAPH_BG,
        "drawn"
    );
    assert_eq!(player_health(&state), before, "nothing yet");
    assert_eq!(
        crate::testkit::last_log(&state),
        "The goblin brute winds up a heavy swing."
    );
    let telegraph = winding_up(&state.world, brute).unwrap();
    crate::effect::schedule_expiry(&mut state, telegraph);
    state.now = state.now.after(150);
    crate::effect::expire_effect(&mut state, telegraph, None);
    crate::command::apply_commands(&mut state);
    assert!(player_health(&state) < before, "it landed");
    assert!(telegraphed(&state).is_empty());
}

#[test]
fn stepping_out_of_the_marked_tiles_avoids_the_blow() {
    let (mut state, brute) = brute_beside_player();
    crate::testkit::sure_hits(&mut state, brute);
    let before = player_health(&state);
    swing(&mut state, brute);
    let telegraph = winding_up(&state.world, brute).unwrap();
    let player = state.player;
    *state.world.get::<&mut Position>(player).unwrap() = Position { x: 5, y: 1 };
    state.now = state.now.after(150);
    crate::effect::expire_effect(&mut state, telegraph, None);
    crate::command::apply_commands(&mut state);
    assert_eq!(player_health(&state), before);
}

#[test]
fn a_step_onto_a_marked_tile_is_warned_and_others_are_not() {
    let (mut state, brute) = brute_beside_player();
    swing(&mut state, brute);
    let player = state.player;
    *state.world.get::<&mut Position>(player).unwrap() = Position { x: 4, y: 1 };
    assert!(step_warning(&state, Dir::W).is_some(), "into the swing");
    assert_eq!(step_warning(&state, Dir::E), None, "away from it");
    state.memory.visible.set(3, 1, false);
    assert_eq!(step_warning(&state, Dir::W), None, "not in view");
}

#[test]
fn a_bump_at_a_creature_on_a_marked_tile_is_not_warned() {
    let (mut state, brute) = brute_beside_player();
    swing(&mut state, brute);
    thing("rat").health(3).at(1, 2).make(&mut state);
    assert_eq!(step_warning(&state, Dir::S), None);
    assert!(step_warning(&state, Dir::SE).is_some());
}

#[test]
fn a_swap_with_your_summon_onto_a_marked_tile_is_warned() {
    let (mut state, brute) = brute_beside_player();
    swing(&mut state, brute);
    let player = state.player;
    thing("wolf")
        .health(3)
        .summoned_by(player)
        .at(1, 2)
        .make(&mut state);
    assert!(step_warning(&state, Dir::S).is_some());
}

/// A brute winding up at the player, and a content technique `name` the
/// player knows and always hits with.
fn winding_brute_and(name: &str) -> (GameState, Entity, Entity) {
    let (mut state, brute) = brute_beside_player();
    swing(&mut state, brute);
    let player = state.player;
    crate::testkit::sure_hits(&mut state, player);
    let technique = state
        .spawn(crate::spawn::Spawn::blueprint(name).attached_to(player))
        .unwrap();
    (state, brute, technique)
}

fn perform_at_brute(state: &mut GameState, technique: Entity) {
    state.run(Command::from(Perform {
        actor: state.player,
        technique,
        at: (2, 1),
    }));
}

fn brute_health(state: &GameState, brute: Entity) -> i32 {
    state
        .world
        .get::<&crate::entity::Health>(brute)
        .unwrap()
        .current
}

#[test]
fn plain_damage_during_the_wind_up_does_not_stagger_it() {
    let (mut state, brute) = brute_beside_player();
    swing(&mut state, brute);
    state.run(
        Damage {
            target: brute,
            amount: 2,
            cause: crate::command::DamageCause::Fall,
        }
        .into(),
    );
    assert!(winding_up(&state.world, brute).is_some());
    assert!(crate::effect::is_open(&state.world, brute, state.now));
}

#[test]
fn a_hit_on_a_winding_brute_lands_sure_and_leaves_the_wind_up() {
    let (mut state, brute) = brute_beside_player();
    swing(&mut state, brute);
    let player = state.player;
    let mut mods = crate::combat::BlowMods::bump(&state.world, player);
    mods.accuracy = -1_000;
    let outcome = crate::combat::blow(&mut state, player, brute, &mods, None, None);
    crate::command::apply_commands(&mut state);
    assert_eq!(outcome, Some(crate::combat::Outcome::Hit));
    assert!(winding_up(&state.world, brute).is_some(), "it goes on");
}

#[test]
fn a_trip_staggers_a_wind_up_and_leaves_it_open_without_damage() {
    let (mut state, brute, trip) = winding_brute_and("Trip");
    let before = brute_health(&state, brute);
    perform_at_brute(&mut state, trip);
    assert!(winding_up(&state.world, brute).is_none());
    assert!(
        state
            .log
            .recent(6)
            .any(|line| line.starts_with("The goblin brute staggers")),
        "it staggers"
    );
    assert!(crate::effect::is_open(&state.world, brute, state.now));
    assert_eq!(
        brute_health(&state, brute),
        before,
        "a trip deals no damage"
    );
}

/// docs/plans/log-reading.md: a trip's stagger and the opening it makes are
/// one opening line, with the tripper's glyph as its who.
#[test]
fn a_trips_stagger_and_opening_are_one_opening_line_the_tripper_owns() {
    use crate::state::LineClass;
    let (mut state, _brute, trip) = winding_brute_and("Trip");
    perform_at_brute(&mut state, trip);
    let lines = crate::testkit::marked(&state);
    let (_, text, mark) = lines
        .iter()
        .find(|(_, line, _)| line.starts_with("The goblin brute staggers"))
        .expect("it staggers");
    assert!(
        text.contains(" and "),
        "the opening joins the stagger: {text}"
    );
    assert_eq!(mark.class, LineClass::Opening);
    let tripper = state
        .world
        .get::<&crate::entity::Appearance>(state.player)
        .ok()
        .map(|look| (look.glyph, look.fg));
    assert_eq!(mark.who, tripper);
}

/// docs/plans/log-colour.md: the brute's own action is a chain of its own,
/// started with the brute's glyph, never one that follows the player's.
#[test]
fn a_brutes_own_action_starts_a_new_chain_with_its_glyph() {
    let (mut state, brute) = brute_beside_player();
    swing(&mut state, brute);
    let lines = crate::testkit::marked(&state);
    let (_, _, first) = lines.last().expect("the swing says something");
    let brutes = state
        .world
        .get::<&crate::entity::Appearance>(brute)
        .ok()
        .map(|look| (look.glyph, look.fg));
    assert!(brutes.is_some());
    assert_eq!(first.who, brutes, "{lines:?}");
}

#[test]
fn a_headbutt_staggers_a_wind_up_and_leaves_it_open() {
    let (mut state, brute, headbutt) = winding_brute_and("Headbutt");
    perform_at_brute(&mut state, headbutt);
    assert!(winding_up(&state.world, brute).is_none());
    assert!(crate::effect::is_open(&state.world, brute, state.now));
}

#[test]
fn a_shove_staggers_a_wind_up_and_into_a_wall_leaves_it_open() {
    let (mut state, brute, shove) = winding_brute_and("Shove");
    state.map.set(3, 1, Tile::Wall);
    perform_at_brute(&mut state, shove);
    assert!(winding_up(&state.world, brute).is_none());
    assert!(crate::effect::is_open(&state.world, brute, state.now));
}

#[test]
fn a_shove_across_open_floor_staggers_a_wind_up_and_leaves_it_open() {
    let (mut state, brute, shove) = winding_brute_and("Shove");
    perform_at_brute(&mut state, shove);
    assert!(winding_up(&state.world, brute).is_none());
    assert!(crate::effect::is_open(&state.world, brute, state.now));
}

#[test]
fn a_trip_shows_at_least_nine_in_ten_to_hit_a_goblin() {
    let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
    let mut state = crate::state::tests::bare_state_with(data);
    let goblin = state
        .spawn(crate::spawn::Spawn::blueprint("Goblin").at(2, 1))
        .unwrap();
    let player = state.player;
    let trip = known(&state.world, player)
        .into_iter()
        .find(|&t| {
            state
                .world
                .get::<&Name>(t)
                .is_ok_and(|name| name.0 == "trip")
        })
        .expect("the starting origin knows the trip");
    let ready = ready(&state, player, trip).unwrap();
    let odds = crate::combat::odds(&state, &ready.strike, player, goblin);
    assert!(odds.hit_bp >= 9_000, "{}", odds.hit_bp);
}

#[test]
fn a_trips_opening_outlasts_the_trippers_next_turn() {
    let (mut state, brute, trip) = winding_brute_and("Trip");
    perform_at_brute(&mut state, trip);
    state.now = state.now.after(crate::cost::TICKS_PER_TURN);
    assert!(crate::effect::is_open(&state.world, brute, state.now));
}

#[test]
fn a_shove_over_the_edge_of_a_chasm_kills() {
    let mut state = crate::state::tests::bare_state();
    state.map.set(3, 1, Tile::Chasm);
    let goblin = crate::testkit::thing("goblin")
        .health(8)
        .hostile()
        .at(2, 1)
        .make(&mut state);
    let player = state.player;
    shove(&mut state, player, goblin, 2);
    crate::command::apply_commands(&mut state);
    assert!(
        state.world.satisfies::<&crate::entity::Dead>(goblin) || !state.world.contains(goblin),
        "gone over the edge"
    );
    assert!(
        state
            .log
            .recent(5)
            .any(|line| line == "The goblin falls into the chasm.")
    );
}

#[test]
fn a_shove_into_deep_water_drowns() {
    let mut state = crate::state::tests::bare_state();
    state.map.set(3, 1, Tile::DeepWater);
    let goblin = crate::testkit::thing("goblin")
        .health(8)
        .hostile()
        .at(2, 1)
        .make(&mut state);
    let player = state.player;
    shove(&mut state, player, goblin, 2);
    crate::command::apply_commands(&mut state);
    assert!(
        state.world.satisfies::<&crate::entity::Dead>(goblin) || !state.world.contains(goblin),
        "drowned"
    );
    assert!(
        state
            .log
            .recent(5)
            .any(|line| line == "The goblin sinks into the deep water.")
    );
}

#[test]
fn the_player_shoved_into_deep_water_hauls_out_a_turn_down() {
    let mut state = crate::state::tests::bare_state();
    state.map.set(4, 1, Tile::DeepWater);
    let goblin = crate::testkit::thing("goblin")
        .health(8)
        .hostile()
        .at(1, 1)
        .make(&mut state);
    let player = state.player;
    *state.world.get::<&mut Position>(player).unwrap() = Position { x: 2, y: 1 };
    state
        .world
        .insert_one(player, crate::entity::Energy(0))
        .unwrap();
    shove(&mut state, goblin, player, 2);
    crate::command::apply_commands(&mut state);
    assert_eq!(at(&state, player), (3, 1), "on the bank, a tile on");
    assert!(!state.game_over);
    assert_eq!(
        state.world.get::<&crate::entity::Energy>(player).unwrap().0,
        -crate::cost::FLOUNDER
    );
    assert_eq!(
        last_log(&state),
        "You plunge into the deep water and haul yourself out."
    );
}

#[test]
fn a_lunge_steps_in_and_strikes_from_two_tiles() {
    let (mut state, technique) = lunger();
    let player = state.player;
    sure_hits(&mut state, player);
    let goblin = goblin(&mut state, (3, 1));

    perform(&mut state, technique, (3, 1));

    assert_eq!(at(&state, player), (2, 1));
    assert!(health(&state, goblin) < 10);
    assert!(
        state
            .log
            .recent(10)
            .any(|line| line == "You lunge at the goblin.")
    );
}

/// Effects `who` is under.
fn effects_on(state: &GameState, who: Entity) -> usize {
    state
        .world
        .query::<&crate::entity::EffectTarget>()
        .iter()
        .filter(|target| target.0 == who)
        .count()
}

/// Gives the wielded weapon `shape`.
fn shape_the_blade(state: &mut GameState, shape: crate::entity::Strikes) {
    let blades: Vec<Entity> = state
        .world
        .query::<(Entity, &Weapon)>()
        .iter()
        .map(|(blade, _)| blade)
        .collect();
    for blade in blades {
        let _ = state.world.insert_one(blade, shape);
    }
}

#[test]
fn a_lunge_with_a_through_blade_strikes_the_one_behind_without_its_rider() {
    let mut state = bare_state();
    see_everything(&mut state);
    let player = state.player;
    sure_hits(&mut state, player);
    wield(&mut state, &[DamageTypeId::PIERCING]);
    shape_the_blade(&mut state, crate::entity::Strikes::Through);
    let bleeding = state.blueprints.id("Bleeding").unwrap();
    let technique = learn(
        &mut state,
        Technique {
            riders: vec![Rider::Effect(bleeding)],
            ..lunge(0, Vec::new())
        },
        Blow::default(),
    );
    let front = goblin(&mut state, (3, 1));
    let behind = goblin(&mut state, (4, 1));
    let far = goblin(&mut state, (5, 1));
    // The preview reads the line from where the dash ends, as the Do does.
    let ready = ready(&state, player, technique).unwrap();
    let footprint = footprint(&state, player, &ready, (3, 1)).unwrap();
    assert_eq!(shaped(&state, player, &ready, &footprint), [behind]);

    perform(&mut state, technique, (3, 1));

    assert_eq!(at(&state, player), (2, 1));
    assert!(health(&state, front) < 10 && health(&state, behind) < 10);
    assert_eq!(health(&state, far), 10);
    assert!(effects_on(&state, front) > 0);
    assert_eq!(effects_on(&state, behind), 0);
}

#[test]
fn an_area_technique_with_a_through_blade_strikes_no_second_creature() {
    let (mut state, technique) = sweeper(Shape::Nova { radius: 1 });
    shape_the_blade(&mut state, crate::entity::Strikes::Through);
    let east = goblin(&mut state, (2, 1));
    let behind = goblin(&mut state, (3, 1));

    perform(&mut state, technique, (1, 1));

    assert!(health(&state, east) < 10);
    assert_eq!(health(&state, behind), 10);
}

#[test]
fn a_lunge_is_one_leap_and_a_shove_is_one_shoved_move() {
    use crate::entity::SpawnSeq;
    use crate::fx::{Fx, Moved, take_fx};

    let (mut state, technique) = lunger();
    let player = state.player;
    let me = *state.world.get::<&SpawnSeq>(player).unwrap();
    sure_hits(&mut state, player);
    let goblin = goblin(&mut state, (3, 1));
    let it = *state.world.get::<&SpawnSeq>(goblin).unwrap();
    state.memory.visible.set(1, 1, true);
    state.memory.visible.set(2, 1, true);
    state.memory.visible.set(3, 1, true);
    take_fx(&mut state);

    perform(&mut state, technique, (3, 1));
    let moves: Vec<Fx> = take_fx(&mut state)
        .into_iter()
        .filter(|fx| matches!(fx, Fx::Move { .. }))
        .collect();
    assert_eq!(
        moves,
        [Fx::Move {
            who: me,
            from: (1, 1),
            to: (2, 1),
            how: Moved::Leapt
        }]
    );

    for tile in 1..7 {
        state.memory.visible.set(tile, 1, true);
    }
    shove(&mut state, player, goblin, 2);
    assert_eq!(
        take_fx(&mut state),
        [Fx::Move {
            who: it,
            from: (3, 1),
            to: (5, 1),
            how: Moved::Shoved
        }]
    );
    // Held firm against a wall: no tile changed, nothing to slide.
    state.map.set(6, 1, Tile::Wall);
    shove(&mut state, player, goblin, 3);
    assert_eq!(at(&state, goblin), (5, 1));
    assert!(take_fx(&mut state).is_empty());
}

#[test]
fn an_ability_is_listed_as_one_and_performs_like_any_technique() {
    let (mut state, technique) = lunger();
    let player = state.player;
    let _ = state.world.insert_one(technique, crate::entity::Ability);
    sure_hits(&mut state, player);
    let goblin = goblin(&mut state, (3, 1));

    assert!(techniques(&state).iter().all(|view| view.ability));
    perform(&mut state, technique, (3, 1));

    assert!(health(&state, goblin) < 10);
}

#[test]
fn a_lunge_from_beside_its_target_strikes_without_moving() {
    let (mut state, technique) = lunger();
    let player = state.player;
    sure_hits(&mut state, player);
    let goblin = goblin(&mut state, (2, 1));

    perform(&mut state, technique, (2, 1));

    assert_eq!(at(&state, player), (1, 1));
    assert!(health(&state, goblin) < 10);
}

/// Refused input logs why and leaves the world as it was.
fn refused(state: &mut GameState, technique: Entity, aim: (i32, i32), why: &str) {
    let player = state.player;
    let now = state.now;
    perform(state, technique, aim);
    assert_eq!(last_log(state), why);
    assert_eq!(at(state, player), (1, 1));
    assert_eq!(state.now, now);
}

#[test]
fn a_lunge_needs_an_enemy_in_reach_on_a_clear_line() {
    let (mut state, technique) = lunger();
    goblin(&mut state, (4, 1));
    refused(&mut state, technique, (4, 1), "That is out of reach.");
    goblin(&mut state, (3, 2));
    refused(&mut state, technique, (3, 2), "Only in a straight line.");
    refused(&mut state, technique, (1, 3), "No enemy in reach.");
    goblin(&mut state, (3, 3));
    thing("rubble")
        .at(2, 2)
        .with(crate::entity::BlocksMovement)
        .make(&mut state);
    refused(&mut state, technique, (3, 3), "Something is in the way.");
    refused(&mut state, technique, (1, 1), "You can't aim at yourself.");
}

#[test]
fn a_perform_out_of_reach_is_refused_by_its_own_consider_and_never_runs() {
    let (mut state, technique) = lunger();
    let player = state.player;
    sure_hits(&mut state, player);
    let goblin = goblin(&mut state, (4, 1));
    let verb = Perform {
        actor: player,
        technique,
        at: (4, 1),
    };

    let refused = crate::action::preview(&state, verb).refused;
    let out_of_reach = state.blueprints.reasons().out_of_reach();
    assert_eq!(
        refused,
        Some(crate::action::Why {
            by: player,
            reason: out_of_reach
        })
    );
    // The bracket refuses it too, so its Do (pay, step, strike) never runs.
    state.run(verb.into());
    assert_eq!(at(&state, player), (1, 1));
    assert_eq!(health(&state, goblin), 10);
    assert!(
        !state.world.satisfies::<&Recharging>(technique),
        "no recharge started"
    );
}

#[test]
fn a_lunge_with_a_slashing_blade_is_refused() {
    let mut state = bare_state();
    see_everything(&mut state);
    wield(&mut state, &[DamageTypeId::SLASHING]);
    let needs = vec![Need::Wielding(vec![pierce(&state)])];
    let technique = learn(&mut state, lunge(0, needs), Blow::default());
    goblin(&mut state, (3, 1));
    refused(&mut state, technique, (3, 1), "Your lunge needs Pierce.");
}

#[test]
fn a_skill_need_asks_for_its_level() {
    let mut state = bare_state();
    see_everything(&mut state);
    wield(&mut state, &[DamageTypeId::PIERCING]);
    let dagger = state.blueprints.skills().id("Dagger").unwrap();
    let technique = learn(
        &mut state,
        lunge(0, vec![Need::Skill(dagger, 3)]),
        Blow::default(),
    );
    goblin(&mut state, (3, 1));
    refused(&mut state, technique, (3, 1), "Your lunge needs Dagger 3.");

    let mut skills = crate::entity::Skills::default();
    skills.set(dagger, skill::xp_for(3));
    let player = state.player;
    let _ = state.world.insert_one(player, skills);
    perform(&mut state, technique, (3, 1));
    assert_eq!(at(&state, player), (2, 1));
}

#[test]
fn performing_starts_a_recharge_read_from_the_timestamps() {
    let (mut state, technique) = lunger();
    let player = state.player;
    goblin(&mut state, (3, 1));
    perform(&mut state, technique, (3, 1));
    let _ = state.world.insert_one(player, Position { x: 1, y: 1 });

    refused(&mut state, technique, (3, 1), "Your lunge is not ready.");
    assert_eq!(techniques(&state)[0].recharging, 4);

    state.now = state.now.after(500);
    assert!(ready(&state, player, technique).is_ok());
    assert_eq!(techniques(&state)[0].recharging, 0);
}

fn pool(value: u32) -> Stamina {
    Stamina(Pool {
        value,
        max: 10,
        as_of: crate::time::Tick::default(),
        regen_ticks: 0,
        growth: Vec::new(),
    })
}

#[test]
fn stamina_is_paid_from_a_pool_and_refused_without_enough() {
    let mut state = bare_state();
    see_everything(&mut state);
    let player = state.player;
    wield(&mut state, &[DamageTypeId::PIERCING]);
    let technique = learn(&mut state, lunge(3, Vec::new()), Blow::default());
    goblin(&mut state, (3, 1));
    refused(&mut state, technique, (3, 1), "Not enough stamina.");

    let _ = state.world.insert_one(player, pool(2));
    refused(&mut state, technique, (3, 1), "Not enough stamina.");

    let _ = state.world.insert_one(player, pool(5));
    perform(&mut state, technique, (3, 1));
    let (left, rates) = stamina(&state, player).unwrap();
    assert_eq!(left.current(rates, state.now), 2);
}

#[test]
fn a_technique_costing_nothing_needs_no_pool() {
    let (mut state, technique) = lunger();
    let player = state.player;
    goblin(&mut state, (3, 1));
    perform(&mut state, technique, (3, 1));
    assert_eq!(at(&state, player), (2, 1));
    assert!(!state.world.satisfies::<&Stamina>(player));
}

#[test]
fn a_plain_lunge_rolls_like_a_bump_from_the_same_stream() {
    // One lunges from two tiles, the other bumps from beside: the same
    // draws, the same damage, and the same stream after.
    let (mut lunging, technique) = lunger();
    let (mut bumping, _) = lunger();
    let player = lunging.player;
    let _ = bumping.world.insert_one(player, Position { x: 2, y: 1 });
    let a = goblin(&mut lunging, (3, 1));
    let b = goblin(&mut bumping, (3, 1));

    perform(&mut lunging, technique, (3, 1));
    take_turn(&mut bumping, PlayerAction::Move(crate::input::Dir::E));

    assert_eq!(health(&lunging, a), health(&bumping, b));
    assert_eq!(lunging.rngs.combat, bumping.rngs.combat);
}

#[test]
fn a_blow_shifts_accuracy_and_damage() {
    let (mut state, _) = lunger();
    let player = state.player;
    let plain = combat::blow_strike(
        &state.world,
        state.blueprints.skills(),
        player,
        &BlowMods::default(),
    )
    .unwrap()
    .0;
    let technique = learn(
        &mut state,
        lunge(0, Vec::new()),
        Blow {
            accuracy: 2,
            damage_pct: 50,
            unarmed: false,
            mastery: 0,
        },
    );
    let (ready, _) = inspect(&state, player, technique).unwrap();
    assert_eq!(ready.strike.accuracy, plain.accuracy + 2);
    let view = techniques(&state);
    assert_eq!(view[1].damage, (3, 3));
}

#[test]
fn a_lunge_trains_what_the_blow_uses() {
    let (mut state, technique) = lunger();
    let player = state.player;
    let _ = state.world.insert_one(player, Learner);
    sure_hits(&mut state, player);
    goblin(&mut state, (3, 1));
    perform(&mut state, technique, (3, 1));
    let pierce = pierce(&state);
    assert!(skill::xp(&state.world, player, pierce) > 0);
}

#[test]
fn the_aim_preview_agrees_with_the_performance() {
    let (mut state, technique) = lunger();
    goblin(&mut state, (3, 1));
    goblin(&mut state, (3, 2));
    goblin(&mut state, (5, 1));
    let shot = crate::aim::Shot::Technique(ItemRef::of(&state.world, technique).unwrap());

    assert_eq!(crate::aim::aim_targets(&state, shot), [(3, 1)]);
    let aim = crate::aim::aim(&state, shot, (3, 1)).unwrap();
    assert_eq!(aim.target.as_ref().map(|t| t.name.as_str()), Some("goblin"));
    assert_eq!((aim.problem, aim.hit.damage), (None, (2, 2)));
    assert!(aim.hit.chances.is_some());
    let off_line = crate::aim::aim(&state, shot, (3, 2)).unwrap();
    assert_eq!(
        off_line.problem.as_deref(),
        Some("Only in a straight line.")
    );
    assert_eq!(off_line.target, None);
}

/// The player, holding a slashing blade, knowing an area technique.
fn sweeper(shape: Shape) -> (GameState, Entity) {
    let mut state = bare_state();
    see_everything(&mut state);
    let player = state.player;
    sure_hits(&mut state, player);
    wield(&mut state, &[DamageTypeId::SLASHING]);
    let technique = thing("cleave")
        .with(Technique {
            ..lunge(0, Vec::new())
        })
        .with(Area {
            shape,
            hits: crate::entity::Hits::Enemies,
            falloff: 0,
        })
        .attached_to(player)
        .make(&mut state);
    (state, technique)
}

#[test]
fn a_cleave_strikes_every_enemy_around_and_spares_allies() {
    let (mut state, technique) = sweeper(Shape::Nova { radius: 1 });
    let player = state.player;
    let east = goblin(&mut state, (2, 1));
    let south = goblin(&mut state, (1, 2));
    let far = goblin(&mut state, (3, 1));
    let wolf = thing("wolf")
        .at(2, 2)
        .health(10)
        .summoned_by(player)
        .make(&mut state);

    perform(&mut state, technique, (1, 1));

    assert!(health(&state, east) < 10 && health(&state, south) < 10);
    assert_eq!((health(&state, far), health(&state, wolf)), (10, 10));
    assert!(state.log.recent(10).any(|line| line == "You cleave."));
}

#[test]
fn an_area_with_no_enemy_in_it_is_refused() {
    let (mut state, technique) = sweeper(Shape::Nova { radius: 1 });
    goblin(&mut state, (3, 1));
    refused(&mut state, technique, (1, 1), "No enemy in reach.");
}

#[test]
fn a_wall_stops_a_sweep_as_it_stops_a_cone_spell() {
    let (mut state, technique) = sweeper(Shape::Cone);
    let behind = goblin(&mut state, (3, 1));
    let open = (state.map.clone(), behind);
    if let Some(tile) = state.map.get_mut(2, 1) {
        *tile = Tile::Wall;
    }
    refused(&mut state, technique, (3, 1), "No enemy in reach.");

    state.map = open.0;
    perform(&mut state, technique, (3, 1));
    assert!(health(&state, open.1) < 10);
}

#[test]
fn an_area_preview_counts_everyone_the_blows_reach() {
    let (mut state, technique) = sweeper(Shape::Nova { radius: 1 });
    goblin(&mut state, (2, 1));
    goblin(&mut state, (2, 2));
    let shot = crate::aim::Shot::Technique(ItemRef::of(&state.world, technique).unwrap());
    let aim = crate::aim::aim(&state, shot, (1, 1)).unwrap();
    // In the room's corner, walls leave four of the nine tiles.
    assert_eq!(
        (aim.ground.caught, aim.problem, aim.ground.area.len()),
        (2, None, 4)
    );
    assert_eq!(aim.hit.chances, None);
    assert_eq!(techniques(&state)[0].shape, Some(Shape::Nova { radius: 1 }));
}

/// The player knowing a one-tile technique with `riders`, wielding a
/// thrusting blade, every blow landing.
fn rider(riders: Vec<Rider>) -> (GameState, Entity) {
    let mut state = bare_state();
    see_everything(&mut state);
    let player = state.player;
    sure_hits(&mut state, player);
    wield(&mut state, &[DamageTypeId::PIERCING]);
    let technique = thing("shove")
        .with(Technique {
            reach: 1,
            riders,
            ..lunge(0, Vec::new())
        })
        .attached_to(player)
        .make(&mut state);
    (state, technique)
}

fn tough_goblin(state: &mut GameState, at: (i32, i32)) -> Entity {
    thing("goblin")
        .at(at.0, at.1)
        .health(100)
        .hostile()
        .make(state)
}

/// The real content, the player at (1, 1).
fn content() -> GameState {
    crate::state::tests::bare_state_with(crate::testkit::blueprints())
}

/// `creature` braced, as the `Brace` technique leaves it.
fn brace(state: &mut GameState, creature: Entity) {
    let blueprint = state.blueprints.id("Braced").unwrap();
    state.run(
        crate::verbs::ApplyEffect {
            target: creature,
            blueprint,
            giver: None,
        }
        .into(),
    );
}

/// A melee blow of `amount` from `attacker` at `target`.
fn blow_of(state: &mut GameState, attacker: Entity, target: Entity, amount: i32) -> i32 {
    let before = state.world.get::<&Health>(target).unwrap().current;
    state.run(
        Damage {
            target,
            amount,
            cause: crate::command::DamageCause::Melee {
                attacker,
                types: DamageTypes::single(DamageTypeId::BLUNT),
                graze: false,
                opened: false,
            },
        }
        .into(),
    );
    before - state.world.get::<&Health>(target).unwrap().current
}

fn armored_goblin(state: &mut GameState, at: (i32, i32)) -> Entity {
    let goblin = tough_goblin(state, at);
    state
        .world
        .insert_one(goblin, crate::entity::Armor::uniform(2))
        .unwrap();
    goblin
}

#[test]
fn a_braced_creature_counts_its_armor_twice_against_one_blow() {
    let mut state = content();
    let goblin = armored_goblin(&mut state, (2, 2));
    let player = state.player;
    assert_eq!(blow_of(&mut state, player, goblin, 6), 4, "armor 2");
    brace(&mut state, goblin);
    assert_eq!(blow_of(&mut state, player, goblin, 6), 2, "armor 2 + 2");
    assert!(
        crate::effect::braces(&state.world, goblin, state.now).is_empty(),
        "the blow ends the brace"
    );
    assert_eq!(blow_of(&mut state, player, goblin, 6), 4, "armor 2 again");
}

#[test]
fn a_wholly_soaked_blow_leaves_its_striker_open() {
    let mut state = content();
    let goblin = armored_goblin(&mut state, (2, 2));
    let player = state.player;
    brace(&mut state, goblin);
    assert_eq!(blow_of(&mut state, player, goblin, 4), 0);
    assert!(crate::effect::is_open(&state.world, player, state.now));

    let mut state = content();
    let goblin = armored_goblin(&mut state, (2, 2));
    let player = state.player;
    brace(&mut state, goblin);
    assert_eq!(blow_of(&mut state, player, goblin, 5), 1);
    assert!(!crate::effect::is_open(&state.world, player, state.now));
}

#[test]
fn a_braced_creature_is_not_shoved() {
    let mut state = content();
    let player = state.player;
    let goblin = tough_goblin(&mut state, (2, 2));
    brace(&mut state, goblin);
    state.run(
        crate::verbs::Ride {
            actor: player,
            target: goblin,
            rider: Rider::Shove { tiles: 2 },
        }
        .into(),
    );
    assert_eq!(at(&state, goblin), (2, 2));
    assert!(
        state
            .log
            .recent(10)
            .any(|line| line == "The goblin holds firm.")
    );
}

#[test]
fn a_braced_creature_is_not_knocked_back() {
    let mut state = content();
    let player = state.player;
    let goblin = tough_goblin(&mut state, (2, 2));
    brace(&mut state, goblin);
    crate::technique::shove(&mut state, player, goblin, 2);
    assert_eq!(at(&state, goblin), (2, 2));
}

#[test]
fn brace_ends_at_the_next_action_if_no_blow_came() {
    let mut state = content();
    let player = state.player;
    brace(&mut state, player);
    assert!(!crate::effect::braces(&state.world, player, state.now).is_empty());
    take_turn(&mut state, PlayerAction::Wait);
    assert!(crate::effect::braces(&state.world, player, state.now).is_empty());
}

#[test]
fn the_brace_technique_braces_its_performer() {
    let mut state = content();
    see_everything(&mut state);
    let player = state.player;
    let technique = thing("brace")
        .with(Technique {
            reach: 0,
            riders: vec![Rider::Effect(state.blueprints.id("Braced").unwrap())],
            ..lunge(0, Vec::new())
        })
        .attached_to(player)
        .make(&mut state);
    let at_self = at(&state, player);
    perform(&mut state, technique, at_self);
    assert!(!crate::effect::braces(&state.world, player, state.now).is_empty());
}

#[test]
fn a_shove_drives_the_target_straight_back() {
    let (mut state, technique) = rider(vec![Rider::Shove { tiles: 2 }]);
    let goblin = tough_goblin(&mut state, (2, 2));
    perform(&mut state, technique, (2, 2));
    assert_eq!(at(&state, goblin), (4, 4));
    assert!(
        state
            .log
            .recent(10)
            .any(|line| line == "The goblin is shoved back.")
    );
}

#[test]
fn a_shove_stops_at_what_is_in_the_way() {
    let (mut state, technique) = rider(vec![Rider::Shove { tiles: 3 }]);
    let goblin = tough_goblin(&mut state, (2, 1));
    thing("rubble")
        .at(4, 1)
        .with(crate::entity::BlocksMovement)
        .make(&mut state);
    perform(&mut state, technique, (2, 1));
    assert_eq!(at(&state, goblin), (3, 1));

    let (mut state, technique) = rider(vec![Rider::Shove { tiles: 3 }]);
    let goblin = tough_goblin(&mut state, (2, 1));
    tough_goblin(&mut state, (3, 1));
    perform(&mut state, technique, (2, 1));
    assert_eq!(at(&state, goblin), (2, 1));
    assert_eq!(last_log(&state), "The goblin holds firm.");
}

#[test]
fn a_blow_that_kills_shoves_no_one() {
    let (mut state, technique) = rider(vec![Rider::Shove { tiles: 2 }]);
    let goblin = thing("goblin")
        .at(2, 1)
        .health(1)
        .hostile()
        .make(&mut state);
    perform(&mut state, technique, (2, 1));
    let gone =
        !state.world.contains(goblin) || state.world.satisfies::<&crate::entity::Dead>(goblin);
    assert!(gone);
    assert!(!state.log.recent(10).any(|line| line.contains("shoved")));
}

#[test]
fn an_effect_rider_applies_its_effect_on_a_hit() {
    let bleeding = bare_state().blueprints.id("Bleeding").unwrap();
    let (mut state, technique) = rider(vec![Rider::Effect(bleeding)]);
    let goblin = tough_goblin(&mut state, (2, 1));
    perform(&mut state, technique, (2, 1));
    let effects = holding::attached(&state.world, goblin);
    assert!(
        effects
            .iter()
            .any(|&effect| state.world.satisfies::<&crate::entity::Bleeding>(effect))
    );
}

#[test]
fn a_trip_leaves_the_target_reeling_until_its_time_runs_out() {
    let data = crate::testkit::data();
    let blueprints = crate::blueprint::Blueprints::load(&data).unwrap();
    let mut state = crate::state::tests::bare_state_with(blueprints);
    see_everything(&mut state);
    let player = state.player;
    let trip = known(&state.world, player)
        .into_iter()
        .find(|&t| name(&state.world, t) == "trip")
        .unwrap();
    let goblin = tough_goblin(&mut state, (2, 1));
    let odds = |state: &GameState| {
        let strike = combat::strike(&state.world, state.blueprints.skills(), player).unwrap();
        combat::odds(state, &strike, player, goblin)
    };
    let before = odds(&state);
    sure_hits(&mut state, player);
    perform(&mut state, trip, (2, 1));
    let _ = state.world.remove_one::<crate::testkit::SureHits>(player);
    assert!(
        state
            .log
            .recent(10)
            .any(|line| line == "The goblin starts reeling.")
    );
    let reeling = odds(&state);
    assert_eq!(
        reeling.hit_bp,
        combat::CERTAIN,
        "an opening is hit for sure"
    );
    assert_eq!(reeling.perfect_bp, 0);

    for _ in 0..3 {
        take_turn(&mut state, PlayerAction::Wait);
    }
    assert_eq!(odds(&state), before);
}

#[test]
fn a_technique_that_names_its_skills_is_levelled_and_trained_by_them() {
    let book = crate::skill::tests::book();
    let unarmed = book.id("Unarmed").unwrap();
    let (mut state, technique) = rider(Vec::new());
    let player = state.player;
    let _ = state.world.insert_one(player, Learner);
    let mut skills = crate::entity::Skills::default();
    skills.set(unarmed, skill::xp_for(8));
    let _ = state.world.insert_one(player, skills);
    let _ = state.world.get::<&mut Technique>(technique).map(|mut t| {
        t.uses = Some(vec![unarmed]);
    });
    goblin(&mut state, (2, 1));

    let (ready, _) = inspect(&state, player, technique).unwrap();
    assert_eq!(ready.strike.level, 8);
    perform(&mut state, technique, (2, 1));

    let pierce = pierce(&state);
    assert_eq!(skill::xp(&state.world, player, pierce), 0);
    assert!(skill::xp(&state.world, player, unarmed) > skill::xp_for(8));
}

/// Gives the player a style whose skill is Dagger, at `level`, followed
/// or only known.
fn style(state: &mut GameState, level: u32, followed: bool) -> Entity {
    let player = state.player;
    let dagger = state.blueprints.skills().id("Dagger").unwrap();
    let mut skills = crate::entity::Skills::default();
    skills.set(dagger, skill::xp_for(level));
    let _ = state.world.insert_one(player, skills);
    let style = thing("knifework").with(crate::entity::Style {
        domains: vec![Domain::Martial],
        skill: dagger,
        follows: Vec::new(),
        wielding: Vec::new(),
        principles: Vec::new(),
        invents: Vec::new(),
        thrives: Vec::new(),
    });
    if followed {
        style.attached_to(player).make(state)
    } else {
        style.carried_by(player).make(state)
    }
}

fn with_bonus(state: &mut GameState, technique: Entity, from_level: u32) {
    let dagger = state.blueprints.skills().id("Dagger").unwrap();
    let bleeding = state.blueprints.id("Bleeding").unwrap();
    let _ = state.world.get::<&mut Technique>(technique).map(|mut t| {
        t.bonuses.push(StyleBonus {
            style: dagger,
            from_level,
            accuracy: 3,
            damage_pct: 100,
            recharge_pct: -40,
            stamina_pct: 0,
            riders: vec![Rider::Effect(bleeding)],
        });
    });
}

#[test]
fn a_style_bonus_applies_only_while_following_from_its_level() {
    let (mut state, technique) = lunger();
    let player = state.player;
    with_bonus(&mut state, technique, 3);
    let (plain, _) = inspect(&state, player, technique).unwrap();

    let known = style(&mut state, 5, false);
    assert_eq!(
        inspect(&state, player, technique).unwrap().0.recharge,
        plain.recharge
    );

    let _ = state.world.despawn(known);
    style(&mut state, 2, true);
    assert_eq!(
        inspect(&state, player, technique).unwrap().0.recharge,
        plain.recharge
    );

    let (mut state, technique) = lunger();
    with_bonus(&mut state, technique, 3);
    style(&mut state, 3, true);
    let (styled, _) = inspect(&state, player, technique).unwrap();
    assert_eq!(styled.recharge, 300);
    assert_eq!(styled.strike.accuracy, plain.strike.accuracy + 3);
    assert_eq!((styled.mods.damage_pct, styled.riders.len()), (100, 1));
    assert_eq!(techniques(&state)[0].styled, ["Dagger"]);
}

#[test]
fn the_preview_shows_a_style_bonus_as_the_blow_lands_it() {
    let (mut state, technique) = lunger();
    let player = state.player;
    with_bonus(&mut state, technique, 0);
    // Only the numbers: a bleeding rider would tick into the damage.
    let _ = state.world.get::<&mut Technique>(technique).map(|mut t| {
        t.bonuses[0].riders.clear();
    });
    style(&mut state, 1, true);
    sure_hits(&mut state, player);
    let goblin = tough_goblin(&mut state, (3, 1));
    let shot = crate::aim::Shot::Technique(ItemRef::of(&state.world, technique).unwrap());
    let aim = crate::aim::aim(&state, shot, (3, 1)).unwrap();

    perform(&mut state, technique, (3, 1));

    let dealt = 100 - health(&state, goblin);
    assert!((aim.hit.damage.0..=aim.hit.damage.1).contains(&dealt));
    assert_eq!(aim.hit.damage, (4, 4));
}

#[test]
fn a_technique_of_a_style_is_refused_once_the_style_is_set_aside() {
    let (mut state, technique) = lunger();
    let dagger = state.blueprints.skills().id("Dagger").unwrap();
    let _ = state.world.get::<&mut Technique>(technique).map(|mut t| {
        t.requires.push(Need::Following(dagger));
    });
    goblin(&mut state, (3, 1));
    refused(
        &mut state,
        technique,
        (3, 1),
        "Your lunge needs you to follow Dagger.",
    );
    style(&mut state, 0, true);
    perform(&mut state, technique, (3, 1));
    assert_eq!(at(&state, state.player), (2, 1));
}

/// The three steps of a form for `holder`: the opener recharges 500
/// ticks, steps 2 and 3 only follow the one before.
fn steps_for(state: &mut GameState, holder: Entity) -> [Entity; 3] {
    [1, 2, 3].map(|step| {
        let requires = if step == 1 {
            Vec::new()
        } else {
            vec![Need::Continuing]
        };
        thing(&format!("step {step}"))
            .with(Technique {
                reach: 1,
                recharge: if step == 1 { 500 } else { 0 },
                combo: Some(Combo {
                    group: "form".to_string(),
                    step,
                    accuracy: 1,
                    damage_pct: 0,
                    riders: Vec::new(),
                    xp_pct: 50,
                }),
                ..lunge(0, requires)
            })
            .attached_to(holder)
            .make(state)
    })
}

/// The player, holding a blade, knowing the three steps of a form.
fn form() -> (GameState, [Entity; 3]) {
    let mut state = bare_state();
    see_everything(&mut state);
    let player = state.player;
    sure_hits(&mut state, player);
    wield(&mut state, &[DamageTypeId::PIERCING]);
    let steps = steps_for(&mut state, player);
    (state, steps)
}

/// Ticks left on `technique`'s recharge.
fn left(state: &GameState, technique: Entity) -> u64 {
    state
        .world
        .get::<&Recharging>(technique)
        .map_or(0, |recharging| recharging.0.end().since(state.now))
}

#[test]
fn the_next_step_of_a_form_is_boosted_only_right_after_the_one_before() {
    let (mut state, [first, second, third]) = form();
    let player = state.player;
    tough_goblin(&mut state, (2, 1));
    refused(
        &mut state,
        second,
        (2, 1),
        "Your step 2 only follows the step before it.",
    );
    let plain = inspect(&state, player, first).unwrap().0.strike.accuracy;

    perform(&mut state, first, (2, 1));
    let (ready, _) = inspect(&state, player, second).unwrap();
    assert_eq!(ready.strike.accuracy, plain + 1);
    assert_eq!(ready.mods.xp_pct, 50);
    refused(
        &mut state,
        third,
        (2, 1),
        "Your step 3 only follows the step before it.",
    );

    perform(&mut state, second, (2, 1));
    assert_eq!(inspect(&state, player, third).unwrap().0.mods.xp_pct, 100);
    perform(&mut state, third, (2, 1));
    // The last step ends the chain.
    assert!(state.world.get::<&Performed>(player).is_err());
}

#[test]
fn another_action_between_steps_ends_the_chain() {
    let (mut state, [first, second, _]) = form();
    tough_goblin(&mut state, (2, 1));
    perform(&mut state, first, (2, 1));
    take_turn(&mut state, PlayerAction::Wait);
    refused(
        &mut state,
        second,
        (2, 1),
        "Your step 2 only follows the step before it.",
    );
}

#[test]
fn a_whole_chain_leaves_the_openers_full_recharge() {
    let (mut state, [first, second, third]) = form();
    tough_goblin(&mut state, (2, 1));
    perform(&mut state, first, (2, 1));
    assert_eq!(left(&state, first), 0, "no recharge while the chain goes");
    perform(&mut state, second, (2, 1));
    let before = state.now;
    perform(&mut state, third, (2, 1));
    assert_eq!(left(&state, first), 500 - state.now.since(before));
    assert_eq!(left(&state, second), 0);
    assert_eq!(left(&state, third), 0);
}

#[test]
fn a_broken_chain_starts_the_openers_recharge_at_the_breaking_action() {
    let (mut state, [first, _, _]) = form();
    tough_goblin(&mut state, (2, 1));
    perform(&mut state, first, (2, 1));
    let before = state.now;
    take_turn(&mut state, PlayerAction::Wait);
    let spent = state.now.since(before);
    assert_eq!(left(&state, first), 500 - spent);
    assert!(state.world.get::<&Performed>(state.player).is_err());
}

#[test]
fn the_opener_is_not_ready_while_its_chain_is_open() {
    let (mut state, [first, _, _]) = form();
    tough_goblin(&mut state, (2, 1));
    perform(&mut state, first, (2, 1));
    refused(&mut state, first, (2, 1), "Your step 1 is not ready.");
    assert!(state.world.get::<&Performed>(state.player).is_ok());
}

#[test]
fn a_technique_without_a_combo_recharges_at_performing() {
    let (mut state, technique) = lunger();
    goblin(&mut state, (3, 1));
    perform(&mut state, technique, (3, 1));
    assert!(left(&state, technique) > 0);
}

#[test]
fn a_creatures_chain_ends_with_its_next_other_action() {
    let mut state = bare_state();
    see_everything(&mut state);
    let walker = thing("goblin")
        .at(9, 5)
        .health(10)
        .hostile()
        .speed(100)
        .make(&mut state);
    let [first, _, _] = steps_for(&mut state, walker);
    let _ = state.world.insert_one(
        walker,
        Performed {
            group: "form".to_string(),
            step: 1,
            chain: 1,
        },
    );
    take_turn(&mut state, PlayerAction::Wait);
    assert!(state.world.get::<&Performed>(walker).is_err());
    assert!(left(&state, first) > 0);
}

#[test]
fn a_form_is_one_row_that_walks_its_steps() {
    let (mut state, [first, second, _]) = form();
    let names = |state: &GameState| {
        techniques(state)
            .into_iter()
            .map(|view| (view.name, view.step))
            .collect::<Vec<_>>()
    };
    tough_goblin(&mut state, (2, 1));
    assert_eq!(names(&state), [("step 1".to_string(), Some((1, 3)))]);
    perform(&mut state, first, (2, 1));
    assert_eq!(names(&state), [("step 2".to_string(), Some((2, 3)))]);
    // The row's recharge is the opener's, whichever step it shows.
    assert_eq!(
        techniques(&state)[0].recharge,
        500_u64.div_ceil(TICKS_PER_TURN)
    );
    perform(&mut state, second, (2, 1));
    assert_eq!(names(&state)[0].0, "step 3");
    take_turn(&mut state, PlayerAction::Wait);
    assert_eq!(names(&state)[0].0, "step 1");
    assert!(techniques(&state)[0].recharging > 0);
}

#[test]
fn the_same_inputs_run_a_form_the_same_way() {
    let run = || {
        let (mut state, steps) = form();
        let player = state.player;
        let _ = state.world.remove_one::<crate::testkit::SureHits>(player);
        let goblin = tough_goblin(&mut state, (2, 1));
        for step in steps {
            perform(&mut state, step, (2, 1));
        }
        (health(&state, goblin), state.rngs.combat.clone())
    };
    assert_eq!(run(), run());
}

/// A hostile at `at` that knows `technique` (with `area` if given),
/// wields a thrusting blade and performs techniques.
fn fighter(
    state: &mut GameState,
    at: (i32, i32),
    technique: Technique,
    area: Option<Area>,
) -> (Entity, Entity) {
    let fighter = thing("duelist")
        .at(at.0, at.1)
        .health(10)
        .hostile()
        .with(crate::entity::TechniqueAi)
        .with(test_body())
        .make(state);
    thing("blade")
        .item()
        .with(Weapon {
            min: 2,
            max: 2,
            stat: Stat::Agility,
            types: DamageTypes::of(&[DamageTypeId::PIERCING]),
        })
        .equipped_on(fighter, 2)
        .make(state);
    let mut known = thing("lunge").with(technique).with(Dash {
        tiles: 1,
        away: false,
    });
    if let Some(area) = area {
        known = known.with(area);
    }
    let known = known.attached_to(fighter).make(state);
    (fighter, known)
}

fn test_body() -> crate::entity::Body {
    let crate::blueprint::ComponentDef::Body(body) = crate::state::tests::test_body() else {
        unreachable!("test_body is a body");
    };
    body
}

/// A performer with a technique that spends `spends`, if any.
fn spender(spends: Option<u32>) -> (GameState, Entity) {
    let (mut state, technique) = rider(Vec::new());
    if let Some(percent) = spends {
        state
            .world
            .insert_one(technique, crate::entity::Spends(percent))
            .unwrap();
    }
    (state, technique)
}

/// What one performance at a goblin deals, and whether it is still open.
fn spend_on(state: &mut GameState, technique: Entity, open: bool) -> (i32, bool) {
    let goblin = tough_goblin(state, (2, 1));
    if open {
        crate::testkit::open(state, goblin);
    }
    perform(state, technique, (2, 1));
    let left = !crate::effect::openings(&state.world, goblin, state.now).is_empty();
    (100 - health(state, goblin), left)
}

#[test]
fn a_spending_technique_hits_harder_into_an_opening_and_ends_it() {
    let (mut state, technique) = spender(Some(100));
    let (plain, _) = spend_on(&mut state, technique, false);
    let (mut state, technique) = spender(Some(100));
    let (spent, left) = spend_on(&mut state, technique, true);
    assert_eq!(spent, plain * 2);
    assert!(!left, "a hit ends the opening");
}

#[test]
fn a_technique_with_no_spends_pays_the_openings_own_bonus_and_ends_it() {
    let (mut state, technique) = spender(None);
    let (plain, _) = spend_on(&mut state, technique, false);
    let (mut state, technique) = spender(None);
    let (struck, left) = spend_on(&mut state, technique, true);
    let pct = i32::try_from(crate::testkit::OPEN_PCT).unwrap();
    assert_eq!(struck, plain * (100 + pct) / 100);
    assert!(!left, "every attack spends");
}

#[test]
fn a_spends_smaller_than_the_openings_own_bonus_pays_the_bonus() {
    let (mut state, technique) = spender(None);
    let (plain, _) = spend_on(&mut state, technique, false);
    let (mut state, technique) = spender(Some(1));
    let (struck, _) = spend_on(&mut state, technique, true);
    let pct = i32::try_from(crate::testkit::OPEN_PCT).unwrap();
    assert_eq!(struck, plain * (100 + pct) / 100, "the larger of the two");
}

#[test]
fn a_weapons_spend_is_for_a_bump_not_for_a_technique() {
    let (mut state, technique) = spender(None);
    let blade = state
        .world
        .query::<(Entity, &Weapon)>()
        .iter()
        .map(|(blade, _)| blade)
        .next()
        .unwrap();
    state
        .world
        .insert_one(blade, crate::entity::Spends(100))
        .unwrap();
    let (plain, _) = {
        let (mut closed, technique) = spender(None);
        spend_on(&mut closed, technique, false)
    };
    let (struck, _) = spend_on(&mut state, technique, true);
    let pct = i32::try_from(crate::testkit::OPEN_PCT).unwrap();
    assert_eq!(
        struck,
        plain * (100 + pct) / 100,
        "no weapon bonus on a technique's blow, only the opening's"
    );
}

#[test]
fn the_aim_names_the_opening_a_technique_would_spend() {
    let (mut state, technique) = spender(Some(100));
    let goblin = tough_goblin(&mut state, (2, 1));
    let shot = crate::aim::Shot::Technique(ItemRef::of(&state.world, technique).unwrap());
    assert_eq!(
        crate::aim::aim(&state, shot, (2, 1))
            .unwrap()
            .target
            .and_then(|target| target.opening),
        Some(crate::aim::Opening::Shut)
    );
    crate::testkit::open(&mut state, goblin);
    let Some(crate::aim::Opening::Open { pays, pct }) = crate::aim::aim(&state, shot, (2, 1))
        .unwrap()
        .target
        .and_then(|target| target.opening)
    else {
        panic!("the goblin is open");
    };
    assert_eq!(pct, 100);
    assert_eq!(pays, vec![name(&state.world, technique)]);
}

#[test]
fn a_hostile_spends_its_spender_first_into_an_opening() {
    let mut state = bare_state();
    see_everything(&mut state);
    let (duelist, first) = fighter(&mut state, (3, 1), lunge(0, Vec::new()), None);
    let spender = thing("heavy lunge")
        .with(lunge(0, Vec::new()))
        .with(Dash {
            tiles: 1,
            away: false,
        })
        .with(crate::entity::Spends(100))
        .attached_to(duelist)
        .make(&mut state);
    assert!(matches!(
        crate::ai::decide(&state, duelist),
        Command::Perform(Perform { technique, .. }, _) if technique == first
    ));
    let player = state.player;
    crate::testkit::open(&mut state, player);
    assert!(matches!(
        crate::ai::decide(&state, duelist),
        Command::Perform(Perform { technique, .. }, _) if technique == spender
    ));
}

#[test]
fn a_creature_lunges_from_two_tiles_and_bumps_while_it_recharges() {
    let mut state = bare_state();
    see_everything(&mut state);
    let (duelist, known) = fighter(&mut state, (3, 1), lunge(0, Vec::new()), None);
    assert!(matches!(
        crate::ai::decide(&state, duelist),
        Command::Perform(Perform { technique, at: (1, 1), .. }, _) if technique == known
    ));
    spell::recharge(&mut state, known, 500);
    assert!(matches!(
        crate::ai::decide(&state, duelist),
        Command::Move(..)
    ));
}

#[test]
fn a_creature_never_sweeps_its_own_side() {
    let mut state = bare_state();
    see_everything(&mut state);
    let all = Area {
        shape: Shape::Nova { radius: 1 },
        hits: crate::entity::Hits::All,
        falloff: 0,
    };
    let (duelist, _) = fighter(&mut state, (2, 1), lunge(0, Vec::new()), Some(all));
    thing("goblin")
        .at(3, 1)
        .health(5)
        .hostile()
        .make(&mut state);
    assert!(matches!(
        crate::ai::decide(&state, duelist),
        Command::Move(..)
    ));
}

/// A bare room with the real content: the real player, who learns.
fn real() -> GameState {
    let data = crate::testkit::data();
    let blueprints = crate::blueprint::Blueprints::load(&data).unwrap();
    let mut state = crate::state::tests::bare_state_with(blueprints);
    see_everything(&mut state);
    state
}

fn treatise(state: &mut GameState) -> ItemRef {
    let player = state.player;
    let id = state.blueprints.id("LungeTreatise").unwrap();
    let treatise = state
        .spawn(crate::spawn::Spawn::id(id).carried_by(player))
        .unwrap();
    ItemRef::of(&state.world, treatise).unwrap()
}

#[test]
fn a_manual_teaches_its_technique_once() {
    let mut state = real();
    let player = state.player;
    assert!(!knows(&state.world, player, "lunge"));
    let first = treatise(&mut state);
    take_turn(&mut state, PlayerAction::Study(first));
    assert!(knows(&state.world, player, "lunge"));
    assert_eq!(last_log(&state), "You learn the lunge.");

    let second = treatise(&mut state);
    take_turn(&mut state, PlayerAction::Study(second));
    assert_eq!(
        last_log(&state),
        "You have nothing more to learn from the treatise on the lunge."
    );
    assert_eq!(
        known(&state.world, player)
            .into_iter()
            .filter(|&t| name(&state.world, t) == "lunge")
            .count(),
        1
    );
}

#[test]
fn inspiration_can_bring_a_technique() {
    let mut state = real();
    let player = state.player;
    let book = state.blueprints.skills();
    let mut skills = crate::entity::Skills::default();
    for skill in ["Melee", "Slash"] {
        skills.set(book.id(skill).unwrap(), skill::xp_for(3));
    }
    let _ = state.world.insert_one(player, skills);
    crate::discovery::inspire(&mut state, player);
    assert!(knows(&state.world, player, "cleave"));
    assert!(
        state
            .log
            .recent(5)
            .any(|line| line == "Inspiration. You discover the cleave.")
    );
}

#[test]
fn mastery_adds_damage_per_level_of_the_blow() {
    let (mut state, _) = lunger();
    let player = state.player;
    let form = learn(
        &mut state,
        lunge(0, Vec::new()),
        Blow {
            damage_pct: -30,
            mastery: 8,
            ..Blow::default()
        },
    );
    let pct = |state: &GameState| {
        let (ready, _) = inspect(state, player, form).unwrap();
        (ready.strike.level, ready.mods.damage_pct)
    };
    let (level, at_first) = pct(&state);
    assert_eq!(at_first, -30 + 8 * i32::try_from(level).unwrap());
    let mut skills = crate::entity::Skills::default();
    for skill in combat::blow_strike(
        &state.world,
        state.blueprints.skills(),
        player,
        &BlowMods::default(),
    )
    .unwrap()
    .1
    {
        skills.set(skill, skill::xp_for(level + 5));
    }
    let _ = state.world.insert_one(player, skills);
    let (higher, later) = pct(&state);
    assert_eq!(higher, level + 5);
    assert_eq!(later - at_first, 40, "8% for each of 5 levels");
}

/// The real player (a short bow in hand) knowing the push kick.
fn kicker() -> (GameState, Entity) {
    let mut state = real();
    let player = state.player;
    let id = state.blueprints.id("PushKick").unwrap();
    let kick = state
        .spawn(crate::spawn::Spawn::id(id).attached_to(player))
        .unwrap();
    (state, kick)
}

#[test]
fn a_kick_strikes_with_the_leg_whatever_is_in_hand() {
    let (mut state, kick) = kicker();
    let player = state.player;
    let book = state.blueprints.skills().clone();
    let bump = combat::strike(&state.world, &book, player).unwrap();
    assert!(bump.weapon.is_some(), "a bump hits with the bow");
    let (ready, blocked) = inspect(&state, player, kick).unwrap();
    assert_eq!(blocked, None);
    assert_eq!(ready.strike.weapon, None);
    let own = *state.world.get::<&crate::entity::Melee>(player).unwrap();
    assert_eq!(
        (ready.strike.min, ready.strike.max),
        (own.min, own.max),
        "the player's own"
    );

    let goblin = thing("goblin")
        .at(2, 1)
        .health(1000)
        .hostile()
        .make(&mut state);
    crate::testkit::sure_hits(&mut state, player);
    perform(&mut state, kick, (2, 1));
    assert_eq!(at(&state, goblin), (3, 1), "kicked back a step");
    let xp = |name| skill::xp(&state.world, player, book.id(name).unwrap());
    assert!(xp("Unarmed") > 0);
    assert_eq!((xp("Bow"), xp("Short bow")), (0, 0), "the bow did nothing");
}

#[test]
fn a_kick_needs_feet() {
    let (mut state, kick) = kicker();
    let player = state.player;
    goblin(&mut state, (2, 1));
    let _ = state
        .world
        .insert_one(player, crate::entity::Body(Vec::new()));
    refused(&mut state, kick, (2, 1), "Your push kick needs feet.");
}

/// The real player (short bow, stocked quiver) at (5, 5) knowing the
/// parting shot, with a sturdy goblin at `goblin`.
fn parting(goblin: (i32, i32)) -> (GameState, Entity, Entity) {
    let mut state = real();
    let player = state.player;
    let _ = state.world.insert_one(player, Position { x: 5, y: 5 });
    let id = state.blueprints.id("PartingShot").unwrap();
    let shot = state
        .spawn(crate::spawn::Spawn::id(id).attached_to(player))
        .unwrap();
    let target = thing("goblin")
        .at(goblin.0, goblin.1)
        .health(1000)
        .hostile()
        .make(&mut state);
    see_everything(&mut state);
    (state, shot, target)
}

fn arrows_held(state: &GameState) -> usize {
    state
        .world
        .query::<(&crate::entity::Ammo, Option<&Position>)>()
        .iter()
        .filter(|(_, position)| position.is_none())
        .count()
}

#[test]
fn a_parting_shot_steps_back_and_shoots_without_point_blank() {
    let (mut state, shot, goblin) = parting((6, 5));
    let player = state.player;
    let technique = ItemRef::of(&state.world, shot).unwrap();
    let aim = crate::aim::aim(&state, crate::aim::Shot::Technique(technique), (6, 5)).unwrap();
    assert_eq!(aim.problem, None);
    assert!(!aim.hit.point_blank, "it shoots from a step back");
    let plain = crate::aim::aim(&state, crate::aim::Shot::Fire, (6, 5)).unwrap();
    assert!(plain.hit.point_blank);
    assert!(aim.hit.chances.unwrap().hit_bp > plain.hit.chances.unwrap().hit_bp);

    let before = arrows_held(&state);
    crate::testkit::sure_hits(&mut state, player);
    perform(&mut state, shot, (6, 5));
    assert_eq!(at(&state, player), (4, 5));
    assert_eq!(arrows_held(&state), before - 1);
    assert!(health(&state, goblin) < 1000);
    let book = state.blueprints.skills();
    let xp = |name| skill::xp(&state.world, player, book.id(name).unwrap());
    assert!(xp("Archery") > 0 && xp("Bow") > 0, "it trains as a shot");
    assert_eq!(xp("Unarmed"), 0);
}

#[test]
fn a_parting_shot_needs_room_behind_arrows_and_reach() {
    let (mut state, shot, _) = parting((6, 5));
    thing("crate")
        .at(4, 5)
        .with(crate::entity::BlocksMovement)
        .make(&mut state);
    let refuse = |state: &mut GameState, at, why: &str| {
        let now = state.now;
        perform(state, shot, at);
        assert_eq!(last_log(state), why);
        assert_eq!(state.now, now);
    };
    refuse(&mut state, (6, 5), "There is no room behind you.");

    let (mut state, shot, _) = parting((12, 5));
    let refuse = |state: &mut GameState, at, why: &str| {
        let now = state.now;
        perform(state, shot, at);
        assert_eq!(last_log(state), why);
        assert_eq!(state.now, now);
    };
    refuse(&mut state, (12, 5), "That is out of reach.");

    let (mut state, shot, _) = parting((8, 5));
    // The quiver goes, and its arrows with it.
    let player = state.player;
    for (item, _) in crate::equipment::equipped(&state.world, player) {
        if state.world.satisfies::<&crate::entity::Quiver>(item) {
            holding::take_off(&mut state.world, player, item);
            crate::command::despawn_with_holdings(&mut state, item);
        }
    }
    let now = state.now;
    perform(&mut state, shot, (8, 5));
    assert_eq!(last_log(&state), "You have no arrows.");
    assert_eq!(state.now, now);
}

#[test]
fn learned_techniques_survive_a_save() {
    let mut state = real();
    let first = treatise(&mut state);
    take_turn(&mut state, PlayerAction::Study(first));
    let text = crate::save::to_ron(&state).unwrap();
    let loaded = crate::save::from_ron(&text, real().blueprints).unwrap();
    assert!(knows(&loaded.world, loaded.player, "lunge"));
    assert!(knows(&loaded.world, loaded.player, "trip"));
}

/// The real player following Fencing at `level`, and a goblin to have
/// fought.
fn fencer(level: u32) -> (GameState, Entity, Entity) {
    let mut state = real();
    let player = state.player;
    let id = state.blueprints.id("Fencing").unwrap();
    let fencing = state
        .spawn(crate::spawn::Spawn::id(id).attached_to(player))
        .unwrap();
    let skill = state.blueprints.skills().id("Fencing").unwrap();
    let mut skills = crate::entity::Skills::default();
    skills.set(skill, skill::xp_for(level));
    let _ = state.world.insert_one(player, skills);
    let goblin = tough_goblin(&mut state, (5, 5));
    (state, fencing, goblin)
}

#[test]
fn a_followed_style_invents_at_its_level_after_a_use_with_stakes() {
    let (mut state, fencing, goblin) = fencer(3);
    let player = state.player;
    let melee = state.blueprints.skills().id("Melee").unwrap();
    assert!(!knows(&state.world, player, "lunge"));

    skill::train(&mut state, player, &[melee], goblin, skill::BASE_XP);
    assert!(knows(&state.world, player, "lunge"));
    assert!(
        state
            .log
            .recent(10)
            .any(|line| line == "Fencing teaches you something new: the lunge.")
    );

    skill::train(&mut state, player, &[melee], goblin, skill::BASE_XP);
    let lunges = known(&state.world, player)
        .into_iter()
        .filter(|&t| name(&state.world, t) == "lunge")
        .count();
    assert_eq!(lunges, 1);

    // Set aside, the style keeps what it invented.
    state.run(Command::from(crate::verbs::FollowStyle {
        actor: player,
        style: fencing,
    }));
    assert!(crate::style::followed(&state.world, player).is_empty());
    assert!(knows(&state.world, player, "lunge"));
}

#[test]
fn a_stakeless_gain_never_invents() {
    let (mut state, _, _) = fencer(2);
    let player = state.player;
    let fencing = state.blueprints.skills().id("Fencing").unwrap();
    skill::gain(&mut state, player, &[(fencing, skill::xp_for(5))]);
    assert!(skill::level(skill::xp(&state.world, player, fencing)) >= 3);
    assert!(!knows(&state.world, player, "lunge"));
}

#[test]
fn a_style_close_to_inventing_shows_in_the_journal() {
    let (state, _, _) = fencer(1);
    let idea = crate::discovery::IdeaView {
        name: "lunge".to_string(),
        met: vec![("Fencing".to_string(), 1)],
        unmet: 1,
        missing: Vec::new(),
        phase: None,
        thought: state
            .blueprints
            .id("Lunge")
            .and_then(|lunge| state.blueprints.thoughts().of_invention(lunge))
            .map(str::to_string),
    };
    assert!(idea.thought.is_some());
    assert!(crate::discovery::ideas(&state).contains(&idea));
    let (state, _, _) = fencer(0);
    assert!(
        !crate::discovery::ideas(&state)
            .iter()
            .any(|idea| idea.name == "lunge")
    );
}

/// The real player following bow dancing at `level`, a goblin beside.
fn bow_dancer(level: u32) -> (GameState, Entity) {
    let mut state = real();
    let player = state.player;
    let id = state.blueprints.id("BowDancing").unwrap();
    let style = state
        .spawn(crate::spawn::Spawn::id(id).carried_by(player))
        .unwrap();
    crate::style::follow(&mut state, player, style);
    let skill = state.blueprints.skills().id("Bow dancing").unwrap();
    let mut skills = state
        .world
        .get::<&crate::entity::Skills>(player)
        .map(|skills| (*skills).clone())
        .unwrap_or_default();
    skills.set(skill, skill::xp_for(level));
    let _ = state.world.insert_one(player, skills);
    let goblin = thing("goblin")
        .at(2, 1)
        .health(1000)
        .hostile()
        .make(&mut state);
    (state, goblin)
}

fn named(state: &GameState, name: &str) -> SkillId {
    state.blueprints.skills().id(name).unwrap()
}

#[test]
fn a_kick_follows_bow_dancing_with_a_short_bow_in_hand_only() {
    let (mut state, _) = bow_dancer(1);
    let player = state.player;
    let book = state.blueprints.skills().clone();
    let kick = [named(&state, "Melee"), named(&state, "Unarmed")];
    let dancing = named(&state, "Bow dancing");
    let follows = |state: &GameState, used: &[SkillId]| {
        crate::style::following(&state.world, &book, player, used)
    };
    assert_eq!(follows(&state, &kick), [dancing]);
    let spell = [named(&state, "Magic"), named(&state, "Arcane")];
    assert!(follows(&state, &spell).is_empty(), "a spell is not martial");

    for (item, _) in crate::equipment::equipped(&state.world, player) {
        holding::take_off(&mut state.world, player, item);
    }
    let sabre = state
        .spawn(crate::spawn::Spawn::blueprint("Sabre").carried_by(player))
        .unwrap();
    crate::equipment::equip(&mut state, player, sabre, None);
    assert!(
        follows(&state, &kick).is_empty(),
        "not with a sabre in hand"
    );
}

#[test]
fn bow_dancing_steadies_a_shot_up_close_from_its_level_3() {
    let pressed = |level| {
        let (state, _) = bow_dancer(level);
        ranged::ready_fire(&state, state.player)
            .unwrap()
            .strike
            .point_blank
    };
    assert!(pressed(1), "a goblin at its elbow");
    assert!(pressed(2), "a goblin at its elbow");
    // From level 3 the style steadies it: the shot is as sure as with room.
    assert!(!pressed(3));
}

#[test]
fn bow_dancing_invents_the_push_kick_at_2_once() {
    let (mut state, goblin) = bow_dancer(1);
    let player = state.player;
    let dancing = named(&state, "Bow dancing");
    let mut skills = state
        .world
        .get::<&crate::entity::Skills>(player)
        .map(|skills| (*skills).clone())
        .unwrap();
    skills.set(dancing, skill::xp_for(2) - 1);
    let _ = state.world.insert_one(player, skills);
    assert!(!knows(&state.world, player, "push kick"));
    sure_hits(&mut state, player);
    let bash = [named(&state, "Melee"), named(&state, "Bow")];
    skill::train(&mut state, player, &bash, goblin, 10);
    assert!(knows(&state.world, player, "push kick"));
    skill::train(&mut state, player, &bash, goblin, 10);
    let kicks = known(&state.world, player)
        .into_iter()
        .filter(|&t| name(&state.world, t) == "push kick")
        .count();
    assert_eq!(kicks, 1);
}

#[test]
fn a_bow_dancer_gathers_arrows_within_a_tile_with_any_action() {
    let gathered = |level| {
        let (mut state, _) = bow_dancer(level);
        let arrow = |state: &mut GameState, x, y| {
            let id = state.blueprints.id("Arrow").unwrap();
            state.spawn(crate::spawn::Spawn::id(id).at(x, y)).unwrap()
        };
        // The player stands at (1, 1); the goblin at (2, 1).
        let near = [arrow(&mut state, 1, 2), arrow(&mut state, 2, 2)];
        let far = arrow(&mut state, 3, 3);
        let before = arrows_held(&state);
        take_turn(&mut state, PlayerAction::Wait);
        let on_floor = |e| state.world.satisfies::<&Position>(e);
        assert!(on_floor(far), "two tiles off is out of reach");
        let said = state
            .log
            .recent(5)
            .any(|line| line == "You gather 2 arrows.");
        (
            arrows_held(&state) - before,
            near.iter().all(|&e| !on_floor(e)),
            said,
        )
    };
    let (count, taken, said) = gathered(1);
    assert_eq!((count, taken), (2, true));
    assert!(said);
    assert_eq!(gathered(0).0, 0, "a fresh style gathers nothing");
}

#[test]
fn the_bow_dancers_techniques_stand_alone_and_say_what_the_style_does() {
    let (mut state, _) = bow_dancer(1);
    let id = state.blueprints.id("PushKick").unwrap();
    let player = state.player;
    state
        .spawn(crate::spawn::Spawn::id(id).attached_to(player))
        .unwrap();
    let views = techniques(&state);
    for name in ["push kick", "trip"] {
        let view = views.iter().find(|view| view.name == name).unwrap();
        assert_eq!(view.step, None, "{name} stands alone");
        let [change] = view.changes.as_slice() else {
            panic!("{name}: {:?}", view.changes)
        };
        assert_eq!(change.style, "Bow dancing");
        assert!(change.accuracy > 0 && change.recharge_pct < 0);
        assert!(view.styled == ["Bow dancing"]);
    }
}
