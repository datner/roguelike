//! Statistics over the dives' checkpoint rows (docs/plans/balance-stats.md, Decisions): pure
//! functions, computed here and not in the page, so `cargo test` covers them. A row is one floor
//! one run played; a run's rows stop at the floor it ended on, where `end` says how.
//!
//! Only a death is an event. A run that ends by depth (the dive's last floor), stuck or at the
//! dungeon's bottom is censored: it leaves the risk set after its last floor without a step.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use game::balance::{End, Tier};

use crate::sweep::Sweep;
use crate::text;

/// A build's tier in the sweep; naive when the sweep does not name it.
fn tier_of(sweep: &Sweep, build: &str) -> Tier {
    sweep
        .tiers
        .iter()
        .find(|(name, _)| name == build)
        .map_or(Tier::Naive, |(_, tier)| *tier)
}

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
pub(crate) fn wilson(deaths: u32, n: u32) -> (f64, f64) {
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
pub(crate) fn num(x: f64) -> String {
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
pub fn survival_json(rows: &[Floor], subjects: &[String], tiers: &[Tier], dives: usize) -> String {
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
            // Within the subject's tier: the pooled baseline and each pair are its tier's alone.
            let same = |b: usize| tiers.get(b) == tiers.get(subject);
            let in_tier: Vec<Floor> = rows.iter().copied().filter(|r| same(r.subject)).collect();
            let baselines = std::iter::once(None).chain(
                (0..subjects.len())
                    .filter(|&b| b != subject && same(b))
                    .map(Some),
            );
            for baseline in baselines {
                if let Some(r) = hazard_ratio(&in_tier, dive, subject, baseline) {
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
    let tier_names: Vec<String> = (0..subjects.len())
        .map(|i| text(tiers.get(i).copied().unwrap_or_default().name()))
        .collect();
    format!(
        "{{\"subjects\":[{}],\n\"tiers\":[{}],\n\"hazard\":{},\n\"km\":{},\n\"incidence\":{},\n\"ratio\":{}}}",
        names.join(","),
        tier_names.join(","),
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

/// A Hill curve `max * L^slope / (half^slope + L^slope)` fitted to a build's strength over level:
/// `half` is the level it reaches half its plateau, `slope` how sharply it comes online.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hill {
    pub half: f64,
    pub slope: f64,
    pub max: f64,
}

/// Fits a Hill curve to `(level, strength)` points by least squares, Levenberg–Marquardt (damped
/// Newton) over `(max, ln half, slope)` from a few starts, keeping the best. `None` with fewer than
/// three points or no strength above zero. A curve that never bends over the levels has no
/// plateau to find: its `max` runs to the bound (100 times the best point) and `half` is a guess.
pub fn hill(points: &[(f64, f64)]) -> Option<Hill> {
    let pts: Vec<(f64, f64)> = points
        .iter()
        .filter(|&&(x, y)| x > 0.0 && x.is_finite() && y.is_finite())
        .map(|&(x, y)| (x.ln(), y))
        .collect();
    let top = pts.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    if pts.len() < 3 || top <= 0.0 {
        return None;
    }
    let (lo, hi) = pts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
        (lo.min(p.0), hi.max(p.0))
    });
    let mut best: Option<([f64; 3], f64)> = None;
    for max in [1.2 * top, 3.0 * top] {
        for k in [
            lo + (hi - lo) * 0.25,
            (lo + hi) / 2.0,
            lo + (hi - lo) * 0.75,
        ] {
            for slope in [1.0, 2.0, 4.0] {
                let (fit, err) = levenberg_marquardt(&pts, [max, k, slope], top);
                if best.is_none_or(|(_, e)| err < e) {
                    best = Some((fit, err));
                }
            }
        }
    }
    best.map(|([max, k, slope], _)| Hill {
        half: k.exp(),
        slope,
        max,
    })
}

/// The Hill model on `ln level`: a logistic of the log.
fn logistic(p: &[f64; 3], ln_level: f64) -> f64 {
    p[0] / (1.0 + (-p[2] * (ln_level - p[1])).exp())
}

fn squared_error(pts: &[(f64, f64)], p: &[f64; 3]) -> f64 {
    pts.iter().map(|&(x, y)| (y - logistic(p, x)).powi(2)).sum()
}

fn levenberg_marquardt(pts: &[(f64, f64)], start: [f64; 3], top: f64) -> ([f64; 3], f64) {
    let mut p = start;
    let mut err = squared_error(pts, &p);
    let mut lambda = 1e-3;
    for _ in 0..200 {
        let mut jtj = [[0.0; 3]; 3];
        let mut jtr = [0.0; 3];
        for &(x, y) in pts {
            let s = 1.0 / (1.0 + (-p[2] * (x - p[1])).exp());
            let g = p[0] * s * (1.0 - s);
            let j = [s, -g * p[2], g * (x - p[1])];
            let r = y - p[0] * s;
            for a in 0..3 {
                jtr[a] += j[a] * r;
                for b in 0..3 {
                    jtj[a][b] += j[a] * j[b];
                }
            }
        }
        let mut step = None;
        for _ in 0..12 {
            let mut damped = jtj;
            for (i, row) in damped.iter_mut().enumerate() {
                row[i] += lambda * jtj[i][i].max(1e-9);
            }
            if let Some(d) = solve(&damped, &jtr, 3) {
                let q = [
                    (p[0] + d[0]).clamp(1e-9, 100.0 * top),
                    (p[1] + d[1]).clamp(-3.0, 7.0),
                    (p[2] + d[2]).clamp(0.1, 12.0),
                ];
                let e = squared_error(pts, &q);
                if e < err {
                    step = Some((q, e));
                    lambda = (lambda / 3.0).max(1e-12);
                    break;
                }
            }
            lambda *= 4.0;
        }
        let Some((q, e)) = step else { break };
        let done = err - e < 1e-14 * (1.0 + err);
        (p, err) = (q, e);
        if done {
            break;
        }
    }
    (p, err)
}

/// The upper envelope of `(cost, strength)` points: the indexes, cheapest first, of every point
/// stronger than all the cheaper ones. At equal cost the strongest counts. Why: a point under it
/// is bought out by a cheaper build that is at least as strong.
pub fn frontier(points: &[(f64, f64)]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|&a, &b| {
        points[a]
            .0
            .total_cmp(&points[b].0)
            .then(points[b].1.total_cmp(&points[a].1))
    });
    let mut best = f64::NEG_INFINITY;
    order.retain(|&i| {
        let keep = points[i].1 > best;
        if keep {
            best = points[i].1;
        }
        keep
    });
    order
}

/// `points` (sorted by x) read at `x`, linear between neighbours; `None` outside their range.
fn interpolate(points: &[(f64, f64)], x: f64) -> Option<f64> {
    let (first, last) = (points.first()?, points.last()?);
    if x < first.0 || x > last.0 {
        return None;
    }
    let at = points.partition_point(|p| p.0 < x);
    let (a, b) = (points[at.saturating_sub(1)], points[at]);
    if b.0 <= a.0 || x <= a.0 {
        return Some(if x <= a.0 { a.1 } else { b.1 });
    }
    Some(a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0))
}

/// A build's own point against the frontier at the same cost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gap {
    /// The build's strength at its own XP, read off its curve.
    pub own: f64,
    pub frontier: f64,
    /// `frontier - own`: how much the cheapest-for-the-strength builds beat it at its price, below
    /// 0 when its own point is above the line drawn between sweep points.
    pub gap: f64,
}

