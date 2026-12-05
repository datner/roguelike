---
name: add-command
description: Recipe for adding a new player or world action (move, attack, pick up, open, etc.) to the game crate as a Command. Use whenever a task adds or changes something that mutates game state.
---

# Adding a Command

Every state change goes through `game::Command` and `apply_commands` (ADR 0002). Every action runs in a bracket, Attempt, Do, Done (ADR 0037, `docs/events.md`): a new action is a **verb**. A command with no actor (`UpdateFov`) is bookkeeping and skips the verb steps. `game/CLAUDE.md` holds the rules each step relies on (borrows, RNG streams, time, log grammar). Follow these steps in order.

`Move` and `Wait` in `command/movement.rs`, `Attack` in `command/attack.rs` are the worked example for a verb with something to ask; the plain verbs (`PickUp`, `Drop`, `Equip`…) in `game/src/verbs.rs` are the one for a verb that asks nothing (the `plain!` macro). `Damage` (`game/src/damage.rs`) is the worked example for a verb that asks and reports (its `Ask` is `Taken`, its `Result` the damage dealt) with parts on both its Attempt (`Armor`) and its Done (`OnHit`); a consequence pushes it with `Command::from(Damage { .. })`, and a Do pushes its follow-up with its own cause (`bracket` stamps what a Do pushes as a `Consequence` of its action, so a Do just pushes). `Strike` (`game/src/strike.rs`) is the worked example for a loaded Do split into actions: its Attempt asks the odds (`combat::Odds`, with `settle` making an opening sure), its Do rolls, pays the opening and pushes `Damage`, and an applier that must know how it landed (a bump's shove, a technique's riders) runs it now through `combat::blow`, which calls `bracket` and reads the exit with `state.turn.exit::<Strike>(id)`. An effect's tick (`BleedTick`) is a verb whose actor is the effect. `Fire` and `Throw` (`game/src/ranged.rs`) show a follow-up that needs its sibling's result: their Do flies, then pushes a `Strike` and a `Land`, whose Do finds that `Strike` in `state.turn` (`Turn::latest_exit`, as the ids are not minted yet) and reads how it landed. `Cast`, `Pay` (`spell/mod.rs`) and `Perform` (`technique/perform.rs`) are verbs too: a Do that must see a sub-action end brackets it itself (`strike::run`, a rune's `Burst`), caused by its own action, and never calls `state.run`. `Attack` (the bump, `command/attack.rs`) is a verb too: its Do runs its blows through `combat::blow`, caused by it. Only bookkeeping (no actor) runs unbracketed. A nested `strike::run` or `bracket` call must be passed its action as a `Consequence` cause explicitly: only what a Do pushes is stamped for it.

1. **Verb.** Write a `Copy` struct of `Entity` ids and plain data in the action's own module (a verb that asks nothing: `verbs.rs`, with `plain!`), and `impl action::Verb` for it:
   - `NAME`, `actor`, `on` (what it acts on), `participants` (whose death interrupts it);
   - `how` (means: `Means::of(MeansId::MELEE)` etc. for a verb that is one of the three, `means::of(world, blueprints, &[with], default)` where a part may name its own in `Delivers`, none for a verb that delivers nothing; reach, skills, weapon or `via`), `cost` (a constant from `cost.rs`; `None` for a consequence);
   - `Ask`, what parts may rewrite (`()` if nothing), with `ask` its value before any part, and `settle` for the verb's own rules after them;
   - `unreachable`, if its reach can fall short (a contact `Strike` beyond its weapon): the verb's own refusal, a reason from `data/reasons.ron`, read from the world with no draw (`Strike` is the example);
   - `act`, the Do.

   Done when `Command` has a variant `Name(Name, Option<ActionId>)` that `apply_commands` sends to `bracket`, `Command::caused_by` fills its cause, `participants` delegates to the verb, and `From<Name> for Command` builds a root one.
2. **The Do** (`act`) is the one mutation:
   - Read into locals first, then write.
   - Read what parts decided only from `asked`; never fire an event or ask again.
   - Failure: log a player-facing message and return.
   - A step a part might want to hook is its own verb, pushed by this Do (`state.commands.push_back(Command::Next(.., Some(action.id)))`), never a hook.
   - Return the verb's `Result`.
3. **Parts** answer the verb's `Attempt<V>` (refuse with `ev.refuse(reason)`, a name from `data/reasons.ron`; rewrite `ev.ask`) or its `Done<V>` (push a consequence with `ctx.out.push`, a reaction with `ctx.out.react`; a reaction that is a bracketed verb is built with `Action::of` first when the part must ask whether it follows a style, as the riposte does). Register them with the side they hear (`Side::Actor`, `On` or `Both`).
4. **Checks shared with previews.** A preview is `action::preview(state, verb)`, the Attempt alone, so the preview and the Do get one answer. If the player's input can be refused before it costs time, say so in `reject_input`, from the same function the Attempt uses. Done when no refusal message is written in two places.
5. **Player input (only if the player triggers it).** Add a `PlayerAction` variant in `game/src/input.rs` (items cross the seam as `ItemRef`) and translate it to the command in `time::take_turn`, resolving each `ItemRef` against the list the player may use. The key and any chooser/aim UI is the `add-ui` skill.
6. **Re-export** from `game/src/lib.rs` what `front` and `gui` need.
7. **Tests** next to the verb: the success path, and each refusal asserting unchanged state and the exact log line (`testkit::last_log`). Use `bare_state()` and `state.run(verb.into())`. A player action also gets one test through `take_turn`.
8. `scripts/check.sh` passes.

A new dispatch mechanism, scheduler or clock is out of scope for this recipe: note it as a follow-up.
