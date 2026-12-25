---
permalink: roguelike/plans/opportunity
title: opportunity
type: plan
status: done
open_slices: 0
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

- [decision] **What provokes** (owner, 2026-11-28): an action by a creature (the **mover**) that is inside a foe's melee reach and either
  - steps to a tile outside that reach (a walk, a sprint step, a technique's own step such as
    `PartingShot`'s), or
  - fires, throws or casts a spell that flies (a bolt) while inside it.
  Forced movement (a push, a knockback, a shove) never provokes: the mover did not choose it.
  Waiting, drawing, bumping, a melee technique or a touch spell never provokes.
- [decision] **Both sides** (owner): the player provokes as hostiles do. The clean ways out are the ones the game already has: make the foe an opening first (trip, push kick, shove: an off-balance creature gets no free blow), close a door, or be out of its reach before stepping.
- [decision] **Who gets the blow**: every creature with an `Opportunist` part (on `Player` and on the base creature blueprint, so inherited by all; content may remove it) that is awake, not off balance, not fleeing, perceives the mover and has a melee means that reaches it. One blow per foe per provoking action; several foes each get theirs.
- [decision] **The blow is a reaction** (built in slice 1: a nested bracket caused as `Reaction`, run by `opportunity::punish` before the Do, because `set_off` drains only after the Do; see `docs/events.md` step 4), a plain melee `Strike` with the foe's own weapon and its shape, counted against `MAX_REACTIONS`. It resolves **before** the provoking action's Do (the mover is still in reach, so the riposte's reach rule holds): an `Attempt<Move>` / `Attempt<Fire>` / `Attempt<Throw>` / `Attempt<Cast>` question at the world level, not on the mover's parts, since the opportunist is not a participant. The design slice picks the seam; the order (blow, then the move or shot, unless refused) is fixed here.
- [decision] **A hit does not stop the mover**, except through a style (brawling, below). A miss costs the mover nothing.
- [decision] **Edge cases, decided:**
  - A sprint is checked step by step; only the step that leaves reach provokes.
  - Reach is the opportunist's melee reach: arm's length, 1, for every weapon (owner, 2026-11-29:
    `Strikes(Through)` shapes where a blow lands, the creature behind the target, never how far it
    is made; a long reach is a future spear's own part, slice 4); a thrown or shot weapon never
    gives a free blow.
  - The free blow is a reaction, so a riposte to it is one reaction deeper, under `MAX_REACTIONS`.
  - It is not an action of the opportunist's: it costs it no time and never breaks its chain of a
    form. Both follow from what exists, nothing to build: a chain ends only where an action
    becomes a turn (`technique::end_chain`, from `time::submit`/`time::act`), and a reaction
    never does. It spends an opening on the mover like any melee `Strike`.
  - A plain free blow does not break the mover's wind-up: plain damage never does (`openings`
    plan, "Making an opening breaks a wind-up; plain damage does not"). Fencing's free blow,
    which makes an opening, does, through `technique::stagger` as any opening made.
  - Only foes strike (by `side`), never allies; a sleeper or a creature that does not perceive the
    mover never does.
  - The warning is shown once per fight for each kind (a step, a shot), not before every step,
    so a fight with several foes does not nag.
- [decision] **The seam** (owner, 2026-11-29; ADR 0038, replacing slice 1's): the blow answers the mover's **intent**, not its deed. Every action runs Consider (today's Attempt, the free question), Commit (real only, its cost charged, told to `Side::Near` as well), Attempt (the last chance, real), Do, Done. The `Opportunist` part hears the Commit and answers; its answers resolve whole, damage included, before the Attempt. So a **lethal free blow stops the action** (owner): the mover never takes its step or looses its shot. Slice 1 built it as a search from `bracket` (`opportunity::punish`) with the damage after the Do; slices 1c and 1d replace that.
- [decision] **Hostiles choose by what they are** (owner's idea, decided here as data): a hostile that is not fleeing never steps out of a foe's reach and never shoots inside it, unless its blueprint has `Skittish`; it fights from where it stands (an archer with its knife or bow-bump). A **fleer** steps anyway (it is broken). `Skittish` creatures (rats, goblin archers) take the blow to get away; a brute, with no `Morale` and no `Skittish`, fights on. `ai::plan` reads it.
- [decision] **Seen before it happens.** A step or shot that would provoke gets the warning the `fights-2` plan gives a step into a telegraphed tile (once, then confirm), names the opportunists, and the odds panel shows the blow's odds. Intents show a hostile's "steps away (provokes)".
- [decision] **Styles answer it** (owner's ideas, decided here):
  - **Brawling**: its free blow, if it lands, refuses the provoking action (the mover stays where
    it is; the shot is not loosed). Reason `pinned` in `data/reasons.ron`.
  - **Fencing**: its free blow, if it lands, makes an opening on the mover (ADR 0036), so the
    two-tile lunge that spends one follows.
  - **Bow dancing**: its own shots and kicks never provoke (point-blank is its art), and its free
    blow is a point-blank shot when a bow is drawn.
- [decision] **The bot needs no model of it to take a free blow or to give one**: the reaction happens to whoever acts. The careful and competent bots weigh it in their own retreats (`docs/plans/bot-bracket.md`).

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

### 1c. Attempt becomes Consider — done (mechanical)

The rename ADR 0038 starts with; no behaviour changes, so every test passes unchanged.

- Rename the question: the event `Attempt<V>` → `Consider<V>`, `action::attempt` →
  `action::consider`, and every handler, priority constant, comment and test name that says
  attempt for it, across `game`, `front`, `bench` (`ast-grep run -p` / `rg --replace`). Leave
  `Exit`, `Asked`, `Verb` and `MAX_REACTIONS` as they are.
- Docs: the same rename in `docs/events.md`, `docs/glossary.md` and `game/CLAUDE.md`; ADR 0037
  stays as written (a record) with one line under its title: "Its Attempt is Consider since ADR
  0038."
- Sites: scouted by the dispatcher (about 90 lines in 15 files of code).

Done when: `rg -n "Attempt<|fn attempt" game front bench` finds nothing, `scripts/check.sh
  --changed` is green.

### 1c2. Punishes becomes Opportunist — done (mechanical)

The owner's rename (2026-11-29, ADR 0038): the hook carries no judgment, so nothing in the code
calls the free blow a punishment. No behaviour changes; every test passes unchanged.

- Rename, with `rg --replace` / `ast-grep run -p` (dry-run first), in code and doc comments:
  - `entity::Punishes` → `Opportunist` (the struct, its `ComponentDef`, the imports in
    `blueprint.rs` and `save.rs`, `style.rs`, `testing.rs`, `data/entities/Creature.ron`).
  - `opportunity::Punisher` (the warning's `{ name, hit_pct }`) → `Threat`, so it is not a second
    `Opportunist`; the `lib.rs` re-export and `front` follow.
  - `opportunity::punishers` → `opportunists`, `step_punishers` → `step_opportunists`,
    `shot_punishers` → `shot_opportunists`, `testing::punisher_along` → `opportunist_along`.
  - Locals, fields, test names and comments: `punisher(s)` → `opportunist(s)`; "punishes" /
    "punish" as a verb in a comment → "strikes" / "answers".
  - Leave `opportunity::punish` and its call in `bracket`: slice 1d removes them.
- Bump `SAVE_VERSION` (the component's name is saved).
- Docs, the same rename: `docs/glossary.md` (**opportunity**), `docs/events.md` (step 4 of the
  bracket), `game/CLAUDE.md` (`opportunity.rs`), `front/CLAUDE.md` (`session.rs`, the
  `punisher_along` note), and this plan from `## Decisions` and from slice 1d on. Done slices
  and ADR 0038's Context stay as written (records). `docs/MAP.md` regenerates.
- Sites: `game/src/{opportunity (25), aim (4), entity (3), testing (3), action, blueprint,
  command, lib, save, style}.rs`, `front/src/{session (10), text (5)}.rs`,
  `data/entities/Creature.ron`; no player-facing string says it.

Done when: `rg -n -i punish game front bench data` finds only `opportunity::punish`, its call
and the comments naming it; `scripts/check.sh --changed` is green.

### 1c3. Handlers see the player's view — done (development)

ADR 0038 (A handler sees the player's view): the `Opportunist` handler in 1d gets only a `Ctx`,
and perception reads the player's view. No behaviour changes; every test passes unchanged.

- `fov::Sight<'a> { world, map, visible, player }`, built by `GameState::sight()` and
  `Ctx::sight()`.
- `Ctx` grows `visible: &'a Grid<bool>` and `player: Entity`; every place that builds one fills
  them (`fire`, the preview, tests).
- `ai::perceives` and `ai::can_see_player` take a `&Sight` instead of `&GameState`;
  `fov::in_grass_beyond` takes the `&Terrain`; `opportunity::opportunists` takes the `&Sight`, the
  blueprints and `now`. Their callers (~37 sites in `ai`, `aim`, `sleep`, `sprint`, `command`,
  `opportunity`, `fov`, `front/src/session.rs`) pass `&state.sight()`.
- `docs/events.md` (the handler context) and `game/CLAUDE.md` (`event.rs`) name the new fields.

Done when: none of the four takes a `&GameState`, `scripts/check.sh --changed` is green.

### 1d. The intent is heard — done (design)

Build ADR 0038's bracket and move the free blow onto it.

- `command::bracket`: Consider (as now), then Commit: charge the cost (root-actor rule), tell
  `Commit<V>` and `Commit<Any>` to the actor, what it acts on, and `Side::Near`. `Commit<Any>`
  carries what the verb provokes (`Verb::provokes`, computed once by the bracket), so a part that
  answers every provoking verb registers once.
- `Side::Near` in `event.rs`/`action::near`: everything with a `Position` within `NEAR` (1, the
  longest melee reach; slice 4 lowered it from 2) of the actor's tile, of what it acts on, and
  for a step of its destination, that is not a participant, in `SpawnSeq` order; for every action,
  nested ones included (ADR 0038). Gather only holders of a component with a `Near` handler for
  the event (`EventRegistry` knows them). Its parts judge themselves.
- The Commit's reactions resolve whole on queues of their own (`commands` and `set_off` swapped
  for empty ones, drained by the applier's loop, swapped back), so their `Damage` and `Die` land
  before the Attempt and nothing queued earlier runs among them.
- Attempt: the participant check (dead or gone → `Interrupted`); if a Commit answer ran, Consider
  again for a fresh `Asked`; then `Attempt<V>` fired real at the actor and what it acts on (no
  handlers yet; slice 3 adds `Held`). A refusal here is `Refused`, its cost spent.
- The free blow becomes the `Opportunist` part's handler on `Commit<Any>` at `Near`: if it is
  among `opportunity::opportunists(&ctx.sight(), …)` for the action (slice 1c3), it reacts with a
  `FreeBlow { opportunist, mover, provoked }` verb (`provoked` words the line: "steps away" or
  "shoots")
  (in `opportunity.rs`, no cost) whose Do logs the line and brackets the `Strike` nested
  (`strike::run`), so slice 3 reads how it landed. `opportunity::punish` and its call in
  `bracket` go.
- `docs/events.md` (The bracket: the five steps; Who receives an event: `Near`), `game/CLAUDE.md`
  (`action.rs`, `opportunity.rs`), glossary entries **consider**, **commit**, **near**.
- Tests: slice 1's tests pass unchanged; a free blow that kills the mover interrupts its step (it
  stays where it was) and its shot (the arrow is not loosed); a refusal at the Consider costs no
  energy; an action nobody answers is considered once; an off-balance `Near` foe does not answer.
  Draw order on the combat stream moves (the blow's damage now lands before the Do): say so in the
  report; the bench is run at the plan's end, not here.

**Settled (2026-11-29):** option A, in ADR 0038 (A handler sees the player's view), built
in slice 1c3; the part is `Opportunist` (slice 1c2). The question, as the blocked agent wrote it:

**Blocked (2026-11-29, opus Slice agent, nothing changed):** an `Opportunist` Commit handler gets only a `Ctx`, but `opportunity::opportunists(state: &GameState, …)` calls `ai::perceives` (ai.rs:1149), which reads `state.visible`, `state.player` and `fov::in_grass_beyond(state, …)` (fov.rs:211). `Ctx` (event.rs:27) has `world, map, blueprints, now, during, turn, holder, rng, out`, "grown only by an ADR (0037)". Open question: how does the handler get the player's view? Options: **A** (agent's recommendation) add `visible: &Grid<bool>` and `player: Entity` to `Ctx`, one line in ADR 0038, and change `perceives`, `can_see_player`, `in_grass_beyond`, `opportunists` to take a narrow view instead of `&GameState` (~37 call sites in game/src: ai, aim, sleep, sprint, command, opportunity, fov; front/src/session.rs), so handler, warning, aim line and AI share one judge. **B** the handler reacts with `FreeBlow` on cheap checks and `FreeBlow`'s Consider refuses it when the foe is not an opportunist (rejected by the agent: mints refused verbs, its `Done<Any>` could wake a dozer, muddies "an action nobody answers is considered once"). **C** hand `Near` handlers `&GameState` (rejected: breaks ADR 0037's handler context). The rest of 1d is clear from the plan and ADR.

Done when: the tests pass, `opportunity::punish` is gone, `scripts/check.sh --changed` is green.

### 2. Hostiles choose — done (development)

Settled (2026-11-29):
- **The test is `opportunists`, nothing new.** `ai::plan` asks `opportunity::opportunists` for the step
  it would take (`Provoked::Step { to }`) and for a shot, throw or bolt (`Provoked::Shot`), the
  same function the player's warning and `Intent.provokes` read. So a step that stays in reach (a
  sidestep) is free, and a foe that is off balance, asleep, fleeing or blind to it holds nobody:
  an opening still lets a hostile go, as it lets the player.
- **Every AI creature, not only `Hostile`**: a summon on the player's side obeys it too, and holds
  its ground unless its blueprint is `Skittish`.
- **What it does instead**: bump (or a melee technique `ai::plan` would choose) a foe whose reach
  holds it, the first opportunist in `SpawnSeq` order, even if its chosen target was another; if it
  has no melee blow, it waits. A route step and a wander step are steps like any other.
- `Skittish` is a unit part (`with_components!`, blueprint-declarable), read only by `ai::plan`.

- `Skittish` part; `ai::plan`: a non-fleeing AI creature without `Skittish` whose step or shot
  `opportunists` answers does not take it; it bumps the first opportunist (or uses a melee technique),
  else waits. Fleers and `Skittish` creatures step and shoot anyway.
- `Skittish` on `Rat` and `GoblinArcher` in `data/entities/`.
- Tests: an adjacent non-skittish archer doll bumps instead of backing off; a skittish one steps
  and is struck; a fleeing goblin steps and is struck; a non-skittish one beside an off-balance foe
  steps away.
- `cargo balance`; commit `bench/report.*`. In the report: the burst window against the
  skirmisher for melee builds, goblin archers' share of deaths in Castle and Caves, fletcher and
  pit fighter survival of Caves floor 3, before and after.

Done when: tests pass, the report is committed with those numbers in the agent report.

### 3. Styles answer it — done (design)

Settled (2026-11-29; re-tiered from design, nothing left open; builds on slice 1d):
- **Each answer is a `Does` principle** in the style's `principles` (ADR 0019), so the level is
  data and no style name is in code. New variants, their words in `style.rs`'s list:
  - `Pins` (Brawling, from 2): "a free blow that lands holds them where they are".
  - `Opens` (Fencing, from 3, with the lunge it feeds): "a free blow that lands leaves them open".
  - `ShootsFree` (Bow dancing, from 3): "your shots give no free blow".
  - `PointBlank` (Bow dancing, from 4, with `PartingShot`): "your free blow is a shot, bow drawn".
  `PointBlank` is never below `ShootsFree`, so the point-blank shot itself provokes nothing.
- **Lands** means `Hit` or `Graze` (it dealt something); `Deflected`, `Miss` and `PerfectDodge` do not.
- **Read in `FreeBlow`'s Do, not by `Style` handlers** (slice 1d's verb): it has the blow's
  `Struck` from `strike::run` and its `Action` (built by `Action::of` as the riposte builds its
  own, the same for the warning), and asks `style::principle` of
  each style the opportunist follows. A handler on `Done<Strike>` could not tell a free blow from any
  other strike. So the answer is scoped like every principle: a brawler's free blow with a sword
  follows Brawling only if the strike does.
- **Pinned** (ADR 0038): on a landed blow, `Pins` pushes `Held` on the mover, a timed effect
  (ADR 0006) active from now for one tick, so it covers this action's Attempt and is gone by the
  mover's next turn. It resolves at the Commit like the blow, so the Attempt finds it: `Held`
  answers `Attempt<Any>` and refuses, reason `pinned` (new in `data/reasons.ron`, no slots), an
  action whose verb provokes. The step is not taken, the shot not loosed, a sprint's later steps
  not taken, `PartingShot`'s shot and step neither. Its cost was spent at the Commit, so a pinned
  AI cannot try again this turn. Log "The brute pins you in place." Every opportunist still strikes:
  all answer the Commit before the Attempt.
- **Opens**: on a landed blow, `FreeBlow` makes the opening (`effect::unbalance`, as any opening
  made, so it breaks a wind-up through `technique::stagger`). The mover, not held, takes its step
  and stands open one tile away, where a lunge reaches.
- **ShootsFree** is the mover's: `opportunity::opportunists` takes the provoking `Action` and asks
  `style::principle` of it, so only a shot that follows Bow dancing (a short bow in hand) is
  exempt; a step never is, except `PartingShot`'s, which provokes as a shot. The `Opportunist`
  handler has the action (`ctx.during`); `aim`, `step_opportunists` and the AI's `hold_ground`
  build the same `Action` through `Action::of_verb`, so the warning never names a blow that will
  not come. Built: `Fire`'s and `Throw`'s `Action` now carry the skills their missile's `Strike`
  uses (`skill::missile`), so a principle scopes to a shot as it does to a strike.
- **PointBlank**: an opportunist with the principle, a launcher wielded and a missile to nock, has
  `FreeBlow` loose a `Fire` at the mover (nested, so `MAX_REACTIONS` holds, and `SteadyClose`
  applies) in place of its `Strike`; it spends the arrow like any shot (`Gather` brings it back).
  Its reach is 1 (point-blank), whatever its bow-bump's. Without a missile it is the plain blow.
  `Pins`/`Opens` do not read the shot's landing: no style has both, so it is not built.
- **Seen before it happens**: `Threat` gains what its blow does past damage (pins, opens, a shot),
  and the aim line and the step warning say it (", free blow: the brute 70%, pins").

- The four principles in `entity::Does`, `style.rs`'s words, and the three style blueprints.
- `Held` (effect and part answering `Attempt<Any>`), `pinned` in `data/reasons.ron`.
- `opportunists` takes the provoking `Action` for `ShootsFree`; its callers pass it.
- In `FreeBlow`'s Do: `Pins`' `Held`, `Opens`' opening, `PointBlank`'s `Fire`.
- `Threat`'s extra word, in the warning and the aim line (`front` text tests).
- Tests (game): one per principle asserting the effect, not numbers: a pinning blow leaves the mover
  on its tile, its turn spent, the action `Refused(pinned)`, and free to step on its next turn; an opening blow leaves it open on the
  new tile; a bow dancer's shot inside reach draws no blow and its warning names none; a bow
  dancer's free blow is a shot that spends an arrow. Each with the principle below its level: the
  plain blow.
- GDD Fights ("Retreat works" and the styles) gets a **Now:** line; `cargo balance` whole,
  `scripts/check.sh full`.

Done when: tests pass, the report is committed, the GDD says what is built.

### 4. Through shapes the impact, not the reach — done (development)

Built: a bump's second victims strike as `Reach::Shaped` (new, `combat::blow_reaching`), else
reach 1 would have refused the creature behind a `Through` target; `NEAR` is now 1.

Settled (owner, 2026-11-29): the rapier's `Strikes(Through)` only adds the creature behind the
target to a bump (ADR 0028); it never lengthens the attack. At two tiles the free blow reached a foe
the Duelist could not bump, which left a ranger or shaman standing there out of its turn's reach
while it shot or cast at it. A weapon that reaches two tiles (spear, glaive, halberd) is a later
plan's own part, not a shape.

- `strike::weapon_reach` returns 1 for every weapon (drop the `Strikes` read; keep the function, it
  is the seam a reach part will fill). Update its doc comment and the `Strike::unreachable` text in
  `game/CLAUDE.md`.
- If `action::NEAR` (2, "the longest melee reach") is now larger than any reach plus a step needs,
  lower it to what the Opportunist's hearing requires and say why in its doc comment; if a step's
  destination still needs 2, keep it and reword the comment.
- Tests that stood a foe two tiles from a `Through` wielder to be struck or to strike free move it
  adjacent or are rewritten to the new rule: add one that a foe at distance 2 stepping away from a
  rapier gives no blow, and one that a rapier bump at distance 2 is refused `out_of_reach`.
- Docs: ADR 0028 (a `Consequences` line: shape is impact only), `docs/events.md` line 141,
  `docs/gdd.md` (the rapier "lunges across a gap" stays, the lunge is a technique's own footprint),
  `docs/glossary.md` if it says reach, `lore::inspect`'s text is already right.
- `cargo balance` (the Duelist and fencing builds move), commit `bench/report.*`, mention the moved
  numbers.

Done when: `scripts/check.sh full` passes, the report is committed, no doc says a rapier reaches two
tiles.

### 5. A shape follows the blow, bump or technique — done (design)

Settled (owner, 2026-11-29): `Strikes` is the weapon's impact whichever way it is swung. A `Lunge`
at a foe two tiles off (a step, then the thrust at the foe, now adjacent) also strikes the creature
behind it, three tiles from where the lunge began. Why: a shape read only on the bump loses its
worth as a build uses more techniques and fewer bumps. Builds on slice 4 (reach no longer comes from
a shape, so the shape here is impact only).

Decided here (recommended, nothing left open):

- **The shape is read where a melee blow with the weapon lands**, not in `command::attack`: the
  second victims come from the blow's own target and the attacker's tile at the moment of the blow
  (after a dash), so a lunge's line runs from where the thrust is made. `shaped_victims` keeps its
  tiles and its rules (enemies only, `SpawnSeq` order, wall or shut door stops it, an ordinary
  `combat::blow` each, no mods); only its caller moves, so a bump and a technique share one path.
- **Only a technique whose footprint is one creature adds it** (Lunge, a thrust, a slash at one foe).
  A technique whose footprint already is a shape (heavy swing, sweep, cleave) strikes what its
  footprint says and takes no second shape: the weapon's shape would double it.
- **The second victim's blow is the technique's blow minus its riders**: damage and accuracy mods of
  the technique apply to it as the first's do (`Blow`), but a rider (`OffBalance`, a push) lands on
  the target only. Why: the shape is the weapon's, the rider the technique's.
- The preview, `aim` and the bot's `shaped bump` read (ADR 0028) move with it; the look text in
  `lore::inspect` ("Strikes the one behind as well.") stays true.

Done when: a test lunges at a foe two tiles off with another foe behind it and both are hurt, one
with a footprint technique and a `Through` weapon strikes no second creature, ADR 0028 (`only a bump
is shaped` replaced) and `docs/events.md` say so, `scripts/check.sh full` passes, `cargo balance` is
committed with its moved numbers.

### 6. The free blow carries the weapon's shape — done (development)

Settled (owner, 2026-11-29, from slice 5's open items): the Decisions already say the free blow is a
blow "with the foe's own weapon and its shape", but `FreeBlow`'s Do brackets one plain `Strike`. A
rapier's free blow also strikes the creature directly behind the mover, by slice 5's path.

- In `FreeBlow`'s Do (`opportunity.rs`), take the second victims through `command::shaped_blow` (or
  `shaped_victims_from` from the opportunist's tile), as a bump and a one-creature technique do:
  enemies of the opportunist only, a wall or shut door stops it, one `Reach::Shaped` blow each, the
  style's answer (`Pins`, `Opens`) on the mover only.
- The warning's odds (`Threat`) stay the mover's; the line says nothing new.
- Test: a rapier opportunist gives a free blow that hurts a second foe standing behind the mover;
  a plain weapon's does not.
- `Strikes::Back` stays a bump's (ADR 0028); no change to the wind-up landing.

Done when: the test passes, `scripts/check.sh full` shows a pass in the foreground, `cargo balance`
is committed with its moved numbers.

## Out of scope

- Tuning weapons, creatures or styles to the new numbers: the bench reports, the owner decides.
- Removing `Throw` from melee builds' policies: `bot-bracket` slice 6 measures that.
- Reach weapons (spear, glaive, halberd) punishing at two tiles: none exists. Owner's design for when
  one does (2026-11-29): reach is the weapon's own part (never a shape), and an unwieldy weapon has a
  **dead zone**: its strike zone is a band (a glaive's is distance 2 only), so it cannot punish, or
  bump, a foe close enough to cramp its swing. The free blow reads the same band: a foe stepping
  from 2 to 3 draws it, one stepping from 1 to 2 or staying adjacent does not, and a glaive-bearer's
  answer to a foe that closes is to step back or switch weapons. A plan of its own, with the
  weapons.

## Connections

**Reads**
- combat: the opportunist's melee means and reach (`combat::blow`, `Strike`), off balance (ADR 0036).
- styles: brawling, fencing and bow dancing data decide what a landed free blow does (slice 3).
- techniques: a technique's own step provokes; push kick, trip and shove are the clean way out
  by making the foe off balance.
- spells: a bolt cast inside reach provokes (`Attempt<Cast>`).

**Read by**
- combat: hostiles' `ai::plan` reads `Skittish` and reach before backing off or shooting.
- styles: fencing's lunge spends the opening a landed free blow makes.
- skills: the free blow trains the opportunist's weapon skill and the struck's Toughness like any
  blow.

## Relations
- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[0036-an-opening-is-sure-and-spent-by-an-action]]
- builds_on [[0037-every-action-is-bracketed]]
- builds_on [[hostiles]]
- builds_on [[ranged]]
- builds_on [[bow-dancing]]