/// `curve` is a build's `(xp to build, strength)` over its sweep levels, `frontier` the envelope
/// (`frontier`, as points), `own_xp` what the build as written costs. The frontier is flat beyond
/// its last point (nothing costlier is stronger) and unknown below its first. `None` when the
/// build's own XP is off its curve or under the frontier's start.
pub fn frontier_gap(own_xp: f64, curve: &[(f64, f64)], frontier: &[(f64, f64)]) -> Option<Gap> {
    let own = interpolate(curve, own_xp)?;
    let edge = if frontier.last().is_some_and(|last| own_xp > last.0) {
        frontier.last().map(|last| last.1)
    } else {
        interpolate(frontier, own_xp)
    }?;
    Some(Gap {
        own,
        frontier: edge,
        gap: edge - own,
    })
}

/// One sweep point of a build: `(level, xp to build, median)`.
type Point = (u32, f64, f64);

/// The `sweep` object of `raw.json`'s `stats`: per build, scenario and window (0 burst, 1
/// sustained), the Hill fit of median damage per turn over level; per scenario and window, the
/// frontier across builds (each point names its build and level); and per build the gap of its own
/// XP to that frontier. `builds` and `scenarios` are the file's dictionaries, so rows hold indexes.
pub fn sweep_json(sweep: &Sweep, builds: &[String], scenarios: &[String]) -> String {
    let (mut hills, mut fronts, mut gaps) = (Vec::new(), Vec::new(), Vec::new());
    for (s, scenario) in scenarios.iter().enumerate() {
        for window in 0..2usize {
            // Per build: (level, xp to build, median).
            let mut curves: Vec<(usize, Vec<Point>)> = Vec::new();
            for (b, build) in builds.iter().enumerate() {
                let Some((_, xps)) = sweep.xp.iter().find(|(name, _)| name == build) else {
                    continue;
                };
                let mut pts: Vec<Point> = sweep
                    .cells
                    .iter()
                    .filter(|c| {
                        c.build == *build
                            && c.scenario == *scenario
                            && (c.window != crate::BURST) == (window == 1)
                    })
                    .filter_map(|c| {
                        let at = sweep.levels.iter().position(|&l| l == c.level)?;
                        Some((c.level, f64::from(*xps.get(at)?), c.p[2]))
                    })
                    .collect();
                pts.sort_by_key(|p| p.0);
                if !pts.is_empty() {
                    curves.push((b, pts));
                }
            }
            for (b, pts) in &curves {
                let by_level: Vec<(f64, f64)> = pts.iter().map(|p| (f64::from(p.0), p.2)).collect();
                if let Some(h) = hill(&by_level) {
                    hills.push(vec![
                        b.to_string(),
                        s.to_string(),
                        window.to_string(),
                        num(h.half),
                        num(h.slope),
                        num(h.max),
                    ]);
                }
            }
            // One frontier per tier: a build is never measured against another tier's.
            for tier in [Tier::Naive, Tier::Careful, Tier::Competent] {
                let mine: Vec<&(usize, Vec<Point>)> = curves
                    .iter()
                    .filter(|(b, _)| tier_of(sweep, &builds[*b]) == tier)
                    .collect();
                if mine.is_empty() {
                    continue;
                }
                let all: Vec<(usize, u32, f64, f64)> = mine
                    .iter()
                    .flat_map(|(b, pts)| pts.iter().map(|p| (*b, p.0, p.1, p.2)))
                    .collect();
                let plane: Vec<(f64, f64)> = all.iter().map(|p| (p.2, p.3)).collect();
                let kept = frontier(&plane);
                for &i in &kept {
                    let (b, level, xp, value) = all[i];
                    fronts.push(vec![
                        s.to_string(),
                        window.to_string(),
                        b.to_string(),
                        level.to_string(),
                        num(xp),
                        num(value),
                        text(tier.name()),
                    ]);
                }
                let line: Vec<(f64, f64)> = kept.iter().map(|&i| plane[i]).collect();
                for (b, pts) in &mine {
                    let Some((_, own_xp)) = sweep.own.iter().find(|(name, _)| *name == builds[*b])
                    else {
                        continue;
                    };
                    let mut curve: Vec<(f64, f64)> = pts.iter().map(|p| (p.1, p.2)).collect();
                    curve.sort_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some(g) = frontier_gap(f64::from(*own_xp), &curve, &line) {
                        gaps.push(vec![
                            b.to_string(),
                            s.to_string(),
                            window.to_string(),
                            own_xp.to_string(),
                            num(g.own),
                            num(g.frontier),
                            num(g.gap),
                            text(tier.name()),
                        ]);
                    }
                }
            }
        }
    }
    format!(
        "{{\"hill\":{},\n\"frontier\":{},\n\"gap\":{}}}",
        table(
            &["build", "scenario", "window", "half", "slope", "max"],
            &hills
        ),
        table(
            &[
                "scenario", "window", "build", "level", "xp", "value", "tier"
            ],
            &fronts
        ),
        table(
            &[
                "build", "scenario", "window", "xp", "own", "frontier", "gap", "tier"
            ],
            &gaps
        ),
    )
}

