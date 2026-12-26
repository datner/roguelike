//! The floor bot's half of the bench (docs/plans/floor-bot.md): the dives in `bench/dives.ron`,
//! each listed build played through each over the seeds by `game::balance::dive`, and the report's
//! Floors section: what a floor costs and gives, and how dives end.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use game::Blueprints;
use game::balance::{self, Build, Dive, DiveRun, End, FloorRun, Level, Tier};
use serde::Deserialize;

use crate::targets::{self, Targets};
use crate::{number, text};

/// `bench/dives.ron`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Dives {
    /// Seeds `0..seeds` per dive, unless `--seeds` says otherwise.
    pub seeds: u64,
    /// Seeds per dive for the report run (`--full`), enough for the statistics.
    #[serde(default = "full_seeds")]
    pub full_seeds: u64,
    pub sets: Vec<DiveSet>,
}

fn full_seeds() -> u64 {
    200
}

/// Every build listed played through every dive listed.
#[derive(Debug, Clone, Deserialize)]
pub struct DiveSet {
    /// Build names, from `bench/builds/`.
    pub builds: Vec<String>,
    pub dives: Vec<Dive>,
    /// The levels each build starts the dive at.
    #[serde(default = "start_only")]
    pub levels: Vec<Level>,
}

fn start_only() -> Vec<Level> {
    vec![Level::Start]
}

/// One build at one level through one dive, every seed.
#[derive(Debug, Clone, PartialEq)]
pub struct DiveRow {
    /// The build's own name; `name` adds the level.
    pub build: String,
    /// How the build is played; rows of different tiers are never compared.
    pub tier: Tier,
    pub level: Level,
    pub dive: Dive,
    pub runs: Vec<DiveRun>,
    /// The frozen twin of each run (same seed, `Learner` removed); empty unless measured with
    /// `twins` (the report run), where `twins[i]` is `runs[i]`'s.
    pub twins: Vec<DiveRun>,
}

impl DiveRow {
    /// What the report calls the row: `"<build>"` at `Start`, else `"<build> @<L>"`.
    pub fn name(&self) -> String {
        self.level.name(&self.build)
    }
}

