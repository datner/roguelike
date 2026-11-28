//! `bench/raw.json`, the report run's raw rows (docs/plans/balance-stats.md, Decisions): columnar,
//! each table a list of column names and rows of integers over string dictionaries, so the file
//! stays small and the page can slice it without parsing objects. Hand-written like `report.json`.

use std::fmt::Write as _;

use game::balance::{End, Tier};

use crate::floors::DiveRow;
use crate::growth::{Entry as GrowthEntry, effective_level, growth_json};
use crate::stats::{Floor, Outcome, Spread, spread_json, survival_json, sweep_json};
use crate::text;

pub use crate::sweep::Sweep;

/// The sweep's real columns (`mean` … `taken_p90`) are written times 1000, rounded.
const SWEEP_COLUMNS: [&str; 14] = [
    "build",
    "scenario",
    "level",
    "window",
    "n",
    "mean",
    "sd",
    "p10",
    "p25",
    "p50",
    "p75",
    "p90",
    "taken_mean",
    "taken_p90",
];

/// `frozen` is 0 for the learning build and 1 for its twin; `max_hp` the health ceiling on
/// leaving the floor; `eff_level` the sweep level the build's XP equals, times 100; `tier`
/// indexes `tiers`, last so the older columns keep their indices.
const FLOOR_COLUMNS: [&str; 19] = [
    "build",
    "level",
    "dive",
    "seed",
    "floor",
    "xp",
    "turns",
    "keys",
    "hp_lost",
    "hp_left",
    "hp_low",
    "fights",
    "rested",
    "end",
    "cause",
    "frozen",
    "max_hp",
    "eff_level",
    "tier",
];
const FROZEN: usize = 15;
const FIGHT_COLUMNS: [&str; 3] = ["floor_row", "keys", "hp_lost"];

/// Strings in first-seen order, so the file is the same for the same run.
#[derive(Default)]
struct Dict(Vec<String>);

impl Dict {
    fn id(&mut self, name: &str) -> i64 {
        let at = self
            .0
            .iter()
            .position(|seen| seen == name)
            .unwrap_or_else(|| {
                self.0.push(name.to_string());
                self.0.len() - 1
            });
        int(at)
    }

    fn json(&self) -> String {
        let items: Vec<String> = self.0.iter().map(|name| text(name)).collect();
        format!("[{}]", items.join(","))
    }
}

fn int(n: impl TryInto<i64>) -> i64 {
    n.try_into().unwrap_or(i64::MAX)
}

/// The `end` column: 0 on a floor the run went on from, else how the run ended there.
fn end_code(ended: Option<End>) -> i64 {
    match ended {
        None => 0,
        Some(End::Depth) => 1,
        Some(End::Died) => 2,
        Some(End::Stuck) => 3,
        Some(End::Bottom) => 4,
    }
}

