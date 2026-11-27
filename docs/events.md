---
title: events
type: note
permalink: roguelike/events
---

# Events and commands

How behaviour flows through `game`: parts react to events, and only commands change the world.
A reference for working on resolution code, written from the code as of commit `f5bf371`
(2026-11-27). The why is in [[0002-command-queue]]; what the system does badly, and the
options for fixing it, is in [[modularity]]. **Being replaced:** every action becomes a bracket
(Attempt, Do, Done), decided in [[0037-every-action-is-bracketed]] and built by
[[modular-resolution]]; each of its slices brings this page up to date as it lands.

## The shape

```
 InputEvent / AI / Timer
        │
        ▼
  Command ──► state.commands (VecDeque) ──► apply_commands ──► mutates World
                    ▲         ▲                  │
                    │         │                  │ an applier fires an event
                    │         │                  ▼
                    │         │        EventRegistry::fire(ctx, target, ev)
                    │         │                  │
                    │         │       handler₁ → handler₂ → … (ControlFlow)
                    │         │                  │
                    │         └── ctx.out ◄──────┘ handlers push Commands
                    │
                    └── state.set_off  (reactions: taken only once `commands` is empty)
```

- Handlers read and never write. Appliers write. They meet in two places only: an applier fires
  an event, and what the handlers push is appended to a queue.

## Events and handlers (`game/src/event.rs`)

- An event is any `'static` struct (`BeforeTakeDamage`, `AttackOdds`, `CheckCast`,
  `PerfectDodge`). No trait and no enum: the registry keys handler lists by `TypeId`.
- A handler is registered per (event, component):
  `registry.on::<E, C>(priority, |ctx, &C, ev| -> ControlFlow<E, E>)`. It runs only on holders
  that carry `C`, and gets that holder's `&C` (the sword's `OnHit`, not the wielder's).
- Priorities are named constants in `game/src/prio.rs`, unique per event type (`on` panics on a
  duplicate), so order never depends on registration order.
- Registration happens once, in `state.rs` (`combat`, `spell`, `style`, `sleep`, `ai`, and
  `testkit` in tests).
- `Ctx` is all a handler gets: `world: &World`, `map: &Map`, `rng: &mut Pcg64` (always the
  combat stream, or a clone of it), `out: &mut Vec<Command>`, `blueprints: &Blueprints` and
  `now: Tick`. A handler works out what it needs from these (a caster's mastery from the skill
  book and the core skills; timed state against `ctx.now`), so an event carries neither
  `Mastery` nor a `now`.

### ControlFlow

- `Continue(ev)` passes the event, possibly rewritten, to the next handler; `Break(ev)` stops the
  rest. Both carry the event, because the event is also the answer.
- `fire` is a `try_fold` over the matching handlers. `event::settle(flow)` unwraps either variant;
  most callers read fields off the result (`dealt()`, `blocked`, `hit_bp`) and ignore which.
- `Break` is used to veto: a discipline on `CheckCast` sets `blocked` and breaks, so no later
  discipline overrides the refusal.

### Who receives an event

- `fire(ctx, target, ev)` runs over `[target, ..target's Attachments]`: what is in use (equipped
  items, active effects, known spells, the followed style, techniques, proficiencies). `Inventory`
  is carried and inert. One level deep: an attachment's own attachments are not visited.
- Order is priority first, then holder (target, then attachments in `Vec` order):

```
fire(AttackOdds, defender)        holders = [defender, chainmail, OffBalance, Style]
  prio 100 FOOTWORK  → each holder that has Footwork
  prio 300 DOZING    → each holder that has Dozing
  prio 400 DESPERATE → …
```

## Three ways to fire

| How | RNG | What handlers push goes to | For |
|---|---|---|---|
| `command::dispatch(state, target, ev)` | real combat stream | back of `state.commands` | what really happens: `BeforeTakeDamage`, `Damaged`, `AfterHit`, `PayCost` |
| `command::set_off(state, target, ev)` | real combat stream | `state.set_off` | reactions set off by an action, not part of it: `PerfectDodge`, `Deflected` (ADR 0036) |
| `state.events.fire` with a cloned RNG and a scratch `Vec` | clone, discarded | discarded | questions: `AttackOdds`, `ModifyCast`, `CheckCast`, `CastRisk` |

- Questions are what make previews safe: `combat::odds` and `spell::inspect_cast` ask the parts
  without drawing or changing anything, so the aim preview and the action share one code path.
- A handler on a question that pushes a command does nothing: its `out` is thrown away. Effects
  belong on notifications fired with `dispatch` or `set_off`.
- `fire_traced` is a question that calls back after each handler with the event before and after
  it; `odds_explained` uses it to name the reasons for a hit chance.

## Handlers in play

