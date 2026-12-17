use super::*;
use crate::command::Attack;
use crate::entity::{Learner, OnHitEntry, Skills};
use crate::skill::xp_for;
use crate::state::MessageLog;
use crate::state::tests::bare_state;
use crate::testkit::{blank, thing};

/// A 1000 HP dummy beside the player, the player with natural 4-4.
fn duel(state: &mut GameState) -> Entity {
    let player = state.player;
    state
        .world
        .insert_one(player, Melee { min: 4, max: 4 })
        .unwrap();
    thing("dummy").health(1000).hostile().at(2, 1).make(state)
}

fn odds_of(state: &GameState, attacker: Entity, defender: Entity) -> Odds {
    let strike = strike(&state.world, state.blueprints.skills(), attacker).unwrap();
    odds(state, &strike, attacker, defender)
}

fn learn(state: &mut GameState, creature: Entity, levels: &[(&str, u32)]) {
    let mut skills = Skills::default();
    for &(name, level) in levels {
        let id = state.blueprints.skills().id(name).unwrap();
        skills.set(id, xp_for(level));
    }
    state.world.insert_one(creature, skills).unwrap();
}

fn odds_with(hit_bp: u32, perfect_bp: u32, graze_bp: u32, deflector: Option<Entity>) -> Odds {
    Odds {
        hit_bp,
        perfect_bp,
        graze_bp,
        deflect_bp: CERTAIN,
        deflector,
        block_bp: 0,
        blocker: None,
        crit_bp: 0,
        crit_pct: 0,
    }
}

/// Attacks `target` until an attack logs a line containing `marker`, and
/// returns the health that attack cost the target. The log then holds
/// only that attack's lines.
fn attack_until(state: &mut GameState, target: Entity, marker: &str) -> i32 {
    for _ in 0..500 {
        let before = state.world.get::<&Health>(target).unwrap().current;
        state.log = MessageLog::default();
        state.run(
            Attack {
                attacker: state.player,
                target,
            }
            .into(),
        );
        if state
            .log
            .recent(usize::MAX)
            .any(|line| line.contains(marker))
        {
            return before - state.world.get::<&Health>(target).unwrap().current;
        }
    }
    panic!("never saw {marker:?}");
}

#[test]
fn equals_hit_three_times_in_four_and_the_odds_are_clamped() {
    let mut state = bare_state();
    let dummy = duel(&mut state);
    let player = state.player;
    let even = odds_of(&state, player, dummy);
    assert_eq!(even.hit_bp, 7_500);
    assert_eq!((even.perfect_bp, even.graze_bp), (0, DEFAULT_GRAZE_BP));
    assert_eq!((even.deflect_bp, even.deflector), (0, None));

    learn(
        &mut state,
        player,
        &[("Melee", 20), ("Unarmed", 20), ("Blunt", 20)],
    );
    assert_eq!(odds_of(&state, player, dummy).hit_bp, 9_500);
    learn(&mut state, player, &[]);
    learn(&mut state, dummy, &[("Dodge", 20)]);
    assert_eq!(odds_of(&state, player, dummy).hit_bp, 500);
}

#[test]
fn each_defence_skill_moves_its_own_chance() {
    let mut state = bare_state();
    let dummy = duel(&mut state);
    let player = state.player;
    learn(
        &mut state,
        dummy,
        &[("Dodge", 2), ("Poise", 3), ("Deflection", 4)],
    );
    let odds = odds_of(&state, player, dummy);
    assert_eq!(odds.hit_bp, 7_500 - 2 * 400);
    assert_eq!(odds.perfect_bp, 300);
    assert_eq!(odds.deflect_bp, 0, "nothing worn to deflect with");

    let buckler = thing("buckler")
        .with(Deflect(1_000))
        .equipped_on(dummy, 2)
        .make(&mut state);
    thing("pauldron")
        .with(Deflect(500))
        .equipped_on(dummy, 0)
        .make(&mut state);
    let odds = odds_of(&state, player, dummy);
    assert_eq!((odds.deflect_bp, odds.deflector), (1_400, Some(buckler)));
}

