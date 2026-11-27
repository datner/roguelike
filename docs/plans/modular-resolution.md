---
permalink: roguelike/plans/modular-resolution
title: modular-resolution
type: note
status: open
open_slices: 9
---

# Plan: modular resolution — one strike pipeline, scoped by its use

Summary: Melee, shots and spells resolve through one `resolve::strike` with a fixed event at every stage, every event knows the use it belongs to, and handlers see blueprints and the clock, so a new part that acts during a strike is a handler and RON, not a resolver edit; a riposte never strikes beyond reach.
Read first: ADR 0037 (the decisions in short), `docs/modularity.md`, `docs/events.md`, ADR 0036, `game/CLAUDE.md` (event.rs, combat.rs, ranged.rs/aim.rs, spell.rs, technique.rs, style.rs).

## Goal

The owner's aim: most new parts and mechanics are a contained change (a part, a handler, RON) that
hooks into resolution. Today every new component needs the resolvers tweaked to fit it
(`docs/modularity.md`, The measurement). Once this is built, the four worked cases in
`docs/modularity.md` each take a part, a handler and at most one new command, and no edit to
`resolve.rs`, `combat.rs`, `ranged.rs` or `spell.rs`. Nothing a player sees changes, except that a
riposte no longer answers a shot from across the room.

## Decisions

- **Options taken.** 1 (one pipeline), 2 (a use on every event) and 3 (a wider `Ctx`, without a
  per-event RNG) from `docs/modularity.md`; 4 (a generic reaction part) is the next plan, since it
  needs these and its content is the owner's to choose. ADR 0037 records them.
- **Words.** A **use** (`Use`, `UseId`) is ADR 0036's "action": the glossary keeps "action" for
  the player's input. A **delivery** is how a strike reaches its target; a **stage** one fixed step
  of `resolve::strike`; a **reaction** a use set off by another. **Question** and **notification**
  are the two kinds of event, as `docs/events.md` uses them.
