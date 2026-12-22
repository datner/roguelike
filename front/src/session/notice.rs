//! Notices (docs/plans/notices.md, ADR 0039): an idea forming or the first sign coming into
//! view, queued when it happens and opened over the map once the floor is calm, one key apiece.
//! Presentation only: nothing here reaches the game or a save.

use game::IdeaView;

use super::{Mode, Session};
use crate::input::NoticeInput;

/// What a notice is about, with the words it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// An idea that formed: a name in `game::ideas` that was not there after the last turn.
    Idea(IdeaView),
    /// The first sign came into view at `at` (`Fx::Sign`): `title` and `note` are the Look
    /// box's words for that tile (`text::inspection`), so the two never drift.
    Sign {
        at: (i32, i32),
        title: String,
        note: Vec<String>,
    },
}

impl Session {
    /// After a turn: queues a notice for each idea not seen before. The ideas a session starts
    /// with are its baseline, so loading queues none; a thought moving on keeps its idea's name
    /// and queues none.
    pub(super) fn queue_ideas(&mut self) {
        for idea in game::ideas(&self.state) {
            if self.ideas_seen.insert(idea.name.clone()) {
                self.new_ideas.insert(idea.name.clone());
                self.notices.push_back(Notice::Idea(idea));
            }
        }
    }

    /// The first sign came into view at `at`: queues its notice with the Look box's words.
    pub(super) fn queue_sign(&mut self, at: (i32, i32)) {
        let mut rows = crate::text::inspection(&self.state, at)
            .into_iter()
            .map(|row| crate::text::flat(&row));
        let title = rows.next().unwrap_or_default();
        self.notices.push_back(Notice::Sign {
            at,
            title,
            note: rows.collect(),
        });
    }

    /// The frontend says its effects have all played: the next queued notice opens if the
    /// floor is calm too (play, no hostile in view), and a run in progress stops, as it does
    /// for a sleeper. A frontend with no effects calls it after every turn.
    pub fn calm(&mut self) {
        if !matches!(self.mode, Mode::Play)
            || self.state.game_over
            || !game::intents(&self.state).is_empty()
        {
            return;
        }
        if let Some(notice) = self.notices.pop_front() {
            self.mode = Mode::Notice(notice);
            self.auto = None;
        }
    }

    /// The notices queued and not yet opened.
    pub fn notices_waiting(&self) -> usize {
        self.notices.len()
    }

    /// Either key puts the notice away: finishing the typing is the frontend's, which passes
    /// `Finish` on only once the words are out.
    pub(super) fn handle_notice(&mut self, input: NoticeInput) {
        match input {
            NoticeInput::Finish | NoticeInput::Dismiss => self.mode = Mode::Play,
        }
    }
}

#[cfg(test)]
mod tests {
    use game::InputEvent;

    use super::*;
    use crate::input::{Input, OverlayInput};
    use crate::session::Auto;
    use crate::tests::state;

    fn wait(session: &mut Session) {
        session.handle(Input::Game(InputEvent::Wait));
        session.take_fx();
    }

    fn idea_names(session: &Session) -> Vec<String> {
        session
            .notices
            .iter()
            .filter_map(|notice| match notice {
                Notice::Idea(idea) => Some(idea.name.clone()),
                Notice::Sign { .. } => None,
            })
            .collect()
    }

    /// Footwork wants Dodge 4 and Poise 2 (fixtures' discoveries.ron): Poise 2
    /// is half of it.
    fn half_footwork(state: &mut game::GameState) {
        assert!(game::testing::set_skill(state, "Poise", 2));
    }

    #[test]
    fn an_idea_at_half_its_requirements_queues_one_notice_opened_when_calm() {
        let mut session = Session::new(state(), "hero");
        assert!(
            session.notices.is_empty(),
            "a new game's ideas are its baseline"
        );
        half_footwork(&mut session.state);
        wait(&mut session);
        assert_eq!(idea_names(&session), vec!["Footwork".to_string()]);
        wait(&mut session);
        assert_eq!(session.notices.len(), 1, "queued once");

        // Not while a hostile is in view.
        game::testing::hostile_along(&mut session.state, "Goblin", (-1, 0), 3).unwrap();
        wait(&mut session);
        session.calm();
        assert!(matches!(session.mode(), Mode::Play));

        game::testing::clear_creatures(&mut session.state);
        wait(&mut session);
        session.calm();
        let Some(Notice::Idea(idea)) = session.notice() else {
            panic!("{:?}", session.mode());
        };
        assert_eq!(idea.name, "Footwork");
        assert_eq!(session.keys(), crate::session::Keys::Notice);

        // Every key is the notice's: a step goes nowhere.
        let now = session.state().now;
        session.handle(Input::Game(InputEvent::Wait));
        assert_eq!(session.state().now, now);
        assert!(session.notice().is_some());
        session.handle(Input::Notice(NoticeInput::Finish));
        assert!(matches!(session.mode(), Mode::Play));
        session.calm();
        assert!(matches!(session.mode(), Mode::Play), "nothing more queued");
    }