#[test]
fn each_enemy_beside_the_defender_beyond_the_first_makes_it_easier_to_hit() {
    let mut state = bare_state();
    let player = state.player;
    let first = thing("goblin")
        .health(10)
        .hostile()
        .with(Melee { min: 1, max: 1 })
        .at(2, 1)
        .make(&mut state);
    let alone = odds_of(&state, first, player).hit_bp;
    assert_eq!(outnumbered(&state, player), 0);
    thing("goblin")
        .health(10)
        .hostile()
        .at(1, 2)
        .make(&mut state);
    thing("goblin")
        .health(10)
        .hostile()
        .at(2, 2)
        .make(&mut state);
    assert_eq!(outnumbered(&state, player), 2);
    assert_eq!(odds_of(&state, first, player).hit_bp, alone + 2 * 1_000);
    // A goblin two tiles off is not beside you.
    thing("goblin")
        .health(10)
        .hostile()
        .at(3, 3)
        .make(&mut state);
    assert_eq!(outnumbered(&state, player), 2);
}

#[test]
fn the_odds_carry_their_reasons_and_they_add_up() {
    let mut state = bare_state();
    let dummy = duel(&mut state);
    let player = state.player;
    let strike = strike(&state.world, state.blueprints.skills(), player).unwrap();
    let (odds, reasons) = odds_explained(&state, &strike, player, dummy);
    assert_eq!(reasons.len(), 1, "an even blow: the base alone");
    assert!(reasons[0].what.starts_with("accuracy"));
    assert_eq!(reasons[0].bp, i32::try_from(odds.hit_bp).unwrap());

    thing("goblin")
        .health(10)
        .hostile()
        .at(1, 2)
        .make(&mut state);
    thing("goblin")
        .health(10)
        .hostile()
        .at(3, 1)
        .make(&mut state);
    let goblin = thing("goblin")
        .health(10)
        .hostile()
        .with(Melee { min: 1, max: 1 })
        .at(2, 2)
        .make(&mut state);
    let strike = strike_of(&state, goblin);
    let (odds, reasons) = odds_explained(&state, &strike, goblin, player);
    assert!(
        reasons
            .iter()
            .any(|r| r.what == "outnumbered by 2" && r.bp == 2_000)
    );
    let sum: i32 = reasons.iter().map(|r| r.bp).sum();
    assert_eq!(sum, i32::try_from(odds.hit_bp).unwrap());
}

fn strike_of(state: &GameState, attacker: Entity) -> Dice {
    strike(&state.world, state.blueprints.skills(), attacker).unwrap()
}

#[test]
fn an_opening_is_named_sure_with_what_it_pays() {
    let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
    let mut state = crate::state::tests::bare_state_with(data);
    let goblin = state
        .spawn(crate::spawn::Spawn::blueprint("Goblin").at(2, 1))
        .unwrap();
    let off_balance = state.blueprints.id("OffBalance").unwrap();
    let pct = state
        .blueprints
        .by_id(off_balance)
        .unwrap()
        .bonus_pct()
        .unwrap();
    crate::effect::apply_effect(&mut state, goblin, off_balance, None);
    let player = state.player;
    let strike = strike_of(&state, player);
    let (odds, reasons) = odds_explained(&state, &strike, player, goblin);
    assert_eq!(odds.hit_bp, CERTAIN);
    let named = format!("an opening: sure, +{pct}%");
    assert!(reasons.iter().any(|r| r.what == named), "{reasons:?}");
    let sum: i32 = reasons.iter().map(|r| r.bp).sum();
    assert_eq!(sum, i32::try_from(odds.hit_bp).unwrap());
}