/// Every set's builds through its dives, over seeds `0..seeds`; with `twins`, each also played
/// frozen on the same seeds.
pub fn measure(
    blueprints: &Blueprints,
    builds: &[Build],
    dives: &Dives,
    seeds: u64,
    twins: bool,
) -> Result<Vec<DiveRow>, String> {
    let mut cells = Vec::new();
    for set in &dives.sets {
        for dive in &set.dives {
            for name in &set.builds {
                let build = builds
                    .iter()
                    .find(|build| &build.name == name)
                    .ok_or_else(|| format!("dives.ron: no build named {name:?}"))?;
                for &level in &set.levels {
                    cells.push((build, level, dive));
                }
            }
        }
    }
    // Start builds first: an "after" build is dressed from their runs, then played in its turn.
    let (grown, plain): (Vec<_>, Vec<_>) = cells
        .iter()
        .enumerate()
        .partition(|(_, (build, _, _))| build.after.is_some());
    let plain_cells: Vec<_> = plain.iter().map(|&(_, &cell)| cell).collect();
    let plain_rows = measure_cells(blueprints, &plain_cells, seeds, twins)?;
    let mut grown_builds = Vec::new();
    for &(_, &(build, _, dive)) in &grown {
        let start_name = build.extends.as_deref().unwrap_or_default();
        let start_rows: Vec<&DiveRow> = plain_rows
            .iter()
            .filter(|row| row.build == start_name && row.level == Level::Start)
            .collect();
        let start: Vec<&DiveRun> = start_rows.iter().flat_map(|row| &row.runs).collect();
        if start_rows.is_empty() {
            return Err(format!(
                "build {:?} is after {} dives of {start_name:?}, which is not in this run",
                build.name,
                build.after.unwrap_or_default()
            ));
        }
        let landing = game::dungeon::dungeon(blueprints, &dive.dungeon)
            .ok_or_else(|| format!("dive {:?}: no dungeon {:?}", dive.name, dive.dungeon))?
            .way_back(1);
        let dressed = grow(build, &start, landing);
        eprintln!(
            "{} in {}: {}",
            build.name,
            dive.name,
            dressed
                .skills
                .iter()
                .map(|(skill, level)| format!("{skill} {level}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        grown_builds.push(dressed);
    }
    let grown_cells: Vec<_> = grown
        .iter()
        .zip(&grown_builds)
        .map(|(&(_, &(_, level, dive)), build)| (build, level, dive))
        .collect();
    let grown_rows = measure_cells(blueprints, &grown_cells, seeds, twins)?;
    let mut slots: Vec<Option<DiveRow>> = cells.iter().map(|_| None).collect();
    for (&(at, _), row) in plain.iter().zip(plain_rows) {
        slots[at] = Some(row);
    }
    for (&(at, _), row) in grown.iter().zip(grown_rows) {
        slots[at] = Some(row);
    }
    Ok(slots.into_iter().flatten().collect())
}

/// The mean XP a floor gave the start build, by skill, over every floor of every run.
fn xp_per_floor(runs: &[&DiveRun]) -> BTreeMap<String, f64> {
    let floors: usize = runs.iter().map(|run| run.floors.len()).sum();
    let mut sum: BTreeMap<String, f64> = BTreeMap::new();
    for floor in runs.iter().flat_map(|run| &run.floors) {
        for (skill, &xp) in &floor.xp {
            *sum.entry(skill.clone()).or_default() += f64::from(xp);
        }
    }
    let n = floors.max(1) as f64;
    sum.into_iter().map(|(skill, xp)| (skill, xp / n)).collect()
}

/// `build` (an "after N dives" build) dressed by arithmetic, not play: each skill starts where its
/// start build's dive began and gains N dives of `dive_floors` floors at the start build's mean
/// XP per floor; the level is what that XP buys (docs/plans/bot-bracket.md, Decisions). Styles,
/// techniques and the rest stay the file's.
fn grow(build: &Build, start_runs: &[&DiveRun], dive_floors: u32) -> Build {
    let per_floor = xp_per_floor(start_runs);
    let mut xp: BTreeMap<String, f64> = start_runs
        .first()
        .map(|run| {
            run.start
                .iter()
                .map(|(skill, &xp)| (skill.clone(), f64::from(xp)))
                .collect()
        })
        .unwrap_or_default();
    let floors = f64::from(build.after.unwrap_or_default()) * f64::from(dive_floors);
    for (skill, gain) in per_floor {
        *xp.entry(skill).or_default() += gain * floors;
    }
    let mut dressed = build.clone();
    dressed.skills = xp
        .into_iter()
        .map(|(skill, xp)| (skill, level_for(xp)))
        .filter(|&(_, level)| level > 0)
        .collect();
    dressed
}

/// The highest level whose XP `xp` reaches (`skill::xp_for` inverted).
fn level_for(xp: f64) -> u32 {
    let mut level = 0;
    let mut steps = 0usize;
    while f64::from(game::skill::xp_for(level + 1)) <= xp {
        steps += 1;
        if steps > game::MAX_ITERATIONS {
            break;
        }
        level += 1;
    }
    level
}

/// Every cell played over seeds `0..seeds`, in order.
fn measure_cells(
    blueprints: &Blueprints,
    cells: &[(&Build, Level, &Dive)],
    seeds: u64,
    twins: bool,
) -> Result<Vec<DiveRow>, String> {
    let modes: &[bool] = if twins { &[false, true] } else { &[false] };
    let jobs: Vec<(&Build, Level, &Dive, u64, bool)> = cells
        .iter()
        .flat_map(|&(build, level, dive)| {
            modes.iter().flat_map(move |&frozen| {
                (0..seeds).map(move |seed| (build, level, dive, seed, frozen))
            })
        })
        .collect();
    let mut runs = crate::jobs::run_all(
        "dives",
        &jobs,
        |&(build, level, dive, seed, frozen)| {
            let twin = if frozen { " (frozen)" } else { "" };
            format!(
                "{} in {} seed {seed}{twin}",
                level.name(&build.name),
                dive.name
            )
        },
        |&(build, level, dive, seed, frozen)| {
            balance::dive(blueprints, (build, level), dive, seed, frozen)
        },
    )?
    .into_iter();
    let per = usize::try_from(seeds).map_err(|err| err.to_string())?;
    Ok(cells
        .iter()
        .map(|&(build, level, dive)| {
            let own = runs.by_ref().take(per).collect();
            DiveRow {
                build: build.name.clone(),
                tier: build.tier,
                level,
                dive: dive.clone(),
                runs: own,
                twins: if twins {
                    runs.by_ref().take(per).collect()
                } else {
                    Vec::new()
                },
            }
        })
        .collect())
}

/// One floor over the runs that reached it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FloorSummary {
    /// Runs that reached the floor.
    pub reached: usize,
    /// Over the floors that were cleared: a death floor's keypresses end where the build did.
    pub keypresses: Spread,
    /// Explore and travel steps a stop over the cleared floors, 0 with no stops.
    pub walk: f64,
    pub turns: f64,
    pub xp: f64,
    /// The skill that gained most on the floor over all its runs, and its
    /// mean gain per run.
    pub top_skill: Option<(String, f64)>,
    pub hp_lost: f64,
    /// Turns spent resting.
    pub rested: f64,
    /// Fights per run, and every fight's length.
    pub fights: f64,
    pub fight: Spread,
    /// Materials carried out of the floor (docs/plans/crafting.md).
    pub materials: f64,
}

/// A mean with its 10th and 90th percentiles.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spread {
    pub mean: f64,
    pub low: f64,
    pub high: f64,
}

impl Spread {
    pub fn of(values: impl IntoIterator<Item = f64>) -> Self {
        let mut values: Vec<f64> = values.into_iter().collect();
        if values.is_empty() {
            return Self::default();
        }
        values.sort_by(f64::total_cmp);
        let at = |share: f64| values[((values.len() - 1) as f64 * share).round() as usize];
        Self {
            mean: values.iter().sum::<f64>() / values.len() as f64,
            low: at(0.1),
            high: at(0.9),
        }
    }
}

/// Floor by floor: index 0 is the first floor.
pub fn floors(runs: &[DiveRun]) -> Vec<FloorSummary> {
    let deepest = runs.iter().map(|run| run.floors.len()).max().unwrap_or(0);
    (0..deepest)
        .map(|index| {
            let reached: Vec<&FloorRun> = runs
                .iter()
                .filter_map(|run| run.floors.get(index))
                .collect();
            let count = reached.len().max(1) as f64;
            let mean =
                |of: &dyn Fn(&FloorRun) -> f64| reached.iter().map(|f| of(f)).sum::<f64>() / count;
            let mut by_skill: BTreeMap<&str, u32> = BTreeMap::new();
            for floor in &reached {
                for (skill, xp) in &floor.xp {
                    *by_skill.entry(skill).or_default() += xp;
                }
            }
            let top_skill = by_skill
                .iter()
                .max_by_key(|&(name, xp)| (*xp, std::cmp::Reverse(*name)))
                .map(|(name, xp)| (name.to_string(), f64::from(*xp) / count));
            let cleared = || reached.iter().filter(|f| f.died_to.is_none());
            let stops: u32 = cleared().map(|f| f.stops).sum();
            let walked: u32 = cleared().map(|f| f.walked).sum();
            FloorSummary {
                reached: reached.len(),
                keypresses: Spread::of(cleared().map(|f| f64::from(f.keypresses))),
                walk: if stops == 0 {
                    0.0
                } else {
                    f64::from(walked) / f64::from(stops)
                },
                turns: mean(&|f| f64::from(f.turns)),
                xp: mean(&|f| f64::from(f.xp_total())),
                top_skill,
                hp_lost: mean(&|f| f64::from(f.hp_lost)),
                rested: mean(&|f| f64::from(f.rested)),
                fights: mean(&|f| f.fights.len() as f64),
                materials: mean(&|f| f64::from(f.materials)),
                fight: Spread::of(
                    reached
                        .iter()
                        .flat_map(|f| f.fights.iter().map(|fight| f64::from(fight.keys))),
                ),
            }
        })
        .collect()
}

/// A kind holding this share of a build's acting turns counts toward the pooled kinds.
pub const POOLED_SHARE: f64 = 0.05;

/// The kinds that are not a choice among actions: walking to the foe, and passing.
fn is_acting(kind: &str) -> bool {
    kind != "approach" && kind != "wait"
}

/// How varied a build's won fights were over a dive (docs/plans/turn-feel.md): the numbers the
/// `variety` target judges. All but `won` and `approach` are over acting turns: the turns of won
/// fights that are not `approach` or `wait`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Variety {
    /// Won fights over all runs.
    pub won: usize,
    /// Distinct action kinds per won fight, mean.
    pub kinds: f64,
    /// Kinds holding `POOLED_SHARE` or more of all acting turns.
    pub pooled: usize,
    /// The commonest kind over all acting turns, and its share of them.
    pub most: Option<(String, f64)>,
    /// The share of all won-fight turns that were `approach` or `wait`: what was left out.
    pub approach: f64,
}

