//! Growth against the floors (docs/plans/balance-stats.md, Decisions): the learning build's
//! pressure on each floor against its frozen twin's, which rises only because the floors do.
//! Pressure is the mean over the runs that entered a floor of HP lost per fight as a share of max
//! HP, a death counting as all the HP it had left lost. Pure functions over `Entry` rows; a
//! bootstrap over seeds on a fixed generator gives the intervals.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::stats::{Split, num};
use crate::text;

/// One run's floor, by the learning build or its frozen twin.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// A build at a level, as `survival` names it.
    pub subject: usize,
    pub dive: usize,
    pub frozen: bool,
    /// The seed.
    pub run: usize,
    /// From 1.
    pub floor: u32,
    pub max_hp: u32,
    /// HP each fight on the floor cost.
    pub lost: Vec<u32>,
    pub died: bool,
    /// What the floor cost in all (the measure when no fight was seen).
    pub hp_lost: u32,
    /// The sweep level the build's XP so far equals; None without a sweep.
    pub level: Option<f64>,
}

impl Entry {
    /// The floor's pressure on this run. A death's last fight already lost all that was left.
    fn value(&self) -> f64 {
        let max = f64::from(self.max_hp.max(1));
        if !self.lost.is_empty() {
            self.lost.iter().map(|&x| f64::from(x)).sum::<f64>() / self.lost.len() as f64 / max
        } else if self.died {
            f64::from(self.hp_lost) / max
        } else {
            0.0
        }
    }
}

/// A estimate with its 95% bootstrap interval.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub p: f64,
    pub lo: f64,
    pub hi: f64,
}

/// Per seed, the value of each floor played (learning, twin); seeds a side lacks are empty.
struct Seeds {
    learning: Vec<Vec<f64>>,
    twin: Vec<Vec<f64>>,
}

fn per_run(rows: &[Entry], frozen: bool) -> BTreeMap<usize, Vec<f64>> {
    let mut picked: BTreeMap<usize, Vec<(u32, f64)>> = BTreeMap::new();
    for row in rows.iter().filter(|r| r.frozen == frozen) {
        picked
            .entry(row.run)
            .or_default()
            .push((row.floor, row.value()));
    }
    picked
        .into_iter()
        .map(|(run, mut floors)| {
            floors.sort_by_key(|&(floor, _)| floor);
            (run, floors.into_iter().map(|(_, v)| v).collect())
        })
        .collect()
}

fn seeds(rows: &[Entry]) -> Seeds {
    let (mut l, mut t) = (per_run(rows, false), per_run(rows, true));
    let runs: Vec<usize> = l
        .keys()
        .chain(t.keys())
        .copied()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    Seeds {
        learning: runs
            .iter()
            .map(|r| l.remove(r).unwrap_or_default())
            .collect(),
        twin: runs
            .iter()
            .map(|r| t.remove(r).unwrap_or_default())
            .collect(),
    }
}

