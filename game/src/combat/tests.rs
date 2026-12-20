use super::*;
use crate::command::Attack;
use crate::command::tests::{BLOW, UNSOURCED};
use crate::entity::{Bleeding, OnHitEntry};
use crate::spawn::Spawn;
use crate::state::MessageLog;
use crate::state::tests::{bare_state, bare_state_seeded};
use crate::testkit::{blank, last_log, sure_hits, thing};

#[test]
fn stat_modifiers_follow_qud() {
    let modifier = |strength| {
        Stats {
            strength,
            agility: 16,
            ..Stats::AVERAGE
        }
        .modifier(Stat::Strength)
    };
    let table: Vec<i32> = [12, 13, 14, 15, 16, 17, 18, 19, 20].map(modifier).to_vec();
    assert_eq!(table, [-2, -2, -1, -1, 0, 0, 1, 1, 2]);
}

/// A fighter with natural 2-4 `Melee` and the given scores.
fn fighter(state: &mut GameState, strength: i32, agility: i32) -> Entity {
    blank().melee(2, 4).stats(strength, agility).make(state)
}

fn knife() -> Spawn {
    thing("knife").weapon(1, 3, Stat::Agility)
}

#[test]
fn bare_hands_add_strength_to_natural_melee() {
    let mut state = bare_state();
    let strong = fighter(&mut state, 20, 10);
    let strike = strike(state.reads(), state.blueprints.skills(), strong).unwrap();
    assert_eq!((strike.range(), strike.weapon), ((4, 6), None));
}

#[test]
fn an_equipped_weapon_replaces_natural_melee_and_uses_its_stat() {
    let mut state = bare_state();
    let nimble = fighter(&mut state, 10, 20);
    let blade = knife().equipped_on(nimble, 2).make(&mut state);

    let strike = strike(state.reads(), state.blueprints.skills(), nimble).unwrap();
    assert_eq!((strike.range(), strike.weapon), ((3, 5), Some(blade)));
    let mut rng = state.rngs.combat.clone();
    for _ in 0..50 {
        let damage = roll_melee(state.reads(), state.blueprints.skills(), &mut rng, nimble)
            .unwrap()
            .amount;
        assert!((3..=5).contains(&damage), "{damage}");
    }
}

#[test]
fn a_carried_weapon_is_not_used() {
    let mut state = bare_state();
    let fighter = fighter(&mut state, 16, 20);
    knife().carried_by(fighter).make(&mut state);
    assert_eq!(
        strike(state.reads(), state.blueprints.skills(), fighter)
            .unwrap()
            .weapon,
        None
    );
}

#[test]
fn a_weak_hit_never_heals() {
    let mut state = bare_state();
    let feeble = fighter(&mut state, 4, 16);
    assert_eq!(
        strike(state.reads(), state.blueprints.skills(), feeble)
            .unwrap()
            .range(),
        (0, 0)
    );
    let mut rng = state.rngs.combat.clone();
    assert_eq!(
        roll_melee(state.reads(), state.blueprints.skills(), &mut rng, feeble)
            .map(|hit| hit.amount),
        Some(0)
    );
}

fn health(state: &GameState, entity: Entity) -> i32 {
    state.part::<Health>(entity).unwrap().current
}

fn armored_dummy(state: &mut GameState, av: i32) -> (Entity, Entity) {
    let dummy = thing("dummy").at(2, 1).health(10).make(state);
    let armor = thing("plate").armor(av).attached_to(dummy).make(state);
    (dummy, armor)
}

fn bleed_on_hit(state: &GameState, chance_bp: u32) -> OnHit {
    OnHit(vec![OnHitEntry {
        effect: state.blueprints.id("Bleeding").unwrap(),
        chance_bp,
        on_graze: false,
    }])
}

/// The player hits for exactly 3 and carries a bleed-on-hit themselves.
fn armed_player(state: &mut GameState, chance_bp: u32) {
    let on_hit = bleed_on_hit(state, chance_bp);
    let player = state.player;
    state
        .world
        .insert(player, (Melee { min: 3, max: 3 }, on_hit))
        .unwrap();
}

fn player_hits(state: &mut GameState, target: Entity) {
    state.run(
        Attack {
            attacker: state.player,
            target,
        }
        .into(),
    );
}

fn bleeds(state: &GameState, entity: Entity) -> usize {
    crate::holding::attached(state.reads(), entity)
        .into_iter()
        .filter(|&attached| state.world.satisfies::<&Bleeding>(attached))
        .count()
}