pub fn variety(runs: &[DiveRun]) -> Variety {
    let fights: Vec<&BTreeMap<String, u32>> = runs
        .iter()
        .flat_map(|run| &run.floors)
        .flat_map(|floor| &floor.won)
        .collect();
    let mut totals: BTreeMap<&str, u32> = BTreeMap::new();
    let (mut all, mut acting) = (0.0, 0.0);
    for fight in &fights {
        for (kind, turns) in *fight {
            all += f64::from(*turns);
            if is_acting(kind) {
                acting += f64::from(*turns);
                *totals.entry(kind).or_default() += turns;
            }
        }
    }
    if fights.is_empty() || all == 0.0 {
        return Variety::default();
    }
    let acting_kinds =
        |fight: &&BTreeMap<String, u32>| fight.keys().filter(|k| is_acting(k)).count();
    Variety {
        won: fights.len(),
        kinds: fights.iter().map(|f| acting_kinds(f) as f64).sum::<f64>() / fights.len() as f64,
        pooled: totals
            .values()
            .filter(|&&turns| f64::from(turns) / acting >= POOLED_SHARE)
            .count(),
        most: totals
            .iter()
            .max_by_key(|&(name, turns)| (*turns, std::cmp::Reverse(*name)))
            .map(|(name, turns)| (name.to_string(), f64::from(*turns) / acting)),
        approach: (all - acting) / all,
    }
}