/// The player wielding a knife that spends `Spends(100)`, and a sturdy
/// goblin beside it, on the shipped content (for its `OffBalance`).
fn knifer() -> (GameState, Entity) {
    let data = crate::blueprint::Blueprints::load(&crate::testkit::data()).unwrap();
    let mut state = crate::state::tests::bare_state_with(data);
    let player = state.player;
    thing("knife")
        .item()
        .weapon(3, 3, Stat::Strength)
        .with(Spends(100))
        .equipped_on(player, 2)
        .make(&mut state);
    let goblin = thing("goblin")
        .health(100)
        .hostile()
        .at(2, 1)
        .make(&mut state);
    (state, goblin)
}

fn reeling_effects(state: &GameState, who: Entity) -> usize {
    state
        .world
        .query::<&crate::entity::EffectTarget>()
        .with::<&crate::entity::OffBalance>()
        .iter()
        .filter(|target| target.0 == who)
        .count()
}

/// One plain bump at `goblin` and what it did to it.
fn bump_loss(state: &mut GameState, goblin: Entity) -> (Outcome, i32) {
    let before = state.world.get::<&Health>(goblin).unwrap().current;
    let player = state.player;
    let mods = BlowMods::bump(&state.world, player);
    let outcome = blow(state, player, goblin, &mods, None, None).unwrap();
    crate::command::apply_commands(state);
    let after = state.world.get::<&Health>(goblin).unwrap().current;
    (outcome, before - after)
}

#[test]
fn a_second_off_balance_renews_the_first_and_counts_once() {
    let (mut state, goblin) = knifer();
    let reeling = state.blueprints.id("OffBalance").unwrap();
    let player = state.player;
    let strike = strike_of(&state, player);
    let (once, _) = {
        crate::effect::apply_effect(&mut state, goblin, reeling, None);
        odds_explained(&state, &strike, player, goblin)
    };
    crate::effect::unbalance(&mut state, goblin);
    crate::command::apply_commands(&mut state);
    crate::effect::apply_effect(&mut state, goblin, reeling, None);
    assert_eq!(reeling_effects(&state, goblin), 1);
    let (twice, reasons) = odds_explained(&state, &strike, player, goblin);
    assert_eq!(twice.hit_bp, once.hit_bp, "the bonus counts once");
    assert_eq!(
        reasons
            .iter()
            .filter(|r| r.what.contains("opening"))
            .count(),
        1
    );
}

#[test]
fn re_applying_off_balance_renews_its_time() {
    let (mut state, goblin) = knifer();
    let reeling = state.blueprints.id("OffBalance").unwrap();
    crate::effect::apply_effect(&mut state, goblin, reeling, None);
    let effect = crate::effect::openings(&state.world, goblin, state.now)[0];
    let end = |state: &GameState| {
        state
            .world
            .get::<&crate::entity::Timed>(effect)
            .unwrap()
            .end()
    };
    let first = end(&state);
    state.now = crate::time::Tick(state.now.0 + 100);
    crate::effect::apply_effect(&mut state, goblin, reeling, None);
    assert_eq!(end(&state), crate::time::Tick(first.0 + 100));
}

#[test]
fn spending_ends_every_off_balance_on_the_target() {
    let (mut state, goblin) = knifer();
    crate::testkit::open(&mut state, goblin);
    crate::testkit::open(&mut state, goblin);
    assert_eq!(reeling_effects(&state, goblin), 2);
    crate::effect::spend(&mut state, goblin);
    crate::command::apply_commands(&mut state);
    assert!(crate::effect::openings(&state.world, goblin, state.now).is_empty());
}

