---
permalink: roguelike/plans/opportunity
title: opportunity
type: note
status: open
open_slices: 2
---

# Plan: opportunity (stepping away and shooting close are not free)

Summary: A creature that steps out of a foe's reach, or shoots or casts a bolt inside it, gives that foe a free blow, so a caught archer pays either way, a hostile chooses whether to flee by what it is, and brawling, fencing and bow dancing each answer the blow their own way.

Read first: `docs/gdd.md` (Fights: telegraphs, retreat works, shooting), `docs/events.md`
(reactions, `set_off`, `MAX_REACTIONS`), ADR 0036 (openings), ADR 0037 (the bracket),
`docs/plans/hostiles.md` (fleeing), `docs/plans/ranged.md`, `docs/plans/bow-dancing.md`.

## Goal

The 2026-11-28 balance report: melee builds deal about nothing to a skirmisher in the first 1,000
ticks, goblin archers are the first or second killer in Castle (17–38%), and ranged start builds
outlive melee ones, because nothing punishes a shooter for being caught or a foe for walking away.
The owner settled that ranged and fleeing enemies need a punishing mechanic and that throwing
should become a choice for melee, not its only answer to a shooter. The **opportunity** is that
mechanic: leaving a foe's reach, or shooting inside it, costs one free blow. It cuts both ways, as
the GDD's "stepping back is not free" asks, and the styles make it theirs.

## Decisions

- **What provokes** (owner, 2026-11-28): an action by a creature (the **mover**) that is inside a
  foe's melee reach and either
  - steps to a tile outside that reach (a walk, a sprint step, a technique's own step such as
    `PartingShot`'s), or
  - fires, throws or casts a spell that flies (a bolt) while inside it.
  Forced movement (a push, a knockback, a shove) never provokes: the mover did not choose it.
  Waiting, drawing, bumping, a melee technique or a touch spell never provokes.
- **Both sides** (owner): the player provokes as hostiles do. The clean ways out are the ones the
  game already has: make the foe an opening first (trip, push kick, shove: an off-balance creature
  gets no free blow), close a door, or be out of its reach before stepping.
- **Who gets the blow**: every creature with a `Punishes` part (on `Player` and on the base
  creature blueprint, so inherited by all; content may remove it) that is awake, not off balance,
  not fleeing, perceives the mover and has a melee means that reaches it. One blow per foe per
  provoking action; several foes each get theirs.
- **The blow is a reaction** (built in slice 1: a nested bracket caused as `Reaction`, run by
  `opportunity::punish` before the Do, because `set_off` drains only after the Do; see
  `docs/events.md` step 4), a plain melee
  `Strike` with the foe's own weapon and its shape, counted against `MAX_REACTIONS`. It resolves
  **before** the provoking action's Do (the mover is still in reach, so the riposte's reach rule
  holds): an `Attempt<Move>` / `Attempt<Fire>` / `Attempt<Throw>` / `Attempt<Cast>` question at the
  world level, not on the mover's parts, since the punisher is not a participant. The design slice
  picks the seam; the order (blow, then the move or shot, unless refused) is fixed here.
- **A hit does not stop the mover**, except through a style (brawling, below). A miss costs the
  mover nothing.
- **Edge cases, decided:**
  - A sprint is checked step by step; only the step that leaves reach provokes.
  - Reach is the punisher's melee reach as its weapon shape gives it (the rapier's strike-through
    counts); a thrown or shot weapon never punishes.
  - The free blow is a reaction, so a riposte to it is one reaction deeper, under `MAX_REACTIONS`.
  - It is not an action of the punisher's: it costs it no time and never breaks its chain of a
    form. Both follow from what exists, nothing to build: a chain ends only where an action
    becomes a turn (`technique::end_chain`, from `time::submit`/`time::act`), and a reaction
    never does. It spends an opening on the mover like any melee `Strike`.
  - A plain free blow does not break the mover's wind-up: plain damage never does (`openings`
    plan, "Making an opening breaks a wind-up; plain damage does not"). Fencing's free blow,
    which makes an opening, does, through `technique::stagger` as any opening made.
  - Only foes punish (by `side`), never allies; a sleeper or a creature that does not perceive the
    mover never does.
  - The warning is shown once per fight for each kind (a step, a shot), not before every step,
    so a fight with several foes does not nag.
