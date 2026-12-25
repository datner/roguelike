use game::{Dir, Tick};

use super::*;
use crate::input::{AimInput, OverlayInput};
use crate::tests::state;

fn session() -> Session {
    Session::new(state(), "hero")
}

fn last_log(session: &Session) -> String {
    // Reads past a hint line, as `game`'s `testkit::last_log` does: the shipped hints
    // may follow what happened.
    session
        .state()
        .log
        .recent_with_kind(usize::MAX / 2)
        .find(|(_, _, kind)| *kind != game::LineKind::Hint)
        .map(|(line, ..)| line.clone())
        .unwrap_or_default()
}

/// The wanderer (who knows the arrow) carrying these, by blueprint.
fn carrying(things: &[&str]) -> Session {
    let mut state = state();
    for thing in things {
        game::testing::give(&mut state, thing).unwrap();
    }
    Session::new(state, "hero")
}

fn carried(session: &Session, noun: &str) -> usize {
    game::inventory_view(session.state())
        .iter()
        .filter(|item| item.name == noun)
        .count()
}

/// The Inventory tab's rows as the open overlay lists them.
fn pack_rows(session: &Session) -> Vec<crate::pack::PackRow> {
    let Mode::Overlay(overlay) = session.mode() else {
        panic!("no overlay");
    };
    let views = crate::overlay::Views::of(session.state());
    overlay.pack(&views.contents())
}

/// Opens the inventory with the row named `noun` focused.
fn focus_carried(session: &mut Session, noun: &str) {
    session.handle(Input::Game(InputEvent::Inventory));
    let row = pack_rows(session)
        .iter()
        .position(|row| row.view.name == noun)
        .expect("carried");
    session.handle(Input::List(OverlayInput::Focus(row)));
}

/// The inventory panel's lines, flattened.
fn pack_text(session: &Session) -> Vec<String> {
    let Mode::Overlay(overlay) = session.mode() else {
        panic!("no overlay");
    };
    let views = crate::overlay::Views::of(session.state());
    overlay
        .view(&views.contents())
        .lines
        .iter()
        .map(|line| text::flat(&line.row))
        .collect()
}

#[test]
fn things_gained_are_tagged_new_until_the_tab_is_next_opened() {
    let mut session = carrying(&["Sapling"]);
    session.handle(Input::Game(InputEvent::Inventory));
    assert!(
        !pack_text(&session)
            .iter()
            .any(|line| line.ends_with(" new"))
    );
    session.handle(Input::List(OverlayInput::Close));
    game::testing::give(&mut session.state, "Sapling").unwrap();
    session.handle(Input::Game(InputEvent::Inventory));
    // The new sapling is its own row, tagged, first among the materials.
    let rows = pack_rows(&session);
    let materials: Vec<_> = rows
        .iter()
        .filter(|row| row.section == crate::pack::Section::Materials)
        .collect();
    assert!(materials[0].is_new() && materials[0].view.name == "sapling");
    assert!(!materials[1].is_new());
    assert!(
        pack_text(&session)
            .iter()
            .any(|line| line.ends_with("sapling new")),
        "{:?}",
        pack_text(&session)
    );
    // Another key on the open tab keeps it new; opening the tab again does not.
    session.handle(Input::List(OverlayInput::Down));
    assert!(pack_rows(&session).iter().any(|row| row.is_new()));
    session.handle(Input::List(OverlayInput::Close));
    session.handle(Input::Game(InputEvent::Inventory));
    assert!(!pack_rows(&session).iter().any(|row| row.is_new()));
}

#[test]
fn nothing_is_new_when_a_session_begins() {
    let mut session = carrying(&["Sapling", "CrudeBow"]);
    session.handle(Input::Game(InputEvent::Inventory));
    assert!(!pack_rows(&session).iter().any(|row| row.is_new()));
}

#[test]
fn equal_things_stack_and_dropping_drops_one() {
    let mut session = carrying(&["Sapling", "Sapling", "Sapling"]);
    focus_carried(&mut session, "sapling");
    assert!(
        pack_text(&session)
            .iter()
            .any(|line| line.ends_with("sapling \u{d7}3")),
        "{:?}",
        pack_text(&session)
    );
    session.handle(Input::List(OverlayInput::Drop));
    assert_eq!(carried(&session, "sapling"), 2);
    assert!(
        pack_text(&session)
            .iter()
            .any(|line| line.ends_with("sapling \u{d7}2"))
    );
}

#[test]
fn brackets_jump_between_sections() {
    let mut session = carrying(&["Sapling", "CrudeBow"]);
    session.handle(Input::Game(InputEvent::Inventory));
    let rows = pack_rows(&session);
    let section = |session: &Session| {
        let Mode::Overlay(overlay) = session.mode() else {
            panic!("no overlay");
        };
        rows[overlay.selected()].section
    };
    let first = section(&session);
    session.handle(Input::List(OverlayInput::NextSection));
    let second = section(&session);
    assert!(second > first);
    session.handle(Input::List(OverlayInput::PreviousSection));
    assert_eq!(section(&session), first);
    session.handle(Input::List(OverlayInput::PreviousSection));
    assert_eq!(section(&session), first, "stays at the top");
}

#[test]
fn every_row_names_its_verbs() {
    let mut session = carrying(&["CrudeBow"]);
    session.handle(Input::Game(InputEvent::Inventory));
    let text = pack_text(&session);
    let bow = text
        .iter()
        .find(|line| line.contains("crude bow"))
        .expect("listed");
    assert!(bow.ends_with("equip \u{b7} take apart"), "{bow}");
    // Headings head their rows.
    assert!(
        text.iter()
            .any(|line| line.starts_with("\u{2500}\u{2500} Gear \u{2500}")),
        "{text:?}"
    );
}

fn inventory_hint(session: &Session) -> &'static str {
    let Mode::Overlay(overlay) = session.mode() else {
        panic!("no overlay");
    };
    let views = crate::overlay::Views::of(session.state());
    overlay.view(&views.contents()).hint
}

#[test]
fn x_takes_a_thing_apart_from_the_inventory_every_time() {
    let mut session = carrying(&["CrudeBow", "RustyKnife", "RustyKnife"]);
    focus_carried(&mut session, "crude bow");
    assert!(inventory_hint(&session).contains("x take apart"));
    let Mode::Overlay(overlay) = session.mode() else {
        panic!("no overlay");
    };
    let views = crate::overlay::Views::of(session.state());
    let labels: Vec<_> = overlay
        .actions(&views.contents())
        .into_iter()
        .map(|(label, _)| label)
        .collect();
    assert_eq!(labels, ["Equip", "Take apart", "Drop"]);
    let before = session.state().now;
    session.handle(Input::List(OverlayInput::Salvage));
    assert!(session.state().now > before, "a turn is spent");
    assert_eq!(carried(&session, "crude bow"), 0);
    assert_eq!(carried(&session, "sapling"), 1);

    // The knife teaches once; the second is refused, in the voice, for free.
    for turn_spent in [true, false] {
        session.handle(Input::List(OverlayInput::Close));
        focus_carried(&mut session, "rusty knife");
        let before = session.state().now;
        session.handle(Input::List(OverlayInput::Salvage));
        assert_eq!(session.state().now > before, turn_spent);
    }
    assert_eq!(carried(&session, "rusty knife"), 1);
    assert_eq!(
        last_log(&session),
        "It is scrap already. Apart, it would be smaller scrap."
    );
}

