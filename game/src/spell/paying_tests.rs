use super::*;
use crate::entity::{Armor, Health};
use crate::state::tests::bare_state;
use crate::testkit::{see_everything, thing};

fn health(state: &GameState, who: Entity) -> i32 {
    state.world.get::<&Health>(who).unwrap().current
}

fn goblin(state: &mut GameState, x: i32) -> Entity {
    thing("goblin").at(x, 1).health(10).hostile().make(state)
}

fn cast_at(state: &mut GameState, spell: Entity, at: (i32, i32)) {
    let player = state.player;
    state.run(Command::from(Cast {
        actor: player,
        spell,
        at,
    }));
}

/// The player with blood magic for Hemomancy and a power-2 bolt of it.
fn blood_mage() -> (GameState, Entity) {
    let mut state = bare_state();
    see_everything(&mut state);
    let player = state.player;
    let _ = state.world.insert_one(
        player,
        BloodCasting {
            school: School::Hemomancy,
            hp_per_power: 2,
            stat: Stat::Willpower,
        },
    );
    let bolt = thing("blood bolt")
        .spell(School::Hemomancy, 6, 2)
        .spell_damage(5, 5)
        .attached_to(player)
        .make(&mut state);
    (state, bolt)
}

#[test]
fn blood_magic_costs_health_and_refuses_what_would_kill() {
    let (mut state, bolt) = blood_mage();
    let player = state.player;
    let target = goblin(&mut state, 3);
    let before = health(&state, player);
    cast_at(&mut state, bolt, (3, 1));
    assert_eq!(health(&state, player), before - 4);
    assert_eq!(health(&state, target), 5);

    let _ = state.world.insert_one(
        player,
        Health {
            current: 4,
            max: 20,
        },
    );
    assert_eq!(
        check_cast(&state, player, bolt, (3, 1)),
        Err("That would kill you.".to_string())
    );
}

/// A carried scroll of a power-4 pyromancy burst.
fn scroll(state: &mut GameState) -> Entity {
    let player = state.player;
    thing("scroll of fireball")
        .item()
        .spell(School::Pyromancy, 6, 4)
        .spell_damage(3, 3)
        .with(Scroll)
        .carried_by(player)
        .make(state)
}

fn learn(state: &mut GameState, levels: &[(&str, u32)]) {
    let book = state.blueprints.skills();
    let mut learned = crate::entity::Skills::default();
    for &(name, level) in levels {
        learned.set(book.id(name).unwrap(), skill::xp_for(level));
    }
    let player = state.player;
    state.world.insert_one(player, learned).unwrap();
}

fn price(state: &GameState, spell: Entity) -> u64 {
    ready_cast(state, state.player, spell).unwrap().costs[0].amount
}

#[test]
fn discipline_skills_ease_their_price_but_never_below_one() {
    let (mut state, _, missile) = super::tests::mage();
    assert_eq!(price(&state, missile), 3);
    learn(&mut state, &[("Channeling", 8)]);
    assert_eq!(price(&state, missile), 1);
    learn(&mut state, &[("Channeling", 20)]);
    assert_eq!(price(&state, missile), 1);

    let (mut state, bolt) = blood_mage();
    assert_eq!(price(&state, bolt), 4);
    learn(&mut state, &[("Bloodletting", 4)]);
    assert_eq!(price(&state, bolt), 3);
    let player = state.player;
    let before = health(&state, player);
    goblin(&mut state, 3);
    cast_at(&mut state, bolt, (3, 1));
    assert_eq!(
        health(&state, player),
        before - 3,
        "the eased price is paid"
    );
}

#[test]
fn scroll_lore_steadies_a_scroll() {
    let mut state = bare_state();
    let player = state.player;
    let fizzle = Fizzle {
        base_bp: 3_000,
        per_armor_bp: 0,
        per_modifier_bp: 0,
        stat: Stat::Willpower,
    };
    state.world.insert_one(player, fizzle).unwrap();
    let scroll = scroll(&mut state);
    assert_eq!(ready_cast(&state, player, scroll).unwrap().fizzle_bp, 3_000);
    learn(&mut state, &[("Scroll lore", 5)]);
    assert_eq!(ready_cast(&state, player, scroll).unwrap().fizzle_bp, 2_000);
}

#[test]
fn paying_for_a_cast_that_counts_trains_the_discipline() {
    let (mut state, _, missile) = super::tests::mage();
    let player = state.player;
    state
        .world
        .insert_one(player, crate::entity::Learner)
        .unwrap();
    let channeling = state.blueprints.skills().id("Channeling").unwrap();
    cast_at(&mut state, missile, (6, 1));
    assert_eq!(
        skill::xp(&state.world, player, channeling),
        0,
        "nobody caught"
    );
    goblin(&mut state, 3);
    cast_at(&mut state, missile, (3, 1));
    assert_eq!(skill::xp(&state.world, player, channeling), skill::BASE_XP);
}

