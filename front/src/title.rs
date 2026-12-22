//! Between games: performing the title menu's file actions, starting a character's game (their save, or a new one) and saving it on the way out. Frontends show the messages these return.

use std::path::{Path, PathBuf};

use game::{GameState, OriginView, Place, random_seed};

use crate::menu::{Action, Menu};
use crate::saves::{self, Loaded};
use crate::session::Session;

pub struct Setup {
    pub data_dir: PathBuf,
    pub saves_dir: PathBuf,
    /// Seed for new games; loaded games keep their own.
    pub seed: Option<u64>,
}

/// What a menu action leaves for the frontend once files are dealt with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// Play the character: their save, or a new game as `origin` (a key;
    /// `None` for the first) and told of as `pronoun` if they have none.
    Play {
        character: String,
        origin: Option<String>,
        pronoun: game::Pronoun,
    },
    Quit,
}

/// Performs the menu's file actions (delete, rename), showing the result in
/// the menu; playing and quitting are left to the frontend.
pub fn perform(menu: &mut Menu, setup: &Setup, action: Action) -> Option<Next> {
    let saves_dir = setup.saves_dir.as_path();
    let outcome = match action {
        Action::Quit => return Some(Next::Quit),
        Action::Play(character) => {
            return Some(Next::Play {
                character,
                origin: None,
                pronoun: game::Pronoun::They,
            });
        }
        Action::New {
            character,
            origin,
            pronoun,
        } => {
            return Some(Next::Play {
                character,
                origin,
                pronoun,
            });
        }
        Action::Replace {
            character,
            origin,
            pronoun,
        } => match saves::delete(saves_dir, &character) {
            Ok(()) => {
                return Some(Next::Play {
                    character,
                    origin,
                    pronoun,
                });
            }
            Err(err) => Err(err),
        },
        Action::Delete(character) => {
            abandon(setup, &character).map(|()| format!("Deleted {character}."))
        }
        Action::Rename { from, to } => {
            saves::rename(saves_dir, &from, &to).map(|()| format!("Renamed {from} to {to}."))
        }
    };
    let (Ok(message) | Err(message)) = outcome;
    menu.show(message);
    refresh(menu, setup);
    None
}

/// Deleting a living character ends its life like a death
/// (docs/plans/legacy.md), so making and deleting characters can't reroll the
/// ruins. A save this build can't load has no life to record and is only
/// deleted.
fn abandon(setup: &Setup, character: &str) -> Result<(), String> {
    let path = saves::path(&setup.saves_dir, character)?;
    let loaded = game::assembly::content::load(&setup.data_dir)
        .ok()
        .and_then(|blueprints| saves::load(&path, blueprints).ok());
    match loaded {
        Some(Loaded::Saved(state)) => saves::bury(&setup.saves_dir, character, &state),
        _ => saves::delete(&setup.saves_dir, character),
    }
}

/// Reloads the menu's save list and the lineage's fallen from disk.
pub fn refresh(menu: &mut Menu, setup: &Setup) {
    let saves_dir = setup.saves_dir.as_path();
    match (
        saves::lineage(saves_dir),
        game::assembly::content::load(&setup.data_dir),
    ) {
        (Ok(lineage), Ok(blueprints)) => menu.set_fallen(
            lineage
                .records
                .iter()
                .map(|record| crate::text::life(&game::summary(&blueprints, record)))
                .collect(),
        ),
        // Starting a game says why the content fails to load.
        (Err(err), _) => menu.show(err),
        (_, Err(_)) => {}
    }
    match saves::list(saves_dir) {
        Ok(list) => {
            let outdated = list
                .iter()
                .filter(|name| saves::outdated(saves_dir, name))
                .cloned()
                .collect();
            menu.set_saves(list);
            menu.set_outdated(outdated);
        }
        Err(err) => menu.show(err),
    }
}

