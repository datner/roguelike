use super::*;
use crate::entity::{Armor, Binding, Health};
use crate::input::PlayerAction;
use crate::state::Reads;
use crate::state::tests::bare_state;
use crate::testkit::{last_log, see_everything, thing};
use crate::time::Tick;
use crate::verbs::Die;
use crate::view::ItemRef;

const TICKS_PER_POWER: u64 = 300;

/// A bare room with the player knowing a pyromancy spell of `power` 2
/// (range 6, 3 damage) under the cooldown discipline.
fn caster() -> (GameState, Entity) {
    let mut state = bare_state();
    see_everything(&mut state);
    let player = state.player;
    let _ = state.world.insert_one(
        player,
        CooldownCasting {
            school: School::Pyromancy,
            ticks_per_power: TICKS_PER_POWER,
            stat: Stat::Willpower,
        },
    );
    let spell = thing("firebolt")
        .spell(School::Pyromancy, 6, 2)
        .spell_damage(3, 3)
        .attached_to(player)
        .make(&mut state);
    (state, spell)
}

fn goblin(state: &mut GameState, x: i32) -> Entity {
    thing("goblin").at(x, 1).health(10).hostile().make(state)
}

fn health(state: &GameState, who: Entity) -> i32 {
    state.part::<Health>(who).unwrap().current
}

fn cast_at(state: &mut GameState, spell: Entity, at: (i32, i32)) {
    let player = state.player;
    state.run(Command::from(Cast {
        actor: player,
        spell,
        at,
    }));
}

fn skill_names(state: &GameState, spell: Entity) -> Vec<String> {
    let book = state.blueprints.skills();
    skill::cast(state.reads(), book, spell)
        .into_iter()
        .map(|id| book.get(id).unwrap().name.clone())
        .collect()
}

#[test]
fn fire_burns_tall_grass_to_floor() {
    let mut state = crate::state::tests::bare_state();
    state.map.set(3, 1, Tile::Grass);
    state.map.set(4, 1, Tile::Grass);
    state.run(Command::UpdateFov);
    burn_grass(&mut state, &[(3, 1), (5, 1)]);
    assert_eq!(state.map.get(3, 1), Some(&Tile::Floor));
    assert_eq!(state.map.get(4, 1), Some(&Tile::Grass), "outside the area");
}

#[test]
fn a_cast_uses_magic_its_school_and_its_form() {
    let (mut state, bolt) = caster();
    assert_eq!(skill_names(&state, bolt), ["Magic", "Pyromancy", "Bolt"]);
    let ball = thing("fireball")
        .spell(School::Pyromancy, 6, 2)
        .spell_damage(1, 1)
        .area(Shape::Burst { radius: 1 }, Hits::All, 0)
        .make(&mut state);
    assert_eq!(skill_names(&state, ball), ["Magic", "Pyromancy", "Burst"]);
    let lance = thing("lance")
        .spell(School::Arcane, 6, 2)
        .spell_damage(1, 1)
        .with(Chain { jumps: 1, reach: 2 })
        .make(&mut state);
    assert_eq!(
        skill_names(&state, lance),
        ["Magic", "Arcane", "Bolt", "Chain"]
    );
}

#[test]
fn skill_strengthens_and_steadies_a_cast() {
    let (mut state, bolt) = caster();
    let player = state.player;
    let fizzle = Fizzle {
        base_bp: 3_000,
        per_armor_bp: 0,
        per_modifier_bp: 0,
        stat: Stat::Willpower,
    };
    state.world.insert_one(player, fizzle).unwrap();
    let before = ready_cast(&state, player, bolt).unwrap();
    let book = state.blueprints.skills();
    let mut learned = crate::entity::Skills::default();
    for name in ["Magic", "Pyromancy", "Bolt"] {
        learned.set(book.id(name).unwrap(), skill::xp_for(8));
    }
    state.world.insert_one(player, learned).unwrap();
    let after = ready_cast(&state, player, bolt).unwrap();
    let (low, high) = before.strike.unwrap().range();
    assert_eq!(after.strike.unwrap().range(), (low + 2, high + 2));
    assert_eq!(
        (before.fizzle_bp, after.fizzle_bp),
        (3_000, 3_000 - 8 * 200)
    );
}

#[test]
fn a_cast_that_catches_an_enemy_trains_and_one_that_catches_none_does_not() {
    let (mut state, bolt) = caster();
    let player = state.player;
    state
        .world
        .insert_one(player, crate::entity::Learner)
        .unwrap();
    let magic = state.blueprints.skills().id("Magic").unwrap();
    cast_at(&mut state, bolt, (5, 1));
    assert_eq!(skill::xp(state.reads(), player, magic), 0);

    state.now = Tick(10_000);
    goblin(&mut state, 4);
    cast_at(&mut state, bolt, (4, 1));
    assert_eq!(skill::xp(state.reads(), player, magic), skill::BASE_XP);
}

#[test]
fn a_bolt_hits_the_first_creature_on_the_line() {
    let (mut state, spell) = caster();
    let near = goblin(&mut state, 3);
    let far = goblin(&mut state, 5);
    cast_at(&mut state, spell, (5, 1));
    assert_eq!(health(&state, near), 7);
    assert_eq!(health(&state, far), 10);
    assert_eq!(
        crate::testkit::last_mark(&state).source,
        Some(crate::state::Source::Spell)
    );
}