#[cfg(test)]
mod curve_tests {
    use super::*;

    #[test]
    fn hill_recovers_half_max_and_slope_from_its_own_points() {
        let points: Vec<(f64, f64)> = (1..=15)
            .map(|l| {
                let l = f64::from(l);
                (l, 10.0 * l.powi(2) / (49.0 + l.powi(2)))
            })
            .collect();
        let fit = hill(&points).expect("a fit");
        assert!((fit.half - 7.0).abs() < 0.1, "half {}", fit.half);
        assert!((fit.slope - 2.0).abs() < 0.1, "slope {}", fit.slope);
        assert!((fit.max - 10.0).abs() < 0.5, "max {}", fit.max);
    }

    #[test]
    fn hill_needs_three_points_and_some_strength() {
        assert!(hill(&[(1.0, 1.0), (2.0, 2.0)]).is_none());
        assert!(hill(&[(1.0, 0.0), (2.0, 0.0), (3.0, 0.0)]).is_none());
    }

    #[test]
    fn the_frontier_drops_a_point_under_the_envelope() {
        // (3, 2) costs more than (2, 3) and is weaker.
        let points = [(1.0, 1.0), (2.0, 3.0), (3.0, 2.0), (4.0, 5.0)];
        assert_eq!(frontier(&points), vec![0, 1, 3]);
        assert_eq!(frontier(&[(1.0, 2.0), (1.0, 3.0)]), vec![1], "equal cost");
    }

