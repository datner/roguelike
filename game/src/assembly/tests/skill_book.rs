use crate::base::blow::{CERTAIN, Dice, Odds, Outcome};
use crate::base::blueprint::BlueprintError;
use crate::base::components::Stat;
use crate::base::components::{Name, School, Spell, SpellDamage};
use crate::base::damage_type::DamageTypeId;
use crate::base::entity::{
    Area, Body, Chain, Delay, EquippedOn, Familiarity, Learner, PartKind, Shape, Skills, Spark,
    Summon, Trains, Weapon,
};
use crate::base::equipment::equipped;
use crate::base::fx;
use crate::base::grammar::{Subject, capitalize};
use crate::base::health::Health;
use crate::base::resolve::{Mutate, Resolve};
use crate::base::skill::Launch;
use crate::base::skill::{Domain, SkillId};
use crate::base::skill_book::*;
use crate::base::state::GameState;
use crate::base::state::Reads;
use crate::command::Attack;
use crate::damage_type::DamageTypeTable;
use crate::testkit::bare_state;
use crate::testkit::{sure_hits, thing};
use hecs::Entity;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn def(name: &str, domain: Domain, weight: u32) -> SkillDef {
    SkillDef {
        name: name.to_string(),
        domain,
        weight,
    }
}

/// The core skills plus Dagger, weighted as in `data/skills.ron`.
pub(crate) fn book() -> SkillBook {
    SkillBook::new(vec![
        def("Melee", Domain::Martial, 1),
        def("Unarmed", Domain::Martial, 3),
        def("Pierce", Domain::Martial, 2),
        def("Slash", Domain::Martial, 2),
        def("Blunt", Domain::Martial, 2),
        def("Dagger", Domain::Martial, 3),
        def("Dodge", Domain::Defence, 1),
        def("Poise", Domain::Defence, 1),
        def("Deflection", Domain::Defence, 1),
        def("Shield", Domain::Defence, 1),
        def("Toughness", Domain::Defence, 1),
        def("Recovery", Domain::Defence, 1),
        def("One-handed", Domain::Martial, 1),
        def("Empty offhand", Domain::Martial, 1),
        def("Thrown", Domain::Martial, 1),
        def("Archery", Domain::Martial, 1),
        def("Bow", Domain::Martial, 3),
        def("Magic", Domain::Magic, 1),
        def("Pyromancy", Domain::Magic, 3),
        def("Arcane", Domain::Magic, 3),
        def("Hemomancy", Domain::Magic, 3),
        def("Bolt", Domain::Magic, 2),
        def("Burst", Domain::Magic, 2),
        def("Cone", Domain::Magic, 2),
        def("Beam", Domain::Magic, 2),
        def("Nova", Domain::Magic, 2),
        def("Chain", Domain::Magic, 2),
        def("Rune", Domain::Magic, 2),
        def("Summoning", Domain::Magic, 2),
        def("Beast lore", Domain::Lore, 1),
        def("Channeling", Domain::Magic, 1),
        def("Bloodletting", Domain::Magic, 1),
        def("Scroll lore", Domain::Magic, 1),
        def("Arcana", Domain::Lore, 1),
        def("Scavenging", Domain::Craft, 1),
        def("Short bow", Domain::Martial, 0),
    ])
    .unwrap()
}

#[test]
fn levels_follow_the_curve() {
    assert_eq!(level(0), 0);
    assert_eq!(level(49), 0);
    assert_eq!(level(50), 1);
    assert_eq!(level(199), 1);
    assert_eq!(level(200), 2);
    assert_eq!(level(u32::MAX), MAX_LEVEL);
}

#[test]
fn a_name_listed_twice_or_a_missing_core_skill_fails() {
    let mut defs = book().defs;
    defs.push(def("Dagger", Domain::Martial, 1));
    assert!(matches!(
        SkillBook::new(defs),
        Err(BlueprintError::DuplicateSkill(name)) if name == "Dagger"
    ));
    let defs = vec![def("Melee", Domain::Martial, 1)];
    assert!(matches!(
        SkillBook::new(defs),
        Err(BlueprintError::MissingSkill(name)) if name == "Unarmed"
    ));
}

fn id(state: &GameState, name: &str) -> SkillId {
    state.blueprints.skills().id(name).unwrap()
}

/// Sets `creature`'s levels by skill name.
fn learn(state: &mut GameState, creature: Entity, levels: &[(&str, u32)]) {
    let mut skills = Skills::default();
    for &(name, level) in levels {
        skills.set(id(state, name), xp_for(level));
    }
    state.give(creature, skills);
}