- **The seam (settled in slice 1):** a bystander answers another's action through
  `Verb::provokes` and `opportunity::punish`, recorded in `docs/events.md` step 4, and in ADR 0038 (2026-11-29: a new kind of question, so an ADR). A
  lethal blow lets the mover finish its step or loose its shot, then die: kept, since the strike's
  `Damage` is queued past the Do and draining it first would be a Do-time `state.run` (ADR 0038).
- **Hostiles choose by what they are** (owner's idea, decided here as data): a hostile that is
  not fleeing never steps out of a foe's reach and never shoots inside it, unless its blueprint
  has `Skittish`; it fights from where it stands (an archer with its knife or bow-bump). A
  **fleer** steps anyway (it is broken). `Skittish` creatures (rats, goblin archers) take the blow
  to get away; a brute, with no `Morale` and no `Skittish`, fights on. `ai::plan` reads it.
- **Seen before it happens.** A step or shot that would provoke gets the warning the `fights-2`
  plan gives a step into a telegraphed tile (once, then confirm), names the punishers, and the
  odds panel shows the blow's odds. Intents show a hostile's "steps away (provokes)".
- **Styles answer it** (owner's ideas, decided here):
  - **Brawling**: its free blow, if it lands, refuses the provoking action (the mover stays where
    it is; the shot is not loosed). Reason `pinned` in `data/reasons.ron`.
  - **Fencing**: its free blow, if it lands, makes an opening on the mover (ADR 0036), so the
    two-tile lunge that spends one follows.
  - **Bow dancing**: its own shots and kicks never provoke (point-blank is its art), and its free
    blow is a point-blank shot when a bow is drawn.
- **The bot needs no model of it to be punished or to punish**: the reaction happens to whoever
  acts. The careful and competent bots weigh it in their own retreats (`docs/plans/bot-bracket.md`).

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, and is marked done here
first; the last runs `scripts/check.sh full` and `cargo balance`.

### 1. The free blow — done (design)

Built: the seam is `Verb::provokes` read by `command::bracket` after the Attempt and before the
Do; `opportunity::punish` brackets each foe's `Strike` nested, caused as a `Reaction`
(`docs/events.md`, The bracket, step 4). The blow's roll is before the Do; its `Damage` is queued,
so it lands after the step. `Punishes` is on `Creature`, which `Player` inherits. A shooting
`Perform` (`PartingShot`, its step back included) provokes as a shot; a melee technique never does.

- Add `Punishes` (unit part) and its `ComponentDef`; put it on `Player` and the base creature
  blueprint.
- The provoking rule and the before-the-Do reaction as in Decisions, through the bracket; forced
  movement and off-balance or fleeing punishers excluded; `MAX_REACTIONS` respected.
- Log line ("The goblin strikes as you step away."), fx as a normal blow.
- (Moved to slice 1b: the warning, the odds line, the intent word.)
- Tests (game, content-free where possible): stepping away from an adjacent awake foe draws one
  blow before the step; from an off-balance foe, none; a push moving a creature out of reach,
  none; a shot fired inside reach, one blow; two adjacent foes, two blows.
- `docs/events.md` gains the reaction; glossary's **opportunity** gets its code names.

Done when: the tests pass, `scripts/check.sh --changed` is green, shots updated if the warning
  draws.

### 1b. Seen before it happens — done (development)

Built: `opportunity::step_punishers` / `Aim.provokes` / `Intent.provokes` (a `Punisher` is a name and
`hit_pct`); `Session` holds a provoking step or shot once per fight (`told`, cleared when no hostile
is in view), the aim status line adds ", free blow: the goblin 70%", `text::words` says "steps away
(provokes)". Tests: game (`the_warning_names_each_punisher...`), front text, and the `Session`
flow tests (warn then go; once per fight; a shot held with the cursor up). The frozen
`fixtures/data/` has no `Punishes` part, so they use `game::testing::punisher_along`.

- The warning for a provoking step or shot, as `technique::step_warning` warns a step into a
  telegraphed tile (refused once, then confirmed; `front::Session::handle_game`), naming the
  punishers (`opportunity::punishers` with `Provoked::Step`/`Shot`; a step that does not walk,
  `command::walks_to`, is none), shown once per fight for each kind.
- The odds line: the aim preview and the odds panel show each punisher's blow
  (`combat::odds` for its `Strike::of` at the player).
- The intent word: a hostile's "steps away (provokes)".

Done when: `front` session tests cover the warn-then-go flow and the once-per-fight rule,
  `scripts/check.sh --changed` is green, shots updated if the warning draws.

### 2. Hostiles choose — open (development)

Settled (2026-11-29):
- **The test is `punishers`, nothing new.** `ai::plan` asks `opportunity::punishers` for the step
  it would take (`Provoked::Step { to }`) and for a shot, throw or bolt (`Provoked::Shot`), the
  same function the player's warning and `Intent.provokes` read. So a step that stays in reach (a
  sidestep) is free, and a foe that is off balance, asleep, fleeing or blind to it holds nobody:
  an opening still lets a hostile go, as it lets the player.
- **Every AI creature, not only `Hostile`**: a summon on the player's side obeys it too, and holds
  its ground unless its blueprint is `Skittish`.
- **What it does instead**: bump (or a melee technique `ai::plan` would choose) a foe whose reach
  holds it, the first punisher in `SpawnSeq` order, even if its chosen target was another; if it
  has no melee blow, it waits. A route step and a wander step are steps like any other.
- `Skittish` is a unit part (`with_components!`, blueprint-declarable), read only by `ai::plan`.

- `Skittish` part; `ai::plan`: a non-fleeing AI creature without `Skittish` whose step or shot
  `punishers` answers does not take it; it bumps the first punisher (or uses a melee technique),
  else waits. Fleers and `Skittish` creatures step and shoot anyway.
- `Skittish` on `Rat` and `GoblinArcher` in `data/entities/`.
- Tests: an adjacent non-skittish archer doll bumps instead of backing off; a skittish one steps
  and is struck; a fleeing goblin steps and is struck; a non-skittish one beside an off-balance foe
  steps away.
- `cargo balance`; commit `bench/report.*`. In the report: the burst window against the
  skirmisher for melee builds, goblin archers' share of deaths in Castle and Caves, fletcher and
  pit fighter survival of Caves floor 3, before and after.

Done when: tests pass, the report is committed with those numbers in the agent report.

### 3. Styles answer it — open (development)

Settled (2026-11-29; re-tiered from design, nothing left open):
- **Each answer is a `Does` principle** in the style's `principles` (ADR 0019), so the level is
  data and no style name is in code. New variants, their words in `style.rs`'s list:
  - `Pins` (Brawling, from 2): "a free blow that lands holds them where they are".
  - `Opens` (Fencing, from 3, with the lunge it feeds): "a free blow that lands leaves them open".
  - `ShootsFree` (Bow dancing, from 3): "your shots give no free blow".
  - `PointBlank` (Bow dancing, from 4, with `PartingShot`): "your free blow is a shot, bow drawn".
  `PointBlank` is never below `ShootsFree`, so the point-blank shot itself provokes nothing.
- **Lands** means `Hit` or `Graze` (it dealt something); `Deflected`, `Miss` and `PerfectDodge` do not.
- **Read by the seam, not by `Style` handlers** (ADR 0038): `opportunity::punish` takes the free
  blow's `Struck` from `strike::run` and its `Action` from `state.turn`, and asks
  `style::principle` of each style the punisher follows. A handler on `Done<Strike>` could not tell
  a free blow from any other strike. So the answer is scoped like every principle: a brawler's free
  blow with a sword follows Brawling only if the strike does.
- **Pinned**: `punish` returns `Option<Why>` (by the first pinning punisher, reason `pinned`, new in
  `data/reasons.ron`, no slots). All punishers still strike; then `bracket` charges the action's cost
  and ends it `Refused(pinned)` without the Do: the step is not taken, the shot not loosed, a
  sprint's later steps not taken, `PartingShot`'s shot and step neither. Charging matters: a pinned
  AI that spent nothing would try again in the same turn. Log "The brute pins you in place."
- **Opens**: on a landed blow, `punish` reacts with the opening (`effect::unbalance`, as any opening
  made, so it breaks a wind-up through `technique::stagger`); it is queued, so the mover takes its
  step and stands open one tile away, where a lunge reaches.
- **ShootsFree** is the mover's: asked with the shot's own `Action` (`style::principle`), so only a
  shot that follows Bow dancing (a short bow in hand) is exempt; a step never is, except
  `PartingShot`'s, which provokes as a shot. One function (`opportunity::exempt`) answers it for
  both `bracket` and `aim`'s `Aim.provokes` (which builds the same `Action` through
  `action::preview`), so the warning never names a blow that will not come.
