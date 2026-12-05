# front crate — what every frontend shares

The keyboard flows, the title menu and save files, shared by frontends (today, `gui`)
(ADR 0020). **No drawing and no key bindings here**, and no game rules: if
you're about to decide what a move/attack/pickup *does*, it belongs in `game`
as a `Command`.

## Module rules

What each module is for is in the index (`docs/MAP.md`); its API is
`scripts/map.sh --sigs <path>`.

- `session.rs` — the one place a frontend's input becomes a turn or a mode change. A flow rule (a refused shot keeps the cursor up, an uncastable spell keeps the list up with the reason logged, any key stops a run) lives here once; never in a frontend. The free-blow warning (`game::step_opportunists`, `Aim.provokes`) holds a provoking step or shot once per fight for each kind (`told`; a fight ends when `game::intents` is empty); the aim status line names each opportunist's odds.
- The log is scrolled back by `LogBack`/`LogForward` (`Session::log_back`; a page is the lines shown minus one, counted at the width the frontend told with `set_log_width`; any other input returns it to the newest); `Session::log_view` (`text::log_rows`) gives each row's rail (`Rail`: a shape or an actor's glyph, never a colour), class and freshness, wrapped by words, and `text::log_title` titles it, so frontends never slice, wrap or draw the thread themselves.
- The camp's scene (ADR 0039): `title::start` opens `Mode::Scene` for a new game of a lineage with no records; `Continue` moves a beat on (after the last, play), `Skip` ends it, every other input is ignored and nothing reaches `game`. It changes no state and is never saved. `Session::scene` is the beat to draw, `log_played` how many log lines are said; the log views stop there while it plays. Typing, his walk and fades are the frontend's clock.
- `menu.rs`, `overlay.rs`, `targeting.rs` — pure state: `handle` takes input (plus fresh `game` views) and returns an action; `Session` or `title` performs it. Frontends draw them from accessors and `view`s, never from private fields.
- `targeting.rs` — what a shot does is `game::aim`, what a spell costs is `game::spells`, what looking reveals is `game::inspect` (never name a resource or a rule here).
- `prompt.rs` — the status line's keys, as actions (`Input`) with a verb; chosen from the mode and `game::underfoot`. The gui finds each action's key in its tables (`input::key_of`); never name a key here.
- `saves.rs` — rename never overwrites; a save that failed to load is never overwritten; no save after death: a death (or deleting a living character) is `bury`, which writes the record to `legacy.ron` before it removes the save. ADR 0008, 0026.
- `title.rs` — the only file IO besides `saves.rs`; messages it returns are shown as-is by every frontend.
- Text the player reads (status lines, row text, hints) is built here, so the frontends say the same thing; styling (dim, colour, reversed) is the frontend's.

## Rules

- No ratatui, crossterm, egui or other drawing crate; never refer to hecs; never name `Command` or `Entity` (all checked by `scripts/check.sh`).
- Timing is the frontend's: `Session::auto_step` is one turn of a run, the caller paces it. No clock here.
- Test flows by driving a `Session` with `Input`s (`session.rs` tests); `crate::tests::state()` is a seed-3 game from the frozen test content (`fixtures/data/`, `crate::tests::data()`), never the shipped `data/`, so balance never moves a flow test. A fixture creature lacking a part a flow needs gets it from a `game::testing` helper (`opportunist_along`: a hostile with `Opportunist`, for the free-blow warning tests) rather than regenerated fixtures.
