---
permalink: roguelike/plans/fair-bench
title: fair-bench
type: plan
status: done
open_slices: 0
---
# Plan: fair-bench — the bench measures trades, not only damage

Summary: Dolls that hit back, shoot and back off, damage taken beside damage dealt, level-10 builds of more archetypes, a dominated-build flag, and a careful floor bot that fights at chokepoints, so the bench report shows which builds are worse at everything and what a group fight costs a player who answers it.
Read first: `docs/plans/balance.md`, `docs/plans/floor-bot.md`, `docs/plans/encounters.md` (Bench, as
built), `docs/gdd.md` (Fights: "Checked by the bench"), `game/src/balance.rs`,
`game/src/balance/floors.rs`, `bench/src/lib.rs`.

## Goal

The bench report ranks builds by damage per turn against dolls that never act, on an open arena.
That hides every trade an archetype can make: range is worth nothing when closing the distance
costs nothing (every build keeps ~97% of its damage starting five tiles away), defense is worth
nothing when nothing hits back, and a group is only "more targets" for the three builds with area
attacks. So at equal skill level the sabre build beats every other archetype in every scenario, and
the report can't say whether that is a lead or dominance. The floor bot only bumps, so encounters
(groups) read as 10–13 turn fights with no way to tell how much an answer, such as a chokepoint,
would save.

After this plan the bench report shows, for each build: what it deals and what it takes in
scenarios where the dolls fight back; whether another build at the same cost is at least as good
everywhere; and, for a few builds, a careful twin that withdraws to a chokepoint, so the vision's
check "the naive build loses, the answer wins" has numbers. Tuning stays the owner's; this plan
changes no content numbers outside the bench's own dolls and builds.

## Decisions

- [decision] **Acting dolls are creatures that can't die.** A new doll blueprint inherits a real creature (`Goblin`, `GoblinArcher`) for its weapon, `Speed` and AI, and overrides `Health` to the inert `Doll`'s pool and drops its `Morale`, so it fights the whole window and never flees. `simulate`'s end condition (no doll left) and `dealt` stay as they are.
- [decision] **The build can't die in a scenario either.** `dress` raises the build's `Health` pool to the doll's for scenario runs (not dives), so a run lasts its window and `Run.health` (already recorded) becomes damage taken. Staying power (Toughness, Recovery, the rest budget) is measured by dives, where death is real; scenarios measure the trade per turn.
- [decision] **`taken` is a column of every scenario table**, per 100 ticks like `sustained`, sustained window only. Inert-doll scenarios read 0.00; one table form beats a second table per scenario. Adding it moves every scenario row once; the slice notes that, not a balance change.
- [decision] **New scenarios**, in `bench/scenarios.ron`: one sparring doll adjacent (melee, hits back); three sparring dolls round you (the outnumbered rule applies to the build); one archer doll five tiles away (stands and shoots: closing costs); one skirmisher doll five tiles away (backs off and shoots, as `GoblinArcher` does). The inert scenarios stay, so old numbers keep their meaning.
- [decision] **Builds name what they extend.** `Build.extends: Option<String>` (a build name): `tri-sword` extends `sabre`, `sabre (10)` extends `sabre`, a veteran extends its level-10 build, a careful twin its naive build. A build and what it extends (transitively) are never compared for dominance: tri-sword beating sabre is investment, not dominance.
- [decision] **Dominance** is checked among peers: builds with `xp > 0` within a factor of two of each other's XP (the "against peers" rule in `standing`), and the 0-XP starting builds among themselves. A dominates B when, in every scenario, A's sustained mean is ≥ B's and A's `taken` ≤ B's, and in at least one A is better by `DOMINANCE` (5%) or more. The margin keeps two near-equal builds from flagging on noise. A new `## Dominated` table lists `build | dominated by`; an empty one says "none".
- [decision] **Level-10 builds for three more archetypes**: `fencer (10)`, `archer (10)`, `arcanist (10)`, copies of their level-5 builds with every skill at 10 and `extends` set. Only their skills change: techniques, spells and styles that unlock later are a content question, out of scope.
- [decision] **The careful bot is a build field, not a second bot.** `Build.tactics: Vec<Tactic>`, empty for every existing build, so the naive bot stays the vision's naive player. `Tactic::Chokepoint`: when two or more hostiles that `ai::threatens` are within 4 tiles, and `combat::outnumbered` for the player would be 1 or more where it stands, move to the nearest tile within 6 moves that has at most two walkable neighbours (8-way; a corridor or a doorway) and whose path never passes next to a hostile; fight from there with the build's policy until no hostile threatens. With no such tile, fight as the naive bot. A corridor holds the outnumbered rule to at most one extra foe, which is the whole answer the vision names for groups.
- [decision] Careful twins: `pit fighter (careful)`, `duelist (careful)`, `wanderer (careful)`: the starting builds the encounters made worst, each extending its naive build with `tactics: [Chokepoint]`. Their dive rows beside the naive ones are the naive-versus-answer numbers.

## Slices

Two tracks can run at once, each in its own worktree: dolls (1 → 2) and builds (3). Slice 4 needs
all three; slice 5 needs only 3 and can run beside 4. Land each by rebase; on a `bench/report.md`
conflict, rebase then rerun `cargo balance`.

### 1. Dolls that hit back — done

