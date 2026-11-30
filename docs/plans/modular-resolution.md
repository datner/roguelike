---
permalink: roguelike/plans/modular-resolution
title: modular-resolution
type: plan
status: done
open_slices: 0
---

# Plan: modular resolution — every action bracketed by Attempt, Do, Done

Summary: Every action anyone takes (a step, a pickup, a strike, damage, a cast) runs as Attempt (a question parts may refuse or rewrite), Do (the one mutation, no hooks) and Done (a notification with its exit), knows its actor, means, reach and cause, and handlers see blueprints and the clock, so a new means, damage type, hazard or item is data and a part, a new verb is one type, and a riposte never strikes beyond reach.
Read first: ADR 0037 (the decisions in short), `docs/modularity.md`, `docs/events.md`, ADR 0036, `game/CLAUDE.md` (command.rs, event.rs, combat.rs, ranged.rs/aim.rs, spell.rs, technique.rs, style.rs).

## Goal

The owner's aim is that most new parts and mechanics are a contained change (a part, a handler,
RON) that hooks into resolution. Today every new component needs the resolvers tweaked to fit it
(`docs/modularity.md`). Once this is built, these are contained, and slice 11 proves it:

- psionic attacks;
- a lava tile;
- food poisoning;
- spell crits;
- heal on any crit;
- a style's bleed on melee crits.

Nothing a player sees changes, except that a riposte no longer answers a shot from across the room.

## Decisions

**Words.**

- [decision] An **action** is what anything does (`Action`, `ActionId`). `PlayerAction` stays as the player's request for one. A **reaction** is an action with a cause.
- [decision] **Attempt**, **Do** and **Done** are the bracket's three parts. **Exit** is how a Done ended.
- [decision] A **means** is what an action is (melee, psionic…). A **reach** is how it finds what it acts on.
- [decision] A **verb** is a kind of action (`impl Verb`). **Bookkeeping** is a command with no actor.
- [decision] A **turn** keeps its glossary meaning; `GameState.turn` holds the actions one turn causes.
- [decision] All of these are in `docs/glossary.md`.

**The `Action`.**

- [decision] Fields:
  - `id: ActionId`, `verb: VerbId`, `actor: Entity`;
  - `on: On` (`Creature(e)`, `Tile(x, y)`, `Item(e)`, `Nothing`);
  - `means: Means`, a small set of `MeansId`;
  - `reach: Reach` (`Contact`, `Flight`, `Footprint`, `Place`, `Own`);
  - `skills: Vec<SkillId>`, and `follows: Vec<SkillId>` (the followed styles' skills, from
    `style::following`);
  - `with: Option<Entity>`, the weapon, technique, spell or missile;
  - `cause: Option<ActionId>`.
- [decision] Built by `Action::of(world, blueprints, verb, actor, on, how)`, pure, so appliers, handlers (building a riposte) and previews build it the same way.
- [decision] It replaces the skill lists that `skill::melee`, `skill::cast` and `blow_strike` hand around, where they are the same list.
- [decision] Its actor need not be a creature: an effect's tick acts as the effect, a hazard as itself.

**The bracket.**

`command::bracket<V: Verb>(state, v, cause)` is the one way an action runs. In order:

- [decision] Mint the action into `state.turn`.
- [decision] Fire `Attempt<V>` as a question (cloned RNG, `out` discarded) at the actor, then at `on`.
- [decision] If refused, if the action is more than `MAX_REACTIONS` (3) reactions deep from its root (`Refused`, reason `exhausted`), or if a participant is `Dead` or no longer exists (`Interrupted`), skip the Do.
- [decision] Otherwise charge energy, only if the actor is the root's actor (ADR 0037, Order and ownership), and run `V::act` (the Do).
- [decision] Record the exit in `state.turn`, then fire `Done<V>`, then `Done<Any>`, at the actor, then at `on`, with the exit: `Did(V::Result)`, `Refused(Why { by, reason })` or `Interrupted`.

- [decision] `Why.reason` is a `ReasonId`, a name from `data/reasons.ron` (as means are), so a new kind of refusal is data and the preview can word it.

- [decision] Each fire is a fold over handlers, as `fire` is today. Handlers register with a side, `registry.on(prio, Side::On, handler)` (`Actor`, `On` or `Both`), and the registry calls a handler only on its side.
- [why] Handlers register with a side: every Attempt and Done reaches both sides, so without this every handler would have to check which side it is on (ADR 0037, A handler names its side).

