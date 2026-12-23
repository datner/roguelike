# game-core

The kernel, the closed lists and the core vocabulary (layer 0; ADR 0046, docs/plans/core-lift.md). `game` sits on it.

- Files live under `src/base/`, at the paths `scripts/core.txt` lists; `game/src/base/mod.rs` re-exports them, so a path outside `base/` never changed.
- Everything is `pub` except the fields of `GameState`, `Resolve`, `Building` and `Beside`. `game` reads those through accessors and queues commands with `GameState::queue`; never widen a field (ADR 0002, 0037, 0047).
- Test-only accessors and fixtures sit behind the `testing` feature (`cfg(any(test, feature = "testing"))`); `mod tests` blocks stay `cfg(test)`. A core test that plays a game belongs in `game/src/assembly/tests/`.
- `scripts/check.sh core` (`systems.py --core-max 0`) proves core names nothing outside `core.txt`; a new core file is added there.
