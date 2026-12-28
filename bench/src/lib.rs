//! Balance bench (docs/plans/balance.md): loads the builds and scenarios in `bench/`, runs each
//! build against each scenario through `game::balance` over many seeds, and writes the report. A
//! tool for changing content, not part of the game.

pub mod calibrate;
mod floors;
mod growth;
mod jobs;
pub mod lineage;
pub mod moved;
mod ratings;
pub mod raw;
mod stats;
pub mod sweep;
mod targets;

use std::fmt::Write as _;
use std::path::Path;

pub use floors::{DiveRow, DiveSet, Dives};
pub use targets::{LevelTarget, Reach, Targets, misses};

use game::Blueprints;
pub use game::balance::Tier;
use game::balance::{self, Build, Cost, Level, Scenario, Summary};
use serde::Deserialize;

/// The start of a fight: everything off recharge, every pool full.
pub const BURST: u64 = 1000;
/// A long fight: recharges, pools and ammunition come into it.
pub const SUSTAINED: u64 = 10_000;
/// Seeds `0..SEEDS` per run.
pub const SEEDS: u64 = 50;
/// How far above its peers' median damage a build is flagged.
pub const OUTLIER: f64 = 1.25;
/// How much better a peer must be, in some scenario, to count as dominating a
/// build: keeps two near-equal builds from flagging on noise.
pub const DOMINANCE: f64 = 0.05;

/// Everything in `bench/`.
#[derive(Debug, Clone)]
pub struct Bench {
    /// In file-name order.
    pub builds: Vec<Build>,
    pub scenarios: Vec<Scenario>,
    pub dives: Dives,
    pub targets: Targets,
    pub levels: Levels,
}

/// `bench/levels.ron`: the levels each measurement is taken at.
#[derive(Debug, Clone, Deserialize)]
pub struct Levels {
    /// What the indicator run measures every build at.
    pub indicator: Vec<Level>,
    /// The doll sweep's first and last level.
    pub sweep: (u32, u32),
    pub sweep_seeds: u64,
}

impl Bench {
    /// Every build at every indicator level: what a row of the doll tables is. An "after N
    /// dives" build is dived only: its skills are made from its start build's runs.
    pub fn cells(&self) -> Vec<(&Build, Level)> {
        self.builds
            .iter()
            .filter(|build| build.after.is_none())
            .flat_map(|build| {
                self.levels
                    .indicator
                    .iter()
                    .map(move |&level| (build, level))
            })
            .collect()
    }
}

/// Reads `dir/builds/*.ron`, `dir/scenarios.ron`, `dir/dives.ron` and
/// `dir/targets.ron`.
pub fn load(dir: &Path) -> Result<Bench, String> {
    let read = |path: &Path| {
        std::fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))
    };
    let mut paths: Vec<_> = std::fs::read_dir(dir.join("builds"))
        .map_err(|err| format!("{}: {err}", dir.join("builds").display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "ron"))
        .collect();
    paths.sort();
    // As content is written: an optional field is just its value.
    let ron =
        ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    let builds = paths
        .iter()
        .map(|path| {
            ron.from_str(&read(path)?)
                .map_err(|err| format!("{}: {err}", path.display()))
        })
        .collect::<Result<Vec<Build>, String>>()?;
    check_extends(&builds)?;
    for build in &builds {
        build.check_tier()?;
    }
    let path = dir.join("scenarios.ron");
    let scenarios =
        ron::from_str(&read(&path)?).map_err(|err| format!("{}: {err}", path.display()))?;
    let path = dir.join("dives.ron");
    let dives = ron
        .from_str(&read(&path)?)
        .map_err(|err| format!("{}: {err}", path.display()))?;
    let path = dir.join("targets.ron");
    let targets = ron
        .from_str(&read(&path)?)
        .map_err(|err| format!("{}: {err}", path.display()))?;
    let path = dir.join("levels.ron");
    let levels = ron
        .from_str(&read(&path)?)
        .map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(Bench {
        builds,
        scenarios,
        dives,
        targets,
        levels,
    })
}

/// Every `extends` names a build, and following them never loops: a typo or a cycle would hide a
/// pair from the dominance check (docs/plans/fair-bench.md) without a word.
fn check_extends(builds: &[Build]) -> Result<(), String> {
    for build in builds {
        if build.after.is_some() {
            let start = build
                .extends
                .as_ref()
                .and_then(|name| builds.iter().find(|b| &b.name == name));
            match start {
                None => {
                    return Err(format!(
                        "build {:?} is after dives, so it must extend its start build",
                        build.name
                    ));
                }
                Some(start) if start.tier != build.tier || start.after.is_some() => {
                    return Err(format!(
                        "build {:?} grows from {:?}, which must be a start build of the same tier",
                        build.name, start.name
                    ));
                }
                Some(_) => {}
            }
        }
        let mut at = build;
        for _ in 0..=builds.len() {
            let Some(next) = &at.extends else { break };
            at = builds.iter().find(|b| &b.name == next).ok_or_else(|| {
                format!("build {:?} extends {next:?}, which is no build", at.name)
            })?;
            if at.name == build.name {
                return Err(format!(
                    "build {:?} extends itself through a cycle",
                    build.name
                ));
            }
        }
        if at.extends.is_some() {
            return Err(format!("build {:?} extends in a cycle", build.name));
        }
    }
    Ok(())
}