- [decision] `Done<Any>` carries no verb payload; it is for cross-verb parts such as "any action wakes a sleeper".

**Verb types.**

- [decision] `Attempt<V>` holds `{ action, verb: V::Ask, refused: Option<Why> }`. `V::Ask` is the verb's answer fields: `Strike` has odds, crit chance and crit percent; `Move` has the destination; `Damage` has the amount. A verb with nothing to ask uses `()`.
- [decision] `trait Verb` has:
  - `type Ask`;
  - `type Result: Copy` (a strike's `Outcome`, a check's pass or fail, the damage dealt; `()` if
    none);
  - `fn actor`;
  - `fn on`;
  - `fn participants`;
  - `fn cost` (replacing `cost::of`'s arm);
  - `fn ask(&self, state) -> Self::Ask`, the answer before any part;
  - `fn settle(&self, state, Self::Ask) -> Self::Ask`, the verb's rules after every part (the
    sure opening; by default it returns the answer as is);
  - `fn act(self, state, &Action, Asked<Self::Ask>) -> Self::Result`.
- [decision] `Asked<A>` is what the Attempt yields: the settled answer and its trace (holder, before and after, per handler that changed it; today's `fire_traced`). `action::preview` and the bracket both produce it the same way, and the Do reads parts' decisions only from it.
- [decision] `Command` becomes one variant per verb, each holding the verb's struct, plus the bookkeeping variants. `apply_commands` matches once, to call `bracket` or the bookkeeping fn.

**Pushing.**

- [decision] Every bracketed command is its own action with its own id; its `cause` is the action whose Do or handler pushed it.
- [decision] `ctx.out.push(cmd)` is a consequence: to `commands`, part of what is resolving.
- [decision] `ctx.out.react(cmd)` is a reaction: to `set_off`, after the action has resolved whole.
- [decision] Today's dispatch-or-set_off choice at the fire site goes away.
- [decision] `Turn::root(id)` follows causes to the first action. ADR 0036's "an opening is spent by an action" reads it.

**Split, never hook.**

A Do that has a step a part might want is split into actions:

- [decision] `Strike`'s Do rolls the outcome and the crit, pays the opening, then pushes `Damage`, then rides.
- [decision] `Damage`'s Do subtracts health and pushes `Die`.
- [decision] `Cast`'s Do pushes `Pay` (the discipline that claimed it in the Attempt), then a `Strike` per creature its footprint catches.
- [decision] `Fire` and `Throw` fly, then push a `Strike` at the creature hit and a `Land { missile, after }`. `Land`'s Do reads the strike's exit (`Did(outcome)`) from `state.turn` and lands or breaks the missile. The queue order (`Strike`, `Land`, then `Damage`) keeps today's draws: outcome, damage roll, break roll.

**Old events fold in.**

| Old event | Becomes |
|---|---|
| `AttackOdds` | `Attempt<Strike>` |
| `PerfectDodge`, `Deflected` | `Done<Strike>`, by outcome |
| `BeforeTakeDamage` | `Attempt<Damage>` |
| `Damaged`, `AfterHit` | `Done<Damage>` |
| `ModifyCast`, `CheckCast`, `CastRisk` | `Attempt<Cast>` |
| `PayCost` | the `Pay` verb |

- [decision] Each old handler moves to its new event with its priority. `OnHit` answers `Done<Damage>` at the actor side, only for a melee means and only when damage was dealt, so shots keep their untyped damage and armor that absorbs a blow still stops its poison (ADR 0037).

**`Ctx`.**

- [decision] Add `blueprints: &Blueprints`, `now: Tick`, `during: Option<&Action>` and `turn: &Turn` (each action's cause, exit and result so far; read-only).
- [decision] An Attempt's handlers never draw. A Done's may, on the combat stream.
- [decision] Remove event fields a handler can work out (`Mastery`, a carried `now`).
- [decision] The RNG stays the combat stream.
- [decision] No container (ADR 0037).

**Means and damage types as data.**

- [decision] `data/means.ron` lists each means with `rolls: bool`: whether a `Strike` of it rolls odds or always lands. It is loaded into `Blueprints` and named by blueprints (`means: ["Melee"]` on a weapon, a spell, a technique).
- [decision] `DamageType` becomes `DamageTypeId` from `data/damage.ron`, its names saved as names (as skills are), with `SAVE_VERSION` bumped.

**Reach, principles, draw order.**

- [decision] **Reach.** `Attempt<Strike>` is refused (no draw, no log) when `reach` is `Contact` and the target is beyond the weapon's reach (adjacent today).
- [decision] **Principles.** `style::principle` takes the `Action` and answers only for a style whose skill is in `follows`. `riposte` handles `Done<Strike>` (outcome `PerfectDodge`, at the defender, a melee means), builds its own `Strike` with `Action::of`, and reacts only if that follows the style.
- [decision] **Draw order.** Any slice may reorder combat draws when it makes the code simpler; the test suite is the guard, not the bench. A test that pinned a seeded draw is updated, with the reorder named in the commit. The bench runs once, in slice 12; numbers it moved get tuned later, as balance.
- [decision] **Docs move with the code.** Each slice updates `docs/events.md`, `game/CLAUDE.md` and the `add-command` skill for what it changed, so the knowledge base answers questions about the system as it stands after every commit, not only after slice 12.
- [decision] **Proof of containment** (slice 11): parts, means and one verb that live in `testkit` and test data only, each a worked case, with no edit to `command.rs`, `combat.rs`, `ranged.rs` or `spell.rs`.

## Slices

### 1. A wider `Ctx` — done (development)

- Add `blueprints: &Blueprints` and `now: Tick` to `event::Ctx`. Fill them at every place a `Ctx`
  is built (`command::dispatch`, `command::set_off`, the question helpers, `fire_traced`).
- Remove `Mastery` from the cast events and any carried `now`. Let the handlers that read them
  work it out from `ctx`. Why: ADR 0037; events stop carrying what a handler can compute.

Done when: all of these hold.
- no event carries `Mastery` or a `now` a handler could read from `ctx`;
- all tests pass, changed only where a draw reorder (named in the commit) moved a seeded one;
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 2. The bracket, with two verbs — done (design)

As built (later slices copy it): `bracket` is in `command.rs`, `attempt` and `preview` in
`action.rs`. A verb's variant is `Name(Name, Option<ActionId>)` with `From<Name> for Command`
and an arm in `Command::caused_by`. `Attempt<V>` holds `verb: V` and `ask: V::Ask`; a handler
refuses with `ev.refuse(reason)` (a `ReasonId`) and the bracket names `Why.by` from the trace, since
a handler doesn't know its holder. A dead or gone participant (`Interrupted`) and too deep a
reaction (`Refused`, `exhausted`, `by` the actor) are checked before the Attempt, so no part is
asked. `Verb::cost` returns `Option<i64>` (`None` for a consequence). A `Break` on the actor side
skips the `On` side. `Done<V>` fires at both sides, then `Done<Any>`. A sprinting step's stamina is
paid in `Move`'s Do; its cost reads `sprint::can_step`. Only `fixtures/data/reasons.ron` was added:
`scripts/fixtures.sh` would also have pulled in unrelated content changes.

- Add `game/src/action.rs` with `Action`, `ActionId`, `On`, `Reach`, `Turn`, `Exit`,
  `Why`, `Attempt<V>`, `Done<V>`, `Done<Any>`, `trait Verb` and `bracket` (Decisions, The
  bracket). `Means` is a stub of one id until slice 9.
- Add `data/reasons.ron` and its loader in `Blueprints`, with the reasons today's refusals give.
  Run `scripts/fixtures.sh`.
- Add `GameState.turn`. Clear it once both queues drain.
- Add `Side` to `EventRegistry::on`. Register today's handlers on the side their event reaches
  now: `Armor` on `On`, `OnHit` on `Actor`, and `asking`-based handlers on the side `asking` names
  (then drop `asking`).
- Give `Ctx` `during` and `turn`. Give `Ctx.out` `push`/`react` (Decisions, Pushing); keep today's
  plain push working as `push` until the last verb moves.
- Move `Wait` and `TryMove` onto `bracket` as the pattern. Bookkeeping stays as it is.
- Test:
  - a testkit part refusing `Attempt<Move>` stops the step and gets `Done<Move>` with `Refused`,
    whose `Why.by` is that part's holder;
  - a part on `Done<Move>` reads, through `ctx.turn`, the cause and exit of the action that
    pushed it, and `Turn::root` finds the first;
  - a part on `Done<Any>` sees both verbs;
  - a dead actor's queued move ends `Interrupted`, and so does one whose actor was despawned;
  - a move pushed by a testkit handler on another creature's turn costs its mover no energy, and
    a move the turn's own actor makes does;
  - a testkit part that reacts to every `Done<Move>` with another move stops at `MAX_REACTIONS`,
    the last refused `exhausted`;
  - what a Do pushes runs before what its Done's handlers push.
  - `turn` is empty after `state.run`;
  - a preview (Attempt alone) pushes nothing;
  - a testkit part rewriting `Attempt<Move>`'s destination moves the actor there, and
    `action::preview` yields the same `Asked` the Do got.

Done when: all of these hold.
- the tests above pass;
- all tests pass, changed only where a draw reorder (named in the commit) moved a seeded one;
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 3. Every plain verb bracketed — done (development)

As built: the plain verbs are structs in `game/src/verbs.rs` (the `plain!` macro writes their `impl Verb`), not in their appliers' modules; each Do calls the old applier whole. `Fall`, `Sink`, `Sprint`, `Recharge`, `UseUp`, `Dismiss`, `ExpireEffect`, `ModifyDuration` price `None`. `Move`'s `Ask` became `Step { to, stumble_bp }`: a `Stumbles` handler on `Attempt<Move>` (a fleer only) gives the chance, since an Attempt cannot draw, and the Do rolls it, so draws are unchanged. `cost::of` keeps `Throw`, `Fire`, `Cast`, `Perform`. No seeded test moved.

- Move every non-combat verb onto `bracket` in the pattern slice 2 set:
  - `PickUp`, `Drop`, `Equip`, `Unequip`;
  - `Draw`, `Nock`, `Quiver`;
  - `Study`, `Practice`, `Craft`, `Salvage`;
  - `Close`, `Fall`, `Sink`, `Sprint`, `Descend`, `Ascend`, `WaitForPhase`, `FollowStyle`;
  - `Recharge`, `UseUp`, `Dismiss`, `ExpireEffect`, `ModifyDuration`.
- Delete each verb's arm in `cost::of` and `participants` as it moves.
- Move `Stumbles`' read out of `command.rs` into a handler on `Attempt<Move>`. Why: it is the case
  that shows the move path is contained.
- If a verb's applier holds a step a part might want, leave it whole and list it under `Open`.
  Why: splitting is a design call (Decisions, Split, never hook).

Done when: all of these hold.
- only the verbs slices 4–8 move, and bookkeeping, still have arms in `cost::of`;
- all tests pass, changed only where a draw reorder (named in the commit) moved a seeded one;
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 4. Damage, effects and death bracketed — done (development)

As built: `Damage` is in its own module, `game/src/damage.rs` (its `Ask` is `Taken { amount, armor, types }`, its `Result` the damage dealt, `i32`); `Die`, `ApplyEffect`, `Ride`, `SpendMana`, `BleedTick`, `Regenerate` are `plain!` verbs in `verbs.rs`. The Damage's actor is whoever dealt it (the attacker, caster or effect; a fall's is its victim), its `on` the victim, and its participants only the victim, as before. `OnHit` reads the melee cause from `Done<Damage>.verb` (means are still a stub), and only for `Exit::Did(dealt)` with `dealt > 0`. `Damage`'s Do pushes `Die` with itself as its cause; pushes from other appliers (`fall`, `sink`, `blow`, `bleed_tick`, the techniques' `Ride`) still carry none. `combat::preview_damage` asks `action::preview`. `BeforeTakeDamage`, `Damaged` and `AfterHit` are gone. No seeded test moved. `Ctx.during` has no reader yet.

