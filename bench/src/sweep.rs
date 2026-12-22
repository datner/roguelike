//! The doll sweep (docs/plans/balance-stats.md): every build at `At(first)` … `At(last)` against
//! every scenario, both windows, summarized per cell so 900k runs stay a table of a few thousand
//! rows.

use game::Blueprints;
use game::balance::{self, Level};

use crate::{BURST, Bench, SUSTAINED, jobs};

/// One (build, scenario, level, window) summarized over the sweep's seeds. Damage is per turn
/// (`Run::per_turn`), taken is the build's own health lost per turn.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub build: String,
    pub scenario: String,
    pub level: u32,
    /// `BURST` or `SUSTAINED`.
    pub window: u64,
    pub n: usize,
    pub mean: f64,
    pub sd: f64,
    /// Damage per turn at the 10th, 25th, 50th, 75th and 90th percentile.
    pub p: [f64; 5],
    pub taken_mean: f64,
    pub taken_p90: f64,
}

/// What the sweep measured. A cell the build could not be dressed for is absent, not an error.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sweep {
    pub levels: Vec<u32>,
    /// Per build, the XP it takes to build it at each of `levels` (`balance::cost`).
    pub xp: Vec<(String, Vec<u32>)>,
    /// Per build, the XP it takes as written (`Level::Start`): its own point on the curve.
    pub own: Vec<(String, u32)>,
    /// Per build, its tier: the frontier is drawn within one (docs/plans/bot-bracket.md). A build
    /// missing here is naive.
    pub tiers: Vec<(String, game::balance::Tier)>,
    pub cells: Vec<Cell>,
}

/// Nearest-rank quantile of a sorted slice, as `floors::Spread` takes its percentiles.
fn at(sorted: &[f64], share: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * share).round() as usize]
}

fn summarize(
    (build, scenario, level, window): (&str, &str, u32, u64),
    runs: &[balance::Run],
) -> Cell {
    let mut dealt: Vec<f64> = runs.iter().map(balance::Run::per_turn).collect();
    let mut taken: Vec<f64> = runs.iter().map(balance::Run::taken_per_turn).collect();
    dealt.sort_by(f64::total_cmp);
    taken.sort_by(f64::total_cmp);
    let n = dealt.len();
    let mean = dealt.iter().sum::<f64>() / n as f64;
    let sd = if n < 2 {
        0.0
    } else {
        (dealt.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt()
    };
    Cell {
        build: build.into(),
        scenario: scenario.into(),
        level,
        window,
        n,
        mean,
        sd,
        p: [0.1, 0.25, 0.5, 0.75, 0.9].map(|share| at(&dealt, share)),
        taken_mean: taken.iter().sum::<f64>() / n as f64,
        taken_p90: at(&taken, 0.9),
    }
}

/// Every build in `bench` at every level of `bench.levels.sweep`, over `sweep_seeds` seeds.
pub fn sweep(blueprints: &Blueprints, bench: &Bench) -> Result<Sweep, String> {
    let (first, last) = bench.levels.sweep;
    let levels: Vec<u32> = (first..=last).collect();
    let seeds = bench.levels.sweep_seeds;
    let per = usize::try_from(seeds).map_err(|err| err.to_string())?;
    let mut cells = Vec::new();
    for build in bench.builds.iter().filter(|build| build.after.is_none()) {
        for scenario in &bench.scenarios {
            for &level in &levels {
                for window in [BURST, SUSTAINED] {
                    cells.push((build, scenario, level, window));
                }
            }
        }
    }
    let jobs: Vec<_> = cells
        .iter()
        .flat_map(|&(build, scenario, level, window)| {
            (0..seeds).map(move |seed| (build, scenario, level, window, seed))
        })
        .collect();
    // A run that fails to dress is that cell's gap, so the error rides in the result.
    let runs = jobs::run_all(
        "sweep",
        &jobs,
        |&(build, scenario, level, window, seed)| {
            format!(
                "{} vs {} ({window} ticks) seed {seed}",
                Level::At(level).name(&build.name),
                scenario.name
            )
        },
        |&(build, scenario, level, window, seed)| {
            Ok(balance::run(
                blueprints,
                (build, Level::At(level)),
                scenario,
                window,
                seed,
            ))
        },
    )?;
    let mut out = Sweep {
        levels: levels.clone(),
        ..Sweep::default()
    };
    for build in bench.builds.iter().filter(|build| build.after.is_none()) {
        let xp = levels
            .iter()
            .map(|&level| balance::cost(blueprints, build, Level::At(level)).xp)
            .collect();
        out.xp.push((build.name.clone(), xp));
        out.tiers.push((build.name.clone(), build.tier));
        out.own.push((
            build.name.clone(),
            balance::cost(blueprints, build, Level::Start).xp,
        ));
    }
    for (&(build, scenario, level, window), chunk) in cells.iter().zip(runs.chunks(per.max(1))) {
        let Ok(runs) = chunk.iter().cloned().collect::<Result<Vec<_>, _>>() else {
            continue;
        };
        if runs.is_empty() {
            continue;
        }
        out.cells.push(summarize(
            (&build.name, &scenario.name, level, window),
            &runs,
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Narrow, load, narrow};
    use std::path::Path;

    fn small(builds: &[&str], seeds: u64, last: u32) -> (Blueprints, Bench) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let blueprints = game::assembly::content::load(&root.join("../data")).unwrap();
        let mut bench = load(root).unwrap();
        let first_scenario = bench.scenarios[0].name.clone();
        let only = Narrow {
            builds: builds.iter().map(|b| b.to_string()).collect(),
            scenarios: vec![first_scenario],
            ..Narrow::default()
        };
        bench = narrow(bench, &only).unwrap();
        bench.levels.sweep = (1, last);
        bench.levels.sweep_seeds = seeds;
        (blueprints, bench)
    }

    #[test]
    fn two_levels_make_two_ordered_cells_a_window() {
        let name = {
            let root = Path::new(env!("CARGO_MANIFEST_DIR"));
            load(root).unwrap().builds[0].name.clone()
        };
        let (blueprints, bench) = small(&[&name], 3, 2);
        let result = sweep(&blueprints, &bench).unwrap();
        for window in [BURST, SUSTAINED] {
            let cells: Vec<&Cell> = result.cells.iter().filter(|c| c.window == window).collect();
            assert_eq!(cells.len(), 2);
            for cell in cells {
                assert_eq!(cell.n, 3);
                assert!(cell.p[0] <= cell.p[2] && cell.p[2] <= cell.p[4], "{cell:?}");
            }
        }
        let xp = &result.xp[0].1;
        assert!(xp[1] >= xp[0], "{xp:?}");
    }

    #[test]
    fn a_build_that_cannot_be_dressed_is_a_gap_not_an_error() {
        let (blueprints, mut bench) = small(&[], 1, 2);
        bench.builds.truncate(1);
        bench.builds[0].skills.insert("no such skill".into(), 1);
        let result = sweep(&blueprints, &bench).unwrap();
        assert!(result.cells.is_empty());
        assert_eq!(result.xp.len(), 1);
    }
}