/// How the runs ended: reached the depth, died (with what killed them,
/// commonest first), stuck.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Endings {
    pub depth: usize,
    /// Explored the dungeon's bottom before the floors asked for ran out.
    pub bottom: usize,
    pub died: usize,
    pub stuck: usize,
    pub causes: Vec<(String, usize)>,
}

pub fn endings(runs: &[DiveRun]) -> Endings {
    let mut endings = Endings::default();
    let mut causes: BTreeMap<String, usize> = BTreeMap::new();
    for run in runs {
        match run.ended {
            End::Depth => endings.depth += 1,
            End::Bottom => endings.bottom += 1,
            End::Stuck => endings.stuck += 1,
            End::Died => {
                endings.died += 1;
                let cause = run.floors.last().and_then(|floor| floor.died_to.clone());
                *causes.entry(cause.unwrap_or_default()).or_default() += 1;
            }
        }
    }
    endings.causes = causes.into_iter().collect();
    endings
        .causes
        .sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    endings
}

/// The report's Floors section: what is off target, then one table per
/// dive, how its runs ended and how fast they level.
pub fn report(out: &mut String, rows: &[DiveRow], seeds: u64, targets: &Targets) {
    if rows.is_empty() {
        return;
    }
    let _ = writeln!(out, "\n## Floors\n");
    let _ = writeln!(
        out,
        "The floor bot (`docs/plans/floor-bot.md`) plays each build from camp through real floors, \
         {seeds} seeds per dive: it fights what it sees with its policy and explores the rest. \
         Per dive and build: the share of runs that reached the last floor (or explored the \
         bottom), the median floors reached, and what killed the most runs (its share of all \
         runs). Per-floor numbers are in `bench/report.json`. Targets are `bench/targets.ron`."
    );
    let misses = targets::misses(rows, targets);
    if !misses.is_empty() {
        let _ = writeln!(out, "\n### Off target\n");
        for miss in &misses {
            if miss.what == "walk" {
                let _ = writeln!(
                    out,
                    "- {} in {}: walk {} steps a stop (at most {})",
                    miss.build, miss.dive, miss.value, miss.range.1
                );
                continue;
            }
            let _ = writeln!(
                out,
                "- {} in {}: {} {} (target {})",
                miss.build,
                miss.dive,
                miss.what,
                miss.value,
                range_text(miss.range)
            );
        }
    }
    let mut dives: Vec<&Dive> = Vec::new();
    for row in rows {
        if !dives.contains(&&row.dive) {
            dives.push(&row.dive);
        }
    }
    for dive in dives {
        let phase = dive.phase.as_deref().unwrap_or("the starting phase");
        let _ = writeln!(
            out,
            "\n### {}\n\n{}, {phase}, {} floors.\n",
            dive.name, dive.dungeon, dive.floors
        );
        let _ = writeln!(
            out,
            "| build | tier | reached last floor | median depth | floors to first spark | top death cause |\n|---|---|---|---|---|---|"
        );
        for row in rows.iter().filter(|row| &row.dive == dive) {
            let n = row.runs.len().max(1) as f64;
            let ended = endings(&row.runs);
            let last = (ended.depth + ended.bottom) as f64 / n * 100.0;
            let mut depths: Vec<usize> = row.runs.iter().map(|run| run.floors.len()).collect();
            depths.sort_unstable();
            let median = depths.get(depths.len() / 2).copied().unwrap_or(0);
            let sparked: Vec<u32> = {
                let mut floors: Vec<u32> = targets::first_sparks(&row.runs)
                    .into_iter()
                    .flatten()
                    .collect();
                floors.sort_unstable();
                floors
            };
            let first = sparked.get(sparked.len() / 2).map_or_else(
                || "never".to_string(),
                |median| format!("{median} ({} of {} runs)", sparked.len(), row.runs.len()),
            );
            let top = ended.causes.first().map_or_else(
                || "—".to_string(),
                |(cause, count)| {
                    let cause = if cause.is_empty() { "unknown" } else { cause };
                    format!("{cause} {:.0}%", *count as f64 / n * 100.0)
                },
            );
            let _ = writeln!(
                out,
                "| {} | {} | {last:.0}% | {median} | {first} | {top} |",
                row.name(),
                row.tier.name()
            );
        }
    }
}