#[test]
fn a_scroll_needs_no_discipline_and_is_used_up() {
    let mut state = bare_state();
    see_everything(&mut state);
    let player = state.player;
    let scroll = scroll(&mut state);
    let target = goblin(&mut state, 3);
    assert_eq!(check_cast(&state, player, scroll, (3, 1)), Ok(()));
    cast_at(&mut state, scroll, (3, 1));
    assert_eq!(health(&state, target), 7);
    assert!(!state.world.contains(scroll));
    assert!(
        state
            .log
            .recent(5)
            .any(|line| line == "The scroll of fireball crumbles to dust.")
    );
}

#[test]
fn a_casters_discipline_never_pays_for_a_scroll() {
    let mut state = bare_state();
    see_everything(&mut state);
    let player = state.player;
    let _ = state.world.insert_one(
        player,
        CooldownCasting {
            school: School::Pyromancy,
            ticks_per_power: 300,
            stat: Stat::Willpower,
        },
    );
    let scroll = scroll(&mut state);
    let listed = crate::view::spells(&state);
    assert_eq!(listed[0].preview.costs.len(), 1);
    assert_eq!(listed[0].preview.costs[0].resource, "scroll");
    cast_at(&mut state, scroll, (3, 1));
    assert!(state.commands.is_empty());
    assert!(
        !state.world.query::<&Recharging>().iter().any(|_| true),
        "nothing recharges"
    );
}

#[test]
fn a_scroll_on_the_floor_or_in_someone_elses_pack_cannot_be_read() {
    let mut state = bare_state();
    let player = state.player;
    let lying = thing("scroll")
        .item()
        .spell(School::Pyromancy, 6, 1)
        .spell_damage(1, 1)
        .with(Scroll)
        .at(2, 1)
        .make(&mut state);
    assert_eq!(
        check_cast(&state, player, lying, (3, 1)),
        Err("You don't know that spell.".to_string())
    );
}

#[test]
fn a_worn_focus_changes_the_cast_and_a_carried_one_does_nothing() {
    let (mut state, bolt) = blood_mage();
    let player = state.player;
    let focus = Focus {
        school: School::Hemomancy,
        range: 2,
        power: -1,
        damage: 1,
    };
    let worn = thing("bone circlet")
        .item()
        .with(focus)
        .equipped_on(player, 0)
        .make(&mut state);
    let ready = ready_cast(&state, player, bolt).unwrap();
    assert_eq!(ready.range, 8);
    assert_eq!(ready.strike.map(Dice::range), Some((6, 6)));
    assert_eq!(ready.costs[0].amount, 2, "one power at 2 HP each");

    crate::equipment::unequip(&mut state, player, worn);
    let ready = ready_cast(&state, player, bolt).unwrap();
    assert_eq!(ready.range, 6);
    assert_eq!(ready.costs[0].amount, 4, "two power at 2 HP each");
}

fn fizzling(state: &mut GameState) {
    let player = state.player;
    let _ = state.world.insert_one(
        player,
        Fizzle {
            base_bp: 0,
            per_armor_bp: 2_500,
            per_modifier_bp: 0,
            stat: Stat::Willpower,
        },
    );
}

#[test]
fn armor_makes_casting_fizzle_and_a_fizzle_still_costs() {
    let (mut state, bolt) = blood_mage();
    let player = state.player;
    fizzling(&mut state);
    assert_eq!(ready_cast(&state, player, bolt).unwrap().fizzle_bp, 0);
    let _ = state.world.insert_one(player, Armor::uniform(2));
    // 3 kinds × 2 points × 25%: certain.
    assert_eq!(ready_cast(&state, player, bolt).unwrap().fizzle_bp, 10_000);
    assert_eq!(crate::view::spells(&state)[0].preview.fizzle_bp, 10_000);

    let target = goblin(&mut state, 3);
    let before = health(&state, player);
    cast_at(&mut state, bolt, (3, 1));
    assert!(
        state
            .log
            .recent(3)
            .any(|line| line == "Your blood bolt fizzles.")
    );
    assert_eq!(health(&state, target), 10);
    assert_eq!(health(&state, player), before - 4, "paid all the same");
}

#[test]
fn without_a_chance_to_fizzle_the_spell_stream_is_untouched() {
    let (mut state, bolt) = blood_mage();
    fizzling(&mut state);
    goblin(&mut state, 3);
    let before = state.rngs.spell.clone();
    cast_at(&mut state, bolt, (3, 1));
    assert_eq!(state.rngs.spell, before);
}
