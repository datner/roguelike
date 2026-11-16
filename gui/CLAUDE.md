# gui crate — windowed frontend

eframe/egui (ADR 0020). Thin shell around `front` and `game`: maps keys to `front` inputs and draws. **No game rules and no flow rules here**: what a key does is `front::session`, what an action does is `game`. Plan: `docs/plans/gui.md`.

## Module rules

What each module is for is in the index (`docs/MAP.md`); its API is
`scripts/map.sh --sigs <path>`.

- `input.rs` — the only place keys are bound; README "Controls" lists every binding. Printable keys come from `Event::Text` (`Press::Char`), named keys from `Event::Key`.
- `app.rs` — picks the key map from `Session::keys` (or `Menu::typing`), paces `Session::auto_step` on the frame clock, saves through `title::finish` on quit and on window close (`on_exit`).
- `theme.rs` — the terminal look (fonts, colours, `boxed` titled borders, reverse video). Draw text through `theme::line`/`panels::job` and boxes through `boxed`, so the window keeps its terminal look; no other fonts, sizes, rounding or shadows.
- `map_view.rs` — the single tile↔pixel mapping (`TILE`, square, apart from the text grid's `theme::CELL`; `Layout`) and the one `Rgb` → `Color32` conversion. Draws `game::render_layers`, never `render_view` (that bakes light in): backgrounds as one mesh, each lit tile cut into 3 × 3 sub-quads whose light is interpolated between tile centres (an unlit tile never glows). The held light's flicker is `game::Flicker::at` on the frame clock (`app.rs`), passed into `render_layers`; never from the game's state. Which world tiles are shown is `game`'s camera. What it should look like is `docs/look.md`: the mock shots (`scripts/mocks.sh`, scenes in `docs/look/scenes/`) the owner ruled on, with the built shots (`gui/tests/snapshots/`) beside them.
- `panels.rs`, `menu_view.rs` — drawing only, from `front::text`, `Session::status` and `Menu::view`.
- `fx.rs` — effects (`Session::take_fx`, ADR 0022) on the frame clock: `Effects` schedules a turn in stream order (`plan`: flights in turn, hits after their flight, a creature's moves in turn, blows one after another after their creatures' moves, what a blow did at its contact; over `TURN` the creatures' blows play together), marks cells before the map is drawn and draws over it. Everything plays on the motion clock, which stands still through a blow's held frame. Creatures slide, lean and recoil: `place` paints those at rest onto the ground and returns the moving ones for `draw_sliding`, and `view_lag` eases the camera's origin after the player's slide (`game` never eases); while it lags, `app.rs` draws a margined view (`Layout::margined`) clipped to the plain one. Lengths are the constants at its top. A death starts when its recoil is over and sinks through blood; the player's lasts 1.5 s, closes the light (`close_light`) and holds the account back (`player_dying`; a key cuts it and is not also the key that leaves the account). Motion off plays no death. Any input calls `finish`. Keep them glyphs and text on the cell grid.
- `sprites.rs` — the atlas texture and frame UVs (ADR 0023). Sprites are off until F2 (`Press::F2`, the window's own setting; never send it to `front`).
- `modes.rs` — what each `Mode` draws (cursors and aim marks as cell styles before the map is drawn; choosers, the panel window) and what the pointer does in it, returned as `front` inputs that `App::show` hands to the session after drawing. A hover only moves a cursor when the pointer moves to a new tile, so it never undoes a key.

## Rules

- **Keyboard first.** Every action has a key; the mouse only drives the same flows (hover moves a cursor, click confirms). No mouse-only action.
- Never refer to hecs, `Command` or `Entity` (checked by `scripts/check.sh`).
- **Never run the binary** (it opens a window you can't see). Test key mapping and geometry as pure functions, `App::update` with `Press`es and an `Instant`, and drawing with `egui_kittest::Harness` (headless, no GPU; it panics on a glyph no font has). A new glyph in content must be in `assets/DejaVuSansMono.ttf` (or egui's fonts). Window tests use `testing.rs` (`window`, `type_text`, `press_key`, `set_clock` to stop time). Window tests and shots load the frozen `fixtures/data/`, never `data/`, so balance never moves a shot.
- Looking at drawing: `scripts/shots.sh` (root `CLAUDE.md`). Shots live in `app/shots.rs`: a new screen or effect gets one (`SHOTS`, `scene`), on the stopped clock so it matches its reference every run; a drawing change runs `--check`, and if the change is intended, `--update` and commit the references with it.
- Engine line (ADR 0031): `gui` stays on eframe; effects, light and weather are drawn with the `Painter`. Stop and ask before building anything that needs post-processing over the whole window, or that cannot be kept under ~8 ms a frame on a full map view in release. A wgpu paint callback for the map is proposed first, never just added.
- egui 0.37 API: `App::ui(&mut self, ui, frame)`, `egui::Panel::{right,bottom}(id).show(ui, …)`, `CentralPanel::default().show(ui, …)`. Check `~/.cargo/registry` before using anything else.
