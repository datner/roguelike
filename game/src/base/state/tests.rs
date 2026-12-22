use crate::assembly::render::wash;
use crate::assembly::render::{INTENT_BG, TELEGRAPH_BG, render_ground, render_view};
use crate::base::spawn::Spawn;
use crate::blueprint::{Blueprint, ComponentDef, SummonDef};
use crate::cell::{Cell, Rgb};
use crate::combat::roll_melee;
use crate::command::Move;
use crate::entity::Position;
use crate::entity::{
    Appearance, Area, Armor, Attachments, Bleeding, BodyPart, DamageTypes, Duration, Equippable,
    Found, Health, Hits, Item, Light, Melee, Name, PartKind, School, Shape, Spell, SpellDamage,
};
use crate::input::{Dir, PlayerAction};
use crate::map::Tile;
use crate::map::tests::room;
use crate::testkit::{last_log, thing};
use rand::Rng;
use std::collections::BTreeMap;

use super::*;

#[test]
fn a_loaded_full_log_takes_new_lines_without_underflow() {
    let mut log = MessageLog::default();
    for i in 0..500 {
        log.push(format!("line {i}"));
    }
    // What a save holds: the messages alone, `pushed` back at 0.
    let text = ron::to_string(&log).unwrap();
    let mut loaded: MessageLog = ron::from_str(&text).unwrap();
    loaded.push("one more");
    assert_eq!(loaded.len(), 500);
    assert_eq!(loaded.pushed(), 501);
}

fn blueprint(components: Vec<ComponentDef>, equipment: &[&str]) -> Blueprint {
    Blueprint {
        inherits: None,
        components,
        equipment: Some(equipment.iter().map(|s| s.to_string()).collect()),
        spells: None,
        techniques: None,
        style: None,
    }
}

fn look(glyph: char) -> ComponentDef {
    ComponentDef::Appearance(Appearance {
        glyph,
        fg: Rgb(255, 255, 255),
        bg: Rgb(0, 0, 0),
        sprite: None,
    })
}

/// Head, body, two hands: enough anatomy for the test items.
pub(crate) fn test_body() -> ComponentDef {
    let part = |kind, name: &str| BodyPart {
        kind,
        name: name.to_string(),
    };
    ComponentDef::Body(crate::entity::Body(vec![
        part(PartKind::Head, "head"),
        part(PartKind::Body, "body"),
        part(PartKind::Hand, "right hand"),
        part(PartKind::Hand, "left hand"),
    ]))
}