#[test]
fn a_knife_bump_into_an_opening_hits_harder_and_ends_it() {
    let (mut state, goblin) = knifer();
    let player = state.player;
    crate::testkit::sure_hits(&mut state, player);
    let (_, plain) = bump_loss(&mut state, goblin);
    crate::testkit::open(&mut state, goblin);
    let (outcome, spent) = bump_loss(&mut state, goblin);
    assert_eq!(outcome, Outcome::Hit);
    assert_eq!(spent, plain * 2);
    assert!(crate::effect::openings(&state.world, goblin, state.now).is_empty());
    let (_, again) = bump_loss(&mut state, goblin);
    assert_eq!(again, plain, "one opening buys one heavy blow");
}

#[test]
fn a_blow_at_an_opening_always_hits_fully_however_poor() {
    let (mut state, goblin) = knifer();
    let player = state.player;
    let mut mods = BlowMods::bump(&state.world, player);
    mods.accuracy = -1_000;
    // Enough to outlive every blow: a strike at the dead is interrupted.
    state.world.get::<&mut Health>(goblin).unwrap().current = 10_000;
    for _ in 0..20 {
        crate::testkit::open(&mut state, goblin);
        let outcome = blow(&mut state, player, goblin, &mods, None, None).unwrap();
        crate::command::apply_commands(&mut state);
        assert_eq!(outcome, Outcome::Hit);
        assert!(!crate::effect::is_open(&state.world, goblin, state.now));
    }
}

#[test]
fn a_hostile_hits_an_open_player_for_sure() {
    let (mut state, goblin) = knifer();
    let player = state.player;
    thing("club")
        .item()
        .weapon(2, 2, Stat::Strength)
        .equipped_on(goblin, 2)
        .make(&mut state);
    let mut mods = BlowMods::bump(&state.world, goblin);
    mods.accuracy = -1_000;
    crate::testkit::open(&mut state, player);
    let before = state.world.get::<&Health>(player).unwrap().current;
    assert_eq!(
        blow(&mut state, goblin, player, &mods, None, None),
        Some(Outcome::Hit)
    );
    crate::command::apply_commands(&mut state);
    assert!(state.world.get::<&Health>(player).unwrap().current < before);
    assert!(!crate::effect::is_open(&state.world, player, state.now));
}

#[test]
fn a_wind_up_is_hit_for_sure_and_paid_into() {
    let (mut state, goblin) = knifer();
    let player = state.player;
    crate::testkit::sure_hits(&mut state, player);
    let (_, plain) = bump_loss(&mut state, goblin);
    thing("wind-up")
        .with(crate::entity::Telegraph {
            technique: player,
            tiles: Vec::new(),
        })
        .attached_to(goblin)
        .make(&mut state);
    let strike = strike_of(&state, player);
    let mut poor = strike;
    poor.accuracy = -1_000;
    assert_eq!(odds(&state, &poor, player, goblin).hit_bp, CERTAIN);
    let (outcome, paid) = bump_loss(&mut state, goblin);
    assert_eq!(outcome, Outcome::Hit);
    // Whether the wind-up goes on is the stagger's rule, not the spend's.
    assert_eq!(paid, plain * 2, "the knife's Spends(100) is the larger");
}

#[test]
fn the_odds_name_the_opening_a_weapon_would_spend() {
    let (mut state, goblin) = knifer();
    let player = state.player;
    let reasons_now = |state: &GameState| {
        let mods = BlowMods::bump(&state.world, player);
        let (strike, _) =
            blow_strike(&state.world, state.blueprints.skills(), player, &mods).unwrap();
        let (odds, reasons) = odds_explained(state, &strike, player, goblin);
        (odds, reasons)
    };
    let (_, closed) = reasons_now(&state);
    assert!(closed.iter().all(|r| !r.what.contains("opening")));
    crate::testkit::open(&mut state, goblin);
    let (odds, open) = reasons_now(&state);
    assert!(
        open.iter()
            .any(|r| r.what == "an opening: sure, +100%" && r.bp > 0),
        "{open:?}"
    );
    let sum: i32 = open.iter().map(|r| r.bp).sum();
    assert_eq!(sum, i32::try_from(odds.hit_bp).unwrap());
    assert!(explain(&odds, &open).contains("an opening: sure, +100%"));
}

