---
permalink: roguelike/plans/hostiles
title: hostiles
type: plan
status: done
open_slices: 0
---

# Plan: hostiles (shoves that earn their turn, flights that hold, doors that matter)

Summary: A hostile shoves only when where the shove leaves its foe is worth more than a bump, a broken hostile flees as a remembered state that ends in a last stand, a rally or calm, and a closed door stops what has no hands, costs more to open than to close, and catches whoever opens it onto a waiting foe.

Read first: `docs/gdd.md` (Fights; Creatures and encounters; Terrain), `docs/plans/fights.md`
(Decisions; slices 2, 4, 5), `docs/plans/encounters.md` (Decisions: sleep and the alarm), ADR
0002 (commands), ADR 0004 (blueprints), ADR 0005 (streams), ADR 0006 (time), ADR 0007 (sight),
ADR 0024 (techniques), ADR 0030 (intents) and `game/CLAUDE.md` (`ai.rs`, `sleep.rs`,
`technique.rs`, `command.rs`).

## Goal

The GDD's first rule of fights: the obvious move is sometimes wrong and you can see why. The owner
found three hostile behaviours in live play that are always the same move, so the player never
has to read them:

1. "Goblins always shove you if they can, even when it brings no tactical advantage. This gives
   ranged attackers an advantage." A shove that drives an archer two tiles off is a free gift of
   range.
2. "Fleeing enemies feel awkward and act inorganically where vision is lost and gained
   repeatedly (door, grass)."
3. "Closing doors is currently useless: you close the door, the enemy opens it, nothing is gained
   or lost on either side."

Once built, a goblin's shove means something about the ground (an edge, a wall at your back, a
doorway you hold), a broken goblin runs somewhere and then does something you can plan around,
and a door is worth a turn to close.

## Decisions

- [decision] **Why goblins always shove.** `ai::technique_at` returns the first technique that fits (a spender first into an opening), and `ai::plan` performs any technique that fits before it bumps. Shove (`data/entities/Shove.ron`, on `Goblin`) fits whenever it is recharged, so it is chosen every 4 turns whatever the ground.
- [decision] **A technique is weighed against the bump.** `technique_at` gives each fitting technique a worth and returns the best one whose worth is above the bump's (0), ties in learned order; with none, `plan` bumps. Worths, in one function in `ai.rs`:
  - a spender into an open foe: 2 (as today, it goes first);
  - a technique with no `Shove` rider: 1 (today's behaviour for `Trip`, `HeavySwing`, `Snipe`,
    which this plan does not touch);
  - a technique with a `Shove` rider: the shove's worth, read from where the foe would land.
- [decision] **Where a shove lands is one function.** `technique::shove_landing(state, pusher, target, tiles) -> Landing { at, ends }` with `ends` one of `Drop(Tile)`, `Stopped` (a wall, a closed door or a creature), `Free`. The rider's `shove` applies it and `ai` scores it, so the forecast and the shove agree as `footprint` makes aim and cast agree.
- [decision] **A shove's worth** (higher wins; the bump is 0):
  - into a drop (chasm or deep water): 3. A kill, or the player a floor down or a turn lost.
  - onto a tile a telegraph of the shover's side will strike (`Telegraph.tiles`; the brute's
    swing): 2.
  - `Stopped`, and one of the shover's side (the shover included) stands beside where the foe
    ends up: 1. The opening is spent by someone; a foe stopped alone two tiles off is not.
  - breaks a hold: the foe stands on a tile with at most two open neighbours (a doorway or a
    corridor, the rule `Spot::Den` uses) and lands on one with more, while another of the
    shover's side perceives the foe: 1. Not against a ranged foe.
  - anything else: −1, so the bump wins. Across open floor a shove only opens range.
  A **ranged foe** can strike from beyond reach 1 now: `ranged::ready_fire` succeeds, or a spell
  it holds passes `spell::ready_cast`. The rule for every foe, player or creature: a shove never
  opens range for nothing.
