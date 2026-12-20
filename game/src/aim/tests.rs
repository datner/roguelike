use super::*;
use crate::entity::{AmmoKind, DamageTypeId, Stat};
use crate::state::tests::bare_state;
use crate::testkit::{see_everything, thing};

fn knife(state: &mut GameState) -> Shot {
    let item = thing("throwing knife")
        .throwable(
            6,
            (1, 2),
            Stat::Agility,
            &[DamageTypeId::SLASHING, DamageTypeId::PIERCING],
        )
        .item()
        .carried_by(state.player)
        .make(state);
    Shot::Throw(ItemRef::of(state.reads(), item).unwrap())
}

fn goblin(state: &mut GameState, x: i32, y: i32) -> Entity {
    thing("goblin").at(x, y).health(5).hostile().make(state)
}

#[test]
fn targets_are_visible_hostiles_in_range_nearest_first() {
    let mut state = bare_state();
    let shot = knife(&mut state);
    goblin(&mut state, 5, 1);
    goblin(&mut state, 3, 2);
    goblin(&mut state, 12, 1);
    see_everything(&mut state);
    assert_eq!(aim_targets(&state, shot), [(3, 2), (5, 1)]);
    state.memory.visible.set(3, 2, false);
    assert_eq!(aim_targets(&state, shot), [(5, 1)]);
}

#[test]
fn an_aim_reports_the_target_and_damage_after_armor() {
    let mut state = bare_state();
    let shot = knife(&mut state);
    let target = goblin(&mut state, 4, 1);
    thing("mail")
        .with(crate::entity::Armor::only(DamageTypeId::SLASHING, 1))
        .attached_to(target)
        .make(&mut state);
    see_everything(&mut state);
    let aim = aim(&state, shot, (4, 1)).unwrap();
    assert_eq!(aim.target.as_ref().map(|t| t.name.as_str()), Some("goblin"));
    assert_eq!(
        (aim.flight.landing, aim.flight.path.len(), aim.problem),
        ((4, 1), 3, None)
    );
    // 1-2 dice; armor takes the weaker of slashing 1 / piercing 0.
    assert_eq!(aim.hit.damage, (1, 2));
    // Equals: 75% to hit; of the other 25%, 30% graze.
    assert_eq!(
        aim.hit.chances,
        Some(Chances {
            hit_bp: 7_500,
            graze_bp: 750
        })
    );
    assert_eq!(super::aim(&state, shot, (1, 4)).unwrap().hit.chances, None);
}

#[test]
fn an_aim_says_why_it_cannot_be_taken() {
    let mut state = bare_state();
    let shot = knife(&mut state);
    see_everything(&mut state);
    let far = aim(&state, shot, (15, 1)).unwrap();
    assert_eq!(far.problem.as_deref(), Some("That is out of range."));
    state.memory.visible.set(3, 1, false);
    let hidden = aim(&state, shot, (3, 1)).unwrap();
    assert_eq!(hidden.problem.as_deref(), Some("You can't see that spot."));
}

fn bow(state: &mut GameState) {
    thing("bow")
        .item()
        .launcher(8, AmmoKind::Arrow, Stat::Agility)
        .equipped_on(state.player, 3)
        .make(state);
}

fn arrow() -> crate::spawn::Spawn {
    thing("arrow")
        .item()
        .ammo(AmmoKind::Arrow)
        .projectile(2, 2, &[DamageTypeId::PIERCING], 0)
}

#[test]
fn pressing_fire_aims_nocks_or_explains() {
    let mut state = bare_state();
    assert_eq!(
        fire_step(&state),
        FireStep::Cannot("You have nothing to fire.")
    );

    bow(&mut state);
    assert_eq!(fire_step(&state), FireStep::Cannot("You have no arrows."));

    let loose = arrow().carried_by(state.player).make(&mut state);
    let loose = ItemRef::of(state.reads(), loose).unwrap();
    assert_eq!(fire_step(&state), FireStep::Nock(loose));

    thing("quiver")
        .item()
        .quiver(AmmoKind::Arrow, 5)
        .equipped_on(state.player, 2)
        .make(&mut state);
    assert_eq!(
        fire_step(&state),
        FireStep::Nock(loose),
        "an empty quiver supplies nothing"
    );
}

#[test]
fn a_fire_aim_previews_the_next_arrow() {
    let mut state = bare_state();
    bow(&mut state);
    let quiver = thing("quiver")
        .item()
        .quiver(AmmoKind::Arrow, 5)
        .equipped_on(state.player, 2)
        .make(&mut state);
    let arrow = arrow().make(&mut state);
    crate::holding::stow(&mut state.world, quiver, arrow);
    goblin(&mut state, 4, 1);
    see_everything(&mut state);

    assert_eq!(fire_step(&state), FireStep::Aim);
    assert_eq!(aim_targets(&state, Shot::Fire), [(4, 1)]);
    let aim = aim(&state, Shot::Fire, (4, 1)).unwrap();
    assert_eq!((aim.range, aim.hit.damage), (8, (2, 2)));
    assert_eq!(aim.target.as_ref().map(|t| t.name.as_str()), Some("goblin"));
}