#[test]
fn m_lists_the_recipes_and_enter_makes_one_with_what_fits() {
    let mut session = carrying(&["Sapling", "FlintPoint"]);
    session.handle(Input::Game(InputEvent::Craft));
    assert!(matches!(session.mode(), Mode::ChooseRecipe(_)));
    let before = session.state().now;
    session.handle(Input::List(OverlayInput::Select));
    assert!(session.state().now > before, "making takes time");
    assert!(
        last_log(&session).starts_with("You make "),
        "{}",
        last_log(&session)
    );
    assert_eq!(
        (
            carried(&session, "sapling"),
            carried(&session, "flint point")
        ),
        (0, 0)
    );
    assert!(
        matches!(session.mode(), Mode::ChooseRecipe(_)),
        "the list stays up"
    );
    // Nothing left to make it from: refused, the reason logged, no time.
    let before = session.state().now;
    session.handle(Input::List(OverlayInput::Select));
    assert_eq!(session.state().now, before);
    assert_eq!(
        last_log(&session),
        "You have no flexible rod for the shaft."
    );
}

#[test]
fn a_slot_takes_the_material_picked_for_it() {
    let mut session = carrying(&["Flint", "Flint"]);
    session.handle(Input::Game(InputEvent::Craft));
    session.handle(Input::List(OverlayInput::SwitchTab));
    assert!(matches!(session.mode(), Mode::Making(_)));
    // Knap's one slot, the core: one step past "the first that fits" is a flint by hand.
    session.handle(Input::List(OverlayInput::Right));
    let Mode::Making(making) = session.mode() else {
        panic!("the slots are up");
    };
    assert_eq!(
        making.picked(session.state())[0].as_deref(),
        Some("the flint")
    );
    session.handle(Input::List(OverlayInput::Select));
    assert_eq!(carried(&session, "flint"), 1);
    session.handle(Input::List(OverlayInput::Close));
    assert!(
        matches!(session.mode(), Mode::ChooseRecipe(_)),
        "back to the list"
    );
}

#[test]
fn a_batch_makes_one_a_turn_until_the_materials_run_out() {
    let mut session = carrying(&["Sapling", "Sapling", "Sapling", "FlintPoint", "FlintPoint"]);
    session.handle(Input::Game(InputEvent::Craft));
    session.handle(Input::List(OverlayInput::Batch));
    assert_eq!(session.auto(), Some(Auto::Craft));
    while session.auto_step() {}
    assert_eq!(
        (
            carried(&session, "sapling"),
            carried(&session, "flint point")
        ),
        (1, 0)
    );
    assert_eq!(session.auto(), None);
}

#[test]
fn m_knowing_no_recipe_says_so() {
    let mut session = Session::new(crate::tests::state_as("Duelist"), "hero");
    session.handle(Input::Game(InputEvent::Craft));
    assert!(matches!(session.mode(), Mode::Play));
    assert_eq!(last_log(&session), "You know no recipes.");
}

fn verbs(session: &Session) -> Vec<&'static str> {
    session.prompts().iter().map(|p| p.verb).collect()
}

#[test]
fn at_camp_the_prompts_name_help_and_on_an_entrance_enter_and_never_a_phase() {
    let mut session = session();
    assert!(!verbs(&session).iter().any(|verb| verb.contains("phase")));
    assert_eq!(verbs(&session).last(), Some(&"help"));
    // Round the tents to the caves' entrance (data/camp.ron); one step
    // short of it there is nothing to enter.
    for (dir, steps) in [(Dir::N, 2), (Dir::E, 22)] {
        for _ in 0..steps {
            session.handle(Input::Game(InputEvent::Move(dir)));
        }
    }
    assert!(!verbs(&session).contains(&"enter"));
    session.handle(Input::Game(InputEvent::Move(Dir::N)));
    let prompts = session.prompts();
    assert_eq!(prompts[0].action, Input::Game(InputEvent::Descend));
    assert_eq!(prompts[0].verb, "enter");
}

#[test]
fn over_an_item_the_first_prompt_is_pick_up_and_on_a_floor_stairs_come_first() {
    let mut session = carrying(&["Flint"]);
    session.handle(Input::Game(InputEvent::Inventory));
    focus_carried(&mut session, "flint");
    session.handle(Input::List(OverlayInput::Drop));
    session.handle(Input::List(OverlayInput::Close));
    assert!(matches!(session.mode(), Mode::Play));
    assert_eq!(
        session.prompts().first().map(|p| p.action),
        Some(Input::Game(InputEvent::PickUp))
    );
    assert!(verbs(&session).len() <= crate::prompt::MOST);
}

#[test]
fn with_a_cursor_up_the_prompts_are_the_cursors() {
    let mut session = session();
    session.handle(Input::Game(InputEvent::Look));
    if matches!(session.mode(), Mode::Look(_)) {
        assert!(
            session
                .prompts()
                .iter()
                .all(|p| matches!(p.action, Input::Cursor(_)))
        );
    }
}

/// Round the tents to the caves' entrance (data/camp.ron).
fn walk_to_the_entrance(session: &mut Session) {
    for (dir, steps) in [(Dir::N, 2), (Dir::E, 22), (Dir::N, 1)] {
        for _ in 0..steps {
            session.handle(Input::Game(InputEvent::Move(dir)));
        }
    }
}

#[test]
fn at_an_entrance_a_held_landing_is_offered_and_the_dive_starts_there() {
    let mut session = session();
    walk_to_the_entrance(&mut session);
    session.handle(Input::Game(InputEvent::Descend));
    assert!(
        matches!(session.state().place, game::Place::Floor { floor: 1, .. }),
        "nothing held: the key descends, no list"
    );

    let mut state = crate::tests::state();
    game::testing::hold_landing(&mut state, "Caves", 3);
    let mut session = Session::new(state, "hero");
    walk_to_the_entrance(&mut session);
    session.handle(Input::Game(InputEvent::Descend));
    let Mode::ChooseStart(chooser, _) = session.mode() else {
        panic!("the start list is up");
    };
    assert_eq!(chooser.selected(), 0, "on the entrance first");
    session.handle(Input::List(OverlayInput::Down));
    session.handle(Input::List(OverlayInput::Select));
    assert!(matches!(session.mode(), Mode::Play));
    assert!(
        matches!(session.state().place, game::Place::Floor { floor: 3, .. }),
        "{:?}",
        session.state().place
    );
}

#[test]
fn a_dive_in_the_embers_is_in_that_phase_and_the_status_names_its_lean() {
    let mut session = session();
    session.state.phase = "Embers".into();
    // Round the tents to the caves' entrance (data/camp.ron), then down.
    let moves = [(Dir::N, 2), (Dir::E, 22), (Dir::N, 1)];
    for (dir, steps) in moves {
        for _ in 0..steps {
            session.handle(Input::Game(InputEvent::Move(dir)));
        }
    }
    session.handle(Input::Game(InputEvent::Descend));
    assert!(
        session.status().contains("the Embers, leaning fire"),
        "{}",
        session.status()
    );
}

