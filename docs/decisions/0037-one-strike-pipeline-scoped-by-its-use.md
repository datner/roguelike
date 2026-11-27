---
permalink: roguelike/decisions/0037-one-strike-pipeline-scoped-by-its-use
title: 0037-one-strike-pipeline-scoped-by-its-use
type: note
status: proposed
---

# 0037 — One strike pipeline with a fixed event at each stage, scoped by its use

Date: 2026-11-27

Builds on [[0002-command-queue]] and [[0036-an-opening-is-sure-and-spent-by-an-action]], whose
"action id" this names a **use**.

## Context

[[modularity]] measured what the owner felt: nearly every new part edits a resolver. Of about 50
mechanical parts, 13 act through a handler; the rest are switches `combat`, `ranged`, `spell` and
`command` read directly. Four causes: hook points exist only where someone once needed one; melee,
shot and spell strike repeat the same stages three times (plus copies in `aim` and `technique`);
handlers see too little (`Ctx` has no blueprints and no clock); and no event says whose use it is,
so no handler can scope itself. A test in `style.rs` (`a_riposte_never_strikes_beyond_reach`)
confirmed what that last cause costs: a perfect dodge of a shot sets off the same `PerfectDodge`
as a melee one, and the Fencing riposte strikes the archer across the room.

The four options in [[modularity]] were weighed. A generic reaction part (option 4) needs the
other three first, and which reactions exist is a content question; it is the next plan, not this
one.

## Decision

- **A use** (`Use`, `game/src/resolve.rs`) is one actor's doing and everything it causes: its
  `UseId`, actor, `Delivery` (`Melee`, `Missile`, `Spell`), what it came through (`via`: the
  technique, spell or missile, if any), the skills it uses, the styles it follows
  (`style::following`, computed once), the weapon, and its `cause` (the use that set it off, for a
  reaction). `Use::of(world, blueprints, actor, how)` builds one, pure, so appliers, handlers and
  previews build it the same way.
- **Uses live for one drain.** An applier that starts a use mints a `UseId` and stores the `Use` in
  `GameState.uses`; commands that carry on a use (`DealDamage`, `Ride`, `ApplyEffect`, `Attack` as
  a reaction) carry its `UseId` (`Copy`, so `Command` stays `Copy`). The table is cleared when
  `apply_commands` has drained both queues, and never saved: no save happens mid-drain.
- **Handlers see the use.** `event::Ctx` gains `blueprints`, `now` and `during: Option<&Use>`, the
  use the event belongs to (`None` outside one: a bleed tick, an expiry). The fire site sets it;
  events stop carrying what a handler can now work out (`Mastery`, `now`).
- **One pipeline.** `resolve::strike(state, &use, target, roll)` is the only way a strike resolves,
  through these stages in this order, each with its event whether or not anything listens:

  | Stage | Event | Fired as |
  |---|---|---|
  | Odds | `AttackOdds` (attacker, then defender) | question; skipped when the delivery gives the outcome (a spell) |
  | Roll | — | `combat::resolve`, the combat stream |
  | Crit | `CritOdds` (attacker, then defender) | question; rolled only when its chance is above zero |
  | Struck | `Struck { outcome, crit }` at the defender, then the attacker | `set_off` |
  | Opening | — | `effect::pay` (ADR 0036) |
  | Damage | `BeforeTakeDamage`, `Damaged`, `AfterHit` | `dispatch` from `deal_damage`, every delivery |
  | After | — | ledger, `sleep::harmed`, training |

  A delivery is what differs and only that: melee picks the weapon, checks reach, adds weapon
  shapes and the shove; a missile flies, lands or breaks, and an aimed hit unbalances; a spell
  catches its footprint, fizzles, and rides `SpellRiders`. Previews (`aim`, `combat::odds`,
  `spell::inspect_cast`) call `resolve::preview`, the question stages only.
- **`Struck` replaces `PerfectDodge` and `Deflected`.** One notification, matched on `outcome`, so
  a part that answers "any crit" or "any dodge" registers once.
- **A melee strike needs reach.** The melee delivery refuses a target its weapon cannot reach,
  whoever asked for the strike. Reactions are ordinary uses with a `cause`, so the rule binds them.
- **Style principles follow the use.** A principle applies only to a use that follows its style
  (`Use.follows`); a riposte is a melee use of the defender's, built by `Use::of`, and strikes
  only if that use follows the style.
- **Determinism** (ADR 0005). Each stage draws a fixed number of times; a new roll only when a
  chance is above zero, so seeded worlds keep their draws as stages are added. Moving the three
  paths onto one pipeline may reorder draws once; the bench is re-run and the moved numbers named.

## Consequences

- A new part that acts during a strike is a handler on a stage's event, scoped by `ctx.during`:
  no resolver edit. The worked cases of [[modularity]]: an item that lets spells crit answers
  `CritOdds`; heal on any crit and a style's bleed on melee crits handle `Struck` (the second
  checks `during.follows`); each needs at most one new command (`Heal`), the `add-command` recipe.
- An echo still needs its own command (no cost, the target a participant, `cast`'s strike half
  only); it comes with the reactions plan, as does the generic reaction part.
- `OnHit` handles `AfterHit` for melee uses only, so shots keep their untyped damage.
- `ai.rs` stays outside events; evented AI is its own decision.
- The RNG a handler gets stays the combat stream; choosing one per event waits for a handler that
  draws outside combat.

## Relations
- part_of [[Decisions]]
- builds_on [[0002-command-queue]]
- builds_on [[0036-an-opening-is-sure-and-spent-by-an-action]]
- relates_to [[0005-rng-streams]]
- relates_to [[0019-styles]]
- relates_to [[modularity]]
- relates_to [[events]]
- relates_to [[modular-resolution]]