- Move `DealDamage` to the `Damage` verb, `ApplyEffect`, `Die`, `Ride`, `SpendMana` and the
  effects' ticks (`BleedTick`, `Regenerate`) onto `bracket`.
- Make an effect's tick act as the effect, with `Own` reach.
- Fold `BeforeTakeDamage` into `Attempt<Damage>`, and `Damaged` and `AfterHit` into
  `Done<Damage>` (Decisions, Old events fold in). Scope `OnHit` to a melee means.
- Keep `deal_damage`'s order: `Die` is pushed before `Done<Damage>` fires, so a killing blow's
  on-hit effects fizzle as today.

Done when: all of these hold.
- the `Armor` and `OnHit` tests pass on their new events;
- all tests pass, changed only where a draw reorder (named in the commit) moved a seeded one;
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 5. The melee strike — done (design)

As built: the verb is `strike::Strike { attacker, target, dice, via, damage_pct, xp_pct }` in `game/src/strike.rs`, and the old dice struct `combat::Strike` is renamed `combat::Dice` to free the name. Its `Ask` is `combat::Odds` (the old `AttackOdds` without attacker and defender, plus `crit_bp`, `crit_pct`); its `Result` is `Struck { outcome, crit }`, so a part on `Done<Strike>` can answer a crit. `combat::blow` (a bump's and a technique's blow, `via` the technique whose `uses` become `Action.skills`) calls `bracket` now and reads the exit from `state.turn`, because the shove and the riders need the outcome; `Attack` stays an unbracketed command, so a bump's strike is a root. The riposte answers `Done<Strike>` (a perfect dodge) and `react`s an `Attack`; `Attack` has no cause, so a riposte chain is still bounded only by the command cap until slice 6 reacts with a `Strike`. `command::set_off` is gone. Shots keep `resolve`/`announce` but their odds are an `Attempt<Strike>` preview (with `Reach::Contact`, which slice 6's reach rule must not refuse) and their perfect dodge no longer sets off a riposte. A strike at a dead or gone target ends `Interrupted`: one test gave its target more health. No seeded test moved.