#[test]
fn a_certain_on_hit_applies_bleeding() {
    let mut state = bare_state();
    let player = state.player;
    sure_hits(&mut state, player);
    let (dummy, _) = armored_dummy(&mut state, 0);
    armed_player(&mut state, 10_000);
    player_hits(&mut state, dummy);
    assert_eq!(bleeds(&state, dummy), 1);
    assert_eq!(last_log(&state), "The dummy starts bleeding.");
}

#[test]
fn a_kill_shot_logs_the_death_and_applies_nothing() {
    let mut state = bare_state();
    let player = state.player;
    sure_hits(&mut state, player);
    let (dummy, _) = armored_dummy(&mut state, 0);
    state.world.get::<&mut Health>(dummy).unwrap().current = 3;
    armed_player(&mut state, 10_000);
    player_hits(&mut state, dummy);
    assert!(!state.world.contains(dummy));
    assert_eq!(last_log(&state), "The dummy dies.");
    assert!(!state.log.recent(10).any(|m| m.contains("bleeding")));
    assert_eq!(state.world.query::<&Bleeding>().iter().count(), 0);
}

#[test]
fn a_zero_chance_on_hit_never_applies() {
    let mut state = bare_state();
    let (dummy, _) = armored_dummy(&mut state, 0);
    state.world.get::<&mut Health>(dummy).unwrap().current = 1000;
    armed_player(&mut state, 0);
    for _ in 0..50 {
        player_hits(&mut state, dummy);
    }
    assert_eq!(bleeds(&state, dummy), 0);
}

#[test]
fn a_hit_fully_absorbed_by_armor_applies_nothing() {
    let mut state = bare_state();
    let (dummy, _) = armored_dummy(&mut state, 3);
    armed_player(&mut state, 10_000);
    player_hits(&mut state, dummy);
    assert_eq!(health(&state, dummy), 10);
    assert_eq!(bleeds(&state, dummy), 0);
}

#[test]
fn on_hit_on_equipment_triggers_for_its_wearers_hits() {
    let mut state = bare_state();
    let player = state.player;
    sure_hits(&mut state, player);
    let (dummy, _) = armored_dummy(&mut state, 0);
    let on_hit = bleed_on_hit(&state, 10_000);
    let player = state.player;
    blank().with(on_hit).attached_to(player).make(&mut state);
    state
        .world
        .insert_one(player, Melee { min: 3, max: 3 })
        .unwrap();
    player_hits(&mut state, dummy);
    assert_eq!(bleeds(&state, dummy), 1);
}

/// Returns the log and how many hits made the dummy bleed.
fn thirty_coin_flip_hits(seed: u64) -> (MessageLog, usize) {
    let mut state = bare_state_seeded(seed);
    let (dummy, _) = armored_dummy(&mut state, 0);
    state.world.get::<&mut Health>(dummy).unwrap().current = 1000;
    armed_player(&mut state, 5_000);
    for _ in 0..30 {
        player_hits(&mut state, dummy);
    }
    (state.log.clone(), bleeds(&state, dummy))
}

#[test]
fn on_hit_outcomes_are_deterministic_per_seed() {
    let (log, applied) = thirty_coin_flip_hits(4);
    assert_eq!(thirty_coin_flip_hits(4), (log, applied));
    assert!(0 < applied && applied < 30, "{applied} of 30 at 50%");
}

#[test]
fn armor_on_an_attachment_reduces_damage() {
    let mut state = bare_state();
    let (dummy, _) = armored_dummy(&mut state, 2);
    state.run(
        Damage {
            target: dummy,
            amount: 5,
            cause: BLOW,
        }
        .into(),
    );
    assert_eq!(health(&state, dummy), 7);
    // Armor shows in the line, not as a lost blow.
    assert!(
        last_log(&state).contains("(2 blocked)"),
        "{}",
        last_log(&state)
    );
    assert_eq!(
        crate::testkit::last_mark(&state).source,
        Some(crate::state::Source::Melee)
    );
}

#[test]
fn fully_absorbed_damage_leaves_health_unchanged() {
    let mut state = bare_state();
    let (dummy, _) = armored_dummy(&mut state, 2);
    state.run(
        Damage {
            target: dummy,
            amount: 2,
            cause: BLOW,
        }
        .into(),
    );
    assert_eq!(health(&state, dummy), 10);
    assert_eq!(last_log(&state), "The dummy's armor absorbs the blow.");
}

