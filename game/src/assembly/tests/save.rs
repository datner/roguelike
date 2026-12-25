use crate::base::blueprints::Blueprints;
use crate::base::components::{Dead, Name, Throwable};
use crate::base::damage_type::Armor;
use crate::base::entity::{
    Area, Attachments, Binding, Bleeding, CooldownCasting, Deflect, Discovered, EffectTarget,
    Familiarity, Footwork, Found, Graze, Item, Learner, Mana, ManaCasting, Position, Proficiency,
    Recharging, RestBudget, Skills, SpawnSeq, Style, Summon, SummonLimit, Summoned, Timed, Trains,
};
use crate::base::entity::{
    Attuned, Blow, Dash, Lesson, Loose, OffBalance, Performed, Sighted, Stamina, Studied, Technique,
};
use crate::base::state::GameState;
use crate::base::time::{Tick, Timer};
use crate::command::Wait;
use crate::testkit::Kit;
use hecs::Entity;

use crate::base::save::*;
use crate::command::{Attack, Command};
use crate::entity::{DamageTypeId, Stat};
use crate::input::{Dir, PlayerAction};
use crate::map::Grid;
use crate::map::Tile;
use crate::spawn::Spawn;
use crate::testkit::thing;
use crate::testkit::{bare_state, test_blueprints};
use crate::time::{Step, step, take_turn};
use crate::verbs::{ApplyEffect, Die};

fn data_blueprints() -> Blueprints {
    let dir = crate::testkit::data();
    crate::testkit::load(&dir).unwrap()
}

/// A new game on the caves' first floor: the shipped content without
/// its camp, so there is something to fight and save.
fn new_game(seed: u64) -> GameState {
    crate::start::new(seed, crate::base::camp::with_camp(data_blueprints(), None)).unwrap()
}

fn reload(state: &GameState, blueprints: Blueprints) -> GameState {
    crate::save::from_ron(&to_ron(state).unwrap(), blueprints).unwrap()
}

#[test]
fn select_iterates_in_spawn_order_after_a_reload() {
    let state = new_game(7);
    let loaded = reload(
        &state,
        crate::base::camp::with_camp(data_blueprints(), None),
    );
    let order = |state: &GameState| -> Vec<(u64, hecs::Entity)> {
        state
            .select::<(&crate::entity::SpawnSeq, hecs::Entity)>()
            .iter()
            .map(|(seq, entity)| (seq.0, entity))
            .collect()
    };
    for state in [&state, &loaded] {
        let seqs: Vec<u64> = order(state).iter().map(|&(seq, _)| seq).collect();
        assert!(seqs.len() > 1);
        assert!(seqs.windows(2).all(|pair| pair[0] < pair[1]), "{seqs:?}");
    }
    let seqs =
        |state: &GameState| -> Vec<u64> { order(state).iter().map(|&(seq, _)| seq).collect() };
    assert_eq!(seqs(&state), seqs(&loaded));
}

#[test]
fn vaults_survive_a_round_trip() {
    let mut state = new_game(1);
    *state.vaults_mut() = vec![crate::vault::Placed {
        key: "Test".to_string(),
        footprint: vec![(3, 4), (4, 4)],
        things: vec![(
            (3, 4),
            crate::vault::Thing {
                blueprint: Some("Bone".to_string()),
                asleep: true,
                ..Default::default()
            },
        )],
    }];
    let back = reload(
        &state,
        crate::base::camp::with_camp(data_blueprints(), None),
    );
    assert_eq!(back.vaults(), state.vaults());
}

#[test]
fn a_rope_tile_survives_a_round_trip() {
    let mut state = new_game(1);
    let at = *state
        .part::<crate::entity::Position>(state.player())
        .expect("the player has a position");
    state.board.terrain.set(at.x, at.y, crate::map::Tile::Rope);
    let loaded = reload(
        &state,
        crate::base::camp::with_camp(data_blueprints(), None),
    );
    assert!(
        loaded.board.terrain == state.board.terrain,
        "the terrain differs after a reload"
    );
}

#[test]
fn a_reloaded_game_sees_what_the_saved_one_saw() {
    let state = new_game(3);
    let text = to_ron(&state).unwrap();
    assert!(!text.contains("visible") && !text.contains("los:") && !text.contains("lit:"));
    let loaded = reload(
        &state,
        crate::base::camp::with_camp(data_blueprints(), None),
    );
    let (was, now) = (&state.board.memory, &loaded.board.memory);
    assert!(
        was.visible.cells().iter().any(|&seen| seen),
        "the view is not empty"
    );
    assert!(was.visible == now.visible && was.los == now.los && was.lit == now.lit);
}