#[test]
fn only_a_bumps_mods_carry_a_weapons_spends() {
    let (mut state, goblin) = knifer();
    crate::testkit::open(&mut state, goblin);
    let player = state.player;
    let plain = BlowMods::default();
    let (strike, _) = blow_strike(&state.world, state.blueprints.skills(), player, &plain).unwrap();
    assert_eq!(strike.spends, 0, "only a bump's mods carry a weapon's");
}

#[test]
fn a_shot_past_its_steady_range_loses_accuracy_per_tile() {
    let mut state = bare_state();
    let player = state.player;
    let dummy = thing("dummy")
        .health(1000)
        .hostile()
        .at(6, 1)
        .make(&mut state);
    let mut strike = strike_of(&state, player);
    let (even, _) = odds_explained(&state, &strike, player, dummy);
    strike.steady = Some(2);
    let (odds, reasons) = odds_explained(&state, &strike, player, dummy);
    assert_eq!(
        odds.hit_bp,
        even.hit_bp - 3 * 500,
        "five tiles off, steady for two"
    );
    assert!(
        reasons
            .iter()
            .any(|r| r.what == "range, 3 past steady" && r.bp == -1_500)
    );
    strike.steady = Some(5);
    assert_eq!(
        odds_explained(&state, &strike, player, dummy).0.hit_bp,
        even.hit_bp
    );
}

#[test]
fn a_missile_across_a_boulder_beside_its_target_loses_cover_and_says_so() {
    let mut state = bare_state();
    let player = state.player;
    let dummy = thing("dummy")
        .health(1000)
        .hostile()
        .at(6, 1)
        .make(&mut state);
    let mut strike = strike_of(&state, player);
    strike.steady = Some(9);
    let (open, _) = odds_explained(&state, &strike, player, dummy);
    state.map.set(5, 1, crate::map::Tile::Boulder);
    let (covered, reasons) = odds_explained(&state, &strike, player, dummy);
    assert_eq!(covered.hit_bp, open.hit_bp - 2_500);
    assert!(reasons.iter().any(|r| r.what == "cover" && r.bp == -2_500));
    let flight = crate::ranged::flight(&state, player, (1, 1), (6, 1), 10);
    assert_eq!(flight.hit, Some(dummy), "arrows fly over a boulder");

    state.map.set(5, 1, crate::map::Tile::Floor);
    state.map.set(2, 1, crate::map::Tile::Boulder);
    assert_eq!(
        odds_explained(&state, &strike, player, dummy).0.hit_bp,
        open.hit_bp,
        "over the shooter's own cover"
    );

    state.map.set(5, 1, crate::map::Tile::Boulder);
    strike.steady = None;
    let blow = odds_explained(&state, &strike, player, dummy);
    assert_eq!(blow.0.hit_bp, open.hit_bp, "a blow takes no cover");
    assert!(blow.1.iter().all(|r| r.what != "cover"));
}

#[test]
fn a_phases_ranged_falloff_costs_a_shot_every_tile_and_spares_a_blow() {
    let mut state = bare_state();
    let player = state.player;
    let dummy = thing("dummy")
        .health(1000)
        .hostile()
        .at(6, 1)
        .make(&mut state);
    let mut strike = strike_of(&state, player);
    strike.steady = Some(9);
    let (even, _) = odds_explained(&state, &strike, player, dummy);
    // The test phases' embers bend every rule; RangedFalloff is 10%.
    crate::phase::tests::set_floor_phase(&mut state, "Embers");
    let (odds, reasons) = odds_explained(&state, &strike, player, dummy);
    assert_eq!(odds.hit_bp, even.hit_bp - 5 * 1_000, "five tiles");
    assert!(
        reasons
            .iter()
            .any(|r| r.what == "the embers, over the distance")
    );
    strike.steady = None;
    let (blow, _) = odds_explained(&state, &strike, player, dummy);
    assert_eq!(blow.hit_bp, even.hit_bp, "a blow flies nowhere");
}

