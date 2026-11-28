//! Calibration (docs/plans/calibration.md): `playtime.csv`, written by the frontends beside the
//! saves, read back as keypresses per hour, overall and per character, for the owner to set
//! `actions_per_hour` in `bench/targets.ron` by hand.

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Keypresses and seconds, summed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Play {
    keypresses: u64,
    seconds: u64,
}

impl Play {
    fn per_hour(self) -> Option<f64> {
        (self.seconds > 0).then(|| self.keypresses as f64 * 3600.0 / self.seconds as f64)
    }
}

/// The report for `text` (the file's contents): one line overall, then one
/// per character. Lines that don't parse are counted and skipped.
pub fn calibrate(text: &str) -> String {
    if text.starts_with("character,origin,") {
        return floors(text);
    }
    let mut all = Play::default();
    let mut by: BTreeMap<&str, Play> = BTreeMap::new();
    let mut skipped = 0;
    for line in text.lines().skip(1).filter(|line| !line.trim().is_empty()) {
        let fields: Vec<&str> = line.split(',').collect();
        let parsed = match fields.as_slice() {
            [name, keys, secs] => keys
                .trim()
                .parse::<u64>()
                .ok()
                .zip(secs.trim().parse::<u64>().ok())
                .map(|(keypresses, seconds)| {
                    (
                        *name,
                        Play {
                            keypresses,
                            seconds,
                        },
                    )
                }),
            _ => None,
        };
        let Some((name, play)) = parsed else {
            skipped += 1;
            continue;
        };
        for sum in [&mut all, by.entry(name).or_default()] {
            sum.keypresses += play.keypresses;
            sum.seconds += play.seconds;
        }
    }
    let rate = |play: Play| {
        play.per_hour().map_or_else(
            || "no time played".to_string(),
            |rate| format!("{rate:.0} keypresses an hour"),
        )
    };
    let mut out = String::new();
    if by.is_empty() {
        let _ = writeln!(out, "No play recorded yet.");
        return out;
    }
    let hours = all.seconds as f64 / 3600.0;
    let _ = writeln!(
        out,
        "All: {} keypresses in {hours:.1} h: {}",
        all.keypresses,
        rate(all)
    );
    for (name, play) in &by {
        let _ = writeln!(
            out,
            "{name}: {} keypresses: {}",
            play.keypresses,
            rate(*play)
        );
    }
    if skipped > 0 {
        let _ = writeln!(out, "({skipped} lines could not be read)");
    }
    out
}

/// One origin on one dungeon: the owner's floors, as `floors.csv` records them.
#[derive(Debug, Default)]
struct Owner {
    /// Per depth: runs that entered it, deaths on it, keypresses and health lost summed.
    depths: BTreeMap<u32, (u32, u32, u64, u64)>,
}

/// The owner's floors (`floors.csv`, docs/plans/bot-bracket.md) per origin and dungeon: for each
/// depth the runs entering it, the share surviving it with a Wilson 95% interval, and the mean
/// keypresses and health lost on it. A floor left by stairs survived; one with `died_to` did not.
pub fn floors(text: &str) -> String {
    let mut by: BTreeMap<(&str, &str), Owner> = BTreeMap::new();
    let mut skipped = 0;
    for line in text.lines().skip(1).filter(|line| !line.trim().is_empty()) {
        let f: Vec<&str> = line.split(',').collect();
        let parsed = match f.as_slice() {
            [_, origin, dungeon, _, depth, keys, lost, _, died] => depth
                .parse::<u32>()
                .ok()
                .zip(keys.parse::<u64>().ok())
                .zip(lost.parse::<u64>().ok())
                .map(|((depth, keys), lost)| {
                    (*origin, *dungeon, depth, keys, lost, !died.is_empty())
                }),
            _ => None,
        };
        let Some((origin, dungeon, depth, keys, lost, died)) = parsed else {
            skipped += 1;
            continue;
        };
        let at = by
            .entry((origin, dungeon))
            .or_default()
            .depths
            .entry(depth)
            .or_default();
        at.0 += 1;
        at.1 += u32::from(died);
        at.2 += keys;
        at.3 += lost;
    }
    let mut out = String::new();
    if by.is_empty() {
        let _ = writeln!(out, "No floors recorded yet.");
        return out;
    }
    for ((origin, dungeon), owner) in &by {
        let origin = if origin.is_empty() { "(none)" } else { origin };
        let _ = writeln!(out, "{origin} in {dungeon}:");
        for (depth, &(entered, deaths, keys, lost)) in &owner.depths {
            let alive = entered - deaths;
            let (lo, hi) = crate::stats::wilson(alive, entered);
            let n = f64::from(entered);
            let _ = writeln!(
                out,
                "  floor {depth}: {entered} entered, {:.0}% survived ({:.0}-{:.0}%), {:.0} keypresses, {:.1} health lost",
                100.0 * f64::from(alive) / n,
                100.0 * lo,
                100.0 * hi,
                keys as f64 / n,
                lost as f64 / n,
            );
        }
    }
    if skipped > 0 {
        let _ = writeln!(out, "({skipped} lines could not be read)");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floors_file_gives_survival_with_its_interval_per_origin_and_dungeon() {
        let text = "character,origin,dungeon,phase,depth,keypresses,hp_lost,max_hp,died_to\n\
                    a,Wanderer,Caves,Dusk,1,100,4,20,\n\
                    b,Wanderer,Caves,Dusk,1,200,6,20,\n\
                    c,Wanderer,Caves,Dusk,1,300,20,20,rat\n\
                    d,Wanderer,Caves,Dusk,1,400,10,20,\n\
                    bad line\n";
        let out = calibrate(text);
        // 3 of 4 survived: Wilson 95% is 30.1% to 95.4%.
        assert_eq!(
            out,
            "Wanderer in Caves:\n  floor 1: 4 entered, 75% survived (30-95%), 250 keypresses, 10.0 health lost\n\
             (1 lines could not be read)\n"
        );
    }

    #[test]
    fn a_file_gives_its_rate_overall_and_per_character() {
        let text = "character,keypresses,seconds\nana,500,1800\nbo,250,900\nana,bad,line\n";
        assert_eq!(
            calibrate(text),
            "All: 750 keypresses in 0.8 h: 1000 keypresses an hour\n\
             ana: 500 keypresses: 1000 keypresses an hour\n\
             bo: 250 keypresses: 1000 keypresses an hour\n\
             (1 lines could not be read)\n"
        );
    }

    #[test]
    fn an_empty_file_says_so() {
        assert_eq!(
            calibrate("character,keypresses,seconds\n"),
            "No play recorded yet.\n"
        );
    }
}