/// Player: 20 HP, 2-4 melee. Goblin: 8 HP wearing 1-AV armor, hostile.
/// Both normal speed. Bleeding: 1 damage every 100 ticks for 500 ticks.
pub(crate) fn test_blueprints() -> Blueprints {
    let name = |n: &str| ComponentDef::Name(Name(n.to_string()));
    Blueprints::resolve_with(
        BTreeMap::from([
            (
                "Player".to_string(),
                blueprint(
                    vec![
                        name("player"),
                        ComponentDef::Player,
                        test_body(),
                        look('@'),
                        ComponentDef::BlocksMovement,
                        ComponentDef::Health(Health {
                            current: 20,
                            max: 20,
                        }),
                        ComponentDef::Melee(Melee { min: 2, max: 4 }),
                        ComponentDef::Speed(Speed(100)),
                    ],
                    &[],
                ),
            ),
            (
                "Bone".to_string(),
                blueprint(
                    vec![
                        name("bone"),
                        ComponentDef::Item,
                        ComponentDef::Material(crate::entity::Material(vec!["hard".into()])),
                        ComponentDef::Stock(crate::entity::Stock("chunk".into())),
                    ],
                    &[],
                ),
            ),
            (
                "Shiv".to_string(),
                blueprint(
                    vec![
                        name("shiv"),
                        ComponentDef::Item,
                        ComponentDef::Weapon(crate::entity::Weapon {
                            min: 1,
                            max: 2,
                            stat: crate::entity::Stat::Agility,
                            types: crate::entity::DamageTypes::single(
                                crate::entity::DamageTypeId::SLASHING,
                            ),
                        }),
                    ],
                    &[],
                ),
            ),
            (
                "Rubble".to_string(),
                blueprint(
                    vec![name("rubble"), look('%'), ComponentDef::BlocksMovement],
                    &[],
                ),
            ),
            (
                "Sconce".to_string(),
                blueprint(
                    vec![
                        name("sconce"),
                        look('!'),
                        ComponentDef::Light(crate::entity::Light {
                            radius: 4,
                            tint: Rgb(255, 160, 60),
                            tint_bp: 5_000,
                        }),
                    ],
                    &[],
                ),
            ),
            (
                "Fire".to_string(),
                blueprint(
                    vec![
                        name("fire"),
                        look('&'),
                        ComponentDef::BlocksMovement,
                        ComponentDef::Light(crate::entity::Light {
                            radius: 5,
                            tint: Rgb(255, 120, 40),
                            tint_bp: 5_000,
                        }),
                    ],
                    &[],
                ),
            ),
            (
                "Goblin".to_string(),
                blueprint(
                    vec![
                        name("goblin"),
                        test_body(),
                        look('g'),
                        ComponentDef::BlocksMovement,
                        ComponentDef::Health(Health { current: 8, max: 8 }),
                        ComponentDef::Melee(Melee { min: 1, max: 3 }),
                        ComponentDef::Speed(Speed(100)),
                        ComponentDef::Hostile,
                        ComponentDef::Sleeps(crate::entity::Sleeps {
                            hears: 4,
                            hit_bp: 2_000,
                        }),
                    ],
                    &["LeatherArmor"],
                ),
            ),
            (
                "Firebolt".to_string(),
                blueprint(
                    vec![
                        name("firebolt"),
                        ComponentDef::Spell(Spell {
                            school: School::Pyromancy,
                            range: 7,
                            power: 2,
                        }),
                        ComponentDef::SpellDamage(SpellDamage {
                            min: 3,
                            max: 6,
                            types: DamageTypes::default(),
                        }),
                    ],
                    &[],
                ),
            ),
            (
                "MagicMissile".to_string(),
                blueprint(
                    vec![
                        name("magic missile"),
                        ComponentDef::Spell(Spell {
                            school: School::Arcane,
                            range: 8,
                            power: 1,
                        }),
                        ComponentDef::SpellDamage(SpellDamage {
                            min: 2,
                            max: 4,
                            types: DamageTypes::default(),
                        }),
                    ],
                    &[],
                ),
            ),
            (
                "Fireball".to_string(),
                blueprint(
                    vec![
                        name("fireball"),
                        ComponentDef::Spell(Spell {
                            school: School::Pyromancy,
                            range: 6,
                            power: 4,
                        }),
                        ComponentDef::SpellDamage(SpellDamage {
                            min: 2,
                            max: 5,
                            types: DamageTypes::default(),
                        }),
                        ComponentDef::Area(Area {
                            shape: Shape::Burst { radius: 1 },
                            hits: Hits::All,
                            falloff: 0,
                        }),
                    ],
                    &[],
                ),
            ),
            (
                "ArcaneLance".to_string(),
                blueprint(
                    vec![
                        name("arcane lance"),
                        ComponentDef::Spell(Spell {
                            school: School::Arcane,
                            range: 8,
                            power: 2,
                        }),
                        ComponentDef::SpellDamage(SpellDamage {
                            min: 2,
                            max: 4,
                            types: DamageTypes::default(),
                        }),
                        ComponentDef::Area(Area {
                            shape: Shape::Beam,
                            hits: Hits::Enemies,
                            falloff: 0,
                        }),
                    ],
                    &[],
                ),
            ),
            (
                "SummonWolf".to_string(),
                blueprint(
                    vec![
                        name("summon wolf"),
                        ComponentDef::Spell(Spell {
                            school: School::Arcane,
                            range: 5,
                            power: 3,
                        }),
                        ComponentDef::Summon(SummonDef {
                            blueprint: "SpiritWolf".to_string(),
                            count: 1,
                            lifetime: 3000,
                        }),
                    ],
                    &[],
                ),
            ),
            (
                "SpiritWolf".to_string(),
                blueprint(
                    vec![
                        name("spirit wolf"),
                        ComponentDef::BlocksMovement,
                        ComponentDef::Health(Health { current: 8, max: 8 }),
                        ComponentDef::Melee(Melee { min: 2, max: 4 }),
                        ComponentDef::Speed(Speed(120)),
                    ],
                    &[],
                ),
            ),
            (
                "Binding".to_string(),
                blueprint(vec![ComponentDef::Binding], &[]),
            ),
            (
                "Rune".to_string(),
                blueprint(
                    vec![ComponentDef::Appearance(Appearance {
                        glyph: 'o',
                        fg: Rgb(255, 120, 40),
                        bg: Rgb(0, 0, 0),
                        sprite: None,
                    })],
                    &[],
                ),
            ),
            (
                "GoblinShaman".to_string(),
                blueprint(
                    vec![
                        name("goblin shaman"),
                        ComponentDef::BlocksMovement,
                        ComponentDef::Health(Health {
                            current: 10,
                            max: 10,
                        }),
                        ComponentDef::Melee(Melee { min: 1, max: 3 }),
                        ComponentDef::Speed(Speed(100)),
                        ComponentDef::Hostile,
                    ],
                    &[],
                ),
            ),
            (
                "Bleeding".to_string(),
                blueprint(
                    vec![
                        name("bleeding"),
                        ComponentDef::Bleeding(Bleeding {
                            damage: 1,
                            interval: 100,
                        }),
                        ComponentDef::Duration(Duration(500)),
                    ],
                    &[],
                ),
            ),
            (
                "LeatherArmor".to_string(),
                blueprint(
                    vec![
                        name("leather armor"),
                        look('['),
                        ComponentDef::Item,
                        ComponentDef::Equippable(Equippable {
                            part: PartKind::Body,
                        }),
                        ComponentDef::Armor(Armor::uniform(1)),
                    ],
                    &[],
                ),
            ),
        ]),
        crate::skill::tests::book(),
    )
    .and_then(|blueprints| {
        crate::base::dungeon::with_dungeons(
            crate::base::phase::with_phases(blueprints, crate::phase::tests::test_phases())?,
            BTreeMap::from([("Test".to_string(), crate::dungeon::tests::test_dungeon())]),
        )
    })
    .expect("test blueprints resolve")
}

