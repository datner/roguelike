use super::*;
use crate::entity::SpellAi;
use crate::state::tests::bare_state;
use crate::testkit::{see_everything, thing};

fn health(state: &GameState, who: Entity) -> i32 {
    state.world.get::<&Health>(who).unwrap().current
}

fn creature(state: &mut GameState, at: (i32, i32), hostile: bool) -> Entity {
    let spawn = thing("goblin").at(at.0, at.1).health(10);
    if hostile { spawn.hostile() } else { spawn }.make(state)
}

fn cast_at(state: &mut GameState, spell: Entity, at: (i32, i32)) {
    let player = state.player;
    state.run(Command::from(Cast {
        actor: player,
        spell,
        at,
    }));
}

/// The player with a cooldown discipline for pyromancy and `spell`.
fn with_spell(spell: crate::spawn::Spawn) -> (GameState, Entity) {
    let mut state = bare_state();
    see_everything(&mut state);
    let player = state.player;
    let _ = state.world.insert_one(
        player,
        CooldownCasting {
            school: School::Pyromancy,
            ticks_per_power: 100,
            stat: Stat::Willpower,
        },
    );
    let spell = spell.attached_to(player).make(&mut state);
    (state, spell)
}

fn chain_bolt() -> crate::spawn::Spawn {
    thing("chain lightning")
        .spell(School::Pyromancy, 6, 1)
        .spell_damage(3, 3)
        .with(Chain { jumps: 2, reach: 3 })
}

#[test]
fn a_chain_leaps_to_the_nearest_enemies_and_spares_friends() {
    let (mut state, chain) = with_spell(chain_bolt());
    let first = creature(&mut state, (3, 1), true);
    let friend = creature(&mut state, (4, 1), false);
    let second = creature(&mut state, (5, 2), true);
    let far = creature(&mut state, (12, 1), true);
    cast_at(&mut state, chain, (3, 1));
    assert_eq!(
        (
            health(&state, first),
            health(&state, friend),
            health(&state, second),
            health(&state, far),
        ),
        (7, 10, 7, 10),
        "two leaps were allowed but only one enemy is within reach"
    );
}

#[test]
fn a_chain_never_hits_the_same_creature_twice() {
    let (mut state, chain) = with_spell(chain_bolt());
    let only = creature(&mut state, (3, 1), true);
    cast_at(&mut state, chain, (3, 1));
    assert_eq!(health(&state, only), 7);
}

fn rune_spell() -> crate::spawn::Spawn {
    thing("fire rune")
        .spell(School::Pyromancy, 6, 1)
        .spell_damage(4, 4)
        .area(Shape::Burst { radius: 1 }, Hits::All, 0)
        .with(Delay { ticks: 300 })
}

fn rune(state: &GameState) -> Entity {
    state
        .world
        .query::<(Entity, &Blast)>()
        .iter()
        .map(|(entity, _)| entity)
        .next()
        .unwrap()
}

#[test]
fn a_delayed_spell_leaves_a_rune_that_bursts_on_who_is_there_then() {
    let (mut state, spell) = with_spell(rune_spell());
    let early = creature(&mut state, (5, 2), true);
    cast_at(&mut state, spell, (5, 1));
    assert_eq!(health(&state, early), 10, "nothing happens yet");
    let rune = rune(&state);
    assert_eq!(ranged::position(&state, rune), Some((5, 1)));

    let _ = state.world.insert_one(early, Position { x: 9, y: 9 });
    let late = creature(&mut state, (6, 1), true);
    state.now = state.now.after(300);
    state.run(Command::from(crate::verbs::ExpireEffect(rune)));
    assert!(!state.world.contains(rune));
    assert_eq!((health(&state, early), health(&state, late)), (10, 6));
}

#[test]
fn a_rune_waits_for_its_timestamps_and_can_be_delayed() {
    let (mut state, spell) = with_spell(rune_spell());
    let victim = creature(&mut state, (5, 2), true);
    cast_at(&mut state, spell, (5, 1));
    let rune = rune(&state);
    state.run(Command::from(crate::verbs::ModifyDuration {
        effect: rune,
        change: crate::effect::DurationChange::AddTicks(200),
    }));
    state.now = state.now.after(300);
    state.run(Command::from(crate::verbs::ExpireEffect(rune)));
    assert!(state.world.contains(rune), "not due yet");
    assert_eq!(health(&state, victim), 10);
    state.now = state.now.after(200);
    state.run(Command::from(crate::verbs::ExpireEffect(rune)));
    assert_eq!(health(&state, victim), 6);
}

fn bolt() -> crate::spawn::Spawn {
    thing("firebolt")
        .spell(School::Pyromancy, 6, 1)
        .spell_damage(3, 3)
}

/// Sets the spell stream so that the next draw is under `COVER_BP`
/// (`stopped`) or over it.
fn rig_cover_roll(state: &mut GameState, stopped: bool) {
    use rand::SeedableRng;
    for seed in 0u64.. {
        let roll = Pcg64::seed_from_u64(seed).random_range(0..FIZZLE_CERTAIN);
        if (roll < ranged::COVER_BP.unsigned_abs()) == stopped {
            state.rngs.spell = Pcg64::seed_from_u64(seed);
            return;
        }
    }
}