/// What a run is narrowed to (docs/plans/bench-cli.md); empty lists keep everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Narrow {
    pub builds: Vec<String>,
    pub scenarios: Vec<String>,
    pub dives: Vec<String>,
    /// Only the dolls (`--dolls`) or only the dives (`--dives`).
    pub part: Option<Part>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Dolls,
    Dives,
}

impl Narrow {
    /// Nothing narrowed: the full run the committed report is.
    pub fn is_full(&self) -> bool {
        *self == Self::default()
    }
}

/// `bench` with only what `narrow` names. Naming a scenario and no dive runs only the dolls, and
/// the other way round. An unknown name is an error listing the known ones.
pub fn narrow(mut bench: Bench, narrow: &Narrow) -> Result<Bench, String> {
    let known = |kind: &str, wanted: &[String], names: Vec<&str>| match wanted
        .iter()
        .find(|name| !names.contains(&name.as_str()))
    {
        Some(name) => Err(format!("no {kind} {name:?}; known: {}", names.join(", "))),
        None => Ok(()),
    };
    known(
        "build",
        &narrow.builds,
        bench.builds.iter().map(|b| b.name.as_str()).collect(),
    )?;
    known(
        "scenario",
        &narrow.scenarios,
        bench.scenarios.iter().map(|s| s.name.as_str()).collect(),
    )?;
    let mut dive_names: Vec<&str> = bench
        .dives
        .sets
        .iter()
        .flat_map(|set| set.dives.iter().map(|dive| dive.name.as_str()))
        .collect();
    dive_names.sort_unstable();
    dive_names.dedup();
    known("dive", &narrow.dives, dive_names)?;
    let keep =
        |wanted: &[String], name: &str| wanted.is_empty() || wanted.iter().any(|w| w == name);
    bench
        .builds
        .retain(|build| keep(&narrow.builds, &build.name));
    bench
        .scenarios
        .retain(|scenario| keep(&narrow.scenarios, &scenario.name));
    for set in &mut bench.dives.sets {
        set.builds.retain(|build| keep(&narrow.builds, build));
        set.dives.retain(|dive| keep(&narrow.dives, &dive.name));
    }
    bench
        .dives
        .sets
        .retain(|set| !set.builds.is_empty() && !set.dives.is_empty());
    let dolls_only = narrow.part == Some(Part::Dolls)
        || (!narrow.scenarios.is_empty() && narrow.dives.is_empty());
    let dives_only = narrow.part == Some(Part::Dives)
        || (!narrow.dives.is_empty() && narrow.scenarios.is_empty());
    if dolls_only {
        bench.dives.sets.clear();
    }
    if dives_only {
        bench.scenarios.clear();
    }
    Ok(bench)
}

/// One build against one scenario, both windows.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The build's own name; `name` adds the level.
    pub build: String,
    pub level: Level,
    pub scenario: String,
    pub burst: Summary,
    pub sustained: Summary,
}

impl Row {
    /// What the report calls the row: `"<build>"` at `Start`, else `"<build> @<L>"`.
    pub fn name(&self) -> String {
        self.level.name(&self.build)
    }
}

/// Every build against every scenario, over seeds `0..seeds`.
pub fn measure(blueprints: &Blueprints, bench: &Bench, seeds: u64) -> Result<Vec<Row>, String> {
    let cells: Vec<(&Scenario, &Build, Level)> = bench
        .scenarios
        .iter()
        .flat_map(|scenario| {
            bench
                .cells()
                .into_iter()
                .map(move |(build, level)| (scenario, build, level))
        })
        .collect();
    // Every cell's burst seeds, then its sustained ones: one run a job.
    let jobs: Vec<(&Scenario, &Build, Level, u64, u64)> = cells
        .iter()
        .flat_map(|&(scenario, build, level)| {
            [BURST, SUSTAINED].into_iter().flat_map(move |ticks| {
                (0..seeds).map(move |seed| (scenario, build, level, ticks, seed))
            })
        })
        .collect();
    let runs = jobs::run_all(
        "dolls",
        &jobs,
        |&(scenario, build, level, ticks, seed)| {
            format!(
                "{} vs {} ({ticks} ticks) seed {seed}",
                level.name(&build.name),
                scenario.name
            )
        },
        |&(scenario, build, level, ticks, seed)| {
            balance::run(blueprints, (build, level), scenario, ticks, seed)
        },
    )?;
    // Cell `i`'s burst runs are window `2i`, its sustained ones `2i + 1`.
    let per = runs.len() / (2 * cells.len()).max(1);
    let window = |w: usize| balance::summarize(&runs[w * per..(w + 1) * per]);
    let rows = cells
        .iter()
        .enumerate()
        .map(|(i, &(scenario, build, level))| Row {
            build: build.name.clone(),
            level,
            scenario: scenario.name.clone(),
            burst: window(2 * i),
            sustained: window(2 * i + 1),
        })
        .collect();
    Ok(rows)
}