    #[test]
    fn the_gap_reads_both_lines_at_the_builds_own_cost() {
        let line = [(1.0, 1.0), (3.0, 5.0)];
        let curve = [(1.0, 0.5), (5.0, 2.5)];
        // At 2: the frontier is 3, the curve 1.0.
        let g = frontier_gap(2.0, &curve, &line).expect("a gap");
        assert!((g.frontier - 3.0).abs() < 1e-12 && (g.own - 1.0).abs() < 1e-12);
        assert!((g.gap - 2.0).abs() < 1e-12);
        // Beyond the frontier's last point it stays flat.
        let far = frontier_gap(4.0, &curve, &line).expect("a gap");
        assert!((far.frontier - 5.0).abs() < 1e-12);
        assert!(frontier_gap(0.5, &curve, &line).is_none(), "off the curve");
    }

    #[test]
    fn the_sweep_json_names_each_curve_and_the_gap() {
        use crate::sweep::Cell;
        let cell = |level: u32, median: f64| Cell {
            build: "a".into(),
            scenario: "s".into(),
            level,
            window: crate::SUSTAINED,
            n: 1,
            mean: median,
            sd: 0.0,
            p: [median; 5],
            taken_mean: 0.0,
            taken_p90: 0.0,
        };
        let sweep = Sweep {
            levels: vec![1, 2, 3],
            xp: vec![("a".into(), vec![10, 20, 30])],
            own: vec![("a".into(), 20)],
            tiers: Vec::new(),
            cells: vec![cell(1, 1.0), cell(2, 3.0), cell(3, 4.0)],
        };
        let json = sweep_json(&sweep, &["a".into()], &["s".into()]);
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("json");
        assert_eq!(parsed["frontier"]["rows"].as_array().map(Vec::len), Some(3));
        assert_eq!(parsed["gap"]["rows"][0][4], serde_json::json!(3));
        assert_eq!(parsed["gap"]["rows"][0][6], serde_json::json!(0));
        assert_eq!(parsed["hill"]["rows"].as_array().map(Vec::len), Some(1));
    }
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
        let out = survival_json(&rows, &["a".to_string()], &[Tier::Naive], 1);
        for key in ["subjects", "tiers", "hazard", "km", "incidence", "ratio"] {
            assert!(out.contains(&format!("\"{key}\"")), "{key}");
        }
    }
}

// ---- spread: correlation, luck and tail risk (docs/plans/balance-stats.md, slice 8) ----

/// Ranks from 1, ties sharing their mean rank.
fn ranks(xs: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..xs.len()).collect();
    order.sort_by(|&a, &b| xs[a].total_cmp(&xs[b]));
    let mut out = vec![0.0; xs.len()];
    let mut at = 0;
    while at < order.len() {
        let mut end = at;
        while end + 1 < order.len() && xs[order[end + 1]] == xs[order[at]] {
            end += 1;
        }
        let mean = (at + end) as f64 / 2.0 + 1.0;
        for &i in &order[at..=end] {
            out[i] = mean;
        }
        at = end + 1;
    }
    out
}