/// The hand-built `room` with the player at (1, 1) and nothing else, so
/// tests control every other entity and generator tuning can't move
/// walls under them.
pub(crate) fn bare_state() -> GameState {
    bare_state_seeded(1)
}

/// `bare_state` with other content, such as the real `data/`.
pub(crate) fn bare_state_with(blueprints: Blueprints) -> GameState {
    crate::start::with_map(
        1,
        Rngs::new(1, 1),
        room(),
        Position { x: 1, y: 1 },
        blueprints,
        None,
    )
    .unwrap()
}

/// `bare_state` with `seed`'s RNG streams.
pub(crate) fn bare_state_seeded(seed: u64) -> GameState {
    let rngs = Rngs::new(seed, seed);
    crate::start::with_map(
        seed,
        rngs,
        room(),
        Position { x: 1, y: 1 },
        test_blueprints(),
        None,
    )
    .unwrap()
}

pub(crate) fn player_position(state: &GameState) -> Position {
    *state.part::<Position>(state.player).unwrap()
}

fn goblins(state: &GameState) -> Vec<(Position, Vec<Entity>)> {
    state
        .world
        .query::<(&Name, &Position, &Attachments)>()
        .iter()
        .filter(|(name, _, _)| name.0 == "goblin")
        .map(|(_, pos, attachments)| (*pos, attachments.0.clone()))
        .collect()
}

#[test]
fn new_spawns_armored_goblins_on_floor_away_from_the_player() {
    for seed in 0..5 {
        let state = crate::start::new(seed, test_blueprints()).unwrap();
        let player = player_position(&state);
        let goblins = goblins(&state);
        let expected = crate::dungeon::tests::test_dungeon().encounters[0].on_floor(1);
        assert_eq!(goblins.len(), expected, "seed {seed}");
        for (at, gear) in &goblins {
            assert_eq!(state.map.get(at.x, at.y), Some(&Tile::Floor));
            let distance = (at.x - player.x).abs().max((at.y - player.y).abs());
            assert!(distance >= CREATURE_MIN_DISTANCE, "seed {seed}: {at:?}");
            assert!(state.world.satisfies::<&Armor>(gear[0]));
        }
    }
}