#[test]
fn a_reloaded_game_stands_where_the_saved_one_did() {
    let state = new_game(1);
    let loaded = reload(
        &state,
        crate::base::camp::with_camp(data_blueprints(), None),
    );
    super::stands::agrees(&loaded);
    for (entity, at) in loaded.select::<(Entity, &crate::entity::Position)>().iter() {
        assert!(loaded.at((at.x, at.y)).things().any(|e| e == entity));
    }
}

#[test]
fn a_round_trip_keeps_every_tiles_order() {
    let state = new_game(1);
    let loaded = reload(
        &state,
        crate::base::camp::with_camp(data_blueprints(), None),
    );
    let seqs = |state: &GameState, at: (i32, i32)| -> Vec<u64> {
        state
            .at(at)
            .things()
            .filter_map(|e| state.part::<crate::entity::SpawnSeq>(e).map(|s| s.0))
            .collect()
    };
    for (at,) in state.select::<(&crate::entity::Position,)>().iter() {
        let tile = (at.x, at.y);
        let saved = seqs(&state, tile);
        assert!(saved.windows(2).all(|p| p[0] < p[1]), "{tile:?}: {saved:?}");
        assert_eq!(saved, seqs(&loaded, tile), "{tile:?}");
    }
}

fn goblin(state: &GameState) -> Option<Entity> {
    state
        .select::<(Entity, &Name)>()
        .iter()
        .find(|(_, name)| name.0 == "goblin")
        .map(|(entity, _)| entity)
}

fn goblins(state: &GameState) -> Vec<Position> {
    state
        .select::<(&Name, &Position)>()
        .without::<&Dead>()
        .iter()
        .filter(|(name, _)| name.0 == "goblin")
        .map(|(_, pos)| *pos)
        .collect()
}

/// Steps along a shortest path to the nearest goblin (attacking once
/// adjacent), or waits. Decided from the state, so both runs issue the
/// same inputs.
fn scripted_turn(state: &mut GameState) {
    let toward = state
        .part::<Position>(state.player())
        .and_then(|from| first_step((from.x, from.y), state, &goblins(state)));
    let action = match toward {
        Some(dir) => PlayerAction::Move(dir),
        None => PlayerAction::Wait,
    };
    take_turn(state, action);
}

/// Breadth-first over walkable ground (doors too) from `from` until a
/// goblin tile; the first step of that path.
fn first_step(from: (i32, i32), state: &GameState, goblins: &[Position]) -> Option<Dir> {
    let terrain = &state.board.terrain;
    let mut first: Grid<Option<Dir>> = Grid::new(terrain.width, terrain.height, None);
    let mut queue = std::collections::VecDeque::new();
    for dir in Dir::ALL {
        let (dx, dy) = dir.delta();
        let next = (from.0 + dx, from.1 + dy);
        if Tile::is_way(terrain.get(next.0, next.1)) {
            first.set(next.0, next.1, Some(dir));
            queue.push_back(next);
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        let dir = first.get(x, y).copied().flatten()?;
        if goblins.contains(&Position { x, y }) {
            return Some(dir);
        }
        for next_dir in Dir::ALL {
            let (dx, dy) = next_dir.delta();
            let next = (x + dx, y + dy);
            if next != from
                && Tile::is_way(terrain.get(next.0, next.1))
                && first.get(next.0, next.1) == Some(&None)
            {
                first.set(next.0, next.1, Some(dir));
                queue.push_back(next);
            }
        }
    }
    None
}

#[test]
fn a_reloaded_game_continues_exactly_like_an_uninterrupted_one() {
    let (n, m) = (20, 130);
    let mut uninterrupted = new_game(42);
    for _ in 0..n + m {
        scripted_turn(&mut uninterrupted);
    }

    let mut first = new_game(42);
    for _ in 0..n {
        scripted_turn(&mut first);
    }
    let mut resumed = reload(&first, data_blueprints());
    for _ in 0..m {
        scripted_turn(&mut resumed);
    }

    assert!(
        uninterrupted.now > new_game(42).now && !uninterrupted.log.is_empty(),
        "the script acted"
    );
    crate::testkit::same_save(&to_ron(&resumed).unwrap(), &to_ron(&uninterrupted).unwrap());
    assert!(resumed.log == uninterrupted.log, "the logs differ");
    assert_eq!(resumed.now, uninterrupted.now);
}

#[test]
fn saving_a_loaded_game_reproduces_the_save() {
    let mut state = new_game(7);
    for _ in 0..3 {
        scripted_turn(&mut state);
    }
    let saved = to_ron(&state).unwrap();
    let loaded = crate::save::from_ron(&saved, data_blueprints()).unwrap();
    crate::testkit::same_save(&to_ron(&loaded).unwrap(), &saved);
    assert!(
        loaded.board.memory.visible == state.board.memory.visible,
        "the seen tiles differ after a reload"
    );
}

/// Steps the scheduler until no bleed is left; returns that tick.
fn bleed_expiry(state: &mut GameState) -> Tick {
    while state.select::<&Bleeding>().iter().count() > 0 {
        if matches!(step(state), Step::PlayerReady) {
            take_turn(state, PlayerAction::Wait);
        }
    }
    state.now
}

#[test]
fn the_rest_budget_and_the_pending_tick_survive_a_round_trip() {
    let mut state = new_game(4);
    // Loading looks around; so must the game it is compared with.
    state.run(crate::base::command::Command::UpdateFov);
    let player = state.player();
    state.give(player, RestBudget { left: 7 });
    let loaded = reload(
        &state,
        crate::base::camp::with_camp(data_blueprints(), None),
    );
    let budget = *loaded.part::<RestBudget>(loaded.player()).unwrap();
    assert_eq!(budget, RestBudget { left: 7 });
    assert!(
        loaded
            .timers
            .queue
            .values()
            .any(|&timer| timer == Timer::Regenerate(loaded.player()))
    );
    crate::testkit::same_save(&to_ron(&loaded).unwrap(), &to_ron(&state).unwrap());
}

#[test]
fn a_salvage_with_no_recipe_survives_a_round_trip() {
    let mut state = bare_state();
    thing("page")
        .item()
        .at(1, 1)
        .with(crate::entity::Salvage {
            recipe: None,
            returns: vec!["page".into()],
        })
        .make(&mut state);
    take_turn(&mut state, PlayerAction::PickUp);
    let loaded = reload(&state, test_blueprints());
    crate::testkit::same_save(&to_ron(&loaded).unwrap(), &to_ron(&state).unwrap());
    let kept = loaded
        .select::<&crate::entity::Salvage>()
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].recipe, None);
}