#[test]
fn a_miss_says_why_beside_its_line() {
    let mut state = bare_state();
    let dummy = duel(&mut state);
    let player = state.player;
    let strike = strike_of(&state, player);
    let (odds, reasons) = odds_explained(&state, &strike, player, dummy);
    let why = explain(&odds, &reasons);
    assert_eq!(why, "75% to hit: accuracy 0 against dodge 0 75");
    announce(&mut state, player, dummy, Outcome::Miss, &why);
    let (line, because) = state.log.recent_with_why(1).next().unwrap();
    assert_eq!(line, "You miss the dummy.");
    assert_eq!(because, Some(why.as_str()));
    state.log.push("Something else.");
    assert_eq!(state.log.recent_with_why(1).next().unwrap().1, None);
}

#[test]
fn asking_the_odds_draws_nothing() {
    let mut state = bare_state();
    let dummy = duel(&mut state);
    let before = state.rngs.combat.clone();
    odds_of(&state, state.player, dummy);
    assert_eq!(state.rngs.combat, before);
}

#[test]
fn a_roll_is_drawn_only_when_it_could_go_either_way() {
    let mut rng = bare_state().rngs.combat;
    let untouched = rng.clone();
    assert_eq!(
        resolve(&mut rng, &odds_with(CERTAIN, 0, 0, None)),
        Outcome::Hit
    );
    assert_eq!(
        resolve(
            &mut rng,
            &odds_with(0, CERTAIN, CERTAIN, Some(Entity::DANGLING))
        ),
        Outcome::PerfectDodge,
        "a perfect dodge rolls no graze, so nothing can deflect"
    );
    assert_eq!(resolve(&mut rng, &odds_with(0, 0, 0, None)), Outcome::Miss);
    assert_eq!(
        resolve(&mut rng, &odds_with(0, 0, CERTAIN, None)),
        Outcome::Graze
    );
    assert_eq!(
        resolve(&mut rng, &odds_with(0, 0, CERTAIN, Some(Entity::DANGLING))),
        Outcome::Deflected(Entity::DANGLING)
    );
    assert_eq!(rng, untouched);

    let mut once = untouched.clone();
    once.random_range(0..BASIS_POINTS);
    resolve(&mut rng, &odds_with(5_000, 0, 0, None));
    assert_eq!(rng, once);
}

#[test]
fn a_graze_halves_the_damage_and_applies_only_effects_meant_for_grazes() {
    let mut state = bare_state();
    let dummy = duel(&mut state);
    let bleeding = state.blueprints.id("Bleeding").unwrap();
    let on_hit = |on_graze| {
        OnHit(vec![OnHitEntry {
            effect: bleeding,
            chance_bp: CERTAIN,
            on_graze,
        }])
    };
    let player = state.player;
    let charm = blank()
        .with(on_hit(false))
        .attached_to(player)
        .make(&mut state);
    assert_eq!(attack_until(&mut state, dummy, "You graze the dummy."), 2);
    assert!(
        !state
            .log
            .recent(usize::MAX)
            .any(|line| line.contains("bleeding"))
    );

    state.world.insert_one(charm, on_hit(true)).unwrap();
    attack_until(&mut state, dummy, "You graze the dummy.");
    assert!(
        state
            .log
            .recent(usize::MAX)
            .any(|line| line == "The dummy starts bleeding.")
    );
}