#[test]
fn new_scatters_unfound_items_and_places_a_reachable_exit() {
    for seed in 0..5 {
        let state = crate::start::new(seed, test_blueprints()).unwrap();
        let player = player_position(&state);
        let items: Vec<Position> = state
            .world
            .query::<(&Position, &Item, Option<&Found>)>()
            .iter()
            .map(|(pos, _, found)| {
                assert!(found.is_none(), "seed {seed}");
                *pos
            })
            .collect();
        let expected = crate::dungeon::tests::test_dungeon().items[0].on_floor(1);
        assert_eq!(items.len(), expected, "seed {seed}");
        for at in &items {
            assert_eq!(state.map.get(at.x, at.y), Some(&Tile::Floor));
            let distance = (at.x - player.x).abs().max((at.y - player.y).abs());
            assert!(distance >= ITEM_MIN_DISTANCE, "seed {seed}: {at:?}");
        }
        let exits = state
            .map
            .cells()
            .iter()
            .filter(|&&t| t == Tile::StairsDown)
            .count();
        assert_eq!(exits, 1, "seed {seed}");
    }
    let a = crate::start::new(9, test_blueprints()).unwrap();
    let b = crate::start::new(9, test_blueprints()).unwrap();
    assert_eq!(a.map, b.map);
}

/// Entering a floor logs the place's words and the telling of its traces in one line; the
/// same seed gives the same line, and the telling moves no shared stream.
#[test]
fn a_floor_logs_the_place_and_its_traces_in_one_line_the_same_each_time() {
    let enter = |seed| {
        let data = crate::testkit::blueprints();
        let mut state = crate::start::bare(seed, data).unwrap();
        // Camp is where a game starts; stand the player on the first dungeon's first floor
        // and fill it, as `dive::descend` does.
        let dungeon = crate::base::dungeon::first(&state.blueprints)
            .unwrap()
            .to_string();
        let arrival = crate::base::dungeon::dungeon(&state.blueprints, &dungeon)
            .unwrap()
            .arrival
            .at(1)
            .unwrap()
            .to_string();
        state.place = crate::base::dive::Place::Floor {
            dungeon,
            phase: state.phase.clone(),
            dive: 1,
            floor: 1,
        };
        crate::start::populate(&mut state).unwrap();

        let line = crate::testkit::last_log(&state).to_string();
        (line, arrival, state.rngs.clone())
    };
    let (line, arrival, rngs) = enter(9);
    assert!(line.starts_with(&arrival), "{line}");
    assert!(line.len() > arrival.len(), "no traces told: {line}");
    assert!(!line.contains(|c: char| c.is_ascii_digit()), "{line}");
    assert_eq!((line, rngs), {
        let (line, _, rngs) = enter(9);
        (line, rngs)
    });
}

#[test]
fn the_player_starts_nearest_the_centre_and_the_stairs_up_stand_beside_the_stairs_down() {
    let state = crate::start::bare(3, test_blueprints()).unwrap();
    let start = player_position(&state);
    let (cx, cy) = (state.map.width / 2, state.map.height / 2);
    let dist = |x: i32, y: i32| (x - cx).pow(2) + (y - cy).pow(2);
    let nearest_floor = crate::map::floor_candidates(&state.map, &[])
        .into_iter()
        .map(|(x, y)| dist(x, y))
        .min()
        .unwrap();
    assert!(dist(start.x, start.y) <= nearest_floor);
    // The way back is across the floor, by the stairs down.
    let find = |tile: Tile| {
        let at: Vec<_> = (0..state.map.height)
            .flat_map(|y| (0..state.map.width).map(move |x| (x, y)))
            .filter(|&(x, y)| state.map.get(x, y) == Some(&tile))
            .collect();
        at
    };
    let up = find(Tile::StairsUp);
    assert_eq!(up.len(), 1);
    assert_ne!(up[0], (start.x, start.y));
    if let [down] = find(Tile::StairsDown)[..] {
        let gap = (up[0].0 - down.0).abs().max((up[0].1 - down.1).abs());
        assert!((2..=4).contains(&gap), "{up:?} {down:?}");
    }
}

fn positions(state: &GameState) -> Vec<(Position, Option<String>)> {
    let mut all: Vec<_> = state
        .world
        .query::<(&Position, Option<&Name>)>()
        .iter()
        .map(|(pos, name)| (*pos, name.map(|n| n.0.clone())))
        .collect();
    all.sort_by_key(|(pos, name)| (pos.x, pos.y, name.clone()));
    all
}

fn combat_rolls(state: &mut GameState) -> Vec<i32> {
    (0..20)
        .map(|_| {
            roll_melee(
                Reads::of(&state.world),
                state.blueprints.skills(),
                &mut state.rngs.combat,
                state.player,
            )
            .unwrap()
            .amount
        })
        .collect()
}