#[test]
fn spell_damage_is_untyped_so_armor_does_not_resist_it() {
    let (mut state, spell) = caster();
    let target = thing("goblin")
        .at(3, 1)
        .health(10)
        .armor(5)
        .hostile()
        .make(&mut state);
    assert_eq!(Armor::uniform(5).against(DamageTypes::default()), 0);
    cast_at(&mut state, spell, (3, 1));
    assert_eq!(health(&state, target), 7);
}

#[test]
fn a_spell_into_an_opening_pays_and_spends_it_and_the_next_cast_does_not() {
    let (mut state, spell) = caster();
    let target = goblin(&mut state, 3);
    crate::testkit::open(&mut state, target);
    let shot = crate::aim::Shot::Cast(crate::view::ItemRef::of(state.reads(), spell).unwrap());
    let preview = crate::aim::aim(&state, shot, (3, 1))
        .unwrap()
        .target
        .and_then(|target| target.opening);
    let pct = crate::testkit::OPEN_PCT;
    assert_eq!(
        preview,
        Some(crate::aim::Opening::Open {
            pays: vec!["firebolt".to_string()],
            pct
        })
    );
    cast_at(&mut state, spell, (3, 1));
    let pct = i32::try_from(pct).unwrap();
    assert_eq!(health(&state, target), 10 - 3 * (100 + pct) / 100);
    assert!(!crate::effect::is_open(state.reads(), target, state.now));

    let before = health(&state, target);
    let _ = state.world.remove_one::<Recharging>(spell);
    assert_eq!(
        crate::aim::aim(&state, shot, (3, 1))
            .unwrap()
            .target
            .and_then(|target| target.opening),
        Some(crate::aim::Opening::Shut)
    );
    cast_at(&mut state, spell, (3, 1));
    assert_eq!(health(&state, target), before - 3);
}

/// A bare room with the real content and the real arcane lance, cast
/// under a cooldown discipline of the test's own.
fn real_lance() -> (GameState, Entity) {
    let blueprints = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
    let mut state = crate::state::tests::bare_state_with(blueprints);
    see_everything(&mut state);
    let player = state.player;
    let _ = state.world.insert_one(
        player,
        CooldownCasting {
            school: School::Arcane,
            ticks_per_power: TICKS_PER_POWER,
            stat: Stat::Willpower,
        },
    );
    let id = state.blueprints.id("ArcaneLance").unwrap();
    let lance = state
        .spawn(crate::spawn::Spawn::id(id).attached_to(player))
        .unwrap();
    (state, lance)
}

fn sturdy(state: &mut GameState, x: i32) -> Entity {
    thing("ogre").at(x, 1).health(100).hostile().make(state)
}

#[test]
fn a_lance_through_two_creatures_leaves_both_open() {
    let (mut state, lance) = real_lance();
    let near = sturdy(&mut state, 3);
    let far = sturdy(&mut state, 5);
    let aside = thing("bystander")
        .at(3, 2)
        .health(100)
        .hostile()
        .make(&mut state);
    cast_at(&mut state, lance, (2, 1));
    let now = state.now;
    assert!(crate::effect::is_open(state.reads(), near, now));
    assert!(crate::effect::is_open(state.reads(), far, now));
    assert!(!crate::effect::is_open(state.reads(), aside, now));
}

#[test]
fn a_lance_into_an_opening_pays_it_then_opens_the_creature_again() {
    let (mut state, lance) = real_lance();
    let target = sturdy(&mut state, 3);
    let old = crate::testkit::open(&mut state, target);
    let min = state.part::<SpellDamage>(lance).unwrap().min;
    cast_at(&mut state, lance, (2, 1));
    let pct = i32::try_from(crate::testkit::OPEN_PCT).unwrap();
    assert!(
        100 - health(&state, target) >= min * (100 + pct) / 100,
        "the old opening paid its bonus"
    );
    let now = state.now;
    let open = crate::effect::openings(state.reads(), target, now);
    assert_eq!(open.len(), 1);
    assert_ne!(open[0], old, "the old opening was spent and a new one made");
}

#[test]
fn an_elemental_spell_is_resisted_by_its_element_alone() {
    use crate::entity::DamageTypeId;
    let (mut state, spell) = caster();
    let _ = state.world.insert_one(
        spell,
        SpellDamage {
            min: 3,
            max: 3,
            types: DamageTypes::single(DamageTypeId::FIRE),
        },
    );
    let plated = thing("goblin")
        .at(3, 1)
        .health(10)
        .armor(5)
        .hostile()
        .make(&mut state);
    cast_at(&mut state, spell, (3, 1));
    assert_eq!(health(&state, plated), 7, "plate does not stop fire");

    let _ = state.world.remove_one::<Recharging>(spell);
    let _ = state
        .world
        .insert_one(plated, Armor::only(DamageTypeId::FIRE, 2));
    let aimed = crate::aim::aim(
        &state,
        crate::aim::Shot::Cast(crate::view::ItemRef::of(state.reads(), spell).unwrap()),
        (3, 1),
    )
    .unwrap();
    assert_eq!(
        aimed.hit.damage,
        (1, 1),
        "the preview takes the resistance off"
    );
    cast_at(&mut state, spell, (3, 1));
    assert_eq!(health(&state, plated), 6);
}

#[test]
fn casting_recharges_the_spell_for_power_times_the_rate() {
    let (mut state, spell) = caster();
    goblin(&mut state, 3);
    let before = state.now;
    cast_at(&mut state, spell, (3, 1));
    let recharging = *state.part::<Recharging>(spell).unwrap();
    assert_eq!(recharging.0.start, before);
    assert_eq!(recharging.0.duration, 2 * TICKS_PER_POWER);
}