#[test]
fn each_shield_level_adds_a_defence_level_of_block_and_a_buckler_has_none() {
    let mut state = bare_state();
    let dummy = duel(&mut state);
    let player = state.player;
    learn(&mut state, dummy, &[("Shield", 3)]);
    let odds = odds_of(&state, player, dummy);
    assert_eq!((odds.block_bp, odds.blocker), (0, None), "nothing worn");

    thing("buckler")
        .with(Deflect(2_000))
        .equipped_on(dummy, 2)
        .make(&mut state);
    let odds = odds_of(&state, player, dummy);
    assert_eq!((odds.block_bp, odds.blocker), (0, None), "a buckler");

    let shield = thing("round shield")
        .with(Block(1_500))
        .equipped_on(dummy, 1)
        .make(&mut state);
    assert_eq!(
        odds_of(&state, player, dummy).block_bp,
        1_500 + 3 * BP_PER_DEFENCE_LEVEL
    );
    learn(&mut state, dummy, &[]);
    let odds = odds_of(&state, player, dummy);
    assert_eq!((odds.block_bp, odds.blocker), (1_500, Some(shield)));
}

#[test]
fn a_blocked_blow_deals_nothing_and_opens_its_striker_but_not_into_an_opening() {
    let (mut state, goblin) = knifer();
    let player = state.player;
    thing("round shield")
        .with(Block(CERTAIN))
        .equipped_on(goblin, 1)
        .make(&mut state);
    // A block is rolled on a hit only; bump until one lands.
    let (outcome, lost) = std::iter::repeat_with(|| bump_loss(&mut state, goblin))
        .take(50)
        .find(|(outcome, _)| matches!(outcome, Outcome::Blocked(_)))
        .unwrap();
    assert!(matches!(outcome, Outcome::Blocked(_)), "{outcome:?}");
    assert_eq!(lost, 0);
    assert_eq!(reeling_effects(&state, player), 1, "the striker is open");

    let reeling = state.blueprints.id("OffBalance").unwrap();
    crate::effect::apply_effect(&mut state, goblin, reeling, None);
    let player_strike = strike_of(&state, player);
    let (odds, _) = odds_explained(&state, &player_strike, player, goblin);
    assert_eq!(odds.block_bp, 0, "an open blocker cannot block");
    let (outcome, lost) = bump_loss(&mut state, goblin);
    assert_eq!(outcome, Outcome::Hit);
    assert!(lost > 0);
}

#[test]
fn a_deflected_graze_does_nothing_and_names_what_turned_it() {
    let mut state = bare_state();
    let dummy = duel(&mut state);
    thing("buckler")
        .with(Deflect(CERTAIN))
        .equipped_on(dummy, 2)
        .make(&mut state);
    let lost = attack_until(&mut state, dummy, "turns");
    assert_eq!(lost, 0);
    assert!(
        state
            .log
            .recent(1)
            .any(|line| line == "The dummy's buckler turns your blow.")
    );
    attack_until(&mut state, dummy, "You miss the dummy.");
}

#[test]
fn a_defender_learns_from_being_attacked_and_most_from_a_perfect_dodge() {
    let mut state = bare_state();
    let player = state.player;
    state.world.insert_one(player, Learner).unwrap();
    learn(&mut state, player, &[("Poise", 1)]);
    let goblin = thing("goblin")
        .health(10)
        .melee(0, 0)
        .hostile()
        .at(2, 1)
        .make(&mut state);
    let dodge = state.blueprints.skills().id("Dodge").unwrap();
    let mut gains = Vec::new();
    for _ in 0..500 {
        let before = crate::skill::xp(&state.world, player, dodge);
        state.log = MessageLog::default();
        state.run(
            Attack {
                attacker: goblin,
                target: player,
            }
            .into(),
        );
        gains.push(crate::skill::xp(&state.world, player, dodge) - before);
        if state
            .log
            .recent(usize::MAX)
            .any(|line| line == "You dodge perfectly.")
        {
            break;
        }
    }
    let [.., ordinary, perfect] = gains[..] else {
        panic!("the first attack was dodged perfectly");
    };
    assert!(ordinary > 0);
    assert!(
        perfect > 2 * ordinary - 2,
        "{perfect} vs {ordinary}: nearly double"
    );
}
