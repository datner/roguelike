# game-base

The base systems: body, space and words (layer 1; ADR 0046, docs/plans/base-lift.md). Depends on `game-core` only; `game` sits on it.

- `src/lib.rs` re-exports `game_core::*` so moved files keep their `crate::` paths; `game` re-exports each module under its old path.
- A file moves here when it compiles against core alone; a use of something above base is fixed by ADR 0046's tier decisions (move it down, or turn a reaction into a command or event).