- **The `Use`.** Fields: `id: UseId`, `actor`, `delivery: Delivery` (`Melee`, `Missile`,
  `Spell`), `via: Option<Entity>` (technique, spell or missile), `skills: Vec<SkillId>`,
  `follows: Vec<SkillId>` (the followed styles' skills, from `style::following`), `weapon:
  Option<Entity>`, `cause: Option<UseId>`. Built by `Use::of(world, blueprints, actor, how)`, pure;
  `How` is `Bump`, `Technique(e)`, `Shot`, `Throw(item)`, `Cast(spell)`. It replaces the skill lists
  that `skill::melee`, `skill::cast` and `blow_strike` hand around today, where they are the same
  thing.
- **Where uses live.** `GameState.uses: Uses`, a `BTreeMap<UseId, Use>` plus a counter, cleared
  when `apply_commands` has drained `commands` and `set_off`. Not saved; `UseId` is never stored in
  a component. Commands that carry on a use take `use_id: Option<UseId>`: `DealDamage`, `Ride`,
  `ApplyEffect`, `Attack`. `None` is a command outside any use (a bleed tick).
- **Minted where a use starts:** the appliers of `Attack` (a bump, or a reaction), `Fire`,
  `Throw`, `Cast`, `Perform`, and a rune's burst (its own use, the caster as actor, no cause). A
  reaction's `Attack` carries the cause's id and the applier mints a new use with `cause` set.
- **`Ctx`.** Add `blueprints: &Blueprints`, `now: Tick`, `during: Option<&Use>`. `fire`,
  `dispatch`, `set_off` and the question helpers take the use (`Option<&Use>`) and build `Ctx`
  with it. Remove event fields a handler can now work out (`Mastery` on the cast events, a carried
  `now`). The RNG stays the combat stream (ADR 0037).
- **The stages** are ADR 0037's table, in that order. `resolve::strike(state, &use_, target,
  roll: Roll) -> Outcome`, `Roll::Odds(strike)` or `Roll::Given(outcome)` (a spell: it always
  strikes what it catches). `resolve::preview(state, &use_, target, strike) -> (Odds, Reasons)` is
  the question stages, for `aim`, `combat::odds` and `spell::inspect_cast`.
- **What stays in a delivery.** Melee: the weapon, reach, `Strikes` victims, the shove, a deflected
  striker unbalanced. Missile: flight, landing or breaking, the aimed hit's `unbalance`. Spell:
  footprint, fizzle, cover, `SpellRiders`. A delivery calls `resolve::strike` once per creature it
  strikes; it never fires a stage's event itself.
- **Draw order.** Slice 3 keeps melee's draws as they are. Slices 4 and 5 may reorder a path's
  combat draws to fit the shared order; if they do, run `cargo balance`, commit the report, and
  name the moved numbers in the report to the main session (noise, not balance).
- **`Struck`** replaces `PerfectDodge` and `Deflected`: `Struck { outcome, crit, side }`,
  `set_off` at the defender (`side: Defender`), then at the attacker. Riposte handles it on
  `Outcome::PerfectDodge` at the defender.
- **Crit.** `CritOdds { chance_bp: 0, damage_pct: 0 }`, asked at the attacker then the defender;
  rolled on the combat stream only when `chance_bp > 0`; a crit adds `damage_pct` to the damage.
  No content answers it in this plan, so no number is set here.
- **`AfterHit`** fires for every delivery from `deal_damage`; `OnHit` returns at once unless
  `during` is a melee use, so shots stay untyped (`game/CLAUDE.md`, ranged.rs).
- **Reach.** The melee delivery refuses (no strike, no draw, no log) a target farther than the
  weapon's reach (adjacent today). Why: it is the invariant every caller of `Attack` assumed.
- **Principles follow the use.** `style::principle` takes the `Use` and answers only for a style
  whose skill is in `use_.follows`. The riposte builds the defender's bump with `Use::of` and
  strikes only if that use follows the style.
- **Proof of containment** (slice 7): parts that live in `testkit` only, registered by its
  `register`, each exercising one worked case through all three deliveries with no edit outside
  `testkit.rs` and the test module.

## Slices

### 1. A wider `Ctx` — open (development)

- Add `blueprints: &Blueprints` and `now: Tick` to `event::Ctx`; fill them at every place a
  `Ctx` is built (`command::dispatch`, `command::set_off`, the question helpers, `fire_traced`).
- Remove `Mastery` from the cast events and any carried `now`; let the handlers that read them
  work it out from `ctx`. Why: ADR 0037, events stop carrying what a handler can compute.
- Drop the `dead_code` expectation on `Ctx.map` only if a handler now reads it; otherwise leave it.

Done when: no event carries `Mastery` or a `now` a handler could read from `ctx`, all tests pass
unchanged, `cargo balance --check` reports no moved number, `scripts/check.sh --changed` is green,
the slice is marked done and committed.

### 2. The use — open (design)

- Add `game/src/resolve.rs` with `Use`, `UseId`, `Delivery`, `How`, `Uses` and `Use::of`
  (Decisions, The `Use`). Register the module in `lib.rs`; nothing is re-exported.
- Add `GameState.uses`; clear it in `apply_commands` once both queues are empty.
- Mint a use in the appliers Decisions lists; pass it to every `fire`/`dispatch`/`set_off` those
  paths make, so `ctx.during` is set; add `use_id: Option<UseId>` to `DealDamage`, `Ride`,
  `ApplyEffect` and `Attack` and pass it on, so `deal_damage` and the riders look it up.
- Replace the skill lists handed between `skill::melee`/`skill::cast`/`blow_strike` and training
  with `use_.skills` where they are the same list. Why: one place decides what a use uses.
- Test: `Use::of` for each `How`; every event a bump, a shot and a cast fire sees `during` with
  the right delivery (a testkit handler that records it); the table is empty after `state.run`;
  a bleed tick's `DealDamage` has none.

Done when: the tests above pass, all existing tests pass unchanged, `cargo balance --check`
reports no moved number, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 3. Riposte within reach, principles by use — open (development)

- In `command::attack`, refuse a target beyond the wielded weapon's reach before any draw
  (Decisions, Reach).
- Make `style::principle` take the `Use` (Decisions, Principles follow the use); in
  `style::riposte`, build the defender's bump with `Use::of` and push the `Attack` (with the
  cause's `UseId`) only when the riposte follows the style and `ctx.during` is a melee use.
- Remove `#[ignore]` from `a_riposte_never_strikes_beyond_reach` in `style.rs`; add a test that a
  perfect dodge of a real shot (a sure dodge via a testkit `AttackOdds` part) sets off no riposte,
  and one that a riposte with a buckler in the off hand (not fencing) does not strike.

Done when: the tests above pass, the existing riposte tests pass, `scripts/check.sh --changed` is
green, the slice is marked done and committed.

### 4. The pipeline, melee first — open (design)

- Add `resolve::strike` and `resolve::preview` (Decisions, The stages), with the stages that exist
  today: odds, roll, the outcome's notifications (still `PerfectDodge`/`Deflected` here), opening,
  damage, after (ledger, `sleep::harmed`, `skill::after_blow`).
- Make `combat::blow` the melee delivery: weapon, `blow_strike`, then `resolve::strike`; the
  deflected striker's `unbalance` stays in the delivery. Make `combat::odds` call
  `resolve::preview`.
- Keep melee's combat draws in today's order. Why: this slice is a move, and the bench proves it.
- If `technique`'s blow already goes through `combat::blow`, leave it; slice 6 moves its own copy.

Done when: `combat::blow` fires no stage event itself, all tests pass unchanged, `cargo balance
--check` reports no moved number, `scripts/check.sh --changed` is green, the slice is marked done
and committed.

### 5. Shots and spells on the pipeline — open (development)

- Make `ranged::launch` a missile delivery: flight, then `resolve::strike` with
  `Roll::Odds(ready.strike)`, then landing or breaking from the outcome.
- Make the strike half of `spell::cast` (and a rune's burst) a spell delivery: per creature caught,
  `resolve::strike` with `Roll::Given(Outcome::Hit)`, then `Ride` per `SpellRiders`.
- Make `spell::inspect_cast`'s strike numbers and `aim`'s shot odds come from `resolve::preview`.
- If a path's draws reorder, follow Decisions, Draw order.

Done when: `ranged.rs` and `spell.rs` fire no stage event and call `effect::pay` nowhere, all
tests pass (a test that pinned a seeded draw is updated only where the reorder explains it),
`scripts/check.sh --changed` is green, the slice is marked done and committed.

### 6. Techniques, aim and the new stages — open (development)

- Move the copies of odds, opening and damage in `technique.rs` and `aim.rs` onto
  `resolve::strike`/`resolve::preview`.
- Add `Struck` and replace `PerfectDodge`/`Deflected` with it (Decisions, `Struck`); move the
  riposte's handler onto it.
- Add the crit stage (Decisions, Crit), with its `prio` constants and no handler in play.
- Fire `AfterHit` for every delivery; scope `OnHit` to melee uses (Decisions, `AfterHit`).
- Test: the crit stage draws nothing at chance zero (a seeded bump with a testkit part answering
  `CritOdds` at zero leaves the combat stream where the same bump without it does).

Done when: `rg "fn odds_explained|effect::pay\(" game/src` finds them only in `resolve.rs` and
`effect.rs`, the test above passes, `cargo balance --check` reports no moved number beyond those
slice 5 named, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 7. Proof of containment — open (development)

- In `testkit.rs` only, add parts and handlers for the worked cases in `docs/modularity.md`: a
  part answering `CritOdds` for spell uses; a part on `Struck` that applies an effect on any crit;
  a style-scoped part on `Struck` that skips unless `during.follows` holds its skill.
- Test each through a bump, a shot and a cast (sure crits via the first part, `sure_hits`).
- If any case cannot be built without an edit outside `testkit.rs` and the tests, stop and report
  it as `blocked` with the edit it needs. Why: that edit is a missing stage, the main session's to
  add to ADR 0037.

Done when: the tests pass, `git diff --stat` for the slice touches only `testkit.rs` and test
modules, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 8. The docs — open (mechanical)

- Rewrite `docs/events.md`'s "The three strike paths" as the pipeline's stages and deliveries,
  "Handlers in play" with `Struck`/`CritOdds`, the `Ctx` paragraph with `blueprints`, `now`,
  `during`, and the worked riposte example with the use.
- In `docs/modularity.md`, mark each cause and gap fixed by this plan, with its slice; leave the
  echo and the generic reaction part open.
- Set ADR 0037's `status` to accepted and its row in `docs/decisions/README.md` to Accepted.
- Update `game/CLAUDE.md`: a `resolve.rs` rule (the only strike resolver; deliveries never fire a
  stage event), and `event.rs`'s `Ctx` list.

Done when: `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 9. The whole check — open (mechanical)

- Run `scripts/check.sh full`; fix only what fails because of this plan.
- Run `cargo balance --check`; if numbers moved, commit `bench/report.*` and list them.

Done when: `scripts/check.sh full` is green, the slice is marked done and committed.

## Out of scope

- The generic reaction part (`Reacts`, option 4), `Command::Echo` and `Command::Heal`: the next
  plan, once the owner picks the reactions content needs.
- Any crit in content, and its numbers.
- A per-event RNG stream in `Ctx`.
- Evented AI (`ai.rs` stays outside).
- Openings counted per (use, creature): reading at the hit stays as ADR 0036 has it until an
  action hits one creature twice.

## Connections

Exempt: rebuilds how combat, spells and techniques resolve, and builds no game system; no
mechanism between systems changes.

## Relations

- part_of [[Plans]]
- builds_on [[0037-one-strike-pipeline-scoped-by-its-use]]
- builds_on [[modularity]]
- builds_on [[events]]
- builds_on [[0036-an-opening-is-sure-and-spent-by-an-action]]
- relates_to [[0002-command-queue]]
- relates_to [[0005-rng-streams]]
- relates_to [[0019-styles]]
