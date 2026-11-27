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

**Status (slice 12 of [[modular-resolution]]).** Slices 1–11 and 8b built the fix decided in
[[0037-every-action-is-bracketed]]. Each cause and gap below is marked **Fixed**, **Partly fixed**
or **Open**, with the slice that did it. The text under each is the finding as measured, kept as
the record. What is left points at the plan's Out of scope follow-ups.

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
   **Fixed (slice 2, the bracket; slices 3, 4, 5, 7, 8, 8b bring each resolver onto it):** every
   action has an Attempt and a Done at every participant, so a part hooks an action, not a step.
2. **One concept, three implementations.** Melee, shot and spell strike each repeat odds,
   outcome, opening, damage, ledger and training, and `aim` and `technique` hold more copies. A
   cross-cutting rule (openings; crits) is written into each.
   **Fixed (slices 5, 7, 8, 8b):** one `Strike` verb serves the melee blow, the shot and the spell;
   its means and reach pick the path, and the paths are described in [[events]], The Strike verb
   and its paths.
3. **Handlers see too little.** `event::Ctx` has `&World`, the map, the combat RNG and `out`; no
   skill book, blueprints or clock. What a handler cannot work out, the fire site must compute and
   carry on the event (`Mastery` on the cast events says so in its doc comment). A new part with
   a new need widens an event at its fire site.
   **Partly fixed (slices 1, 2, 8):** `Ctx` has `blueprints`, `now`, `during` (the action) and
   `turn`, and events carry no `Mastery` or `now`. Left: a handler is not told its holder (plan
   follow-up from slice 11); the RNG a handler gets is still the combat stream (out of scope).
4. **Events carry no use.** Nothing says "a melee use of Fencing" or "a spell" or which action
   this is. Handlers cannot scope themselves, so every scoped behaviour needs the fire site to add
   context.
   **Fixed (slice 2):** `Action` carries the actor, verb, means, reach, skills, followed styles
   and cause, and `ctx.during` hands it to every handler of the action.

What is already contained: a new effect on the world is a `Command` variant and an applier
(the `add-command` skill); new content made of existing parts is RON only.

## Gaps found on the way

- **Style principles ignore whether the use follows the style.** **Fixed (slice 6):** a principle
  answers an action, and applies only when the action's `follows` holds its style
  (`ctx.during.follows`). The finding: `style::riposte` (`style.rs`) checked only the style skill's
  level, and `style::following` (domains, `follows`, `wielding`) gated training only, out of a
  handler's reach (it needs the `SkillBook`).
- **Likely bug, not run or tested:** `ranged::launch` called `combat::announce`, so a perfect dodge
  of an arrow set off `PerfectDodge`, and the riposte pushed `Attack` at the archer. **Fixed
  (slices 6, 7):** a riposte is refused beyond reach (`Verb::unreachable`, slice 6), and a shot's
  `Strike` has means `Missile`, so no melee riposte answers it (slice 7). The regression is
  `a_riposte_never_strikes_beyond_reach` in `style.rs`, which had covered melee only.
- **`Cast` as a reaction misbehaves.** **Fixed (slice 8):** a cast is a bracketed verb, paid by
  its `Pay` verb, not `cost::CAST` (the cost is charged to the root's actor only), with its refusals
  as `Attempt<Cast>` answers. Its participants are its caster and its tile. Left: the echo as
  content (`Echo`) is the next plan's (Out of scope).

## Worked cases from the discussion

What it would take today, as tests of any redesign, and where each stands:

- **An item that lets spells crit.** **Fixed in shape (slice 11):** a `Done<Strike>` handler reads
  the crit from the exit, and the chance is another part's on `Attempt<Strike>`; spell strikes are
  `Strike`s, so they reach it (`testkit.rs`). The item in content is out of scope.
- **An echo on crit.** **Not in content:** the test-only `Echo` (`spell.rs`) shows the verb; the
  reaction that pushes it on a crit, and any `Command::Echo`, wait for the reactions plan.
- **Heal on any crit.** **Open:** needs `Heal` and a generic reaction part (the next plan). The
  crit hook it would listen to is in place (slice 11).
- **A style's bleed on crits, but not spell crits.** **Fixed in shape (slices 6, 11):** a
  style-scoped part on `Done<Strike>` skips unless `ctx.during.follows` holds its skill; spell
  uses are Magic-domain, so a melee style never matches.

Each of these edited two to four resolvers before; now each is a part on a Done or an Attempt.

## Options to weigh

In order of payoff. **Decided** (2026-11-27): 1–3 as one bracket for every action, not only
strikes, in [[0037-every-action-is-bracketed]], built by [[modular-resolution]]; 4 is the next plan.

Status of each:

1. **One strike pipeline with an event at every stage**, fixed up front (odds, outcome, crit,
   damage, landed, after): `blow`, `launch` and the spell strike become deliveries of one
   `resolve`. Qud's model: events at every step whether or not anything listens yet.
   **Done (slices 2, 5, 7, 8, 8b):** the `Strike` verb with its Attempt and Do, and its Done; the
   means and reach pick the path (see [[events]]). Option 1 used events at every stage; the built
   one uses an action's Attempt and Done, and a Do's own steps as actions.
2. **A `Use` carried on every event of an action**: actor, delivery (melee, shot, spell,
   technique, echo), skills used, styles followed, weapon, action id. Computed once; handlers
   scope themselves. Fixes the style gap and the riposte bug generally.
   **Done (slices 2, 6):** `Action` (with `means`, `skills`, `follows`, `with`, cause), read by
   handlers as `ctx.during`; the style gap and the riposte bug fixed with it.
3. **A wider read-only `Ctx`**: skill book, blueprints, `now`, and an RNG stream chosen per event
   rather than fixed to combat.
   **Partly done (slices 1, 2, 8):** blueprints, `now`, `during` and `turn` are in `Ctx`. Not done:
   the skill book (handlers read it through `world`), the holder (plan follow-up from slice 11) and
   a per-event RNG stream (out of scope: Attempt never draws, so Done handlers are the only case).
4. **A generic reaction part**, generalising `OnHit`, `SpellRiders` and Riposte:
   `Reacts([On(event, scope, do: ApplyEffect | Heal | Ride | AttackBack …)])`, so most new items
   and principles are RON only. Depends on 1 and 2.
   **Open:** the next plan (Out of scope in [[modular-resolution]]), once the owner picks the
   reactions content needs.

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
