---
name: add-part
description: Recipe for adding data-driven content to the game — a new RON blueprint, or a new reusable part (component + event handlers) that blueprints can use. Use when a task adds a creature, item, terrain feature, or a new property things can have.
---

# Adding content and parts

Content lives in `data/entities/*.ron`; behaviour in reusable parts (ADR 0004). Reach for a new RON file first; add Rust only when no existing part expresses the behaviour.

## Only new content

1. `data/entities/<PascalName>.ron`, modelled on a file with a similar role, using `inherits:`.
2. `blueprint::tests::loads_the_data_directory` covers it; a test that needs it by name adds an entry to `state::tests::test_blueprints()`.
3. `scripts/check.sh` passes.

## A new part

1. **Component** in `game/src/entity.rs`: plain data deriving `Debug, Clone, PartialEq, Serialize, Deserialize` (plus `Copy`/`Eq` when possible); a unit struct for a flag. Timed state is a `Timed` (ADR 0006); a regenerating pool stores `value` + `as_of`.
2. **Register** it on one `with_components!` list (its doc says which); bump `SAVE_VERSION`. A `resolved`/`custom` one (an `Entity`/`BlueprintId`/`SkillId` inside) also gets a `CustomSaved` variant, its `save_custom`/`load_custom` arms and a `…_survive(s)_a_round_trip` test.
3. **Behaviour:** handlers for (event, component) with a new named constant in `prio.rs`; they read `ctx.world` and push `Command`s into `ctx.out`. A new kind of state change is the `add-command` skill. Pure data read by an existing system needs no handler.
4. **Data:** the RON files that use the part.
5. **Tests:** the RON parses; spawning attaches the component (through `inherits` and `equipment`); the behaviour works through `fire` + `apply_commands` on `bare_state()`. A `testkit` shortcut if more than one test builds the part.
6. A part the player should see is exposed through a plain view in `view.rs` (the `add-ui` skill).
7. `scripts/check.sh` passes.

A new **means** is an entry in `data/means.ron` after `Melee`, `Missile`, `Spell`, plus items naming it in `Delivers`; a part asks `blueprints.means()` of the action's means, never its reach (`game/CLAUDE.md`).

A generic "properties" map, scripting, or a new dispatch mechanism needs an ADR first: propose it.