#[test]
fn a_recharging_spell_is_refused_until_the_timestamps_say_otherwise() {
    let (mut state, spell) = caster();
    let target = goblin(&mut state, 3);
    let player = state.player;
    cast_at(&mut state, spell, (3, 1));
    assert_eq!(health(&state, target), 7);

    assert_eq!(
        check_cast(&state, player, spell, (3, 1)),
        Err("Your firebolt is not ready.".to_string())
    );
    cast_at(&mut state, spell, (3, 1));
    assert_eq!(health(&state, target), 7, "a refused cast changes nothing");

    state.now = state.now.after(2 * TICKS_PER_POWER);
    assert_eq!(check_cast(&state, player, spell, (3, 1)), Ok(()));
    cast_at(&mut state, spell, (3, 1));
    assert_eq!(health(&state, target), 4);
}

#[test]
fn a_spell_without_a_discipline_for_its_school_cannot_be_cast() {
    let (mut state, spell) = caster();
    let player = state.player;
    let _ = state.world.remove_one::<CooldownCasting>(player);
    assert_eq!(
        check_cast(&state, player, spell, (3, 1)),
        Err("You have no way to cast that.".to_string())
    );
}

#[test]
fn only_known_spells_can_be_cast() {
    let (mut state, _) = caster();
    let player = state.player;
    let stray = thing("firebolt")
        .spell(School::Pyromancy, 6, 2)
        .spell_damage(3, 3)
        .make(&mut state);
    assert_eq!(
        check_cast(&state, player, stray, (3, 1)),
        Err("You don't know that spell.".to_string())
    );
}

#[test]
fn out_of_range_and_unseen_targets_are_refused() {
    let (mut state, spell) = caster();
    let player = state.player;
    assert_eq!(
        check_cast(&state, player, spell, (9, 1)),
        Err("That is out of range.".to_string())
    );
    state.memory.visible.set(4, 1, false);
    assert_eq!(
        check_cast(&state, player, spell, (4, 1)),
        Err("You can't see that spot.".to_string())
    );
}

#[test]
fn a_bolt_that_hits_nothing_still_costs_the_recharge() {
    let (mut state, spell) = caster();
    cast_at(&mut state, spell, (4, 1));
    assert!(state.world.get::<&Recharging>(spell).is_ok());
    assert!(last_log(&state).starts_with("You cast firebolt"));
}

#[test]
fn the_player_casts_through_an_action() {
    let (mut state, spell) = caster();
    let target = goblin(&mut state, 3);
    let item = ItemRef::of(state.reads(), spell).unwrap();
    crate::time::take_turn(
        &mut state,
        PlayerAction::Cast {
            spell: item,
            at: (3, 1),
        },
    );
    assert_eq!(health(&state, target), 7);
}

#[test]
fn the_spell_list_shows_the_price_then_why_it_is_blocked() {
    let (mut state, spell) = caster();
    let listed = crate::view::spells(&state);
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].name.as_str(), listed[0].range, listed[0].damage),
        ("firebolt", 6, Some((3, 3)))
    );
    assert_eq!(
        listed[0].preview,
        crate::view::CastPreview {
            costs: vec![CostLine {
                resource: "turn recharge".to_string(),
                amount: 6,
            }],
            blocked: None,
            fizzle_bp: 0,
        }
    );

    recharge(&mut state, spell, 600);
    let listed = crate::view::spells(&state);
    assert_eq!(
        listed[0].preview.blocked.as_deref(),
        Some("Your firebolt is not ready.")
    );
}

#[test]
fn the_same_seed_and_casts_give_the_same_damage() {
    let run = || {
        let (mut state, spell) = caster();
        let _ = state.world.insert_one(
            spell,
            SpellDamage {
                min: 1,
                max: 6,
                types: DamageTypes::default(),
            },
        );
        let target = goblin(&mut state, 3);
        cast_at(&mut state, spell, (3, 1));
        health(&state, target)
    };
    assert_eq!(run(), run());
}

const MANA_PER_POWER: u32 = 3;
const REGEN_TICKS: u64 = 200;

/// `caster()` plus the mana discipline for Arcane, a full pool of 10
/// regaining a point per `REGEN_TICKS`, and an Arcane bolt of `power` 1
/// (range 8, 2 damage).
pub(super) fn mage() -> (GameState, Entity, Entity) {
    let (mut state, firebolt) = caster();
    let player = state.player;
    let _ = state.world.insert(
        player,
        (
            ManaCasting {
                school: School::Arcane,
                mana_per_power: MANA_PER_POWER,
                stat: Stat::Intelligence,
            },
            Mana(Pool {
                value: 10,
                max: 10,
                as_of: state.now,
                regen_ticks: REGEN_TICKS,
                growth: Vec::new(),
            }),
        ),
    );
    let missile = thing("magic missile")
        .spell(School::Arcane, 8, 1)
        .spell_damage(2, 2)
        .attached_to(player)
        .make(&mut state);
    (state, firebolt, missile)
}

fn mana(state: &GameState) -> u32 {
    let (pool, rates) = pool(state.reads(), state.player).unwrap();
    pool.current(rates, state.now)
}