/// Every set's builds through its dives (`dives.ron`), over seeds `0..seeds`; `twins` also plays
/// each frozen (the report run's, for the growth statistics).
pub fn measure_dives(
    blueprints: &Blueprints,
    bench: &Bench,
    seeds: u64,
    twins: bool,
) -> Result<Vec<DiveRow>, String> {
    floors::measure(blueprints, &bench.builds, &bench.dives, seeds, twins)
}

/// The report, as markdown: the headlines (docs/plans/balance-stats.md, Decisions), a row a build
/// then the floors (`dives`, played over `dive_seeds`). The numbers behind it are `json`'s.
pub fn report(
    blueprints: &Blueprints,
    bench: &Bench,
    rows: &[Row],
    dives: &[DiveRow],
    (seeds, dive_seeds): (u64, u64),
) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Balance report\n");
    let _ = writeln!(
        out,
        "Generated by `cargo balance`; do not edit. Headlines only: the per-scenario tables, \
         spending and cost are in `bench/report.json` and the page. {seeds} seeds per cell.\n"
    );
    let costs = costs(blueprints, bench);
    if let Some(first) = bench.scenarios.first() {
        headlines(&mut out, bench, &costs, rows, first);
    }
    floors::report(&mut out, dives, dive_seeds, &bench.targets);
    if let Ok(rated) = ratings::measure(blueprints, bench) {
        ratings::report(&mut out, &rated);
    }
    out
}

/// The scenario whose damage taken the headlines show.
const SPARRING: &str = "One sparring doll, adjacent";

/// One row per build at each level: what it costs, what it deals in the reference scenario
/// (`reference`, sustained window: median and 10th–90th percentile of damage per turn), what it
/// takes from the sparring doll, and its flags. The needs of each build are in the JSON.
fn headlines(out: &mut String, bench: &Bench, costs: &[Cost], rows: &[Row], reference: &Scenario) {
    let standing = standing(bench, costs, rows, reference);
    let beaten = dominated(bench, costs, rows, &bench.scenarios);
    let _ = writeln!(out, "## Builds\n");
    let _ = writeln!(
        out,
        "Damage per turn (100 ticks) over the first {SUSTAINED} ticks against \"{}\": median \
         (10th–90th percentile). Taken is the health lost per turn to \"{SPARRING}\". Flags: \
         outlier ({OUTLIER}× its peers' median damage, peers within a factor of two of its XP), \
         dominated by a peer ({:.0}% better somewhere, no worse anywhere), dry (ran out of mana, \
         stamina or arrows in at least half the runs; \"in burst\" within the first {BURST} \
         ticks).\n",
        reference.name,
        DOMINANCE * 100.0
    );
    let _ = writeln!(
        out,
        "| build | XP to build | damage per turn | taken | flags |\n|---|---|---|---|---|"
    );
    for (((build, level), cost), standing) in bench.cells().into_iter().zip(costs).zip(&standing) {
        let find = |scenario: &str| {
            rows.iter().find(|row| {
                row.scenario == scenario && row.build == build.name && row.level == level
            })
        };
        let name = level.name(&build.name);
        let mut flags: Vec<String> = Vec::new();
        if standing.is_some_and(|s| s >= OUTLIER) {
            flags.push("outlier".to_string());
        }
        let by: Vec<&str> = beaten
            .iter()
            .filter(|(who, _)| *who == name)
            .map(|(_, by)| by.as_str())
            .collect();
        if !by.is_empty() {
            flags.push(format!("dominated by {}", by.join(", ")));
        }
        let dealt = find(&reference.name).map_or_else(
            || "—".to_string(),
            |row| {
                let s = &row.sustained;
                let dry: Vec<String> = [
                    ("mana", s.mana),
                    ("stamina", s.stamina),
                    ("arrows", s.arrows),
                ]
                .into_iter()
                .filter(|(_, use_)| use_.dry >= 0.5)
                .map(|(what, use_)| {
                    let burst = use_.dry_at.is_some_and(|at| at < BURST as f64);
                    format!("dry: {what}{}", if burst { " in burst" } else { "" })
                })
                .collect();
                flags.extend(dry);
                format!("{:.2} ({:.2}–{:.2})", s.median, s.low, s.high)
            },
        );
        let taken = find(SPARRING).map_or_else(
            || "—".to_string(),
            |row| format!("{:.2}", row.sustained.taken),
        );
        let _ = writeln!(
            out,
            "| {name} | {} | {dealt} | {taken} | {} |",
            cost.xp,
            flags.join("; ")
        );
    }
}

/// What each of `bench.cells()` costs to reach, in the cells' order.
fn costs(blueprints: &Blueprints, bench: &Bench) -> Vec<Cost> {
    bench
        .cells()
        .into_iter()
        .map(|(build, level)| balance::cost(blueprints, build, level))
        .collect()
}

