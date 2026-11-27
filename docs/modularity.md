---
title: modularity
type: note
permalink: roguelike/modularity
---

# Modularity of resolution: findings

Input to the design session on making the resolution system modular. Measured from the code as
of commit `f5bf371` (2026-11-27); how the system works is in [[events]]. The owner's aim: most
new parts and mechanics should be a contained change (a part, a handler, RON) that hooks into
resolution, not an edit to the resolvers. The owner's experience is that every new component
needs the system tweaked to fit it. **The findings confirm it.**

## The measurement

- `with_components!` (`game/src/entity.rs`) lists about 50 mechanical parts (`plain`, plus
  `OnHit`, `Style`, `Technique` in `resolved`).
- 13 change behaviour through a handler: `Armor`, `OnHit`, `Footwork`, `CooldownCasting`,
  `ManaCasting`, `BloodCasting`, `Scroll`, `SummonLimit`, `Focus`, `Fizzle`, `Style`,
  `Desperate`, and the marker `Dozing`. About 17 handlers over about 12 event types.
- Most other behaviour parts are switches a resolver reads with `world.get`:

| Part | Read by |
|---|---|
| `Graze`, `Deflect` | `combat::odds_explained` |
| `Strikes` | `command::attack`, `shaped_victims`, `wielded_shape` |
| `Spends` | `combat::blow_strike` |
| `SpellRiders`, `Area`, `Chain`, `Delay` | `spell::cast`, `spell::footprint` |
| `Stumbles` | `command.rs` |
| `Skirmish`, `Draws`, `TakesCover`, `Roams`, `SprintAi` | `ai.rs`, which fires no events |

- History agrees (lines changed in `game/src`):
  - `053e9d9`, `SpellRiders`: 92 lines in `spell.rs`, plus entity, blueprint, save.
  - `e6092fe`, an opening is hit for sure: 17 files (combat 143, technique 65, aim 69,
    effect 63, spell 36, style 32, command 30, ranged 30, …).
  - `b085563`, aimed shots: `ranged.rs` 178, combat 38.
  - `b03e696`, `Stumbles`: `command.rs` 93.

## Four causes

1. **Hook points exist only on demand.** The resolvers (`combat::blow`, `ranged::launch`,
   `spell::cast`, `command::attack`) are straight-line code with events added where someone once
   needed one. A part that wants to act at a step without an event becomes a direct read, or a
   new event spliced in: either way, an edit to the resolver.
2. **One concept, three implementations.** Melee, shot and spell strike each repeat odds,
   outcome, opening, damage, ledger and training (the table in [[events]], The three strike
   paths), and `aim` and `technique` hold more copies. A cross-cutting rule (openings; crits) is
   written into each.
3. **Handlers see too little.** `event::Ctx` has `&World`, the map, the combat RNG and `out`; no
   skill book, blueprints or clock. What a handler cannot work out, the fire site must compute and
   carry on the event (`Mastery` on the cast events says so in its doc comment). A new part with
   a new need widens an event at its fire site.
4. **Events carry no use.** Nothing says "a melee use of Fencing" or "a spell" or which action
   this is. Handlers cannot scope themselves, so every scoped behaviour needs the fire site to add
   context.

What is already contained: a new effect on the world is a `Command` variant and an applier
(the `add-command` skill); new content made of existing parts is RON only.

## Gaps found on the way

- **Style principles ignore whether the use follows the style.** `style::riposte`
  (`style.rs`) checks only the style skill's level. `style::following` (domains, `follows`,
  `wielding`) gates training only, and handlers cannot call it (it needs the `SkillBook`).
- **Likely bug, not run or tested:** `ranged::launch` calls `combat::announce`, so a perfect dodge
  of an arrow sets off `PerfectDodge`, and the riposte pushes `Attack` at the archer. Neither
  `command::attack` nor `combat::blow` checks reach, so a Fencing riposte may strike an archer
  several tiles away. The riposte tests (`style.rs`) cover melee only.
- **`Cast` as a reaction misbehaves.** A handler re-casting (an echo) through `Command::Cast`
  pays `cost::CAST` energy, re-runs `CheckCast`/`PayCost` (mana twice), returns silently when
  refused, and its `participants()` are `[actor, spell]`, without the target, so a dead target
  does not stop it. ADR 0036 already notes the first echo needs an action id.

## Worked cases from the discussion

What it would take today, as tests of any redesign:

- **An item that lets spells crit.** A question event (`SpellCrit { crit_bp: 0 }`, beside
  `CastRisk`) answered by the item's part through the caster's `Attachments`; a roll in
  `spell::cast` only when `crit_bp > 0` (so seeded worlds keep their draws). Melee and shots need
  their own crit question and roll in `blow` and `launch`.
- **An echo on crit.** A `set_off` notification at the caster; the item's handler pushes a new
  `Command::Echo { caster, spell, target }`: no `cost::of`, participants `[caster, target]`, runs
  `cast`'s strike half without paying.
- **Heal on any crit.** One `Critted` notification, fired by a helper called from the real
  resolution of all three paths (as `sleep::harmed` is), never from questions (their `out` is
  discarded). The healing part must be attached. Needs a new `Command::Heal`.
- **A style's bleed on crits, but not spell crits.** The fire site computes
  `style::following(.., used)` and carries it on `Critted`; the `Style` handler skips unless its
  skill is in it. Spell uses are Magic-domain, so a melee style never matches.

Each of these edits two to four resolvers today, which is the problem in small.

## Options to weigh

In order of payoff. **Decided** (2026-11-27): 1–3 as one bracket for every action, not only
strikes, in [[0037-every-action-is-bracketed]], built by [[modular-resolution]]; 4 is the next plan.

1. **One strike pipeline with an event at every stage**, fixed up front (odds, outcome, crit,
   damage, landed, after): `blow`, `launch` and the spell strike become deliveries of one
   `resolve`. Qud's model: events at every step whether or not anything listens yet.
2. **A `Use` carried on every event of an action**: actor, delivery (melee, shot, spell,
   technique, echo), skills used, styles followed, weapon, action id. Computed once; handlers
   scope themselves. Fixes the style gap and the riposte bug generally.
3. **A wider read-only `Ctx`**: skill book, blueprints, `now`, and an RNG stream chosen per event
   rather than fixed to combat.
4. **A generic reaction part**, generalising `OnHit`, `SpellRiders` and Riposte:
   `Reacts([On(event, scope, do: ApplyEffect | Heal | Ride | AttackBack …)])`, so most new items
   and principles are RON only. Depends on 1 and 2.

Constraints any option keeps:

- Determinism (ADR 0005): the number of draws per stage stays fixed, as
  `on_hit_applies_effects` rolls every entry whatever the chances; new rolls only when a chance
  is above zero.
- Previews: `aim`, `combat::odds` and `inspect_cast` call question stages only.
- Mutation only through commands (ADR 0002).
- `ai.rs` stays outside: evented AI is its own decision.

Cost: 1 and 2 rewrite combat, ranged, spell, technique and aim, the most-tested code in the
crate.

## Relations

- part_of [[events]]
- relates_to [[0002-command-queue]]
- relates_to [[0005-rng-streams]]
- relates_to [[0019-styles]]
- relates_to [[0036-an-opening-is-sure-and-spent-by-an-action]]