| Event | Fired | Handlers (component: priority) |
|---|---|---|
| `BeforeTakeDamage` | `dispatch`, `deal_damage` | `Armor`: `ARMOR` |
| `Damaged` | `dispatch`, `deal_damage` | none in play (tests) |
| `AfterHit` | `dispatch` at the attacker, melee only | `OnHit`: `ON_HIT` |
| `AttackOdds` | question at the attacker, then the defender (`asking` says which) | `Footwork`, `Dozing`, `Desperate`, test `SureHits` |
| `PerfectDodge` | `set_off` from `combat::announce` | `Style`: `RIPOSTE` |
| `Deflected` | `set_off` from `combat::announce` | none |
| `ModifyCast` | question at the caster | `Focus` |
| `CheckCast` | question at the spell, then the caster | `CooldownCasting`, `ManaCasting`, `BloodCasting`, `SummonLimit`, `Scroll` |
| `CastRisk` | question at the caster | `Fizzle` |
| `PayCost` | `dispatch` at whoever claimed the cast | the disciplines and `Scroll` |

## Commands (`game/src/command.rs`)

- `Command` is a `Copy` enum (`TryMove`, `Attack`, `Cast`, `DealDamage`, `ApplyEffect`, `Die`,
  `SpendMana`, `Recharge`, `Ride`, `UpdateFov`, …). Each variant has a small applier
  `fn(&mut GameState, …)`.
- `state.run(cmd)` pushes it and drains the queue. `apply_commands`, for each command:
  1. takes from `commands`, else from `set_off`;
  2. at `MAX_COMMANDS_PER_STEP` (1000) logs an error, clears both queues and stops;
  3. skips it if any of `participants()` is `Dead` (the one `Dead` check, so a dying actor's
     queued follow-ups fizzle);
  4. charges energy from `cost::of`, adjusted for rubble, doors, the phase's move cost, sprinting;
  5. runs the applier, which may push commands and fire events.
- Order is first in, first out: what an applier causes goes to the back of the queue, never runs
  inside it. "A causes B and C, B causes D" runs A, B, C, D. Appliers also push directly
  (`combat::blow` pushes `DealDamage`).
- `deal_damage` queues `Die` before it fires `AfterHit`, so a killing blow's on-hit effects fizzle
  on the dead, while `AfterHit` still fires and the combat stream's draws stay the same.

## The turn loop (`game/src/time.rs`)

```
take_turn → submit(player command)
   ├ reject_input? → refused, no time passes
   ├ run(command)                  everything it causes drains here
   ├ run(UpdateFov), run(KeepLedger)
   └ advance(): step() until PlayerReady | GameOver | Idle
        due timer   → run(timer.command())
        ready actor → act: ai::next_command → run(command)
        else        → run(AdvanceClock)
```

- Each `run` drains completely, so one action and all it sets off resolve before any other actor
  or timer moves. A creature killed by your action, or by what it set off, never takes its turn.

## The three strike paths

The same stages are written three times; most cross-cutting rules touch each.

| Stage | Melee `combat::blow` | Shot `ranged::launch` | Spell `spell::cast` |
|---|---|---|---|
| Ask | `AttackOdds` via `odds_explained` | `AttackOdds` via `odds_explained` | `ModifyCast`, `CheckCast`, `CastRisk` via `inspect_cast` |
| Roll | `resolve` (combat stream) | `resolve` (combat stream) | fizzle, cover (spell stream); spells always strike what they catch |
| Tell | `announce` (`set_off` `PerfectDodge`/`Deflected`) | `announce` | log line |
| Opening | `effect::pay` on a hit | `effect::pay`; an aimed hit `unbalance`s | `effect::pay` per target |
| Damage | push `DealDamage{Melee}` | push `DealDamage{Ranged}` | push `DealDamage{Spell}`, then `Ride` per `SpellRiders` |
| After | `AfterHit` (in `deal_damage`) | none | none |
| Train | `skill::after_blow` | `skill::after_blow` | `skill::train` |

## Worked example: a parried goblin and a riposte

```
commands: [Attack{goblin→you}]
Attack → blow
   odds_explained   question: AttackOdds at goblin, then you
   resolve          → PerfectDodge
   announce         → set_off(you, PerfectDodge) → Style riposte pushes Attack{you→goblin}
commands: []   set_off: [Attack{you→goblin}]
Attack{you→goblin} → blow → Hit → push DealDamage
DealDamage → dispatch BeforeTakeDamage (Armor) → Health -= dealt → dispatch Damaged
           → dead? push Die → dispatch(you, AfterHit) → OnHit pushes ApplyEffect
commands: [Die, ApplyEffect]
Die → despawned;  ApplyEffect → participant dead, skipped
```

## Relations

- explains [[0002-command-queue]]
- relates_to [[0006-time-model]]
- relates_to [[0014-spells-and-disciplines]]
- relates_to [[0036-an-opening-is-sure-and-spent-by-an-action]]
- relates_to [[modularity]]
