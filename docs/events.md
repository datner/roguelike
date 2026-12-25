---
title: events
type: note
permalink: roguelike/events
---

# Events and commands

How behaviour flows through `game`: parts react to events, and only commands change the world.
A reference for working on resolution code, as built by [[modular-resolution]]. The why is in
[[0002-command-queue]]; the decision that made every action a bracket is
[[0037-every-action-is-bracketed]] (accepted), and what the system did before it, and the options
that led there, is in [[modularity]]. Every action runs as a bracket (Consider, Commit, Attempt, Do, Done): the
plain verbs (`verbs.rs`), `Move`, `Wait` and `Attack` (`command.rs`), damage, effects and death
(`damage.rs`), the melee strike (`Strike`, `strike.rs`; a bump and a technique's blow run one each
through `combat::blow`, and a bump and a one-creature technique add one per victim of the
weapon's shape through `command::shaped_blow`, ADR 0028), shots and throws (`Fire`, `Throw`, `Land` in `ranged.rs`; their flight
pushes a `Strike`), and casts and techniques (`Cast`, `Pay` in `spell.rs`, `Perform` in
`technique.rs`). Only bookkeeping runs unbracketed.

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
- How parts are read and written (ADR 0047): a handler reads through `GameState::part` or
  `entity`; an applier writes through `Resolve` (`parts` in the part's owner, `give`, `push`, …).
  Death is queued by `Health`'s owner: `health::take` pushes `Die` when health reaches 0, so it
  lands before `Done<Damage>` and a killing blow's on-hit effects fizzle.

## Events and handlers (`game/src/event.rs`)

- An event is any `'static` struct (in play, a `Consider<V>` or `Done<V>`). No trait and no enum: the registry keys handler lists by `TypeId`.
- A handler is registered per (event, component), with the **side** it hears:
  `registry.on::<E, C>(priority, Side::On, |ctx, &C, ev| -> ControlFlow<E, E>)`. It runs only on
  holders that carry `C`, gets that holder's `&C` (the sword's `OnHit`, not the wielder's), and
  only when `E` is fired at its side: `Actor` (the one acting), `On` (what it acts on) or `Both`.
  Every fire names the side it fires at, so armor (`On`) never softens the blow its wearer gives.
- A handler also gets `ctx.holder`: the entity whose part it runs for (the target or one of its
  attachments), set by `fire` before each call. The signature stays `(ctx, &C, ev)`; a part never
  stores its own `Entity`. A `Ctx` built outside `fire` holds `Entity::DANGLING`.
- Priorities are named constants in `game/src/prio.rs`, unique per event type (`on` panics on a
  duplicate), so order never depends on registration order.
- Registration happens once, in `state.rs` (`combat`, `spell`, `style`, `sleep`, `ai`, and
  `testkit` in tests).
- `Ctx` is all a handler gets: `world: &World`, `map: &Terrain`, `visible: &Grid<bool>` and `player: Entity` (the player's view, which
  `ctx.sight()` bundles as a `fov::Sight` for `ai::perceives` and `can_see_player`, ADR 0038), `rngs: &mut Rngs` (`ctx.rng(Stream)` picks the stream; ADR 0005's addendum), `out: &mut Out`, `blueprints: &Blueprints`, `now: Tick`,
  `during: Option<&Action>` (the action whose Consider or Done this is) and `turn: &Turn` (the
  turn's actions so far, with their causes and exits). `out.push` queues a consequence on
  `commands`; `out.react` queues a reaction on `set_off`; a verb's command pushed without a cause
  gets `during` as its cause. A handler works out what it needs from these (a caster's mastery from the skill
  book and the core skills; timed state against `ctx.now`), so an event carries neither
  `Mastery` nor a `now`.

### ControlFlow

- `Continue(ev)` passes the event, possibly rewritten, to the next handler; `Break(ev)` stops the
  rest. Both carry the event, because the event is also the answer.
- `fire` is a `try_fold` over the matching handlers. `event::settle(flow)` unwraps either variant;
  most callers read fields off the result (`dealt()`, `blocked`, `hit_bp`) and ignore which.
- `Break` is used to veto: a discipline on `Consider<Cast>` refuses with `ev.refuse(reason)`, a
  `Break`, so no later part overrides the refusal.

### Who receives an event

- `fire(ctx, target, ev)` runs over `[target, ..target's Attachments]`: what is in use (equipped
  items, active effects, known spells, the followed style, techniques, proficiencies). `Inventory`
  is carried and inert. One level deep: an attachment's own attachments are not visited.
- Order is priority first, then holder (target, then attachments in `Vec` order):

```
fire(Consider<Strike>, defender)       holders = [defender, chainmail, OffBalance, Style]
  prio 100 FOOTWORK  → each holder that has Footwork
  prio 300 DOZING    → each holder that has Dozing
  prio 400 DESPERATE → …
```

- A fire names its side: `Actor`, `On` or `Near`. A handler registers `Actor`, `On`, `Both`
  (`Actor` and `On`) or `Near`; `Both` never hears `Near`.
- **`Near`** is a bystander's side (ADR 0038), told only an action's Commit: everything with a
  `Position` within `action::NEAR` (1, the longest melee reach: every weapon's is arm's length) of the actor's tile or of what it
  acts on (a creature's tile, or the tile: a step's destination), that `sides` does not already
  tell, in `SpawnSeq` order (`action::near`). Every action is told, nested ones included. Only
  holders of a part with a `Near` handler for the event are gathered
  (`EventRegistry::heard_at`, then `hears`), so an event nobody answers there costs one lookup.
  Each part judges for itself whether it answers; nothing in `bracket` decides for it.

## Ways to fire

| How | RNG | What handlers push goes to | For |
|---|---|---|---|
| `command::bracket(state, verb, cause)` | Consider: clone, discarded; Commit, Attempt, Done: real combat stream | Consider: discarded; Commit: its own queues, drained before the Attempt; Attempt, Done: `push` to `commands`, `react` to `set_off` | every action: every verb's command (the plain ones in `verbs.rs`, `Move`, `Wait`, `Damage`, `Strike`, `Fire`, `Throw`, `Land`, `Cast`, `Pay`, `Perform`), and `Burst`, run by `spell::detonate` |
| `command::dispatch(state, target, side, ev)` (tests only) | real combat stream | `push` to `commands`, `react` to `set_off` | a test telling a part one Done by hand |

- Questions are what make previews safe: `combat::odds`, `spell::inspect_cast` and
  `action::preview` ask the parts without drawing or changing anything, so the aim preview and the
  action share one code path.
- A handler on a question that pushes a command does nothing: its `out` is thrown away. Effects
  belong on notifications: a Done.
- `fire_traced` is a question that calls back after each handler with the event before and after
  it; a Consider uses it to name who changed its answer and who refused it, and `combat::reasons`
  reads that trace for the reasons of a hit chance.

## The bracket (`game/src/action.rs`, `command::bracket`)

Every action runs as Consider, Commit, Attempt, Do, Done (ADR 0037, 0038). A **verb** is a `Copy` struct with
`impl Verb`; its `Command` variant holds it and its `Cause` (`Consequence(id)` or `Reaction(id)`; `None` for a root,
such as the player's input or an AI's choice). `apply_commands` sends it to `bracket` (`base/command/bracket.rs`; the exhaustive match that picks each verb's rules is the assembly's, `assembly/route.rs`), which:

1. builds the `Action` (`Action::of`: actor, verb, `on`, means, reach, skills, followed styles,
   `with`) and mints it into `state.turn` with its cause. Its **means** is a set of names from
   `data/means.ron` (`means.rs`): `Melee`, `Missile`, `Spell` first, then whatever content adds;
   each says whether its strikes roll odds and which kind of damage cause they leave. A verb's
   `how` gives its own kind's default (`Strike::of` is `Melee`, `flown` `Missile`, `caught`
   `Spell`) unless a part it is done with names others in `Delivers` (`means::of`: the technique,
   then the launcher, then the weapon). A part that answers one means and not another asks the
   table with the action's means (`means().rolls`, `.melee`), never its reach: `Footwork` answers
   a means that rolls, the riposte and `OnHit` a melee one (`OnHit` reads the means of the
   action that caused the `Damage`, through `ctx.turn`, since `Damage` itself has none);
2. ends it `Interrupted` if a participant is `Dead` or despawned, or `Refused` with reason
   `exhausted` if it is more than `MAX_REACTIONS` (3) reactions deep from its root (only `Reaction` links count: a riposte's `Damage` and `Die` are no deeper than it); in both cases
   no part is asked;
3. asks its **Consider** (`action::consider`): `Consider<V>` fired as a question at the actor
   (`Side::Actor`), then at what it acts on (`Side::On`: the entity, or for a tile every entity with a
   `Position` there but the actor, in `SpawnSeq` order; `action::sides`). Each handler gets
   the answer so far (`ev.ask`, the verb's `Ask`) and returns it rewritten (`Continue`) or refused
   (`ev.refuse(reason)`, a `Break` that skips every later handler). The verb's `settle` runs
   last, then, if no part refused, its `unreachable` (the verb's own refusal from its reach: a
   contact `Strike` at a creature beyond its weapon's reach (`strike::weapon_reach`, 1 for every
   weapon: `Strikes(Through)` shapes the impact, never the reach), `out_of_reach`; no draw, no log;
   `Reach::Shaped` strikes (the second victims of a bump's or a one-creature technique's weapon
   shape, struck from where the attacker stands at the blow, after a dash; riderless), `Reach::Flight` strikes, a shot's preview, and a technique's `via` strike are not asked).
   It yields `Asked { ask, refused, trace }`: `refused` names the holder whose part refused
   (`Why.by`) and the reason, a name from `data/reasons.ron`; `trace` lists each part that changed
   the answer. A reason's `says` may name two slots, `{with}` (what the action is done with: a
   spell's or technique's name) and `{need}` (a technique's first unmet need), and nothing else
   (`reason::check` refuses it at load). `Why` carries no payload: the caller that words the
   refusal fills both through `Reasons::words`;
   A refusal here costs nothing: the mover never resolved to act (ADR 0038);
4. unless refused, **Commits** (ADR 0038; never in a preview): charges the verb's `cost` (only if
   the actor is its root's actor: a step pushed on someone else's turn is free), then tells
   `Commit<V>` and then `Commit<Any>`, for real, at the actor, at what it acts on, and at
   `Side::Near` (see Who receives an event). Both carry what the action provokes
   (`Verb::provokes`, read once from the settled `Ask`: a step that goes somewhere, `Move`; a
   shot, throw or bolt that will be loosed, `Fire`, `Throw`, a bolt's `Cast`, a shooting
   `Perform`), so a part answering every provoking verb registers once, on `Commit<Any>`. The
   answers resolve whole before the Attempt, consequences included: `bracket` swaps `commands`
   and `set_off` for empty queues, drains them with the applier's loop (`command::drain`) and
   swaps them back, so a free blow's `Damage` and `Die` land first and nothing queued earlier runs
   among them. The free blow is such an answer: the `Opportunist` part, heard at `Near`, reacts
   with a `FreeBlow` (`opportunity.rs`, no cost) if `opportunity::opportunists` finds it
   (awake, not off balance, not fleeing, perceiving the mover through `ctx.sight()`, its melee
   reach covering the mover and, for a step, not where it goes); `FreeBlow`'s Do logs the line
   and brackets one plain `Strike`, nested (`strike::run`), and reports how it landed;
5. **Attempts**, the last chance against the world the Commit left: a dead or gone participant
   ends the action `Interrupted` (a mover a free blow killed never takes its step or looses its
   shot); if any Commit answer ran, the Consider is asked again, so the Do's `Asked` is fresh;
   then `Attempt<V>` is fired for real at the actor, then at what it acts on. A part may refuse
   there (`ev.refuse(reason)`) and may draw: it is never a preview. A refusal at the Attempt (or
   at the second Consider) is `Refused`, its cost already spent;
6. runs the **Do**, `Verb::act`, with the `Asked`. The Do is
   the only mutation, fires no event, and returns the verb's `Result`. What it pushes is stamped
   caused by it, a `Consequence` on `commands` and a `Reaction` on `set_off`, so a Do never names
   its own cause;
7. records the `Exit` (`Did(result)`, `Refused(why)` or `Interrupted`) in the turn, then fires
   `Done<V>` and then `Done<Any>`, for real, at the actor, then at what it acted on, whatever the
   exit.

- `action::preview(state, verb)` is step 3 alone: what the Do would get now.
- An action no part answers at its Commit is considered once; one answered, twice.
- What the Do pushes reaches `commands` before the Done fires, so it runs before anything the
  Done's handlers push.
- `GameState.turn` holds every action the turn has caused, with cause, exit and result
  (`Turn::action`, `exit::<V>`, `ended`, `root`, `depth`). It is cleared once both queues drain
  and never saved.

### The Strike verb and its paths

One `Strike` verb (`strike.rs`) serves every blow, and its means and reach pick the path. A melee
blow (`combat::blow`) asks `Consider<Strike>`, rolls in its Do, pays the opening on a hit, pushes
`Damage{Melee}`, and gets `Done<Strike>` (the riposte) and `Done<Damage>` (`OnHit`). A shot or
throw is `Fire`/`Throw`: its Do flies (`ranged::flight`, no draw), logs, takes the missile from its
holder and pushes a `Strike` (reach `Flight`, never refused for reach, so `launch` says how it left
and its skills are the missile's) at the creature hit, then a `Land`. `Land`'s Do reads that strike's
exit from the turn (the latest `Strike` with its own cause from its shooter at its target: no id is
known when both are pushed) and lands the missile, or, if the strike landed (`Hit`, `Graze`,
`Deflected`; a `Blocked` shot breaks nothing) and the chance comes up, breaks it. Queue order `Strike`, `Land`, `Damage` gives the
draws outcome, damage roll, break roll. One rolled blow resolves in this order (`combat::resolve`): miss → perfect dodge → hit → block → graze → deflection. The hit is rolled first; a hit is then blocked by the best worn `Block` (no roll with none, and never into an opening, which `settle` zeroes), else it lands; a miss may be a perfect dodge (no graze rolled), else a graze, which a worn `Deflect` may turn aside. A block and a deflection both leave a melee striker open (`effect::unbalance`).
A cast's strike is `Strike::caught` (reach `Footprint`): a
`Footprint` strike draws no odds, always lands, pays no opening, and makes no announce or ledger
entry. It is the only strike that does not roll for odds, so a spell's blow lands on a dodger.

A cast's price is the `Pay` verb: `Cast`'s Do pushes it first, and its Do pushes `Recharge`,
`SpendMana`, `Damage` (blood) or `UseUp` by the `Casting`'s `price`. A technique is a `Perform`
verb (reach `Footprint`, cost `PERFORM`) whose blows are `Strike`s caused by it. Why a technique
is not ready is a reason from `data/reasons.ron` (`unknown`, `unarmed`, `not_ready`, `unmet`,
`out_of_step`, `no_stamina`), given by `technique::inspect` as a `Refusal` (the reason, and for
`unmet` the need's place in `requires`); `Refusal::words` fills `{with}` with the technique's name
and `{need}` through `need_words`, from the world. A shot's own refusals (`ranged::ready_fire`)
are still strings, kept as `Refusal::Shot` until `ranged` has reasons.

Where it is aimed is a reason too, given by `technique::footprint` (`nowhere`, `at_self`,
`not_in_line`, `out_of_reach`, `unseen`, `in_the_way`, `no_enemy`, `no_room_behind`). `Perform`
refuses through its own Consider: `Perform::unreachable` returns the first reason `technique::refusal`
finds, readiness before footprint (a `Shot` is `not_ready`), so a refused `Perform` ends `Refused`
and its Do never runs. The refused input asks `action::preview` whether it is refused, then words
it with `Refusal::words` from the same world; it has no check of its own.

### Nested brackets

A Do may bracket a sub-action directly (`strike::run_resolve`, `combat::blow_resolve`,
`spell::detonate_resolve`) when it must see that action's exit before its own next step: a bump's
blows, a cast's strikes, a technique's blows (a rider follows only a blow that landed), a rune's
`Burst`. The nested action is caused by the Do's action and its Consider and Done run at once,
inside the Do. `bracket_with_resolve` is the kernel bridge that lets this happen without handing
the applier the whole world. A Do never calls `state.run` (it would drain the queue under the
applier), and pushes what need not be seen end (ADR 0037, Order and ownership).

## Handlers in play

| Event | Fired | Handlers (component: priority, side) |
|---|---|---|
| `Consider<Damage>` | the bracket: at the attacker (Actor), then the victim (On); `Ask` is `Taken` (amount, armor, kinds) | `Armor`: `ARMOR`, On |
| `Done<Damage>` | the bracket, after the Do and the `Die` it pushed; `Result` is the damage dealt | `OnHit`: `ON_HIT`, Actor: only a melee cause that dealt more than 0 |
| `Consider<Cast>` | the bracket, at the caster (a cast acts on a tile); `Ask` is `spell::Casting` (range, power, damage, the claiming `way`, `stat`, `costs`, the `price` `Pay` takes, fizzle chance); `Cast::ask` claims a scroll's cast for the scroll, since a carried scroll hears nothing; `unreachable` refuses one no discipline claimed (`no_way`); `inspect_cast` previews it | `Focus`: `FOCUS`; `Fizzle`: `FIZZLE`; `CooldownCasting` (`not_ready`), `ManaCasting` (`no_mana`), `BloodCasting` (`fatal`), `SummonLimit` (`no_room`); all Actor |
| `Done<Cast>` | the bracket, after the Do struck everyone caught | none in play (test `Echo`) |
| `Consider<Strike>` | the bracket: at the attacker (Actor), then the defender (On); `Ask` is `combat::Odds` (hit, perfect, graze, deflect, block, crit chance and percent); `settle` makes an opening sure; `odds`/`odds_explained` preview it, for shots too (`Reach::Flight`) | `Footwork` On, `Dozing` On, `Desperate` Actor, test `SureHits` Both |
| `Done<Strike>` | the bracket, after the Do pushed `Damage`; `Result` is `Struck { outcome, crit }` | `Style`: `RIPOSTE`, On: a perfect dodge of a strike whose means is melee (`MeansTable::melee`, from `Strike::how_in`, as the action got it: a shot's or throw's `Missile` strike gets none, nor does a means the content adds that is not a blow); builds the defender's own `Strike` back (`Action::of`) and reacts with it only if `style::principle` says that strike follows the style; its Consider refuses it beyond reach, and the reaction chain stops at `MAX_REACTIONS` |
| `Consider<Move>` | the bracket, at the actor | `Stumbles` (Actor): gives a fleer's step its chance to stumble; the Do rolls it |
| `Done<V>` for every bracketed verb, `Done<Any>` | the bracket | none in play (tests) |

## Hooks (`Routing.hooks`, filled in `game/src/assembly/route.rs`)

A hook is a plain `fn` pointer a lower crate calls where it cannot name the system above it: the call stays at the same point in the resolution, so no order changes. ADR 0046 wants a hook only for a call from the turn loop and a command or event for a reaction; the reaction hooks below are interim, each with the plan that replaces it. A crate over core reads them with `GameState::hooks()`.

- `following`, `thriving`, `invent`, `inspire`, `attuning`, `unmet`, `style_unmet` (`game-core/src/base/command/bracket.rs`): growth and equipping into style, phase, discovery and hint (`docs/plans/core-free.md` slice 4).
- `land`, `detonate`: an ended effect's `Telegraph` lands its technique, its `Blast` bursts, inside `ExpireEffect` (`docs/plans/base-lift.md` slice 9). Interim: `area-sweep` (`docs/briefs/area-sweep.md`) turns both into a `Done<ExpireEffect>` handler on the effect's own part pushing one area verb.

## Commands (`game/src/command.rs`)

- `Command` is a `Copy` enum. A verb's variant (`Move`, `Wait`, `PickUp`, `Drop`, `Equip`, `Unequip`, `Draw`,
  `Nock`, `Quiver`, `Study`, `Practice`, `Craft`, `Salvage`, `Close`, `Fall`, `Sink`, `Sprint`,
  `Descend`, `Ascend`, `WaitForPhase`, `FollowStyle`, `Recharge`, `UseUp`, `Dismiss`,
  `ExpireEffect`, `ModifyDuration`, `Attack`, `Strike` (`strike.rs`), `Throw`, `Fire`, `Land` (`ranged.rs`), `Damage` (`damage.rs`), `Die`, `ApplyEffect`, `SpendMana`, `Ride`,
  `BleedTick`, `Regenerate`, `Cast`, `Pay` (`spell.rs`), `Perform` (`technique.rs`)) holds the
  verb and its cause. `Attack`, the bump, is a verb that costs nothing (the `Move` that bumped
  paid) whose Do runs each blow as a nested `Strike` it causes. A timer's tick is
  a verb too: `BleedTick` acts as the effect (reach `Own`), `Regenerate` as its holder. So is
  `Wake`: it ends `Dozing`, a fact in the world, so a part can refuse it (the sleeper acts on
  itself, free).
  **Bookkeeping** is never bracketed. It is either a command with no actor (`UpdateFov`,
  `KeepLedger`, `AdvanceClock`) or a change to a creature's mind (`Notice`, `Break`, `Stand`,
  `Rally`, `Chased`, `Steady`, `SetRoute`, `FindItems`, `Reap`) or a change of floor
  (`EnterFloor`: `Descend`, `Start`, `Ascend`, `ClimbDown` and `Fall` push it, so the drain
  builds and populates the floor after their Done, ADR 0048). AI decides outside events, so no part
  answers those (ADR 0037). One whose actor is gone or `Dead` is skipped, and a creature's despawn
  waits for the drain's end (`GameState.reaping`, ADR 0040).
- `state.run(cmd)` pushes it and drains the queue. `apply_commands`, for each command:
  1. takes the next due timer, if there is one; otherwise takes from `commands`, else from `set_off`;
  2. at `MAX_COMMANDS_PER_STEP` (1000) logs an error, clears both queues and the turn, and stops;
  3. a verb: runs it through `bracket`;
  4. otherwise runs the bookkeeping applier (`apply_unbracketed`: free),
     which may push commands.

  A timer is a command too, so it runs to completion before the next due timer or ordinary
  command. Same-tick timers use their target's stable `SpawnSeq`, then timer kind; changing a
  duration never reorders an effect. Future timers never block the queues.

  Once both queues are empty it clears `state.turn`.
- Order is first in, first out: what an applier causes goes to the back of the queue, never runs
  inside it. "A causes B and C, B causes D" runs A, B, C, D. Appliers also push directly
  (`Strike`'s Do pushes `Damage`).
- `Damage`'s Do queues `Die` (caused by the `Damage`) before its Done fires, so a killing blow's on-hit
  effects fizzle on the dead (their `ApplyEffect` ends `Interrupted`), while `OnHit` still rolls
  and the combat stream's draws stay the same.

## The turn loop (`game/src/time.rs`)

```
take_turn → resolve::command(action)   names what the player lacks? → logged, no time passes
         → submit(player command)
   ├ reject_input? → refused, no time passes
   ├ run(command)                  everything it causes drains here
   ├ run(UpdateFov), run(KeepLedger)
   └ advance(): step() until PlayerReady | GameOver | Idle
        due timer   → run(timer.command())
        ready actor → act: ai::next_command → run(command)
        else        → run(AdvanceClock)
```

- Each ordinary `run` drains completely: after each command, due timers run in timestamp and
  stable entity order before the next ordinary command. A creature killed by your action, or by
  what it set off, never takes its turn. Scheduler `step` reports one timer at a time.

## Worked example: a parried goblin and a riposte

```
commands: [Attack{goblin→you}]
Attack → bracket: Do → blow → bracket(Strike{goblin→you}, caused by the Attack)
   Consider<Strike>  question at goblin, then you (Footwork…); settle: an opening is sure
   Do               resolve → outcome PerfectDodge; announce
   Done<Strike>     at goblin, then you: Style riposte reacts Strike{you→goblin}
commands: []   set_off: [Strike{you→goblin}]   (a Reaction of the goblin's strike)
Strike{you→goblin} → bracket: Consider (reach: adjacent, ok) → Do: Hit → push Damage
Damage → Consider<Damage> (Armor) → Do: Health -= dealt, dead? push Die
       → Done<Damage> at you (OnHit pushes ApplyEffect)
commands: [Die, ApplyEffect]
Die → despawned;  ApplyEffect → participant gone, Interrupted
```

## Worked cases: parts that live in tests only (`game/src/testkit.rs`)

ADR 0037's proof that a new part, means or verb is a contained change: each is built in `testkit.rs`
(its `tests` module, with the two verbs `Eat` and `Resist`), touching no resolver. The patterns they
show:

- **A means is data, a part scopes by it.** A psionic means is a `MeansTable::listing` entry with
  `rolls: false`; a weapon or spell names it in `Delivers`, so its strike lands on a perfect dodger
  with no odds drawn, and a `Helm` on `Consider<Damage>` (On) halves what it deals. A part that answers
  only spells reads `ctx.blueprints.means().hurt(&ctx.during.means)`, never a reach.
- **Any crit** is a `Done<Strike>` handler reading `Exit::Did(Struck { crit: true, .. })`; the chance
  is another part's, on `Consider<Strike>`.
- **A style's part** on `Done<Strike>` skips unless `ctx.during.follows` holds its skill: the part is
  held by an attached style, so it is called for every action, and the action says whether it counts.
- **A new verb** (`Eat`): a type, its `impl Verb` and a `Command` variant (test-only here). Its Do
  leaves the food in the world so `Done<Eat>` still reaches it (a despawned entity has no holders); a
  `Tainted` part on `Done<Eat>`, at the food (On), pushes `ApplyEffect` on the eater, caused by the
  meal; the poison's `BleedTick`s are actions of the effect with `Reach::Own`.
- **A shield** refuses `Consider<Strike>` (On) unless `ctx.turn.latest_exit::<Strike>` finds an earlier
  strike at the same target, with the same cause, that it refused (`Why.reason`): the check is pure.
  The spending is a Do: on a `Done<Strike>` refused with `Why.by == ctx.holder` (its own refusal,
  not another shield's), a `ModifyDuration` pushed there ends it after the strike already queued behind, so two strikes of one
  action meet the first refused, the second through.
- **A check** (`Resist`): a verb whose Do rolls (the Consider's `Ask` is the chance, a part on
  `Consider<Resist>` changes it) and whose `Result` is whether it passed. The **beguiling** part
  refuses `Consider<Strike>` (On) unless the strike's cause is a passed `Resist` of the same pair
  (`ctx.turn.exit::<Resist>(cause)`); on its own refusal's `Done<Strike>` it pushes the `Resist`, and on
  `Done<Resist>` (On) it pushes the strike again, caused by the check, or on a fail the charm effect and
  a strike at someone beside the attacker, picked on `ctx.rng`. The preview of the strike is refused,
  with the reason's words naming the check.
- **A hazard on a tile** (`Lava`): a step acts on `On::Tile`, whose `On` side is what stands there
  but the mover (a `Done<Move>` fires after the Do, so the mover is already there and is left
  out), in `SpawnSeq` order. A lava part on `Done<Move>` reacts with a `Strike` at the mover with
  `Reach::Place` (it skips the contact rule), from the hazard's own blow. The hazard is
  `ctx.holder`, so the part is a unit marker. The same reach hears casts, throws and shots at a
  tile, so an item lying there hears them too.

## Relations

- explains [[0002-command-queue]]
- relates_to [[0006-time-model]]
- relates_to [[0014-spells-and-disciplines]]
- relates_to [[0036-an-opening-is-sure-and-spent-by-an-action]]
- relates_to [[modularity]]
