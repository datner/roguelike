---
name: add-command
description: Recipe for adding a new player or world action (move, attack, pick up, open, etc.) to the game crate as a Command. Use whenever a task adds or changes something that mutates game state.
---

# Adding a Command

Every state change goes through `game::Command` and `apply_commands` (ADR 0002). Every action runs in a bracket, Attempt, Do, Done (ADR 0037, `docs/events.md`): a new action is a **verb**. A command with no actor (`UpdateFov`) is bookkeeping and skips the verb steps. Rules the steps rely on (borrows, RNG streams, time, log grammar) are in `game/CLAUDE.md`.

Worked examples: `Move`/`Wait` (`assembly/movement.rs`) and `Attack` (`assembly/attack.rs`) for a verb with something to ask; the plain verbs in `game/src/verbs.rs` (`plain!`) for one that asks nothing; `Damage` (`damage.rs`) asks and reports, with parts on its Attempt and Done; `Strike` (`strike.rs`) splits a loaded Do into actions, and `combat::blow` brackets one and reads its exit with `state.turn.exit::<Strike>(id)`; `Fire`/`Throw` (`ranged.rs`) push a `Strike` and a `Land` that reads its sibling's result through `Turn::latest_exit`; `Cast`, `Pay`, `Perform` bracket sub-actions themselves (`strike::run`) and never call `state.run`. A nested `strike::run` or `bracket` call is passed its action as a `Consequence` cause explicitly.

1. **Verb.** A `Copy` struct of `Entity` ids and plain data in the action's own module, and `impl action::Verb`:
   - `NAME`, `actor`, `on`, `participants` (whose death interrupts it);
   - `how` (means: `Means::of(MeansId::MELEE)` etc., or `means::of(world, blueprints, &[with], default)` where a part may name its own in `Delivers`; reach, skills, weapon or `via`), `cost` (a `cost.rs` constant; `None` for a consequence);
   - `Ask`, what parts may rewrite (`()` if nothing), `ask` its value before any part, `settle` for the verb's own rules after them;
   - `unreachable`, if its reach can fall short: a reason from `data/reasons.ron`, read with no draw;
   - `act`, the Do.

   Done when `Command` has a variant `Name(Name, Option<ActionId>)` that `apply_commands` sends to `bracket`, `Command::caused_by` fills its cause, `participants` delegates to the verb, and `From<Name> for Command` builds a root one.
2. **The Do** is the one mutation: read into locals, then write; read what parts decided only from `asked`; on failure log a player-facing message and return; a step a part might hook is its own verb pushed by this Do, never a hook; return the verb's `Result`.
3. **Parts** answer the verb's `Attempt<V>` (`ev.refuse(reason)` from `data/reasons.ron`, or rewrite `ev.ask`) or its `Done<V>` (`ctx.out.push` a consequence, `ctx.out.react` a reaction). Register with the side they hear (`Actor`, `On`, `Both`).
4. **Previews.** `action::preview(state, verb)` is the Attempt alone, so preview and Do agree. A refusal before it costs time goes in `reject_input` from the same function the Attempt uses; no refusal message is written in two places.
5. **Player input** (if the player triggers it): a `PlayerAction` variant in `game-core/src/base/input.rs` (items cross as `ItemRef`), translated in `time::take_turn`. The key and chooser are the `add-ui` skill.
6. Re-export from `game/src/lib.rs` what `front` and `gui` need.
7. **Tests** beside the verb: the success path and each refusal asserting unchanged state and the exact log line (`testkit::last_log`), on `bare_state()` with `state.run(verb.into())`; a player action also gets one through `take_turn`.
8. `scripts/check.sh` passes.

A new dispatch mechanism, scheduler or clock is out of scope: note it as a follow-up.
