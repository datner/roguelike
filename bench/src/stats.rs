//! Statistics over the dives' checkpoint rows (docs/plans/balance-stats.md, Decisions): pure
//! functions, computed here and not in the page, so `cargo test` covers them. A row is one floor
//! one run played; a run's rows stop at the floor it ended on, where `end` says how.
//!
//! Only a death is an event. A run that ends by depth (the dive's last floor), stuck or at the
//! dungeon's bottom is censored: it leaves the risk set after its last floor without a step.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use game::balance::End;

use crate::text;

/// One run's floor. `subject` indexes a build at a level, `dive` the dive, `run` the seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Floor {
    pub subject: usize,
    pub dive: usize,
    pub run: usize,
    /// From 1.
    pub floor: u32,
    /// How the run ended on this floor; `None` on a floor it went on from.
    pub end: Option<End>,
    /// An index into the causes dictionary, set on a death.
    pub cause: Option<usize>,
}

impl Floor {
    fn died(&self) -> bool {
        self.end == Some(End::Died)
    }
}

/// What entered, died on and left a floor, for one subject in one dive.
#[derive(Debug, Default, Clone)]
struct Tally {
    entered: u32,
    deaths: u32,
    censored: u32,
    causes: BTreeMap<Option<usize>, u32>,
}

type Tallies = BTreeMap<(usize, usize), BTreeMap<u32, Tally>>;

fn tally(rows: &[Floor]) -> Tallies {
    let mut out = Tallies::new();
    for row in rows {
        let t = out
            .entry((row.subject, row.dive))
            .or_default()
            .entry(row.floor)
            .or_default();
        t.entered += 1;
        match row.end {
            Some(End::Died) => {
                t.deaths += 1;
                *t.causes.entry(row.cause).or_default() += 1;
            }
            Some(End::Depth | End::Stuck | End::Bottom) => t.censored += 1,
            None => {}
        }
    }
    out
}

/// Deaths on a floor over the runs entering it, with its Wilson 95% interval.
#[derive(Debug, Clone, PartialEq)]
pub struct Hazard {
    pub subject: usize,
    pub dive: usize,
    pub floor: u32,
    pub entered: u32,
    pub deaths: u32,
    pub lo: f64,
    pub hi: f64,
}

impl Hazard {
    pub fn p(&self) -> f64 {
        f64::from(self.deaths) / f64::from(self.entered)
    }
}

const Z: f64 = 1.96;

/// Wilson's score interval: it stays inside 0..1 and is honest at 0 deaths, where the normal
/// interval is a point.
fn wilson(deaths: u32, n: u32) -> (f64, f64) {
    let (k, n) = (f64::from(deaths), f64::from(n));
    let p = k / n;
    let denom = 1.0 + Z * Z / n;
    let centre = (p + Z * Z / (2.0 * n)) / denom;
    let half = Z * (p * (1.0 - p) / n + Z * Z / (4.0 * n * n)).sqrt() / denom;
    ((centre - half).max(0.0), (centre + half).min(1.0))
}

pub fn hazard(rows: &[Floor]) -> Vec<Hazard> {
    let mut out = Vec::new();
    for (&(subject, dive), floors) in &tally(rows) {
        for (&floor, t) in floors {
            let (lo, hi) = wilson(t.deaths, t.entered);
            out.push(Hazard {
                subject,
                dive,
                floor,
                entered: t.entered,
                deaths: t.deaths,
                lo,
                hi,
            });
        }
    }
    out
}

/// One floor of a Kaplan–Meier curve: `survival` is the chance of living through it.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub subject: usize,
    pub dive: usize,
    pub floor: u32,
    pub at_risk: u32,
    pub deaths: u32,
    pub censored: u32,
    pub survival: f64,
}

/// The product-limit estimate by floor. A run censored on a floor was at risk on it and is not
/// on the next, so it makes no step of its own.
pub fn kaplan_meier(rows: &[Floor]) -> Vec<Step> {
    let mut out = Vec::new();
    for (&(subject, dive), floors) in &tally(rows) {
        let mut survival = 1.0;
        for (&floor, t) in floors {
            survival *= 1.0 - f64::from(t.deaths) / f64::from(t.entered);
            out.push(Step {
                subject,
                dive,
                floor,
                at_risk: t.entered,
                deaths: t.deaths,
                censored: t.censored,
                survival,
            });
        }
    }
    out
}

/// The share of runs dead of one cause by a floor (competing risks): the causes of a subject sum
/// to one less its Kaplan–Meier survival.
#[derive(Debug, Clone, PartialEq)]
pub struct Incidence {
    pub subject: usize,
    pub dive: usize,
    pub floor: u32,
    pub cause: Option<usize>,
    pub cumulative: f64,
}

