---
permalink: roguelike/plans/balance-stats
title: balance-stats
type: plan
status: done
open_slices: 0
---

# Plan: balance-stats — the bench as data for analysis
Summary: A doll sweep over skill levels 1–15 and 200-seed dives write raw rows to `bench/raw.json` with statistics computed from them in Rust, which the balance page draws (survival hazards by cause, strength curves, the XP frontier, luck share, tail risk), and `bench/report.md` shrinks to headlines.
Read first: `docs/plans/balance.md`, `docs/plans/floor-bot.md`, `docs/plans/bench-cli.md`,
`docs/plans/fair-bench.md`, the header of `bench/src/main.rs`, `bench/page.html`, and the
`dataviz` skill before any chart.

## Goal

The bench report is a stack of discrete tables: each build at the one skill level its file names,
50 doll seeds, 20 dive seeds, a mean and a 10–90 spread. That says whether a build is out of line
today; it can't say how a build grows, where and why builds die, how much of a result is luck, or
whether "A beats B" would survive another 200 seeds. This plan makes the bench produce data rather
than verdicts: a **sweep** of every listed build over skill levels 1–15, dives on 200 seeds logged
as raw **checkpoint rows**, and a page that does the statistics. The checked-in bench report keeps
only the headlines a diff should show.

## Decisions

