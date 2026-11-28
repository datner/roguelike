//! `bench/raw.json`, the report run's raw rows (docs/plans/balance-stats.md, Decisions): columnar,
//! each table a list of column names and rows of integers over string dictionaries, so the file
//! stays small and the page can slice it without parsing objects. Hand-written like `report.json`.

use std::fmt::Write as _;

use game::balance::End;

use crate::floors::DiveRow;
use crate::text;

/// The doll sweep's cells (slice 4 of the plan fills it; until then the file has no `sweep`).
#[derive(Debug, Clone, Default)]
pub struct Sweep {}

const FLOOR_COLUMNS: [&str; 15] = [
    "build", "level", "dive", "seed", "floor", "xp", "turns", "keys", "hp_lost", "hp_left",
    "hp_low", "fights", "rested", "end", "cause",
];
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

/// One row per floor each run played (a run's rows stop at the floor it ended on), and one fight
/// row per fight, pointing at its floor row. `xp` is the build's XP at the floor's end: what it
/// began the dive with plus all it gained. `end` is 0 on a floor the run went on from, then 1
/// depth, 2 died, 3 stuck, 4 bottom; `cause` indexes `causes` (-1 for none). `level` is the
/// level the build was dressed at, 0 for the build as written (`Level::number`).
pub fn json(dives: &[DiveRow], sweep: Option<&Sweep>) -> String {
    let (mut builds, mut causes, mut names) = (Dict::default(), Dict::default(), Dict::default());
    let mut floors: Vec<Vec<i64>> = Vec::new();
    let mut fights: Vec<Vec<i64>> = Vec::new();
    for row in dives {
        let build = builds.id(&row.build);
        let dive = names.id(&row.dive.name);
        let level = i64::from(row.level.number());
        for (seed, run) in row.runs.iter().enumerate() {
            let mut xp = i64::from(run.start.values().sum::<u32>());
            for (at, floor) in run.floors.iter().enumerate() {
                xp += i64::from(floor.xp_total());
                let last = at + 1 == run.floors.len();
                let end = match (last, run.ended) {
                    (false, _) => 0,
                    (true, End::Depth) => 1,
                    (true, End::Died) => 2,
                    (true, End::Stuck) => 3,
                    (true, End::Bottom) => 4,
                };
                let cause = match &floor.died_to {
                    Some(cause) if last && run.ended == End::Died => causes.id(cause),
                    _ => -1,
                };
                for fight in &floor.fights {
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
                ]);
            }
        }
    }
    let mut out = format!(
        "{{\"version\":1,\"builds\":{},\"causes\":{},\"dives\":{},\"scenarios\":[],\n\"floors\":{},\n\"fights\":{}",
        builds.json(),
        causes.json(),
        names.json(),
        table(&FLOOR_COLUMNS, &floors),
        table(&FIGHT_COLUMNS, &fights),
    );
    // The sweep's table joins here in slice 4.
    let _ = sweep;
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
            build: "pit fighter".to_string(),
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
        assert_eq!(parsed["floors"]["columns"].as_array().unwrap().len(), 15);
        assert_eq!(
            parsed["floors"]["rows"],
            serde_json::json!([
                [0, 10, 0, 0, 1, 15, 6, 3, 4, 6, 3, 1, 1, 0, -1],
                [0, 10, 0, 0, 2, 25, 8, 4, 4, 0, 0, 2, 1, 2, 0],
                [0, 10, 0, 1, 1, 10, 6, 3, 4, 6, 3, 0, 1, 0, -1],
                [0, 10, 0, 1, 2, 20, 10, 5, 4, 6, 3, 1, 1, 1, -1],
            ])
        );
        assert_eq!(
            parsed["fights"]["rows"],
            serde_json::json!([[0, 2, 1], [1, 1, 4], [1, 2, 0], [3, 3, 2]])
        );
        assert!(parsed.get("sweep").is_none());
    }
}
