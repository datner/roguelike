---
name: add-spell
description: Recipe for magic in the game crate — a new spell, a new discipline (a way to pay for casting such as mana, heat, reagents or HP), or a new spell payload or shape (area, cone, summon). Use whenever a task touches `spell/mod.rs`, casting, or a slice of `docs/plans/spells.md`.
---

# Spells and disciplines

Read ADR 0014 first. A **spell** says what happens (`Spell { school, range, power }` + payload parts); a **discipline** on the caster says whether and at what price (an `Attempt<Cast>` claim, refusal and price). `spell::cast` and the spell data stay resource-blind. A task may take more than one branch.

## A. New spell

1. `data/entities/<Name>.ron` modelled on `Firebolt.ron`; its school must be claimed by a discipline some caster has, or the cast fails with "You have no way to cast …".
2. Teach it: attach it to the caster (the player's in `GameState::new`; another creature lists it in its blueprint).
3. Test: the caster can `ready_cast` it, and casting on `bare_state()` does what its payload says.

## B. New discipline

1. **Parts** (`add-part`): the rule on the caster (`<Resource>Casting { school, <price>_per_power }`) and any pool as `value` + `as_of` computed on read. Per-spell state (like `Recharging`) goes on the spell entity.
2. **Handlers** in `spell::register`, each with a named `prio.rs` constant. `Attempt<Cast>`: for its own school only, claim the cast (`way`, `stat`, `costs`, `price`); if it cannot pay, `ev.refuse(reason)` with an `OWN` reason from `data/reasons.ron` and `Break`. `Pay`'s Do pushes `Recharge`/`SpendMana`/`Damage`/`UseUp` by `Casting.price`; a new way to pay is a new `Price` variant and its commands (`add-command`).
3. Give the discipline to a caster and a spell of its school.
4. **Tests:** claimed and paid; blocked with the exact reason and nothing spent; an unclaimed school refused; save round-trip of a part-spent pool.
5. **Seam check:** `git diff` shows no change to `spell::cast`, `ready_cast` or `Spell`; if one was needed, fix the seam (ADR 0014) first.
6. Show the pool through a `view.rs` function (`add-ui`).

## C. New payload or shape

1. A payload is a part on the spell (like `SpellDamage`); shape is a pure `area(..)` fn returning an ordered tile list; affected creatures are processed in `SpawnSeq` order.
2. `cast` dispatches on the payload parts present; `aim` previews through the same `area`/flight functions (ADR 0013).
3. Randomness from an existing stream that fits or a new `rng::stream` id + `Rngs` field (ADR 0005); say in the report when draw order changes.
4. Tests: the pure geometry first (walls block, edges, ordering), then through `Command::Cast`.

ADR 0014 gets a paragraph when a decision changes; `scripts/check.sh` passes.