/// Each build's damage per turn (sustained, against `scenario`) as a
/// multiple of its peers' median: builds whose XP to build is within a
/// factor of two of its own. XP grows steeply with level, so only builds
/// about as hard to reach are compared; `None` without two peers, or for a
/// build of no skill.
pub fn standing(
    bench: &Bench,
    costs: &[Cost],
    rows: &[Row],
    scenario: &Scenario,
) -> Vec<Option<f64>> {
    let dealt = |build: &Build, level: Level| {
        rows.iter()
            .find(|row| {
                row.scenario == scenario.name && row.build == build.name && row.level == level
            })
            .map_or(0.0, |row| row.sustained.mean)
    };
    let cells = bench.cells();
    cells
        .iter()
        .zip(costs)
        .map(|(&(build, level), cost)| {
            if cost.xp == 0 {
                return None;
            }
            // Only rows at the same level are compared.
            let mut peers: Vec<f64> = cells
                .iter()
                .zip(costs)
                .filter(|((other, at), peer)| {
                    *at == level
                        && other.name != build.name
                        && peer.xp > 0
                        && peer.xp * 2 >= cost.xp
                        && peer.xp <= cost.xp * 2
                })
                .map(|(&(other, at), _)| dealt(other, at))
                .collect();
            if peers.len() < 2 {
                return None;
            }
            peers.sort_by(f64::total_cmp);
            let median = peers[peers.len() / 2];
            (median > 0.0).then(|| dealt(build, level) / median)
        })
        .collect()
}

/// Whether `a` extends `b` or `b` extends `a`, through any number of steps:
/// such a pair differ by investment, not by dominance.
fn related(builds: &[Build], a: &Build, b: &Build) -> bool {
    let reaches = |from: &Build, to: &str| {
        let mut at = from;
        let mut steps = 0usize;
        while let Some(next) = &at.extends {
            steps += 1;
            if steps > game::MAX_ITERATIONS {
                return false;
            }
            if next == to {
                return true;
            }
            match builds.iter().find(|build| &build.name == next) {
                Some(build) => at = build,
                None => return false,
            }
        }
        false
    };
    reaches(a, &b.name) || reaches(b, &a.name)
}

/// Pairs `(dominated, by)`: among peers (as in `standing`; 0-XP builds among
/// themselves), in every scenario the second deals at least as much and takes
/// no more, and in at least one is better by `DOMINANCE`. Builds related by
/// `extends` are never compared, nor a pair missing a row in some scenario.
pub fn dominated(
    bench: &Bench,
    costs: &[Cost],
    rows: &[Row],
    scenarios: &[Scenario],
) -> Vec<(String, String)> {
    let row = |build: &Build, level: Level, scenario: &Scenario| {
        rows.iter().find(|row| {
            row.scenario == scenario.name && row.build == build.name && row.level == level
        })
    };
    let peers = |a: u32, b: u32| {
        if a == 0 || b == 0 {
            a == b
        } else {
            a * 2 >= b && b * 2 >= a
        }
    };
    let mut out = Vec::new();
    if scenarios.is_empty() {
        return out;
    }
    let cells = bench.cells();
    for (&(loser, at), lost) in cells.iter().zip(costs) {
        for (&(winner, with), won) in cells.iter().zip(costs) {
            // Only rows at the same level are compared.
            if at != with
                || loser.name == winner.name
                || !peers(lost.xp, won.xp)
                || loser.tier != winner.tier
                || related(&bench.builds, loser, winner)
            {
                continue;
            }
            let mut clear = false;
            let beats = scenarios.iter().all(|scenario| {
                let (Some(l), Some(w)) = (row(loser, at, scenario), row(winner, at, scenario))
                else {
                    return false;
                };
                let (l, w) = (&l.sustained, &w.sustained);
                clear |= (w.mean > l.mean && w.mean >= l.mean * (1.0 + DOMINANCE))
                    || (w.taken < l.taken && w.taken <= l.taken * (1.0 - DOMINANCE));
                w.mean >= l.mean && w.taken <= l.taken
            });
            if beats && clear {
                out.push((at.name(&loser.name), at.name(&winner.name)));
            }
        }
    }
    out
}