#[test]
fn a_new_game_starts_with_a_bow_a_stocked_quiver_and_a_torch() {
    let state = state();
    assert_eq!(fire_step(&state), FireStep::Aim);
    let worn: Vec<(String, Option<String>)> = game::equipment_view(&state)
        .into_iter()
        .filter_map(|part| part.item)
        .map(|item| (item.name, item.note))
        .collect();
    assert_eq!(
        worn,
        [
            ("leather armor".to_string(), None),
            ("quiver".to_string(), Some("12/20".to_string())),
            ("short bow".to_string(), None),
            ("torch".to_string(), None)
        ]
    );
}

#[test]
fn waiting_with_a_bow_and_a_hostile_in_view_draws_and_a_step_clears_it() {
    let mut session = session();
    session.handle(Input::Game(InputEvent::Wait));
    assert!(!session.status().contains("Drawn"), "no hostile: it waits");
    assert_ne!(last_log(&session), "You draw.");

    // West: east of the arrival are the workbench and the pool (camp.ron).
    // Where the arrival is, and how far the open row runs, are the map's:
    // the test asks only for a hostile off the player's tile on that row.
    let me = game::look_targets(session.state()).last().copied().unwrap();
    let at = game::testing::hostile_along(&mut session.state, "Goblin", (-1, 0), 3);
    let at = at.expect("an open tile to the west");
    assert_ne!(at, me, "off the player's tile");
    assert_eq!(at.1, me.1, "on the player's row");
    session.handle(Input::Game(InputEvent::Wait));
    assert_eq!(last_log(&session), "You draw.");
    assert!(session.status().contains("Drawn"), "{}", session.status());

    session.handle(Input::Game(InputEvent::Wait));
    let draws = session
        .state()
        .log
        .recent(20)
        .filter(|line| *line == "You draw.")
        .count();
    assert_eq!(draws, 1, "already drawn: it waits");
    assert!(session.status().contains("Drawn"));

    session.handle(Input::Game(InputEvent::Move(Dir::S)));
    assert!(!session.status().contains("Drawn"), "a step clears it");
}

/// A session with an opportunist goblin adjacent, and a step away from it
/// (that walks, so it provokes) with the direction of the goblin. The
/// frozen fixtures have no `Opportunist`, so the helper gives it.
fn beside_an_opportunist() -> (Session, Dir, Dir) {
    for (away, toward) in [
        (Dir::W, Dir::E),
        (Dir::E, Dir::W),
        (Dir::N, Dir::S),
        (Dir::S, Dir::N),
    ] {
        let mut session = session();
        let (dx, dy) = toward.delta();
        if game::testing::opportunist_along(&mut session.state, "Goblin", (dx, dy), 1).is_some()
            && !game::step_opportunists(&session.state, away).is_empty()
        {
            return (session, away, toward);
        }
    }
    panic!("no open tile pair beside the player");
}

fn warnings(session: &Session) -> usize {
    session
        .state()
        .log
        .recent(50)
        .filter(|line| line.contains("free blow") || line.contains("provoke"))
        .count()
}

#[test]
fn a_provoking_step_is_held_once_with_the_warning_and_the_same_key_goes() {
    let (mut session, away, _) = beside_an_opportunist();
    let at = |s: &Session| s.state().now;
    let before = at(&session);
    session.handle(Input::Game(InputEvent::Move(away)));
    assert_eq!(at(&session), before, "held: no turn passed");
    assert_eq!(warnings(&session), 1, "the warning is logged");
    assert!(session.told.0);
    session.handle(Input::Game(InputEvent::Move(away)));
    assert!(at(&session) > before, "the same key goes");
    assert_eq!(warnings(&session), 1, "and warns no more");
}

#[test]
fn a_provoking_step_after_the_first_goes_straight_through_and_a_quiet_floor_clears_it() {
    let (mut session, away, _) = beside_an_opportunist();
    session.told = (true, false);
    let before = session.state().now;
    session.handle(Input::Game(InputEvent::Move(away)));
    assert!(session.state().now > before, "told already: it goes");
    assert_eq!(warnings(&session), 0);

    let mut quiet = Session::new(state(), "hero");
    quiet.told = (true, true);
    quiet.handle(Input::Game(InputEvent::Wait));
    assert_eq!(
        quiet.told,
        (false, false),
        "no hostile in view: a new fight"
    );
}

#[test]
fn a_provoking_shot_is_held_once_with_the_cursor_up_then_fires() {
    let (mut session, _, toward) = beside_an_opportunist();
    session.handle(Input::Game(InputEvent::Fire));
    session.handle(Input::Cursor(AimInput::Move(toward)));
    let before = session.state().now;
    session.handle(Input::Cursor(AimInput::Confirm));
    assert_eq!(session.state().now, before, "held");
    assert!(
        matches!(session.mode(), Mode::Aim(_)),
        "the cursor stays up"
    );
    assert_eq!(warnings(&session), 1);
    assert!(session.told.1);
    session.handle(Input::Cursor(AimInput::Confirm));
    assert!(session.state().now > before, "the second confirm fires");
    assert!(matches!(session.mode(), Mode::Play));
}

#[test]
fn modes_choose_the_key_map() {
    let mut session = session();
    assert_eq!(session.keys(), Keys::Game);
    session.handle(Input::Game(InputEvent::Inventory));
    assert_eq!(session.keys(), Keys::List);
    session.handle(Input::List(OverlayInput::Close));
    session.handle(Input::Game(InputEvent::Fire));
    assert_eq!(session.keys(), Keys::Cursor);
    session.handle(Input::Cursor(AimInput::Cancel));
    assert_eq!(session.keys(), Keys::Game);
}

#[test]
fn moving_takes_a_turn_and_quit_asks_to_leave() {
    let mut session = session();
    let before = session.state().now;
    assert_eq!(
        session.handle(Input::Game(InputEvent::Wait)),
        Outcome::Continue
    );
    assert!(session.state().now > before);
    assert_eq!(session.handle(Input::Game(InputEvent::Quit)), Outcome::Quit);
}

#[test]
fn a_shot_refused_keeps_the_cursor_up() {
    let mut session = session();
    session.handle(Input::Game(InputEvent::Fire));
    // Far out of range: refused, with the reason logged.
    for _ in 0..40 {
        session.handle(Input::Cursor(AimInput::Move(Dir::E)));
    }
    let before = session.state().now;
    session.handle(Input::Cursor(AimInput::Confirm));
    assert_eq!(session.state().now, before);
    assert!(matches!(session.mode(), Mode::Aim(_)));
}