#[test]
fn a_carried_inventory_survives_a_round_trip() {
    let mut state = bare_state();
    for name in ["first", "second"] {
        thing(name).item().at(1, 1).make(&mut state);
    }
    take_turn(&mut state, PlayerAction::PickUp);
    let names = |state: &GameState| -> Vec<String> {
        crate::view::inventory_view(state)
            .into_iter()
            .map(|item| item.name)
            .collect()
    };
    assert_eq!(names(&state), ["first", "second"]);

    state.explore_items = crate::explore::ExploreItems::PickUp;
    let loaded = reload(&state, test_blueprints());
    assert_eq!(names(&loaded), ["first", "second"]);
    assert_eq!(loaded.explore_items, crate::explore::ExploreItems::PickUp);
    crate::testkit::same_save(&to_ron(&loaded).unwrap(), &to_ron(&state).unwrap());
}

#[test]
fn a_quiver_its_arrows_and_a_nocked_arrow_survive_a_round_trip() {
    use crate::entity::{Ammo, AmmoKind, Launcher, Projectile, Quiver};
    let mut state = bare_state();
    let arrow = || {
        thing("arrow").item().ammo(AmmoKind::Arrow).projectile(
            1,
            3,
            &[DamageTypeId::PIERCING],
            2500,
        )
    };
    let bow = thing("bow")
        .item()
        .launcher(8, AmmoKind::Arrow, Stat::Agility)
        .equipped_on(state.player(), 3)
        .make(&mut state);
    let quiver = thing("quiver")
        .item()
        .quiver(AmmoKind::Arrow, 10)
        .equipped_on(state.player(), 2)
        .make(&mut state);
    for _ in 0..2 {
        let loaded = arrow().make(&mut state);
        state.stow(quiver, loaded);
    }
    let nocked = arrow().make(&mut state);
    state.stow(bow, nocked);

    let loaded = reload(&state, test_blueprints());
    let worn = crate::equipment::equipped(loaded.reads(), loaded.player());
    let find = |has: fn(crate::base::state::EntityView<'_>) -> bool| {
        worn.iter()
            .map(|&(item, _)| item)
            .find(|&item| loaded.entity(item).is_some_and(has))
    };
    let bow = find(|e| e.has::<Launcher>()).unwrap();
    let quiver = find(|e| e.has::<Quiver>()).unwrap();
    assert_eq!(crate::holding::carried(loaded.reads(), quiver).len(), 2);
    let nocked = crate::holding::carried(loaded.reads(), bow);
    assert_eq!(nocked.len(), 1);
    assert!(loaded.part::<Ammo>(nocked[0]).is_some());
    assert_eq!(loaded.part::<Projectile>(nocked[0]).unwrap().break_bp, 2500);
    crate::testkit::same_save(&to_ron(&loaded).unwrap(), &to_ron(&state).unwrap());
}