/// Every number the report has, as JSON, for anything that draws it (the
/// page, `page.html`). Written by hand: the shape is small and fixed.
pub fn json(
    blueprints: &Blueprints,
    bench: &Bench,
    rows: &[Row],
    dives: &[DiveRow],
    seeds: u64,
) -> String {
    let costs = costs(blueprints, bench);
    let dominated: Vec<String> = dominated(bench, &costs, rows, &bench.scenarios)
        .into_iter()
        .map(|(build, by)| format!("{{\"build\":{},\"by\":{}}}", text(&build), text(&by)))
        .collect();
    let standing = bench
        .scenarios
        .first()
        .map_or_else(Vec::new, |first| standing(bench, &costs, rows, first));
    let builds: Vec<String> = bench
        .cells()
        .into_iter()
        .zip(&costs)
        .zip(standing.iter().copied().chain(std::iter::repeat(None)))
        .map(|(((build, level), cost), standing)| {
            let needs: Vec<String> = cost
                .needs
                .iter()
                .map(|need| {
                    let from: Vec<String> = need.from.iter().map(|f| text(f)).collect();
                    format!(
                        "{{\"thing\":{},\"from\":[{}]}}",
                        text(&need.thing),
                        from.join(",")
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"note\":{},\"xp\":{},\"standing\":{},\"needs\":[{}]}}",
                text(&level.name(&build.name)),
                text(&build.note),
                cost.xp,
                standing.map_or_else(|| "null".to_string(), number),
                needs.join(",")
            )
        })
        .collect();
    let scenarios: Vec<String> = bench.scenarios.iter().map(|s| text(&s.name)).collect();
    let rows: Vec<String> = rows
        .iter()
        .map(|row| {
            format!(
                "{{\"build\":{},\"scenario\":{},\"burst\":{},\"sustained\":{}}}",
                text(&row.build),
                text(&row.scenario),
                summary(&row.burst),
                summary(&row.sustained)
            )
        })
        .collect();
    format!(
        "{{\"seeds\":{seeds},\"burst\":{BURST},\"sustained\":{SUSTAINED},\"outlier\":{OUTLIER},\
         \"dominance\":{DOMINANCE},\"builds\":[{}],\"scenarios\":[{}],\"rows\":[{}],\
         \"dominated\":[{}],\"dives\":{}}}\n",
        builds.join(","),
        scenarios.join(","),
        rows.join(","),
        dominated.join(","),
        floors::json(dives, &bench.targets)
    )
}

fn summary(s: &Summary) -> String {
    let usage = |u: &balance::Use| {
        format!(
            "{{\"spent\":{},\"dry\":{},\"dry_at\":{}}}",
            number(u.spent),
            number(u.dry),
            u.dry_at.map_or_else(|| "null".to_string(), number)
        )
    };
    format!(
        "{{\"mean\":{},\"low\":{},\"high\":{},\"landed\":{},\"grazed\":{},\
         \"mana\":{},\"stamina\":{},\"arrows\":{},\"arrows_broken\":{},\"health\":{},\"taken\":{}}}",
        number(s.mean),
        number(s.low),
        number(s.high),
        number(s.landed),
        number(s.grazed),
        usage(&s.mana),
        usage(&s.stamina),
        usage(&s.arrows),
        number(s.arrows_broken),
        number(s.health),
        number(s.taken)
    )
}

/// A JSON number, rounded so the file diffs quietly.
fn number(value: f64) -> String {
    if value.is_finite() {
        format!("{:.4}", value)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    } else {
        "null".to_string()
    }
}

/// A JSON string.
fn text(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            // Never close the page's <script> early.
            '<' => out.push_str("\\u003c"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The page template with `report` (and the committed one, `previous`, to
/// show what moved) and the report run's `raw` rows and statistics filled in.
pub fn page(template: &str, report: &str, previous: Option<&str>, raw: &str) -> String {
    template
        .replace("/*RAW*/null", raw.trim())
        .replace("/*REPORT*/null", report.trim())
        .replace("/*PREVIOUS*/null", previous.map_or("null", str::trim))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
    }

    fn data() -> Blueprints {
        game::assembly::content::load(&dir().join("../data")).unwrap()
    }

    fn named(name: &str, extends: Option<&str>) -> Build {
        Build {
            name: name.into(),
            note: String::new(),
            extends: extends.map(Into::into),
            origin: None,
            skills: Default::default(),
            stats: None,
            equipment: None,
            techniques: vec![],
            spells: vec![],
            style: None,
            policy: vec![game::balance::Act::Bump],
            crafts: vec![],
            tactics: Vec::new(),
            tier: Tier::Naive,
            after: None,
        }
    }

    #[test]
    fn extends_must_name_a_build_and_never_loop() {
        let ok = [
            named("a", None),
            named("b", Some("a")),
            named("c", Some("b")),
        ];
        assert!(check_extends(&ok).is_ok());
        let unknown = check_extends(&[named("a", Some("nope"))]).unwrap_err();
        assert!(unknown.contains("no build"), "{unknown}");
        let cycle = [
            named("a", Some("c")),
            named("b", Some("a")),
            named("c", Some("b")),
        ];
        assert!(check_extends(&cycle).unwrap_err().contains("cycle"));
        let itself = check_extends(&[named("a", Some("a"))]).unwrap_err();
        assert!(itself.contains("cycle"), "{itself}");
    }

    #[test]
    fn an_after_build_must_extend_a_start_build_of_its_tier() {
        let mut after = named("a after 10", Some("a"));
        after.after = Some(10);
        assert!(check_extends(&[named("a", None), after.clone()]).is_ok());
        let mut orphan = after.clone();
        orphan.extends = None;
        let err = check_extends(&[named("a", None), orphan]).unwrap_err();
        assert!(err.contains("must extend"), "{err}");
        let mut careful = named("a", None);
        careful.tier = Tier::Careful;
        let err = check_extends(&[careful, after]).unwrap_err();
        assert!(err.contains("same tier"), "{err}");
    }

    /// `builds` are `(name, extends, xp)`; `table` is `(build, scenario, dealt, taken)`.
    fn pairs(
        builds: &[(&str, Option<&str>, u32)],
        table: &[(&str, usize, f64, f64)],
    ) -> Vec<(String, String)> {
        let scenarios: Vec<Scenario> = ["near", "far"]
            .into_iter()
            .map(|name| Scenario {
                name: name.into(),
                dolls: vec![],
            })
            .collect();
        let bench = Bench {
            builds: builds.iter().map(|&(n, e, _)| named(n, e)).collect(),
            scenarios: scenarios.clone(),
            dives: Dives::default(),
            targets: Targets::default(),
            levels: one_level(),
        };
        let costs: Vec<Cost> = builds
            .iter()
            .map(|&(.., xp)| Cost { xp, needs: vec![] })
            .collect();
        let rows: Vec<Row> = table
            .iter()
            .map(|&(build, scenario, dealt, taken)| Row {
                build: build.into(),
                level: Level::Start,
                scenario: scenarios[scenario].name.clone(),
                burst: Summary::default(),
                sustained: Summary {
                    mean: dealt,
                    taken,
                    ..Summary::default()
                },
            })
            .collect();
        dominated(&bench, &costs, &rows, &scenarios)
    }

    fn one_level() -> Levels {
        Levels {
            indicator: vec![Level::Start],
            sweep: (1, 15),
            sweep_seeds: 1,
        }
    }

    /// A row at one level is never beaten by a row at another: the higher
    /// level would win only by its investment.
    #[test]
    fn rows_of_different_levels_are_never_paired() {
        let scenario = Scenario {
            name: "near".into(),
            dolls: vec![],
        };
        let bench = Bench {
            builds: vec![named("a", None), named("b", None)],
            scenarios: vec![scenario.clone()],
            dives: Dives::default(),
            targets: Targets::default(),
            levels: Levels {
                indicator: vec![Level::Start, Level::At(10)],
                ..one_level()
            },
        };
        // Cells: a, a @10, b, b @10; all peers by cost.
        let costs: Vec<Cost> = (0..4)
            .map(|_| Cost {
                xp: 100,
                needs: vec![],
            })
            .collect();
        let row = |build: &str, level, mean| Row {
            build: build.into(),
            level,
            scenario: scenario.name.clone(),
            burst: Summary::default(),
            sustained: Summary {
                mean,
                taken: 1.0,
                ..Summary::default()
            },
        };
        let rows = [
            row("a", Level::Start, 5.0),
            row("a", Level::At(10), 9.0),
            row("b", Level::Start, 5.0),
            row("b", Level::At(10), 9.0),
        ];
        assert_eq!(dominated(&bench, &costs, &rows, &bench.scenarios), vec![]);
        // The same numbers within one level do pair: the test can fail.
        let rows = [
            row("a", Level::Start, 5.0),
            row("b", Level::Start, 9.0),
            row("a", Level::At(10), 9.0),
            row("b", Level::At(10), 9.0),
        ];
        assert_eq!(
            dominated(&bench, &costs, &rows, &[scenario]),
            vec![("a".to_string(), "b".to_string())]
        );
    }

    /// A row's tier is never guessed: a careful build plays with `Chokepoint`, and one
    /// without it is refused on load, before anything else is read.
    #[test]
    fn a_careful_build_without_chokepoint_fails_to_load() {
        let mut careful = named("a (careful)", None);
        careful.tier = Tier::Careful;
        let err = careful.check_tier().unwrap_err();
        assert!(err.contains("Chokepoint"), "{err}");
        careful.tactics = vec![game::balance::Tactic::Chokepoint];
        assert!(careful.check_tier().is_ok());

        let root = std::env::temp_dir().join(format!("bench-tier-{}", std::process::id()));
        let builds = root.join("builds");
        std::fs::create_dir_all(&builds).unwrap();
        std::fs::write(
            builds.join("a.ron"),
            "(name: \"a (careful)\", note: \"\", policy: [Bump], tier: Careful)",
        )
        .unwrap();
        let err = load(&root).map(|_| ()).unwrap_err();
        let _ = std::fs::remove_dir_all(&root);
        assert!(err.contains("Chokepoint"), "{err}");
    }

    /// Tiers are compared within themselves: a careful row that beats a naive one
    /// everywhere is not a dominance, only the tactic at work.
    #[test]
    fn naive_and_careful_rows_are_never_paired() {
        let scenario = Scenario {
            name: "near".into(),
            dolls: vec![],
        };
        let mut careful = named("b", None);
        careful.tier = Tier::Careful;
        careful.tactics = vec![game::balance::Tactic::Chokepoint];
        let mut bench = Bench {
            builds: vec![named("a", None), careful],
            scenarios: vec![scenario.clone()],
            dives: Dives::default(),
            targets: Targets::default(),
            levels: one_level(),
        };
        let costs = vec![
            Cost {
                xp: 100,
                needs: vec![],
            };
            2
        ];
        let row = |build: &str, mean| Row {
            build: build.into(),
            level: Level::Start,
            scenario: scenario.name.clone(),
            burst: Summary::default(),
            sustained: Summary {
                mean,
                taken: 1.0,
                ..Summary::default()
            },
        };
        let rows = [row("a", 5.0), row("b", 9.0)];
        assert_eq!(dominated(&bench, &costs, &rows, &bench.scenarios), vec![]);
        // The same numbers within one tier do pair: the test can fail.
        bench.builds[1] = named("b", None);
        assert_eq!(
            dominated(&bench, &costs, &rows, &bench.scenarios),
            vec![("a".to_string(), "b".to_string())]
        );
    }

    #[test]
    fn a_build_beaten_everywhere_by_a_peer_is_dominated() {
        let builds = [("a", None, 100), ("b", None, 150)];
        let found = pairs(
            &builds,
            &[
                ("a", 0, 5.0, 1.0),
                ("a", 1, 5.0, 1.0),
                ("b", 0, 6.0, 1.0),
                ("b", 1, 5.0, 1.0),
            ],
        );
        assert_eq!(found, [("a".to_string(), "b".to_string())]);
        // Better on taken alone counts too.
        let found = pairs(
            &builds,
            &[
                ("a", 0, 5.0, 1.0),
                ("a", 1, 5.0, 1.0),
                ("b", 0, 5.0, 0.5),
                ("b", 1, 5.0, 1.0),
            ],
        );
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn one_scenario_favouring_the_other_build_spares_it() {
        let builds = [("a", None, 100), ("b", None, 100)];
        let found = pairs(
            &builds,
            &[
                ("a", 0, 5.0, 1.0),
                ("a", 1, 5.0, 1.0),
                ("b", 0, 9.0, 1.0),
                ("b", 1, 4.9, 1.0),
            ],
        );
        assert!(found.is_empty());
        // Dealing more but taking more is a trade, not dominance.
        let found = pairs(
            &builds,
            &[
                ("a", 0, 5.0, 1.0),
                ("a", 1, 5.0, 1.0),
                ("b", 0, 9.0, 2.0),
                ("b", 1, 9.0, 2.0),
            ],
        );
        assert!(found.is_empty());
    }

    #[test]
    fn a_win_inside_the_margin_is_noise() {
        let builds = [("a", None, 100), ("b", None, 100)];
        let found = pairs(
            &builds,
            &[
                ("a", 0, 5.0, 1.0),
                ("a", 1, 5.0, 1.0),
                ("b", 0, 5.2, 0.98),
                ("b", 1, 5.0, 1.0),
            ],
        );
        assert!(found.is_empty());
    }

    #[test]
    fn a_build_and_what_it_extends_are_not_compared() {
        let builds = [
            ("a", None, 100),
            ("b", Some("a"), 150),
            ("c", Some("b"), 180),
        ];
        let table: Vec<(&str, usize, f64, f64)> = [("a", 1.0), ("b", 2.0), ("c", 3.0)]
            .into_iter()
            .flat_map(|(n, dealt)| [(n, 0, dealt, 1.0), (n, 1, dealt, 1.0)])
            .collect();
        // `c` beats `a` through `b`: investment.
        assert!(pairs(&builds, &table).is_empty());
        let unrelated = [("a", None, 100), ("b", None, 150), ("c", None, 180)];
        assert_eq!(pairs(&unrelated, &table).len(), 3);
    }

    #[test]
    fn only_peers_are_compared() {
        let table = [
            ("a", 0, 1.0, 1.0),
            ("a", 1, 1.0, 1.0),
            ("b", 0, 9.0, 1.0),
            ("b", 1, 9.0, 1.0),
        ];
        // XP more than a factor of two apart; and none against some.
        assert!(pairs(&[("a", None, 100), ("b", None, 300)], &table).is_empty());
        assert!(pairs(&[("a", None, 0), ("b", None, 300)], &table).is_empty());
        assert_eq!(pairs(&[("a", None, 0), ("b", None, 0)], &table).len(), 1);
    }

    #[test]
    fn every_build_and_scenario_loads_and_runs() {
        let bench = load(&dir()).unwrap();
        assert!(!bench.builds.is_empty() && !bench.scenarios.is_empty());
        // Whether each build dresses and each scenario stands up, which a moment shows: what they
        // deal is the bench's own run. Every pair of them would say no more.
        let (data, cells) = (data(), bench.cells());
        let each_build = cells.iter().map(|&cell| (cell, &bench.scenarios[0]));
        let each_scenario = bench.scenarios.iter().map(|scenario| (cells[0], scenario));
        for (cell, scenario) in each_build.chain(each_scenario) {
            balance::run(&data, cell, scenario, 100, 0).unwrap();
        }
        // No seeds: only that every dive names a build that exists.
        assert!(!measure_dives(&data, &bench, 0, false).unwrap().is_empty());
    }

    #[test]
    fn narrowing_keeps_only_what_is_named() {
        let full = load(&dir()).unwrap();
        let build = full.builds[0].name.clone();
        let dive = full.dives.sets[0].dives[0].name.clone();
        let only = |narrowed: Narrow| narrow(full.clone(), &narrowed).unwrap();

        let one = only(Narrow {
            builds: vec![build.clone()],
            ..Narrow::default()
        });
        assert_eq!(one.builds.len(), 1);
        assert_eq!(one.scenarios.len(), full.scenarios.len());
        assert!(
            one.dives
                .sets
                .iter()
                .all(|set| set.builds == [build.clone()])
        );

        // A dive named and no scenario: only the dives, only that one.
        let dives = only(Narrow {
            dives: vec![dive.clone()],
            ..Narrow::default()
        });
        assert!(dives.scenarios.is_empty());
        assert!(
            dives
                .dives
                .sets
                .iter()
                .flat_map(|set| &set.dives)
                .all(|d| d.name == dive)
        );

        let dolls = only(Narrow {
            part: Some(Part::Dolls),
            ..Narrow::default()
        });
        assert!(dolls.dives.sets.is_empty());
        assert!(Narrow::default().is_full());

        let err = narrow(
            full,
            &Narrow {
                builds: vec!["nobody".into()],
                ..Narrow::default()
            },
        )
        .unwrap_err();
        assert!(err.starts_with("no build \"nobody\"; known: "), "{err}");
    }

    /// The report's shape, pinned without running the bench.
    #[test]
    fn a_report_puts_damage_next_to_cost() {
        let bench = load(&dir()).unwrap();
        let bench = Bench {
            builds: bench
                .builds
                .into_iter()
                .filter(|build| ["sabre", "wanderer"].contains(&build.name.as_str()))
                .collect(),
            scenarios: bench.scenarios.into_iter().take(1).collect(),
            dives: Dives::default(),
            targets: Targets::default(),
            levels: one_level(),
        };
        let summary = |mean| Summary {
            mean,
            median: mean,
            low: mean - 1.0,
            high: mean + 1.0,
            landed: 0.9,
            grazed: 0.05,
            ..Summary::default()
        };
        let rows: Vec<Row> = [("sabre", 4.5), ("wanderer", 2.0)]
            .into_iter()
            .map(|(build, mean)| Row {
                build: build.into(),
                level: Level::Start,
                scenario: bench.scenarios[0].name.clone(),
                burst: summary(mean + 0.25),
                sustained: summary(mean),
            })
            .collect();
        let report = report(&data(), &bench, &rows, &[], (3, 3));
        let lines: Vec<&str> = report.lines().collect();
        for expected in [
            "| sabre | 5000 | 4.50 (3.50–5.50) | — |  |",
            "| wanderer | 0 | 2.00 (1.00–3.00) | — |  |",
        ] {
            assert!(lines.contains(&expected), "{expected:?} not in\n{report}");
        }
        assert!(
            !lines.iter().any(|line| line.starts_with("## What it")),
            "the per-scenario tables are the page's"
        );
    }

    #[test]
    fn json_text_and_numbers_are_escaped_and_rounded() {
        assert_eq!(text("a \"b\" \\ <c>\n"), r#""a \"b\" \\ \u003cc>\n""#);
        assert_eq!(number(2.5), "2.5");
        assert_eq!(number(1.0 / 3.0), "0.3333");
        assert_eq!(number(4.0), "4");
        assert_eq!(number(f64::NAN), "null");
    }

    #[test]
    fn the_page_template_is_filled_in_full() {
        let template = std::fs::read_to_string(dir().join("page.html")).unwrap();
        assert!(template.contains("/*REPORT*/null") && template.contains("/*PREVIOUS*/null"));
        assert!(template.contains("/*RAW*/null"));
        assert!(
            template.contains("<!--READING-->"),
            "the skill writes its reading there"
        );
        // One row fills the page as well as all of them.
        let mut bench = load(&dir()).unwrap();
        bench.builds.truncate(1);
        bench.scenarios.truncate(1);
        let rows = measure(&data(), &bench, 1).unwrap();
        assert_eq!(rows.len(), bench.cells().len());
        let numbers = json(&data(), &bench, &rows, &[], 1);
        let raw = raw::json(&[], None);
        let page = page(&template, &numbers, Some(&numbers), &raw);
        assert!(!page.contains("/*REPORT*/") && !page.contains("/*PREVIOUS*/"));
        assert!(!page.contains("/*RAW*/"));
        assert_eq!(page.matches(numbers.trim()).count(), 2);
        assert_eq!(page.matches(raw.trim()).count(), 1);
        let opens = numbers.matches(['{', '[']).count();
        let closes = numbers.matches(['}', ']']).count();
        assert_eq!(opens, closes);
        for key in [
            "\"seeds\":1",
            "\"builds\":[",
            "\"rows\":[",
            "\"dry_at\":",
            "\"dives\":{\"rows\":[",
            "\"off_target\":[",
        ] {
            assert!(numbers.contains(key), "{key}");
        }
    }
}
