# front crate — what every frontend shares

The keyboard flows, the title menu and save files, shared by frontends (ADR 0020). **No drawing, no key bindings and no game rules here**: what a move, attack or pickup *does* is a `Command` in `game`. What each module is for is `docs/MAP.md`; its API is `scripts/map.sh --sigs <path>`.

## Module rules

- `session/` — the one place a frontend's input becomes a turn or a mode change. A flow rule (a refused shot keeps the cursor up, any key stops a run) lives here once, never in a frontend. The free-blow warning holds a provoking step or shot once per fight for each kind.
- The log scrolls through `LogBack`/`LogForward`; `Session::log_view` and `text::log_title` give each row's rail, class and freshness, wrapped, so frontends never slice, wrap or draw the thread themselves.
- The camp's scene (ADR 0039): `Mode::Scene` for a new game of a lineage with no records; it changes no state and is never saved. Typing, walking and fades are the frontend's clock.
- Notices (ADR 0039, Notices; `session/notice.rs`): an idea forming or `Fx::Sign` queues a `Notice`; it opens as `Mode::Notice` from play when the frontend calls `Session::calm` with its effects played and no hostile in view. Presentation only: dismissing leaves the save as if none was queued.
- `menu.rs`, `overlay.rs`, `targeting.rs` — pure state: `handle` takes input and returns an action that `Session` or `title` performs. Frontends draw them from accessors and views, never private fields. What a shot does is `game::aim`, a spell costs `game::spells`, looking reveals `game::inspect`: never name a resource or rule here.
- `prompt.rs` — the status line's keys as actions; never name a key here.
- `saves.rs` — rename never overwrites; a save that failed to load is never overwritten; no save after death: `bury` writes the record to `legacy.ron` before removing the save (ADR 0008, 0026).
- `title.rs` — the only file IO besides `saves.rs`; its messages are shown as-is.
- Text the player reads is built here, so frontends say the same thing; styling is the frontend's.

## Rules

- No drawing crate; never refer to hecs; never name `Command` or `Entity` (checked by `scripts/check.sh`).
- Timing is the frontend's: `Session::auto_step` is one turn of a run, the caller paces it. No clock here.
- Test flows by driving a `Session` with `Input`s; `crate::tests::state()` is a seed-3 game from the frozen `fixtures/data/`, never `data/`. A fixture creature lacking a part a flow needs gets it from a `game::testing` helper, not regenerated fixtures.