- [decision] **Why fleeing flickers.** In `ai::plan` the flee is a branch under `nearest_enemy`: a shaken creature steps away only while it perceives an enemy. The turn a door or tall grass breaks its sight it falls to the `Quarry` branch and steps back toward where it last saw you, sees you again and turns to flee again; the intent flips between "fleeing" and "searching" with it. It is re-decided from sight every turn and remembers nothing.
- [decision] **A flee is a remembered state.** `Fleeing { chased: Tick, toward: Option<(i32, i32)> }` is saved and not declared by blueprints. It begins (`Command::Break`) when a creature with `Morale` is shaken and perceives an enemy or has a quarry. While it lasts, `plan` steps away from the nearest enemy it perceives, else away from its quarry, never toward either; `notice` keeps a fleer's quarry (it is what it runs from). `ai::threatens` reads `Fleeing`, not health.
- [decision] **It ends three ways, each checked before the fleer acts** (`ai::morale`, queued by `time::next_command` after `notice`, like `route`):
  - **Calm.** Each turn the fleer perceives an enemy, `Command::Chased` stamps `chased = now`.
    Once `now ≥ chased + Morale.calm`, `Command::Steady` removes `Fleeing` and adds `Steadied`:
    it goes back to hunting its quarry. Timestamps, never a countdown (ADR 0006); no timer is
    needed, since nothing about a fleer matters until it acts.
  - **Cornered: a last stand.** No step gets farther from an adjacent enemy it perceives:
    `Command::Stand` removes `Fleeing`, adds `Steadied` and applies `LastStand` (an effect
    blueprint with `Desperate { hit_bp }`, an `AttackOdds` handler for its holder's blows, named
    "desperate" in the odds). It then fights as any hostile does.
  - **A rally** (creatures with `Rallies`, below).
- [decision] **Steadied, morale partly back.** A `Steadied` creature is shaken only below `Morale.again_below` (lower than `flee_below`), so it can break a second time, later. `Morale` becomes `Morale(flee_below, again_below, calm)`.
- [decision] **A rally runs for kin.** At the break a creature with `Rallies` picks `toward`: the nearest creature of its side (awake or dozing, not fleeing) by walking distance over ways (`ai::reach`) within `RALLY_RADIUS` (16), counted only if it is nearer the fleer than the fleer's threat is (Chebyshev), so it never runs past you to reach them. It steps toward `toward` by `path_step`, unless that step ends beside an enemy it perceives; then it steps away instead. A dozer of its side wakes when a fleer passes within its `Sleeps.hears` (`sleep::stir` counts a fleeing ally as it counts an enemy). Within 2 tiles of `toward`, `Command::Rally` raises the alarm (`sleep::alarm`: dozers within `ALARM_RADIUS` wake, "The goblin shouts!"), hands its quarry to every awake ally within `ALARM_RADIUS` that has none (`Command::Notice`), and steadies it. With no ally to run to it flees plainly.
- [decision] **A stumble is the fallback, and both are data.** `Stumbles { chance_bp }`: a fleer's step rolls on the combat stream; a stumble keeps it in place and off balance ("The goblin stumbles."), so a chaser catches it with an opening to spend. The roll happens in the move's applier, never in `decide`, and only for a fleer with the part, so seeded worlds without it are unchanged. Content starts with `Rallies` on `Goblin` and no `Stumbles`. Slice 6 benches both; if rallying makes floors measurably harder, the plan says so and the owner picks.
- [decision] **Why doors do nothing.** Opening is already a full turn (`command::open_door`; the move into the door is the turn) and closing is one too (`cost::CLOSE`), so a pursuer pays back exactly what the closer paid. A closed door already breaks sight and the hunter already walks to its quarry, but it reaches the door, opens it and sees you again. Everyone can open every door.
- [decision] **Hands open doors.** A creature opens a closed door only if its `Body` has a `Hand`; no new part, since anatomy is already data (the player, goblins: yes; rats, the spirit wolf and the phase creatures, which have no `Body`: no). For a creature without hands a closed door is a wall: `ai::passable`, `step_toward`, `step_away`, `path_step` and `reach` take the actor, and `try_move` treats the door as a wall for it. A beast whose quarry is behind a closed door can get no closer and forgets it (`notice`, as now). The GDD's "can be closed behind you" then means a swarm or a wolf is left behind.
- [decision] **Opening costs more than closing.** `cost::OPEN_DOOR` is one and a half turns, for everyone; closing stays one. A pursuer that opens a door you closed has lost half a turn on you each time. The intent says it: `IntentKind::OpensDoor` ("opens the door"), from a `Plan::Open(Dir)` that `decide` turns into the same `TryMove`.
- [decision] **Caught in the doorway.** A creature that opens a closed door with an awake enemy beside the door tile, one it did not perceive before the door opened, ends off balance (`effect::unbalance`; "The goblin is caught in the doorway."). It cuts both ways: wait beside a door a goblin is shown opening and spend the opening; open a door blind and a goblin on the far side gets it. Dozers don't count, so the castle's sleepers by doors stay an ambush for the player. This is the GDD's "openings are the currency" given a door; drop slice 9 if the owner would rather doors only break sight and hold a chokepoint (Open questions).
- [decision] **Archers.** The rule "a shove never opens range for nothing" is what protects a player archer; the `ranged` plan, written alongside, may want the same "ranged foe" test (`ai::ranged_foe`) and should reuse it. `GoblinArcher` inherits `Goblin`'s `Morale` and `Rallies`, so archers flee and rally too. This plan designs nothing about shooting. Both plans add branches to `ai::plan` (`ranged`: taking cover; this one: fleeing, opening doors): each touches only its own branches, and whichever lands second rebases onto the other. A boulder (`ranged`) stops a shove like a wall, so `shove_landing` reports it `Stopped` with no change here.
- [decision] **The bench reports, the owner tunes.** Slices 1, 4, 6, 7, 8 and 9 run `cargo balance` and commit `bench/report.*` with what moved in the slice's as-built note. Numbers in content (`calm`, `again_below`, `LastStand`'s bonus, `OPEN_DOOR`) are first guesses.

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, and is marked done here
first.