#[test]
fn a_mana_spell_costs_power_times_the_rate_and_no_recharge() {
    let (mut state, _, missile) = mage();
    let target = goblin(&mut state, 3);
    cast_at(&mut state, missile, (3, 1));
    assert_eq!(health(&state, target), 8);
    assert_eq!(mana(&state), 10 - MANA_PER_POWER);
    assert!(state.world.get::<&Recharging>(missile).is_err());
}

/// Test part: its holder's every cast is echoed by a strike, a point
/// harder, at whoever stands where it was aimed.
#[derive(Debug, Clone, Copy)]
struct Echo;

/// Gives the player `Echo`; what it returns hears how each of the
/// player's strikes ended.
fn echoing(state: &mut GameState) -> std::rc::Rc<std::cell::RefCell<Vec<&'static str>>> {
    let player = state.player;
    state.world.insert_one(player, Echo).unwrap();
    let heard: std::rc::Rc<std::cell::RefCell<Vec<&'static str>>> = std::rc::Rc::default();
    let log = std::rc::Rc::clone(&heard);
    state.events.on::<crate::action::Done<Strike>, Echo>(
        prio::TEST_PART,
        Side::Actor,
        move |_, _, ev| {
            log.borrow_mut().push(match ev.exit {
                crate::action::Exit::Did(_) => "did",
                crate::action::Exit::Refused(_) => "refused",
                crate::action::Exit::Interrupted => "interrupted",
            });
            ControlFlow::Continue(ev)
        },
    );
    state.events.on::<crate::action::Done<Cast>, Echo>(
        prio::TEST_PART,
        Side::Actor,
        |ctx, _, ev| {
            let Cast { actor, spell, at } = ev.verb;
            if let crate::action::Exit::Did(()) = ev.exit
                && let Some(target) = crate::technique::creature_at(Reads::of(ctx.world), at)
                && let Some(dice) = strike(Reads::of(ctx.world), actor, spell, None, 1)
            {
                ctx.out
                    .react(Strike::caught(actor, target, dice, Some(spell)).into());
            }
            ControlFlow::Continue(ev)
        },
    );
    heard
}

#[test]
fn an_echo_strikes_again_paying_nothing_and_stops_at_a_dead_target() {
    let (mut state, _, missile) = mage();
    let heard = echoing(&mut state);
    let target = goblin(&mut state, 3);
    cast_at(&mut state, missile, (3, 1));
    assert_eq!(*heard.borrow(), ["did", "did"]);
    assert_eq!(
        health(&state, target),
        10 - 2 - 3,
        "the cast, then the echo"
    );
    assert_eq!(mana(&state), 10 - MANA_PER_POWER, "the echo pays nothing");

    let (mut state, _, missile) = mage();
    let heard = echoing(&mut state);
    let target = goblin(&mut state, 3);
    state.world.get::<&mut Health>(target).unwrap().current = 2;
    cast_at(&mut state, missile, (3, 1));
    assert_eq!(
        *heard.borrow(),
        ["did", "interrupted"],
        "the cast kills; the echo at the dead stops"
    );
    assert_eq!(mana(&state), 10 - MANA_PER_POWER);
}

#[test]
fn a_casts_strike_is_caused_by_its_cast() {
    let (mut state, _, missile) = mage();
    let player = state.player;
    state.world.insert_one(player, Echo).unwrap();
    let causes = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = std::rc::Rc::clone(&causes);
    state.events.on::<crate::action::Done<Strike>, Echo>(
        prio::TEST_PART,
        Side::Actor,
        move |ctx, _, ev| {
            let cause = ctx.during.and_then(|action| action.cause);
            log.borrow_mut().push(
                cause
                    .and_then(|cause| ctx.turn.action(cause))
                    .map(|a| a.verb),
            );
            ControlFlow::Continue(ev)
        },
    );
    goblin(&mut state, 3);
    cast_at(&mut state, missile, (3, 1));
    assert_eq!(*causes.borrow(), [Some(crate::action::VerbId("Cast"))]);
}

#[test]
fn a_refused_cast_is_done_refused_by_the_caster_for_its_reason() {
    let (mut state, _, missile) = mage();
    let player = state.player;
    spend_mana(&mut state, player, 8);
    let asked = crate::action::preview(
        &state,
        Cast {
            actor: player,
            spell: missile,
            at: (3, 1),
        },
    );
    let reasons = state.blueprints.reasons();
    assert_eq!(
        asked.refused.map(|why| (why.by, reasons.name(why.reason))),
        Some((player, crate::reason::NO_MANA))
    );
}

#[test]
fn without_enough_mana_the_cast_is_refused_and_nothing_is_spent() {
    let (mut state, _, missile) = mage();
    let target = goblin(&mut state, 3);
    let player = state.player;
    spend_mana(&mut state, player, 8);
    assert_eq!(
        check_cast(&state, player, missile, (3, 1)),
        Err("Not enough mana.".to_string())
    );
    cast_at(&mut state, missile, (3, 1));
    assert_eq!((health(&state, target), mana(&state)), (10, 2));
}

/// A base pool of 10 regaining a point per 200 ticks, which Intelligence
/// deepens (+3 a point, +5% pace) and Willpower quickens (+1, +20%).
fn grown_pool() -> Pool {
    use crate::entity::PoolGrowth;
    Pool {
        value: 99,
        max: 10,
        as_of: Tick::default(),
        regen_ticks: 200,
        growth: vec![
            PoolGrowth {
                stat: Stat::Intelligence,
                max: 3,
                regen_bp: 500,
            },
            PoolGrowth {
                stat: Stat::Willpower,
                max: 1,
                regen_bp: 2_000,
            },
        ],
    }
}

