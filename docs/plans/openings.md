---
permalink: roguelike/plans/openings
title: openings
type: note
status: done
open_slices: 0
---

# Plan: openings — an opening is seen when it is made and pays the next attack

Summary: An attack into an opening always lands and does more, whether a bump, a shot or a spell, and the first one spends it; a trip only makes one and does not miss, making an opening breaks a wind-up and a wind-up is itself an opening; the arcane lance makes openings; and the moment is seen (a shake, streaks at the edges, a cue, a `!` over the creature for as long as it is open).
Read first: ADR 0029, `docs/plans/turn-feel.md` (Decisions), `docs/look.md` (Rules of the look, Motion, built), `game/CLAUDE.md` (combat.rs, technique.rs, fx.rs, spell.rs), `gui/CLAUDE.md`.

## Goal

The owner, playing: a trip reads as a wasted turn. It does no damage that shows, the foe hits back, the
fight goes on. Off balance only adds hit chance nobody sees, and the attacks that spend it are
techniques no origin starts with. Openings should mean something every time, and be seen.

Not the goal: making the trip the best move. `trip → bump` on repeat must not be the line every origin
drifts into. The trip is the universal way to make an opening **when you need one** (a foe that dodges,
a blow that must land now, a wind-up to break); making openings cheaply and spending them hard is what
builds do (the pit fighter's headbutt and shoves; techniques, knives, later styles).

## Decisions

- [decision] **Sure.** An attack at a creature that is open always hits fully: no miss, graze, dodge or deflect. `OffBalance`'s `AttackOdds` handler sets `hit_bp` to `CERTAIN` for the defender (the rest of the odds are asked only after a miss). Shots already go through `combat::odds_explained`, so they get it too.
- [decision] **Open** is `effect::is_open(world, who, now)`: an active `OffBalance` effect, or winding up (`technique::winding_up`). Everything that asks whether a creature is open asks this.
- [decision] **Every attack spends.** A melee blow, a shot or a spell's damage that hits an open creature deals more and spends it. How much: the attack's own `Spends` if it has one, else the opening's `OffBalance(bonus_pct)`, the larger of the two. `OffBalance(hit_bp)` becomes `OffBalance(bonus_pct)`; content sets 25. Techniques and knives keep `Spends(100)`.
- [decision] **An opening is spent by an action, not by a hit.** The first time an action hits a creature, it reads whether that creature is open and holds the answer for the rest of the action; the opening ends there (ADR 0029: before any rider). Every spending part of that action on that creature takes the same branch: a dagger and its burst both pay into an opening, or neither does. Each creature an area or arc catches is read on its own.
- [why] An opening is spent by an action, not by a hit: two parts of one action never race for one opening, so there is no order for the player to predict.
- [decision] **Echoes are the same action.** A crit that recasts, any repeat an action makes of itself, takes the branch its action took: a spend-or-backfire spell that spent echoes its payoff, one that found no opening echoes its backfire. Echoes don't exist yet; this holds for when they do.
- [why] Echoes are the same action: luck amplifies a decision, never reverses one; the player chose by the `!`, and a lucky roll must not punish it.
- [decision] **No action has an identity yet, and this plan does not add one.** Commands are a flat queue: an echo a handler pushes today would be a fresh `Cast`, read the world anew and find the opening spent. Today every action hits a creature at most once and nothing echoes, so reading openness at the hit *is* deciding once per action. The mechanism, for the first echo or the first action that hits one creature twice (ADR 0036 records it): an action id minted when an actor's action is submitted, carried on every command it pushes and every event it fires; a handler that pushes commands either inherits the id (an echo: the same action) or mints one (a riposte, a trap, a delay: set off); the answers held as (action id, creature) → open on `GameState`, never saved, cleared when the queue drains.
- [decision] **What an action sets off is not the action.** Traps it springs, ripostes, delayed effects resolve after its last entry and find the opening spent, unless something reopened it. Between actions, order is time, which the player sees (a telegraph, a delayed effect's tick, a step onto a trap), and the `!` says whether an opening is still there.
- [decision] **Chains run across actions.** A spender with an `OffBalance` rider reopens its target for the next action. Inside one action, a part may also key on a state an earlier part left (frozen, low health). No state but `OffBalance` and a wind-up is an opening; a status that should open a creature applies `OffBalance`. Openings never stack or bank; re-applying renews.
- [decision] **The preview names what pays.** Aim says "into an opening: <parts>, +N%" or "no opening", from the same code the action runs (ADR 0013).
- [decision] **A wind-up is an opening that is not spent.** Hitting a winding creature is sure and pays the bonus, and the wind-up goes on: you strike it and take its blow, or you break it, or you step out.
- [decision] **Making an opening breaks a wind-up; plain damage does not.** `technique::stagger` is called from `apply_effect` when a blueprint that makes an opening (`Blueprint` "makes a creature an opening", `blueprint.rs`) lands on a winding creature, and from the shove's applier when a winding creature is moved; no longer from `DealDamage`. So trip, headbutt, a shove, a turned-aside blow, an aimed shot and the lance all break one, and the broken creature is left open.
- [decision] **The trip only makes an opening.** `Blow(damage_pct: -100)`, and enough `Blow.accuracy` that a starting origin's trip at a goblin shows at least 90% to hit in its aim preview. A creature that dodges trips is a later part, not chance.
- [decision] **An opening is short.** `OffBalance`'s `Duration` 300 → 200: it says "now", and still outlasts the maker's next turn at any speed in play.
- [decision] **The arcane lance makes openings.** A new spell part `SpellRiders(Vec<Rider>)` (one concern per part: `SpellDamage` stays damage), applied to each creature the spell damaged, after its damage and its spend. `ArcaneLance` gets `[Effect("OffBalance")]`: a shock that runs through a line leaves it reeling. The mage's other two spells spend only.
- [decision] **It is seen when made.** `game` pushes `Fx::Opened { who, at }` from `apply_effect` whenever an opening is made or renewed on a creature in view (`fx::at`). `gui` plays it: a short shake of the map (shorter and lighter than the player's hurt), streaks along the window's four edges that fade inside half a second, a `!` that rises from the creature's tile, and one sound cue `opening`. No zoom: it rescales the grid against "people are small, the dark is large"; the owner may ask for it once the rest is felt.
- [decision] **It is seen while it lasts.** `light::Creature` gets `open: bool` (an `OffBalance`, not a wind-up: the telegraph already shows that). `gui` draws a `!` hovering above the creature's glyph, bobbing on the frame clock, in the intent ochre laid on after the grade (look rule 8: the game speaking). It hangs over the player too. Gone the frame the opening is spent or runs out. F3 and `--still` keep the `!` (it is information) and drop the bob, shake and streaks. Look rule 10 bans `!` in the page's words, not this mark; the owner asked for it.
- [decision] **It is seen when spent.** A melee blow that spends already weighs `Heavy` (`fx::weigh`, the held frame). No new effect.
- [decision] **Words.** `lore::inspect` says "off balance" for an open creature (and the wind-up's own line stays). The odds' reason reads "an opening: sure, +N%". The log line on making one stays "starts reeling"; on breaking a wind-up, "staggers".
- [decision] **The bench's question** is whether the trip is the drift: each origin's build gets a twin that never trips (its policy without `Perform("Trip")`). Against dolls, the always-trip build should not beat its twin's damage per turn by more than about 10%; if it does, `bonus_pct` comes down before the plan closes. Whether a trip pays when it is needed is a scripted test in `game` (a brute's wind-up broken), not a bench number.

## Slices

### 1. Sure and spent by any attack — done (design)

- Rename `OffBalance.hit_bp` to `bonus_pct`; set it to 25 in `data/entities/OffBalance.ron` (and its
  comment); bump `SAVE_VERSION`; regenerate `fixtures/data/` with `scripts/fixtures.sh`.
- Add `effect::is_open(world, who, now)` (Decisions, Open); use it in the `AttackOdds` handler
  (`technique.rs`, `register`), in `combat::blow`'s spend check and in `ai::technique_at`.
- In the handler, set `hit_bp` to `CERTAIN` for an open defender instead of adding.
- In `combat::blow`, spend on any hit into an open creature at `max(strike.spends, bonus_pct)`;
  `effect::spend` ends `OffBalance` effects only. `BlowMods::bump` keeps the weapon's `Spends`.
- In `ranged.rs`' shot and each `DamageCause::Spell` site in `spell.rs`, apply the same bonus and spend.
  Why: one rule for every attack (Decisions, Every attack spends).
- Make the odds' reason read "an opening: sure, +N%" (`front/src/targeting.rs` and its test), and the
  aim line name what pays or say "no opening" (Decisions, The preview names what pays).
- Read openness at the hit, and say the rule in `effect::spend`'s doc comment (Decisions, No action
  has an identity yet). If any action today can hit one creature more than once (check techniques,
  `Strikes`, spells' `Area` and `Chain`), stop and report `blocked: design`: that needs the action id,
  not a workaround.
- If an action's reactions (a riposte, a trap, a `Delay`) can resolve between its own entries in the
  command queue, queue them after its last entry. Why: Decisions, What an action sets off.
- Write ADR 0036 (an opening is sure, spent by an action; a wind-up is open; echoes and the action id
  for when they come) superseding the parts of ADR 0029 it changes; add it to
  `docs/decisions/README.md`.
- Test: a bump, a shot and a spell into an opening each hit, add the bonus and end it; a `Spends`
  attack adds its own when larger; the next action into the same creature gets no bonus; an open
  player is hit for sure by a hostile; a riposte set off by an action resolves after the action's last
  entry and finds the opening spent.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 2. Trip and wind-ups — done (development)

- Set `Trip.ron`'s `Blow(damage_pct: -100)` and raise its `accuracy` (Decisions, The trip); fix the
  comment. Set `OffBalance.ron`'s `Duration` to 200.
- Remove `technique::stagger` from the `DealDamage` applier (`command.rs`). Call it from `apply_effect`
  when the effect makes an opening and the target is winding up, and from the shove's applier when it
  moves a winding creature.
- Treat a winding creature as open (`is_open`, slice 1) without spending its wind-up.
- Test: a plain hit on a winding brute does not stagger it and lands sure with the bonus; a trip, a
  headbutt and a shove each stagger it and leave it open; a trip deals no damage; a trip's opening
  outlasts the tripper's next turn.

Done when: the tests above pass, `scripts/check.sh --changed` and `scripts/check.sh nudge` are green,
the slice is marked done and committed.

### 3. The arcane lance makes openings — done (development)

- Add the part `SpellRiders(Vec<Rider>)`, valid on a spell, listed in `with_components!`.
- In `spell.rs`, after a spell damages a creature (and spends its opening), apply its `SpellRiders`
  through the same path a technique's riders take. Read it nowhere else.
- Add `SpellRiders([Effect("OffBalance")])` to `data/entities/ArcaneLance.ron`.
- Test: a lance through two creatures leaves both open; an open creature it hits takes the bonus
  first and is open again after (the deliberate chain).

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 4. Opened, in game and front — done (development)

- Add `Fx::Opened { who, at }`; push it from `apply_effect` through `fx::at` when an `OffBalance`
  effect is applied or renewed.
- Add `open: bool` to `light::Creature`, set from `effect::is_open` minus wind-ups (Decisions, seen
  while it lasts).
- In `lore::inspect`, add "off balance" for a creature with an active `OffBalance`.
- Test: a trip pushes one `Opened` at the target's tile; an opening out of view pushes none; `open`
  is true while it lasts and false once spent or expired; the look line appears and goes.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 5. Opened, in the gui — done (design)

- On `Fx::Opened`: a short shake (its own amplitude and length, below the player's hurt), streaks
  along the window's edges in the intent ochre fading within half a second, a `!` rising from the
  tile into its hover (Decisions, seen when made). Box characters or thin lines only (look rule 9).
- Draw the hovering `!` over every `Creature` with `open`, bobbing on the frame clock; under F3 and
  `--still`, still and present, with no shake or streaks.
- Add the cue `opening` to `gui/assets/sounds.ron` as a `Synth` recipe and play it on `Fx::Opened`.
- Add a strip `opening` to `scripts/shots.sh` (before, the burst, the `!` rising, hovering, spent);
  `--update` it and add it to `docs/look.md` (Motion, built).

Done when: `scripts/shots.sh --check` passes with the new strip, `scripts/check.sh --changed` is green,
the slice is marked done and committed.

### 6. The bench and the docs — done (development)

- Add a never-trip twin of each origin's build in `bench/builds/` (the same policy without
  `Perform("Trip")`), and give the hedge mage's policy `Cast("ArcaneLance")` where its spells sit.
- Run `cargo balance`; commit `bench/report.*`. If an always-trip build beats its twin's damage per
  turn by more than about 10%, lower `bonus_pct` in `OffBalance.ron` and run again (Decisions, the
  bench's question).
- Bring `docs/gdd.md` (Fights: Openings are the currency, its **Now:**) and `docs/glossary.md`
  (opening; add **stagger**: a wind-up broken by an opening made on it) up to date.

Done when: the twins are in the report, the trip margin is within the Decisions' bound or
`bonus_pct` was lowered to meet it, the whole `scripts/check.sh full` is green, the slice is marked
done and committed.

## Out of scope

- The action id, echoes, and spell crits (Decisions, No action has an identity yet).
- A zoom on the moment (Decisions, seen when made).
- Creatures that dodge trips; hostiles that trip on purpose.
- Style principles keyed on openings, and chains beyond a spender with an `OffBalance` rider (a later
  plan on styles).
- A load-time list of spenders that reopen, and a bench flag for builds that outrun their origin
  without investment.
- Odds on the plain bump's line.

## Connections

**Reads**
- combat: `combat::blow` and the ranged shot read `effect::is_open` to make a hit sure and add the bonus, then end the `OffBalance`.
- techniques: a winding creature (`technique::winding_up`) is open; `apply_effect` of an opening on it calls `technique::stagger`.
- spells: `SpellRiders` on a spell applies `OffBalance` to each creature it damaged.

**Read by**
- ai: `ai::technique_at` takes a spender first when `effect::is_open` says its enemy is open.
- combat: `OffBalance`'s `AttackOdds` handler makes any attack at an open defender certain.
- spells: a spell's damage into an open creature adds `OffBalance.bonus_pct` and spends it.

## Relations

- part_of [[Plans]]
- builds_on [[0029-openings]]
- builds_on [[turn-feel]]
- builds_on [[look]]
- relates_to [[intents]]
- relates_to [[motion]]
- relates_to [[gdd]]