### 1. Shoves that earn their turn — done (development)

- Add `technique::shove_landing` and `Landing { at, ends }` (Decisions); make the `Shove`
  rider's `shove` apply it, with no change in what a shove does. Why: the AI scores the same
  landing the rider makes.
- Add `ai::ranged_foe(state, foe) -> bool` and a worth function for a technique at a foe, with
  the worths in Decisions; make `technique_at` return the best technique whose worth is above 0.
- If a goblin's technique test assumed it always shoves, give it ground where the shove is worth
  it rather than changing the assertion.
- Test with blueprints of the test's own on `map::tests::room`: on open floor a goblin bumps;
  beside a chasm it shoves; with the player's back to a wall it shoves only when it stays beside
  them or an ally stands beside the landing; a player holding a ready bow is bumped, not shoved
  across open floor; a player in a corridor with a second goblin behind the first is shoved out;
  a shove onto a tile its brute's telegraph covers is taken; the intent matches the choice
  ("shoves you" against "strikes you").
- Run `cargo balance`; write what moved (shove counts, goblin kills, the careful builds, which
  hold chokepoints) in an as-built line.

Done when: the tests pass, `scripts/check.sh --changed` is green, the bench report is
committed with the slice, the slice is marked done and committed.

As built: goblins bump instead of shoving across open floor. Bench: damage taken in the adjacent-doll
fights rose about 11% (a sabre 2.05 to 2.28; bow dancer 0.97 to 1.85 and archer 0.22 to 0.39, since
a bump no longer opens range); burst and sustained damage rose with it (a shove spent a turn at -50%
damage). Floor bot, Caves: pit fighter reaching floor 3 now 30% and duelist 5% (both were off target
before too); keypresses per floor fell for most builds (hedge mage 99 to 92, wanderer 138 to 92).
The report holds no shove counts.

### 2. A flee is remembered — done (development)

- Add `Fleeing { chased, toward }` (saved, not blueprint-declared; `toward` stays `None` until
  slice 4) and the `Steadied` marker; extend `Morale` to `(flee_below, again_below, calm)` and
  give `Goblin.ron` and `Rat.ron` values; bump `SAVE_VERSION`; refresh `fixtures/data/` with
  `scripts/fixtures.sh`.
- Add `ai::morale(state, actor) -> Option<Command>` and `Command::{Break, Chased, Steady}`
  (Decisions), queued in `time::next_command` after `notice`. Price them as consequences in
  `cost::of` (free).
- Make `plan` read `Fleeing` before `nearest_enemy`: step away from the nearest perceived enemy,
  else from the quarry. Keep today's "fights when cornered" until slice 3.
- Make `notice` keep a fleer's quarry, and `threatens` read `Fleeing`. Make `shaken` use
  `again_below` for a `Steadied` creature.
- Log "The goblin runs." on a break and "The goblin steadies." on calm, when in view; add both
  to `docs/words.md` under a new "Hostiles" table.
- Test: a fleer that loses sight through a door and through grass keeps stepping away the next
  turns (the flicker); its intent stays "fleeing"; it steadies after `calm` unseen and walks
  back to its quarry; being seen re-stamps `chased`; a steadied goblin breaks again only below
  `again_below`; the save round trip. Add the property "a `Fleeing` creature never ends a step
  nearer its quarry" to `properties.rs`, and keep its intent check passing.