fn rates_with(intelligence: i32, willpower: i32) -> PoolRates {
    grown_pool().rates(Some(Stats {
        intelligence,
        willpower,
        ..Stats::AVERAGE
    }))
}

#[test]
fn intelligence_deepens_the_pool_and_willpower_quickens_it() {
    let base = PoolRates {
        max: 10,
        regen_ticks: 200,
    };
    assert_eq!(rates_with(16, 16), base);
    assert_eq!(grown_pool().rates(None), base);
    // Modifier +2 each: 10 + 6 capacity at 11 000 pace; 10 + 2 at 14 000.
    assert_eq!(
        rates_with(20, 16),
        PoolRates {
            max: 16,
            regen_ticks: 181,
        }
    );
    assert_eq!(
        rates_with(16, 20),
        PoolRates {
            max: 12,
            regen_ticks: 142,
        }
    );
    // A dull mind (-3) shrinks the pool and slows it.
    assert_eq!(
        rates_with(10, 16),
        PoolRates {
            max: 1,
            regen_ticks: 235,
        }
    );
}

#[test]
fn a_pool_never_shrinks_below_empty_or_slows_below_a_quarter_pace() {
    assert_eq!(
        rates_with(0, 0),
        PoolRates {
            max: 0,
            regen_ticks: 800,
        }
    );
    let still = Pool {
        regen_ticks: 0,
        ..grown_pool()
    };
    assert_eq!(still.rates(None).regen_ticks, 0, "still never regains");
}

#[test]
fn the_casters_stats_set_the_pool_they_cast_from() {
    let (mut state, _, missile) = mage();
    let player = state.player;
    let _ = state.world.insert(
        player,
        (
            Mana(grown_pool()),
            Stats {
                willpower: 20,
                ..Stats::AVERAGE
            },
        ),
    );
    assert_eq!(mana(&state), 12, "a value above the maximum reads full");
    spend_mana(&mut state, player, 12);
    assert_eq!(
        check_cast(&state, player, missile, (3, 1)),
        Err("Not enough mana.".to_string())
    );
    state.now = state.now.after(3 * 142);
    assert_eq!(mana(&state), 3, "a point per 142 ticks, not 200");
    assert_eq!(check_cast(&state, player, missile, (3, 1)), Ok(()));
}

#[test]
fn mana_comes_back_from_the_timestamps_and_keeps_partial_progress() {
    let (mut state, _, _) = mage();
    let player = state.player;
    spend_mana(&mut state, player, 6);
    state.now = state.now.after(REGEN_TICKS + REGEN_TICKS / 2);
    assert_eq!(mana(&state), 5);
    // Spending banks the point regained; the half-way progress is kept.
    spend_mana(&mut state, player, 1);
    state.now = state.now.after(REGEN_TICKS / 2);
    assert_eq!(mana(&state), 5);
    state.now = state.now.after(100 * REGEN_TICKS);
    assert_eq!(mana(&state), 10, "never past the maximum");
}

const HEAT_PER_POWER: u32 = 2;
const DECAY_TICKS: u64 = 100;
const HEAT_LIMIT: u32 = 6;

/// A bare room with the real `OffBalance` effect, the player paying for
/// Pyromancy in heat (2 a power, limit 6, a point cooled per 100 ticks),
/// and a firebolt of `power` 2 (a price of 4).
fn stoker() -> (GameState, Entity) {
    let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
    let mut state = crate::state::tests::bare_state_with(data);
    see_everything(&mut state);
    let player = state.player;
    // The data's player pays for Pyromancy in heat too; use this test's numbers.
    let _ = state.world.remove_one::<HeatCasting>(player);
    let _ = state.world.remove_one::<Heat>(player);
    let _ = state.world.insert(
        player,
        (
            HeatCasting {
                school: School::Pyromancy,
                heat_per_power: HEAT_PER_POWER,
                stat: Stat::Willpower,
            },
            Heat {
                value: 0,
                as_of: state.now,
                decay_ticks: DECAY_TICKS,
                limit: HEAT_LIMIT,
            },
        ),
    );
    let spell = thing("firebolt")
        .spell(School::Pyromancy, 6, 2)
        .spell_damage(3, 3)
        .attached_to(player)
        .make(&mut state);
    (state, spell)
}

fn heat(state: &GameState) -> u32 {
    let heat = *state.part::<Heat>(state.player).unwrap();
    heat.current(state.now)
}

#[test]
fn heat_decays_on_read_and_never_below_zero() {
    let heat = Heat {
        value: 5,
        as_of: Tick::default(),
        decay_ticks: DECAY_TICKS,
        limit: HEAT_LIMIT,
    };
    assert_eq!(heat.current(Tick::default().after(DECAY_TICKS - 1)), 5);
    assert_eq!(heat.current(Tick::default().after(2 * DECAY_TICKS)), 3);
    assert_eq!(heat.current(Tick::default().after(100 * DECAY_TICKS)), 0);
}

#[test]
fn adding_heat_banks_what_has_cooled_and_keeps_partial_progress() {
    let (mut state, _) = stoker();
    let player = state.player;
    add_heat(&mut state, player, 5);
    state.now = state.now.after(DECAY_TICKS + DECAY_TICKS / 2);
    assert_eq!(heat(&state), 4);
    // Banked as 4, with the half-way progress kept.
    add_heat(&mut state, player, 1);
    assert_eq!(state.world.get::<&Heat>(player).unwrap().value, 5);
    state.now = state.now.after(DECAY_TICKS / 2);
    assert_eq!(heat(&state), 4);
}