- Add the `Strike` verb (Decisions, Split, never hook):
  - its `Ask` holds the odds, the crit chance and the crit percent;
  - `Attempt<Strike>` replaces `AttackOdds`, keeping `asking` as which side answers;
  - its Do runs `combat::resolve`, rolls a crit only when the chance is above zero, pays the
    opening, and pushes `Damage`.
- Make `Attack` the bump: weapon shapes, the shove, then a `Strike` per victim.
- Make `combat::blow` and `combat::odds` go through `Strike`'s Attempt and Do. Keep the opening's
  sure rule after every part has answered (ADR 0036).
- Fold `PerfectDodge` and `Deflected` into `Done<Strike>`. The deflected striker's `unbalance` is
  `Strike`'s Do.

Done when: all of these hold.
- `combat.rs` fires no `AttackOdds`, `PerfectDodge` or `Deflected`;
- all tests pass, changed only where a draw reorder (named in the commit) moved a seeded one;
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 6. Riposte within reach, principles by action — done (development)

As built: the reach refusal is `Verb::unreachable` (a new trait method, asked in `action::attempt` after `settle` when no part refused; reason `out_of_reach`, added to `data/reasons.ron` and to the default and loaded reasons, so the frozen fixtures need no edit). `Strike::unreachable` reads the weapon's reach from `Dice.weapon` (2 for `Strikes::Through`, else 1) and does not ask a technique's `via` strike (its footprint judges it) or a `Flight` one; `Strike` gained a `reach` field (default `Contact`) and `combat::odds_explained_by` previews a shot as `Flight`. `style::principle(world, style, action, does)` is per style and true only if the action follows it; the riposte builds its own `Strike` and `Action::of` (`Strike::how_in`, from the world alone) and reacts with `Command::Strike`, so `MAX_REACTIONS` bounds it (tested with two fencers). Two principles are no answer to an action and keep a creature-only `style::has_principle`: bow dancing's `Gather` (with every action) and a shot's `SteadyClose` (read before the shot is an action). The riposte does not yet check "a melee means" (means are slice 9); a shot's perfect dodge sets off no riposte because shots fire no `Done<Strike>` until slice 7. Tests that struck from beyond reach moved their target adjacent (`armored_dummy`, one effect test that a shove had pushed away).

