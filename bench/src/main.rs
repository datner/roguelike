//! Balance bench entry point, run as `cargo balance` (docs/plans/bench-cli.md). With no mode it
//! runs everything and rewrites `bench/report.md` and `bench/report.json`, then says what moved;
//! `--check` compares instead and fails if anything moved; `--print` prints; `--full --page FILE`
//! writes the readable page (`bench/page.html` filled in with the raw rows and statistics of the
//! report run it just made, and what moved since the committed JSON); `--calibrate [FILE]` reads a `playtime.csv` (the gui's, by default) and prints keypresses an
//! hour. `--seeds N` sets the doll and the dive seeds alike; `--build`, `--scenario`, `--dive`
//! (each repeatable), `--dolls` and `--dives` narrow a run. A run unlike the committed one
//! (narrowed, or other seeds) only prints.
//!
//! Plain `cargo balance` is the indicator run (~20 s): run it after changing numbers. `--full` is
//! the report run, only for a balance report (`/balance-report`), never as a check: the dives at
//! `full_seeds` (`bench/dives.ron`), each also played by its frozen twin (no `Learner`; twice the
//! dives, ~7 min in all), written as `bench/raw.json` (gitignored), no `report.*`.
//! It refuses `--check`; narrowed, it prints the rows instead. Off a terminal, stderr carries a
//! plain progress line at every 10% of each part.
//!
//! The indicator run also plays the lineage bot (`lineage.rs`, the report's Lineage section);
//! `--lineage` plays it alone and prints only that section.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("bench: {err}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Mode {
    Write,
    Check,
    Print,
    Page(String),
}