fn goblin(state: &mut GameState, x: i32) -> Entity {
    thing("goblin").health(50).hostile().at(x, 1).make(state)
}

fn knife(state: &mut GameState, owner: Entity) -> Entity {
    let dagger = id(state, "Dagger");
    thing("knife")
        .weapon(1, 3, Stat::Agility)
        .with(Trains(vec![dagger]))
        .equipped_on(owner, 2)
        .make(state)
}

fn names(state: &GameState, skills: &[SkillId]) -> Vec<String> {
    let book = state.blueprints.skills();
    skills
        .iter()
        .map(|&id| book.get(id).unwrap().name.clone())
        .collect()
}

fn player_strike(state: &GameState) -> Dice {
    crate::combat::strike(state.reads(), state.blueprints.skills(), state.player).unwrap()
}

#[test]
fn a_strike_uses_melee_the_tool_and_its_kinds_of_damage() {
    let mut state = bare_state();
    let bare = player_strike(&state);
    let used = melee(
        state.reads(),
        state.blueprints.skills(),
        state.player,
        &bare,
    );
    assert_eq!(names(&state, &used), ["Melee", "Unarmed", "Blunt"]);

    let player = state.player;
    knife(&mut state, player);
    let armed = player_strike(&state);
    let used = melee(
        state.reads(),
        state.blueprints.skills(),
        state.player,
        &armed,
    );
    assert_eq!(
        names(&state, &used),
        ["Melee", "Slash", "Dagger", "One-handed", "Empty offhand"]
    );

    // Something in the other hand: still one-handed, no longer empty.
    thing("buckler").equipped_on(player, 3).make(&mut state);
    let used = melee(state.reads(), state.blueprints.skills(), player, &armed);
    assert_eq!(
        names(&state, &used),
        ["Melee", "Slash", "Dagger", "One-handed"]
    );
}

#[test]
fn the_level_at_an_action_is_the_weighted_average() {
    let mut state = bare_state();
    let player = state.player;
    knife(&mut state, player);
    // Melee 8 (weight 1), Slash 0 (2), Dagger 4 (3), One-handed 6 (1),
    // Empty offhand 0 (1): (8 + 0 + 12 + 6 + 0) / 8 = 3, rounded down.
    learn(
        &mut state,
        player,
        &[("Melee", 8), ("Dagger", 4), ("One-handed", 6)],
    );
    assert_eq!(player_strike(&state).level, 3);
}

#[test]
fn every_four_levels_add_a_point_of_damage_and_the_preview_agrees() {
    let mut state = bare_state();
    let player = state.player;
    sure_hits(&mut state, player);
    let target = goblin(&mut state, 2);
    let base = player_strike(&state).range();
    let player = state.player;
    learn(
        &mut state,
        player,
        &[("Melee", 9), ("Unarmed", 9), ("Blunt", 9)],
    );
    let skilled = player_strike(&state);
    assert_eq!(skilled.level, 9);
    assert_eq!(skilled.range(), (base.0 + 2, base.1 + 2));

    let preview = crate::combat::preview_damage(&state, player, target).unwrap();
    let before = state.part::<Health>(target).unwrap().current;
    state.run(
        Attack {
            attacker: player,
            target,
        }
        .into(),
    );
    let after = state.part::<Health>(target).unwrap().current;
    assert_eq!(before - after, preview);
}

#[test]
fn hitting_an_enemy_trains_every_skill_used_less_each_time() {
    let mut state = bare_state();
    let player = state.player;
    sure_hits(&mut state, player);
    state.give(player, Learner);
    let target = goblin(&mut state, 2);
    let attack = Attack {
        attacker: player,
        target,
    }
    .into();
    state.run(attack);
    for skill in ["Melee", "Unarmed", "Blunt"] {
        assert_eq!(
            xp(state.reads(), player, id(&state, skill)),
            BASE_XP,
            "{skill}"
        );
    }
    assert_eq!(xp(state.reads(), player, id(&state, "Dagger")), 0);

    // The second goblin teaches 10 / 11 of the first.
    state.run(attack);
    let melee = id(&state, "Melee");
    assert_eq!(
        xp(state.reads(), player, melee),
        BASE_XP + BASE_XP * 10 / 11
    );

    // Something new teaches in full again.
    let rat = thing("rat").health(50).hostile().at(1, 2).make(&mut state);
    state.run(
        Attack {
            attacker: player,
            target: rat,
        }
        .into(),
    );
    assert_eq!(
        xp(state.reads(), player, melee),
        2 * BASE_XP + BASE_XP * 10 / 11
    );
}