/// A target range as the report writes it; no upper bound reads "at least".
fn range_text((low, high): (f64, f64)) -> String {
    if high.is_infinite() {
        format!("at least {low}")
    } else {
        format!("{low}–{high}")
    }
}

/// The Floors section as JSON: every dive row with its floors, endings and
/// progression, then the targets and what misses them.
pub fn json(rows: &[DiveRow], targets: &Targets) -> String {
    let misses = targets::misses(rows, targets);
    let spread = |s: &Spread| {
        format!(
            "{{\"mean\":{},\"low\":{},\"high\":{}}}",
            number(s.mean),
            number(s.low),
            number(s.high)
        )
    };
    let rows: Vec<String> = rows
        .iter()
        .map(|row| {
            let floors: Vec<String> = floors(&row.runs)
                .iter()
                .map(|floor| {
                    let top = floor.top_skill.as_ref().map_or_else(
                        || "null".to_string(),
                        |(skill, xp)| format!("{{\"skill\":{},\"xp\":{}}}", text(skill), number(*xp)),
                    );
                    format!(
                        "{{\"reached\":{},\"keypresses\":{},\"walk\":{},\"turns\":{},\"xp\":{},\"top_skill\":{top},\
                         \"hp_lost\":{},\"rested\":{},\"fights\":{},\"fight\":{},\"materials\":{}}}",
                        floor.reached,
                        spread(&floor.keypresses),
                        number(floor.walk),
                        number(floor.turns),
                        number(floor.xp),
                        number(floor.hp_lost),
                        number(floor.rested),
                        number(floor.fights),
                        spread(&floor.fight),
                        number(floor.materials)
                    )
                })
                .collect();
            let ended = endings(&row.runs);
            let causes: Vec<String> = ended
                .causes
                .iter()
                .map(|(cause, count)| format!("[{},{count}]", text(cause)))
                .collect();
            let variety = variety(&row.runs);
            let most = variety.most.as_ref().map_or_else(
                || "null".to_string(),
                |(kind, share)| format!("{{\"kind\":{},\"share\":{}}}", text(kind), number(*share)),
            );
            let skill = targets::top_skill(&row.runs);
            let reaches: Vec<String> = skill.as_deref().map_or_else(Vec::new, |skill| {
                targets
                    .levels
                    .iter()
                    .map(|target| {
                        let reach = targets::reach(&row.runs, skill, target.level);
                        format!(
                            "{{\"level\":{},\"floors\":{},\"extrapolated\":{}}}",
                            target.level,
                            reach.floors().map_or_else(|| "null".to_string(), number),
                            matches!(reach, targets::Reach::Extrapolated(_))
                        )
                    })
                    .collect()
            });
            format!(
                "{{\"build\":{},\"tier\":{},\"dive\":{},\"dungeon\":{},\"phase\":{},\"floors_asked\":{},\
                 \"runs\":{},\"floors\":[{}],\"depth\":{},\"bottom\":{},\"died\":{},\"stuck\":{},\"causes\":[{}],\
                 \"first_spark\":[{}],\"top_skill\":{},\"reach\":[{}],\"variety\":{{\"won\":{},\"kinds\":{},\"pooled\":{},\"most\":{most},\"approach\":{}}}}}",
                text(&row.name()),
                text(row.tier.name()),
                text(&row.dive.name),
                text(&row.dive.dungeon),
                row.dive
                    .phase
                    .as_deref()
                    .map_or_else(|| "null".to_string(), text),
                row.dive.floors,
                row.runs.len(),
                floors.join(","),
                ended.depth,
                ended.bottom,
                ended.died,
                ended.stuck,
                causes.join(","),
                targets::first_sparks(&row.runs)
                    .iter()
                    .map(|floor| floor.map_or_else(|| "null".to_string(), |floor| floor.to_string()))
                    .collect::<Vec<_>>()
                    .join(","),
                skill.as_deref().map_or_else(|| "null".to_string(), text),
                reaches.join(","),
                variety.won,
                number(variety.kinds),
                variety.pooled,
                number(variety.approach)
            )
        })
        .collect();
    let levels: Vec<String> = targets
        .levels
        .iter()
        .map(|target| {
            format!(
                "{{\"level\":{},\"floors\":[{},{}],\"stands_for\":{}}}",
                target.level,
                number(target.floors.0),
                number(target.floors.1),
                text(&target.stands_for)
            )
        })
        .collect();
    let misses: Vec<String> = misses
        .iter()
        .map(|miss| {
            format!(
                "{{\"build\":{},\"dive\":{},\"what\":{},\"value\":{},\"range\":[{},{}]}}",
                text(&miss.build),
                text(&miss.dive),
                text(&miss.what),
                text(&miss.value),
                number(miss.range.0),
                number(miss.range.1)
            )
        })
        .collect();
    format!(
        "{{\"rows\":[{}],\"targets\":{{\"actions_per_hour\":{},\"fight\":[{},{}],\"floor\":[{},{}],\
         \"levels\":[{}]}},\"off_target\":[{}]}}",
        rows.join(","),
        number(targets.actions_per_hour),
        number(targets.fight.0),
        number(targets.fight.1),
        number(targets.floor.0),
        number(targets.floor.1),
        levels.join(","),
        misses.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor(keypresses: u32, fights: Vec<u32>) -> FloorRun {
        FloorRun {
            turns: keypresses * 10,
            keypresses,
            ticks: u64::from(keypresses) * 1000,
            xp: BTreeMap::from([("Melee".to_string(), 30), ("Dodge".to_string(), 10)]),
            hp_lost: 4,
            hp_left: 16,
            max_hp: 20,
            died_to: None,
            sparks: 0,
            rested: 0,
            fights: fights
                .into_iter()
                .map(|keys| balance::Fight { keys, hp_lost: 0 })
                .collect(),
            hp_low: 16,
            won: Vec::new(),
            materials: 2,
            flees: 0,
            provoked: 0,
            walked: 0,
            stops: 0,
        }
    }

    #[test]
    fn the_keypress_spread_and_walk_are_over_cleared_floors_only() {
        let cleared = FloorRun {
            walked: 30,
            stops: 3,
            ..floor(100, Vec::new())
        };
        let dead = FloorRun {
            died_to: Some("goblin".to_string()),
            ..floor(5, Vec::new())
        };
        let run = DiveRun {
            start: BTreeMap::new(),
            floors: vec![cleared],
            ended: End::Depth,
        };
        let died = DiveRun {
            start: BTreeMap::new(),
            floors: vec![dead],
            ended: End::Died,
        };
        let summary = &floors(&[run, died])[0];
        assert_eq!(summary.reached, 2);
        assert_eq!(summary.keypresses.mean, 100.0);
        assert_eq!(summary.walk, 10.0);
    }

    #[test]
    fn an_after_build_is_dressed_from_its_start_builds_xp_per_floor() {
        // Two runs of two floors, each floor 30 Melee and 10 Dodge XP: per floor 30 and 10.
        let run = DiveRun {
            start: BTreeMap::from([("Melee".to_string(), 1250)]),
            floors: vec![floor(20, vec![6]), floor(20, vec![6])],
            ended: End::Depth,
        };
        let runs = [&run, &run];
        let mut build = balance_build();
        build.after = Some(10);
        // Ten dives of three floors: 30 floors. Melee 1250 + 900 = 2150 XP buys level 6 (1800,
        // not 7's 2450); Dodge 300 buys level 2 (200, not 3's 450).
        let grown = grow(&build, &runs, 3);
        assert_eq!(
            grown.skills,
            BTreeMap::from([("Dodge".to_string(), 2), ("Melee".to_string(), 6)])
        );
        // No dives: the start build's own levels, and what it never trained stays out.
        build.after = Some(0);
        let same = grow(&build, &runs, 3);
        assert_eq!(same.skills, BTreeMap::from([("Melee".to_string(), 5)]));
    }

    #[test]
    fn an_after_build_with_no_start_build_in_the_run_is_an_error() {
        let data = game::assembly::content::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data"),
        )
        .unwrap();
        let mut build = balance_build();
        build.after = Some(10);
        build.extends = Some("missing".into());
        let dive = Dive {
            name: "Caves".into(),
            dungeon: "Caves".into(),
            phase: None,
            floors: 1,
        };
        let dives = Dives {
            seeds: 1,
            full_seeds: 1,
            sets: vec![DiveSet {
                builds: vec![build.name.clone()],
                dives: vec![dive],
                levels: vec![Level::Start],
            }],
        };
        let err = measure(&data, &[build], &dives, 1, false).unwrap_err();
        assert!(err.contains("not in this run"), "{err}");
    }

    fn balance_build() -> Build {
        Build {
            name: "grown".into(),
            note: String::new(),
            extends: None,
            origin: None,
            skills: BTreeMap::new(),
            stats: None,
            equipment: None,
            techniques: Vec::new(),
            spells: Vec::new(),
            style: None,
            policy: vec![balance::Act::Bump],
            crafts: Vec::new(),
            tactics: Vec::new(),
            tier: Tier::Naive,
            after: None,
        }
    }

    fn row() -> DiveRow {
        let mut died = floor(20, vec![6]);
        died.died_to = Some("goblin".into());
        DiveRow {
            build: "bumper".into(),
            tier: Tier::Naive,
            level: game::balance::Level::Start,
            dive: Dive {
                name: "Caves".into(),
                dungeon: "Caves".into(),
                phase: None,
                floors: 2,
            },
            twins: Vec::new(),
            runs: vec![
                DiveRun {
                    start: BTreeMap::new(),
                    floors: vec![floor(30, vec![4, 8]), floor(40, vec![])],
                    ended: End::Depth,
                },
                DiveRun {
                    start: BTreeMap::new(),
                    floors: vec![floor(50, vec![3]), died],
                    ended: End::Died,
                },
            ],
        }
    }

    /// The Floors section's shape, pinned without running the bot.
    #[test]
    fn a_floors_table_shows_each_floor_and_how_dives_ended() {
        let mut out = String::new();
        report(&mut out, &[row()], 2, &Targets::default());
        let lines: Vec<&str> = out.lines().collect();
        for expected in [
            "### Caves",
            "| bumper | naive | 50% | 2 | never | goblin 50% |",
        ] {
            assert!(lines.contains(&expected), "{expected:?} not in\n{out}");
        }
    }

    #[test]
    fn variety_pools_the_turns_of_won_fights() {
        let kinds = |pairs: &[(&str, u32)]| {
            pairs
                .iter()
                .map(|&(kind, turns)| (kind.to_string(), turns))
                .collect::<BTreeMap<_, _>>()
        };
        let mut won = floor(10, vec![4, 4, 4]);
        // 18 bumps, 1 step back and 1 Trip are 20 acting turns: the other two hold exactly 5%.
        // The 4 approaches and the wait are left out of them.
        won.won = vec![
            kinds(&[("bump", 9), ("step back", 1), ("approach", 4)]),
            kinds(&[("bump", 9), ("Trip", 1), ("wait", 1)]),
        ];
        let run = DiveRun {
            start: BTreeMap::new(),
            floors: vec![won, floor(10, vec![2])],
            ended: End::Depth,
        };
        let variety = variety(&[run]);
        assert_eq!(variety.won, 2);
        assert_eq!(variety.kinds, 2.0);
        assert_eq!(variety.pooled, 3);
        assert_eq!(variety.most, Some(("bump".to_string(), 0.9)));
        assert_eq!(variety.approach, 0.2);

        // Approach, approach, bump, bump, Trip: two acting kinds, none counted for the walk.
        let mut one = floor(5, vec![5]);
        one.won = vec![kinds(&[("approach", 2), ("bump", 2), ("Trip", 1)])];
        let run = DiveRun {
            start: BTreeMap::new(),
            floors: vec![one],
            ended: End::Depth,
        };
        let variety = super::variety(&[run]);
        assert_eq!(variety.kinds, 2.0);
        assert_eq!(variety.pooled, 2);
        let (kind, share) = variety.most.unwrap();
        assert_eq!(kind, "bump");
        assert!((share - 2.0 / 3.0).abs() < 1e-9);
        assert!((variety.approach - 0.4).abs() < 1e-9);
        assert_eq!(super::variety(&[]), Variety::default());
    }

    #[test]
    fn floors_json_has_every_floor() {
        let json = json(&[row()], &Targets::default());
        assert_eq!(json.matches("\"reached\":2").count(), 2);
        assert!(json.contains("\"causes\":[[\"goblin\",1]]"));
        assert_eq!(
            json.matches(['{', '[']).count(),
            json.matches(['}', ']']).count()
        );
    }
}