/// Spearman's rho of two columns (Pearson on ranks); `None` when either is constant or they differ
/// in length.
pub fn spearman_pair(x: &[f64], y: &[f64]) -> Option<f64> {
    if x.len() != y.len() || x.len() < 2 {
        return None;
    }
    let (rx, ry) = (ranks(x), ranks(y));
    let n = x.len() as f64;
    let (mx, my) = (rx.iter().sum::<f64>() / n, ry.iter().sum::<f64>() / n);
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (a, b) in rx.iter().zip(&ry) {
        sxy += (a - mx) * (b - my);
        sxx += (a - mx).powi(2);
        syy += (b - my).powi(2);
    }
    (sxx > 0.0 && syy > 0.0).then(|| sxy / (sxx * syy).sqrt())
}

/// The matrix of `spearman_pair` over every pair of columns; `None` where a column is constant.
pub fn spearman(columns: &[Vec<f64>]) -> Vec<Vec<Option<f64>>> {
    columns
        .iter()
        .map(|a| columns.iter().map(|b| spearman_pair(a, b)).collect())
        .collect()
}

/// How much of an outcome's variance the build explains and how much is luck (what is left once
/// the build is known).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Luck {
    /// eta squared: between-build share of the variance.
    pub build: f64,
    /// 1 - `build`: within-build share, which is the seed.
    pub luck: f64,
    /// Intraclass correlation (one-way, ANOVA estimator).
    pub icc: f64,
    /// The mean within-build standard deviation.
    pub sd: f64,
    /// Runs per build, averaged.
    pub n: f64,
}

/// One-way ANOVA of `(build, value)` pairs; `None` below two builds or with no variance at all.
pub fn luck_share(values: &[(usize, f64)]) -> Option<Luck> {
    let mut groups: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
    for &(g, v) in values {
        groups.entry(g).or_default().push(v);
    }
    let k = groups.len();
    let total = values.len();
    if k < 2 || total <= k {
        return None;
    }
    let grand = values.iter().map(|v| v.1).sum::<f64>() / total as f64;
    let (mut ssb, mut ssw) = (0.0, 0.0);
    for xs in groups.values() {
        let mean = xs.iter().sum::<f64>() / xs.len() as f64;
        ssb += xs.len() as f64 * (mean - grand).powi(2);
        ssw += xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>();
    }
    let sst = ssb + ssw;
    if sst <= 0.0 {
        return None;
    }
    let (msb, msw) = (ssb / (k - 1) as f64, ssw / (total - k) as f64);
    let n0 = total as f64 / k as f64;
    let denom = msb + (n0 - 1.0) * msw;
    Some(Luck {
        build: ssb / sst,
        luck: ssw / sst,
        icc: if denom > 0.0 {
            (msb - msw) / denom
        } else {
            0.0
        },
        sd: msw.sqrt(),
        n: n0,
    })
}

/// The smallest difference of two builds' mean outcomes `n` runs each can tell apart (5% level,
/// 80% power, unpaired: the conservative reading), from the within-build spread.
pub fn min_detectable(values: &[(usize, f64)]) -> Option<f64> {
    let luck = luck_share(values)?;
    Some((1.96 + 0.84) * luck.sd * (2.0 / luck.n).sqrt())
}

/// Conditional value at risk: the mean of the worst `q` share of values (at least one), higher
/// being worse.
pub fn cvar(values: &[f64], q: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| b.total_cmp(a));
    let take = ((q * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    Some(sorted[..take].iter().sum::<f64>() / take as f64)
}

/// P(A deeper than B), ties half, with a 95% bootstrap interval.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beat {
    pub p: f64,
    pub lo: f64,
    pub hi: f64,
}

/// A fixed-seed splitmix64, so the bootstrap is the same every run (ADR 0005).
pub(crate) struct Split(pub(crate) u64);