#[test]
fn only_a_learner_hitting_an_enemy_trains() {
    let mut state = bare_state();
    let player = state.player;
    let friend = thing("friend").health(50).at(2, 1).make(&mut state);
    state.give(player, Learner);
    state.run(
        Attack {
            attacker: player,
            target: friend,
        }
        .into(),
    );
    assert!(state.part::<Skills>(player).is_none());

    let goblin = goblin(&mut state, 1);
    state.run(
        Attack {
            attacker: goblin,
            target: player,
        }
        .into(),
    );
    assert!(state.part::<Skills>(goblin).is_none());
}

#[test]
fn a_level_gained_is_logged() {
    let mut state = bare_state();
    let player = state.player;
    state.give(player, Learner);
    let mut skills = Skills::default();
    skills.set(id(&state, "Unarmed"), xp_for(1) - 1);
    state.give(player, skills);
    let target = goblin(&mut state, 2);
    state.run(
        Attack {
            attacker: player,
            target,
        }
        .into(),
    );
    assert!(
        state
            .log
            .recent(5)
            .any(|line| line == "Your unarmed skill rises to 1."),
    );
}

#[test]
fn a_players_rise_pushes_one_grew_a_creatures_none() {
    let mut state = bare_state();
    let player = state.player;
    let at = {
        let p = state.part::<crate::base::entity::Position>(player).unwrap();
        (p.x, p.y)
    };
    state.memory.visible.set(at.0, at.1, true);
    state.fx.clear();
    let (unarmed, blunt) = (id(&state, "Unarmed"), id(&state, "Blunt"));
    gain(
        &mut state,
        player,
        &[(unarmed, xp_for(2)), (blunt, xp_for(1))],
    );
    let grew: Vec<_> = state
        .fx
        .iter()
        .filter_map(|fx| match fx {
            crate::base::fx::Fx::Grew { at, skill, level } => Some((*at, skill.clone(), *level)),
            _ => None,
        })
        .collect();
    assert_eq!(
        grew,
        vec![(at, "unarmed".to_string(), 2), (at, "blunt".to_string(), 1)]
    );
    let (_, _, kind) = state.log.recent_with_kind(1).next().unwrap();
    assert_eq!(kind, crate::base::state::LineKind::Growth);

    state.fx.clear();
    let short_bow = id(&state, "Short bow");
    gain(&mut state, player, &[(short_bow, xp_for(1))]);
    assert!(state.fx.is_empty(), "a weightless skill rises unseen");
    let (line, _, kind) = state.log.recent_with_kind(1).next().unwrap();
    assert!(line.contains("short bow"));
    assert_eq!(kind, crate::base::state::LineKind::Growth);

    let goblin = goblin(&mut state, 2);
    gain(&mut state, goblin, &[(unarmed, xp_for(2))]);
    assert!(state.fx.is_empty());
}

#[test]
fn a_blows_line_is_an_event_and_a_loaded_log_is_all_events() {
    let mut log = crate::base::state::MessageLog::default();
    log.push("You hit.");
    log.push_kind(
        "Your dodge skill rises to 2.",
        crate::base::state::LineKind::Growth,
    );
    let kinds: Vec<_> = log.recent_with_kind(2).map(|l| l.2).collect();
    assert_eq!(
        kinds,
        [
            crate::base::state::LineKind::Growth,
            crate::base::state::LineKind::Event
        ]
    );
    let saved = ron::to_string(&log).unwrap();
    let loaded: crate::base::state::MessageLog = ron::from_str(&saved).unwrap();
    assert!(
        loaded
            .recent_with_kind(5)
            .all(|l| l.2 == crate::base::state::LineKind::Event)
    );
}

#[test]
fn the_data_file_loads() {
    let book = crate::content::table::<SkillBook>(&crate::testkit::data()).unwrap();
    assert!(book.core.is_some());
    assert!(book.id("Dagger").is_some());
}

fn spark_state(seed: u64) -> GameState {
    let mut state = crate::testkit::bare_state_seeded(seed);
    crate::testkit::see_everything(&mut state);
    state
}

fn spawn(state: &mut GameState, name: &str, at: (i32, i32)) -> Entity {
    state
        .spawn(crate::base::spawn::Spawn::blueprint(name).at(at.0, at.1))
        .unwrap()
}

/// A learner facing `foes` goblins of its own blueprint: its odds against
/// one are even, against four fourfold (the cap).
fn facing(state: &mut GameState, foes: i32) -> Entity {
    let learner = spawn(state, "Goblin", (1, 1));
    state.give(learner, Learner);
    state.give(learner, Spark::new());
    for x in 2..2 + foes {
        spawn(state, "Goblin", (x, 1));
    }
    learner
}