#[test]
fn a_recharging_technique_survives_a_round_trip() {
    let mut state = bare_state();
    let player = state.player();
    let book = state.blueprints.skills();
    let technique = Technique {
        domain: crate::skill::Domain::Martial,
        reach: 2,
        recharge: 500,
        stamina: 1,
        requires: vec![
            crate::entity::Need::Wielding(vec![book.id("Pierce").unwrap()]),
            crate::entity::Need::Skill(book.id("Dagger").unwrap(), 3),
            crate::entity::Need::Part(crate::entity::PartKind::Feet),
        ],
        riders: vec![
            crate::entity::Rider::Shove { tiles: 2 },
            crate::entity::Rider::Effect(state.blueprints.id("Bleeding").unwrap()),
        ],
        uses: Some(vec![book.id("Unarmed").unwrap()]),
        bonuses: vec![crate::entity::StyleBonus {
            style: book.id("Dagger").unwrap(),
            from_level: 5,
            accuracy: 1,
            damage_pct: 10,
            recharge_pct: -40,
            stamina_pct: -50,
            riders: vec![crate::entity::Rider::Shove { tiles: 1 }],
        }],
        combo: Some(crate::entity::Combo {
            group: "tri-sword".to_string(),
            step: 2,
            accuracy: 1,
            damage_pct: 15,
            riders: Vec::new(),
            xp_pct: 50,
        }),
    };
    let lunge = thing("lunge")
        .with(technique.clone())
        .with(Dash {
            tiles: 1,
            away: false,
        })
        .with(Loose {
            accuracy: 1,
            damage_pct: 10,
        })
        .with(Blow {
            accuracy: 2,
            damage_pct: 25,
            unarmed: true,
            mastery: 4,
        })
        .attached_to(player)
        .make(&mut state);
    state.give(
        player,
        Stamina(crate::entity::Pool {
            value: 4,
            max: 10,
            as_of: Tick::default(),
            regen_ticks: 300,
            growth: Vec::new(),
        }),
    );
    crate::spell::recharge(&mut state, lunge, 500);
    state.give(
        player,
        Performed {
            group: "tri-sword".to_string(),
            step: 1,
            chain: 1,
        },
    );
    let goblin = thing("goblin").at(3, 1).health(5).make(&mut state);
    thing("reeling")
        .with(OffBalance { bonus_pct: 25 })
        .with(crate::entity::Timed {
            start: Tick::default(),
            duration: 300,
        })
        .attached_to(goblin)
        .make(&mut state);

    let loaded = reload(&state, test_blueprints());
    let known = crate::technique::known(loaded.reads(), loaded.player());
    assert_eq!(known.len(), 1);
    assert_eq!(*loaded.part::<Technique>(known[0]).unwrap(), technique);
    assert!(
        loaded
            .part::<Recharging>(known[0])
            .unwrap()
            .0
            .is_active(loaded.now)
    );
    crate::testkit::same_save(&to_ron(&loaded).unwrap(), &to_ron(&state).unwrap());
}

#[test]
fn a_known_and_a_followed_style_survive_a_round_trip() {
    let mut state = bare_state();
    let player = state.player();
    let book = state.blueprints.skills();
    let style = Style {
        domains: vec![crate::skill::Domain::Martial],
        skill: book.id("Dagger").unwrap(),
        follows: vec![book.id("Melee").unwrap()],
        wielding: vec![book.id("Dagger").unwrap()],
        principles: vec![crate::entity::Principle {
            from_level: 5,
            does: crate::entity::Does::Riposte,
        }],
        invents: vec![(3, state.blueprints.id("Bleeding").unwrap())],
        thrives: vec![("Embers".into(), 50)],
    };
    thing("knifework")
        .with(style.clone())
        .carried_by(player)
        .make(&mut state);
    thing("fencing")
        .with(style.clone())
        .attached_to(player)
        .make(&mut state);

    let loaded = reload(&state, test_blueprints());
    let known = crate::style::known(loaded.reads(), loaded.player());
    assert_eq!(known.len(), 2);
    for thing in known {
        assert_eq!(*loaded.part::<Style>(thing).unwrap(), style);
    }
    assert_eq!(
        crate::style::followed(loaded.reads(), loaded.player()).len(),
        1
    );
    crate::testkit::same_save(&to_ron(&loaded).unwrap(), &to_ron(&state).unwrap());
}