- [decision] **Two runs: an indicator and a report.** The bench serves two uses that want different costs.
  - The **indicator run** is plain `cargo balance` (and `--check`), run during development after a
    change to content, combat, skills or techniques, to catch obvious anomalies and see what moved.
    It stays at today's size and time (~20 s on 10 cores): builds as written, 50 doll seeds, the
    dives at `bench/dives.ron`'s `seeds` (20), no sweep, no raw rows. It writes the committed
    headlines. It is never part of `scripts/check.sh` and never blocks a slice: a moved number is
    mentioned, not failed on (CLAUDE.md, Commands).
  - The **report run** is `cargo balance --full`: the sweep, the dives at `full_seeds` (200, a new
    field in `bench/dives.ron`), `bench/raw.json` with its statistics (~7 min with slice 9's twins). Only the
    `/balance-report` skill runs it (`--full --page FILE`), when the owner asks for a report. It
    writes nothing committed.
  Why: tests take ~100 s and `check.sh full` ~200 s; the bench is an indicator, not a blocker, and
  must not become the slowest thing an agent waits on. The statistics need the seeds; a diff of
  headlines does not.
- [decision] **What is committed.** `bench/report.md` (headlines) and `bench/report.json` (the numbers behind them, which "What moved" and `--check` compare) stay committed. `bench/raw.json` is **not**: it is gitignored and rewritten by every report run. The page embeds it at `--page` time, so the published artifact carries the data.
- [why] `bench/raw.json` stays out of git: it is a few MB, every content change rewrites all of it, a diff of it says nothing, and it is deterministic (ADR 0005), so any checkout regenerates it.
- [decision] **Parallelism is already there.** `bench/src/jobs.rs` `run_all` (bench-cli slice 2) runs one job per run on every core with results in job order. The sweep and the bigger dives add jobs to it; nothing new. Estimated on 10 cores: the sweep ~15 builds × 10 scenarios × 15 levels × 2 windows × 200 seeds ≈ 900k runs at ~0.24 ms ≈ 25 s; dives at 200 seeds ≈ 10× today's ~20 s ≈ 3.5 min. So a report run takes ~4 min, ~7 with the frozen twins; the indicator run is unchanged.
- [decision] **A build is a kit; level is a coordinate of every measurement.** A build file says what the character holds, knows and does; how trained it is comes from the measurement, as a `balance::Level`: `Start` (as written: the file's levels over the origin's, so an origin build is a fresh character) or `At(L)` (every skill the build has above 0, its own and its origin's, set to L, through `Build::at`). Every doll row, dive and raw row is keyed by (build, level).
- [why] Level is a coordinate, not a build: `archer` and `archer (10)` were two builds for one kit, so a dive of each looked like two builds learning, the dominance check and the hazard ratios compared a kit with itself, and every new archetype needed a second file kept in step. As one build at two start levels, the dive asks a real question: do the floors give way to strength? When this plan was written, every build file's skills were at one level (10 at 5, 7 at 10, the rest the origin's), and the five `(10)` files were their base with every skill at 10 and nothing else changed (checked by diff), so nothing is lost.
  - The `(10)` files go. The veterans keep their kit (the sabre's or tri-sword's plus Toughness
    and Recovery) at `Start` 5 and `extends` the base; a dive at `At(10)` measures what they
    measured.
  - The levels each run measures are data. `bench/levels.ron`: `(indicator: [Start, At(10)],
    sweep: (1, 15), sweep_seeds: 200)`. `bench/dives.ron` sets gain `levels: [...]` (default
    `[Start]`); the strong set becomes `levels: [At(10)]` over `sabre`, `tri-sword` and the
    veterans.
  - Rows are named `"<build>"` at `Start` and `"<build> @<L>"` otherwise. Outliers and dominance
    compare builds at the same level only; `extends` still keeps a kit and its variant (tri-sword
    and sabre, careful and naive) from being compared.
- [decision] **The sweep measures every build at `At(1)` … `At(15)`**, keeping its stats, gear, techniques, style and policy, without `Learner` as in `run`.
- [why] The sweep runs every level because one number per point ("this kit at skill L") is what a curve needs.
- [decision] **A level the build can't be dressed at is a gap, not an error.** If a technique or style refuses a low skill, its policy entry falls through as at any refusal and the point is measured; if `dress` itself fails, the cell is recorded missing and the curve shows the gap.
- [decision] **Doll cells are summaries, dive rows are raw.** 900k doll runs as raw rows would be ~15 MB of near-identical numbers; per cell (build, scenario, level, window) the sweep stores `n`, mean, sd, p10/p25/p50/p75/p90 of damage per turn, and mean and p90 of damage taken per turn, computed in Rust with `floors::Spread`. Dives are where seeds diverge, so every dive keeps one row per floor.
- [decision] **A checkpoint is a floor's end** in a dive: the row is taken there, XP cumulative. A run's rows stop at the floor it ended on.
- [decision] **Per-fight numbers come from the game side.** `FloorRun.fights: Vec<u32>` (lengths) becomes `Vec<Fight>` with `Fight { keys: u32, hp_lost: u32 }`, and `FloorRun` gains `hp_low: u32`, the lowest health on the floor.
- [why] Per-fight numbers come from the game side because tail risk is about the worst fights, which floor totals hide, and `hp_low` is the floor's drawdown.
- [decision] **`bench/raw.json` is columnar**: each table is `columns` (names), string dictionaries, and `rows` as arrays of integers, so ~40k dive rows stay near 1 MB:

```json
{ "version": 1,
  "builds": ["pit fighter", ...], "causes": ["goblin", ...], "dives": ["Caves", ...],
  "scenarios": ["One doll, adjacent", ...],
  "floors": { "columns": ["build","level","dive","seed","floor","xp","turns","keys","hp_lost",
              "hp_left","hp_low","fights","rested","end","cause"], "rows": [ [0, 0, 0, 1, ...] ] },
  // slice 9 adds "frozen" (0 learning, 1 twin), "max_hp" and "eff_level" (× 100, -1 without a
  // sweep XP for the build) to floors. Twin rows are in `floors` only: their `end` is coded as
  // the learning build's, their `cause` is -1, and no fight, checkpoint or spread row comes from them
  "fights": { "columns": ["floor_row","keys","hp_lost"], "rows": [...] },
  "sweep": { "levels": [1, ..., 15], "xp": {"<build>": [xp to build at each level]},
             "columns": ["build","scenario","level","window","n","mean","sd","p10","p25",
                         "p50","p75","p90","taken_mean","taken_p90"], "rows": [...] } }
```
  `end` is `0` on a floor the run went on from, then `1` depth, `2` died, `3` stuck, `4` bottom;
  `cause` indexes `causes`, `-1` for none; real numbers are written rounded to 3 decimals, hand-written
  like `report.json` (no new crate).
- [decision] **Statistics are computed in Rust; the page only draws.** `bench/src/stats.rs`: pure functions over the raw tables, tested by `cargo test`, no new crate (Newton fits, a bootstrap on a fixed seed, ranks are a few dozen lines each). `raw::json` writes their results as a `stats` section of `bench/raw.json`, and `--page` embeds that file (`/*RAW*/null`). Why not in the page: no JS runtime is wanted in the flake, and untested statistics in page script would be worse than none. The cost is that the page can only pick among precomputed slices, so every choice it offers is computed for every value: a hazard ratio against each build and against the pool, bands per scenario and window, the frontier per window. These are small (builds² numbers at most). Charts stay inline SVG drawn by the page's own script, no library (balance slice 6).
- [decision] **What the statistics are** (the user's list plus the best of a survey of methods):
  - **Percentile bands**: strength curves per build (p10–p90 and p25–p75 over levels, median
    line), and XP against floor per build.
  - **Survival by floor with death causes**: per-floor **hazard** (deaths on a floor / runs
    entering it, Wilson interval), Kaplan–Meier survival with depth, stuck and bottom ends
    censored, and cumulative incidence per cause (competing risks) as a stacked area.
  - **Hazard ratio per build** against a chosen baseline (default: the pooled builds), from a
    discrete-time logistic fit on the floor rows (Newton, two parameters), with a 95% interval, as
    a forest plot. The bench's nearest thing to a beta: one number for "how much riskier per floor".
  - **Strength against XP to build**: every sweep point of every build (sustained median damage per
    turn against `sweep.xp`), the upper envelope across builds as the **frontier**, and each
    build's gap to it at its own level; a build above its peers' band is marked as today's outliers.
  - **Dose–response**: a Hill fit per build of median damage per turn over level (half-max level
    and slope), so "when does this build come online, and how sharply" is two numbers.
  - **Correlation matrix** over the per-floor columns (Spearman, since they are skewed and
    capped), per dive and pooled.
  - **Luck share**: the share of variance in depth reached and HP lost that seed explains versus
    build (one-way ANOVA, ICC), and a pairwise matrix of P(build A reaches deeper than B) from a
    bootstrap, paired by seed when slice 8 confirms seeds share their floors, unpaired otherwise.
    Its footnote gives the smallest difference 200 seeds can tell apart.
  - **Tail risk**: per build, mean HP lost per fight against the mean of its worst 5% (CVaR),
    builds above the diagonal blowing up.
  - **Growth against the floors**: whether a build out-paces the rise in difficulty between
    floors, matches it, or falls behind until the floors grow oppressive. None of the three is
    good or bad in itself; the page shows which, where, and how sure.
- [decision] **The world is measured by a frozen twin.** In the report run, every dive is also played by a **frozen twin**: the same build, level and seed with `Learner` removed (as the dolls run). Its per-floor **pressure** rises only because the floors grow harder; the learning build's pressure on the same floors is that rise less its own growth. Pressure on a floor is the mean over the runs that entered it of HP lost per fight as a share of max HP, a death counting as all HP left lost. Why a twin and not a model: one unit for both sides, measured by the real game (foes, packs, armour, the policy), with no hand-made scale of foe strength to keep in step with `data/`.
  - **Difficulty beta**, one number per build and start level: the slope of log pressure
    (learning) on log pressure (twin) over the floors played, with a bootstrap interval. β ≈ 0:
    growth matches the floors (pressure flat while the world rises); β < 0: it out-paces them;
    0 < β < 1: the floors gain on it; β ≈ 1: growth absorbed nothing. It is the build's beta to
    the world, in the CAPM sense: how much of the world's rise it feels.
  - **Absorption** per floor, where it happens: 1 − (rise in learning pressure since floor 1) /
    (rise in the twin's), shown with its interval; undefined while the twin's rise is within noise.
  - **Effective level** per checkpoint, the strength side in its own units: the sweep level whose
    XP to build equals the build's XP so far, and the sweep's strength there. It explains a beta;
    it doesn't define it.
  - Survivorship: deep floors see only the runs still alive, the twin's fewer; the death rule
    above and the intervals carry that, and the page says so beside the beta. If a seed's deeper
    floors are not the same for build and twin (slice 9 tests it), the twin is compared as a
    distribution, not paired by seed. Slice 9's test found floors 1 and 2 of a seed the same for
    both, so the bootstrap pairs them by seed.
  - **Verdicts** on the page: out-paces where the whole beta interval is below −0.2, matches where
    it lies within ±0.2, falls behind where it is above 0.2, "can't say" otherwise. Why 0.2: a build
    feeling a fifth of the world's rise is matching it for any reading the owner makes; the
    constant is `MATCH` in `bench/page.html`.
  - The effective level is drawn as its own small chart under the pressure chart, on the same
    floor axis, not on a second y-axis: two scales on one plot invite reading a crossing as meaning.
  - Cost: the twins double the report run's dives (~4 → ~7 min). The indicator run has no twins.
- [decision] **Left out, with the reason**: item-response models (dolls never die, so there is no win or loss to fit; revisit if scenarios gain a pass mark), Cox regression with covariates (a handful of builds and discrete floors: the per-build hazard ratio says the same), Markov chains of floors (floors only go down), Sharpe-like ratios (depth is capped and skewed; the frontier says it better), changepoint detection (the hazard plot shows a cliff as plainly).
- [decision] **Headlines** in `bench/report.md`: per build one row: XP to build, sustained damage per turn in the reference scenario (`One doll, adjacent`) at its own levels (median, p10–p90), damage taken per turn against the sparring doll, flags (outlier, dominated, runs dry); per dive one row per build: share reaching the last floor, median depth, the top death cause and its share; then **Off target** as now. The per-scenario tables, What it spends and What it costs leave the markdown; their numbers stay in `report.json` for the page. The headlines come from the indicator run, so they hold nothing the sweep computes (the frontier gap is the page's).
- [decision] **Seeds.** The indicator run keeps 50 doll seeds and 20 dive seeds: enough to see a number jump, not to rank close builds. The report run uses 200 for both. The survey's rule of thumb: 200 runs tell apart a hazard ratio of ~1.4; per-cause splits on deep floors stay thin, which the intervals show.

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, and is marked done here first.
None is `mechanical`: each is new logic or touches code whose shape the plan only describes.

### 1. Fights and drawdown in the floor bot — done (development)

- In `game/src/balance/floors.rs`, add `pub struct Fight { pub keys: u32, pub hp_lost: u32 }` and
  change `FloorRun.fights` to `Vec<Fight>`; `hp_lost` is health on a fight's start less health on
  its end (0 if healed).
- Add `FloorRun.hp_low`: the lowest health seen on the floor (0 on a death).
- Update every reader of `fights` (LSP `findReferences` on the field: `bench/src/floors.rs`,
  `bench/src/targets.rs`, the tests in `floors.rs`) to read `.keys` where it read the length.
  Why: fight-length targets and the bench report must not move.
- Test: in `the_bot_fights_and_learns`'s setup, the summed fight `hp_lost` is ≤ the floor's
  `hp_lost` plus what resting restored, and `hp_low` ≤ `hp_left`.
- Check `cargo balance --check` reports nothing moved.

Done when: the tests pass, `cargo balance --check` is clean, `scripts/check.sh --changed` is
green, the slice is marked done and committed.

### 2. Raw dive rows — done (development)

- Add `bench/src/raw.rs` with `pub fn json(dives: &[DiveRow], sweep: Option<&Sweep>) -> String`
  writing the shape in Decisions (`sweep` absent until slice 4), dictionaries in first-seen order.
- Add `--full` to `main.rs` (the report run, Decisions): dives at `full_seeds` (add
  `full_seeds: u64`, default 200, to `Dives` and `bench/dives.ron`), then `bench/raw.json`. It
  writes no `report.*` and refuses `--check`. Plain `cargo balance` is unchanged and writes no raw
  rows. Narrowed runs combine with `--full` and only print. Add `bench/raw.json` to `.gitignore`.
- In `bench/src/jobs.rs` `Progress`, when stderr is not a terminal, print one plain line as each
  part starts and at every 10% of its jobs: `bench: <part> <done>/<total> <pct>% <elapsed>, ~<eta>
  left` (ETA from the mean time per finished job). The terminal's rewritten line is unchanged.
  Why: the report run takes minutes inside an agent session, where stderr is a pipe; these lines
  are what the `/balance-report` skill relays to the owner instead of a silent wait.
- Update the header of `bench/src/main.rs`, and `CLAUDE.md`'s Commands line on `cargo balance`:
  the indicator run (~20 s) after changing numbers; `--full` only for a balance report, never
  as a check.
- Tests in `raw.rs`: one hand-made `DiveRow` of two runs (one died on floor 2 to a named cause, one
  reached depth) gives the expected rows, `end` codes, `cause` indices and `fights` rows pointing at
  their floor row; the output parses as JSON (`serde_json` is in the workspace; tests only).
- Test in `jobs.rs`: a non-terminal `Progress` over 20 jobs writes the start line and one line at
  each 10% step (11 lines), the last at 100% (make the writer injectable for the test).

Done when: the tests pass, `cargo balance --full` writes `bench/raw.json` under 5 MB, plain
`cargo balance --check` passes in about the time it took before, `scripts/check.sh --changed` is
green, the slice is marked done and committed.

### 3. Level as a coordinate — done (development)

- In `game/src/balance.rs`, add `pub enum Level { Start, At(u32) }` (serde, `Ord`), and make `run`
  and `dive` take a `Level`. `At(L)` sets, after `dress`, every skill the player has above 0 to
  `skill::xp_for(L)`; `Start` is today's behaviour. Why after `dress`: the origin's skills are only
  known once the player is made.
- Add `bench/levels.ron` (Decisions) and load it in `bench::load`.
- Key `Row` and `DiveRow` by (build, level); `measure` runs every build at each `indicator`
  level; `floors::measure` runs each set's builds at each of its `levels` (new field on `DiveSet`,
  default `[Start]`). Name rows per Decisions.
- Make `standing` and `dominated` compare rows at the same level only.
- Add the `level` column to `raw::json`'s floors table (`0` for `Start`, else L), and a level
  to the test's hand-made rows.
- Delete `bench/builds/{arcanist,archer,fencer,sabre,trisword}10.ron`. In
  `sabre_veteran.ron` and `trisword_veteran.ron`, set every skill to 5 and `extends` to `"sabre"`
  and `"tri-sword"`. In `bench/dives.ron`, the strong set becomes `builds: ["sabre", "tri-sword",
  "sabre veteran", "tri-sword veteran"], levels: [At(10)]`.
- Tests: `At(10)` on an origin build with no skills of its own raises the origin's skills to 10
  and leaves the others at 0; `Start` equals today's `run` on a fixed seed; `"sabre @10"` at seed 0
  deals what `"sabre (10)"` dealt before the change (record the number before deleting the file);
  `dominated` never pairs rows of different levels.
- Regenerate `bench/report.*`: rows are renamed and level-10 rows appear for every build; numbers
  for the old `(10)` builds, now `@10`, must match.

Done when: the tests pass, `cargo balance --check` passes after the regeneration, the old
`(10)` and veteran numbers are unchanged under their new names, `scripts/check.sh --changed` is
green, the slice is marked done and committed with `bench/report.*`.

### 4. The doll sweep — done (development)

Built in `bench/src/sweep.rs` (`bench::sweep::sweep`, `Sweep`), not `lib.rs`. In `raw.json`'s
`sweep` table the real columns (`mean` … `taken_p90`) are integers times 1000; `window` is 0 burst,
1 sustained; `build` indexes the shared `builds` dictionary. `--dolls` runs only the sweep,
`--dives` only the dives.

- Add `pub fn sweep(blueprints, bench) -> Result<SweepResult, String>` in `bench/src/lib.rs`:
  jobs over build × scenario × level × window × seed (`bench/levels.ron`'s `sweep` and
  `sweep_seeds`) through `jobs::run_all`, each `balance::run` at `At(level)` (slice 3); cells summarized per Decisions;
  `xp` per build per level from `balance::cost`.
- If `dress` fails at a level, record the cell missing (no row) and go on.
- Only `--full` runs the sweep; `raw::json` writes the `sweep` table. `--dolls` and `--build`
  narrow it too.
- Tests: a sweep of one build, one scenario, levels 1–2, 3 seeds: two cells per window with `n = 3`
  and p10 ≤ p50 ≤ p90; the level-2 cell's `xp` is the level-1's or more; a build whose `dress`
  fails at level 1 yields no level-1 cell and no error.

Done when: the tests pass, `cargo balance --full` finishes with the sweep in `bench/raw.json`,
plain `cargo balance --check` still passes, `scripts/check.sh --changed` is green, the slice is
marked done and committed.

### 5. Headlines — done (development)

- Rewrite `bench::report` and `floors::report` to the Headlines in Decisions; `bench::json` keeps
  every number it has now (the page's older sections still read them until slice 8).
- Adapt `moved.rs` to the new markdown if it reads tables by heading.
- Update the `/balance-report` skill's step 3 for the headline report (no per-scenario tables).

Done when: `cargo balance` writes the headline `bench/report.md` (under 200 lines), `--check`
passes right after, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 6. Survival statistics — done (development)

- Add `bench/src/stats.rs` with, per build and dive over the checkpoint rows: `hazard` per floor
  with Wilson intervals, `kaplan_meier` with censoring per Decisions, `incidence` per cause, and
  `hazard_ratio(rows, build, baseline)` (discrete-time logistic, Newton) with a 95% interval,
  computed against every other build and against the pool.
- `raw::json` writes them under `stats.survival`.
- Tests in `stats.rs`: hazard on a hand table (10 enter floor 1, 2 die → 0.2); KM where a
  censored run drops from the risk set without a step; incidences summing to 1 − S; a hazard ratio
  of 1 for two identical builds and > 1 for a build dying twice as often.
- `bench::page` embeds `bench/raw.json` (`/*RAW*/null`); `--page` requires `--full` and reads
  the raw rows it just wrote. Update the `/balance-report` skill's step 1 to
  `cargo balance --full --page <scratchpad>/balance.html 2>&1`, run in the background, with a
  `Monitor` on its output matching `^bench: ` lines, each relayed to the owner as one short line
  (part, percent, time left) while it runs; the skill waits for the run's exit notification, never
  polls.
- On the page: replace the Floors strip with survival curves, cumulative incidence by cause, the
  hazard per floor, and the hazard-ratio forest plot with a baseline picker over the precomputed
  baselines.

Done when: the tests pass, the page fills from a real run without errors (run its script once on a
DOM stub, as floor-bot slice 4 did), `scripts/check.sh --changed` is green, the slice is marked
done and committed.

As built: a build at a level is a `subject` (`DiveRow::name`), written as `stats.survival.subjects`;
tables are columnar like the rest (`hazard`, `km`, `incidence`, `ratio`, columns in `survival_json`).
The hazard ratio fits `died ~ 1 + build + floor` (three parameters, the floor term dropped for a
dive of one floor), not two: a build that lives deeper meets harder floors, and a pooled fit would
read that as risk. Baseline `-1` is the other builds pooled; a fit with no answer (no deaths, only
deaths, separation) is absent. `--page` needs `--full`, which after writing `raw.json` also runs the
indicator run for the page's other panels. The page script was run once on a DOM stub against a
hand-made RAW in the file's shape (no real report run: it is the owner's to start).

### 7. Strength curves and the frontier — done (development)

Built: `hill` (Levenberg–Marquardt over max, ln half, slope; multi-start), `frontier` (indexes),
`frontier_gap`, `sweep_json` in `stats.rs`, written under `stats.sweep` (`hill`, `frontier`, `gap`
tables, per scenario and window). `Sweep.own` holds each build's XP as written; the gap reads its
curve and the frontier at that XP (frontier flat beyond its last point). The page's Strength panel
replaces the two old ones; a hollow dot in half-max against slope is a curve that never bends.

- Add to `stats.rs`: `hill(points)` (half-max level and slope; least squares on the
  log-logistic, Newton) per build, scenario and window, and `frontier(points)` (upper envelope in
  damage over XP to build) per window; written under `stats.sweep`. The bands are the sweep cells.
- Tests: `hill` recovers half-max 7 and slope 2 from exact points of that curve within 0.1;
  `frontier` of four points drops the one under the envelope.
- Add `frontier_gap` per build: its sustained median in the reference scenario at its own levels
  against the frontier at the same XP to build (linear between sweep points), for the page.
- On the page: strength curves with bands per build (small multiples), a scenario and window
  picker, strength against XP to build with the frontier and each build's own-level point marked,
  half-max level against slope per build. These replace "Damage against what it takes" and
  "Burst and sustained".

Done when: the tests pass, the page fills from a real run without errors,
`scripts/check.sh --changed` is green, the slice is marked done and committed.

### 8. Correlation, luck and tail risk — done (development)

Built: the floor-layout test passes (two origins on one seed share floor 1), so the bootstrap is
paired by seed. `stats.rs` has `spearman`/`spearman_pair`, `luck_share` (luck = within-build share,
build = eta squared, ICC), `min_detectable` (5%, 80% power, unpaired), `beats` (splitmix64 bootstrap,
200 resamples), `cvar`, and `spread_json` (written as `stats.spread`; one matrix per dive, not per
build pair of dives). The page has one "Luck and tail risk" panel, hidden without `stats.spread`.
No page section lost its numbers, so none was dropped.

- Add a test in `game/src/balance/floors.rs`: two builds of different origins on one seed get the
  same floor-1 layout. If it fails, pairing by seed is off: the bootstrap stays unpaired and the
  Decisions bullet is corrected.
- Add to `stats.rs`, written under `stats.spread`: `spearman(rows, columns)` per dive and pooled,
  `luck_share(rows, outcome)` (one-way ANOVA, ICC), `beats(rows, a, b, paired, n)` for every pair
  (bootstrap on a fixed-seed generator so the bench stays deterministic), `min_detectable(rows,
  outcome)`, `cvar(fights, build, q)`.
- Tests: Spearman of a monotone column with itself is 1; luck share is 0 when every build's runs
  are identical within the build; `beats` is 1 when A is deeper on every seed; CVaR at 5% of 1..100
  is 98.
- On the page: the correlation heatmap (diverging scale), the luck-share bars with the
  min-detectable footnote, the P(A deeper than B) matrix, mean against CVaR per build. Drop the
  page's sections whose numbers left `report.json`, if any.
- Update the `/balance-report` skill: the reading covers hazards and their causes, the frontier,
  luck share before any "A beats B", and what 200 seeds can't tell apart.

Done when: the tests pass, the page fills from a real run without errors,
`scripts/check.sh --changed` is green, the slice is marked done and committed.

### 9. Growth against the floors — done (development)

Built: `dive(.., frozen)` and `FloorRun.max_hp` (game); `DiveRow.twins` under `--full`;
`bench/src/growth.rs` (pressure, beta, absorption, effective level, `stats.growth`); the floors
table's `frozen`, `max_hp`, `eff_level`; the page's Growth panel (small multiples, beta forest plot,
absorption table), tested on a DOM stub. Not yet drawn from a real `--full` run.

- In `game/src/balance/floors.rs`, give `dive` a `frozen: bool`: when set, remove `Learner` after
  dressing, as `run` does. Add `max_hp` to `FloorRun` (max health on leaving the floor).
- Add a test there: a build and its frozen twin on one seed see the same layout on every floor
  both reach. If it fails, set the twin comparison to unpaired in Decisions and the stats.
- In `floors::measure`, only under `--full`, run every dive job a second time frozen; `raw::json`
  writes `frozen`, `max_hp` and `eff_level` (Decisions; from `levels.ron`'s sweep XP, linear
  between levels, × 100 as an integer) on the floors table.
- Add to `stats.rs`, under `stats.growth` per build, level and dive: `pressure(rows, frozen)` per
  floor with a bootstrap interval, `difficulty_beta` (least squares of log pressure on log twin
  pressure over floors, bootstrap interval over seeds), `absorption` per floor (undefined, written
  `null`, where the twin's rise is inside its own interval), effective level per floor (median and
  p10–p90).
- Tests: pressure on hand rows (two runs, one fight each losing 5 of 20 and 10 of 20 → 0.375; a
  death with 4 HP left counts 4); beta is 0 when the learning pressure is flat while the twin's
  rises, 1 when the two are equal, negative when the learning pressure falls; absorption is 1 for
  flat learning pressure; effective level of the XP exactly at sweep level 6 is 6.
- On the page, a section "Growth against the floors": per build, the twin's and the learning
  pressure by floor with bands and the effective level on a second axis (small multiples); a
  forest plot of difficulty betas with intervals, marked out-paces / matches / falls behind only
  where the interval excludes the other two; the survivorship note.
- Update the `/balance-report` skill: the reading names each build's beta and where its absorption
  turns, without calling any of the three good or bad.

Done when: the tests pass, `cargo balance --full --page` fills the section from a real run without
errors, plain `cargo balance --check` still passes, the whole `scripts/check.sh` is green, the
slice is marked done and committed.

## Out of scope

- Tuning anything in `data/`: the bench reports, the owner decides.
- A smarter floor bot, new scenarios, scenarios with a pass mark (what an item-response model
  would need).
- Committing `bench/raw.json`, or keeping its history.
- A charting library, a stats crate, a JS runtime, or statistics computed in the page.
- Publishing the page with releases (roadmap item 10): its own step.

Exempt: the balance bench, a tool; builds no game system.

## Relations

- part_of [[Plans]]
- builds_on [[balance]]
- builds_on [[floor-bot]]
- builds_on [[bench-cli]]
- builds_on [[fair-bench]]
