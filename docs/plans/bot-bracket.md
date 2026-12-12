---
permalink: roguelike/plans/bot-bracket
title: bot-bracket
type: plan
status: open
open_slices: 1
---

# Plan: bot-bracket (naive, careful and competent bots, calibrated against real play)

Summary: The floor bot becomes a bracket of tiers (the naive floor, the careful twin and a competent player that equips, closes on shooters, flees to heal and keeps its arrows), level-N dive builds become "after N dives" builds dressed from measured XP, the owner's real floors are recorded, and the report never mixes the tiers.

Read first: `docs/plans/floor-bot.md`, `docs/plans/fair-bench.md` (the careful bot),
`docs/plans/rest.md` (slice 3, the bot rests), `docs/plans/calibration.md`,
`docs/plans/balance-stats.md`, `docs/plans/opportunity.md`, `game/src/balance/floors.rs`,
`bench/src/lib.rs`.

## Goal

The 2026-11-28 report reads the naive bot's numbers as if they were play: the owner reaches floor
3 with any build while the bot has pit fighter at 0% and duelist at 5%, it presses 18–107 keys a
floor against a 150–300 target, and luck is 93% of health lost in Caves. The naive bot is right as
a **floor** (what bumping gets you); what the bench lacks is an estimate of **play** and a measure
of how far each is from the owner. Separately, "sabre @10" is a build play cannot produce:
Toughness trains by being hurt, so no one reaches sabre 10 without it, and the report's worst
melee finding (hazard ratio ~1.2 against 0.17 for the veteran) compares against a fiction.

## Decisions