Done when: the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 3. The last stand — done (development)

- Add `Desperate { hit_bp }` (blueprint part) with an `AttackOdds` handler for its holder's
  blows, a reason named "desperate" and a priority in `prio.rs`; add
  `data/entities/LastStand.ron`, an effect with a duration and `Desperate`; bump
  `SAVE_VERSION` if the save format changed.
- Add `Command::Stand`: a fleer with no step farther from an adjacent enemy it perceives drops
  `Fleeing`, gains `Steadied` and `LastStand`; log "The goblin turns on you." (or "on the
  rat"), in the word list.
- Test: a cornered fleer stands and its odds name "desperate", in the preview too; a fleer with
  a way out keeps running; a fleer cornered with no enemy adjacent waits.

Done when: the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 4. The rally — done (development)

- Add `Rallies` (blueprint marker) to `Goblin.ron`; at a break, set `Fleeing.toward` as
  Decisions says, with `RALLY_RADIUS` beside `ALARM_RADIUS`.
- Make `plan` step a rallying fleer toward `toward` (away instead when the step would end beside
  a perceived enemy); add `IntentKind::Rallying` and its words in `front`'s text ("running for
  help"), in the word list.
- Make `sleep::stir` wake a dozer for a fleeing ally within its `hears`.
- Add `Command::Rally`: alarm, hand the quarry to awake allies within `ALARM_RADIUS` that have
  none, steady the fleer.
- Test: a fleer with an ally behind it runs to it, wakes a dozer it passes, and on arrival the
  ally hunts the quarry; an ally beyond the threat is not chosen; with none it flees plainly; a
  roamer handed a quarry leaves its route; the intent reads "running for help"; same state,
  same `toward`.
- Run `cargo balance` and write what moved.

Done when: the tests pass, `scripts/check.sh --changed` is green, the bench report is committed
with the slice, the slice is marked done and committed.

As built: `Rallies` is on `Goblin`, so its kin (archer, shaman, brute) rally too; `RALLY_RADIUS`
is in `sleep.rs`. The last stand is silent (a `Quiet` effect marker on `LastStand.ron`): "turns on
you" already says it. Bench, floor bot, Caves: runs reaching floor 6 moved within what 20 seeds
allow for most builds (hedge mage 10 to 13, wanderer 1 to 0, fletcher 2 to 2), deaths by goblin
about level (pit fighter 13 to 14, duelist 14 to 13). Castle moved more (wanderer 8 to 1 reaching
floor 6, hedge mage 15 to 19, fletcher 10 to 8); slice 6 reads whether that is rallying or noise.
Keypresses per floor moved by single digits.

### 5. The stumble — done (development)

- Add `Stumbles { chance_bp }` (blueprint part); in the move applier, a `Fleeing` mover with it
  rolls on the combat stream: a stumble keeps it in place and unbalances it (`effect::unbalance`),
  logging "The goblin stumbles." (word list). Why: only the applier may roll; `decide` stays pure.
- Put it on no content blueprint. Why: slice 6 decides; the bench must not move here.
- Test with a sure roll and a sure miss of the test's own: the stumbler stays and reels; a
  creature without the part never draws (the combat stream is where it was).

Done when: the tests pass, `scripts/check.sh --changed` is green, `cargo balance --check`
passes, the slice is marked done and committed.

### 6. Rally or stumble, measured — done (development)

- Run `cargo balance` with content as committed (goblins rally). Then, in the tree only, take
  `Rallies` off `Goblin.ron`, give it `Stumbles(chance_bp: 2500)`, run it again, and restore.
- Add a `## Bench, as built` section to this plan: floors reached, deaths and their causes,
  keypresses a floor, for both, per dive; say plainly whether rallying makes floors measurably
  harder (a build's floor-6 rate or deaths per floor moving by more than the seed noise the
  report shows).
- If rallying makes floors measurably harder, add the choice to this plan's `## Open questions`
  with both numbers; keep rallying in content until the owner picks.
- Commit the report of the committed content only.

Done when: the section is written, the report is committed, the slice is marked done and
committed.

### 7. Hands open doors — done (development)

- Add `ai::opens_doors(world, actor)`: its `Body` has a `Hand`.
- Thread the actor through `passable`, `step_toward`, `step_away`, `path_step` and `reach` so a
  closed door is a wall for a creature without hands; make `try_move` treat it as one too.
  Why: one rule for every step it might take, the route and the flee included.
- Test: a rat with a quarry behind a closed door does not open it and forgets the quarry; a
  goblin opens it; a roaming rat's route never crosses a closed door; a rat flees through an
  open door but not a closed one; the player still opens doors.
- Run `cargo balance` (the Castle's phase creatures meet doors) and write what moved.

Done when: the tests pass, `scripts/check.sh --changed` is green, the bench report is committed
with the slice, the slice is marked done and committed.

As built: `ai::opens_doors(world, actor)` reads `Body`; `ai::way` is the one door-aware walk check (`passable` and `reach` use it); `try_move` bumps a closed door as a wall for a handless mover. Tests build a hand with `testkit::hands()`. Bench: nothing moved against `bench/report.md`, so no report change.

### 8. Opening costs more, and is forecast — done (development)

- Add `cost::OPEN_DOOR` (one and a half turns) and charge it when a move opens a door, the way a
  rubble step is charged more.
- Add `Plan::Open(Dir)` for a step into a closed door, `IntentKind::OpensDoor` and its words in
  `front` ("opens the door"), in the word list; extend `properties.rs`' intent check with it.
- Test: opening costs `OPEN_DOOR` and closing `CLOSE`, for the player and a goblin; a goblin
  about to open a door says so; a goblin chasing through a door the player closed arrives a half
  turn later than one through an open doorway.
- Run `cargo balance` and write what moved.

Done when: the tests pass, `scripts/check.sh --changed` is green, the bench report is committed
with the slice, the slice is marked done and committed.

As built: `cost::OPEN_DOOR` is `STANDARD + STANDARD / 2`; `ai::opens_a_door` is the one test (cost and forecast); `plan` wraps `branches` and turns a non-follow `Step` into a closed door into `Plan::Open`, so a flee or a route through a door also says "opens the door". Bench, Castle only (the Caves have no doors): off-target numbers 41 to 42; duelist keypresses per floor 46 to 37, pit fighter 66 to 64, wanderer 60 to 67, fletcher floors to Bow 15 about 115 to 94; Magic 15 for the hedge mage 134 to 135. Moves are inside what 20 seeds allow for.

### 9. Caught in the doorway — done (development)

- In `open_door`, before the door opens, collect the awake enemies of the opener standing
  beside the door tile that it does not perceive (the player: not in `state.visible`); after it
  opens, if any, unbalance the opener and log "The goblin is caught in the doorway." (word list).
- Test: a goblin opening onto the player waiting beside the door reels; the player opening onto
  an awake goblin reels; onto a dozer, no; an enemy already seen through an open side, no; a
  lunge spends it.
- Run `cargo balance` and write what moved.

Done when: the tests pass, `scripts/check.sh --changed` is green, the bench report is committed
with the slice, the slice is marked done and committed.

As built: `command::ambushers` finds them (the player's test is `state.visible`, a creature's is `ai::perceives`); the log line is only for an opener the player sees. A lunge spending the opening is not re-tested here: the caught opener carries the same `OffBalance` effect `testkit::open` makes, whose spending `technique.rs` already tests. Bench (Castle): off-target numbers 42 to 41; fletcher reaching floor 6 12 to 9 of 20, wanderer (careful) 1 to 2, fletcher keypresses per floor 59 to 57; deaths by goblin about level. Inside what 20 seeds allow for; the owner may read it as a small hardening of the Castle for builds that open doors blind.

Also found: a dozer a rally's alarm wakes is handed the quarry (`a_dozer_the_alarm_wakes_is_handed_the_quarry`), because `rally`'s ally query's `.without::<(&Dead, &Dozing, &Fleeing, &Quarry)>()` excludes only what has all four (hecs), not any; that query also hands it to dead, fleeing and already-hunting allies. Left as is: not part of this slice.

### 10. The GDD and the proof — done (mechanical)

- In `docs/gdd.md`: Fights, "Retreat works": a **Now:** line saying hostiles flee as a state
  that ends in a last stand, a rally or calm, and opening a door costs more than closing; Fights,
  "Openings are the currency": add being caught in a doorway to the Now list (if slice 9 was
  built); Creatures and encounters, "Memory and morale": one sentence on running for help;
  Terrain, Door: "Breaks sight; makes a chokepoint; can be closed behind you, and what has no
  hands cannot open it".
- Mark this plan done.

Done when: `scripts/check.sh full` is green, the plan's status is done, and it is committed.

## Bench, as built

Floor bot, 20 seeds a dive, summed over a dungeon's eight to twelve dives (Caves 240 runs, Castle
160, Caves in the Embers 160); the same code, content as committed (goblins `Rallies`) against
goblins with `Stumbles(chance_bp: 2500)` and no `Rallies`, and the report before slice 4 for
reference ("none": flee plainly). The seed noise the report shows is large: one build's floor-6
count swings by 5 to 10 runs between neighbouring runs of the same content.

| | none (slice 3) | rally | stumble |
| --- | --- | --- | --- |
| Caves, floor 6 reached | 26 | 38 | 31 |
| Caves, deaths | 189 | 184 | 191 |
| Caves, keypresses a floor | n/a | 97 | 102 |
| Castle, floor 6 reached | 36 | 35 | 42 |
| Castle, deaths | 115 | 126 | 116 |
| Castle, keypresses a floor | n/a | 50 | 53 |
| Caves in the Embers, deaths | n/a | 146 | 143 |

Deaths are mostly goblins (and the brute, shaman, ember imp deeper) in every column; none of the
three moves the cause. Pit fighter and duelist reach floor 6 in none of them; the hedge mage does
in most (Castle 19 and 17 of 20), the wanderer and fletcher in a few.

Rallying does not make floors measurably harder: every move is inside the noise and the signs
disagree (Caves easier, Castle level, Castle deaths up by 11 of 160 while floors reached stay
level). Nothing is added to Open questions; goblins keep `Rallies`, `Stumbles` stays in data on no
blueprint. `Morale` numbers (Goblin 25/13/1000, Rat) are unchanged. A bench reading of whether
rallying plays well (does it wake a den, does it feel organic) is not something these numbers
show; a human playtest is.

## Out of scope

- Ranged combat and the archer's ground (the `ranged` plan).
- Doors in the Caves, the 0.0 floor: its generator digs none, so slices 7–9 change the Castle
  until a plan puts doors there.
- A beast scratching at a door it cannot open, heard through it; a fleer closing a door behind
  it; hostiles closing doors at all.
- Searching round the last seen spot after reaching it (a hunter still forgets on arrival).
- A smarter floor bot that closes doors or chases fleers well; the bench measures the naive and
  careful bots as they are.
- Tuning: the bench reports, the owner decides.

## Connections

**Reads**
- health: a break is health below `Morale.flee_below` (`again_below` once `Steadied`), read in
  `ai::shaken` *(planned: slice 2)*.
- techniques: a shove's worth is read from `technique::shove_landing` and the shover's side's
  `Telegraph.tiles` in `ai::technique_at` *(planned: slice 1)*.
- dives: doors, chasms and deep water are the tiles a shove's landing and a beast's way read
  (`Tile::is_drop`, `Tile::Door` in `ai::passable`) *(planned: slices 1, 7)*.
- encounters: a rally wakes `Dozing` allies through `sleep::stir` and `sleep::alarm` *(planned:
  slice 4)*.

**Read by**
- combat: `Desperate` adds to a last-stander's `AttackOdds`; a stumble and being caught in a
  doorway put `OffBalance` on the creature, which every attacker's odds read *(planned: slices
  3, 5, 9)*.