- Add the reach refusal to `Attempt<Strike>` (Decisions, Reach, principles, draw order).
- Make `style::principle` take the `Action`. Move `riposte` to `Done<Strike>` as Decisions says,
  reacting through `ctx.out.react`.
- Remove `#[ignore]` from `a_riposte_never_strikes_beyond_reach` in `style.rs`.
- Add tests:
  - a perfect dodge of a real shot sets off no riposte (a sure dodge via a testkit
    `Attempt<Strike>` part);
  - a riposte with a buckler in the off hand (not fencing) does not strike.

Done when: all of these hold.
- the tests above pass;
- the existing riposte tests pass;
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 7. Shots and throws — done (development)

As built: `Fire`, `Throw` and `Land` are verbs in `ranged.rs`; `launch` (still called by a technique's unbracketed `Perform`, so its `Strike` and `Land` carry no cause until slice 8) flies and pushes `Strike::flown` (`Flight`, a new `launch: Option<Launch>` field so `Action.skills` are the missile's) then `Land { shooter, missile, at, target, break_bp }`. `Land` finds its strike with `Turn::latest_exit::<Strike>(its cause, shooter and target match)`, since the strike's id is not minted when both are pushed. An aimed hit's `unbalance` reads `Dice.aimed` in `Strike`'s Do, not the action's `with`. `Strike`'s Do gates by reach `Contact`: the deflected-striker unbalance, the light `fx::strike` of a non-hit, and a `Melee` rather than `Ranged` damage cause. The riposte answers only a `Contact` strike (a stand-in for a melee means, slice 9). The shot's perfect-dodge test now stands the archer adjacent and probes `Done<Strike>`. No seeded test moved.