#[test]
fn same_seed_yields_identical_map_spawns_and_combat_rolls() {
    let mut a = crate::start::new(9, test_blueprints()).unwrap();
    let mut b = crate::start::new(9, test_blueprints()).unwrap();
    assert_eq!(a.map, b.map);
    assert_eq!(positions(&a), positions(&b));
    assert_eq!(combat_rolls(&mut a), combat_rolls(&mut b));
}

#[test]
fn an_extra_spawn_draw_leaves_map_and_combat_streams_alone() {
    let mut fresh = crate::start::new(9, test_blueprints()).unwrap();

    let mut perturbed = crate::start::bare(9, test_blueprints()).unwrap();
    perturbed.rngs.spawn.next_u64();
    crate::start::populate(&mut perturbed).unwrap();

    assert_eq!(perturbed.map, fresh.map);
    assert_eq!(perturbed.rngs.map, fresh.rngs.map);
    assert_ne!(perturbed.rngs.spawn, fresh.rngs.spawn);
    assert_eq!(combat_rolls(&mut perturbed), combat_rolls(&mut fresh));
}

#[test]
fn spawns_avoid_walls_the_player_and_each_other() {
    for seed in 0..10 {
        let state = crate::start::new(seed, test_blueprints()).unwrap();
        let tiles: Vec<Position> = positions(&state).into_iter().map(|(p, _)| p).collect();
        for (i, pos) in tiles.iter().enumerate() {
            assert!(Tile::is_open(state.map.get(pos.x, pos.y)), "seed {seed}");
            assert!(
                !tiles[i + 1..].contains(pos),
                "seed {seed}: overlap at {pos:?}"
            );
        }
    }
}

#[test]
fn missing_player_blueprint_is_an_error() {
    assert!(crate::start::bare(1, Blueprints::default()).is_err());
}

#[test]
fn move_onto_open_floor_succeeds() {
    let mut state = bare_state();
    state.run(Command::from(Move {
        actor: state.player,
        dir: Dir::E,
    }));
    assert_eq!(player_position(&state), Position { x: 2, y: 1 });
}

#[test]
fn move_into_wall_is_blocked_and_logs_a_message() {
    let mut state = bare_state();
    // (1,1) -> north is (1,0), a wall in `room`.
    state.run(Command::from(Move {
        actor: state.player,
        dir: Dir::N,
    }));
    assert_eq!(player_position(&state), Position { x: 1, y: 1 });
    assert_eq!(last_log(&state), "You bump into a wall.");
}

#[test]
fn move_into_blocking_entity_is_blocked_and_logs_a_message() {
    let mut state = bare_state();
    state.spawn(Spawn::blueprint("Rubble").at(2, 1)).unwrap();
    state.run(Command::from(Move {
        actor: state.player,
        dir: Dir::E,
    }));
    assert_eq!(player_position(&state), Position { x: 1, y: 1 });
    assert_eq!(last_log(&state), "Something blocks your way.");
}

#[test]
fn remembered_terrain_renders_dimmed_without_creatures() {
    let mut state = bare_state();
    for _ in 0..10 {
        crate::time::take_turn(&mut state, PlayerAction::Move(Dir::E));
    }
    assert_eq!(player_position(&state), Position { x: 11, y: 1 });
    // (2, 1) was seen from the start and is now 9 tiles away.
    assert_eq!(state.memory.visible.get(2, 1), Some(&false));
    assert_eq!(state.memory.seen.get(2, 1), Some(&true));
    state.spawn(Spawn::blueprint("Goblin").at(2, 1)).unwrap();

    // The whole room fits, so screen and world coordinates agree.
    let view = render_view(&state, 40, 20);
    let remembered = view.get(2, 1).unwrap();
    // Floor's still look (`surface`) picks its glyph and a shade of 90.
    let floor = |x, y| {
        let (salt, walls) = crate::surface::of_place(&state);
        let look = crate::surface::look(&state.map, (x, y), salt, walls).unwrap();
        (look.glyph, (90 * u16::from(look.shade) / 100) as u8)
    };
    let (glyph, grey) = floor(2, 1);
    assert_eq!(
        (remembered.glyph, remembered.fg),
        (glyph, Rgb(grey / 2, grey / 2, grey / 2))
    );
    let in_view = view.get(10, 1).unwrap();
    // In view but lit by nothing (dark sight): dimmed as remembered ground is.
    let (glyph, grey) = floor(10, 1);
    assert_eq!(
        (in_view.glyph, in_view.fg),
        (glyph, Rgb(grey / 2, grey / 2, grey / 2))
    );
    let never_seen = view.get(38, 18).unwrap();
    assert_eq!(never_seen.glyph, ' ');
}