pub fn incidence(rows: &[Floor]) -> Vec<Incidence> {
    let mut out = Vec::new();
    for (&(subject, dive), floors) in &tally(rows) {
        let causes: BTreeSet<Option<usize>> = floors
            .values()
            .flat_map(|t| t.causes.keys().copied())
            .collect();
        let mut running: BTreeMap<Option<usize>, f64> = causes.iter().map(|&c| (c, 0.0)).collect();
        let mut survival = 1.0;
        for (&floor, t) in floors {
            let n = f64::from(t.entered);
            for (cause, total) in running.iter_mut() {
                let d = f64::from(t.causes.get(cause).copied().unwrap_or(0));
                *total += survival * d / n;
                out.push(Incidence {
                    subject,
                    dive,
                    floor,
                    cause: *cause,
                    cumulative: *total,
                });
            }
            survival *= 1.0 - f64::from(t.deaths) / n;
        }
    }
    out
}

/// How much likelier a floor is to kill a build than its baseline, with a 95% interval.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ratio {
    pub ratio: f64,
    pub lo: f64,
    pub hi: f64,
}

/// The hazard ratio of `subject` against `baseline` (one other subject, or `None` for the others
/// pooled) in one dive: a discrete-time logistic fit over the floors each run entered, `died ~
/// 1 + build + floor` by Newton's method. The floor term (left out of a dive of one floor) keeps a
/// build that lives deeper from looking riskier for meeting harder floors. `None` where the fit
/// has no answer: a side with no rows, no deaths or only deaths.
pub fn hazard_ratio(
    rows: &[Floor],
    dive: usize,
    subject: usize,
    baseline: Option<usize>,
) -> Option<Ratio> {
    let mut data: Vec<(bool, f64, bool)> = Vec::new();
    let (mut mine, mut theirs) = (0, 0);
    for row in rows.iter().filter(|r| r.dive == dive) {
        let is_mine = row.subject == subject;
        if !is_mine && baseline.is_some_and(|b| b != row.subject) {
            continue;
        }
        if is_mine {
            mine += 1;
        } else {
            theirs += 1;
        }
        data.push((is_mine, f64::from(row.floor - 1), row.died()));
    }
    let deaths = data.iter().filter(|d| d.2).count();
    if mine == 0 || theirs == 0 || deaths == 0 || deaths == data.len() {
        return None;
    }
    let floors = data.iter().any(|d| d.1 > 0.0);
    let k = if floors { 3 } else { 2 };
    let x = |d: &(bool, f64, bool)| [1.0, f64::from(u8::from(d.0)), d.1];

    let mut beta = [0.0; 3];
    let mut information = [[0.0; 3]; 3];
    for _ in 0..50 {
        let mut gradient = [0.0; 3];
        information = [[0.0; 3]; 3];
        for d in &data {
            let xi = x(d);
            let eta: f64 = (0..k).map(|j| beta[j] * xi[j]).sum();
            let p = 1.0 / (1.0 + (-eta).exp());
            let w = p * (1.0 - p);
            for a in 0..k {
                gradient[a] += xi[a] * (f64::from(u8::from(d.2)) - p);
                for b in 0..k {
                    information[a][b] += w * xi[a] * xi[b];
                }
            }
        }
        let step = solve(&information, &gradient, k)?;
        let mut biggest: f64 = 0.0;
        for j in 0..k {
            beta[j] += step[j];
            biggest = biggest.max(step[j].abs());
        }
        if beta.iter().any(|b| !b.is_finite() || b.abs() > 15.0) {
            return None;
        }
        if biggest < 1e-10 {
            break;
        }
    }
    let covariance = solve(&information, &[0.0, 1.0, 0.0], k)?;
    let se = covariance[1].sqrt();
    if !se.is_finite() {
        return None;
    }
    Some(Ratio {
        ratio: beta[1].exp(),
        lo: (beta[1] - Z * se).exp(),
        hi: (beta[1] + Z * se).exp(),
    })
}

/// `a x = b` for the leading `k`×`k` block, by Gaussian elimination with partial pivoting.
fn solve(a: &[[f64; 3]; 3], b: &[f64; 3], k: usize) -> Option<[f64; 3]> {
    let mut m = [[0.0; 4]; 3];
    for i in 0..k {
        m[i][..k].copy_from_slice(&a[i][..k]);
        m[i][k] = b[i];
    }
    for col in 0..k {
        let pivot = (col..k).max_by(|&i, &j| m[i][col].abs().total_cmp(&m[j][col].abs()))?;
        if m[pivot][col].abs() < 1e-12 {
            return None;
        }
        m.swap(col, pivot);
        let pivot_row = m[col];
        for (row, r) in m.iter_mut().enumerate().take(k) {
            if row != col {
                let factor = r[col] / pivot_row[col];
                for (x, p) in r[col..=k].iter_mut().zip(&pivot_row[col..=k]) {
                    *x -= factor * p;
                }
            }
        }
    }
    let mut out = [0.0; 3];
    for i in 0..k {
        out[i] = m[i][k] / m[i][i];
    }
    Some(out)
}