#[test]
fn a_heat_spell_under_the_limit_banks_its_price_and_refuses_nothing() {
    let (mut state, spell) = stoker();
    let player = state.player;
    let target = goblin(&mut state, 3);
    let clean = ready_cast(&state, player, spell).unwrap();
    assert!(clean.costs.iter().all(|cost| cost.resource != "overload"));
    cast_at(&mut state, spell, (3, 1));
    assert!(health(&state, target) < 10, "the bolt landed");
    assert_eq!(heat(&state), 2 * HEAT_PER_POWER);
    assert!(state.world.get::<&Recharging>(spell).is_err());
    let ready = ready_cast(&state, player, spell).unwrap();
    assert_eq!(ready.way, Some(Way::Heat));
    assert_eq!(ready.costs[0].resource, "heat");
    assert_eq!(ready.costs[0].amount, u64::from(2 * HEAT_PER_POWER));
    assert_eq!(heat(&state), 4, "a preview banks nothing");
}

#[test]
fn crossing_the_heat_limit_vents_all_of_it_as_fire_and_leaves_the_caster_open() {
    let (mut state, spell) = stoker();
    let player = state.player;
    goblin(&mut state, 3);
    let before = health(&state, player);
    cast_at(&mut state, spell, (3, 1));
    assert_eq!(heat(&state), 4);
    assert!(!crate::effect::is_open(state.reads(), player, state.now));
    // 4 banked and 4 more is 8, above the limit of 6.
    cast_at(&mut state, spell, (3, 1));
    assert_eq!(heat(&state), 0, "vented to nothing");
    assert_eq!(health(&state, player), before - 8, "the total, as fire");
    assert!(crate::effect::is_open(state.reads(), player, state.now));
}

#[test]
fn a_heat_cast_that_would_overload_warns_in_its_preview() {
    let (mut state, spell) = stoker();
    let player = state.player;
    goblin(&mut state, 3);
    cast_at(&mut state, spell, (3, 1));
    let ready = ready_cast(&state, player, spell).unwrap();
    let overload = ready.costs.iter().find(|cost| cost.resource == "overload");
    // 4 banked and 4 more is 8, above the limit of 6.
    assert_eq!(
        overload.map(|cost| cost.amount),
        Some(8),
        "{:?}",
        ready.costs
    );
}

#[test]
fn heat_that_has_cooled_does_not_vent() {
    let (mut state, spell) = stoker();
    let player = state.player;
    goblin(&mut state, 3);
    let before = health(&state, player);
    let t0 = state.now;
    cast_at(&mut state, spell, (3, 1));
    assert_eq!(state.now, t0);
    assert_eq!(heat(&state), 4);
    state.now = state.now.after(3 * DECAY_TICKS);
    assert_eq!(
        heat(&state),
        1,
        "{:?}",
        state.world.get::<&Heat>(player).unwrap()
    );
    let at = state.now;
    cast_at(&mut state, spell, (3, 1));
    assert_eq!(health(&state, player), before);
    assert_eq!(
        state.now,
        at,
        "{:?}",
        state.world.get::<&Heat>(player).unwrap()
    );
    assert_eq!(heat(&state), 5);
}

#[test]
fn each_discipline_pays_only_for_its_own_school() {
    let (mut state, firebolt, missile) = mage();
    goblin(&mut state, 3);
    let player = state.player;
    cast_at(&mut state, firebolt, (3, 1));
    assert_eq!(mana(&state), 10, "firebolt costs no mana");
    assert_eq!(check_cast(&state, player, missile, (3, 1)), Ok(()));
}

#[test]
fn a_spell_scales_with_the_stat_of_the_discipline_casting_it() {
    let (mut state, firebolt, missile) = mage();
    let player = state.player;
    let _ = state.world.insert_one(
        player,
        Stats {
            intelligence: 20,
            ..Stats::AVERAGE
        },
    );
    let target = goblin(&mut state, 3);
    cast_at(&mut state, missile, (3, 1));
    assert_eq!(health(&state, target), 10 - (2 + 2), "Intelligence +2");
    cast_at(&mut state, firebolt, (3, 1));
    assert_eq!(health(&state, target), 6 - 3, "average Willpower adds 0");
}

#[test]
fn the_spell_list_prices_mana_and_still_shows_it_when_short() {
    let (mut state, _, _) = mage();
    let player = state.player;
    let price = CostLine {
        resource: "mana".to_string(),
        amount: u64::from(MANA_PER_POWER),
    };
    let listed = crate::view::spells(&state);
    assert_eq!(listed[1].preview.costs, std::slice::from_ref(&price));
    spend_mana(&mut state, player, 9);
    let listed = crate::view::spells(&state);
    assert_eq!(
        listed[1].preview,
        crate::view::CastPreview {
            costs: vec![price],
            blocked: Some("Not enough mana.".to_string()),
            fizzle_bp: 0,
        }
    );
}

/// A pyromancy spell of `shape` for the player in `caster()`: range 6,
/// 3 damage, no falloff.
fn shaped(state: &mut GameState, shape: Shape, hits: Hits) -> Entity {
    thing("blast")
        .spell(School::Pyromancy, 6, 1)
        .spell_damage(3, 3)
        .area(shape, hits, 0)
        .attached_to(state.player)
        .make(state)
}