/// A bow with a stocked quiver, a goblin to shoot at (4, 1), and the hit
/// chance at it.
fn shooting() -> (GameState, impl Fn(&GameState) -> (u32, bool)) {
    let mut state = bare_state();
    bow(&mut state);
    let quiver = thing("quiver")
        .item()
        .quiver(AmmoKind::Arrow, 5)
        .equipped_on(state.player, 2)
        .make(&mut state);
    let arrow = arrow().make(&mut state);
    crate::holding::stow(&mut state.world, quiver, arrow);
    goblin(&mut state, 4, 1);
    see_everything(&mut state);
    let chance = |state: &GameState| {
        let aim = aim(state, Shot::Fire, (4, 1)).unwrap();
        (aim.hit.chances.unwrap().hit_bp, aim.hit.point_blank)
    };
    (state, chance)
}

#[test]
fn shooting_with_an_enemy_alongside_is_harder() {
    let (mut state, chance) = shooting();
    let (open, close) = chance(&state);
    assert!(!close);

    thing("ally").at(1, 2).health(5).make(&mut state);
    assert_eq!(
        chance(&state),
        (open, false),
        "an ally alongside is no bother"
    );
    goblin(&mut state, 3, 3);
    assert_eq!(
        chance(&state),
        (open, false),
        "two tiles off is room enough"
    );

    let close = goblin(&mut state, 2, 2);
    let (pressed, flagged) = chance(&state);
    assert!(flagged && pressed < open, "{pressed} vs {open}");
    let ready = crate::ranged::ready_fire(&state, state.player).unwrap();
    let _ = state.world.despawn(close);
    let calm = crate::ranged::ready_fire(&state, state.player).unwrap();
    assert!(
        ready.strike.point_blank && !calm.strike.point_blank,
        "the shot rolls the odds the preview shows"
    );
    assert_eq!(
        ready.strike.accuracy, calm.strike.accuracy,
        "named, not folded in"
    );
}

#[test]
fn a_thrown_knife_is_no_harder_up_close() {
    let mut state = bare_state();
    let shot = knife(&mut state);
    goblin(&mut state, 4, 1);
    see_everything(&mut state);
    let chance = |state: &GameState| aim(state, shot, (4, 1)).unwrap().hit.chances;
    let open = chance(&state);
    goblin(&mut state, 2, 2);
    assert_eq!(chance(&state), open);
    assert!(!aim(&state, shot, (4, 1)).unwrap().hit.point_blank);
}

fn firebolt(state: &mut GameState) -> (Entity, Shot) {
    use crate::entity::{CooldownCasting, School, Stat};
    let _ = state.world.insert_one(
        state.player,
        CooldownCasting {
            school: School::Pyromancy,
            ticks_per_power: 300,
            stat: Stat::Willpower,
        },
    );
    let spell = thing("firebolt")
        .spell(School::Pyromancy, 6, 2)
        .spell_damage(4, 4)
        .attached_to(state.player)
        .make(state);
    (
        spell,
        Shot::Cast(ItemRef::of(state.reads(), spell).unwrap()),
    )
}

#[test]
fn a_cast_aim_agrees_with_the_cast_and_armor_does_not_count() {
    let mut state = bare_state();
    let (spell, shot) = firebolt(&mut state);
    let spell = ItemRef::of(state.reads(), spell).unwrap();
    let near = thing("goblin")
        .at(3, 1)
        .health(10)
        .armor(3)
        .hostile()
        .make(&mut state);
    goblin(&mut state, 5, 1);
    see_everything(&mut state);

    assert_eq!(aim_targets(&state, shot), [(3, 1), (5, 1)]);
    let preview = aim(&state, shot, (5, 1)).unwrap();
    assert_eq!(
        preview.target.as_ref().map(|t| t.name.as_str()),
        Some("goblin")
    );
    assert_eq!(
        (preview.flight.landing, preview.hit.damage, preview.problem),
        ((3, 1), (4, 4), None)
    );

    crate::time::take_turn(
        &mut state,
        crate::input::PlayerAction::Cast { spell, at: (5, 1) },
    );
    let health = state.part::<crate::entity::Health>(near).unwrap();
    assert_eq!(health.current, 10 - 4);
}

#[test]
fn a_recharging_spell_cannot_be_aimed() {
    let mut state = bare_state();
    let (spell, shot) = firebolt(&mut state);
    see_everything(&mut state);
    assert!(aim_range(&state, shot).is_some());
    crate::spell::recharge(&mut state, spell, 600);
    assert_eq!(aim_range(&state, shot), None);
    assert!(aim_targets(&state, shot).is_empty());
}

#[test]
fn an_area_aim_shows_the_ground_and_how_many_it_catches() {
    use crate::entity::{Hits, Shape};
    let mut state = bare_state();
    let (bolt, _) = firebolt(&mut state);
    let _ = state.world.insert_one(
        bolt,
        crate::entity::Area {
            shape: Shape::Burst { radius: 1 },
            hits: Hits::All,
            falloff: 0,
        },
    );
    let shot = Shot::Cast(ItemRef::of(state.reads(), bolt).unwrap());
    goblin(&mut state, 5, 1);
    goblin(&mut state, 6, 2);
    goblin(&mut state, 8, 1);
    see_everything(&mut state);

    let preview = aim(&state, shot, (5, 1)).unwrap();
    // Against the top wall: the row above is not open ground.
    assert_eq!(
        (preview.flight.landing, preview.ground.area.len()),
        ((5, 1), 6)
    );
    assert_eq!(preview.ground.area[0], (5, 1), "the centre first");
    assert_eq!((preview.ground.caught, preview.problem), (2, None));
}