- **PointBlank**: a punisher with the principle, a launcher wielded and a missile to nock,
  answers with a `Fire` at the mover (caused as the `Reaction`, so `MAX_REACTIONS` holds, and
  `SteadyClose` applies) in place of its `Strike`; it spends the arrow like any shot (`Gather`
  brings it back). Its reach is 1 (point-blank), whatever its bow-bump's. Without a missile it is
  the plain blow. `Pins`/`Opens` read the shot's `Strike` the same way, should a style have both.
- **Seen before it happens**: `Punisher` gains what its blow does past damage (pins, opens, a shot),
  and the aim line and the step warning say it (", free blow: the brute 70%, pins").

- The four principles in `entity::Does`, `style.rs`'s words, and the three style blueprints.
- `pinned` in `data/reasons.ron`; `punish` returns the refusal, `bracket` charges and refuses.
- `opportunity::exempt`, asked by `bracket` before `punish` and by `aim` before it names punishers.
- `PointBlank`'s `Fire` in `punish`; `Opens`' opening.
- `Punisher`'s extra word, in the warning and the aim line (`front` text tests).
- Tests (game): one per principle asserting the effect, not numbers: a pinning blow leaves the mover
  on its tile, its turn spent, the action `Refused(pinned)`; an opening blow leaves it open on the
  new tile; a bow dancer's shot inside reach draws no blow and its warning names none; a bow
  dancer's free blow is a shot that spends an arrow. Each with the principle below its level: the
  plain blow.
