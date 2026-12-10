//! The Ratings table (docs/plans/sparks.md, Decisions: imperfection is measured, not hidden): each
//! hostile's rating beside the health the starting builds lost to it in one encounter. Ranks
//! that disagree are the rating's to-do list, not a gate.

use std::fmt::Write as _;

use game::balance::{self, Level};
use game::{Blueprints, GameState};

use crate::{Bench, SUSTAINED, jobs};

/// Seeds per build and hostile: the table is a rough guide, not a headline.
const SEEDS: u64 = 10;

/// One hostile: its rating, and the median health the starting builds lost to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Rated {
    pub name: String,
    pub rating: u32,
    /// `None` if no build could be measured against it.
    pub lost: Option<f64>,
}

/// Every hostile blueprint rated, by rating (ties by name).
pub fn measure(blueprints: &Blueprints, bench: &Bench) -> Result<Vec<Rated>, String> {
    let state = GameState::new(0, blueprints.clone()).map_err(|err| err.to_string())?;
    let mut rated = game::rating::ratings(&state);
    rated.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    let starts: Vec<_> = bench
        .cells()
        .into_iter()
        .filter(|&(_, level)| level == Level::Start)
        .map(|(build, _)| build)
        .collect();
    let jobs_: Vec<(&str, &balance::Build, u64)> = rated
        .iter()
        .flat_map(|(name, _)| {
            starts
                .iter()
                .flat_map(move |&build| (0..SEEDS).map(move |seed| (name.as_str(), build, seed)))
        })
        .collect();
    let lost = jobs::run_all(
        "ratings",
        &jobs_,
        |&(name, build, seed)| format!("{} vs {name} seed {seed}", build.name),
        |&(name, build, seed)| {
            balance::encounter(blueprints, (build, Level::Start), name, SUSTAINED, seed)
        },
    )?;
    let per = starts.len() * usize::try_from(SEEDS).unwrap_or(0);
    Ok(rated
        .into_iter()
        .enumerate()
        .map(|(i, (name, rating))| Rated {
            name,
            rating,
            lost: if per == 0 {
                None
            } else {
                median(&lost[i * per..(i + 1) * per])
            },
        })
        .collect())
}

fn median(lost: &[u32]) -> Option<f64> {
    let mut sorted = lost.to_vec();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    match sorted.len() {
        0 => None,
        n if n % 2 == 1 => Some(f64::from(sorted[mid])),
        _ => Some(f64::from(sorted[mid - 1] + sorted[mid]) / 2.0),
    }
}

/// The table, in markdown.
pub fn report(out: &mut String, rated: &[Rated]) {
    let _ = writeln!(out, "\n## Ratings\n");
    let _ = writeln!(
        out,
        "Each hostile's rating (read from its blueprint) beside the median health the starting \
         builds lost to one of it in an encounter ({SEEDS} seeds each, the build kept alive). \
         Ranks that disagree are the rating's to-do list.\n"
    );
    let _ = writeln!(out, "| hostile | rating | health lost |\n|---|---|---|");
    for r in rated {
        let lost = r
            .lost
            .map_or_else(|| "—".to_string(), |l| format!("{l:.1}"));
        let _ = writeln!(out, "| {} | {} | {lost} |", r.name, r.rating);
    }
}