impl Split {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// P(a > b) with ties half, over every pair (unpaired) or seed by seed (paired).
fn win_rate(a: &[f64], b: &[f64], paired: bool) -> f64 {
    let score = |x: f64, y: f64| match x.total_cmp(&y) {
        std::cmp::Ordering::Greater => 1.0,
        std::cmp::Ordering::Equal => 0.5,
        std::cmp::Ordering::Less => 0.0,
    };
    if paired {
        let n = a.len().min(b.len());
        return a.iter().zip(b).map(|(&x, &y)| score(x, y)).sum::<f64>() / n as f64;
    }
    // Mann-Whitney through ranks of the pooled values.
    let pooled: Vec<f64> = a.iter().chain(b).copied().collect();
    let r = ranks(&pooled);
    let ra: f64 = r[..a.len()].iter().sum();
    let u = ra - (a.len() * (a.len() + 1)) as f64 / 2.0;
    u / (a.len() * b.len()) as f64
}

/// P(A reaches deeper than B) from the builds' per-seed outcomes `a` and `b` (index = seed), with
/// `n` bootstrap resamples: of seeds when `paired`, of each build's runs separately otherwise.
pub fn beats(a: &[f64], b: &[f64], paired: bool, n: usize) -> Option<Beat> {
    if a.is_empty() || b.is_empty() || (paired && a.len() != b.len()) {
        return None;
    }
    let p = win_rate(a, b, paired);
    let mut rng = Split(0x000B_EA75);
    let mut draws: Vec<f64> = (0..n)
        .map(|_| {
            if paired {
                let pick: Vec<usize> = (0..a.len()).map(|_| rng.below(a.len())).collect();
                let ra: Vec<f64> = pick.iter().map(|&i| a[i]).collect();
                let rb: Vec<f64> = pick.iter().map(|&i| b[i]).collect();
                win_rate(&ra, &rb, true)
            } else {
                let ra: Vec<f64> = (0..a.len()).map(|_| a[rng.below(a.len())]).collect();
                let rb: Vec<f64> = (0..b.len()).map(|_| b[rng.below(b.len())]).collect();
                win_rate(&ra, &rb, false)
            }
        })
        .collect();
    draws.sort_by(f64::total_cmp);
    let at = |q: f64| {
        draws
            .get(((draws.len() as f64 - 1.0) * q).round() as usize)
            .copied()
    };
    Some(Beat {
        p,
        lo: at(0.025).unwrap_or(p),
        hi: at(0.975).unwrap_or(p),
    })
}

/// One run's outcomes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    pub subject: usize,
    pub dive: usize,
    pub run: usize,
    /// The deepest floor it reached.
    pub depth: f64,
    /// Health lost over the whole run.
    pub hp_lost: f64,
}

/// What `spread_json` reads: floor columns by dive, for the correlation heatmap; one outcome per
/// run; every fight's health cost by subject.
pub struct Spread<'a> {
    pub subjects: &'a [String],
    /// Each subject's tier; luck and "beats" are only between subjects of one tier.
    pub tiers: &'a [Tier],
    pub dives: usize,
    pub columns: &'a [&'a str],
    /// `(dive, values by column)` per floor row.
    pub floors: &'a [(usize, Vec<f64>)],
    pub outcomes: &'a [Outcome],
    pub fights: &'a [(usize, f64)],
    /// True when two builds on a seed play the same floors (the test in `balance/floors.rs`).
    pub paired: bool,
    pub resamples: usize,
}

fn matrix(m: &[Vec<Option<f64>>]) -> String {
    let rows: Vec<String> = m
        .iter()
        .map(|row| {
            let cells: Vec<String> = row.iter().map(|x| x.map_or("null".into(), num)).collect();
            format!("[{}]", cells.join(","))
        })
        .collect();
    format!("[{}]", rows.join(","))
}