- Move `Fire` and `Throw` onto `bracket`. Their Do flies (`ranged::flight`) and pushes a `Strike`
  with `Flight` reach at the creature hit.
- Add the `Land` verb (Decisions, Split, never hook). An aimed hit's `unbalance` goes in
  `Strike`'s Do, read from the action's `with` (a drawn launcher).
- Make `aim`'s shot odds an `Attempt<Strike>` preview.
- If the draws reorder, follow Decisions, Reach, principles, draw order.

Done when: all of these hold.
- `ranged.rs` calls neither `combat::resolve` nor `effect::pay`;
- all tests pass (a test that pinned a seeded draw is updated only where the reorder explains it);
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 8. Casts and techniques — done (design)

As built (split: the design agent built the code and its tests; its docs, check and commit are
finished at `development`): `Cast`'s Ask is `Casting` (range, power, damage, way, costs, `price`,
`fizzle_bp`); the discipline handlers, `Focus` and `Fizzle` answer `Attempt<Cast>` and refuse
with reasons (`no_way` added). A scroll's claim is in `Cast::ask`, since a carried scroll is on no
side of the bracket. `Pay`'s Do pushes the existing price verbs. The cast's strikes are
`Strike::caught` (`Footprint` reach; `Strike::rolls()` is false for it until slice 9's means) and
run **nested** (`strike::run`, a `bracket` call inside the Do), as a technique's blows do, so a
rider follows only a strike that landed and the draws keep their order; settled in the main
session: a Do may bracket a sub-action directly when it needs that action's exit before its own
next step, caused by the Do's action, and never calls `state.run` (ADR 0037, Order and
ownership). A rune's `Burst` is such a nested root. Spell refusals are worded from data ("It is
not ready."). Left for 8b: the bump `Attack` is still unbracketed; technique refusals are still
strings (a follow-up, not this plan).

- Move `Cast` onto `bracket`. `ModifyCast`, `CheckCast` and `CastRisk` fold into `Attempt<Cast>`;
  `PayCost` becomes the `Pay` verb pushed by `Cast`'s Do; each creature caught gets a `Strike`
  with `Footprint` reach on a non-rolling means.
- Move a rune's burst onto `bracket` the same way, as its own action with the caster as actor and
  no cause.
- Move `Perform` onto `bracket`. Its blows are `Strike`s, and `technique.rs`'s copies of odds,
  opening and damage go.
- Make `spell::inspect_cast`, and the technique and spell paths of `aim`, Attempt previews.
- Test that the echo gap in `docs/modularity.md` is gone in the form this plan allows: a testkit
  part reacting to `Done<Cast>` with a `Strike` pays nothing and stops when its target is dead.

Done when: all of these hold.
- `spell.rs` and `technique.rs` call neither `combat::resolve` nor `effect::pay`;
- all tests pass;
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 8b. The bump bracketed — done (development)

As built: `Attack` is a verb in `command.rs` (reach `Contact`, no cost: the `Move` that bumped paid, and a direct `Attack` never did), its Do the old `attack` with each blow `combat::blow` caused by it; `Command::Attack(Attack, Option<Cause>)`. A wind-up's `land` takes the cause from `ExpireEffect`'s Do (`expire_effect` now takes a `cause`; `ExpireEffect` has its own `impl Verb`, outside `plain!`, to read its action). The cast's `strike_caught` already passed `Consequence`. `Command::participants` and the dead check are gone: only bookkeeping is unbracketed. A rune's `Burst` stays a root.

- Make `Attack` (the bump) a verb through `bracket`, its Do today's `attack` (shapes, shove,
  sweep) and its blows `strike::run` caused by it. Why: slice 5 left it unbracketed, so a bump's
  strike is a root and no action may resolve outside the bracket.