/// A real as the file writes it: whole numbers bare, else four decimals without trailing zeros.
fn num(x: f64) -> String {
    if !x.is_finite() {
        return "null".to_string();
    }
    let s = format!("{x:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn table(columns: &[&str], rows: &[Vec<String>]) -> String {
    let names: Vec<String> = columns.iter().map(|name| text(name)).collect();
    let mut out = format!("{{\"columns\":[{}],\"rows\":[", names.join(","));
    for (at, row) in rows.iter().enumerate() {
        out.push_str(if at == 0 { "\n" } else { ",\n" });
        let _ = write!(out, "[{}]", row.join(","));
    }
    out.push_str("\n]}");
    out
}

/// The `survival` object of `raw.json`'s `stats`: every table by subject (a build at a level, as
/// `subjects` names it) and dive index; `cause` indexes the file's `causes`, -1 for none. A hazard
/// ratio is written for every subject against each other subject and, as baseline -1, against the
/// others pooled; a fit with no answer is left out.
pub fn survival_json(rows: &[Floor], subjects: &[String], dives: usize) -> String {
    let int = |n: usize| n.to_string();
    let cause = |c: Option<usize>| c.map_or("-1".to_string(), |c| c.to_string());
    let hazards: Vec<Vec<String>> = hazard(rows)
        .iter()
        .map(|h| {
            vec![
                int(h.subject),
                int(h.dive),
                h.floor.to_string(),
                h.entered.to_string(),
                h.deaths.to_string(),
                num(h.p()),
                num(h.lo),
                num(h.hi),
            ]
        })
        .collect();
    let steps: Vec<Vec<String>> = kaplan_meier(rows)
        .iter()
        .map(|s| {
            vec![
                int(s.subject),
                int(s.dive),
                s.floor.to_string(),
                s.at_risk.to_string(),
                s.deaths.to_string(),
                s.censored.to_string(),
                num(s.survival),
            ]
        })
        .collect();
    let incidences: Vec<Vec<String>> = incidence(rows)
        .iter()
        .map(|i| {
            vec![
                int(i.subject),
                int(i.dive),
                i.floor.to_string(),
                cause(i.cause),
                num(i.cumulative),
            ]
        })
        .collect();
    let mut ratios: Vec<Vec<String>> = Vec::new();
    for dive in 0..dives {
        for subject in 0..subjects.len() {
            let baselines = std::iter::once(None)
                .chain((0..subjects.len()).filter(|&b| b != subject).map(Some));
            for baseline in baselines {
                if let Some(r) = hazard_ratio(rows, dive, subject, baseline) {
                    ratios.push(vec![
                        int(dive),
                        int(subject),
                        baseline.map_or("-1".to_string(), int),
                        num(r.ratio),
                        num(r.lo),
                        num(r.hi),
                    ]);
                }
            }
        }
    }
    let names: Vec<String> = subjects.iter().map(|s| text(s)).collect();
    format!(
        "{{\"subjects\":[{}],\n\"hazard\":{},\n\"km\":{},\n\"incidence\":{},\n\"ratio\":{}}}",
        names.join(","),
        table(
            &[
                "subject", "dive", "floor", "entered", "deaths", "p", "lo", "hi"
            ],
            &hazards
        ),
        table(
            &[
                "subject", "dive", "floor", "at_risk", "deaths", "censored", "survival"
            ],
            &steps
        ),
        table(
            &["subject", "dive", "floor", "cause", "cumulative"],
            &incidences
        ),
        table(
            &["dive", "subject", "baseline", "ratio", "lo", "hi"],
            &ratios
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `count` runs of one subject in dive 0, each playing `floors` floors and ending as `end`.
    fn runs(rows: &mut Vec<Floor>, subject: usize, count: usize, floors: u32, end: End) {
        for _ in 0..count {
            let run = rows.iter().map(|r| r.run + 1).max().unwrap_or(0);
            for floor in 1..=floors {
                let last = floor == floors;
                rows.push(Floor {
                    subject,
                    dive: 0,
                    run,
                    floor,
                    // A run that goes on from a floor has not ended there.
                    end: last.then_some(end),
                    cause: (last && end == End::Died).then_some(0),
                });
            }
        }
    }

    fn table_of(plan: &[(usize, usize, u32, End)]) -> Vec<Floor> {
        let mut rows = Vec::new();
        for &(subject, count, floors, end) in plan {
            runs(&mut rows, subject, count, floors, end);
        }
        rows
    }

    #[test]
    fn a_floor_of_ten_with_two_deaths_has_hazard_a_fifth() {
        let rows = table_of(&[(0, 2, 1, End::Died), (0, 8, 2, End::Depth)]);
        let h = hazard(&rows);
        assert_eq!((h[0].entered, h[0].deaths), (10, 2));
        assert!((h[0].p() - 0.2).abs() < 1e-12);
        assert!(h[0].lo < 0.2 && 0.2 < h[0].hi && h[0].lo > 0.0);
    }

    #[test]
    fn a_censored_run_leaves_the_risk_set_without_a_step() {
        // Floor 1: 10 enter, 2 die, 1 ends at depth (censored), 7 go on. Floor 2: 7 enter, 1 dies.
        let rows = table_of(&[
            (0, 2, 1, End::Died),
            (0, 1, 1, End::Depth),
            (0, 1, 2, End::Died),
            (0, 6, 2, End::Depth),
        ]);
        let km = kaplan_meier(&rows);
        assert_eq!((km[0].at_risk, km[0].deaths, km[0].censored), (10, 2, 1));
        assert!(
            (km[0].survival - 0.8).abs() < 1e-12,
            "a censoring is no step"
        );
        assert_eq!(km[1].at_risk, 7, "and it is not at risk on the next floor");
        assert!((km[1].survival - 0.8 * (1.0 - 1.0 / 7.0)).abs() < 1e-12);
    }

    #[test]
    fn incidences_sum_to_one_less_survival() {
        let mut rows = table_of(&[
            (0, 3, 1, End::Died),
            (0, 4, 2, End::Died),
            (0, 9, 3, End::Depth),
        ]);
        // The 4 floor-2 deaths and the first 2 of the floor-1 deaths: split the causes.
        for (i, row) in rows
            .iter_mut()
            .filter(|r| r.end == Some(End::Died))
            .enumerate()
        {
            row.cause = Some(i % 3);
        }
        let km = kaplan_meier(&rows);
        let inc = incidence(&rows);
        for step in &km {
            let sum: f64 = inc
                .iter()
                .filter(|i| i.floor == step.floor)
                .map(|i| i.cumulative)
                .sum();
            assert!(
                (sum - (1.0 - step.survival)).abs() < 1e-12,
                "floor {}",
                step.floor
            );
        }
    }

    #[test]
    fn identical_builds_have_a_ratio_of_one() {
        let mut rows = table_of(&[
            (0, 20, 1, End::Died),
            (0, 80, 2, End::Died),
            (0, 30, 2, End::Depth),
        ]);
        rows.extend(
            table_of(&[
                (1, 20, 1, End::Died),
                (1, 80, 2, End::Died),
                (1, 30, 2, End::Depth),
            ])
            .iter()
            .map(|r| Floor {
                subject: 1,
                run: r.run + 10_000,
                ..*r
            }),
        );
        let r = hazard_ratio(&rows, 0, 0, Some(1)).unwrap();
        assert!((r.ratio - 1.0).abs() < 1e-6, "{r:?}");
        assert!(r.lo < 1.0 && 1.0 < r.hi);
    }

    #[test]
    fn a_build_dying_twice_as_often_has_a_ratio_above_one() {
        // A dies on 20% of floor 1 and floor 2, B on 10%.
        let mut rows = table_of(&[
            (0, 20, 1, End::Died),
            (0, 16, 2, End::Died),
            (0, 64, 2, End::Depth),
        ]);
        let more = table_of(&[
            (1, 10, 1, End::Died),
            (1, 9, 2, End::Died),
            (1, 81, 2, End::Depth),
        ]);
        rows.extend(more.iter().map(|r| Floor {
            run: r.run + 10_000,
            ..*r
        }));
        let r = hazard_ratio(&rows, 0, 0, Some(1)).unwrap();
        assert!(r.ratio > 1.8 && r.ratio < 2.8, "{r:?}");
        assert!(r.lo > 1.0, "it is clearly riskier: {r:?}");
        let pooled = hazard_ratio(&rows, 0, 0, None).unwrap();
        assert!(
            (pooled.ratio - r.ratio).abs() < 1e-9,
            "one other build is the pool"
        );
        assert!(
            hazard_ratio(&rows, 0, 0, Some(5)).is_none(),
            "no rows, no answer"
        );
    }

    #[test]
    fn the_json_names_every_table() {
        let rows = table_of(&[(0, 2, 1, End::Died), (0, 8, 2, End::Depth)]);
        let out = survival_json(&rows, &["a".to_string()], 1);
        for key in ["subjects", "hazard", "km", "incidence", "ratio"] {
            assert!(out.contains(&format!("\"{key}\"")), "{key}");
        }
    }
}
