---
permalink: roguelike/decisions/0037-every-action-is-bracketed
title: 0037-every-action-is-bracketed
type: adr
status: accepted
---

# 0037 — Every action is bracketed: Attempt, Do, Done

Its Attempt is Consider since ADR 0038, which made the real Attempt draw; "the RNG a handler gets stays the combat stream" is superseded by ADR 0005's addendum (`Ctx.rngs`).

Date: 2026-11-27

Builds on [[0002-command-queue]] and gives [[0036-an-opening-is-sure-and-spent-by-an-action]] its
action id.

## Context

[[modularity]] measured what the owner felt: nearly every new part edits a resolver. Of about 50
mechanical parts, 13 act through a handler; the rest are switches that `combat`, `ranged`, `spell`
and `command` read directly. There are four causes:

- hook points exist only where someone once needed one;
- melee, shot and spell strike repeat the same stages three times;
- handlers see too little (`Ctx` has no blueprints and no clock);
- no event says whose action it is or what kind, so no handler can scope itself.

Walking, picking up and the rest fire no events at all, so `Stumbles` is read inside the move path
for the same reason `Graze` is read inside `combat`. A test in `style.rs`
(`a_riposte_never_strikes_beyond_reach`) confirmed what the last cause costs: a perfect dodge of a
shot sets off the same `PerfectDodge` as a melee one, and the Fencing riposte strikes the archer
across the room.

## Decision

- [decision] **An action** (`Action`, `ActionId`) is what anything does: a creature, an item, an effect, a hazard. It records:
  - its actor and its verb;
  - what it acts on: a creature, a tile or an item;
  - its **means**, which say what it is (below);
  - its reach;
  - the skills it uses and the styles it follows (`style::following`, computed once);
  - its weapon or `via` (the technique, spell or missile);
  - its `cause`, the action that set it off.