#[test]
fn a_held_torch_sees_further_and_warms_what_it_lights() {
    let mut state = bare_state();
    let player = state.player;
    let torch = thing("torch")
        .item()
        .equipped_on(player, 4)
        .make(&mut state);
    let light = Light {
        radius: 11,
        tint: Rgb(255, 150, 50),
        tint_bp: 2_000,
    };
    state.give(torch, light);
    crate::time::take_turn(&mut state, PlayerAction::Wait);

    // Plain sight stops at 8 tiles; the torch reaches 11.
    assert_eq!(player_position(&state), Position { x: 1, y: 1 });
    assert_eq!(state.memory.visible.get(12, 1), Some(&true));
    assert_eq!(state.memory.visible.get(13, 1), Some(&false));

    let view = render_view(&state, 40, 20);
    let lit = view.get(10, 1).unwrap();
    // Nine tiles out of eleven, the glow is down by the falloff.
    let glow = crate::light::Lit {
        tint: Rgb(255, 150, 50),
        strength_bp: crate::light::strength_bp(crate::light::fade(81.0, 11.0), 2_000.0),
    };
    let grey = |state: &GameState, x, y| {
        let (salt, walls) = crate::surface::of_place(state);
        let look = crate::surface::look(&state.map, (x, y), salt, walls).unwrap();
        let grey = (90 * u16::from(look.shade) / 100) as u8;
        Rgb(grey, grey, grey)
    };
    assert_eq!(
        (lit.fg, lit.bg),
        (
            crate::light::tint(grey(&state, 10, 1), glow),
            crate::light::tint(wash(grey(&state, 10, 1), (10, 1)), glow)
        )
    );
    let player_cell = view.get(1, 1).unwrap();
    assert_ne!(player_cell.fg, Rgb(255, 255, 255));

    // Out of hand, it lights nothing.
    crate::equipment::take_off(&mut state, player, torch).unwrap();
    crate::time::take_turn(&mut state, PlayerAction::Wait);
    assert_eq!(state.memory.visible.get(12, 1), Some(&false));
    let unlit = *render_view(&state, 40, 20).get(5, 1).unwrap();
    // Seen by dark sight alone, not lit: drawn as remembered ground is.
    let dim = grey(&state, 5, 1).0 / 2;
    assert_eq!(
        (unlit.fg, unlit.bg),
        (Rgb(dim, dim, dim), wash(grey(&state, 5, 1), (5, 1)))
    );
}

fn knife_at(state: &mut GameState, x: i32, y: i32) -> Entity {
    thing("knife")
        .look('/', Rgb(200, 100, 50))
        .item()
        .at(x, y)
        .make(state)
}

#[test]
fn items_seen_are_remembered_dimmed_out_of_view() {
    let mut state = bare_state();
    knife_at(&mut state, 2, 1);
    // Spawned after the starting view; it is seen on the first turn.
    for _ in 0..10 {
        crate::time::take_turn(&mut state, PlayerAction::Move(Dir::E));
    }
    assert_eq!(state.memory.visible.get(2, 1), Some(&false));

    let remembered = *render_view(&state, 40, 20).get(2, 1).unwrap();
    assert_eq!((remembered.glyph, remembered.fg), ('/', Rgb(100, 50, 25)));
}

#[test]
fn item_memory_is_only_updated_by_seeing_the_tile() {
    let mut state = bare_state();
    let knife = knife_at(&mut state, 2, 1);
    for _ in 0..10 {
        crate::time::take_turn(&mut state, PlayerAction::Move(Dir::E));
    }
    // Moved out of view: the old spot is still remembered, the new one
    // unknown.
    state.give(knife, Position { x: 2, y: 2 });
    crate::time::take_turn(&mut state, PlayerAction::Wait);
    let view = render_view(&state, 40, 20);
    assert_eq!(view.get(2, 1).map(|cell| cell.glyph), Some('/'));
    assert_eq!(view.get(2, 2).map(|cell| cell.glyph), Some('.'));

    // Seeing the tiles again corrects the memory.
    for _ in 0..10 {
        crate::time::take_turn(&mut state, PlayerAction::Move(Dir::W));
    }
    assert_eq!(state.memory.remembered_items.get(2, 1), Some(&None));
    assert!(
        state
            .memory
            .remembered_items
            .get(2, 2)
            .is_some_and(Option::is_some)
    );
}