/// Whether a spark fired, and the domain it is for; takes it off the
/// queue, since nothing drains one in these tests.
fn fired(state: &mut GameState) -> Option<Domain> {
    let mut fired = None;
    state.commands.retain(|command| match command {
        crate::base::command::Command::Spark { domain, .. } => {
            fired = Some(*domain);
            false
        }
        _ => true,
    });
    fired
}

/// Uses `Melee` against the player at `BASE_XP` a use until `sparks` have
/// fired, and gives the uses between sparks. Repetition's decay is not
/// what this meters, so familiarity starts fresh each use.
fn gaps(state: &mut GameState, learner: Entity, sparks: usize) -> Vec<u32> {
    let melee = id(state, "Melee");
    let subject = state.player;
    let mut gaps = Vec::new();
    let mut uses = 0;
    while gaps.len() < sparks && uses < 200 {
        uses += 1;
        state.forget::<Familiarity>(learner);
        train(state, learner, &[melee], subject, BASE_XP);
        if fired(state).is_some() {
            gaps.push(uses);
            uses = 0;
        }
    }
    gaps
}

#[test]
fn equal_odds_fill_a_meter_in_threshold_over_base_xp_uses() {
    let expected = SPARK_THRESHOLD / BASE_XP;
    let mut state = spark_state(1);
    let learner = facing(&mut state, 1);
    let melee = id(&state, "Melee");
    state.forget::<Familiarity>(learner);
    let mut uses = 1;
    while fired(&mut state).is_none() && uses < 100 {
        state.forget::<Familiarity>(learner);
        let player = state.player;
        train(&mut state, learner, &[melee], player, BASE_XP);
        if let Some(domain) = fired(&mut state) {
            assert_eq!(domain, Domain::Martial, "Melee is a martial skill");
            break;
        }
        uses += 1;
    }
    assert_eq!(uses, expected, "the first meter is the plain threshold");

    let gaps = gaps(&mut state, learner, 20);
    assert_eq!(gaps.len(), 20);
    let total: u32 = gaps.iter().sum();
    let mean = f64::from(total) / gaps.len() as f64;
    let expected = f64::from(expected);
    assert!(
        (mean - expected).abs() <= expected * 0.2,
        "mean {mean} uses against {expected}"
    );
}

#[test]
fn four_times_the_odds_fill_it_in_a_quarter_of_the_uses() {
    let mut state = spark_state(1);
    let learner = facing(&mut state, 4);
    let gaps = gaps(&mut state, learner, 20);
    let mean = f64::from(gaps.iter().sum::<u32>()) / gaps.len() as f64;
    let expected = f64::from(SPARK_THRESHOLD) / f64::from(4 * BASE_XP);
    // The carried leftover and the whole-use rounding keep single gaps off the mean.
    assert!(
        (mean - expected).abs() <= expected * 0.3,
        "the cap is four times the charge: mean {mean} uses against {expected}"
    );
}

#[test]
fn a_lesson_and_a_craft_charge_nothing() {
    let mut state = spark_state(1);
    let learner = facing(&mut state, 1);
    let melee = id(&state, "Melee");
    // A lesson, and a craft's own growth: no stakes, no charge.
    gain(&mut state, learner, &[(melee, xp_for(2))]);
    let player = state.player;
    grow(&mut state, learner, &[melee], player, BASE_XP);
    {
        let spark = state.part::<Spark>(learner).unwrap();
        assert_eq!(spark.charge, 0);
        assert!(spark.by_domain.is_empty());
    }
    assert!(fired(&mut state).is_none());
}

#[test]
fn two_seeds_never_differ_by_more_than_the_band() {
    // The band's width in uses, plus one for the use a leftover rounds up.
    let band = (SPARK_THRESHOLD * 2 / 5).div_ceil(BASE_XP) + 1;
    let mut one = spark_state(1);
    let learner = facing(&mut one, 1);
    let a = gaps(&mut one, learner, 12);
    let mut two = spark_state(2);
    let learner = facing(&mut two, 1);
    let b = gaps(&mut two, learner, 12);
    for (a, b) in a.iter().zip(&b) {
        assert!(
            a.abs_diff(*b) <= band,
            "seed 1 waits {a}, seed 2 waits {b}, band {band}"
        );
    }
}

#[test]
fn replaying_a_seed_gives_the_same_sparks() {
    let run = |seed: u64| {
        let mut state = spark_state(seed);
        let learner = facing(&mut state, 1);
        gaps(&mut state, learner, 12)
    };
    assert_eq!(run(7), run(7));
    assert_ne!(run(7), run(8), "a seed still decides the luck");
}