/// One row per floor each run played (a run's rows stop at the floor it ended on), and one fight
/// row per fight, pointing at its floor row. `xp` is the build's XP at the floor's end: what it
/// began the dive with plus all it gained. `end` is 0 on a floor the run went on from, then 1
/// depth, 2 died, 3 stuck, 4 bottom; `cause` indexes `causes` (-1 for none). `level` is the
/// level the build was dressed at, 0 for the build as written (`Level::number`).
pub fn json(dives: &[DiveRow], sweep: Option<&Sweep>) -> String {
    let (mut builds, mut causes, mut names) = (Dict::default(), Dict::default(), Dict::default());
    let mut floors: Vec<Vec<i64>> = Vec::new();
    let mut fights: Vec<Vec<i64>> = Vec::new();
    // The same floors for `stats`, whose subject is a build at a level.
    let mut subjects = Dict::default();
    // Each subject's tier, by subject index, so the statistics compare within a tier.
    let mut subject_tiers: Vec<Tier> = Vec::new();
    let mut tiers = Dict::default();
    let mut checkpoints: Vec<Floor> = Vec::new();
    let mut outcomes: Vec<Outcome> = Vec::new();
    let mut fight_costs: Vec<(usize, f64)> = Vec::new();
    let mut growth: Vec<GrowthEntry> = Vec::new();
    // None without a sweep, or for a build the sweep has no XP for: written -1 and null.
    let eff = |build: &str, xp: i64| -> Option<i64> {
        sweep.and_then(|s| {
            let (_, xps) = s.xp.iter().find(|(name, _)| name == build)?;
            Some((effective_level(xp as f64, &s.levels, xps) * 100.0).round() as i64)
        })
    };
    let entry = |subject: usize,
                 dive: i64,
                 seed: usize,
                 (at, floor): (usize, &game::balance::FloorRun),
                 frozen: bool,
                 died: bool,
                 level: Option<i64>| GrowthEntry {
        subject,
        dive: usize::try_from(dive).unwrap_or(0),
        frozen,
        run: seed,
        floor: u32::try_from(at + 1).unwrap_or(u32::MAX),
        max_hp: floor.max_hp,
        lost: floor.fights.iter().map(|f| f.hp_lost).collect(),
        died,
        hp_lost: floor.hp_lost,
        level: level.map(|l| l as f64 / 100.0),
    };
    for row in dives {
        let build = builds.id(&row.build);
        let dive = names.id(&row.dive.name);
        let level = i64::from(row.level.number());
        let subject = usize::try_from(subjects.id(&row.name())).unwrap_or(0);
        if subject == subject_tiers.len() {
            subject_tiers.push(row.tier);
        }
        let tier = tiers.id(row.tier.name());
        for (seed, run) in row.runs.iter().enumerate() {
            outcomes.push(Outcome {
                subject,
                dive: usize::try_from(dive).unwrap_or(0),
                run: seed,
                depth: run.floors.len() as f64,
                hp_lost: run.floors.iter().map(|f| f64::from(f.hp_lost)).sum(),
            });
            let mut xp = i64::from(run.start.values().sum::<u32>());
            for (at, floor) in run.floors.iter().enumerate() {
                xp += i64::from(floor.xp_total());
                let last = at + 1 == run.floors.len();
                let ended = last.then_some(run.ended);
                let end = end_code(ended);
                let cause = match &floor.died_to {
                    Some(cause) if last && run.ended == End::Died => causes.id(cause),
                    _ => -1,
                };
                checkpoints.push(Floor {
                    subject,
                    dive: usize::try_from(dive).unwrap_or(0),
                    run: seed,
                    floor: u32::try_from(at + 1).unwrap_or(u32::MAX),
                    end: ended,
                    cause: usize::try_from(cause).ok(),
                });
                for fight in &floor.fights {
                    fight_costs.push((subject, f64::from(fight.hp_lost)));
                    fights.push(vec![
                        int(floors.len()),
                        i64::from(fight.keys),
                        i64::from(fight.hp_lost),
                    ]);
                }
                floors.push(vec![
                    build,
                    level,
                    dive,
                    int(seed),
                    int(at + 1),
                    xp,
                    i64::from(floor.turns),
                    i64::from(floor.keypresses),
                    i64::from(floor.hp_lost),
                    i64::from(floor.hp_left),
                    i64::from(floor.hp_low),
                    int(floor.fights.len()),
                    i64::from(floor.rested),
                    end,
                    cause,
                    0,
                    i64::from(floor.max_hp),
                    eff(&row.build, xp).unwrap_or(-1),
                    tier,
                ]);
                growth.push(entry(
                    subject,
                    dive,
                    seed,
                    (at, floor),
                    false,
                    last && run.ended == End::Died,
                    eff(&row.build, xp),
                ));
            }
        }
        // The frozen twins: floors rows and growth entries only, never the survival statistics.
        for (seed, run) in row.twins.iter().enumerate() {
            let mut xp = i64::from(run.start.values().sum::<u32>());
            for (at, floor) in run.floors.iter().enumerate() {
                xp += i64::from(floor.xp_total());
                let last = at + 1 == run.floors.len();
                let died = last && run.ended == End::Died;
                floors.push(vec![
                    build,
                    level,
                    dive,
                    int(seed),
                    int(at + 1),
                    xp,
                    i64::from(floor.turns),
                    i64::from(floor.keypresses),
                    i64::from(floor.hp_lost),
                    i64::from(floor.hp_left),
                    i64::from(floor.hp_low),
                    int(floor.fights.len()),
                    i64::from(floor.rested),
                    end_code(last.then_some(run.ended)),
                    // A twin's death cause stays out of `causes`: the incidence is the
                    // learning build's alone.
                    -1,
                    1,
                    i64::from(floor.max_hp),
                    eff(&row.build, xp).unwrap_or(-1),
                    tier,
                ]);
                growth.push(entry(
                    subject,
                    dive,
                    seed,
                    (at, floor),
                    true,
                    died,
                    eff(&row.build, xp),
                ));
            }
        }
    }
    // The sweep's rows share the build dictionary with the dives'.
    let mut scenarios = Dict::default();
    let mut sweep_rows: Vec<Vec<i64>> = Vec::new();
    if let Some(sweep) = sweep {
        let milli = |x: f64| (x * 1000.0).round() as i64;
        for cell in &sweep.cells {
            let mut row = vec![
                builds.id(&cell.build),
                scenarios.id(&cell.scenario),
                i64::from(cell.level),
                // 0 the burst window, 1 the sustained.
                i64::from(cell.window != crate::BURST),
                int(cell.n),
                milli(cell.mean),
                milli(cell.sd),
            ];
            row.extend(cell.p.map(milli));
            row.push(milli(cell.taken_mean));
            row.push(milli(cell.taken_p90));
            sweep_rows.push(row);
        }
    }
    let mut out = format!(
        "{{\"version\":1,\"builds\":{},\"causes\":{},\"dives\":{},\"tiers\":{},\"scenarios\":{},\n\"floors\":{},\n\"fights\":{}",
        builds.json(),
        causes.json(),
        names.json(),
        tiers.json(),
        scenarios.json(),
        table(&FLOOR_COLUMNS, &floors),
        table(&FIGHT_COLUMNS, &fights),
    );
    if let Some(sweep) = sweep {
        let levels: Vec<String> = sweep.levels.iter().map(u32::to_string).collect();
        let xp: Vec<String> = sweep
            .xp
            .iter()
            .map(|(build, xp)| {
                let xp: Vec<String> = xp.iter().map(u32::to_string).collect();
                format!("{}:[{}]", text(build), xp.join(","))
            })
            .collect();
        // `table` opens with its own brace, which this object shares.
        let _ = write!(
            out,
            ",\n\"sweep\":{{\"levels\":[{}],\"xp\":{{{}}},{}",
            levels.join(","),
            xp.join(","),
            &table(&SWEEP_COLUMNS, &sweep_rows)[1..],
        );
    }
    let _ = write!(
        out,
        ",\n\"stats\":{{\"survival\":{}",
        survival_json(&checkpoints, &subjects.0, &subject_tiers, names.0.len()),
    );
    if let Some(sweep) = sweep {
        let _ = write!(
            out,
            ",\n\"sweep\":{}",
            sweep_json(sweep, &builds.0, &scenarios.0)
        );
    }
    let _ = write!(
        out,
        ",\n\"growth\":{}",
        growth_json(&growth, &subjects.0, names.0.len(), 200)
    );
    // Correlated columns: `floor` … `rested`.
    let first = FLOOR_COLUMNS
        .iter()
        .position(|c| *c == "floor")
        .unwrap_or(0);
    let last = FLOOR_COLUMNS
        .iter()
        .position(|c| *c == "rested")
        .unwrap_or(0);
    let floor_values: Vec<(usize, Vec<f64>)> = floors
        .iter()
        .filter(|row| row[FROZEN] == 0)
        .map(|row| {
            let values = row[first..=last].iter().map(|&x| x as f64).collect();
            (usize::try_from(row[2]).unwrap_or(0), values)
        })
        .collect();
    let _ = write!(
        out,
        ",\n\"spread\":{}",
        spread_json(&Spread {
            subjects: &subjects.0,
            tiers: &subject_tiers,
            dives: names.0.len(),
            columns: &FLOOR_COLUMNS[first..=last],
            floors: &floor_values,
            outcomes: &outcomes,
            fights: &fight_costs,
            // Two builds on a seed play the same floors (`balance::floors` tests).
            paired: true,
            resamples: 200,
        })
    );
    out.push('}');
    out.push_str("}\n");
    out
}