#[test]
fn the_view_is_the_viewport_size_and_centred_on_the_player() {
    let state = crate::start::bare(3, test_blueprints()).unwrap();
    let view = render_view(&state, 41, 21);
    assert_eq!((view.width, view.height), (41, 21));
    assert_eq!(view.get(20, 10).map(|cell| cell.glyph), Some('@'));
}

/// The unlit background at world tile `at`.
fn bg_at(state: &GameState, at: (i32, i32)) -> Rgb {
    let (width, height) = (state.map.width, state.map.height);
    let view = render_ground(state, width, height);
    let (x, y) = crate::camera::camera(state, width, height).world_to_screen(at);
    view.get(x, y).unwrap().bg
}

fn data_state() -> GameState {
    let data = crate::testkit::blueprints();
    bare_state_with(data)
}

fn hostile_at(state: &mut GameState, name: &str, at: (i32, i32)) -> Entity {
    let hostile = state
        .spawn(Spawn::blueprint(name).with(Position { x: at.0, y: at.1 }))
        .unwrap();
    // An archer shoots only with arrows in its quiver.
    let quiver = crate::equipment::equipped(state.reads(), hostile)
        .into_iter()
        .map(|(item, _)| item)
        .find(|&item| state.world.satisfies::<&crate::entity::Quiver>(item));
    if let Some(quiver) = quiver {
        for _ in 0..4 {
            state
                .spawn(Spawn::blueprint("Arrow").carried_by(quiver))
                .unwrap();
        }
    }
    crate::testkit::see_everything(state);
    hostile
}

#[test]
fn an_archers_line_is_tinted_up_to_its_target_and_no_further() {
    let mut state = data_state();
    hostile_at(&mut state, "GoblinArcher", (6, 1));
    assert_eq!(bg_at(&state, (3, 1)), INTENT_BG, "on the line");
    // Not the mark: the ground's own wash.
    let mut plain = data_state();
    crate::testkit::see_everything(&mut plain);
    assert_ne!(bg_at(&plain, (3, 1)), INTENT_BG);
    assert_eq!(
        bg_at(&state, (7, 1)),
        bg_at(&plain, (7, 1)),
        "behind the archer"
    );
    assert_eq!(bg_at(&state, (3, 3)), bg_at(&plain, (3, 3)), "off the line");
}

#[test]
fn a_bump_tints_nothing() {
    let mut state = bare_state();
    thing("goblin")
        .at(2, 1)
        .health(8)
        .melee(1, 2)
        .hostile()
        .make(&mut state);
    crate::testkit::see_everything(&mut state);
    let mut plain = bare_state();
    crate::testkit::see_everything(&mut plain);
    for x in 0..6 {
        assert_eq!(bg_at(&state, (x, 1)), bg_at(&plain, (x, 1)), "x = {x}");
    }
}

#[test]
fn a_telegraphed_tile_keeps_the_telegraphs_colour() {
    let mut state = data_state();
    let brute = hostile_at(&mut state, "GoblinBrute", (2, 1));
    assert_eq!(
        bg_at(&state, (1, 1)),
        INTENT_BG,
        "forecast before the swing"
    );
    let command = crate::ai::decide(&state, brute);
    state.run(command);
    assert!(crate::technique::telegraphed(&state).contains(&(1, 1)));
    assert_eq!(bg_at(&state, (1, 1)), TELEGRAPH_BG);
}

/// `bare_state` under a phase with `palette`, a knife out of view
/// remembered, a wall and a floor in view.
fn graded_state(palette: crate::phase::Palette) -> GameState {
    let mut phases = crate::phase::tests::test_phases();
    phases[0].palette = palette;
    let blueprints = crate::base::phase::with_phases(test_blueprints(), phases).unwrap();
    bare_state_with(blueprints)
}

fn world_cells(state: &GameState) -> Vec<Cell> {
    let view = render_view(state, 40, 20);
    (0..view.height)
        .flat_map(|y| (0..view.width).map(move |x| (x, y)))
        .filter_map(|(x, y)| view.get(x, y).copied())
        .collect()
}