/// The `spread` object of `raw.json`'s `stats`: `correlation` (Spearman over the floor columns,
/// pooled and per dive), `luck` (per dive, for depth and hp lost: build share, luck share, ICC and
/// the smallest detectable difference), `beats` (per dive, a matrix over subjects of P(row deeper
/// than column) with its interval) and `tail` (per subject, mean fight cost against its worst 5%).
pub fn spread_json(s: &Spread) -> String {
    let columns_of = |dive: Option<usize>| -> Vec<Vec<f64>> {
        (0..s.columns.len())
            .map(|c| {
                s.floors
                    .iter()
                    .filter(|(d, _)| dive.is_none_or(|x| x == *d))
                    .map(|(_, v)| v[c])
                    .collect()
            })
            .collect()
    };
    let names: Vec<String> = s.columns.iter().map(|c| text(c)).collect();
    let per_dive: Vec<String> = (0..s.dives)
        .map(|d| matrix(&spearman(&columns_of(Some(d)))))
        .collect();
    let mut out = format!(
        "{{\"correlation\":{{\"columns\":[{}],\"pooled\":{},\"dives\":[{}]}}",
        names.join(","),
        matrix(&spearman(&columns_of(None))),
        per_dive.join(","),
    );
    let subjects: Vec<String> = s.subjects.iter().map(|n| text(n)).collect();
    // Luck, per dive and outcome.
    // Within a tier only: `dives` is the first tier present's, `by_tier` has every tier's.
    let present: Vec<Tier> = [Tier::Naive, Tier::Careful, Tier::Competent]
        .into_iter()
        .filter(|t| s.tiers.contains(t))
        .collect();
    let mut by_tier = Vec::new();
    for &tier in &present {
        let mut luck = Vec::new();
        for d in 0..s.dives {
            let mut cells = Vec::new();
            for pick in [|o: &Outcome| o.depth, |o: &Outcome| o.hp_lost] {
                let values: Vec<(usize, f64)> = s
                    .outcomes
                    .iter()
                    .filter(|o| o.dive == d && s.tiers.get(o.subject) == Some(&tier))
                    .map(|o| (o.subject, pick(o)))
                    .collect();
                cells.push(match luck_share(&values) {
                    Some(l) => format!(
                        "{{\"build\":{},\"luck\":{},\"icc\":{},\"min\":{},\"n\":{}}}",
                        num(l.build),
                        num(l.luck),
                        num(l.icc),
                        min_detectable(&values).map_or("null".into(), num),
                        num(l.n),
                    ),
                    None => "null".to_string(),
                });
            }
            luck.push(format!("[{}]", cells.join(",")));
        }
        by_tier.push(luck);
    }
    let tier_names: Vec<String> = present.iter().map(|t| text(t.name())).collect();
    let tables: Vec<String> = by_tier
        .iter()
        .map(|l| format!("[{}]", l.join(",")))
        .collect();
    let _ = write!(
        out,
        ",\"luck\":{{\"outcomes\":[\"depth\",\"hp_lost\"],\"tiers\":[{}],\"dives\":[{}],\"by_tier\":[{}]}}",
        tier_names.join(","),
        by_tier.first().map_or(String::new(), |l| l.join(",")),
        tables.join(",")
    );
    // P(row deeper than column), per dive.
    let mut dives = Vec::new();
    for d in 0..s.dives {
        let mut by_run: Vec<Vec<f64>> = vec![Vec::new(); s.subjects.len()];
        let mut mine: Vec<&Outcome> = s.outcomes.iter().filter(|o| o.dive == d).collect();
        mine.sort_by_key(|o| o.run);
        for o in mine {
            by_run[o.subject].push(o.depth);
        }
        let cell = |i: usize, j: usize, pick: fn(&Beat) -> f64| {
            if i == j || s.tiers.get(i) != s.tiers.get(j) {
                return "null".to_string();
            }
            beats(&by_run[i], &by_run[j], s.paired, s.resamples)
                .map_or("null".to_string(), |b| num(pick(&b)))
        };
        let grid = |pick: fn(&Beat) -> f64| -> String {
            let rows: Vec<String> = (0..s.subjects.len())
                .map(|i| {
                    let cells: Vec<String> =
                        (0..s.subjects.len()).map(|j| cell(i, j, pick)).collect();
                    format!("[{}]", cells.join(","))
                })
                .collect();
            format!("[{}]", rows.join(","))
        };
        dives.push(format!(
            "{{\"p\":{},\"lo\":{},\"hi\":{}}}",
            grid(|b| b.p),
            grid(|b| b.lo),
            grid(|b| b.hi)
        ));
    }
    let _ = write!(
        out,
        ",\"beats\":{{\"paired\":{},\"subjects\":[{}],\"dives\":[{}]}}",
        s.paired,
        subjects.join(","),
        dives.join(",")
    );
    // Tail risk per subject.
    let tail: Vec<String> = (0..s.subjects.len())
        .filter_map(|i| {
            let xs: Vec<f64> = s.fights.iter().filter(|f| f.0 == i).map(|f| f.1).collect();
            let mean = xs.iter().sum::<f64>() / xs.len().max(1) as f64;
            Some(format!(
                "{{\"subject\":{i},\"n\":{},\"mean\":{},\"cvar\":{}}}",
                xs.len(),
                num(mean),
                num(cvar(&xs, 0.05)?),
            ))
        })
        .collect();
    let _ = write!(out, ",\"tail\":[{}]}}", tail.join(","));
    out
}