- [decision] **Three tiers, one bot** (extends fair-bench's "a build field, not a second bot"):
  - **naive**: today's bot, unchanged: the policy, resting below half, crafting. Resting stays:
    it is one key and every player does it (the floor-bot Goal's "never rests" predates `rest`).
  - **careful**: naive plus `Tactic::Chokepoint`, as built.
  - **competent**: careful plus the tactics below. Calibrated against the owner.
  `Build.tier: Tier` (`Naive` default, `Careful`, `Competent`), checked against `tactics` on load
  (a careful build has `Chokepoint` and nothing else; a competent one has every competent
  tactic), so a row's tier is never guessed from its name.
- [decision] **Competent tactics, in this order** (each a `Tactic` variant, each benched as it lands):
  1. `Equip`: after a pickup, wear an armour piece whose armour beats the slot's, and a weapon
     whose proficiency the build already trains and whose doll damage per turn (from the same
     bench run's doll rows, else the blueprint's average) beats the held one. One keypress each.
  2. `Close`: against a ranged foe (`ai::ranged_foe`) out of reach, sprint toward it when stamina
     allows, else step to the tile that breaks its line (a boulder, a corner) on the way; never
     walk the open line plainly.
  3. `Flee`: in a fight, when health is at or below `FLEE_AT` (35% of max, a constant tuned in
     slice 7) and a threatening hostile is not off balance or fleeing: if an action of the policy
     makes the adjacent foe an opening (trip, push kick, shove) and is ready, take it first (the
     opportunity's clean way out); then path to the nearest explored tile out of every
     threatening hostile's sight, closing a door passed through; then rest as naive does, and
     go back to exploring. After `FLEES_PER_FLOOR` (3) flees on a floor, walk to the stairs down
     if known and descend instead of exploring on.
  4. `Ammo`: a ranged build inside a foe's reach bumps instead of shooting (shooting there
     provokes); below `KEEP_AMMO` (6) missiles it shoots only at ranged foes; after a fight it
     walks to missiles that landed in view before exploring on.
  5. Throwing is never a fallback: a competent melee build's policy has no `Throw` unless the
     build's note says it is a thrower.
- [decision] **The opportunity in the bot** (`docs/plans/opportunity.md`): the naive bot needs no model; the free blow happens to it and for it. `Chokepoint` and `Flee` prefer a first step that leaves no foe's reach; when there is none they take the step and the free blow is counted in the floor's `FloorRun` (`provoked`).
- [decision] **"After N dives" replaces level-N for dive rows** (owner, 2026-11-28): a build no play can reach is never produced. `Build.after: Option<u32>`, a count of dives, with `extends` naming the start build it grows from. Dressing is arithmetic, not play:
  - From the start build's own dives in the same bench run (its tier's, so a competent "after"
    build grows from the competent start build), take mean XP gained **per skill** per floor
    played, over every floor of every run.
  - A dive is `DIVE_FLOORS` floors (the floors to a dungeon's first way-landing, from the `depth`
    plan's data; the bench reads it, never a literal).
  - Each skill gets N × `DIVE_FLOORS` × its per-floor XP, and the level that XP buys
    (`skill::xp_for` inverted); styles and techniques as the start build's.
  - The bench runs start builds first and "after" builds after them; an "after" build whose start
    build is not in the run is an error.
  - `sabre (10)`, `sabre veteran`, `tri-sword (10)` and `tri-sword veteran` leave the dive
    scenarios for `sabre after 10` and `tri-sword after 10` (and their tiers). The doll sweep keeps
    its skill-level axis: it measures a weapon's curve, and the page labels it "skill level
    (dolls)".
  - Per-skill XP per floor is `FloorRun.xp` (`BTreeMap<String, u32>`, already by skill name); no
    new field.
- [decision] **The owner's floors, recorded** (owner: a per-floor log now; replays later replace it): `front` appends one line per floor left to `<saves dir>/floors.csv`: `character,origin,dungeon,phase,depth,keypresses,hp_lost,max_hp,died_to` (`died_to` empty when the floor was left by stairs; a quit mid-floor writes no line). It sits beside `playtime.csv` and, like it, is never in the game's save. Keypresses are `Session::keypresses()`'s, so they count what the bot's count.
- [decision] **Calibration**: `bench --calibrate FILE` (exists, for keypresses an hour) also reads a `floors.csv`: per origin × dungeon, the runs entering each floor, the share surviving it with a Wilson 95% interval, keypresses per floor and health lost per floor. The competent tier is calibrated when its floor-3 survival for each origin the owner has played at least 5 runs of falls inside the owner's interval; slice 7 tunes only `FLEE_AT`, `FLEES_PER_FLOOR` and `KEEP_AMMO` to get there, and says so if it cannot. The keypress target (150–300) is judged against the owner's per-floor keypresses, not the bot's: if the owner's are under 150 too, the target moves (a design change, committed with the reason).
- [decision] **The report never mixes tiers**:
  - Every dive row, table and chart series carries its tier: a column in `report.md`, a field in
    `raw.json`, line style on the page (naive dashed, careful dotted, competent solid, owner as
    points with interval bars).
  - Hazard ratios, the frontier, dominance and luck share are computed **within** a tier; the
    reference build for a hazard ratio is the same tier's.
  - The headline names three numbers per build where they exist: "naive floor", "competent
    estimate", "owner measured (n runs)". A finding about play cites the competent or owner
    number; a naive-only finding says "naive".
  - The owner row appears only when a `floors.csv` is given (`cargo balance --calibrate FILE`);
    without one the page says "no owner runs recorded".

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, and is marked done here
first. Slices 1–3 can run in any order; 4–6 need `opportunity` slice 2 built first, so the bot
plays the rule it will be judged under; 7 needs the owner's recorded floors.

### 1. Tiers on every row — done (development; page styling and headline moved to slice 7)

- `Tier` and `Build.tier` with the load check in Decisions; set `tier: Careful` on the three
  careful builds.
- `raw.json` and `report.md` carry the tier (a `tier` column, last in `floors`, over a top-level
  `tiers` dictionary; `stats.survival.tiers`, `luck.by_tier`); hazard ratios, frontier, dominance
  and luck share grouped by it. The page's tier line styling and the headline wording moved to
  slice 7.
- Tests (bench): a careful build without `Chokepoint` fails to load; dominance is never computed
  between a naive and a careful row.
- `cargo balance`; commit `bench/report.*`.

Done when: tests pass, the committed report has a tier column.

### 2. After N dives — done (development)

- `FloorRun.xp` was already per skill, so no `xp_by_skill` field; `Build.after`; the dressing and run order in Decisions; replace the four
  level-10 dive builds in `bench/builds/` and `bench/dives.ron` with `sabre after 10` and
  `tri-sword after 10`.
- Tests: an "after" build whose start build is missing is a load error; dressing from a hand-made
  set of `FloorRun`s gives the expected levels (written out in the test).
- `cargo balance`; in the agent report: `sabre after 10`'s levels by skill, its XP, its Caves
  floor-4 survival beside the old `sabre (10)` and `sabre veteran` rows.

Done when: tests pass, the report is committed, the page's sweep axis reads "skill level (dolls)".

### 3. The owner's floors — done (development; page rows wait for the tier slices)

- `front`: the `floors.csv` line as in Decisions, written where a floor is left (descent, death);
  beside `saves::record_play`.
- `bench --calibrate FILE`: the floor table with Wilson intervals; `cargo balance --calibrate FILE`
  adds the owner rows to the page.
- Tests (front, on a `Session` over `fixtures/data`): descending writes one line with the floor's
  keypresses; dying writes `died_to`. Bench: a hand-made csv gives the expected survival and
  interval.
- README Controls/Structure: where the file is.

Done when: tests pass; `scripts/check.sh --changed` is green.

### 4. Equip and close — done (development)

- `Tactic::Equip`, `Tactic::Close` as in Decisions; competent twins of the seven origin builds
  (`<name> (competent)`, `extends` the naive one, `tier: Competent`), tactics so far.
- Tests on hand-built maps: a bot that picks up a better armour wears it; against an archer doll
  in the open with a boulder on the way, the bot's path ends behind the boulder or adjacent
  sooner than the naive one. Positions, not numbers.
- `cargo balance`; agent report: the burst window against the skirmisher, naive beside competent.

Done when: tests pass, the report is committed.

### 5. Flee and heal — done (development)

- `Tactic::Flee` as in Decisions, with `FloorRun.provoked` and a `flees` count; added to the
  competent twins.
- Tests: a hurt bot beside a goblin trips first when it can, then leaves its sight and rests; a
  bot with three flees on a floor walks to known stairs and descends.
- `cargo balance`; agent report: competent survival per floor and luck share beside naive.

Done when: tests pass, the report is committed.

### 6. Ammo, and throwing as a choice — done (development)

- `Tactic::Ammo` as in Decisions; remove `Throw` from the competent melee twins' policies
  (none had one: the policy has no `Act::Throw`, so the bot never throws and the "with `Throw`"
  figure does not exist).
- Tests: a ranged bot adjacent to a foe bumps; with 5 arrows it does not shoot a melee goblin;
  after a fight it walks to a landed arrow in view.
- `cargo balance`; agent report: competent melee survival with and without throwing (run the
  twin once with `Throw` kept, by a one-off build, not committed); when fletcher runs out of
  arrows, naive beside competent.

Done when: tests pass, the report is committed.

### 7. Calibrate — open (development)

Needs: none
Scout: `rg -n 'FLEE_AT|FLEES_PER_FLOOR|KEEP_AMMO' game bench`; `scripts/map.sh --sigs bench/src/calibrate.rs`; `rg -n 'died_to|killer' bench/src front/src`
Task: T1
Writes: `bench/src/calibrate.rs`, `bench/src/raw.rs`, `bench/src/main.rs`, `bench/page.html`, `game/src/balance/floors.rs` (`FLEE_AT`, `FLEES_PER_FLOOR`, `KEEP_AMMO` only), `bench/report.md`, `bench/report.json`, `docs/plans/bot-bracket.md` (Decisions)

Gated: the owner has played at least 5 recorded runs of two origins.
- Moved from slice 3: `cargo balance --calibrate FILE` adds the owner rows to the page, as
  tier-tagged series with interval bars (needs slices 1 and 2). The bench's `died_to` is a bare
  noun, the front's is `DeathView.killer` text: normalise before comparing.
- Moved from slice 1: the page draws each tier's series in its line style (naive dashed, careful
  dotted, competent solid, owner as points with interval bars), reading `raw.json`'s `tiers`;
  the report's headline names "naive floor", "competent estimate" and "owner measured (n runs)"
  per build where they exist (Decisions, "The report never mixes tiers").
- `cargo balance --calibrate <saves dir>/floors.csv`; tune `FLEE_AT`, `FLEES_PER_FLOOR`,
  `KEEP_AMMO` only, toward the rule in Decisions; record the chosen values and the owner's n in
  this plan's Decisions.
- `scripts/check.sh full`; `cargo balance`; publish the report with the `balance-report` skill.

Done when: the values are in Decisions, the report is committed and published, and the agent
  report says which origins fall inside the owner's interval and which do not.

## Out of scope

- Consumables (none exist to use), choosing which fights to skip beyond `Flee`, shopping or camp
  choices between dives.
- Replays (Automation step 2): their own plan; they replace `floors.csv` as the owner's record.
- Tuning anything in `data/`: the bench reports, the owner decides.
- The opportunity mechanic itself: `docs/plans/opportunity.md`.

Exempt: the bench's bots and a play log, tools; build no game system.

## Relations
- part_of [[Plans]]
- builds_on [[floor-bot]]
- builds_on [[fair-bench]]
- builds_on [[rest]]
- builds_on [[calibration]]
- builds_on [[balance-stats]]
- builds_on [[sturdiness]]
- relates_to [[opportunity]]