/// Names a new character left unnamed may take, from `<data_dir>/names.txt`, one per line;
/// none if the file is missing or unreadable.
pub fn names(setup: &Setup) -> Vec<String> {
    std::fs::read_to_string(setup.data_dir.join("names.txt"))
        .map(|text| {
            text.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// What a new character can start as, for the menu; none if the content
/// fails to load (starting a game then says why).
pub fn origins(setup: &Setup) -> Vec<OriginView> {
    game::assembly::content::load(&setup.data_dir)
        .map(|blueprints| game::origins(&blueprints))
        .unwrap_or_default()
}

/// A game being played and where it saves.
pub struct Game {
    pub session: Session,
    path: PathBuf,
    /// Where the player was at the last save, so a change of place saves.
    saved_at: Place,
    /// A developer's throwaway game (`bottom`): nothing of it is written.
    scratch: bool,
}

/// A throwaway visitor beside the guardian at a dungeon's bottom
/// (`gui --bottom`): never saved, buried or counted.
pub fn bottom(setup: &Setup) -> Result<Game, String> {
    let blueprints = game::assembly::content::load(&setup.data_dir).map_err(|err| {
        format!(
            "Failed to load blueprints from {}: {err}",
            setup.data_dir.display()
        )
    })?;
    let seed = setup.seed.unwrap_or_else(random_seed);
    // The duelist: the first origin keeps shoving the guardian about.
    let mut state = GameState::new_as(seed, blueprints, Some("Duelist"))
        .map_err(|err| format!("Failed to start a game: {err}"))?;
    if !state.to_bottom() {
        return Err("No bottom with a guardian to go to.".to_string());
    }
    Ok(Game {
        saved_at: state.place.clone(),
        session: Session::new(state, "visitor"),
        path: PathBuf::new(),
        scratch: true,
    })
}

/// The character's saved game, or a new one as `origin` if it has no save
/// yet. A new game of a lineage with no records opens on the camp's scene;
/// a loaded one is in play. The error is a message for the menu.
pub fn start(
    setup: &Setup,
    character: &str,
    origin: Option<&str>,
    pronoun: game::Pronoun,
) -> Result<Game, String> {
    let path = saves::path(&setup.saves_dir, character)?;
    let (state, first) = load_or_new(setup, character, (origin, pronoun), &path)?;
    let saved_at = state.place.clone();
    let mut session = Session::new(state, character);
    if first {
        session.open_scene();
    }
    Ok(Game {
        saved_at,
        session,
        path,
        scratch: false,
    })
}

/// Saves when the player has changed place (into a dive, down the stairs,
/// back to camp) since the last save, so a crash or a killed window loses
/// one floor at most, and a death can't be undone past it. A failure is
/// said in the log; play goes on.
pub fn checkpoint(game: &mut Game) {
    let place = &game.session.state().place;
    if game.scratch || *place == game.saved_at {
        return;
    }
    game.saved_at = place.clone();
    if let Err(err) = saves::save_on_quit(&game.path, game.session.state()) {
        game.session.log(err);
    }
}

/// The game, and whether it is a new one for a lineage's first character
/// (no records), who `game` greets with the scene's lines.
fn load_or_new(
    setup: &Setup,
    character: &str,
    (origin, pronoun): (Option<&str>, game::Pronoun),
    save_path: &Path,
) -> Result<(GameState, bool), String> {
    let blueprints = game::assembly::content::load(&setup.data_dir).map_err(|err| {
        format!(
            "Failed to load blueprints from {}: {err}",
            setup.data_dir.display()
        )
    })?;
    match saves::load(save_path, blueprints)? {
        Loaded::Saved(mut state) => {
            state.log.push(format!("{character} goes on."));
            if setup.seed.is_some() {
                state
                    .log
                    .push(format!("--seed ignored: continuing seed {}.", state.seed));
            }
            Ok((*state, false))
        }
        Loaded::New(blueprints) => {
            let seed = setup.seed.unwrap_or_else(random_seed);
            // A lineage this build can't read leaves no ruins; it is kept
            // until the next ending replaces it.
            let lineage = saves::lineage(&setup.saves_dir).unwrap_or_default();
            GameState::new_of(seed, *blueprints, origin, &lineage)
                .map(|mut state| {
                    state.set_pronoun(pronoun);
                    (state, lineage.records.is_empty())
                })
                .map_err(|err| format!("Failed to start a game: {err}"))
        }
    }
}

/// Saves the game on the way back to the menu, or after a death buries the
/// character (docs/plans/legacy.md), and returns the menu's message.
pub fn finish(game: &mut Game, seconds: u64) -> Result<String, String> {
    if game.scratch {
        return Ok("Nothing of that visit is kept.".to_string());
    }
    let dir = game.path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let dir = dir.as_path();
    // Calibration only: a failure here never costs the save.
    let floors = game.session.take_floors();
    let _ = saves::record_floors(dir, &floors);
    let state = game.session.state();
    let character = game.session.character();
    let _ = saves::record_play(dir, character, game.session.keypresses(), seconds);
    if state.game_over {
        saves::bury(dir, character, state)?;
        return Ok(format!("{character} died on turn {}.", state.now.turn()));
    }
    saves::save_on_quit(&game.path, state).map(|_| format!("Saved {character}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Input, MenuInput, SceneInput};
    use crate::session::Mode;

    fn new_life(setup: &Setup, name: &str) -> Game {
        start(setup, name, None, game::Pronoun::They).unwrap()
    }

    #[test]
    fn a_throwaway_game_writes_nothing() {
        let setup = setup("scratch");
        let mut game = new_life(&setup, "visitor");
        game.scratch = true;
        game.saved_at = game::Place::Floor {
            dungeon: String::new(),
            phase: String::new(),
            dive: 0,
            floor: 0,
        };
        checkpoint(&mut game);
        finish(&mut game, 1).unwrap();
        assert_eq!(std::fs::read_dir(&setup.saves_dir).unwrap().count(), 0);
    }

    /// The save a state would be written as: all of it that lasts.
    fn bytes(session: &Session) -> String {
        game::save::to_ron(session.state()).unwrap()
    }

    #[test]
    fn a_first_life_opens_on_the_scene_and_a_second_in_play() {
        let setup = setup("scene-first");
        let first = new_life(&setup, "hero");
        assert!(matches!(first.session.mode(), Mode::Scene(_)));
        let actions: Vec<Input> = first.session.prompts().iter().map(|p| p.action).collect();
        assert_eq!(
            actions,
            [SceneInput::Continue, SceneInput::Skip].map(Input::Scene)
        );
        saves::bury(&setup.saves_dir, "hero", first.session.state()).unwrap();
        let second = new_life(&setup, "heir");
        assert!(matches!(second.session.mode(), Mode::Play));
        assert!(second.session.scene().is_none());
        let _ = std::fs::remove_dir_all(&setup.saves_dir);
    }

    #[test]
    fn continue_plays_each_beat_and_the_log_up_to_it() {
        let setup = setup("scene-beats");
        let mut game = new_life(&setup, "hero");
        game.session.set_log_width(1000);
        let shown = |session: &Session| -> Vec<String> {
            let rows = session.log_view(100);
            rows.iter()
                .map(|row| crate::text::flat(&row.text))
                .collect()
        };
        let (scene, _) = game.session.scene().unwrap();
        let said: Vec<String> = scene.beats.iter().map(|b| b.text().to_string()).collect();
        let started = bytes(&game.session);
        // The game logged every beat at its start, after whatever opens a log.
        let mut lines: Vec<String> = game.session.state().log.recent(100).cloned().collect();
        lines.reverse();
        let before = lines.len() - said.len();
        assert_eq!(lines[before..], said);
        for beat in 0..said.len() {
            assert_eq!(game.session.scene().map(|(_, at)| at), Some(beat));
            let played = before + beat + 1;
            assert_eq!(game.session.log_played(), Some(played));
            assert_eq!(shown(&game.session), lines[..played]);
            // Nothing else is heard.
            for ignored in [
                Input::Game(game::InputEvent::Wait),
                Input::TravelTo((0, 0)),
                Input::Any,
            ] {
                game.session.handle(ignored);
            }
            assert_eq!(game.session.auto(), None);
            game.session.handle(Input::Scene(SceneInput::Continue));
        }
        assert!(matches!(game.session.mode(), Mode::Play));
        assert_eq!(game.session.log_played(), None);
        assert_eq!(shown(&game.session), lines);
        assert_eq!(bytes(&game.session), started);
        let _ = std::fs::remove_dir_all(&setup.saves_dir);
    }

    #[test]
    fn a_scene_skipped_or_played_out_leaves_the_game_it_found() {
        let setup = setup("scene-state");
        let path = saves::path(&setup.saves_dir, "hero").unwrap();
        let (state, _) = load_or_new(&setup, "hero", (None, game::Pronoun::They), &path).unwrap();
        let without = bytes(&Session::new(state, "hero"));

        let mut skipped = new_life(&setup, "hero");
        skipped.session.handle(Input::Scene(SceneInput::Skip));
        assert!(matches!(skipped.session.mode(), Mode::Play));
        assert_eq!(bytes(&skipped.session), without);

        let mut played = new_life(&setup, "hero");
        while played.session.scene().is_some() {
            played.session.handle(Input::Scene(SceneInput::Continue));
        }
        assert_eq!(bytes(&played.session), without);
        let _ = std::fs::remove_dir_all(&setup.saves_dir);
    }

    #[test]
    fn a_save_made_mid_scene_loads_in_play() {
        let setup = setup("scene-load");
        let game = new_life(&setup, "hero");
        saves::save_on_quit(&game.path, game.session.state()).unwrap();
        let loaded = new_life(&setup, "hero");
        assert!(matches!(loaded.session.mode(), Mode::Play));
        let _ = std::fs::remove_dir_all(&setup.saves_dir);
    }

    #[test]
    fn leaving_a_game_records_its_play_beside_the_saves() {
        let dir = std::env::temp_dir().join(format!("roguelike-play-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let setup = Setup {
            data_dir: crate::tests::data(),
            saves_dir: dir.clone(),
            seed: Some(3),
        };
        let mut game = start(&setup, "hero", None, game::Pronoun::They).unwrap();
        game.session.handle(Input::Scene(SceneInput::Skip));
        game.session.handle(Input::Game(game::InputEvent::Wait));
        finish(&mut game, 90).unwrap();
        finish(&mut game, 30).unwrap();
        let text = std::fs::read_to_string(dir.join("playtime.csv")).unwrap();
        assert_eq!(text, "character,keypresses,seconds\nhero,1,90\nhero,1,30\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A fresh saves directory under the system temp dir, with the real data.
    fn setup(test: &str) -> Setup {
        let dir = std::env::temp_dir().join(format!("roguelike-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Setup {
            data_dir: crate::tests::data(),
            saves_dir: dir,
            seed: Some(3),
        }
    }

    #[test]
    fn changing_place_saves_and_staying_does_not() {
        let setup = setup("checkpoint");
        let mut game = start(&setup, "hero", None, game::Pronoun::They).unwrap();
        checkpoint(&mut game);
        assert!(!game.path.exists(), "still where it started");
        // As if the last save was on a floor and the player is back at camp.
        game.saved_at = Place::Floor {
            dungeon: "Caves".into(),
            phase: "stillness".into(),
            dive: 1,
            floor: 1,
        };
        checkpoint(&mut game);
        assert!(game.path.exists());
        assert_eq!(game.saved_at, game.session.state().place);
        let _ = std::fs::remove_dir_all(&setup.saves_dir);
    }

    #[test]
    fn a_death_buries_the_character() {
        let setup = setup("death");
        let mut game = start(&setup, "hero", None, game::Pronoun::They).unwrap();
        finish(&mut game, 1).unwrap();
        assert!(game.path.exists(), "a living quit saves as before");
        let blueprints = game::assembly::content::load(&setup.data_dir).unwrap();
        let Ok(Loaded::Saved(mut state)) = saves::load(&game.path, blueprints) else {
            panic!("the save loads");
        };
        // What the frontend reads of a death; how dying works is `game`'s.
        state.game_over = true;
        let mut dead = Game {
            saved_at: state.place.clone(),
            session: Session::new(*state, "hero"),
            path: game.path.clone(),
            scratch: false,
        };
        assert_eq!(finish(&mut dead, 1).unwrap(), "hero died on turn 0.");
        assert!(!game.path.exists(), "death is final");
        let lineage = saves::lineage(&setup.saves_dir).unwrap().records;
        assert_eq!(lineage.len(), 1);
        assert_eq!(lineage[0].name, "hero");
        let _ = std::fs::remove_dir_all(&setup.saves_dir);
    }

    #[test]
    fn deleting_a_living_character_records_it_as_abandoned() {
        let setup = setup("abandon");
        let mut game = start(&setup, "hero", None, game::Pronoun::They).unwrap();
        finish(&mut game, 1).unwrap();
        let mut menu = Menu::new(Vec::new());
        assert_eq!(
            perform(&mut menu, &setup, Action::Delete("hero".into())),
            None
        );
        assert!(!game.path.exists());
        let lineage = saves::lineage(&setup.saves_dir).unwrap().records;
        assert_eq!(lineage[0].ending, game::legacy::Ending::Abandoned);
        assert_eq!(saves::list(&setup.saves_dir).unwrap(), Vec::<String>::new());
        for input in [
            MenuInput::Down,
            MenuInput::Down,
            MenuInput::Down,
            MenuInput::Select,
        ] {
            menu.handle(input);
        }
        let crate::menu::Body::Text(fallen) = menu.view().body else {
            panic!("the Fallen list");
        };
        assert!(fallen[0].starts_with("hero"), "{fallen:?}");
        let heir = start(&setup, "heir", None, game::Pronoun::They).unwrap();
        let ruin = heir
            .session
            .state()
            .blueprints
            .camp()
            .map(|camp| camp.ruins[0])
            .unwrap();
        let state = heir.session.state();
        let look = game::inspect(state, ruin).expect("the ruin is in view at camp");
        assert_eq!(
            look.name, "abandoned camp",
            "the next character finds the ruins"
        );
        // Someone at camp tells of the life, above the note.
        assert!(look.lines.len() >= 2, "an epitaph and the note: {look:?}");
        let _ = std::fs::remove_dir_all(&setup.saves_dir);
    }

    #[test]
    fn replacing_deletes_the_old_save_and_plays_the_name() {
        let setup = setup("title");
        let dir = setup.saves_dir.clone();
        let file = saves::path(&dir, "old").unwrap();
        std::fs::write(&file, "(version: 1)").unwrap();
        let mut menu = Menu::new(Vec::new());
        let replace = Action::Replace {
            character: "old".into(),
            origin: Some("Wanderer".into()),
            pronoun: game::Pronoun::They,
        };
        let next = perform(&mut menu, &setup, replace);
        assert_eq!(
            next,
            Some(Next::Play {
                character: "old".into(),
                origin: Some("Wanderer".into()),
                pronoun: game::Pronoun::They,
            })
        );
        assert!(!file.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