#[cfg(test)]
mod spread_tests {
    use super::*;

    #[test]
    fn a_monotone_column_has_rho_one_with_itself() {
        let x = [3.0, 1.0, 4.0, 1.5, 9.0, 2.6];
        assert_eq!(spearman_pair(&x, &x), Some(1.0));
        let squared: Vec<f64> = x.iter().map(|v| v * v).collect();
        assert!((spearman_pair(&x, &squared).unwrap() - 1.0).abs() < 1e-12);
        let down: Vec<f64> = x.iter().map(|v| -v).collect();
        assert!((spearman_pair(&x, &down).unwrap() + 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_constant_column_has_no_rho() {
        assert_eq!(spearman_pair(&[1.0, 1.0, 1.0], &[1.0, 2.0, 3.0]), None);
    }

    #[test]
    fn luck_is_nothing_when_runs_match_within_a_build() {
        let values = [(0, 1.0), (0, 1.0), (1, 5.0), (1, 5.0), (2, 9.0), (2, 9.0)];
        let l = luck_share(&values).unwrap();
        assert_eq!(l.luck, 0.0);
        assert_eq!(l.build, 1.0);
    }

    #[test]
    fn luck_is_all_when_builds_are_alike() {
        let values = [(0, 1.0), (0, 5.0), (1, 1.0), (1, 5.0)];
        let l = luck_share(&values).unwrap();
        assert_eq!(l.build, 0.0);
        assert!(min_detectable(&values).unwrap() > 0.0);
    }

    #[test]
    fn beats_is_one_when_a_is_deeper_on_every_seed() {
        let a: Vec<f64> = (0..20).map(|i| 5.0 + f64::from(i % 3)).collect();
        let b: Vec<f64> = a.iter().map(|x| x - 1.0).collect();
        let paired = beats(&a, &b, true, 100).unwrap();
        assert_eq!((paired.p, paired.lo, paired.hi), (1.0, 1.0, 1.0));
        assert!(beats(&b, &a, true, 100).unwrap().p == 0.0);
        // Unpaired the same data has overlap, so only the point estimate is checked to be high.
        assert!(beats(&a, &b, false, 100).unwrap().p > 0.5);
    }

    #[test]
    fn the_bootstrap_is_the_same_every_time() {
        let a = [1.0, 4.0, 2.0, 8.0, 5.0];
        let b = [2.0, 3.0, 2.0, 9.0, 1.0];
        assert_eq!(beats(&a, &b, true, 200), beats(&a, &b, true, 200));
    }

    #[test]
    fn the_worst_five_percent_of_one_to_a_hundred_average_ninety_eight() {
        let xs: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(cvar(&xs, 0.05), Some(98.0));
    }

    #[test]
    fn the_spread_json_names_every_table() {
        let outcomes: Vec<Outcome> = (0..2)
            .flat_map(|subject| {
                (0..6).map(move |run| Outcome {
                    subject,
                    dive: 0,
                    run,
                    depth: (run + subject) as f64,
                    hp_lost: (run * 2) as f64,
                })
            })
            .collect();
        let floors: Vec<(usize, Vec<f64>)> = (0..6)
            .map(|i| (0, vec![i as f64, (i * i) as f64]))
            .collect();
        let subjects = ["a".to_string(), "b".to_string()];
        let out = spread_json(&Spread {
            subjects: &subjects,
            tiers: &[Tier::Naive, Tier::Naive],
            dives: 1,
            columns: &["floor", "turns"],
            floors: &floors,
            outcomes: &outcomes,
            fights: &[(0, 1.0), (0, 3.0), (1, 2.0)],
            paired: true,
            resamples: 50,
        });
        for key in ["correlation", "luck", "beats", "tail", "pooled", "cvar"] {
            assert!(out.contains(&format!("\"{key}\"")), "{key}");
        }
    }
}