#[test]
fn the_identity_palette_changes_no_cell() {
    let plain = bare_state();
    let graded = graded_state(crate::phase::Palette::default());
    assert_eq!(world_cells(&plain), world_cells(&graded));
}

#[test]
fn a_palette_with_no_saturation_makes_every_world_cell_grey() {
    let mut state = graded_state(crate::phase::Palette {
        sat: 0,
        ..crate::phase::Palette::default()
    });
    knife_at(&mut state, 2, 1);
    crate::time::take_turn(&mut state, PlayerAction::Wait);
    let cells = world_cells(&state);
    assert!(cells.iter().any(|cell| cell.glyph != ' '));
    for cell in cells {
        let Rgb(r, g, b) = cell.fg;
        assert!(r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1, "{cell:?}");
    }
}

#[test]
fn remembered_ground_keeps_the_palettes_share_of_its_colour() {
    let mut state = graded_state(crate::phase::Palette {
        sat: 100,
        remembered: 25,
        ..crate::phase::Palette::default()
    });
    knife_at(&mut state, 2, 1);
    for _ in 0..10 {
        crate::time::take_turn(&mut state, PlayerAction::Move(Dir::E));
    }
    let remembered = *render_view(&state, 40, 20).get(2, 1).unwrap();
    assert_eq!(remembered.fg, Rgb(50, 25, 12));
}

#[test]
fn a_hostile_out_of_view_tints_nothing() {
    let mut state = data_state();
    hostile_at(&mut state, "GoblinArcher", (6, 1));
    for x in 1..=6 {
        state.memory.visible.set(x, 1, false);
    }
    assert_ne!(bg_at(&state, (3, 1)), INTENT_BG);
}

fn open_tiles(state: &GameState) -> Vec<(i32, i32)> {
    let mut tiles = Vec::new();
    for y in 0..state.map.height {
        for x in 0..state.map.width {
            if state.map.get(x, y).is_some_and(|t| Tile::is_open(Some(t))) {
                tiles.push((x, y));
            }
        }
    }
    tiles
}

/// `GameState::new`'s floor with nothing but the player on it.
fn emptied_floor() -> GameState {
    let mut state = crate::start::new(3, test_blueprints()).unwrap();
    let others: Vec<_> = state
        .world
        .iter()
        .map(|e| e.entity())
        .filter(|&e| e != state.player)
        .collect();
    for entity in others {
        state.drop_entity(entity);
    }
    state
}

#[test]
fn a_placed_vaults_things_stand_where_it_put_them() {
    let mut state = emptied_floor();
    let me = player_position(&state);
    let at = open_tiles(&state)
        .into_iter()
        .find(|&(x, y)| state.map.get(x, y) == Some(&Tile::Floor) && (x, y) != (me.x, me.y))
        .unwrap();
    state.vaults = vec![crate::vault::Placed {
        key: "Test".to_string(),
        footprint: vec![at],
        things: vec![(
            at,
            crate::vault::Thing {
                blueprint: Some("Bone".to_string()),
                ..Default::default()
            },
        )],
    }];
    crate::start::populate(&mut state).unwrap();
    let found = state
        .world
        .query::<(&Position, &crate::entity::Name)>()
        .iter()
        .any(|(pos, name)| (pos.x, pos.y) == at && name.0 == "bone");
    assert!(found);
}

#[test]
fn no_encounter_stands_in_a_vault() {
    let mut state = emptied_floor();
    let half = state.map.width / 2;
    let footprint: Vec<_> = open_tiles(&state)
        .into_iter()
        .filter(|&(x, _)| x < half)
        .collect();
    state.vaults = vec![crate::vault::Placed {
        key: "Test".to_string(),
        footprint: footprint.clone(),
        things: Vec::new(),
    }];
    crate::start::populate(&mut state).unwrap();
    let player = state.player;
    let others: Vec<_> = state
        .world
        .query::<(hecs::Entity, &Position, &crate::entity::BlocksMovement)>()
        .iter()
        .filter(|&(e, ..)| e != player)
        .map(|(_, pos, _)| (pos.x, pos.y))
        .collect();
    assert!(!others.is_empty(), "the floor spawned no encounter");
    assert!(others.iter().all(|at| !footprint.contains(at)));
}

#[test]
fn diagonal_move_succeeds() {
    let mut state = bare_state();
    state.run(Command::from(Move {
        actor: state.player,
        dir: Dir::SE,
    }));
    assert_eq!(player_position(&state), Position { x: 2, y: 2 });
}
