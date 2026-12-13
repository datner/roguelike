# gui crate — windowed frontend

eframe/egui (ADR 0020). Thin shell around `front` and `game`: maps keys to `front` inputs and draws. **No game rules and no flow rules here**: what a key does is `front::session`, what an action does is `game`. Plan: `docs/plans/gui.md`. What each module is for is `docs/MAP.md`; its API is `scripts/map.sh --sigs <path>`.

## Module rules

- `input.rs` — the only place keys are bound; README "Controls" lists every binding. Printable keys come from `Event::Text`, named keys from `Event::Key`.
- `app.rs` — picks the key map from `Session::keys` (or `Menu::typing`), paces `Session::auto_step` on the frame clock, saves through `title::finish` on quit and window close.
- `theme.rs` — the terminal look. Draw text through `theme::line`/`panels::job` and boxes through `boxed`; no other fonts, sizes, rounding or shadows.
- `map_view.rs` — the single tile↔pixel mapping (`TILE`, `Layout`) and the one `Rgb` → `Color32` conversion. Draws `game::render_layers`, never `render_view`. Light is stepped bands (the owner's ruling; an unlit tile never glows); a wall fixture is drawn in its own colour, never tinted by light (the owner's ruling). The held light's flicker is `game::Flicker::at` on the frame clock, never from the game's state. What it should look like is `docs/look.md`.
- `fx/` — effects (`Session::take_fx`, ADR 0022) on the frame clock, never read by `game`. Everything plays on the motion clock, which stands still through a blow's held frame; any input calls `finish`. Keep effects as glyphs and text on the cell grid. Motion off plays no death.
- `sound.rs` + `sound/` — what a turn sounds like (docs/plans/sound.md): `soundings` is a pure function of the turn's effects; pitch moves by a hash, never an RNG. Only `sound/device.rs` touches `kira`, opened by `main` alone; F4 mutes (the window's own setting).
- `scene.rs`, `ground.rs`, `dust.rs`, `embers.rs`, `ripple.rs`, `sprites.rs` — look only, each a pure function of world tile, `SpawnSeq` or distance and the motion clock; none with `still`. `testing::harness` turns weather and embers off so shots predate them. F2 sprites, F3 motion off (`--still`) are the window's own settings, never sent to `front`.
- `modes.rs` — what each `Mode` draws and what the pointer does in it, returned as `front` inputs. A hover moves a cursor only when the pointer moves to a new tile.

## Rules

- **Keyboard first.** Every action has a key; the mouse only drives the same flows. No mouse-only action.
- Never refer to hecs, `Command` or `Entity` (checked by `scripts/check.sh`).
- **Never run the binary.** Test key mapping and geometry as pure functions, `App::update` with `Press`es and an `Instant`, and drawing with `egui_kittest::Harness` (headless; it panics on a glyph no font has, so a new glyph in content must be in `assets/JuliaMono-Regular.ttf`). Window tests use `testing.rs` (`window`, `type_text`, `press_key`, `set_clock`; `harness` skips the camp's scene, `harness_in_scene` keeps it) and load the frozen `fixtures/data/`, never `data/`.
- **Tests and shots never open an audio device**; sound is judged by numbers in tests and by ear through `scripts/hear.sh`.
- A new screen or effect gets a shot (`SHOTS`, `scene` in `app/shots.rs`) on the stopped clock; a drawing change runs `scripts/shots.sh --check` (root `CLAUDE.md`), and an intended one `--update`s and commits the references.
- Engine line (ADR 0031): `gui` stays on eframe; effects, light and weather are drawn with the `Painter`. Ask before building anything that needs post-processing over the whole window or cannot stay under ~8 ms a frame on a full map view in release.
- egui 0.37 API: `App::ui(&mut self, ui, frame)`, `egui::Panel::{right,bottom}(id).show(ui, …)`, `CentralPanel::default().show(ui, …)`. Check `~/.cargo/registry` before anything else.
