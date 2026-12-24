---
title: Area sweep
type: note
permalink: roguelike/briefs/area-sweep
---

# Area sweep

A brief: what settling `base-lift` slice 9 (T161) with the owner on 2026-12-24 found and concluded about how an area act gets its shape and outcome in the resolution chain. It points to a refactor not yet planned; a design session writes the plan `area-sweep` from it. The GDD, the bible and the ADRs win over it. The owner agreed on the direction ("let's say this is the right direction") but has not approved any of the details below. The names are proposals.

## Why

ADR 0046 says a reaction between two systems becomes a command or event the owning system handles, never a direct call. `effect`'s expiry calls `technique::land_resolve` (a telegraph lands) and `spell::detonate_resolve` (a rune bursts) directly. Base-lift slice 9 routes both through interim `Hooks` (`land`, `detonate`) so that no behaviour changes. This plan removes those hooks.

The owner rejected reaction-specific commands (`Land`, `Detonate`) as too narrow: commands should be generic and reusable across systems. The owner also pointed out a naming problem. "Burst" belongs to containers: spider eggs, cysts and sacks burst without blasting anything. So the area act needs a name of its own.

## What the code does today

Four places strike everyone in an area, built three different ways:

| Where | Tiles from | Who is caught | What each takes |
|---|---|---|---|
| Area cast (`spell::strike_caught_resolve`) | the spell's `Area` around the aim | `Area.hits` | frozen `Dice` less falloff per tile, then riders |
| Rune expiring (`Burst` verb, `rune: true`, via `detonate_resolve`) | `Blast.area` around the rune | `Blast.area.hits` | `Dice` built from `Blast` |
| Flask shattering (`Burst`, `rune: false`, via `shatter_resolve`, caused by the landing) | the item's `Area` around the landing | `Area.hits` | `Dice` from `SpellDamage`, bonus 0 (`blast_of`) |
| Telegraph landing (`technique::land_resolve`) | `Telegraph.tiles`, fixed at wind-up | enemies of the actor | the actor's blow with the technique's mods (`combat::blow_resolve`), then riders |

- **`Blast`** (`game-core/src/base/entity.rs`) is a saved part, a noun. It holds frozen damage (`min`, `max`, `bonus`, `types`) plus an `Area`. It has no position, owner or timing. A rune carries it as an effect part, fixed when the spell was cast.
- **`Burst`** (`game-core/src/base/spell.rs`) is a verb: `{ caster, at, blast, rune }`. It has its own bracket (`BurstRules`: acts on a tile, `Reach::Footprint`, spell means, no cost, provokes nothing) but no `Command` variant, so both callers run it inline with `bracket_with_resolve`. The `rune` flag picks the log line and whether fire burns grass (flasks only).
- **`Shape::Burst { radius }`** is a third "burst": an area shape. A `Blast` whose shape is a cone or a beam still goes off through `Burst`, on its own tile only (`blast_cover`).
- `expire_effect_resolve` (`game/src/effect.rs`) detaches and drops the effect, then calls land or detonate inside the `ExpireEffect` action. A comment there says this is deliberate: the wind-up's strike is caused by the expiry.

## Proposal

Data says where and what. One verb does the fanning out.

- **`Area { shape, hits, falloff }`** answers where and who. It already exists and is generic, though its doc comment calls it a spell part. It goes on whatever covers ground: a spell, a rune, a flask, later a spore pod. Rename `Shape::Burst { radius }` to something like `Shape::Ball { radius }`, so "burst" is free for containers.
- **`Payload`**, a closed enum (closed lists stay closed), answers what one caught creature takes:
  - `Payload::Dice(Dice)` is frozen damage (the rune, the flask);
  - `Payload::Blow { technique }` is the actor's own blow with the technique's mods and riders (the telegraph);
  - later variants could be `Payload::Effect(blueprint)` (spores that poison and do no damage) or a heal.

  `Blast` dissolves into `Area` plus `Payload::Dice`. `SpellDamage` stays the spell's unrolled dice.
- **One verb, working name `Sweep { by, source, at }`.** `by` answers for the act (sides, training). `source` is the entity carrying `Area`, `Payload` and its words (rune, flask, spell or telegraph). `at` is the centre. Its Do:
  1. finds the tiles: the source's `Area` around `at`, or the source's `Telegraph.tiles`;
  2. picks who is caught, by `Area.hits`;
  3. for each one, pushes the per-target verb that already exists (`Strike` with the falloff applied, or the blow, later `ApplyEffect`); riders follow a hit;
  4. takes its words and fx from parts on the source (one concern per part), not from a `rune` flag.

  The per-target verbs stay as they are. "Explosion" names one look of the act, and a cone of cold or a cleave isn't one. That's why the act gets a neutral name and the look lives in the source's parts.
- **The reactions.** `ExpireEffect`'s Done also fires at the ending effect, so the effect's own parts hear their end. A `Done<ExpireEffect>` handler on `Area` or `Telegraph` pushes `Sweep`. The flask's landing pushes `Sweep`. An area cast's Do runs `Sweep` as well, which removes the fourth copy. The `land` and `detonate` hooks go away. `Binding → Dismiss` could later take the same form.

## Constraints and costs

- **`Command` is `Copy`.** A verb can't carry `Vec` tiles or riders, so the source is passed as an entity. An ended effect is dropped in the same applier today. Proposed fix: `ExpireEffect` detaches an ended effect that carries a `Payload` but doesn't drop it, and the `Sweep` it caused drops it after resolving. The other way, dropping `Copy` from `Command`, is a wide change and not worth it here.
- **Order and causes move.** Blows and bursts become their own queued actions after the expiry, not nested inside it. Tests and bench numbers may move, so the plan runs `balance` and is not exempt.
- **Unchecked:** whether `Strike` can carry a technique's mods the way `land_resolve` passes them to `blow_resolve`. If it can't, `Payload::Blow` resolves through the blow path, or `Strike` gains a mods field (also generic).
- **Open rule for the owner:** whether grass burning becomes "fire on covered tiles", so runes would start burning grass too.

## Also open

- Hint has the same shape of problem: `unbalance_resolve` writes a hint directly, and a handler's `Ctx` can't write `log` or `kept`. Slice 9 moves `hint::{fresh, keep}` down to `game-base`. A generic `Command::Hint(Trigger)`, pushed by opening, telegraph and `style_unmet`, would make hints a reaction like any other. It needs `Trigger` in core. Not decided.
- Sleep: slice 9 moves `sleep::harmed` down. The event form is a `Dozing` handler on `Side::On` for `Done<Strike>`, `Done<ApplyEffect>` and the shove's verb, pushing `Wake`, which removes its five call sites. It's the same kind of change (order moves) and fits in this plan or one next to it.

## Relations

- relates_to [[base-lift]]
- relates_to [[events]]
- relates_to [[0046-game-crates-and-layers]]
