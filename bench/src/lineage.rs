//! The lineage bot (docs/plans/lineage-first.md, slice 6): the competent bot lives [`LIVES`] lives
//! in a row, each from the lineage the last left, and the report says how often a later life meets
//! what an earlier one caused. The only automated judge of the bet.

use std::fmt::Write as _;

use game::Blueprints;
use game::balance::{self, Build, Level, LifeRun, Tier};
use game::legacy::Lineage;

use crate::Bench;
use crate::targets::LineageTarget;

/// Lives to a lineage.
pub const LIVES: usize = 5;
/// Seeds `0..SEEDS` lineages a build.
/// Few, so the indicator run stays quick: 5 builds give 160 later lives at 8.
pub const SEEDS: u64 = 8;
/// Where the lives are lived: the plain dungeon, the one a fresh character takes.
const DUNGEON: &str = "Caves";

/// One build's lineages, each [`LIVES`] lives in order.
pub struct LineageRow {
    pub build: String,
    pub lineages: Vec<Vec<LifeRun>>,
}

/// The competent builds of the first dive set, each over lineages `0..seeds`.
pub fn measure(
    blueprints: &Blueprints,
    bench: &Bench,
    seeds: u64,
) -> Result<Vec<LineageRow>, String> {
    let set = bench.dives.sets.first().ok_or("dives.ron has no set")?;
    let builds: Vec<&Build> = bench
        .builds
        .iter()
        .filter(|build| build.tier == Tier::Competent && set.builds.contains(&build.name))
        .collect();
    let jobs: Vec<(&Build, u64)> = builds
        .iter()
        .flat_map(|&build| (0..seeds).map(move |seed| (build, seed)))
        .collect();
    let mut runs = crate::jobs::run_all(
        "lineages",
        &jobs,
        |&(build, seed)| format!("{} lineage {seed}", build.name),
        |&(build, seed)| lineage(blueprints, build, seed),
    )?
    .into_iter();
    let per = usize::try_from(seeds).map_err(|err| err.to_string())?;
    Ok(builds
        .iter()
        .map(|build| LineageRow {
            build: build.name.clone(),
            lineages: runs.by_ref().take(per).collect(),
        })
        .collect())
}

fn lineage(blueprints: &Blueprints, build: &Build, seed: u64) -> Result<Vec<LifeRun>, String> {
    let mut lineage = Lineage::default();
    let lives = u64::try_from(LIVES).map_err(|err| err.to_string())?;
    (0..lives)
        .map(|life| {
            balance::life(
                blueprints,
                (build, Level::Start),
                DUNGEON,
                seed * lives + life,
                &format!("{} {life}", build.name),
                &mut lineage,
            )
        })
        .collect()
}

/// The report's Lineage section: the headline, then a row a life of the lineage.
pub fn report(out: &mut String, rows: &[LineageRow], seeds: u64, target: &LineageTarget) {
    let lives = |nth: usize| {
        rows.iter()
            .flat_map(move |row| row.lineages.iter().filter_map(move |l| l.get(nth)))
    };
    let later: Vec<&LifeRun> = (1..LIVES).flat_map(lives).collect();
    let share = |runs: &[&LifeRun], met: fn(&LifeRun) -> bool| {
        runs.iter().filter(|run| met(run)).count() as f64 / runs.len().max(1) as f64
    };
    let remains: fn(&LifeRun) -> bool = |run| run.met_remains;
    let sign: fn(&LifeRun) -> bool = |run| run.met_signs > 0;
    let held: fn(&LifeRun) -> bool = |run| run.held_starts > 0;
    let any: fn(&LifeRun) -> bool = |run| run.met_remains || run.met_signs > 0;

    let _ = writeln!(out, "\n## Lineage\n");
    let _ = writeln!(
        out,
        "The competent bot lives {LIVES} lives in a row in the {DUNGEON}, {seeds} lineages a build \
         ({}). It comes home at a way-landing, one deeper each dive, fixes the holds it finds and \
         starts its next dive at the deepest. The man's exposure waits on lineage-first slice 5. \
         Targets are **guesses** (`bench/targets.ron`), for the owner's call on a shorter life.\n",
        rows.iter()
            .map(|row| row.build.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let _ = writeln!(
        out,
        "**{:.0}% of later lives met something an earlier one left** (remains or a hold's sign).\n",
        share(&later, any) * 100.0
    );
    for (name, met, range) in [
        ("reached the last life's remains", remains, target.remains),
        ("reached a hold's sign", sign, target.sign),
        ("started a dive on a held landing", held, target.held),
    ] {
        let value = share(&later, met);
        let off = if (range.0..=range.1).contains(&value) {
            ""
        } else {
            ", off target"
        };
        let _ = writeln!(
            out,
            "- later lives that {name}: {:.0}% (guessed target {:.0}-{:.0}%{off})",
            value * 100.0,
            range.0 * 100.0,
            range.1 * 100.0
        );
    }
    let _ = writeln!(
        out,
        "\n| life | remains | sign | held start | died | dives | homecomings | deepest |\n|---|---|---|---|---|---|---|---|"
    );
    for nth in 0..LIVES {
        let runs: Vec<&LifeRun> = lives(nth).collect();
        let mean = |of: fn(&LifeRun) -> u32| {
            runs.iter().map(|run| f64::from(of(run))).sum::<f64>() / runs.len().max(1) as f64
        };
        let _ = writeln!(
            out,
            "| {} | {:.0}% | {:.0}% | {:.0}% | {:.0}% | {:.1} | {:.1} | {:.1} |",
            nth + 1,
            share(&runs, remains) * 100.0,
            share(&runs, sign) * 100.0,
            share(&runs, held) * 100.0,
            share(&runs, |run| run.died) * 100.0,
            mean(|run| run.dives),
            mean(|run| run.homecomings),
            mean(|run| run.deepest),
        );
    }
}