#[test]
fn a_shot_taken_puts_the_cursor_away() {
    let mut session = session();
    session.handle(Input::Game(InputEvent::Fire));
    session.handle(Input::Cursor(AimInput::Move(Dir::E)));
    let before = session.state().now;
    session.handle(Input::Cursor(AimInput::Confirm));
    assert!(session.state().now > before);
    assert!(matches!(session.mode(), Mode::Play));
    assert!(
        session
            .take_fx()
            .iter()
            .any(|fx| matches!(fx, Fx::Flight(_))),
        "the arrow flew"
    );
}

#[test]
fn f_again_fires_and_does_not_throw() {
    let mut session = session();
    session.handle(Input::Game(InputEvent::Fire));
    session.handle(Input::Cursor(AimInput::Move(Dir::E)));
    let before = session.state().now;
    session.handle(Input::Cursor(AimInput::Fire));
    assert!(session.state().now > before);
    assert!(matches!(session.mode(), Mode::Play));
    assert!(
        session
            .take_fx()
            .iter()
            .any(|fx| matches!(fx, Fx::Flight(_))),
        "the arrow flew"
    );

    // Any other shot's cursor (here a technique's) ignores `f`.
    let mut other = Session::new(crate::tests::state(), "hero");
    other.handle(Input::Game(InputEvent::Techniques));
    other.handle(Input::List(OverlayInput::Select));
    assert!(matches!(other.mode(), Mode::Aim(_)));
    let before = other.state().now;
    other.handle(Input::Cursor(AimInput::Fire));
    assert_eq!(other.state().now, before);
    assert!(matches!(other.mode(), Mode::Aim(_)));
}

#[test]
fn the_spell_list_opens_and_lists_what_can_be_cast() {
    let mut session = Session::new(crate::tests::state_as("HedgeMage"), "hero");
    session.handle(Input::Game(InputEvent::Cast));
    assert!(matches!(session.mode(), Mode::ChooseSpell(_)));
    session.handle(Input::List(OverlayInput::Select));
    assert!(matches!(session.mode(), Mode::Aim(_)));
    assert!(session.status().contains("Enter: cast"));
}

#[test]
fn the_technique_list_opens_and_aims_what_can_be_performed() {
    let mut session = session();
    // Everyone starts knowing the trip, which needs nothing.
    session.handle(Input::Game(InputEvent::Techniques));
    assert!(matches!(session.mode(), Mode::ChooseTechnique(_)));
    session.handle(Input::List(OverlayInput::Select));
    assert!(matches!(session.mode(), Mode::Aim(_)));
    assert!(session.status().contains("Enter: perform"));
    session.handle(Input::Cursor(AimInput::Cancel));
    assert!(matches!(session.mode(), Mode::Play));
}

#[test]
fn throwing_with_nothing_to_throw_says_so() {
    let mut session = session();
    // Depending on the starting kit: a list, a cursor, or the notice.
    session.handle(Input::Game(InputEvent::Throw));
    match session.mode() {
        Mode::Play => assert_eq!(last_log(&session), "You have nothing to throw."),
        Mode::Choose(_) | Mode::Aim(_) => {}
        other => panic!("unexpected mode {other:?}"),
    }
}

#[test]
fn explore_runs_until_a_key_stops_it() {
    let mut session = session();
    session.handle(Input::Game(InputEvent::Explore));
    assert_eq!(session.auto(), Some(Auto::Explore));
    let before = session.state().now;
    session.auto_step();
    assert!(session.state().now > before);
    // A key stops the run and does nothing else.
    let stopped_at = session.state().now;
    assert_eq!(
        session.handle(Input::Game(InputEvent::Wait)),
        Outcome::Continue
    );
    assert_eq!(session.auto(), None);
    assert_eq!(session.state().now, stopped_at);
}

#[test]
fn enter_while_looking_walks_to_the_looked_at_tile() {
    let mut session = session();
    let start = game::look_targets(session.state())[0];
    session.handle(Input::Game(InputEvent::Look));
    // One tile east, if it is open ground: the generated start may
    // have walls around.
    let to = (start.0 + 1, start.1);
    session.handle(Input::Cursor(AimInput::Set(to)));
    session.handle(Input::Cursor(AimInput::Confirm));
    assert!(matches!(session.mode(), Mode::Play));
    assert_eq!(session.auto(), Some(Auto::Travel(to)));
    while session.auto_step() {}
    let you_are_there = game::look_targets(session.state()).contains(&to);
    let refused = last_log(&session) == "You know no way there.";
    assert!(you_are_there || refused, "{}", last_log(&session));
}

#[test]
fn a_click_to_travel_only_counts_while_playing() {
    let mut session = session();
    session.handle(Input::Game(InputEvent::Inventory));
    session.handle(Input::TravelTo((1, 1)));
    assert_eq!(session.auto(), None);
    session.handle(Input::List(OverlayInput::Close));
    session.handle(Input::TravelTo((1, 1)));
    assert_eq!(session.auto(), Some(Auto::Travel((1, 1))));
}

/// Studies the lesson `manual` until some skill rises; the skills that did, as the log names them.
fn study_to_a_rise(session: &mut Session, manual: &str) -> Vec<String> {
    let item = game::testing::give(&mut session.state, manual).unwrap();
    game::take_turn(&mut session.state, game::PlayerAction::Study(item));
    let risen: Vec<String> = session
        .take_fx()
        .into_iter()
        .filter_map(|fx| match fx {
            Fx::Grew { skill, .. } => Some(skill),
            _ => None,
        })
        .collect();
    assert!(!risen.is_empty(), "{manual} raised nothing");
    risen
}

#[test]
fn a_spark_is_told_in_the_log_and_seen_over_the_player() {
    let mut session = session();
    game::testing::spark(&mut session.state);
    game::take_turn(&mut session.state, game::PlayerAction::Wait);
    let told = session
        .state()
        .log
        .recent_with_kind(usize::MAX / 2)
        .any(|(line, _, kind)| {
            kind == game::LineKind::Growth && line.starts_with("Something comes clear: ")
        });
    assert!(told, "{}", last_log(&session));
    assert!(
        session
            .take_fx()
            .iter()
            .any(|fx| matches!(fx, Fx::Spark { .. }))
    );
}

/// The skills tab's rows, flat, for the open overlay.
fn skill_rows(session: &Session) -> Vec<String> {
    let Mode::Overlay(overlay) = session.mode() else {
        panic!("no overlay");
    };
    let views = crate::overlay::Views::of(session.state());
    overlay
        .view(&views.contents())
        .lines
        .iter()
        .map(|line| crate::text::flat(&line.row))
        .collect()
}

#[test]
fn a_rises_line_is_bright_and_a_blows_is_plain() {
    let mut session = session();
    study_to_a_rise(&mut session, "FencingManual");
    let rows = log_text(session.state(), 6, false, 0);
    let growth: Vec<_> = rows
        .iter()
        .filter(
            |row| matches!(row[..], [crate::text::Seg::Bright(ref l)] if l.contains("skill rises")),
        )
        .collect();
    assert!(!growth.is_empty(), "the rise is bright");
    session.state.log.push("You hit the goblin.");
    let rows = log_text(session.state(), 1, false, 0);
    assert!(matches!(rows[0][..], [crate::text::Seg::Plain(_)]));
}