#[test]
fn a_lesson_and_what_was_studied_survive_a_round_trip() {
    let mut state = bare_state();
    let player = state.player();
    let dagger = state.blueprints.skills().id("Dagger").unwrap();
    thing("manual")
        .item()
        .with(Lesson(vec![(dagger, 150)]))
        .carried_by(player)
        .make(&mut state);
    state.give(player, Studied(vec!["primer".into()]));
    state.give(player, Sighted(vec!["goblin".into()]));
    state.give(player, Attuned(vec!["firebolt".into()]));

    let loaded = reload(&state, test_blueprints());
    let manual = crate::holding::carried(loaded.reads(), loaded.player())[0];
    assert_eq!(
        *loaded.part::<Lesson>(manual).unwrap(),
        Lesson(vec![(dagger, 150)])
    );
    assert_eq!(
        *loaded.part::<Studied>(loaded.player()).unwrap(),
        Studied(vec!["primer".into()])
    );
    assert_eq!(
        *loaded.part::<Sighted>(loaded.player()).unwrap(),
        Sighted(vec!["goblin".into()])
    );
    assert_eq!(
        *loaded.part::<Attuned>(loaded.player()).unwrap(),
        Attuned(vec!["firebolt".into()])
    );
}

#[test]
fn discoveries_and_proficiencies_survive_a_round_trip() {
    let mut state = bare_state();
    let player = state.player();
    state.give(player, Discovered(vec!["Footwork".into()]));
    thing("footwork")
        .with(Proficiency)
        .with(Footwork { perfect_bp: 500 })
        .attached_to(player)
        .make(&mut state);

    let loaded = reload(&state, test_blueprints());
    let player = loaded.player();
    assert_eq!(
        *loaded.part::<Discovered>(player).unwrap(),
        Discovered(vec!["Footwork".into()])
    );
    let footwork = crate::holding::attached(loaded.reads(), player)[0];
    assert!(loaded.part::<Proficiency>(footwork).is_some());
    assert_eq!(
        *loaded.part::<Footwork>(footwork).unwrap(),
        Footwork { perfect_bp: 500 }
    );
}

#[test]
fn graze_and_deflect_chances_survive_a_round_trip() {
    let mut state = bare_state();
    let player = state.player();
    thing("rapier")
        .weapon(1, 6, Stat::Agility)
        .with(Graze(4_000))
        .equipped_on(player, 2)
        .make(&mut state);
    thing("buckler")
        .with(Deflect(2_000))
        .equipped_on(player, 3)
        .make(&mut state);

    let loaded = reload(&state, test_blueprints());
    let worn = crate::equipment::equipped(loaded.reads(), loaded.player());
    let has = |part| worn.iter().find(|&&(_, on)| on == part).unwrap().0;
    assert_eq!(*loaded.part::<Graze>(has(2)).unwrap(), Graze(4_000));
    assert_eq!(*loaded.part::<Deflect>(has(3)).unwrap(), Deflect(2_000));
}

#[test]
fn skills_familiarity_and_what_a_weapon_trains_survive_a_round_trip() {
    let mut state = bare_state();
    let player = state.player();
    let book = state.blueprints.skills();
    let (melee, dagger) = (book.id("Melee").unwrap(), book.id("Dagger").unwrap());
    state.give(player, Learner);
    let goblin = thing("goblin")
        .health(50)
        .hostile()
        .at(2, 1)
        .make(&mut state);
    thing("knife")
        .weapon(1, 3, Stat::Agility)
        .with(Trains(vec![dagger]))
        .equipped_on(player, 2)
        .make(&mut state);
    state.run(
        Attack {
            attacker: player,
            target: goblin,
        }
        .into(),
    );
    let skills = (*state.part::<Skills>(player).unwrap()).clone();
    let familiarity = (*state.part::<Familiarity>(player).unwrap()).clone();
    assert!(skills.xp(melee) > 0 && skills.xp(dagger) > 0);

    let loaded = reload(&state, test_blueprints());
    let player = loaded.player();
    assert!(loaded.part::<Learner>(player).is_some());
    assert_eq!(*loaded.part::<Skills>(player).unwrap(), skills);
    assert_eq!(*loaded.part::<Familiarity>(player).unwrap(), familiarity);
    let (knife, _) = crate::equipment::equipped(loaded.reads(), player)[0];
    assert_eq!(*loaded.part::<Trains>(knife).unwrap(), Trains(vec![dagger]));
    crate::testkit::same_save(&to_ron(&loaded).unwrap(), &to_ron(&state).unwrap());
}

#[test]
fn a_patch_of_caltrops_survives_a_round_trip() {
    let mut state = bare_state();
    let hazard = crate::entity::Hazard {
        min: 1,
        max: 3,
        types: crate::damage_type::DamageTypes::of(&[DamageTypeId::PIERCING]),
        opens: true,
    };
    thing("caltrops").with(hazard).at(3, 1).make(&mut state);

    let loaded = reload(&state, test_blueprints());
    let found: Vec<crate::entity::Hazard> = loaded
        .select::<&crate::entity::Hazard>()
        .iter()
        .copied()
        .collect();
    assert_eq!(found, [hazard]);
}