fn run() -> Result<(), String> {
    let mut seeds = None;
    let mut mode = Mode::Write;
    let mut full = false;
    let mut lineage = false;
    let mut only = bench::Narrow::default();
    let mut args = std::env::args().skip(1).peekable();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} takes a value"));
        match arg.as_str() {
            "--build" => only.builds.push(value()?),
            "--scenario" => only.scenarios.push(value()?),
            "--dive" => only.dives.push(value()?),
            "--dolls" => only.part = Some(bench::Part::Dolls),
            "--dives" => only.part = Some(bench::Part::Dives),
            "--seeds" => {
                seeds = Some(value()?.parse().map_err(|_| "--seeds takes a number")?);
            }
            "--full" => full = true,
            "--lineage" => lineage = true,
            "--check" => mode = Mode::Check,
            "--print" => mode = Mode::Print,
            "--page" => mode = Mode::Page(value()?),
            // Reads play time instead of running the bench.
            "--calibrate" => {
                let path = match args.next_if(|next| !next.starts_with("--")) {
                    Some(path) => PathBuf::from(path),
                    None => front::saves::default_dir()
                        .ok_or("no home directory: name the playtime.csv")?
                        .join("playtime.csv"),
                };
                let text = std::fs::read_to_string(&path)
                    .map_err(|err| format!("{}: {err}", path.display()))?;
                print!("{}", bench::calibrate::calibrate(&text));
                return Ok(());
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    if full && mode == Mode::Check {
        return Err("--full is not a check".into());
    }
    if !full && matches!(mode, Mode::Page(_)) {
        return Err("--page draws the report run's raw rows: add --full".into());
    }
    // Only a run like the committed one may stand for it or be compared with it.
    let comparable = only.is_full() && seeds.is_none();
    if !comparable && matches!(mode, Mode::Check | Mode::Page(_)) {
        return Err("--check and --page need the full run: drop narrowing and --seeds".into());
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let blueprints =
        game::assembly::content::load(&root.join("../data")).map_err(|err| err.to_string())?;
    let bench = bench::narrow(bench::load(root)?, &only)?;
    if lineage {
        let seeds = seeds.unwrap_or(bench::lineage::SEEDS);
        let rows = bench::lineage::measure(&blueprints, &bench, seeds)?;
        let mut out = String::new();
        bench::lineage::report(&mut out, &rows, seeds, &bench.targets.lineage);
        print!("{out}");
        return Ok(());
    }
    if full {
        // The report run: the dives at `full_seeds`, raw rows out; no doll rows or headlines yet.
        let dives = if only.part == Some(bench::Part::Dolls) {
            Vec::new()
        } else {
            let seeds = seeds.unwrap_or(bench.dives.full_seeds);
            bench::measure_dives(&blueprints, &bench, seeds, true)?
        };
        let sweep = if only.part == Some(bench::Part::Dives) {
            None
        } else {
            let mut bench = bench.clone();
            bench.levels.sweep_seeds = seeds.unwrap_or(bench.levels.sweep_seeds);
            Some(bench::sweep::sweep(&blueprints, &bench)?)
        };
        let raw = bench::raw::json(&dives, sweep.as_ref());
        if !only.is_full() || mode == Mode::Print {
            print!("{raw}");
            return Ok(());
        }
        let path = root.join("raw.json");
        std::fs::write(&path, &raw).map_err(|err| format!("{}: {err}", path.display()))?;
        eprintln!("wrote {} ({} bytes)", path.display(), raw.len());
        if let Mode::Page(out) = &mode {
            // The page's other panels draw the indicator run's numbers; the raw rows are the report run's.
            let rows = bench::measure(&blueprints, &bench, bench::SEEDS)?;
            let indicator = bench::measure_dives(&blueprints, &bench, bench.dives.seeds, false)?;
            let numbers = bench::json(&blueprints, &bench, &rows, &indicator, bench::SEEDS);
            let template = std::fs::read_to_string(root.join("page.html"))
                .map_err(|err| format!("page.html: {err}"))?;
            let page = bench::page(&template, &numbers, committed_json().as_deref(), &raw);
            std::fs::write(out, page).map_err(|err| format!("{out}: {err}"))?;
        }
        return Ok(());
    }
    // `--seeds` sets both, for a quick look; else each its own default.
    let dive_seeds = seeds.unwrap_or(bench.dives.seeds);
    let seeds = seeds.unwrap_or(bench::SEEDS);
    let rows = bench::measure(&blueprints, &bench, seeds)?;
    let dives = bench::measure_dives(&blueprints, &bench, dive_seeds, false)?;
    let write = |path: &Path, text: &str| {
        std::fs::write(path, text).map_err(|err| format!("{}: {err}", path.display()))
    };
    let read = |path: &Path| {
        std::fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))
    };
    let mut report = bench::report(&blueprints, &bench, &rows, &dives, (seeds, dive_seeds));
    // A narrowed run has no lineages: `--lineage` prints them alone.
    if only.is_full() {
        let seeds = bench::lineage::SEEDS;
        let lives = bench::lineage::measure(&blueprints, &bench, seeds)?;
        bench::lineage::report(&mut report, &lives, seeds, &bench.targets.lineage);
    }
    let numbers = || bench::json(&blueprints, &bench, &rows, &dives, seeds);
    let committed = root.join("report.md");
    if !comparable || mode == Mode::Print {
        print!("{report}");
        return Ok(());
    }
    let off = bench::misses(&dives, &bench.targets).len();
    eprintln!("{off} numbers off target (the report's Off target)");
    // No committed report yet: nothing to compare with.
    let changes = read(&committed)
        .map(|old| (old != report, bench::moved::moved(&old, &report)))
        .unwrap_or((true, Vec::new()));
    match mode {
        Mode::Check => {
            let (differs, changes) = changes;
            if !differs {
                eprintln!("nothing moved against bench/report.md");
                return Ok(());
            }
            if changes.is_empty() {
                eprintln!("no row moved; the report's other text changed");
            } else {
                eprint!("{}", bench::moved::summary(&changes));
            }
            Err("balance moved: run `cargo balance` and commit bench/report.md and .json with the change".into())
        }
        // Refused above: the page draws the report run's raw rows.
        Mode::Page(_) => Err("--page draws the report run's raw rows: add --full".into()),
        Mode::Write | Mode::Print => {
            eprint!("{}", bench::moved::summary(&changes.1));
            write(&committed, &report)?;
            write(&root.join("report.json"), &numbers())
        }
    }
}

/// The committed `bench/report.json`, for the page's "what moved"; `None` outside a repository or
/// before the first commit of it.
fn committed_json() -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["show", "HEAD:bench/report.json"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
