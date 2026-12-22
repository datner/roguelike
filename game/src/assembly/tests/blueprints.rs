use crate::base::blueprint::{BlueprintError, BlueprintId};
use crate::base::blueprints::*;
use crate::base::components::Natural;
use crate::base::components::{
    Appearance, BlocksMovement, FlightLook, Melee, Name, Player, Spell, SpellDamage, Stats,
    Throwable,
};
use crate::base::damage_type::Armor;
use crate::base::entity::{
    Ability, Braced, Called, Crumbles, Delivers, Descends, Desperate, Draws, Eyes, Furniture,
    Glimpse, Hardiness, Hazard, Held, Hold, Holds, KeepsClear, Keepsake, Lasts, Lays, Material,
    Note, Obscures, OffBalance, Offered, Opportunist, Quiet, Rallies, Recipes, Relic, Ripples,
    Roams, Salvage, Shatters, Skirmish, Skittish, Sleeps, SpellRiders, SprintAi, Steady, Stock,
    Stumbles, TakesCover, Teaches, TechniqueAi, Unwatched, Verb, WindUp, Workable, Yields,
};
use crate::base::entity::{
    Ammo, Area, Binding, Blast, Bleeding, Block, BloodCasting, Blow, Body, BodyPart, Chain,
    CooldownCasting, Dash, Deflect, Delay, Duration, Equippable, Fizzle, Focus, Footwork, Graze,
    Heat, HeatCasting, Hostile, Item, Launcher, Learner, Lesson, Light, Loose, Mana, ManaCasting,
    Morale, OnHit, OnHitEntry, PartKind, Proficiency, Projectile, Quiver, Reaches, Regeneration,
    Scroll, Skills, Sparks, Speed, SpellAi, Spends, Stamina, Strikes, Style, Summon, SummonLimit,
    Technique, Tempers, Trains, Weapon,
};
use crate::base::equipment::free_part;
use crate::base::fov;
use crate::base::health::Health;
use crate::base::skill_book::{SkillBook, xp_for};
use crate::base::style_def::StyleDef;
use crate::base::technique::defs::{Missing, Names, RiderDef, TechniqueDef};
use crate::base::tiles::Tiles;
use crate::base::worth::Worth;
use hecs::EntityBuilder;
use ron::extensions::Extensions;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::mem::discriminant;
use std::path::PathBuf;

use crate::base::holding;
use crate::base::scratch::Scratch;
use crate::entity::{Made, School};

fn data_dir() -> PathBuf {
    crate::testkit::data()
}

fn bp(inherits: Option<&str>, components: Vec<ComponentDef>) -> Blueprint {
    Blueprint {
        inherits: inherits.map(str::to_string),
        components,
        equipment: None,
        spells: None,
        techniques: None,
        style: None,
    }
}

#[test]
fn a_blueprint_delivering_by_an_unknown_means_fails_at_load() {
    let named = |means: &str| {
        Blueprints::resolve(BTreeMap::from([(
            "Wand".to_string(),
            bp(
                None,
                vec![ComponentDef::Delivers(Delivers(vec![means.into()]))],
            ),
        )]))
        .unwrap()
        .with_means(crate::base::means_table::MeansTable::default())
    };
    assert!(named("Spell").is_ok());
    assert!(matches!(named("Psionic"), Err(BlueprintError::BadMeans(_))));
}

fn with_equipment(mut blueprint: Blueprint, equipment: Option<&[&str]>) -> Blueprint {
    blueprint.equipment = equipment.map(|items| items.iter().map(|s| s.to_string()).collect());
    blueprint
}

/// `Base` carries a sword; `Child` sets `equipment` to `child_equipment`.
fn held() -> ComponentDef {
    ComponentDef::Equippable(Equippable {
        part: PartKind::Hand,
    })
}

fn two_hands() -> ComponentDef {
    ComponentDef::Body(Body(
        ["right hand", "left hand"]
            .map(|name| BodyPart {
                kind: PartKind::Hand,
                name: name.to_string(),
            })
            .to_vec(),
    ))
}