- [decision] A **reaction** is an action with a cause. "Action" no longer means the player's input: `PlayerAction` is the player's request for one.
- [decision] **Every action is a bracket.** `apply_commands` runs each one the same way: an Attempt, then its Do, then its Done.
- [decision] **Attempt** (in the action bracket) is a question (`Attempt<V>`) at the actor, then at what it acts on. Handlers may refuse it or rewrite it (its odds, its target, its amount). It never draws and never pushes. It **yields its answer to the Do**: the verb's `Ask` (odds, the armor-reduced amount, the discipline that claimed a cast, a rewritten destination), finished by the verb's own `settle` (rules applied after every part, such as ADR 0036's sure opening), and the trace of which part changed what (the reasons a why-line names). A preview is an Attempt and nothing more, so `aim`, `combat::odds` and `inspect_cast` show exactly what the Do will get.
- [decision] **Do** (in the action bracket) is the verb's applier, the one place that mutates. It fires no event and has no hooks. It reads what parts decided only from the `Ask` it was given, never by asking again. Its rolls are on its subsystem's stream, a fixed number of draws.
- [decision] **Done** (in the action bracket) is a notification (`Done<V>`, then `Done<Any>`) at the actor, then at what it acted on. It carries an `Exit`: `Did(result)`, `Refused(why)` or `Interrupted` (a participant died first). It always fires, as a bracket's release does, so a part can answer a refusal. Its handlers may draw (the combat stream, as `OnHit` does today); an Attempt's never do.
- [decision] **A Do reports a result.** Each verb has a `Result` its Do returns (a strike's outcome, a check passed or failed, the damage dealt), carried on `Did` and kept in the turn.
- [decision] **A refusal names who refused and why.** `Why { by: Entity, reason }`: `by` is the holder whose part refused, `reason` a name from content, and the preview can say it ("a shield stands in the way").
- [why] Refusals name their reason as data, so a new kind of refusal is data.
- [decision] **Handlers can read the turn.** `ctx.turn` is the turn so far, read-only: each action's cause, exit and result. It is how a part tells whether it has already answered this turn, or whether the action before it passed.
- [decision] **Many handlers, one answer.** An Attempt is a fold: each handler, in priority order and then holder order, gets the answer so far and returns it rewritten (`Continue`) or final (`Break`, a veto), as `fire`'s `try_fold` does today. A Done's handlers yield no value, only what they push.
- [decision] **A handler names its side.** Both the Attempt and the Done are fired at the actor's holders, then at the holders of what it acts on. A handler is registered for `Side::Actor`, `Side::On` or both, and the registry skips it on the other side. Armor answers `Attempt<Damage>` on the `On` side only, so a goblin's own mail never softens the blow it deals. An action on a tile (`On::Tile`) has as its `On` side every entity with a `Position` on that tile but the actor, in `SpawnSeq` order, so a hazard lying there (lava, a trap) hears a step onto it.
- [decision] **A loaded Do is split into actions.** When one action has steps a part might want to hook, each step is its own action pushed by the Do before it, never a special hook. A strike's Do rolls and pays the opening, then pushes `Damage`; `Damage`'s Do pushes `Die`. The old stage events fold in:
  - `AttackOdds`, and a crit chance, become the `Attempt<Strike>` answer;
  - `PerfectDodge` and `Deflected` become `Done<Strike>` with its outcome;
  - `BeforeTakeDamage` becomes `Attempt<Damage>`;
  - `Damaged` and `AfterHit` become `Done<Damage>`, heard at the target and at the actor (the
    striker). `AfterHit` is not `Done<Strike>`: an on-hit effect needs the damage dealt after armor
    (none when armor absorbs it all), and it must come after `Damage` has queued `Die`, so a
    killing blow's effects fizzle. `Done<Strike>` is for what answers a blow landing at all;
    `Attempt<Damage>` cannot push;
  - `ModifyCast`, `CheckCast` and `CastRisk` become `Attempt<Cast>`;
  - `PayCost` becomes a `Pay` action.
- [decision] **A verb** is a type with `impl Verb`: its participants, its energy cost, its actor and its Do. `Command` is a list of verbs, and `cost.rs`'s and `participants`'s matches go away. **Bookkeeping** is not bracketed, and there are two kinds of it:
  - a command with no actor (`UpdateFov`, `KeepLedger`, `AdvanceClock`);
  - a change to a creature's mind: what it knows or intends (`Notice`, `Break`, `Stand`,
    `Rally`, `Chased`, `Steady`, `SetRoute`, `FindItems`).

- [why] A change to a creature's mind is bookkeeping, not bracketed, because AI decides outside events (evented AI is out of scope), so nothing a part could answer changes there.
- [decision] What the AI then does is bracketed. `Wake` is not among them: it ends `Dozing`, a fact in the world, so it is a verb ([[bracket-follow-ups]]).
- [decision] **Pushing says what it is.** Every bracketed command is its own action with its own id, and its `cause` is the action that pushed it. A handler's `ctx.out.push` is a **consequence**: it goes to `commands` and runs as part of what is resolving. `ctx.out.react` is a **reaction**: it goes to `set_off` and runs once the action has resolved whole (a riposte). What a Do pushes is a consequence of the Do's own action, stamped so by the bracket. A rule that holds "once per action" (ADR 0036's opening, spent by an action) reads the **root**: the first action in the cause chain.
- [decision] **Order and ownership.** A Do's pushes and a Done's pushes meet in one queue; the rules below keep them from fighting.
- [decision] *A Do's consequences always come first.* The Do pushes before its Done fires, so whatever the Done's handlers push runs after them. `Done<V>` means the Do finished, not its consequences: `Done<Strike>` sees the target before `Damage` has run.
- [decision] *Decide late* (order and ownership). A handler whose choice depends on how the Do's consequences turn out (finish a creature brought below half) either answers the consequence's own Done (`Done<Damage>`), or pushes an action whose Attempt makes the choice against the world as it is when it runs. It never decides from stale reads in the cause's Done.
- [decision] *To stop or change a consequence, answer its Attempt; never race it.* A death ward refuses `Attempt<Die>`, because a heal pushed from `Done<Damage>` would queue behind the `Die` that `Damage`'s Do already pushed. A missile that sticks in its target rewrites `Attempt<Land>`, because a second action moving it would leave two parts each deciding where it ends.
- [decision] *One owner per fact.* Where something ends up, whether it lives and what it costs are each decided by one verb's Do; other parts change that through its Attempt.
- [decision] *A Do may nest an action it must see end.* When a Do's next step depends on a sub-action's exit (a rider follows only a blow that landed), it brackets that action directly, caused by its own, instead of pushing it. The sub-action still has its own Attempt and Done; the Do never calls `state.run`, which would clear the turn mid-action.
- [decision] *Gone is interrupted.* An action whose participant is `Dead` or no longer exists ends `Interrupted` and its Do never runs, so two parts spending the same thing (two shields' ends, a twice-expired effect) cannot do it twice.
- [decision] *Only the turn's own actor pays.* An action costs energy only when its actor is the actor of its root. A step back taken on someone else's turn costs the stepper nothing, as a riposte costs nothing today.
- [decision] *Reactions are bounded.* A reaction more than `MAX_REACTIONS` deep from its root (3) ends `Refused` (reason `exhausted`). Only reaction links count: a riposte's own `Damage` and `Die` are its consequences, and counting them would refuse a counter-riposte one link early. Without a bound, two fencers who never miss a perfect dodge riposte each other until `MAX_COMMANDS_PER_STEP` clears both queues. A riposte may itself be riposted (the owner's call): the cap is the only bound.
- [decision] *The actor's side hears first.* A Done fires at the actor, then at what it acted on, so in a mutual reaction the actor's is queued first. That is deterministic, and accepted.
- [decision] **One turn's actions** live in `GameState.turn`, cleared when both queues drain and never saved. Commands carry only an `ActionId`, so `Command` stays `Copy`. A cause that outlives the turn (who poisoned you) is stored as data on what lasts (the effect), never as an id.
- [decision] **Handlers see the action.** `event::Ctx` gains `blueprints`, `now`, `during: Option<&Action>` and `turn: &Turn`. Events stop carrying what a handler can work out (`Mastery`, `now`). `Ctx` is the one environment a handler gets: fixed, typed and grown only by an ADR. There is no service locator or container (owner's question; see Consequences).
- [decision] **What it is, is data; how it reaches, is code.** A **means** (melee, missile, spell, psionic, environmental, poison) is a name in content and an id at runtime, as skills are. Each means says whether it rolls odds or always lands. Parts scope by means: `Footwork` answers melee and missile only. `DamageType` moves to data the same way. **Reach** is code, a small closed set: contact, flight, footprint, place (a tile's occupant or enterer) and self.
- [decision] **A melee strike needs reach.** `Attempt<Strike>` is refused beyond the reach of the action's weapon, whoever asked for it. Reactions are actions, so the rule binds them.
- [decision] **Style principles follow the action.** A principle answers only an action whose `follows` holds its style. A riposte is a reaction built like any action, and it strikes only if that action follows the style.
- [decision] **Determinism** (ADR 0005). An Attempt never draws. Each Do draws a fixed number of times, and adds a roll only when a chance is above zero. Reordering draws to simplify the code is allowed; the numbers the bench then moves are tuned as balance.

## Consequences

The cost of each kind of new thing:

| New thing | What it takes |
|---|---|
| A means, a damage type, a hazard, an item or a principle | data and at most a part with a handler on an Attempt or a Done |
| A verb | a type and its `impl Verb` (the `add-command` recipe); its bracket comes free |
| A reach | resolver code; rare |

- **Worked cases:**
  - a psionic attack is a means in RON;
  - lava is a part on `Done<Move>` that reacts with a place-reach `Strike`;
  - food poisoning is `Done<Eat>` on a `Tainted` food applying an effect whose ticks are self-reach
    actions;
  - spell crits answer `Attempt<Strike>` scoped to spell;
  - heal on any crit, and a style's bleed on melee crits, handle `Done<Strike>`.
  - **a shield that stops one attack** is an effect whose part refuses `Attempt<Strike>` on the
    `On` side, unless `ctx.turn` shows it has already refused one. Its `Done<Strike>` handler, on
    its own refusal, pushes the effect's end: the check is pure, the spending is a Do. A shield
    that absorbs one hit's damage instead answers `Attempt<Damage>` (before armor, the amount to
    nothing, `Break`); which is content's choice.
  - **a beguiling succubus** has a part that refuses `Attempt<Strike>` on the `On` side unless
    the strike's cause is a `Resist` against her that passed (read from `ctx.turn`). On
    `Done<Strike>` refused by her, it pushes `Resist { who: the attacker, against: her }`: a
    check whose Do rolls. On `Done<Resist>`, passed, she pushes the strike again, with the resist
    as its cause, so her Attempt lets it through; failed, she pushes the charm effect and a strike
    at someone else beside the attacker, or the attacker itself, chosen on the combat stream.
    The preview says she will test you before the blow. A check (`Resist`) is the one new verb.
- **No IoC container.** The event registry already inverts control: resolvers call parts they don't
  know. `Ctx` is a typed reader environment, and the bracket and `turn` are the scope. A runtime
  type-map container would trade compile-time borrows and visible RNG use for lookups that fail at
  runtime.
- **AI** decides outside events. Every action it decides runs through the bracket like the
  player's.
- **What waits for its own plan:** the generic reaction part (`Reacts`), `Echo`, `Heal`, and any
  crit in content.
- **RNG.** The RNG a handler gets stays the combat stream. Attempt never draws, so only Done
  handlers could need another stream.

## Relations
- part_of [[Decisions]]
- builds_on [[0002-command-queue]]
- builds_on [[0036-an-opening-is-sure-and-spent-by-an-action]]
- relates_to [[0005-rng-streams]]
- relates_to [[0019-styles]]
- relates_to [[modularity]]
- relates_to [[events]]
- relates_to [[modular-resolution]]
