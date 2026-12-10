---
name: add-ui
description: Recipe for player-facing UI — a new key, mode (chooser, cursor, panel, a screen like camp), side-panel text or status line, drawn in the gui. Use whenever a task changes what the player sees or presses, including the UI half of a new game feature.
---

# Player-facing UI

`game` says what is true, `front` decides what a key does in which mode, `gui` binds keys and draws (ADR 0020, 0021). Verify with tests and `scripts/shots.sh`, never by running a binary.

1. **Data from `game`:** a `pub fn` in `game/src/view.rs` (or `aim.rs` for previews) returning plain data, re-exported from `lib.rs`. Refusals and previews come from the same `check_*`/`ready_*` fn the command uses.
2. **Flow in `front`:** a `Mode` variant in `session/mod.rs` with pure state (`handle(input) -> Option<Action>`, like `targeting.rs`), and `Mode::keys` for which `Input` it reads. Player-read text is built in `front` (`text.rs`); styling is the gui's. Test by driving a `Session`.
3. **Key** in `gui/src/input.rs`, one not already bound; README "Controls" lists it.
4. **Draw** in `gui`: over or on the map in `modes.rs`, around it in `panels.rs`, through `theme.rs` (`boxed`, `line`, `job`). Pointer use returns the same `front` inputs keys send. A new screen gets a shot in `app/shots.rs`; `scripts/shots.sh --check`, and `--update` when intended.
5. `scripts/check.sh` passes; `scripts/map.sh` if you added a file.