#[test]
fn the_skills_tab_marks_what_rose_once() {
    let mut session = session();
    let first = study_to_a_rise(&mut session, "FencingManual");
    session.handle(Input::Game(InputEvent::Skills));
    let rows = skill_rows(&session);
    let marked: Vec<&String> = rows.iter().filter(|r| r.contains("risen")).collect();
    assert!(!marked.is_empty(), "{rows:?} {first:?}");
    // Only what rose: a weightless tag (the short bow) rises in the log
    // but has no row.
    for row in &marked {
        assert!(
            first.iter().any(|skill| row.to_lowercase().contains(skill)),
            "{row} not in {first:?}"
        );
    }

    // Shown once: closed and opened again, nothing is marked.
    session.handle(Input::List(OverlayInput::Close));
    session.handle(Input::Game(InputEvent::Skills));
    assert!(skill_rows(&session).iter().all(|r| !r.contains("risen")));
    session.handle(Input::List(OverlayInput::Close));

    // A later rise of another skill marks only that one.
    let next = study_to_a_rise(&mut session, "KickingPrimer");
    session.handle(Input::Game(InputEvent::Skills));
    let marked = skill_rows(&session)
        .into_iter()
        .filter(|r| r.contains("risen"))
        .count();
    assert!(marked > 0 && marked <= next.len());
}

#[test]
fn the_overlay_takes_turns_and_closes() {
    let mut session = session();
    session.handle(Input::Game(InputEvent::Equipment));
    assert!(matches!(session.mode(), Mode::Overlay(_)));
    session.handle(Input::List(OverlayInput::Close));
    assert!(matches!(session.mode(), Mode::Play));
}

#[test]
fn resting_unhurt_says_so_and_spends_no_time() {
    let mut session = session();
    let before = session.state().now;
    session.handle(Input::Game(InputEvent::Rest));
    assert_eq!(session.auto(), Some(Auto::Rest));
    assert!(!session.auto_step(), "nothing to heal");
    assert_eq!(session.auto(), None);
    assert_eq!(session.state().now, before);
    assert_eq!(last_log(&session), "You are rested.");
}

#[test]
fn on_a_floor_the_status_shows_the_rest_budget() {
    let data = crate::tests::data();
    let blueprints = game::camp::with_camp(game::assembly::content::load(&data).unwrap(), None);
    let state = game::start::new(3, blueprints).unwrap();
    // 125% of the player's 22 health.
    let status = Session::new(state, "hero").status();
    assert!(status.contains("    Rest 27    Turn 0"), "{status}");
}

#[test]
fn help_opens_scrolls_within_its_rows_and_closes_without_a_turn() {
    let mut session = session();
    session.set_help_extent(2);
    let now = session.state().now;
    session.handle(Input::Game(InputEvent::Help));
    assert!(matches!(session.mode(), Mode::Help { scroll: 0 }));
    assert_eq!(session.keys(), Keys::List);
    session.handle(Input::List(OverlayInput::Up));
    for _ in 0..5 {
        session.handle(Input::List(OverlayInput::Down));
    }
    assert!(matches!(session.mode(), Mode::Help { scroll: 2 }));
    session.handle(Input::List(OverlayInput::Select));
    assert!(matches!(session.mode(), Mode::Help { .. }));
    session.handle(Input::List(OverlayInput::Close));
    assert!(matches!(session.mode(), Mode::Play));
    assert_eq!(session.state().now, now);
}

#[test]
fn why_shows_the_whys_until_the_next_key() {
    let mut state = state();
    state.log.push_with(
        "You miss the goblin.",
        "40% to hit: accuracy 1 against dodge 4 40",
    );
    let mut session = Session::new(state, "hero");
    session.handle(Input::Game(InputEvent::Why));
    assert!(session.showing_why());
    let rows: Vec<String> = log_text(session.state(), 5, session.showing_why(), 0)
        .iter()
        .map(|row| crate::text::flat(row))
        .collect();
    assert_eq!(
        rows[rows.len() - 2..],
        [
            "You miss the goblin.".to_string(),
            "  40% to hit: accuracy 1 against dodge 4 40".to_string()
        ],
        "the why under its line"
    );
    session.handle(Input::Game(InputEvent::Wait));
    assert!(!session.showing_why());
}

/// A session whose log holds `n` lines "line 0" ..., the newest last.
fn logged(n: usize) -> Session {
    let mut state = state();
    state.log = Default::default();
    for i in 0..n {
        state.log.push(format!("line {i}"));
    }
    Session::new(state, "hero")
}

/// The text of the log's last `rows` rows, railless, at the default width.
fn log_text(state: &GameState, rows: usize, why: bool, back: usize) -> Vec<crate::text::Row> {
    crate::text::log_rows(state, rows, crate::text::LOG_WIDTH, why, back, u64::MAX)
        .into_iter()
        .map(|row| row.text)
        .collect()
}

fn log_rows(session: &Session, why: bool) -> Vec<String> {
    log_text(session.state(), 5, why, session.log_back())
        .iter()
        .map(|row| crate::text::flat(row))
        .collect()
}

#[test]
fn page_up_scrolls_back_a_page_and_clamps_at_the_oldest() {
    let mut session = logged(20);
    assert_eq!(log_rows(&session, false)[4], "line 19");
    session.handle(Input::Game(InputEvent::LogBack));
    assert_eq!(session.log_back(), LOG_PAGE);
    let rows = log_rows(&session, false);
    assert_eq!((rows[0].as_str(), rows[4].as_str()), ("line 11", "line 15"));
    assert_eq!(session.log_older(5), 11);
    for _ in 0..10 {
        session.handle(Input::Game(InputEvent::LogBack));
    }
    let rows = log_rows(&session, false);
    assert_eq!((rows[0].as_str(), rows[4].as_str()), ("line 0", "line 4"));
    assert_eq!(session.log_older(5), 0);
    assert_eq!(session.state().now, logged(20).state().now, "no turn");
}

#[test]
fn page_down_returns_and_stops_at_the_newest() {
    let mut session = logged(20);
    session.handle(Input::Game(InputEvent::LogBack));
    session.handle(Input::Game(InputEvent::LogBack));
    session.handle(Input::Game(InputEvent::LogForward));
    assert_eq!(session.log_back(), LOG_PAGE);
    session.handle(Input::Game(InputEvent::LogForward));
    session.handle(Input::Game(InputEvent::LogForward));
    assert_eq!(session.log_back(), 0);
    assert_eq!(log_rows(&session, false)[4], "line 19");
}

#[test]
fn another_key_or_a_new_line_snaps_to_the_newest() {
    let mut session = logged(20);
    session.handle(Input::Game(InputEvent::LogBack));
    session.handle(Input::Game(InputEvent::Why));
    assert_eq!(session.log_back(), 0);
    session.handle(Input::Game(InputEvent::LogBack));
    session.state.log.push("a new line");
    session.handle(Input::Game(InputEvent::LogBack));
    assert_eq!(
        session.log_back(),
        0,
        "the new line snapped it, then the key did not move it past"
    );
}