/// A boulder at (4, 1), a hostile at (5, 1) behind it, the player at (1, 1).
fn behind_a_boulder(spell: crate::spawn::Spawn) -> (GameState, Entity, Entity) {
    let (mut state, spell) = with_spell(spell);
    state.map.set(4, 1, Tile::Boulder);
    let victim = creature(&mut state, (5, 1), true);
    (state, spell, victim)
}

#[test]
fn a_bolt_across_a_boulder_beside_its_victim_is_stopped_on_a_roll_under_cover() {
    let (mut state, spell, victim) = behind_a_boulder(bolt());
    rig_cover_roll(&mut state, true);
    cast_at(&mut state, spell, (5, 1));
    assert_eq!(health(&state, victim), 10, "stopped");
    assert_eq!(
        crate::testkit::last_log(&state),
        "The firebolt strikes the boulder."
    );
    let recharging = ready_cast(&state, state.player, spell).is_err();
    assert!(recharging, "a stopped bolt is still paid for");

    let (mut state, spell, victim) = behind_a_boulder(bolt());
    rig_cover_roll(&mut state, false);
    cast_at(&mut state, spell, (5, 1));
    assert_eq!(health(&state, victim), 7, "a roll over it gets through");
}

#[test]
fn a_bolt_with_the_boulder_beside_the_caster_is_not_stopped() {
    let (mut state, spell) = with_spell(bolt());
    state.map.set(2, 1, Tile::Boulder);
    let victim = creature(&mut state, (5, 1), true);
    let before = state.rngs.spell.clone();
    cast_at(&mut state, spell, (5, 1));
    assert_eq!(health(&state, victim), 7);
    assert_eq!(state.rngs.spell, before, "no roll without cover");
}

#[test]
fn the_aim_preview_names_cover_for_a_bolt_only_when_covered() {
    use crate::aim::{Shot, aim};
    use crate::view::ItemRef;
    let (state, spell, _) = behind_a_boulder(bolt());
    let shot = Shot::Cast(ItemRef::of(&state.world, spell).unwrap());
    assert_eq!(aim(&state, shot, (5, 1)).unwrap().hit.cover_bp, 2_500);
    assert_eq!(aim(&state, shot, (3, 1)).unwrap().hit.cover_bp, 0);
}

#[test]
fn a_burst_a_beam_and_a_summons_ignore_cover() {
    let wolf = |state: &GameState| state.blueprints.id("SpiritWolf").unwrap();
    let (probe, _) = with_spell(bolt());
    let call = Summon {
        blueprint: wolf(&probe),
        count: 1,
        lifetime: 100,
    };
    let spells = [
        bolt().area(Shape::Burst { radius: 1 }, Hits::All, 0),
        bolt().area(Shape::Beam, Hits::All, 0),
        thing("call").spell(School::Pyromancy, 6, 1).with(call),
    ];
    for spell in spells {
        let (mut state, spell, victim) = behind_a_boulder(spell);
        let before = state.rngs.spell.clone();
        let ready = ready_cast(&state, state.player, spell).unwrap();
        assert!(!is_missile(&ready));
        let aimed = footprint(&state, state.player, &ready, (5, 1), &mut before.clone());
        assert_eq!(cover_bp(&state, state.player, &ready, &aimed.unwrap()), 0);
        cast_at(&mut state, spell, (5, 1));
        assert!(health(&state, victim) <= 10);
        assert!(
            !crate::testkit::last_log(&state).contains("boulder"),
            "never stopped"
        );
    }
}

/// A goblin shaman at `at` with blood magic and a blood bolt.
fn shaman(state: &mut GameState, at: (i32, i32), health: i32) -> Entity {
    let shaman = thing("goblin shaman")
        .at(at.0, at.1)
        .health(health)
        .hostile()
        .with(BloodCasting {
            school: School::Hemomancy,
            hp_per_power: 1,
            stat: Stat::Willpower,
        })
        .with(SpellAi)
        .make(state);
    thing("blood bolt")
        .spell(School::Hemomancy, 5, 2)
        .spell_damage(2, 4)
        .attached_to(shaman)
        .make(state);
    shaman
}

#[test]
fn a_shaman_casts_at_the_player_in_view_and_range() {
    let mut state = bare_state();
    see_everything(&mut state);
    let shaman = shaman(&mut state, (4, 1), 10);
    let command = crate::ai::decide(&state, shaman);
    assert!(
        matches!(command, Command::Cast(Cast { actor, at: (1, 1), .. }, _) if actor == shaman),
        "{command:?}"
    );
    state.run(command);
    assert_eq!(health(&state, shaman), 8, "two HP of blood");
    assert!(health(&state, state.player) < 20);
}

#[test]
fn a_shaman_too_weak_to_bleed_fights_by_hand() {
    let mut state = bare_state();
    see_everything(&mut state);
    let shaman = shaman(&mut state, (4, 1), 2);
    assert_eq!(
        crate::ai::decide(&state, shaman),
        Command::from(crate::command::Move {
            actor: shaman,
            dir: crate::input::Dir::W
        })
    );
}

#[test]
fn a_shaman_will_not_bolt_through_its_own_side() {
    let mut state = bare_state();
    see_everything(&mut state);
    let shaman = shaman(&mut state, (4, 1), 10);
    creature(&mut state, (3, 1), true);
    assert!(!matches!(
        crate::ai::decide(&state, shaman),
        Command::Cast(..)
    ));
}
