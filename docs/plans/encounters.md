---
permalink: roguelike/plans/encounters
title: encounters
type: note
status: done
open_slices: 0
---

# Plan: encounters — groups placed on purpose, some of them asleep

Summary: Creatures come in groups set on terrain that matters, and some sleep, so every fight starts with a choice of whether and how to have it.
Read first: `docs/gdd.md` (Fights, Pacing), `docs/plans/fights.md` (the creatures' questions,
terrain, morale, roamers), ADR 0002 (commands), ADR 0005 (streams), ADR 0007 (sight), ADR 0015
(sides) and `game/CLAUDE.md`.

## Goal

Each creature asks one question (`fights.md`), but floors never ask two at once:
`Dungeon.creatures` scatters each kind alone on any free tile (`GameState::populate` → `place`),
so fights come one creature at a time as they wake, and the obvious bump is usually right. The
vision says a telegraph matters "because of what else is true"; that only happens when a brute
stands with an archer, or a shaman behind goblins, or a swarm in its den. The bench agrees: fights
are 5–8 bumps, HP lost per floor is low, and runs still die (one bad meeting, not attrition).

Once this is built, a dungeon's data lists **encounters**: groups of named creatures, each set on
a kind of ground (in grass, behind a door, at a drop's edge, in a dead end), some **asleep**. A
sleeping group can be passed, ambushed or lured; one that wakes raises its fellows. The first
decision of a fight is made before the first blow.

## Decisions

- [decision] **One list: encounters replace inhabitants.** `Dungeon.creatures: Vec<Inhabitant>` becomes `Dungeon.encounters: Vec<Encounter>`. An `Encounter` has `members: Vec<Member>` (`Member { blueprint, count }`) plus the occurrence fields `Inhabitant` has now (`count` groups on its first floor, `per_floor` more below, `from`, `phases`), and `at: Spot` and `asleep: bool` (below). A loner (the scout, a roamer) is an encounter of one; there is no second way to place a creature. Checked at load like inhabitants are (`dungeon::check`: every member a blueprint, at least one member). `balance.rs`'s "worn by the … in …" walks members. Breaking data change: `scripts/fixtures.sh` refreshes `fixtures/data/`.
- [decision] **A group gathers round an anchor.** `populate` places each encounter in list order: an anchor tile drawn on the spawn stream from the candidates its `Spot` allows, at least `CREATURE_MIN_DISTANCE` from the arrival and from earlier anchors' members; then members on the free open tiles nearest the anchor by walking distance (ties in `Dir::ALL` order, no RNG), in the order the data lists them, within `GROUP_RADIUS` (a constant beside `CREATURE_MIN_DISTANCE`). Listing order is the formation: the front line first, the archer or shaman last, so it stands behind. Members that don't fit are dropped, as `place` drops creatures now. Placement changes every seeded world's spawns (spawn stream only; map stream untouched).
- [decision] **Spots read the floor `dive::build` made.** `Spot` is `Open` (any floor tile, as now), `Grass` (anchor in tall grass), `Door` (anchor on floor beside a door, inside a room in the castle), `Edge` (anchor beside a chasm or deep water, `Tile::is_drop`) and `Den` (a dead end: open floor with at most two open neighbours, walked inward). A spot with no candidate on this floor falls back to `Open`, so a dungeon with no doors can still list a `Door` group. Candidates are computed in `dungeon.rs` as pure functions of the map (tested on `map::tests::room`), placement stays in `state.rs`.
- [decision] **Sleep is the creature's, asleep is the encounter's.** A blueprint part `Sleeps { hears: i32, hit_bp: u32 }` says a kind of creature can be caught asleep and how (goblins, rats and brutes; not wisps, hawks or imps, who never rest). `Encounter.asleep` makes its members that have `Sleeps` start with `Dozing`, a marker that is saved but not declared by blueprints (`with_components!`, saved list). `SAVE_VERSION` bumps.
- [decision] **A dozer does nothing until something wakes it.** `ai::notice` and `ai::route` return `None` for a `Dozing` actor and `ai::decide` waits, so it neither remembers, roams nor fights. It wakes (`Command::Wake { actor, harmed }`, which removes `Dozing` and logs "The goblin wakes.") when:
  - it **perceives** an enemy (`ai::perceives`, so grass still hides) within `Sleeps.hears` tiles,
    doubled while that enemy sprints (`sprint::sprinting`): running past sleepers is loud;
  - anything **aimed at it resolves** — a blow (hit or miss), damage, a shove, an effect. Pushed
    from the real resolution only, never from `combat::odds`, `preview_damage` or `aim`;
  - a fellow **raises the alarm**: when a creature's `Notice` first gives it a quarry, every dozer
    on its side within `ALARM_RADIUS` wakes ("The goblin shouts!"). Proximity, not group ids:
    members stand together, and a roamer passing a den wakes it too.
- [decision] **An ambush is the existing opening.** A blow at a `Dozing` target gets `Sleeps.hit_bp` through a handler on `AttackOdds` (priority in `prio.rs`), so the preview shows the better odds and says why ("asleep"). Woken by harm, it starts `OffBalance` (the existing effect blueprint), so the second blow keeps the edge. No new damage rule: the ambush trades through the hit chance like every other opening.
- [decision] **Explore goes round sleepers.** A dozer in view no longer refuses auto-explore and travel (`explore::visible_hostile` skips `Dozing`), but their paths treat every tile within its `hears` as a wall, so a run never wakes it. If that leaves no way, the run stops with "The goblin sleeps in the way." A dozer that wakes is an ordinary hostile in view and stops the run as now.
- [decision] **Seen, not guessed.** Look and the creature list say "asleep" (from a view field, not text built in the frontend); the gui marks a dozer (dimmed glyph and a small `z`, through the `add-ui` recipe), and the tiles a dozer hears are shown while looking at it, like a telegraph's.
- [decision] **The same creatures, arranged.** The first content keeps each dungeon's creatures per floor about where they are now, so the bench's change measures arrangement and sleep, not numbers. Starting groups for the caves (the castle gets its own, behind doors): a goblin pack (goblins, open, some asleep), a war party from floor 4 (a brute before two goblins), an archer post (two goblins before an archer, at an edge), a shaman's circle from floor 5 (goblins before a shaman, in grass), a rat den (a swarm, den, asleep), the scout alone. Phase creatures join as groups of their own. Numbers are the owner's to tune; the bench reports.
- [decision] **The bench reports, the owner tunes.** Each slice that changes placement or content reruns `cargo balance` and commits the report. The naive floor bot bumps what it sees, so it walks up to sleepers and ambushes them; that is the bump's share of the gain, and what an answer build would add stays for the smarter bot.

## Slices

Each slice ends with `scripts/check.sh` green and a commit, and is marked done here first.

Two tracks can run at once, each in its own worktree: placement (1 → 2) and sleep (3 → 4). Sleep
never reads `Encounter`: its tests make dozers with `testkit`, and no content sleeps until slice 5,
so its slices leave the bench report alone. Slice 5 joins them, after both are merged; a conflict
in `docs/MAP.md` is settled by rerunning `scripts/map.sh`.

### 1. Encounters in data — done

- `Encounter`, `Member`, `Spot` (only `Open` for now) in `dungeon.rs`, replacing `Inhabitant`;
  `dungeon::check`; `lib.rs` re-exports; `balance.rs`'s sources walk members.
- `populate` places an encounter round its anchor (walking distance, list order, `GROUP_RADIUS`).
- Caves and Castle rewritten as groups with roughly today's counts; `scripts/fixtures.sh`.
- Tests: same seed same placement; members within the radius and in list order of distance; a
  group too big for its room drops the rest; check rejects an unknown member and an empty group.
- `cargo balance`; commit the report.

### 2. Spots — done

- `Spot::{Grass, Door, Edge, Den}` and their candidate functions in `dungeon.rs`, falling back to
  `Open`.
- Content: the archer post at an edge, the shaman's circle in grass, the rat den in a den, castle
  groups behind doors.
- Tests (on `map::tests::room` with tiles set by hand): each spot's candidates; the fallback.
- `cargo balance`; commit the report.

### 3. Sleep — done

- Add `Sleeps` (blueprint part) and `Dozing` (saved marker); bump `SAVE_VERSION`.
- Add `Command::Wake`, pushed when a dozer perceives an enemy within `hears` (doubled for a
  sprinter), is harmed (blow, damage, shove, effect), or hears the alarm: a first `Notice` within
  `ALARM_RADIUS`. Why: odds and previews never wake, or looking would be an action.
- Make `notice`, `route` and `decide` leave a dozer be.
- Add the `AttackOdds` handler for `Dozing` with its reason; put `OffBalance` on a dozer woken by harm.
- Add to `properties.rs`: a dozer never acts while `Dozing` (an invariant after every turn).
- Test each way to wake and each way not to (grass beyond the next tile, a preview, a creature that
  doesn't `Sleep`); the alarm's radius and side; the odds with and without; the log lines; the save
  round trip.

Done when: those tests pass, `scripts/check.sh` is green, and the bench report is unchanged (no
content sleeps yet).

### 4. Seeing sleepers, and exploring round them — done

- Make `explore` and travel skip dozers as threats in view and route round their hearing; add the
  stuck message.
- Add the view field for asleep; show it in look and the creature list; draw the gui marker and the
  hearing tiles while looking (`add-ui`).
- Add a shot of a sleeping group; run `scripts/shots.sh --check`, then `--update`.
- Add a flow test through `front::Session`: explore passes a sleeping group and stops once one wakes.

Done when: the flow test passes, `scripts/shots.sh --check` passes with the new reference committed,
and `scripts/check.sh` is green.

### 5. Asleep in content, and the vision — done

- If slices 1–4 aren't all merged, stop and report. Why: this slice joins both tracks.
- Add `Encounter.asleep`: `populate` starts members that have `Sleeps` `Dozing`; test both cases.
- Mark groups asleep in the caves and the castle; put `Sleeps` on goblins, rats and brutes.
- Run `cargo balance`; commit the report and note what moved (fight length, HP lost, deaths).
- Update `docs/gdd.md` Fights with encounters and sleep as built; update README Controls/Structure
  if they changed.

Done when: `scripts/check.sh` is green, the bench report is committed with what moved named in the
commit, and the vision's Fights section describes sleep as built.

## Out of scope

- Talking and parley, factions, situations (the vision's later answers to "not every fight is
  mandatory").
- Group tactics beyond the alarm: flanking, covering fire, retreating together.
- A general noise system (doors, fights heard across the floor), stealth as a skill.
- Things to decide between fights (caches, vaults, hazards) and new consumables: their own plan.
- Bench scenarios with acting creatures and the smarter floor bot's answer builds.
- Tuning: the bench reports, the owner decides.

## Connections

**Reads**
- dives: spots are read from the tiles `dive::build` lays (grass, doors, `Tile::is_drop`, dead
  ends) in `dungeon.rs`'s candidate functions
- phases: `Encounter.phases` filtered by `phase::current` in `populate`
- ai: a dozer wakes through `ai::perceives` within `Sleeps.hears`, and on a first `Notice` near it

**Read by**
- ai: `notice`, `route` and `decide` leave a `Dozing` actor be
- combat: the `AttackOdds` handler for `Dozing` adds `Sleeps.hit_bp`; waking by harm applies
  `OffBalance`

## Bench, as built

What moved in `bench/report.md` (Caves, 20 seeds; the owner tunes):

- Groups (slices 1–2) are the big shift: fights several foes at once, so fight length in the caves
  rose to ~10–13 (target 3–8) and runs reaching floor 3 fell (duelist 10%, target 60–90%). Goblin
  totals stayed at the old counts to floor 3 (+1 from floor 4, +2 from 5), so the count is not why.
- Sleep (slice 5) shortens floor-1 fights (pit fighter 8.3 → 5.0, sabre and tri-sword ~5.5 → ~3.7)
  since sleepers are hit at better odds, and leaves the all-floor lengths where they were; hedge
  mage's 2.7 → 3.3 is now in range. Deaths moved by ±1 of 20; wanderer's runs reaching floor 3 fell
  to 40%, newly off target.
- `Sleeps` numbers (goblins hear 4, rats 3, `hit_bp` 2000) are first picks, not tuned.

## Relations
- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[fights]]
- builds_on [[0002-command-queue]]
- builds_on [[0005-rng-streams]]
- builds_on [[0007-fov-and-ai-sight]]
- builds_on [[0015-sides-and-summons]]