#[test]
fn scrolled_back_counts_why_rows_and_the_title_says_how_many_are_older() {
    let mut state = state();
    state.log = Default::default();
    for i in 0..12 {
        state
            .log
            .push_with(format!("line {i}"), format!("because {i}"));
    }
    let mut session = Session::new(state, "hero");
    session.handle(Input::Game(InputEvent::LogBack));
    // Now the why shows: the box holds 2 lines and a half, so the older count follows.
    session.why = true;
    let rows = log_rows(&session, true);
    assert_eq!(rows.len(), 4, "a line that does not fit whole is left off");
    let older = session.log_older(5);
    assert_eq!(older, 12 - LOG_PAGE - 2);
    assert_eq!(crate::text::log_title(0, 0), "Log");
    assert_eq!(
        crate::text::log_title(session.log_back(), older),
        format!("Log  \u{2191} {older} older")
    );
}

/// A row as the owner reads it: who, how (its word's first letter, or a
/// space), then the text, then the chip.
fn drawn(row: &crate::text::LogRow) -> String {
    if row.rule {
        return "---".to_string();
    }
    let who = row.who.map_or(' ', |(glyph, _)| glyph);
    let how = row
        .how
        .map_or(' ', |source| source.word().chars().next().unwrap_or(' '));
    let chip = row
        .chip
        .as_ref()
        .map_or(String::new(), |c| format!(" [{c}]"));
    format!("{who}{how} {}{chip}", crate::text::flat(&row.text))
}

fn marked_log(lines: &[(&str, Option<&str>, game::Mark)]) -> Session {
    let mut state = state();
    state.log = Default::default();
    for (text, why, mark) in lines {
        state.log.push_marked(*text, *why, *mark);
    }
    Session::new(state, "hero")
}

fn mark(
    class: game::LineClass,
    who: Option<char>,
    source: Option<game::Source>,
    turn: u64,
) -> game::Mark {
    game::Mark {
        class,
        who: who.map(|glyph| (glyph, game::Rgb(200, 200, 200))),
        source,
        turn,
        count: 1,
        ..Default::default()
    }
}

/// The trigger of docs/plans/log-reading.md: a stagger, a hit that starts a
/// bleed, the bleed's tick on the next turn.
fn trigger() -> Session {
    use game::{LineClass::*, Source::*};
    marked_log(&[
        (
            "The goblin brute staggers and starts reeling.",
            None,
            mark(Opening, Some('@'), Some(Melee), 1),
        ),
        (
            "The goblin brute's knife cuts you for 1. You're bleeding.",
            None,
            mark(Hurt, Some('g'), Some(Melee), 1),
        ),
        (
            "You bleed for 1.",
            None,
            mark(Hurt, Some('g'), Some(Lasting), 2),
        ),
    ])
}

#[test]
fn every_line_says_who_and_how_and_a_rule_divides_the_turns() {
    let session = trigger();
    let rows: Vec<String> = session.log_view(5).iter().map(drawn).collect();
    assert_eq!(
        rows,
        [
            "@m The goblin brute staggers and starts reeling.",
            "gm The goblin brute's knife cuts you for 1. You're bleeding.",
            "---",
            "gl You bleed for 1.",
        ]
    );
}

#[test]
fn a_scrolled_window_still_names_who_on_each_line() {
    let mut session = trigger();
    session.log_back = 1;
    let rows = session.log_view(1);
    assert_eq!(
        drawn(&rows[0]),
        "gm The goblin brute's knife cuts you for 1. You're bleeding."
    );
    assert!(
        rows.iter().all(|row| !row.fresh),
        "scrolled back: nothing fresh"
    );
}

#[test]
fn earlier_turns_are_old_and_the_newest_is_not() {
    let session = trigger();
    let rows = session.log_view(5);
    let old: Vec<bool> = rows.iter().filter(|r| !r.rule).map(|r| r.old).collect();
    assert_eq!(old, [true, true, false]);
}

#[test]
fn a_turn_that_cost_health_ends_on_its_chip() {
    use game::{LineClass::Hurt, Source::Melee};
    let mut state = state();
    state.log = Default::default();
    state.log.begin_turn(22);
    state
        .log
        .push_marked("Ouch.", None, mark(Hurt, None, Some(Melee), 1));
    state.log.begin_turn(20);
    state.log.settle(20);
    let session = Session::new(state, "hero");
    let rows = session.log_view(5);
    assert_eq!(rows[0].chip.as_deref(), Some("\u{2212}2 HP (22\u{2192}20)"));
}

#[test]
fn equal_lines_fold_to_one_with_a_count() {
    let mut state = state();
    state.log = Default::default();
    for _ in 0..3 {
        state.log.push("You wait.");
    }
    let session = Session::new(state, "hero");
    let rows: Vec<String> = session.log_view(5).iter().map(drawn).collect();
    assert_eq!(rows, ["   You wait. \u{d7}3"]);
}

#[test]
fn a_line_longer_than_the_box_shows_its_last_rows() {
    let mut session = logged(0);
    session.state.log.push("aaaa bbbb cccc dddd eeee ffff");
    session.set_log_width(crate::text::GUTTER_CELLS + 10);
    let rows = session.log_view(2);
    let text: Vec<String> = rows
        .iter()
        .map(|row| crate::text::flat(&row.text))
        .collect();
    assert_eq!(text, ["cccc dddd", "eeee ffff"]);
    assert_eq!(session.log_older(2), 0, "the line is shown, in part");
}

#[test]
fn page_up_over_wrapped_lines_skips_none() {
    let mut state = state();
    state.log = Default::default();
    for i in 0..9 {
        state.log.push(format!("line {i} xxxxxxxxxxxx"));
    }
    let mut session = Session::new(state, "hero");
    session.set_log_width(crate::text::GUTTER_CELLS + 14);
    let mut seen = std::collections::BTreeSet::new();
    loop {
        for row in session.log_view(crate::text::LOG_ROWS) {
            if let Some(head) = crate::text::flat(&row.text).strip_prefix("line ") {
                seen.insert(head.chars().next().unwrap_or('?'));
            }
        }
        let before = session.log_back();
        session.handle(Input::Game(InputEvent::LogBack));
        if session.log_back() == before {
            break;
        }
    }
    assert_eq!(seen.len(), 9, "{seen:?}");
}

#[test]
fn a_why_row_has_no_who_or_how() {
    use game::LineClass::Plain;
    let mut session = marked_log(&[(
        "B.",
        Some("because"),
        mark(Plain, Some('@'), Some(game::Source::Spell), 1),
    )]);
    session.why = true;
    let rows: Vec<String> = session.log_view(5).iter().map(drawn).collect();
    assert_eq!(rows, ["@s B.", "     because"]);
}

#[test]
fn lines_new_since_the_last_input_are_fresh_until_scrolled_back() {
    let mut session = logged(6);
    assert!(session.log_view(5).iter().all(|row| !row.fresh));
    session.state.log.push("new");
    let rows = session.log_view(5);
    assert_eq!(
        rows.iter().map(|row| row.fresh).collect::<Vec<_>>(),
        [false, false, false, false, true]
    );
}