- Give every nested `strike::run` and `bracket` call inside a Do its action as cause
  (`Consequence`): the cast's strikes, a wind-up's `land`; a rune's `Burst` stays a root.
- Delete `apply_unbracketed`'s dead-participant check if only bookkeeping is left there.

Done when: all of these hold.
- `apply_unbracketed` handles bookkeeping only;
- a test shows a bump's `Strike` is caused by its `Attack`, and a cast's by its `Cast`;
- all tests pass;
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 9. Means as data — done (development)

As built: `game/src/means.rs` (`MeansTable`, `MeansId`, `Means` a set, `HurtBy` `Blow`/`Shot`/`Spell`); a means has `name`, `rolls` and `hurt` (the damage cause its strikes leave). `Melee`, `Missile`, `Spell` must be the first three entries (ids fixed so `Strike::of`/`flown`/`caught` name theirs without the table); content with no `means.ron` has the three, so `fixtures/data` needed no file and `scripts/fixtures.sh` was not run. Blueprints name means with a new plain part `Delivers(Vec<String>)` (names, validated in `Blueprints::with_means`, `SAVE_VERSION` 86); the default is the kind of strike (`means::of`: first `Delivers` among the technique, launcher, weapon, else the default), so no existing blueprint changed. `Strike` has a `means` default field; `Strike::rolls()` is gone, the Do reads `rolls`/`melee`/`hurt` from `action.means`. The riposte reads the means from `ev.verb.how_in` (tests fabricate a `Done` with no minted action); `OnHit` reads the means of the action that caused the `Damage` through `ctx.turn` (the `Damage` verb knows no means; `DamageCause::grazed` gives the graze). `Footwork` answers only a means that rolls. Reach stays: `Reach::Contact` still gates the weapon-reach refusal.