#[test]
fn what_a_blow_did_is_an_effect_where_the_player_sees() {
    let mut state = bare_state();
    let (dummy, _) = armored_dummy(&mut state, 2);
    // Out of reach, near enough to see: the blows here are announced, not struck.
    state
        .world
        .insert_one(dummy, crate::entity::Position { x: 5, y: 5 })
        .unwrap();
    state.memory.visible.set(5, 5, true);
    state.run(
        Damage {
            target: dummy,
            amount: 2,
            cause: BLOW,
        }
        .into(),
    );
    let player = state.player;
    announce(&mut state, player, dummy, Outcome::Miss, "");
    let outcome = |kind| Fx::Outcome { at: (5, 5), kind };
    assert_eq!(
        fx::take_fx(&mut state),
        [outcome(fx::Outcome::Absorbed), outcome(fx::Outcome::Miss)]
    );
    state.memory.visible.set(5, 5, false);
    announce(&mut state, player, dummy, Outcome::Graze, "");
    assert!(fx::take_fx(&mut state).is_empty(), "unseen");
}

#[test]
fn armor_does_not_reduce_effect_damage() {
    let mut state = bare_state();
    let (dummy, _) = armored_dummy(&mut state, 2);
    state.run(
        Damage {
            target: dummy,
            amount: 1,
            cause: UNSOURCED,
        }
        .into(),
    );
    assert_eq!(health(&state, dummy), 9);
    assert_eq!(last_log(&state), "The dummy takes 1 damage.");
}

use DamageTypeId as Kind;
const SLASHING: Kind = Kind::SLASHING;
const BLUNT: Kind = Kind::BLUNT;
const PIERCING: Kind = Kind::PIERCING;

fn blow_of(types: &[DamageTypeId]) -> DamageCause {
    DamageCause::Melee {
        attacker: Entity::DANGLING,
        types: DamageTypes::of(types),
        graze: false,
        opened: false,
    }
}

/// Health lost by a 10 HP dummy wearing `pieces` when hit for 5.
fn lost_to(pieces: &[Armor], types: &[DamageTypeId]) -> i32 {
    let mut state = bare_state();
    let dummy = thing("dummy").at(2, 1).health(10).make(&mut state);
    for &piece in pieces {
        thing("piece")
            .with(piece)
            .attached_to(dummy)
            .make(&mut state);
    }
    state.run(
        Damage {
            target: dummy,
            amount: 5,
            cause: blow_of(types),
        }
        .into(),
    );
    10 - health(&state, dummy)
}

fn scaly() -> Armor {
    Armor::only(SLASHING, 3).with(PIERCING, 1)
}

#[test]
fn armor_resists_each_kind_separately() {
    let lost = |kind| lost_to(&[scaly()], &[kind]);
    assert_eq!((lost(SLASHING), lost(BLUNT), lost(PIERCING)), (2, 5, 4));
}

#[test]
fn a_blow_of_several_kinds_goes_through_the_weakest_spot() {
    assert_eq!(lost_to(&[scaly()], &[SLASHING, PIERCING]), 4);
    assert_eq!(lost_to(&[scaly()], &[SLASHING, BLUNT]), 5);
}

#[test]
fn pieces_add_up_per_kind_before_the_weakest_is_chosen() {
    let a = Armor::only(SLASHING, 2);
    let b = Armor::only(PIERCING, 2);
    assert_eq!(lost_to(&[a, b], &[SLASHING, PIERCING]), 3);
    assert_eq!(lost_to(&[a, b], &[SLASHING]), 3);
}

#[test]
fn more_kinds_are_never_worse_than_either_alone() {
    let kinds = |armor: Armor, types: &[DamageTypeId]| armor.against(DamageTypes::of(types));
    for slashing in 0..4 {
        for piercing in 0..4 {
            let armor = Armor::only(SLASHING, slashing).with(PIERCING, piercing);
            let both = kinds(armor, &[SLASHING, PIERCING]);
            assert!(both <= kinds(armor, &[SLASHING]) && both <= kinds(armor, &[PIERCING]));
        }
    }
}

#[test]
fn a_damage_type_only_the_content_lists_is_resisted_by_armor_that_names_it() {
    let table = crate::damage_type::DamageTypeTable::listing(&["Psychic"]);
    let psychic = table.id("Psychic").expect("listed");
    let armor: Armor =
        crate::damage_type::scoped(&table, || ron::from_str("Armor(psychic: 4)").unwrap());
    assert_eq!(armor, Armor::only(psychic, 4));
    assert_eq!(lost_to(&[armor], &[psychic]), 1);
    assert_eq!(lost_to(&[armor], &[SLASHING]), 5, "and no other kind");
    assert_eq!(
        lost_to(&[armor], &[psychic, SLASHING]),
        5,
        "the weakest spot"
    );
}

#[test]
fn damage_types_read_as_a_list_in_data() {
    crate::damage_type::scoped(&crate::damage_type::DamageTypeTable::default(), || {
        let types: DamageTypes = ron::from_str("[Slashing, Piercing]").unwrap();
        assert_eq!(types, DamageTypes::of(&[PIERCING, SLASHING]));
        let again: DamageTypes = ron::from_str(&ron::to_string(&types).unwrap()).unwrap();
        assert_eq!(again, types);
    });
}