#[test]
fn a_throwable_item_and_its_damage_kinds_survive_a_round_trip() {
    let mut state = bare_state();
    let dagger = thing("dagger")
        .item()
        .throwable(
            6,
            (1, 2),
            Stat::Agility,
            &[DamageTypeId::SLASHING, DamageTypeId::PIERCING],
        )
        .carried_by(state.player())
        .make(&mut state);
    let before = *state.part::<Throwable>(dagger).unwrap();

    let loaded = reload(&state, test_blueprints());
    let carried = crate::holding::carried(loaded.reads(), loaded.player());
    assert_eq!(*loaded.part::<Throwable>(carried[0]).unwrap(), before);
}

#[test]
fn a_recharging_spell_and_its_discipline_survive_a_round_trip() {
    let mut state = bare_state();
    let player = state.player();
    state.give(
        player,
        CooldownCasting {
            school: crate::entity::School::Pyromancy,
            ticks_per_power: 300,
            stat: crate::entity::Stat::Willpower,
        },
    );
    let spell = thing("firebolt")
        .spell(crate::entity::School::Pyromancy, 6, 2)
        .spell_damage(3, 3)
        .attached_to(player)
        .make(&mut state);
    crate::spell::recharge(&mut state, spell, 600);

    let loaded = reload(&state, test_blueprints());
    let known = crate::view::known_spells(&loaded);
    assert_eq!(known.len(), 1);
    let recharging = *loaded.part::<Recharging>(known[0]).unwrap();
    assert_eq!(recharging.0.duration, 600);
    assert_eq!(
        crate::spell::check_cast(&loaded, loaded.player(), known[0], (3, 1)),
        Err("Your firebolt is not ready.".to_string())
    );
}

#[test]
fn a_summon_its_binding_and_the_spell_that_called_it_survive_a_round_trip() {
    let mut state = bare_state();
    let player = state.player();
    let wolf_id = state.blueprints.id("SpiritWolf").unwrap();
    let summon = Summon {
        blueprint: wolf_id,
        count: 1,
        lifetime: 3000,
    };
    thing("summon wolf")
        .spell(crate::entity::School::Arcane, 5, 3)
        .with(summon)
        .attached_to(player)
        .make(&mut state);

    state.give(player, SummonLimit { max: 2 });

    let wolf = thing("spirit wolf")
        .at(2, 1)
        .health(8)
        .summoned_by(player)
        .make(&mut state);
    crate::effect::bind(&mut state, wolf, 3000);

    let loaded = reload(&state, test_blueprints());
    let spell = crate::view::known_spells(&loaded)[0];
    let summon_after = *loaded.part::<Summon>(spell).unwrap();
    assert_eq!(
        summon_after.blueprint,
        loaded.blueprints.id("SpiritWolf").unwrap()
    );
    assert_eq!((summon_after.count, summon_after.lifetime), (1, 3000));
    let (wolf, summoned) = loaded
        .select::<(Entity, &Summoned)>()
        .iter()
        .map(|(entity, summoned)| (entity, *summoned))
        .next()
        .unwrap();
    assert_eq!(summoned.owner, loaded.player());
    let bound = crate::holding::attached(loaded.reads(), wolf)
        .into_iter()
        .any(|effect| {
            loaded
                .entity(effect)
                .is_some_and(|e| e.satisfies::<(&Binding, &Timed)>())
        });
    assert!(bound);
    assert_eq!(loaded.part::<SummonLimit>(loaded.player()).unwrap().max, 2);
}

#[test]
fn a_spells_area_survives_a_round_trip() {
    let mut state = bare_state();
    let player = state.player();
    let spell = thing("fireball")
        .spell(crate::entity::School::Pyromancy, 6, 4)
        .spell_damage(3, 6)
        .area(
            crate::entity::Shape::Burst { radius: 1 },
            crate::entity::Hits::All,
            1,
        )
        .attached_to(player)
        .make(&mut state);
    let before = *state.part::<Area>(spell).unwrap();

    let loaded = reload(&state, test_blueprints());
    let known = crate::view::known_spells(&loaded);
    assert_eq!(*loaded.part::<Area>(known[0]).unwrap(), before);
}

#[test]
fn a_part_spent_mana_pool_and_its_discipline_survive_a_round_trip() {
    let mut state = bare_state();
    let player = state.player();
    let rule = ManaCasting {
        school: crate::entity::School::Arcane,
        mana_per_power: 3,
        stat: crate::entity::Stat::Intelligence,
    };
    let pool = Mana(crate::entity::Pool {
        value: 10,
        max: 10,
        as_of: Tick::default(),
        regen_ticks: 200,
        growth: vec![crate::entity::PoolGrowth {
            stat: crate::entity::Stat::Willpower,
            max: 1,
            regen_bp: 2_000,
        }],
    });
    state.give_all(player, (rule, pool));
    state.now = state.now.after(1_000);
    crate::spell::spend_mana(&mut state, player, 4);
    state.now = state.now.after(250);

    let loaded = reload(&state, test_blueprints());
    let (mana, rates) = crate::spell::pool(loaded.reads(), loaded.player()).unwrap();
    assert_eq!(*loaded.part::<ManaCasting>(loaded.player()).unwrap(), rule);
    assert_eq!(mana, state.part::<Mana>(player).unwrap().0);
    assert_eq!(mana.growth.len(), 1);
    assert_eq!(mana.current(rates, loaded.now), 7);
}