#[test]
fn a_short_log_never_scrolls() {
    let mut session = logged(3);
    session.handle(Input::Game(InputEvent::LogBack));
    assert_eq!(session.log_back(), 0);
    let mut session = logged(5);
    session.handle(Input::Game(InputEvent::LogBack));
    assert_eq!(session.log_back(), 0);
}

#[test]
fn keypresses_count_turns_and_run_starts_but_not_steps_or_panels() {
    let mut session = session();
    session.handle(Input::Game(InputEvent::Wait));
    assert_eq!(session.keypresses(), 1);
    session.handle(Input::Game(InputEvent::Inventory));
    session.handle(Input::List(crate::input::OverlayInput::Close));
    session.handle(Input::Game(InputEvent::Why));
    assert_eq!(session.keypresses(), 1, "a panel and a look at the log");
    session.handle(Input::Game(InputEvent::Explore));
    assert_eq!(session.keypresses(), 2, "a run's start");
    session.auto_step();
    session.auto_step();
    assert_eq!(session.keypresses(), 2, "its steps");
}

#[test]
fn status_shows_the_place_and_turn_and_announces_game_over() {
    let mut state = state();
    state.now = Tick(250);
    assert_eq!(Session::new(state, "hero").status(), "Camp    Turn 2");
    let mut state = crate::tests::state();
    state.now = Tick(700);
    // What the frontend reads of a death; how dying works is `game`'s.
    state.fate.over = true;
    let mut session = Session::new(state, "hero");
    assert_eq!(session.status(), "hero is dead. Any key: title.");
    let account = session.death_panel().unwrap();
    assert_eq!(account.heading, "hero is dead.");
    assert_eq!(account.told, "", "no death was recorded");
    assert_eq!(session.keys(), Keys::Any);
    assert_eq!(session.handle(Input::Any), Outcome::Quit);
}

/// A camp with a sleeping group of three goblins, hearing three tiles,
/// at least four away to the west: beside the way a run takes to the
/// unseen west end of camp (data/camp.ron).
fn camp_with_sleepers() -> (Session, Vec<(i32, i32)>) {
    let mut state = state();
    let group = sleepers_west(&mut state);
    assert_eq!(group.len(), 3, "room for the group");
    (Session::new(state, "hero"), group)
}

fn sleepers_west(state: &mut GameState) -> Vec<(i32, i32)> {
    game::testing::sleeping_group_toward(state, "Goblin", 3, 4, 3, (-1, 0))
}

fn lines(session: &Session) -> Vec<String> {
    session.state().log.recent(200).cloned().collect()
}

#[test]
fn explore_passes_a_sleeping_group_and_stops_once_one_wakes() {
    let (mut session, group) = camp_with_sleepers();
    let here = |session: &Session| game::look_targets(session.state()).last().copied().unwrap();
    session.handle(Input::Game(InputEvent::Explore));
    // The run's way is the map's, so no direction is pinned: what holds is
    // that it walks and never comes within a sleeper's hearing.
    let start = here(&session);
    let mut walked = false;
    let mut stops = 0;
    for _ in 0..80 {
        if !session.auto_step() {
            // Each sleeper first seen stops the run once; `x` goes on.
            let asleep = lines(&session)
                .iter()
                .filter(|line| *line == "The goblin is asleep.")
                .count();
            if asleep > stops {
                stops = asleep;
                session.handle(Input::Game(InputEvent::Explore));
                continue;
            }
            break;
        }
        let me = here(&session);
        for &(x, y) in &group {
            assert!(
                (me.0 - x).abs().max((me.1 - y).abs()) > 3,
                "{me:?} heard {x},{y}"
            );
        }
        walked |= me != start;
    }
    assert!(walked, "the run walked");
    assert!(stops >= 1, "a sleeper first seen stopped the run");
    assert!(
        lines(&session)
            .iter()
            .all(|line| !line.ends_with("is in view.")),
        "sleepers in view stop no run: {:?}",
        lines(&session)
    );
    assert!(
        lines(&session)
            .iter()
            .all(|line| line != "The goblin wakes."),
        "a run never wakes one"
    );
    // The same group, woken: now a run stops for them.
    let mut state = state();
    sleepers_west(&mut state);
    game::testing::wake_all(&mut state);
    let mut session = Session::new(state, "hero");
    session.handle(Input::Game(InputEvent::Explore));
    assert!(!session.auto_step(), "a woken goblin stops it");
    assert_eq!(last_log(&session), "The goblin is in view.");
}

#[test]
fn travel_into_a_sleepers_hearing_says_it_sleeps_in_the_way() {
    let (mut session, group) = camp_with_sleepers();
    session.handle(Input::TravelTo(group[0]));
    session.auto_step();
    let said = last_log(&session);
    assert!(
        said == "The goblin sleeps in the way." || said == "You know no way there.",
        "{said}"
    );
}

#[test]
fn looking_at_a_sleeper_says_it_is_asleep() {
    let (mut session, group) = camp_with_sleepers();
    session.handle(Input::Game(InputEvent::Look));
    session.handle(Input::Cursor(AimInput::Set(group[0])));
    assert!(
        session.status().contains("(asleep)"),
        "{}",
        session.status()
    );
}

/// Every line the player is shown so far: the log, the status line and
/// the death panel. Key hints are not among them.
fn shown(session: &Session) -> Vec<String> {
    let mut shown = lines(session);
    shown.push(session.status());
    if let Some(account) = session.death_panel() {
        shown.extend([account.heading, account.told, account.life, account.camp]);
        shown.extend(account.origin);
    }
    shown
}