fn resolve_child_equipment(child_equipment: Option<&[&str]>) -> Vec<String> {
    let raw = BTreeMap::from([
        ("Sword".to_string(), bp(None, vec![held()])),
        ("Shield".to_string(), bp(None, vec![held()])),
        (
            "Base".to_string(),
            with_equipment(bp(None, vec![two_hands()]), Some(&["Sword"])),
        ),
        (
            "Child".to_string(),
            with_equipment(bp(Some("Base"), vec![]), child_equipment),
        ),
    ]);
    let blueprints = Blueprints::resolve(raw).unwrap();
    blueprints
        .get("Child")
        .unwrap()
        .equipment
        .iter()
        .map(|&id| blueprints.by_id(id).unwrap().name.clone())
        .collect()
}

#[test]
fn equipment_that_does_not_fit_fails_the_load() {
    let fits = |owner: Vec<ComponentDef>, item: Vec<ComponentDef>, gear: &[&str]| {
        let raw = BTreeMap::from([
            ("Sword".to_string(), bp(None, item)),
            (
                "Owner".to_string(),
                with_equipment(bp(None, owner), Some(gear)),
            ),
        ]);
        match Blueprints::resolve(raw) {
            Ok(_) => Ok(()),
            Err(BlueprintError::EquipmentDoesNotFit { owner, item }) => Err((owner, item)),
            Err(other) => panic!("unexpected {other}"),
        }
    };
    let refused = Err(("Owner".to_string(), "Sword".to_string()));
    assert_eq!(
        fits(vec![two_hands()], vec![held()], &["Sword", "Sword"]),
        Ok(())
    );
    assert_eq!(
        fits(vec![two_hands()], vec![held()], &["Sword"; 3]),
        refused
    );
    assert_eq!(fits(vec![two_hands()], vec![], &["Sword"]), refused);
    assert_eq!(fits(vec![], vec![held()], &["Sword"]), refused);
}

#[test]
fn two_disciplines_for_one_school_fail_the_load() {
    use crate::entity::Stat;
    let cooldown = |school| {
        ComponentDef::CooldownCasting(CooldownCasting {
            school,
            ticks_per_power: 100,
            stat: Stat::Willpower,
        })
    };
    let mana = |school| {
        ComponentDef::ManaCasting(ManaCasting {
            school,
            mana_per_power: 1,
            stat: Stat::Intelligence,
        })
    };
    let load = |child: ComponentDef| {
        Blueprints::resolve(BTreeMap::from([
            (
                "Base".to_string(),
                bp(None, vec![cooldown(School::Pyromancy)]),
            ),
            ("Mage".to_string(), bp(Some("Base"), vec![child])),
        ]))
    };
    assert!(load(mana(School::Arcane)).is_ok());
    match load(mana(School::Pyromancy)) {
        Err(BlueprintError::SchoolClaimedTwice { owner, school }) => {
            assert_eq!((owner.as_str(), school), ("Mage", School::Pyromancy));
        }
        other => panic!("expected SchoolClaimedTwice, got {other:?}"),
    }
}