#[test]
fn heat_and_its_discipline_survive_a_round_trip() {
    let mut state = bare_state();
    let player = state.player();
    let rule = crate::entity::HeatCasting {
        school: crate::entity::School::Pyromancy,
        heat_per_power: 4,
        stat: crate::entity::Stat::Willpower,
    };
    let heat = crate::entity::Heat {
        value: 9,
        as_of: Tick::default(),
        decay_ticks: 100,
        limit: 12,
    };
    state.give_all(player, (rule, heat));
    state.now = state.now.after(250);

    let loaded = reload(&state, test_blueprints());
    assert_eq!(
        *loaded
            .part::<crate::entity::HeatCasting>(loaded.player())
            .unwrap(),
        rule
    );
    let read = *loaded.part::<crate::entity::Heat>(loaded.player()).unwrap();
    assert_eq!(read, heat);
    assert_eq!(read.current(loaded.now), 7);
}

#[test]
fn found_and_unfound_floor_items_survive_a_round_trip() {
    let mut state = bare_state();
    thing("found").item().found().at(4, 4).make(&mut state);
    thing("unfound").item().at(5, 4).make(&mut state);
    state.board.terrain.set(6, 4, Tile::StairsDown);

    let loaded = reload(&state, test_blueprints());
    let found: Vec<(String, bool)> = loaded
        .select::<(&Name, &Item, Option<&Found>)>()
        .iter()
        .map(|(name, _, found)| (name.0.clone(), found.is_some()))
        .collect();
    assert_eq!(
        found,
        [("found".to_string(), true), ("unfound".to_string(), false)]
    );
    assert_eq!(loaded.board.terrain.get(6, 4), Some(&Tile::StairsDown));
}

#[test]
fn an_equipped_bleeding_goblin_survives_a_round_trip() {
    let mut state = bare_state();
    let goblin_entity = state.spawn(Spawn::blueprint("Goblin").at(12, 10)).unwrap();
    let blueprint = state.blueprints.id("Bleeding").unwrap();
    state.run(
        ApplyEffect {
            target: goblin_entity,
            blueprint,
            giver: None,
        }
        .into(),
    );
    take_turn(&mut state, PlayerAction::Wait);

    let mut resumed = reload(&state, test_blueprints());

    let goblin_entity = goblin(&resumed).unwrap();
    let carried = crate::holding::attached(resumed.reads(), goblin_entity);
    assert_eq!(carried.len(), 2);
    assert!(resumed.part::<Armor>(carried[0]).is_some());
    let bleed = carried[1];
    assert!(
        resumed
            .entity(bleed)
            .is_some_and(|e| e.satisfies::<(&Bleeding, &Timed)>())
    );
    assert_eq!(
        resumed.part::<EffectTarget>(bleed).unwrap().0,
        goblin_entity
    );

    assert_eq!(bleed_expiry(&mut resumed), bleed_expiry(&mut state));
    assert!(resumed.log == state.log, "the logs differ");
}

#[test]
fn a_save_from_another_version_is_refused() {
    let saved = to_ron(&bare_state()).unwrap();
    let other = saved.replacen(
        &format!("version: {SAVE_VERSION},"),
        &format!("version: {},", SAVE_VERSION + 1),
        1,
    );
    assert_ne!(other, saved);
    let err = crate::save::from_ron(&other, test_blueprints())
        .err()
        .unwrap();
    assert!(
        matches!(err, LoadError::Version { found, expected: SAVE_VERSION } if found == SAVE_VERSION + 1),
        "{err}"
    );

    let different_layout = "(version: 0, whatever: [1, 2])";
    let err = crate::save::from_ron(different_layout, test_blueprints())
        .err()
        .unwrap();
    assert!(matches!(err, LoadError::Version { found: 0, .. }), "{err}");
    assert_eq!(
        err.to_string(),
        format!("save format version 0 is not supported (this build reads version {SAVE_VERSION})")
    );
}

#[test]
fn a_save_naming_an_unknown_blueprint_is_refused() {
    let saved = to_ron(&new_game(1)).unwrap();
    assert!(
        saved.contains("\"Bleeding\""),
        "the goblin's knife is saved"
    );
    let broken = saved.replace("\"Bleeding\"", "\"Nope\"");
    let err = crate::save::from_ron(&broken, data_blueprints())
        .err()
        .unwrap();
    assert!(matches!(&err, LoadError::UnknownBlueprint(name) if name == "Nope"));
    assert_eq!(err.to_string(), "save refers to unknown blueprint \"Nope\"");
}