- Add `data/means.ron` (`Melee`, `Missile`, `Spell` with today's rolling) and its loader in
  `Blueprints`.
- Let blueprints name means on weapons, missiles, spells and techniques; default each to today's
  delivery. Run `scripts/fixtures.sh` (the data's format changes).
- Scope `Footwork` and every other part that today assumes a delivery by its means.
- Test:
  - a means from data that does not roll always lands;
  - a part scoped to it answers only its actions.

Done when: all of these hold.
- no `match` on a delivery remains in `game`;
- the tests pass;
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 10. Damage types as data — done (development)

As built: `game/src/damage_type.rs` (`DamageTypeTable`, `DamageTypeId`, `DamageTypes` a `u16` set, `Armor` an array of 16; the seven of today must be the first seven, as the means file's three, so code names `BLUNT`/`FIRE`; `data/damage.ron` has `name`, `noun`, `abbr`, `trains`; with no file the seven stand in, so `fixtures/data` needed no file and `scripts/fixtures.sh` was not run). The plain components (`Weapon`, `Armor`, `Natural`, `Projectile`…) keep their types and still serialize as plain serde, in the same RON as before (`types: [Slashing]`, `Armor(slashing: 1)`): ids find their names through a thread-local table set by `damage_type::scoped` (`Blueprints::load`, `save::to_ron`/`from_ron`), not through six new `resolved` components. `SAVE_VERSION` 87. `skill::Core` lost `pierce`/`slash`/`blunt`: `SkillBook::of_damage` reads each type's `trains`. `PhaseView.leans`, `CharacterSheet.damage_types` and the new `armor_marks` carry words, not ids (`front` drew them from `DamageType`). The `HurtBy`/`DamageCause` variants were left as slice 9 had them.

- Replace `DamageType` with `DamageTypeId` from `data/damage.ron`, the seven of today. Armor
  resists by id; saves keep names; bump `SAVE_VERSION`; run `scripts/fixtures.sh`.
- Test that a damage type added only in test data is resisted by armor that names it.

Done when: all of these hold.
- `DamageType` is gone;
- the save round-trip tests pass;
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 11. Proof of containment — done (development)

Built: every case below is in `game/src/testkit.rs` (`tests`, with the verbs `Eat` and `Resist`;
their `Command` variants are `cfg(test)`). The lava case needed one hook, built in
`action::sides` (it takes the world, so `attempt` and `command::tell` pass it): an action on
`On::Tile` has as its `On` side every entity with a `Position` there but the actor, in `SpawnSeq`
order; tested in `action.rs` and by `lava_strikes_whoever_steps_onto_it`. No draw moved and no
other test changed. The charm of the beguiling case is the test blueprint `Bleeding` named in the part (no charm effect
exists in content). A shield ends through `ModifyDuration` (ScaleTotal 0), since `ExpireEffect`
no-ops before an effect's end.

Hook added in the main session (ADR 0037, A handler names its side): an action on `On::Tile` has
as its `On` side every entity with a `Position` on the tile but the actor, in `SpawnSeq` order.
Finishing the slice: build that in `action::sides` (an edit allowed outside testkit, with its two
callers), test it, then build and test the lava case.

Build each of these in `testkit.rs` and test data only, and test each:

- a psionic means that does not roll, a spell using it, and a helm part halving it on
  `Attempt<Damage>`;
- a lava part on `Done<Move>` reacting with a `Place`-reach `Strike`;
- an `Eat` verb (one type and `impl Verb`, an edit allowed outside testkit: its `Command`
  variant), and a `Tainted` part on `Done<Eat>` applying a poison whose ticks are `Own`-reach
  actions;
- a part answering `Attempt<Strike>` with crit chance for spell means only;
- a part on `Done<Strike>` applying an effect on any crit;
- a style-scoped part on `Done<Strike>` that skips unless `during.follows` holds its skill;
- a shield effect that stops one attack (ADR 0037, Consequences): two strikes in one action, the
  first refused and the second through, and the effect gone afterwards;
- a beguiling part and a `Resist` verb (a second allowed `Command` variant), as ADR 0037 describes:
  a passed check lets the strike through, a failed one charms the attacker and redirects the
  strike, and the preview names the check.

If any case needs an edit beyond those named, stop and report `blocked` with the edit. Why: that
edit is a missing hook, the main session's to add to ADR 0037.

Done when: all of these hold.
- the tests pass;
- the slice's diff touches only `testkit.rs`, test modules, test data and the `Command` variants
  of `Eat` and `Resist`;
- `docs/events.md` and `game/CLAUDE.md` describe the system as this slice left it;
- `scripts/check.sh --changed` is green;
- the slice is marked done and committed.

### 12. Docs and the whole check — done (mechanical)

- Read `docs/events.md`, `game/CLAUDE.md` (command.rs, event.rs) and the `add-command` skill
  against the code; fix what the slices left stale. "The three strike paths" is gone by now; if
  not, delete it.
- In `docs/modularity.md`, mark each cause and gap fixed, with its slice.
- Set ADR 0037's `status` to accepted, and its row in `docs/decisions/README.md`.
- Run `scripts/check.sh full`, then `cargo balance`; commit `bench/report.*` and list the moved
  numbers in the report (to tune later, not to fix here).

Done when: all of these hold.
- `scripts/check.sh full` is green;
- the slice is marked done and committed.

## Out of scope

- The generic reaction part (`Reacts`), `Echo` and `Heal` as content: the next plan, once the
  owner picks the reactions content needs.
- Any crit, psionic, hazard or food in content, and its numbers. Slice 11 builds them in tests
  only.
- A per-event RNG stream in `Ctx`.
- Evented AI. AI decides outside events, and what it decides is bracketed.
- An IoC container (ADR 0037, Consequences).
- Follow-up from slice 10: damage type ids find their names through a thread-local table
  (`damage_type::scoped`) instead of `resolved` components; move them to the `resolved` pattern so
  no serializer depends on hidden state. Planned in [[bracket-follow-ups]], which keeps the table
  and makes it loud instead (its Decisions).
- Follow-up from slice 8: technique refusals are strings; make them reasons, as casts' are.
  Planned in [[bracket-follow-ups]].
- Follow-up from slice 11: a handler is not told its holder, so the test lava part stores its own
  `Entity` and the shield finds its refusal through `Turn::latest_exit`; give `Ctx` the holder
  before a real hazard or shield lands in content. Planned in [[bracket-follow-ups]].

## Connections

Exempt: rebuilds how every action resolves, and builds no game system; no mechanism between
systems changes.

## Relations

- part_of [[Plans]]
- builds_on [[0037-every-action-is-bracketed]]
- builds_on [[modularity]]
- builds_on [[events]]
- builds_on [[0036-an-opening-is-sure-and-spent-by-an-action]]
- relates_to [[0002-command-queue]]
- relates_to [[0005-rng-streams]]
- relates_to [[0019-styles]]