#[test]
fn known_spells_are_inherited_replaced_and_checked() {
    let with_spells = |mut blueprint: Blueprint, spells: Option<&[&str]>| {
        blueprint.spells = spells.map(|names| names.iter().map(|s| s.to_string()).collect());
        blueprint
    };
    let raw = |child: Option<&[&str]>| {
        BTreeMap::from([
            ("Bolt".to_string(), bp(None, vec![])),
            ("Nova".to_string(), bp(None, vec![])),
            (
                "Mage".to_string(),
                with_spells(bp(None, vec![]), Some(&["Bolt"])),
            ),
            (
                "Apprentice".to_string(),
                with_spells(bp(Some("Mage"), vec![]), child),
            ),
        ])
    };
    let spells = |child| {
        let blueprints = Blueprints::resolve(raw(child)).unwrap();
        blueprints
            .get("Apprentice")
            .unwrap()
            .spells
            .iter()
            .map(|&id| blueprints.by_id(id).unwrap().name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(spells(None), ["Bolt"]);
    assert_eq!(spells(Some(&["Nova"])), ["Nova"]);
    assert!(spells(Some(&[])).is_empty());
    match Blueprints::resolve(raw(Some(&["Nope"]))) {
        Err(BlueprintError::UnknownSpell { owner, spell }) => {
            assert_eq!((owner.as_str(), spell.as_str()), ("Apprentice", "Nope"));
        }
        other => panic!("expected UnknownSpell, got {other:?}"),
    }
}

#[test]

fn known_techniques_are_inherited_replaced_and_checked() {
    let with = |mut blueprint: Blueprint, techniques: Option<&[&str]>| {
        blueprint.techniques =
            techniques.map(|names| names.iter().map(|s| s.to_string()).collect());
        blueprint
    };
    let technique = || {
        ComponentDef::Technique(TechniqueDef {
            domain: crate::skill::Domain::Martial,
            reach: 1,
            recharge: 0,
            stamina: 0,
            requires: Vec::new(),
            riders: Vec::new(),
            uses: None,
            bonuses: Vec::new(),
            combo: None,
        })
    };
    let verb = || {
        ComponentDef::Verb(crate::entity::Verb {
            word: "strike".to_string(),
            at: false,
        })
    };
    let raw = |child: Option<&[&str]>| {
        BTreeMap::from([
            ("Lunge".to_string(), bp(None, vec![technique(), verb()])),
            ("Shove".to_string(), bp(None, vec![technique(), verb()])),
            ("Rock".to_string(), bp(None, vec![])),
            (
                "Duelist".to_string(),
                with(bp(None, vec![]), Some(&["Lunge"])),
            ),
            (
                "Squire".to_string(),
                with(bp(Some("Duelist"), vec![]), child),
            ),
        ])
    };
    let techniques = |child| {
        let blueprints = Blueprints::resolve(raw(child)).unwrap();
        blueprints
            .get("Squire")
            .unwrap()
            .techniques
            .iter()
            .map(|&id| blueprints.by_id(id).unwrap().name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(techniques(None), ["Lunge"]);
    assert_eq!(techniques(Some(&["Shove"])), ["Shove"]);
    assert!(techniques(Some(&[])).is_empty());
    match Blueprints::resolve(raw(Some(&["Nope"]))) {
        Err(BlueprintError::UnknownTechnique { owner, technique }) => {
            assert_eq!((owner.as_str(), technique.as_str()), ("Squire", "Nope"));
        }
        other => panic!("expected UnknownTechnique, got {other:?}"),
    }
    let mut mute = raw(None);
    mute.insert("Lunge".to_string(), bp(None, vec![technique()]));
    assert_eq!(
        Blueprints::resolve(mute).unwrap_err().to_string(),
        "technique \"Lunge\" has no Verb to be logged with"
    );
    // Known by name, but not a technique.
    match Blueprints::resolve(raw(Some(&["Rock"]))) {
        Err(BlueprintError::UnknownTechnique { owner, technique }) => {
            assert_eq!((owner.as_str(), technique.as_str()), ("Squire", "Rock"));
        }
        other => panic!("expected UnknownTechnique, got {other:?}"),
    }
}

#[test]
fn abilities_are_never_taught_invented_or_discovered() {
    let data = data_dir();
    let skills = || crate::content::table::<SkillBook>(&data).unwrap();
    let refused = |ability: &str| {
        let mut raw =
            crate::damage_type::scoped(&crate::damage_type::DamageTypeTable::default(), || {
                crate::content::table::<RawEntities>(&data)
            })
            .unwrap()
            .0;
        let marked = raw.get_mut(ability).unwrap();
        marked.components.push(ComponentDef::Ability);
        Blueprints::resolve_with(raw, skills())
            .and_then(|blueprints| {
                crate::base::discovery::with_discoveries(
                    blueprints,
                    crate::content::table::<crate::base::discovery::DiscoveryDefs>(&data)
                        .unwrap()
                        .0,
                )
            })
            .map(|_| ())
            .unwrap_err()
            .to_string()
    };
    let message = |by: &str, ability: &str| {
        format!("{by} hands out the ability {ability:?}; abilities come only from origins")
    };
    assert_eq!(
        refused("Sweep"),
        message("blueprint \"EdgeManual\"", "Sweep")
    );
    assert_eq!(refused("Shove"), message("blueprint \"Brawling\"", "Shove"));
    assert_eq!(
        refused("Cleave"),
        message("discovery \"the cleave\"", "Cleave")
    );
}

#[test]
fn child_without_equipment_inherits_the_parents() {
    assert_eq!(resolve_child_equipment(None), ["Sword"]);
}

#[test]
fn child_equipment_replaces_the_parents() {
    assert_eq!(resolve_child_equipment(Some(&["Shield"])), ["Shield"]);
}

#[test]
fn empty_child_equipment_clears_the_parents() {
    assert!(resolve_child_equipment(Some(&[])).is_empty());
}

#[test]
fn equipment_parses_absent_present_and_empty() {
    let parse = |src: &str| ron_options().from_str::<Blueprint>(src).unwrap().equipment;
    assert_eq!(parse("(components: [])"), None);
    assert_eq!(
        parse(r#"(equipment: ["Sword"])"#),
        Some(vec!["Sword".to_string()])
    );
    assert_eq!(parse("(equipment: [])"), Some(vec![]));
}

#[test]
fn loads_the_data_directory() {
    let blueprints = crate::testkit::load(&data_dir()).expect("data should load");
    for name in [
        "Bleeding",
        "Creature",
        "Goblin",
        "LeatherArmor",
        "Player",
        "RustyKnife",
    ] {
        assert!(blueprints.get(name).is_some(), "missing {name}");
    }
    let id = |name| blueprints.id(name).unwrap();
    assert_eq!(
        blueprints.get("Goblin").unwrap().equipment,
        [id("LeatherArmor"), id("RustyKnife")]
    );
    assert_eq!(
        blueprints.get("RustyKnife").unwrap().on_hit,
        Some(OnHit(vec![OnHitEntry {
            effect: id("Bleeding"),
            chance_bp: 2500,
            on_graze: false,
        }]))
    );
    assert!(
        blueprints
            .get("Player")
            .unwrap()
            .components
            .contains(&ComponentDef::Player)
    );
    let goblin = &blueprints.get("Goblin").unwrap().components;
    assert!(goblin.contains(&ComponentDef::Hostile));
    assert!(goblin.contains(&ComponentDef::Speed(Speed(100))));
    let bleeding = &blueprints.get("Bleeding").unwrap().components;
    assert!(bleeding.contains(&ComponentDef::Duration(Duration(500))));
}

#[test]
fn child_components_override_the_parents_of_the_same_variant() {
    let raw = BTreeMap::from([
        (
            "Base".to_string(),
            bp(
                None,
                vec![
                    ComponentDef::BlocksMovement,
                    ComponentDef::Health(Health {
                        current: 10,
                        max: 10,
                    }),
                ],
            ),
        ),
        (
            "Child".to_string(),
            bp(
                Some("Base"),
                vec![
                    ComponentDef::Health(Health { current: 3, max: 3 }),
                    ComponentDef::Melee(Melee { min: 1, max: 2 }),
                ],
            ),
        ),
    ]);
    let blueprints = Blueprints::resolve(raw).unwrap();
    let child = blueprints.get("Child").unwrap();
    assert_eq!(
        child.components,
        [
            ComponentDef::BlocksMovement,
            ComponentDef::Health(Health { current: 3, max: 3 }),
            ComponentDef::Melee(Melee { min: 1, max: 2 }),
        ]
    );
}

#[test]
fn inheritance_cycles_are_reported() {
    let raw = BTreeMap::from([
        ("A".to_string(), bp(Some("B"), vec![])),
        ("B".to_string(), bp(Some("C"), vec![])),
        ("C".to_string(), bp(Some("A"), vec![])),
    ]);
    match Blueprints::resolve(raw) {
        Err(BlueprintError::InheritanceCycle(path)) => assert_eq!(path, ["A", "B", "C", "A"]),
        other => panic!("expected a cycle error, got {other:?}"),
    }
}

fn load_error(raw: Vec<(&str, Blueprint)>) -> String {
    let raw = raw
        .into_iter()
        .map(|(name, blueprint)| (name.to_string(), blueprint))
        .collect();
    match Blueprints::resolve(raw) {
        Err(err) => err.to_string(),
        Ok(_) => panic!("expected a load error"),
    }
}

fn on_hit(effect: &str) -> ComponentDef {
    ComponentDef::OnHit(vec![OnHitDef {
        effect: effect.to_string(),
        chance_bp: 5000,
        on_graze: false,
    }])
}

#[test]
fn unknown_parent_is_reported() {
    assert_eq!(
        load_error(vec![("A", bp(Some("Nope"), vec![]))]),
        r#"blueprint "A" inherits from unknown "Nope""#
    );
}

/// The parent, which wrote the bad name, is reported, not the child
/// that inherited it (which would come first in name order).
#[test]
fn unknown_equipment_is_reported_on_the_blueprint_that_lists_it() {
    assert_eq!(
        load_error(vec![
            ("Zed", with_equipment(bp(None, vec![]), Some(&["Nope"]))),
            ("Alpha", bp(Some("Zed"), vec![])),
        ]),
        r#"blueprint "Zed" is equipped with unknown "Nope""#
    );
}

#[test]
fn unknown_on_hit_effect_is_reported() {
    assert_eq!(
        load_error(vec![
            ("Zed", bp(None, vec![on_hit("Nope")])),
            ("Alpha", bp(Some("Zed"), vec![])),
        ]),
        r#"blueprint "Zed" applies unknown effect "Nope" on hit"#
    );
}

#[test]
fn unknown_skills_are_reported_and_known_ones_spawn_as_ids_and_xp() {
    let skills = crate::assembly::tests::skill_book::book();
    let named = |components| {
        Blueprints::resolve_with(
            BTreeMap::from([("Fencer".to_string(), bp(None, components))]),
            skills.clone(),
        )
    };
    let levels = |name: &str| ComponentDef::Skills(BTreeMap::from([(name.to_string(), 2)]));
    let trains = |name: &str| ComponentDef::Trains(vec![name.to_string()]);
    for bad in [levels("Rapier"), trains("Rapier")] {
        assert_eq!(
            named(vec![bad]).unwrap_err().to_string(),
            r#"blueprint "Fencer" names unknown skill "Rapier""#
        );
    }

    let blueprints = named(vec![levels("Dagger"), trains("Melee")]).unwrap();
    let mut scratch = Scratch::new();
    let fencer = scratch
        .spawn(&blueprints, blueprints.id("Fencer").unwrap())
        .unwrap();
    let reads = scratch.reads();
    let (dagger, melee) = (skills.id("Dagger").unwrap(), skills.id("Melee").unwrap());
    assert_eq!(
        *reads.part::<Skills>(fencer).unwrap(),
        Skills(vec![(dagger, crate::skill::xp_for(2))])
    );
    assert_eq!(*reads.part::<Trains>(fencer).unwrap(), Trains(vec![melee]));
}

fn timed() -> ComponentDef {
    ComponentDef::Duration(Duration(100))
}

#[test]
fn an_on_hit_effect_without_a_duration_is_reported() {
    assert_eq!(
        load_error(vec![
            ("Knife", bp(None, vec![on_hit("Rock")])),
            ("Rock", bp(None, vec![])),
        ]),
        r#"blueprint "Knife" applies effect "Rock" on hit, which has no Duration"#
    );
}

#[test]
fn an_on_hit_effect_may_inherit_its_duration() {
    let raw = BTreeMap::from([
        ("Knife".to_string(), bp(None, vec![on_hit("Cut")])),
        ("Timed".to_string(), bp(None, vec![timed()])),
        ("Cut".to_string(), bp(Some("Timed"), vec![])),
    ]);
    assert!(Blueprints::resolve(raw).is_ok());
}

#[test]
fn equipment_cycles_are_reported() {
    assert_eq!(
        load_error(vec![
            ("A", with_equipment(bp(None, vec![]), Some(&["B"]))),
            ("B", with_equipment(bp(None, vec![]), Some(&["A"]))),
        ]),
        "equipment cycle: A -> B -> A"
    );
}

/// `Holster` only gets `Belt` by inheriting it.
#[test]
fn equipment_cycles_through_inherited_lists_are_reported() {
    assert_eq!(
        load_error(vec![
            ("Base", with_equipment(bp(None, vec![]), Some(&["Belt"]))),
            ("Belt", with_equipment(bp(None, vec![]), Some(&["Holster"]))),
            ("Holster", bp(Some("Base"), vec![])),
        ]),
        "equipment cycle: Belt -> Holster -> Belt"
    );
}

#[test]
fn on_hit_parses_and_is_spawned_with_resolved_ids() {
    let def: Blueprint = ron_options()
        .from_str(r#"(components: [OnHit([(effect: "Cut", chance_bp: 5000)])])"#)
        .unwrap();
    assert_eq!(def.components, [on_hit("Cut")]);

    let blueprints = Blueprints::resolve(BTreeMap::from([
        ("Knife".to_string(), def),
        ("Cut".to_string(), bp(None, vec![timed()])),
    ]))
    .unwrap();
    let mut scratch = Scratch::new();
    let knife = scratch
        .spawn(&blueprints, blueprints.id("Knife").unwrap())
        .unwrap();
    assert_eq!(
        *scratch.reads().part::<OnHit>(knife).unwrap(),
        OnHit(vec![OnHitEntry {
            effect: blueprints.id("Cut").unwrap(),
            chance_bp: 5000,
            on_graze: false,
        }])
    );
}

#[test]
fn equipment_is_spawned_and_attached() {
    let blueprints = crate::testkit::load(&data_dir()).unwrap();
    let mut scratch = Scratch::new();
    let goblin = scratch
        .spawn(&blueprints, blueprints.id("Goblin").unwrap())
        .unwrap();
    // Equipment first, then what it knows: the shove.
    let reads = scratch.reads();
    let attachments = holding::attached(reads, goblin);
    assert_eq!(attachments.len(), 3);
    let has = |e, f: fn(&crate::base::state::EntityView<'_>) -> bool| f(&reads.entity(e).unwrap());
    assert!(has(attachments[0], |v| v.has::<Armor>()));
    assert!(has(attachments[1], |v| v.has::<OnHit>()));
    assert!(has(attachments[2], |v| v.has::<Technique>()));
}

#[test]
fn a_followed_style_is_spawned_attached_and_found() {
    let blueprints = crate::testkit::load(&data_dir()).unwrap();
    let mut scratch = Scratch::new();
    let soldier = scratch
        .spawn(&blueprints, blueprints.id("LoneSoldier").unwrap())
        .unwrap();
    let styles = crate::style::followed(scratch.reads(), soldier);
    assert_eq!(styles.len(), 1);
    assert_eq!(
        scratch.reads().part::<Made>(styles[0]).unwrap().0,
        "SpearAndShield"
    );
}

#[test]
fn missing_directory_is_an_error() {
    assert!(crate::assembly::content::load(&data_dir().join("does-not-exist")).is_err());
}
