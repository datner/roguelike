//! The bare states and the blueprints they stand on: the fixtures that need a start, phases and dungeons, so they live in `game`, not in core (docs/plans/core-lift.md).

use std::collections::BTreeMap;

use crate::assembly::tests::map::room;
use crate::base::blueprints::{Blueprint, Blueprints, ComponentDef, SummonDef};
use crate::base::fixture::test_body;
use crate::cell::Rgb;
use crate::entity::Position;
use crate::entity::{
    Appearance, Area, Armor, Bleeding, DamageTypes, Duration, Equippable, Health, Hits, Melee,
    Name, PartKind, School, Shape, Speed, Spell, SpellDamage,
};
use crate::rng::Rngs;
use crate::state::GameState;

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
        crate::assembly::tests::skill_book::book(),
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