fn table(columns: &[&str], rows: &[Vec<i64>]) -> String {
    let names: Vec<String> = columns.iter().map(|name| text(name)).collect();
    let mut out = format!("{{\"columns\":[{}],\"rows\":[", names.join(","));
    for (at, row) in rows.iter().enumerate() {
        out.push_str(if at == 0 { "\n" } else { ",\n" });
        out.push('[');
        for (i, value) in row.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{value}");
        }
        out.push(']');
    }
    out.push_str("\n]}");
    out
}

#[cfg(test)]
mod tests {
    use game::balance::{Dive, DiveRun, Fight, FloorRun};

    use super::*;

    fn floor(keys: u32, died_to: Option<&str>, fights: &[(u32, u32)]) -> FloorRun {
        FloorRun {
            turns: keys * 2,
            keypresses: keys,
            hp_lost: 4,
            hp_left: if died_to.is_some() { 0 } else { 6 },
            max_hp: 20,
            hp_low: if died_to.is_some() { 0 } else { 3 },
            rested: 1,
            died_to: died_to.map(str::to_string),
            xp: [("melee".to_string(), 10)].into(),
            fights: fights
                .iter()
                .map(|&(keys, hp_lost)| Fight { keys, hp_lost })
                .collect(),
            ..FloorRun::default()
        }
    }