#[test]
fn saving_mid_turn_is_refused() {
    let mut state = bare_state();
    let player = state.player();
    state
        .commands_mut()
        .push_back(Command::from(Wait { actor: player }));
    assert!(matches!(to_ron(&state), Err(SaveError::CommandsPending(1))));
}

#[test]
fn an_entity_without_a_spawn_seq_fails_the_save() {
    let mut state = bare_state();
    let rock = thing("rock").make(&mut state);
    // Stands in for an entity created outside `GameState::spawn`.
    state.take::<SpawnSeq>(rock).unwrap();
    let err = to_ron(&state).err().unwrap();
    assert!(matches!(err, SaveError::MissingSpawnSeq(1)));
    assert_eq!(
        err.to_string(),
        "1 entity(ies) have no SpawnSeq; entities must be created with GameState::spawn"
    );
}

#[test]
fn spawned_equipment_gets_a_spawn_seq_after_its_owner() {
    let mut state = bare_state();
    let goblin = state.spawn(Spawn::blueprint("Goblin")).unwrap();
    let armor = state.part::<Attachments>(goblin).unwrap().0[0];
    let seq = |entity| *state.part::<SpawnSeq>(entity).unwrap();
    assert_eq!(seq(armor), SpawnSeq(seq(goblin).0 + 1));
}

#[test]
fn a_save_with_an_entity_missing_its_spawn_seq_is_refused() {
    let saved = to_ron(&bare_state()).unwrap();
    let broken: String = saved
        .lines()
        .filter(|line| !line.trim_start().starts_with("SpawnSeq("))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_ne!(broken, saved);
    let err = crate::save::from_ron(&broken, test_blueprints())
        .err()
        .unwrap();
    assert!(matches!(err, LoadError::MissingSpawnSeq(0)));
    assert_eq!(err.to_string(), "saved entity 0 has no SpawnSeq");
}

#[test]
fn a_component_the_format_does_not_know_fails_the_save() {
    let mut state = bare_state();
    state.give(state.player(), 7_u8);
    assert!(matches!(
        to_ron(&state),
        Err(SaveError::UnknownComponent(0))
    ));
}

#[test]
fn a_timer_for_a_despawned_entity_stays_queued() {
    let mut state = bare_state();
    let goblin_entity = state.spawn(Spawn::blueprint("Goblin").at(12, 10)).unwrap();
    let blueprint = state.blueprints.id("Bleeding").unwrap();
    state.commands_mut().push_back(
        ApplyEffect {
            target: goblin_entity,
            blueprint,
            giver: None,
        }
        .into(),
    );
    state.run(
        Die {
            entity: goblin_entity,
        }
        .into(),
    );
    let queued = state.timers.len();
    assert!(queued > 0);

    let loaded = reload(&state, test_blueprints());
    assert_eq!(loaded.timers.len(), queued);
    assert_eq!(loaded.timers.next_due(), state.timers.next_due());
    assert_eq!(
        loaded.timers.queue.keys().collect::<Vec<_>>(),
        state.timers.queue.keys().collect::<Vec<_>>()
    );
}

#[test]
fn a_holders_home_survives_a_round_trip() {
    let mut state = new_game(4);
    state.run(crate::base::command::Command::UpdateFov);
    let player = state.player();
    state.give(player, crate::entity::Home { x: 3, y: 4 });
    let loaded = reload(
        &state,
        crate::base::camp::with_camp(data_blueprints(), None),
    );
    assert_eq!(
        *loaded.part::<crate::entity::Home>(loaded.player()).unwrap(),
        crate::entity::Home { x: 3, y: 4 }
    );
    crate::testkit::same_save(&to_ron(&loaded).unwrap(), &to_ron(&state).unwrap());
}

#[test]
fn a_flight_and_a_steadied_nerve_survive_a_round_trip() {
    let mut state = new_game(4);
    state.run(crate::base::command::Command::UpdateFov);
    let player = state.player();
    let fleeing = crate::entity::Fleeing {
        chased: Tick(250),
        toward: Some((4, 5)),
    };
    state.give(player, fleeing);
    state.give(player, crate::entity::Steadied);
    let loaded = reload(
        &state,
        crate::base::camp::with_camp(data_blueprints(), None),
    );
    assert_eq!(
        *loaded
            .part::<crate::entity::Fleeing>(loaded.player())
            .unwrap(),
        fleeing
    );
    assert!(
        loaded
            .part::<crate::entity::Steadied>(loaded.player())
            .is_some()
    );
    crate::testkit::same_save(&to_ron(&loaded).unwrap(), &to_ron(&state).unwrap());
}