fn creature(state: &mut GameState, at: (i32, i32), hostile: bool) -> Entity {
    let spawn = thing("goblin").at(at.0, at.1).health(10);
    if hostile { spawn.hostile() } else { spawn }.make(state)
}

#[test]
fn a_burst_hits_everyone_in_its_radius_and_no_one_outside() {
    let (mut state, _) = caster();
    let blast = shaped(&mut state, Shape::Burst { radius: 1 }, Hits::All);
    let below = goblin(&mut state, 5);
    let _ = state.world.insert_one(below, Position { x: 5, y: 2 });
    let beside = goblin(&mut state, 6);
    let outside = goblin(&mut state, 8);
    cast_at(&mut state, blast, (5, 1));
    assert_eq!(
        (
            health(&state, below),
            health(&state, beside),
            health(&state, outside)
        ),
        (7, 7, 10)
    );
    assert_eq!(
        crate::testkit::last_mark(&state).source,
        Some(crate::state::Source::Spell)
    );
}

#[test]
fn a_burst_goes_off_on_the_first_creature_in_its_way() {
    let (mut state, _) = caster();
    let blast = shaped(&mut state, Shape::Burst { radius: 1 }, Hits::All);
    let near = goblin(&mut state, 4);
    let aimed = goblin(&mut state, 6);
    cast_at(&mut state, blast, (6, 1));
    assert_eq!((health(&state, near), health(&state, aimed)), (7, 10));
}

#[test]
fn hits_decides_whether_the_caster_and_their_side_are_caught() {
    let run = |hits| {
        let (mut state, _) = caster();
        let blast = shaped(&mut state, Shape::Burst { radius: 1 }, hits);
        let foe = creature(&mut state, (2, 2), true);
        let friend = creature(&mut state, (3, 2), false);
        let _ = state.world.insert_one(
            state.player,
            Health {
                current: 20,
                max: 20,
            },
        );
        cast_at(&mut state, blast, (2, 1));
        let player = state.player;
        (
            health(&state, player),
            health(&state, foe),
            health(&state, friend),
        )
    };
    assert_eq!(run(Hits::All), (17, 7, 7));
    assert_eq!(run(Hits::Enemies), (20, 7, 10));
    assert_eq!(run(Hits::Allies), (17, 10, 7));
}

#[test]
fn a_beam_passes_through_every_creature_on_its_line() {
    let (mut state, _) = caster();
    let beam = shaped(&mut state, Shape::Beam, Hits::Enemies);
    let near = goblin(&mut state, 3);
    let far = goblin(&mut state, 7);
    let beyond = goblin(&mut state, 8);
    cast_at(&mut state, beam, (2, 1));
    assert_eq!(
        (
            health(&state, near),
            health(&state, far),
            health(&state, beyond)
        ),
        (7, 7, 10),
        "range 6 from x = 1 ends at x = 7"
    );
}

#[test]
fn a_cone_catches_what_is_ahead_and_spares_what_is_beside() {
    let (mut state, _) = caster();
    let cone = shaped(&mut state, Shape::Cone, Hits::Enemies);
    let ahead = creature(&mut state, (4, 2), true);
    let beside = creature(&mut state, (1, 4), true);
    cast_at(&mut state, cone, (2, 1));
    assert_eq!((health(&state, ahead), health(&state, beside)), (7, 10));
}

#[test]
fn cones_and_beams_take_a_direction_and_novas_take_nothing() {
    let (mut state, _) = caster();
    let player = state.player;
    let cone = shaped(&mut state, Shape::Cone, Hits::Enemies);
    let nova = shaped(&mut state, Shape::Nova { radius: 1 }, Hits::Enemies);
    assert_eq!(
        check_cast(&state, player, cone, (1, 1)),
        Err("You can't aim at yourself.".to_string())
    );
    state.memory.visible.set(30, 1, false);
    assert_eq!(
        check_cast(&state, player, cone, (30, 1)),
        Ok(()),
        "any direction"
    );
    assert_eq!(check_cast(&state, player, nova, (1, 1)), Ok(()));
}

#[test]
fn a_nova_surrounds_the_caster() {
    let (mut state, _) = caster();
    let nova = shaped(&mut state, Shape::Nova { radius: 1 }, Hits::Enemies);
    let next = creature(&mut state, (2, 2), true);
    let away = goblin(&mut state, 4);
    cast_at(&mut state, nova, (1, 1));
    assert_eq!((health(&state, next), health(&state, away)), (7, 10));
}

#[test]
fn falloff_takes_damage_off_per_tile_from_the_centre() {
    let (mut state, _) = caster();
    let blast = thing("blast")
        .spell(School::Pyromancy, 6, 1)
        .spell_damage(3, 3)
        .area(Shape::Burst { radius: 2 }, Hits::All, 1)
        .attached_to(state.player)
        .make(&mut state);
    let centre = goblin(&mut state, 5);
    let edge = goblin(&mut state, 7);
    // The burst goes off on the first goblin, at x = 5.
    cast_at(&mut state, blast, (7, 1));
    assert_eq!((health(&state, centre), health(&state, edge)), (7, 9));
}