    #[test]
    fn rows_ends_causes_and_fights_point_at_their_floors() {
        let dive = Dive {
            name: "Caves".to_string(),
            dungeon: "Caves".to_string(),
            phase: None,
            floors: 2,
        };
        let rows = vec![DiveRow {
            twins: Vec::new(),
            build: "pit fighter".to_string(),
            tier: game::balance::Tier::Naive,
            level: game::balance::Level::At(10),
            dive,
            runs: vec![
                DiveRun {
                    start: [("melee".to_string(), 5)].into(),
                    floors: vec![
                        floor(3, None, &[(2, 1)]),
                        floor(4, Some("goblin"), &[(1, 4), (2, 0)]),
                    ],
                    ended: End::Died,
                },
                DiveRun {
                    start: Default::default(),
                    floors: vec![floor(3, None, &[]), floor(5, None, &[(3, 2)])],
                    ended: End::Depth,
                },
            ],
        }];
        let parsed: serde_json::Value = serde_json::from_str(&json(&rows, None)).unwrap();
        assert_eq!(parsed["builds"], serde_json::json!(["pit fighter"]));
        assert_eq!(parsed["causes"], serde_json::json!(["goblin"]));
        assert_eq!(parsed["dives"], serde_json::json!(["Caves"]));
        assert_eq!(parsed["tiers"], serde_json::json!(["naive"]));
        assert_eq!(parsed["floors"]["columns"].as_array().unwrap().len(), 19);
        assert_eq!(parsed["floors"]["columns"][FROZEN], "frozen");
        // No sweep, so no effective level: -1. The last column is the tier.
        assert_eq!(
            parsed["floors"]["rows"],
            serde_json::json!([
                [0, 10, 0, 0, 1, 15, 6, 3, 4, 6, 3, 1, 1, 0, -1, 0, 20, -1, 0],
                [0, 10, 0, 0, 2, 25, 8, 4, 4, 0, 0, 2, 1, 2, 0, 0, 20, -1, 0],
                [0, 10, 0, 1, 1, 10, 6, 3, 4, 6, 3, 0, 1, 0, -1, 0, 20, -1, 0],
                [
                    0, 10, 0, 1, 2, 20, 10, 5, 4, 6, 3, 1, 1, 1, -1, 0, 20, -1, 0
                ],
            ])
        );
        assert_eq!(
            parsed["stats"]["survival"]["tiers"],
            serde_json::json!(["naive"])
        );
        // No twins, so no growth cells.
        assert_eq!(parsed["stats"]["growth"]["cells"], serde_json::json!([]));
        assert_eq!(
            parsed["fights"]["rows"],
            serde_json::json!([[0, 2, 1], [1, 1, 4], [1, 2, 0], [3, 3, 2]])
        );
        assert!(parsed.get("sweep").is_none());
        // The page reads these by column name; the subject is a build at its level.
        let survival = &parsed["stats"]["survival"];
        assert_eq!(survival["subjects"], serde_json::json!(["pit fighter @10"]));
        assert_eq!(
            survival["hazard"]["rows"][1],
            serde_json::json!([0, 0, 2, 2, 1, 0.5, 0.0945, 0.9055])
        );
        assert_eq!(survival["km"]["rows"][1][6], serde_json::json!(0.5));
        assert_eq!(
            survival["incidence"]["columns"].as_array().unwrap().len(),
            5
        );
        assert_eq!(survival["ratio"]["columns"][3], "ratio");
    }