#[test]
fn bare_hands_are_blunt_and_a_weapon_brings_its_own_kinds() {
    let mut state = bare_state();
    let brawler = fighter(&mut state, 16, 16);
    assert_eq!(
        strike(state.reads(), state.blueprints.skills(), brawler)
            .unwrap()
            .types,
        DamageTypes::of(&[BLUNT])
    );
    thing("spear")
        .with(Weapon {
            min: 1,
            max: 2,
            stat: Stat::Strength,
            types: DamageTypes::of(&[SLASHING, PIERCING]),
        })
        .equipped_on(brawler, 2)
        .make(&mut state);
    assert_eq!(
        strike(state.reads(), state.blueprints.skills(), brawler)
            .unwrap()
            .types,
        DamageTypes::of(&[SLASHING, PIERCING])
    );
}

#[test]
fn a_real_attack_is_resisted_by_the_weapons_kind() {
    let mut state = bare_state();
    let attacker = fighter(&mut state, 16, 16);
    sure_hits(&mut state, attacker);
    let target = thing("dummy").at(2, 1).health(100).make(&mut state);
    thing("plate")
        .with(Armor::only(BLUNT, 3))
        .attached_to(target)
        .make(&mut state);
    state
        .world
        .insert_one(attacker, Melee { min: 4, max: 4 })
        .unwrap();
    state.run(Attack { attacker, target }.into());
    assert_eq!(health(&state, target), 99);
}

#[test]
fn preview_is_pure_and_matches_the_next_real_attack() {
    let mut state = bare_state();
    let player = state.player;
    sure_hits(&mut state, player);
    let (dummy, _) = armored_dummy(&mut state, 1);
    state.world.get::<&mut Health>(dummy).unwrap().current = 1000;
    state
        .world
        .insert_one(state.player, Melee { min: 1, max: 20 })
        .unwrap();

    for _ in 0..20 {
        let rng_before = state.rngs.clone();
        let log_before = state.log.clone();
        let entities_before = state.world.len();
        let health_before = health(&state, dummy);

        let preview = preview_damage(&state, state.player, dummy).expect("player can attack");

        assert_eq!(state.rngs, rng_before);
        assert_eq!(state.log, log_before);
        assert!(state.commands.is_empty());
        assert_eq!(state.world.len(), entities_before);
        assert_eq!(health(&state, dummy), health_before);

        state.run(
            Attack {
                attacker: state.player,
                target: dummy,
            }
            .into(),
        );
        assert_eq!(health_before - health(&state, dummy), preview);
    }
}

#[test]
fn a_leaning_phase_strengthens_its_element_for_anyone_and_the_preview_agrees() {
    let mut state = bare_state();
    state.place = crate::dive::Place::Floor {
        dungeon: "Test".into(),
        phase: "Embers".into(),
        dive: 1,
        floor: 1,
    };
    let player = state.player;
    let goblin = thing("goblin").health(1000).at(2, 1).make(&mut state);
    state.world.get::<&mut Health>(player).unwrap().current = 1000;
    for (from, to) in [(goblin, player), (player, goblin)] {
        for (types, taken) in [(&[DamageTypeId::FIRE][..], 15), (&[DamageTypeId::COLD], 10)] {
            let before = health(&state, to);
            state.run(
                Damage {
                    target: to,
                    amount: 10,
                    cause: DamageCause::Melee {
                        attacker: from,
                        types: DamageTypes::of(types),
                        graze: false,
                        opened: false,
                    },
                }
                .into(),
            );
            assert_eq!(before - health(&state, to), taken, "{types:?}");
        }
    }

    sure_hits(&mut state, player);
    thing("brand")
        .with(Weapon {
            min: 1,
            max: 20,
            stat: Stat::Strength,
            types: DamageTypes::single(DamageTypeId::FIRE),
        })
        .equipped_on(player, 0)
        .make(&mut state);
    for _ in 0..10 {
        let before = health(&state, goblin);
        let preview = preview_damage(&state, player, goblin).unwrap();
        state.run(
            Attack {
                attacker: player,
                target: goblin,
            }
            .into(),
        );
        assert_eq!(before - health(&state, goblin), preview);
    }
}

#[test]
fn preview_needs_melee_and_health() {
    let mut state = bare_state();
    let rock = thing("rock").make(&mut state);
    assert_eq!(preview_damage(&state, state.player, rock), None);
    assert_eq!(preview_damage(&state, rock, state.player), None);
}