- techniques: an opening made by a stumble or a doorway is spent by lunge, vertical slash and
  heavy swing (`Spends`) *(planned: slices 5, 9)*.
- encounters: a rally hands its `Quarry` to allies and wakes sleepers, so one fight draws in the
  next group *(planned: slice 4)*.

## Open questions

Ruled (owner, 2026-11-17): all three as recommended. The Caves having no doors is not a gap.

- **Being caught in a doorway (slice 9).** Recommended: build it; without it a door against
  goblins gains only half a turn. Drop the slice if doors should only break sight and hold a
  chokepoint.
- **Rally or stumble (slice 6).** Recommended: rally, unless the bench shows it makes floors
  measurably harder; then the owner picks, and the other stays in data, off.
- **Hands, not a tag.** Recommended: who opens doors is read from `Body`'s hands, so no new part.
  A tag would let a handless creature open doors (a ghost) or a handed one not (a dull brute); if
  that is wanted, it is a marker part instead.

## Relations
- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[fights]]
- builds_on [[encounters]]
- builds_on [[0002-command-queue]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[0005-rng-streams]]
- builds_on [[0006-time-model]]
- builds_on [[0007-fov-and-ai-sight]]
- builds_on [[0024-techniques]]
- builds_on [[0030-intents]]
- relates_to [[Word list]]
- relates_to [[ranged]]