/// The roadmap's 0.1 gate in miniature: a lineage's first character is told what it needs,
/// held to the first dive, shown each hint once, and freed by coming home.
#[test]
fn a_first_life_needs_no_wiki() {
    // The fixtures' camp fixes nothing (so the shots and flows of other tests are free):
    // fix the first dive here, as the shipped camp does.
    let blueprints = game::assembly::content::load(&crate::tests::data()).unwrap();
    let mut camp = game::camp::camp(&blueprints).cloned().unwrap();
    camp.first_dive = Some(game::camp::FirstDive {
        phase: "Stillness".into(),
        dungeon: "Caves".into(),
    });
    let blueprints = game::camp::with_camp(blueprints, Some(camp));
    let state = game::start::new_in_lineage(3, blueprints, None, &[]).unwrap();
    let mut session = Session::new(state, "hero");
    let lines = |session: &Session| -> Vec<String> {
        session
            .state()
            .log
            .recent(usize::MAX / 2)
            .cloned()
            .collect()
    };
    assert!(
        lines(&session)
            .iter()
            .any(|line| line.contains("A man with one arm")),
        "the first arrival lines are logged"
    );
    let walk = |session: &mut Session, legs: &[(Dir, usize)]| {
        for &(dir, steps) in legs {
            for _ in 0..steps {
                session.handle(Input::Game(InputEvent::Move(dir)));
            }
        }
    };
    let to_castle = [(Dir::N, 2), (Dir::W, 14), (Dir::N, 1), (Dir::W, 1)];

    // The other entrance is refused, with a reason.
    walk(&mut session, &to_castle);
    let before = lines(&session).len();
    session.handle(Input::Game(InputEvent::Descend));
    assert!(session.status().starts_with("Camp"), "{}", session.status());
    assert!(lines(&session).len() > before, "a refusal is a reason");

    // The fixed entrance's dive starts, and each hint shows at most once over it.
    walk(
        &mut session,
        &[(Dir::E, 1), (Dir::S, 1), (Dir::E, 36), (Dir::N, 1)],
    );
    session.handle(Input::Game(InputEvent::Descend));
    assert!(
        !session.status().starts_with("Camp"),
        "{}",
        session.status()
    );
    for _ in 0..30 {
        session.handle(Input::Game(InputEvent::Wait));
    }
    let hints: Vec<String> = session
        .state()
        .log
        .recent_with_kind(usize::MAX / 2)
        .filter(|(_, _, kind)| *kind == game::LineKind::Hint)
        .map(|(line, ..)| line.clone())
        .collect();
    let mut once = hints.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), hints.len(), "{hints:?}");

    // Home again, nothing is refused.
    // The first floor is no landing, so it has no stairs up (a rope hangs only in the
    // shipped vault): make the arrival tile one.
    let at = game::fx::player_at(session.state()).expect("the player is on the floor");
    session
        .state
        .board
        .terrain
        .set(at.0, at.1, game::Tile::StairsUp);
    session.handle(Input::Game(InputEvent::Ascend));
    assert!(
        session.status().starts_with("Camp"),
        "{} / {:?}",
        session.status(),
        lines(&session).first()
    );
    // Home is the arrival again; from there to the castle's entrance.
    walk(&mut session, &to_castle);
    session.handle(Input::Game(InputEvent::Descend));
    assert!(
        !session.status().starts_with("Camp"),
        "{}",
        session.status()
    );
}

/// The voice (docs/bible.md, the checklist in docs/plans/setting.md): no
/// line a player reads has an exclamation mark or asks them a question.
/// A property over real play, so it pins no wording; the names' capitals
/// are `game`'s test over the shipped `data/`, as this loads the frozen
/// `fixtures/data/`.
#[test]
fn from_a_new_character_to_a_death_on_a_caves_floor_no_line_has_a_bang_or_a_question() {
    let mut session = session();
    let seen = std::cell::RefCell::new(Vec::<String>::new());
    let press = |session: &mut Session, input: Input| {
        session.handle(input);
        seen.borrow_mut().extend(shown(session));
    };
    press(&mut session, Input::Game(InputEvent::Inventory));
    press(&mut session, Input::List(OverlayInput::Close));
    // Round the tents to the caves' entrance (data/camp.ron), then down.
    for (dir, steps) in [(Dir::N, 2), (Dir::E, 22), (Dir::N, 1)] {
        for _ in 0..steps {
            press(&mut session, Input::Game(InputEvent::Move(dir)));
        }
    }
    press(&mut session, Input::Game(InputEvent::Descend));
    assert!(
        !session.status().starts_with("Camp"),
        "on a floor: {}",
        session.status()
    );
    press(&mut session, Input::Game(InputEvent::Explore));
    for _ in 0..10 {
        if !session.auto_step() {
            break;
        }
        seen.borrow_mut().extend(shown(&session));
    }
    session.stop_auto();
    // A pack wakes beside them, and they do nothing until they are dead.
    game::testing::sleeping_group(&mut session.state, "Goblin", 3, 2, 6);
    game::testing::wake_all(&mut session.state);
    for _ in 0..400 {
        if session.state().fate.over {
            break;
        }
        press(&mut session, Input::Game(InputEvent::Wait));
    }
    assert!(session.state().fate.over, "the pack kills them");
    assert!(
        session.status().starts_with("hero is dead. "),
        "{}",
        session.status()
    );
    // Nobody is in their mind now: the name and the third person.
    let account = session.death_panel().unwrap();
    for text in [&account.heading, &account.told, &account.life] {
        assert!(!text.to_lowercase().contains("you"), "{text}");
    }
    // Lowercased: the name opens a sentence as often as not.
    assert!(
        account.told.to_lowercase().contains("hero"),
        "{}",
        account.told
    );
    assert_eq!(session.death_panel().unwrap().told, account.told);
    press(&mut session, Input::Any);
    for line in seen.borrow().iter() {
        assert!(
            !line.contains('!') && !line.contains('?'),
            "a line breaks the voice: {line:?}"
        );
    }
}

fn on_floor(depth: u32) -> game::Place {
    game::Place::Floor {
        dungeon: "Caves".into(),
        phase: "Dusk".into(),
        dive: 1,
        floor: depth,
    }
}

#[test]
fn leaving_a_floor_by_stairs_writes_its_line_with_its_keypresses() {
    let mut state = crate::tests::state();
    state.place = on_floor(1);
    let mut session = Session::new(state, "hero");
    assert!(
        session.take_floors().is_empty(),
        "a floor in play has no line"
    );
    session.keypresses = 12;
    session.state.place = on_floor(2);
    session.track_floor();
    let floors = session.take_floors();
    assert_eq!(floors.len(), 1);
    assert_eq!(floors[0].depth, 1);
    assert_eq!(floors[0].keypresses, 12);
    assert_eq!(floors[0].died_to, None);
    assert!(session.take_floors().is_empty());
    // The next floor counts from its arrival.
    session.keypresses = 15;
    session.state.place = on_floor(3);
    session.track_floor();
    let floors = session.take_floors();
    assert_eq!((floors[0].depth, floors[0].keypresses), (2, 3));
}

#[test]
fn dying_on_a_floor_writes_its_line_with_what_killed() {
    let mut state = crate::tests::state();
    state.place = on_floor(2);
    let mut session = Session::new(state, "hero");
    session.state.fate.over = true;
    session.track_floor();
    let floors = session.take_floors();
    assert_eq!(floors.len(), 1);
    assert_eq!(floors[0].depth, 2);
    assert!(floors[0].died_to.is_some());
    session.track_floor();
    assert!(session.take_floors().is_empty(), "one line a death");
}

#[test]
fn floors_csv_has_a_header_once_and_a_line_a_floor() {
    let dir = std::env::temp_dir().join(format!("roguelike-floors-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let floor = |depth, died_to: Option<&str>| FloorLeft {
        character: "hero".into(),
        origin: "Wanderer".into(),
        dungeon: "Caves".into(),
        phase: "Dusk".into(),
        depth,
        keypresses: 40,
        hp_lost: 7,
        max_hp: 20,
        died_to: died_to.map(String::from),
    };
    crate::saves::record_floors(&dir, &[floor(1, None)]).unwrap();
    crate::saves::record_floors(&dir, &[floor(2, Some("the rat, bleeding"))]).unwrap();
    let text = std::fs::read_to_string(dir.join("floors.csv")).unwrap();
    assert_eq!(
        text,
        "character,origin,dungeon,phase,depth,keypresses,hp_lost,max_hp,died_to\n\
             hero,Wanderer,Caves,Dusk,1,40,7,20,\n\
             hero,Wanderer,Caves,Dusk,2,40,7,20,the rat  bleeding\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