/// The mean over the runs that entered each floor.
fn by_floor<'a>(runs: impl Iterator<Item = &'a Vec<f64>> + Clone) -> Vec<Option<f64>> {
    let depth = runs.clone().map(Vec::len).max().unwrap_or(0);
    (0..depth)
        .map(|f| {
            let v: Vec<f64> = runs.clone().filter_map(|r| r.get(f).copied()).collect();
            (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
        })
        .collect()
}

/// Pressure per floor (index 0 is floor 1) of the learning build or, `frozen`, its twin; `None`
/// where no run entered the floor.
#[cfg(test)]
pub fn pressure(rows: &[Entry], frozen: bool) -> Vec<Option<f64>> {
    by_floor(per_run(rows, frozen).values())
}

/// The slope of log learning pressure on log twin pressure over the floors both have: 0 when the
/// build's pressure stays flat while the world's rises, 1 when growth absorbed nothing, below 0
/// when it falls.
pub fn difficulty_beta(learning: &[Option<f64>], twin: &[Option<f64>]) -> Option<f64> {
    let points: Vec<(f64, f64)> = learning
        .iter()
        .zip(twin)
        .filter_map(|(l, t)| match (l, t) {
            (Some(l), Some(t)) if *l > 0.0 && *t > 0.0 => Some((t.ln(), l.ln())),
            _ => None,
        })
        .collect();
    if points.len() < 2 {
        return None;
    }
    let n = points.len() as f64;
    let (mx, my) = (
        points.iter().map(|p| p.0).sum::<f64>() / n,
        points.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    if sxx < 1e-12 {
        return None;
    }
    Some(points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f64>() / sxx)
}

/// How much of the world's rise since floor 1 the learning build's pressure did not take, at
/// `floor` (index): 1 − (its rise) / (the twin's); `None` where the twin has not risen.
pub fn absorption(learning: &[Option<f64>], twin: &[Option<f64>], floor: usize) -> Option<f64> {
    let rise = |v: &[Option<f64>]| Some(v.get(floor).copied()?? - v.first().copied()??);
    let world = rise(twin)?;
    if world.abs() <= 1e-12 {
        return None;
    }
    Some(1.0 - rise(learning)? / world)
}

/// The sweep level a build's XP equals: linear between the sweep's levels, held at the ends.
pub fn effective_level(xp: f64, levels: &[u32], xps: &[u32]) -> f64 {
    let n = levels.len().min(xps.len());
    if n == 0 {
        return 0.0;
    }
    if xp <= f64::from(xps[0]) {
        return f64::from(levels[0]);
    }
    for i in 1..n {
        let (a, b) = (f64::from(xps[i - 1]), f64::from(xps[i]));
        if xp <= b {
            let t = if b > a { (xp - a) / (b - a) } else { 1.0 };
            let (la, lb) = (f64::from(levels[i - 1]), f64::from(levels[i]));
            return la + t * (lb - la);
        }
    }
    f64::from(levels[n - 1])
}

fn quantile(sorted: &[f64], q: f64) -> Option<f64> {
    sorted
        .get(((sorted.len() as f64 - 1.0) * q).round() as usize)
        .copied()
}

fn band(p: f64, mut draws: Vec<f64>) -> Band {
    draws.sort_by(f64::total_cmp);
    Band {
        p,
        lo: quantile(&draws, 0.025).unwrap_or(p),
        hi: quantile(&draws, 0.975).unwrap_or(p),
    }
}

fn bands(points: &[Option<f64>], draws: &[Vec<Option<f64>>]) -> Vec<Option<Band>> {
    points
        .iter()
        .enumerate()
        .map(|(f, p)| {
            let p = (*p)?;
            Some(band(
                p,
                draws
                    .iter()
                    .filter_map(|d| d.get(f).copied().flatten())
                    .collect(),
            ))
        })
        .collect()
}

/// What `growth_json` writes for one build and dive.
#[derive(Debug, Clone, PartialEq)]
pub struct Growth {
    pub learning: Vec<Option<Band>>,
    pub twin: Vec<Option<Band>>,
    /// `None` where the twin's rise is inside its own interval.
    pub absorption: Vec<Option<Band>>,
    pub beta: Option<Band>,
}

/// Pressure by floor (from 1), None where no run came.
type PerFloor = Vec<Option<f64>>;

/// The statistics for one build and dive, over `resamples` bootstrap draws of seeds (each draw
/// takes a seed's learning run and its twin together).
pub fn growth(rows: &[Entry], resamples: usize) -> Growth {
    let s = seeds(rows);
    let n = s.learning.len();
    let (l, t) = (by_floor(s.learning.iter()), by_floor(s.twin.iter()));
    let mut rng = Split(0x0006_2047);
    let mut draws: Vec<(PerFloor, PerFloor)> = Vec::new();
    for _ in 0..resamples {
        if n == 0 {
            break;
        }
        let pick: Vec<usize> = (0..n).map(|_| rng.below(n)).collect();
        draws.push((
            by_floor(pick.iter().map(|&i| &s.learning[i])),
            by_floor(pick.iter().map(|&i| &s.twin[i])),
        ));
    }
    let (dl, dt): (Vec<_>, Vec<_>) = draws.iter().cloned().unzip();
    let absorption = (0..l.len())
        .map(|f| {
            let p = absorption(&l, &t, f)?;
            // The twin's rise must clear zero in its own interval.
            let mut rise: Vec<f64> = dt
                .iter()
                .filter_map(|d| Some(d.get(f).copied()?? - d.first().copied()??))
                .collect();
            rise.sort_by(f64::total_cmp);
            if quantile(&rise, 0.025).is_some_and(|lo| lo <= 0.0) {
                return None;
            }
            let ds: Vec<f64> = draws
                .iter()
                .filter_map(|(l, t)| absorption(l, t, f))
                .collect();
            Some(band(p, ds))
        })
        .collect();
    let beta = difficulty_beta(&l, &t).map(|b| {
        band(
            b,
            draws
                .iter()
                .filter_map(|(l, t)| difficulty_beta(l, t))
                .collect(),
        )
    });
    Growth {
        learning: bands(&l, &dl),
        twin: bands(&t, &dt),
        absorption,
        beta,
    }
}

fn band_json(b: &Option<Band>) -> String {
    b.map_or("null".to_string(), |b| {
        format!("[{},{},{}]", num(b.p), num(b.lo), num(b.hi))
    })
}

fn list(bands: &[Option<Band>]) -> String {
    let items: Vec<String> = bands.iter().map(band_json).collect();
    format!("[{}]", items.join(","))
}

/// The `growth` object of `raw.json`'s `stats`: per subject and dive that has twin rows, `n` seeds,
/// pressure by floor for the learning build and the twin as `[p, lo, hi]` (null where no run came),
/// absorption by floor, the difficulty beta, and the effective level by floor as
/// `[median, p10, p90]` of the learning runs.
pub fn growth_json(rows: &[Entry], subjects: &[String], dives: usize, resamples: usize) -> String {
    let names: Vec<String> = subjects.iter().map(|n| text(n)).collect();
    let mut cells: Vec<String> = Vec::new();
    for subject in 0..subjects.len() {
        for dive in 0..dives {
            let mine: Vec<Entry> = rows
                .iter()
                .filter(|r| r.subject == subject && r.dive == dive)
                .cloned()
                .collect();
            if !mine.iter().any(|r| r.frozen) || mine.iter().all(|r| r.frozen) {
                continue;
            }
            let g = growth(&mine, resamples);
            let runs = per_run(&mine, false).len();
            let depth = g.learning.len();
            let level: Vec<String> = (1..=depth)
                .map(|floor| {
                    let mut v: Vec<f64> = mine
                        .iter()
                        .filter(|r| !r.frozen && r.floor as usize == floor)
                        .filter_map(|r| r.level)
                        .collect();
                    v.sort_by(f64::total_cmp);
                    match (quantile(&v, 0.5), quantile(&v, 0.1), quantile(&v, 0.9)) {
                        (Some(m), Some(lo), Some(hi)) => {
                            format!("[{},{},{}]", num(m), num(lo), num(hi))
                        }
                        _ => "null".to_string(),
                    }
                })
                .collect();
            let mut cell = String::new();
            let _ = write!(
                cell,
                "{{\"subject\":{subject},\"dive\":{dive},\"n\":{runs},\"learning\":{},\"twin\":{},\"absorption\":{},\"beta\":{},\"level\":[{}]}}",
                list(&g.learning),
                list(&g.twin),
                list(&g.absorption),
                band_json(&g.beta),
                level.join(","),
            );
            cells.push(cell);
        }
    }
    format!(
        "{{\"subjects\":[{}],\"cells\":[\n{}\n]}}",
        names.join(","),
        cells.join(",\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(run: usize, floor: u32, frozen: bool, lost: &[u32], died: bool) -> Entry {
        Entry {
            subject: 0,
            dive: 0,
            frozen,
            run,
            floor,
            max_hp: 20,
            lost: lost.to_vec(),
            died,
            hp_lost: lost.iter().sum(),
            level: Some(1.0),
        }
    }

    #[test]
    fn pressure_is_the_mean_share_of_max_health_lost_per_fight() {
        let rows = [
            entry(0, 1, false, &[5], false),
            entry(1, 1, false, &[10], false),
        ];
        assert_eq!(pressure(&rows, false), vec![Some(0.375)]);
        assert_eq!(pressure(&rows, true), Vec::<Option<f64>>::new());
    }

    #[test]
    fn a_death_with_four_health_left_counts_four() {
        let rows = [entry(0, 1, false, &[4], true)];
        assert_eq!(pressure(&rows, false), vec![Some(0.2)]);
    }

    fn some(xs: &[f64]) -> Vec<Option<f64>> {
        xs.iter().map(|&x| Some(x)).collect()
    }

    #[test]
    fn beta_is_zero_when_learning_pressure_is_flat_and_the_twins_rises() {
        let b = difficulty_beta(&some(&[0.2, 0.2, 0.2]), &some(&[0.1, 0.2, 0.4])).unwrap();
        assert!(b.abs() < 1e-9, "{b}");
    }

    #[test]
    fn beta_is_one_when_the_two_are_equal() {
        let t = some(&[0.1, 0.2, 0.4]);
        assert!((difficulty_beta(&t, &t).unwrap() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn beta_is_negative_when_learning_pressure_falls() {
        let b = difficulty_beta(&some(&[0.4, 0.2, 0.1]), &some(&[0.1, 0.2, 0.4])).unwrap();
        assert!(b < 0.0, "{b}");
    }

    #[test]
    fn absorption_is_one_for_flat_learning_pressure() {
        let a = absorption(&some(&[0.2, 0.2, 0.2]), &some(&[0.1, 0.2, 0.4]), 2).unwrap();
        assert!((a - 1.0).abs() < 1e-9);
        assert_eq!(absorption(&some(&[0.2, 0.3]), &some(&[0.2, 0.2]), 1), None);
    }

    #[test]
    fn the_effective_level_of_the_xp_at_sweep_level_six_is_six() {
        let (levels, xps) = ([5, 6, 7], [100, 250, 500]);
        assert!((effective_level(250.0, &levels, &xps) - 6.0).abs() < 1e-9);
        assert!((effective_level(375.0, &levels, &xps) - 6.5).abs() < 1e-9);
        assert_eq!(effective_level(10.0, &levels, &xps), 5.0);
    }

    #[test]
    fn the_growth_json_names_each_cell_and_is_the_same_every_time() {
        let mut rows = Vec::new();
        for run in 0..8 {
            for floor in 1..=3 {
                rows.push(entry(run, floor, false, &[3], false));
                rows.push(entry(
                    run,
                    floor,
                    true,
                    &[2 + floor + (run as u32 % 2)],
                    false,
                ));
            }
        }
        let names = vec!["pit fighter".to_string()];
        let json = growth_json(&rows, &names, 1, 50);
        assert!(
            json.contains("\"cells\"") && json.contains("\"beta\":["),
            "{json}"
        );
        assert_eq!(json, growth_json(&rows, &names, 1, 50));
    }
}