#[test]
fn everyone_caught_rolls_in_spawn_order_from_the_combat_stream() {
    let run = || {
        let (mut state, _) = caster();
        let blast = thing("blast")
            .spell(School::Pyromancy, 6, 1)
            .spell_damage(1, 6)
            .area(Shape::Burst { radius: 1 }, Hits::All, 0)
            .attached_to(state.player)
            .make(&mut state);
        let goblins: Vec<Entity> = (4..=6).map(|x| goblin(&mut state, x)).collect();
        let _ = state.world.insert_one(goblins[0], Position { x: 5, y: 2 });
        cast_at(&mut state, blast, (5, 1));
        goblins
            .iter()
            .map(|&goblin| health(&state, goblin))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}

const LIFETIME: u64 = 3000;

/// `caster()` plus a pyromancy spell calling `count` spirit wolves.
fn summoner(count: u32) -> (GameState, Entity) {
    let (mut state, _) = caster();
    let wolf = state.blueprints.id("SpiritWolf").unwrap();
    let call = thing("summon wolf")
        .spell(School::Pyromancy, 5, 1)
        .with(Summon {
            blueprint: wolf,
            count,
            lifetime: LIFETIME,
        })
        .attached_to(state.player)
        .make(&mut state);
    (state, call)
}

fn summons_of(state: &GameState, owner: Entity) -> Vec<Entity> {
    state
        .world
        .query::<(Entity, &Summoned)>()
        .iter()
        .filter(|&(_, summoned)| summoned.owner == owner)
        .map(|(entity, _)| entity)
        .collect()
}

fn binding(state: &GameState, summon: Entity) -> Entity {
    holding::attached(state.reads(), summon)
        .into_iter()
        .find(|&effect| state.world.satisfies::<&Binding>(effect))
        .unwrap()
}

fn position_of(state: &GameState, entity: Entity) -> (i32, i32) {
    ranged::position(state, entity).unwrap()
}

#[test]
fn a_summoning_calls_creatures_beside_the_spot_on_the_casters_side() {
    let (mut state, call) = summoner(2);
    let player = state.player;
    cast_at(&mut state, call, (4, 4));
    let wolves = summons_of(&state, player);
    assert_eq!(wolves.len(), 2);
    assert_eq!(
        position_of(&state, wolves[0]),
        (4, 4),
        "the spot itself first"
    );
    assert_eq!(ranged::distance((4, 4), position_of(&state, wolves[1])), 1);
    assert!(!side::enemies(state.reads(), player, wolves[0]));
    assert_eq!(last_log(&state), "The spirit wolf appears.");
    let held = *state.part::<Timed>(binding(&state, wolves[0])).unwrap();
    assert_eq!(held.duration, LIFETIME);
}

#[test]
fn summons_skip_taken_ground() {
    let (mut state, call) = summoner(1);
    let player = state.player;
    goblin(&mut state, 4);
    cast_at(&mut state, call, (4, 1));
    let wolf = summons_of(&state, player)[0];
    assert_ne!(position_of(&state, wolf), (4, 1));
    assert_eq!(ranged::distance((4, 1), position_of(&state, wolf)), 1);
}

#[test]
fn where_summons_appear_is_seeded() {
    let run = || {
        let (mut state, call) = summoner(3);
        cast_at(&mut state, call, (6, 6));
        let player = state.player;
        summons_of(&state, player)
            .into_iter()
            .map(|wolf| position_of(&state, wolf))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}

#[test]
fn a_summon_is_dismissed_when_its_binding_runs_out_unless_extended() {
    let (mut state, call) = summoner(2);
    let player = state.player;
    cast_at(&mut state, call, (4, 4));
    let wolves = summons_of(&state, player);
    let lasting = binding(&state, wolves[1]);
    state.run(Command::from(crate::verbs::ModifyDuration {
        effect: lasting,
        change: crate::effect::DurationChange::AddTicks(1000),
    }));

    state.now = state.now.after(LIFETIME);
    let fading = binding(&state, wolves[0]);
    state.run(Command::from(crate::verbs::ExpireEffect(fading)));
    state.run(Command::from(crate::verbs::ExpireEffect(lasting)));
    assert!(!state.world.contains(wolves[0]));
    assert!(state.world.contains(wolves[1]), "extended past now");
    assert_eq!(last_log(&state), "The spirit wolf fades away.");
}

#[test]
fn summons_leave_with_their_owner() {
    let (mut state, _) = caster();
    let shaman = goblin(&mut state, 6);
    let imp = thing("imp")
        .at(7, 1)
        .health(3)
        .summoned_by(shaman)
        .make(&mut state);
    state.run(Die { entity: shaman }.into());
    assert!(!state.world.contains(imp));
    assert_eq!(last_log(&state), "The imp fades away.");
}

#[test]
fn a_summon_limit_refuses_a_cast_that_would_go_over() {
    let (mut state, call) = summoner(2);
    let player = state.player;
    let _ = state.world.insert_one(player, SummonLimit { max: 3 });
    assert_eq!(check_cast(&state, player, call, (4, 4)), Ok(()));
    cast_at(&mut state, call, (4, 4));
    let _ = state.world.remove_one::<Recharging>(call);
    assert_eq!(
        check_cast(&state, player, call, (6, 6)),
        Err("You can't hold any more summons.".to_string())
    );
}

#[test]
fn a_summoning_is_placed_not_thrown_and_needs_a_visible_spot() {
    let (mut state, call) = summoner(1);
    let player = state.player;
    goblin(&mut state, 2);
    state.memory.visible.set(4, 4, false);
    assert_eq!(
        check_cast(&state, player, call, (4, 4)),
        Err("You can't see that spot.".to_string())
    );
    cast_at(&mut state, call, (4, 1));
    let wolf = summons_of(&state, player)[0];
    assert_eq!(
        position_of(&state, wolf),
        (4, 1),
        "not stopped by the goblin"
    );
}