    #[test]
    fn a_twin_is_a_frozen_floors_row_and_a_growth_cell_only() {
        let dive = Dive {
            name: "Caves".to_string(),
            dungeon: "Caves".to_string(),
            phase: None,
            floors: 2,
        };
        let run = |ended| DiveRun {
            start: Default::default(),
            floors: vec![floor(3, None, &[(2, 2)]), floor(4, None, &[(1, 4)])],
            ended,
        };
        let mut twin = run(End::Died);
        twin.floors[1] = floor(4, Some("goblin"), &[(1, 6)]);
        let rows = vec![DiveRow {
            twins: vec![twin],
            build: "pit fighter".to_string(),
            tier: game::balance::Tier::Naive,
            level: game::balance::Level::Start,
            dive,
            runs: vec![run(End::Depth)],
        }];
        let parsed: serde_json::Value = serde_json::from_str(&json(&rows, None)).unwrap();
        let floors = parsed["floors"]["rows"].as_array().unwrap();
        assert_eq!(floors.len(), 4);
        // The twin's last floor: frozen, died (2), its cause kept out of `causes`.
        assert_eq!(floors[3][15], 1);
        assert_eq!(floors[3][13], 2);
        assert_eq!(floors[3][14], -1);
        assert_eq!(parsed["causes"], serde_json::json!([]));
        // Only the learning run's fights and checkpoints.
        assert_eq!(parsed["fights"]["rows"].as_array().unwrap().len(), 2);
        assert_eq!(
            parsed["stats"]["survival"]["hazard"]["rows"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let cells = parsed["stats"]["growth"]["cells"].as_array().unwrap();
        assert_eq!(cells.len(), 1);
        let cell = &cells[0];
        assert_eq!(cell["subject"], 0);
        assert_eq!(cell["n"], 1);
        // Pressure 2/20 then 4/20 learning, 2/20 then 6/20 for the twin.
        assert_eq!(cell["learning"][1][0], serde_json::json!(0.2));
        assert_eq!(cell["twin"][1][0], serde_json::json!(0.3));
        assert_eq!(cell["level"], serde_json::json!([null, null]));
    }

    #[test]
    fn the_sweep_is_a_table_with_levels_and_xp() {
        let sweep = Sweep {
            own: vec![("pit fighter".into(), 5)],
            levels: vec![1, 2],
            xp: vec![("pit fighter".into(), vec![10, 30])],
            tiers: Vec::new(),
            cells: vec![crate::sweep::Cell {
                build: "pit fighter".into(),
                scenario: "near".into(),
                level: 2,
                window: crate::SUSTAINED,
                n: 3,
                mean: 1.5,
                sd: 0.25,
                p: [1.0, 1.25, 1.5, 1.75, 2.0],
                taken_mean: 0.5,
                taken_p90: 0.75,
            }],
        };
        let parsed: serde_json::Value = serde_json::from_str(&json(&[], Some(&sweep))).unwrap();
        assert_eq!(parsed["scenarios"], serde_json::json!(["near"]));
        assert_eq!(parsed["sweep"]["levels"], serde_json::json!([1, 2]));
        assert_eq!(
            parsed["sweep"]["xp"]["pit fighter"],
            serde_json::json!([10, 30])
        );
        assert_eq!(
            parsed["sweep"]["rows"],
            serde_json::json!([[
                0, 0, 2, 1, 3, 1500, 250, 1000, 1250, 1500, 1750, 2000, 500, 750
            ]])
        );
    }
}