- GDD Fights ("Retreat works" and the styles) gets a **Now:** line; `cargo balance` whole,
  `scripts/check.sh full`.

Done when: tests pass, the report is committed, the GDD says what is built.

## Out of scope

- Tuning weapons, creatures or styles to the new numbers: the bench reports, the owner decides.
- Removing `Throw` from melee builds' policies: `bot-bracket` slice 6 measures that.
- Reach weapons (spears) punishing at two tiles: no spear exists.

## Connections

**Reads**
- combat: the punisher's melee means and reach (`combat::blow`, `Strike`), off balance (ADR 0036).
- styles: brawling, fencing and bow dancing data decide what a landed free blow does (slice 3).
- techniques: a technique's own step provokes; push kick, trip and shove are the clean way out
  by making the foe off balance.
- spells: a bolt cast inside reach provokes (`Attempt<Cast>`).

**Read by**
- combat: hostiles' `ai::plan` reads `Skittish` and reach before backing off or shooting.
- styles: fencing's lunge spends the opening a landed free blow makes.
- skills: the free blow trains the punisher's weapon skill and the struck's Toughness like any
  blow.

## Relations
- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[0036-an-opening-is-sure-and-spent-by-an-action]]
- builds_on [[0037-every-action-is-bracketed]]
- builds_on [[hostiles]]
- builds_on [[ranged]]
- builds_on [[bow-dancing]]