    #[test]
    fn a_dismissed_notice_leaves_the_game_of_one_never_queued() {
        let mut shown = Session::new(state(), "hero");
        half_footwork(&mut shown.state);
        wait(&mut shown);
        shown.calm();
        assert!(shown.notice().is_some());
        shown.handle(Input::Notice(NoticeInput::Dismiss));
        assert!(matches!(shown.mode(), Mode::Play));

        let mut quiet = state();
        half_footwork(&mut quiet);
        let mut quiet = Session::new(quiet, "hero");
        wait(&mut quiet);
        assert!(quiet.notices.is_empty());
        assert_eq!(
            game::save::to_ron(shown.state()).unwrap(),
            game::save::to_ron(quiet.state()).unwrap()
        );
    }

    #[test]
    fn a_loaded_save_with_ideas_queues_none() {
        let mut saved = state();
        half_footwork(&mut saved);
        let text = game::save::to_ron(&saved).unwrap();
        let blueprints = game::assembly::content::load(&crate::tests::data()).unwrap();
        let loaded = game::save::from_ron(&text, blueprints).unwrap();
        assert!(!game::ideas(&loaded).is_empty());
        let mut session = Session::new(loaded, "hero");
        wait(&mut session);
        assert!(session.notices.is_empty());
    }

    #[test]
    fn a_thought_moving_on_queues_none() {
        // Fencing wants Melee, Pierce, One-handed and Empty offhand at 3.
        let mut session = Session::new(state(), "hero");
        for skill in ["Melee", "Pierce"] {
            assert!(game::testing::set_skill(&mut session.state, skill, 3));
        }
        wait(&mut session);
        assert!(idea_names(&session).contains(&"Fencing".to_string()));
        let before = session.notices.len();
        assert!(game::testing::set_skill(
            &mut session.state,
            "One-handed",
            3
        ));
        wait(&mut session);
        assert_eq!(session.notices.len(), before);
    }

    #[test]
    fn the_first_sign_in_view_queues_its_look_once() {
        let mut session = Session::new(state(), "hero");
        let at = game::testing::lay_sign(&mut session.state, (-1, 0), 3).unwrap();
        wait(&mut session);
        let words: Vec<String> = crate::text::inspection(session.state(), at)
            .iter()
            .map(|row| crate::text::flat(row))
            .collect();
        assert_eq!(
            session.notices.iter().collect::<Vec<_>>(),
            vec![&Notice::Sign {
                at,
                title: words[0].clone(),
                note: words[1..].to_vec(),
            }]
        );
        assert!(words[0].to_lowercase().contains("flame"), "{words:?}");

        // Once per lineage, as the hint.
        session.calm();
        session.handle(Input::Notice(NoticeInput::Dismiss));
        game::testing::lay_sign(&mut session.state, (0, 1), 3).unwrap();
        wait(&mut session);
        wait(&mut session);
        assert!(session.notices.is_empty());
    }

    #[test]
    fn a_run_stops_when_a_notice_opens() {
        let mut session = Session::new(state(), "hero");
        half_footwork(&mut session.state);
        wait(&mut session);
        session.auto = Some(Auto::Explore);
        session.calm();
        assert!(session.notice().is_some());
        assert_eq!(session.auto(), None);
    }

    /// The Styles tab's rows, flat, for the open overlay.
    fn style_rows(session: &Session) -> Vec<String> {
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
    fn the_styles_tab_marks_a_new_idea_once() {
        let mut session = Session::new(state(), "hero");
        half_footwork(&mut session.state);
        wait(&mut session);
        session.handle(Input::Game(InputEvent::Styles));
        let marked = style_rows(&session)
            .into_iter()
            .filter(|row| row.ends_with("  new"))
            .count();
        assert_eq!(marked, 1, "{:?}", style_rows(&session));
        session.handle(Input::List(OverlayInput::Close));
        session.handle(Input::Game(InputEvent::Styles));
        assert!(
            style_rows(&session)
                .iter()
                .all(|row| !row.ends_with("  new"))
        );
    }
}