- Add `data/entities/SparringDoll.ron`: inherits `Goblin`; `Health` as `Doll.ron`'s; no `Morale`.
  If a child blueprint can't drop a parent's part, give it a `Morale` that never breaks and say so
  in the agent report.
  Why: a doll that flees or dies ends `simulate` early and skews the window.
- In `dress`, for scenario runs only, raise the build's `Health` pool to the doll's.
  Why: dives must keep real death; check `floors.rs` calls a path that doesn't get this.
- Add `taken` (sustained window, per 100 ticks, from `Run.health`) to `Row` and every scenario
  table, and to `report.json`.
- Add scenarios "One sparring doll, adjacent" and "Three sparring dolls round you" to
  `bench/scenarios.ron`.
- If the three sparring dolls don't all reach the build in the first turns, place them at the
  three tiles adjacent on one side rather than adding AI code.
- Test in `balance.rs`: a sparring doll's scenario gives `taken > 0` and the build is alive at the
  window's end; an inert doll's gives `taken == 0`. Assert no numbers beyond that.
- Run `cargo balance`; commit the bench report.

Done when: both scenarios are tables with a `taken` column in `bench/report.md`, the tests pass,
`scripts/check.sh` is green, the slice is marked done and committed.

### 2. Dolls that shoot and back off — done

- Add `data/entities/ArcherDoll.ron` (inherits `GoblinArcher`, stands its ground: no backing off)
  and `SkirmisherDoll.ron` (inherits `GoblinArcher` as it is: backs off and shoots); both with the
  doll's `Health`, no `Morale`, and enough arrows for the sustained window.
  Why: an archer that runs dry turns into a melee doll halfway and the scenario measures two
  things.
- If standing its ground needs a new part, stop and report it as `Open:` instead of adding AI code.
- Add scenarios "One archer doll, five tiles away" and "One skirmisher doll, five tiles away".
- Test: in the archer doll's scenario a melee build takes damage before its first blow lands.
- Run `cargo balance`; commit the bench report.

Done when: both scenarios are in `bench/report.md` with nonzero `taken` for melee builds,
`scripts/check.sh` is green, the slice is marked done and committed.

### 3. Builds that say what they extend; level-10 archetypes — done

- Add `extends: Option<String>` to `Build`; `bench::load` rejects a name that is no build and a
  cycle.
- Set `extends` on `tri-sword`, `cleaver`, `fencing lunger`, the `(10)` builds and the veterans
  (read each build's `note` for what it is built from).
- Add `bench/builds/fencer10.ron`, `archer10.ron`, `arcanist10.ron`: their level-5 build with every
  skill at 10, `extends` the level-5 build.
- Test: `load` rejects an unknown `extends` and a cycle.
- Run `cargo balance`; commit the bench report.

Done when: the three builds are rows of every table, the tests pass, `scripts/check.sh` is green,
the slice is marked done and committed.

### 4. Dominated builds — done

- Add `DOMINANCE` (0.05) beside `OUTLIER` in `bench/src/lib.rs`, and a `dominated` function over
  every scenario's rows by the rule in Decisions; peers as in `standing`, 0-XP builds among
  themselves, pairs related by `extends` skipped.
- Add the `## Dominated` table after "What it costs", and the same list to `report.json`.
- Unit test on hand-made rows: dominance found; not found when one scenario favours B; not found
  inside the margin; not found between a build and what it extends.
- Run `cargo balance`; commit the bench report; list the dominated pairs in the agent report.

Done when: the table is in `bench/report.md`, the tests pass, `scripts/check.sh` is green, the
slice is marked done and committed.

### 5. The careful bot — done

- Add `tactics: Vec<Tactic>` (default empty) to `Build` and `Tactic::Chokepoint` in
  `game/src/balance.rs`.
- In `floors.rs`, before `act`, if the build has `Chokepoint`, apply the rule in Decisions: find
  the tile, move there, then fight with the policy.
  Why: a corridor caps the outnumbered rule; the bot proves whether that answers a group.
- If no tile qualifies or the path is blocked, fall back to the naive behaviour that turn.
- Add `pit fighter (careful)`, `duelist (careful)`, `wanderer (careful)` (`extends` the naive
  build, `tactics: [Chokepoint]`).
- Test on a hand-built map (a room opening into a corridor, two hostiles): the careful bot ends its
  first moves in the corridor; a naive build doesn't. Assert positions, not numbers.
- Run `cargo balance`; commit the bench report; in the agent report give the careful twins'
  Caves rows beside the naive ones (fight length, HP lost, runs reaching floor 3).

Done when: the careful twins are dive rows in `bench/report.md`, the tests pass, `scripts/check.sh`
is green, the slice is marked done and committed.

## Out of scope

- Tuning any number in `data/` (weapons, styles, creatures, `Sleeps`); the bench reports, the
  owner decides.
- Group answers in the game (morale breaking when a leader dies, an alarm that can be interrupted,
  pulling one member): the next plan, read against this one's numbers.
- Weaknesses for styles; level-10 techniques, spells or styles for the new level-10 builds.
- Kiting, retreating up stairs or resting on purpose for the careful bot.
- Targets in `bench/targets.ron` for `taken` or dominance.

Exempt: tooling; the bench measures game systems and builds none.

## Relations
- part_of [[Plans]]
- builds_on [[balance]]
- builds_on [[floor-bot]]
- builds_on [[encounters]]
- builds_on [[gdd]]
- relates_to [[bench-cli]]
- relates_to [[fights]]
