//! `cargo rq <command> [args]`: queries over the RON content (docs/plans/rq.md).

use rq::index::{Entry, Index};
use rq::search;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: rq [--fixtures] <command> [args]
  names [GROUP]            the groups, or a group's keys
  show NAME... [--range]   the entries, numbered; --range prints `path offset=N limit=M`
  find TEXT                strings and comments containing TEXT, case-insensitive
  refs NAME                data strings equal to NAME, then Rust literals `\"NAME\"`
  twin [NAME...]           entries that differ between data and fixtures/data";

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let fixtures = take_flag(&mut args, "--fixtures");
    let range = take_flag(&mut args, "--range");
    let root = Path::new(if fixtures { "fixtures/data" } else { "data" });
    if args.is_empty() {
        return usage();
    }
    let command = args.remove(0);
    if args.iter().any(|a| a.starts_with("--")) {
        return usage();
    }
    let index = Index::load(root);
    for (path, e) in &index.errors {
        eprintln!("{}: {e}", path.display());
    }
    match command.as_str() {
        "names" if args.len() <= 1 && !range => names(&index, args.first()),
        "show" if !args.is_empty() => show(&index, &args, range),
        "find" if args.len() == 1 && !range => print_lines(search::find(&index, &args[0])),
        "refs" if args.len() == 1 && !range => {
            let roots: Vec<&Path> = search::RUST_DIRS.iter().map(Path::new).collect();
            print_lines(search::refs(&index, &args[0], &roots))
        }
        "twin" if !range => {
            let data = Index::load(Path::new("data"));
            let fixtures = Index::load(Path::new("fixtures/data"));
            for (path, e) in &fixtures.errors {
                eprintln!("{}: {e}", path.display());
            }
            print_lines(search::twin(&data, &fixtures, &args))
        }
        _ => usage(),
    }
}

/// Prints the hits; no hit is exit 1, so a script can tell.
fn print_lines(lines: Vec<String>) -> ExitCode {
    for l in &lines {
        println!("{l}");
    }
    ExitCode::from(u8::from(lines.is_empty()))
}

fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    let before = args.len();
    args.retain(|a| a != flag);
    args.len() != before
}

fn names(index: &Index, group: Option<&String>) -> ExitCode {
    let Some(group) = group else {
        for (g, n) in index.groups() {
            println!("{g} ({n})");
        }
        return ExitCode::SUCCESS;
    };
    let keys: Vec<&str> = index
        .entries
        .iter()
        .filter(|e| e.group == *group)
        .map(|e| e.key.as_str())
        .collect();
    if keys.is_empty() {
        eprintln!("no group `{group}`; groups:");
        for (g, _) in index.groups() {
            eprintln!("  {g}");
        }
        return ExitCode::from(1);
    }
    for k in keys {
        println!("{k}");
    }
    ExitCode::SUCCESS
}

fn show(index: &Index, names: &[String], range: bool) -> ExitCode {
    let mut missed = false;
    for name in names {
        match index.lookup(name) {
            Ok(hits) => hits.into_iter().for_each(|e| print_entry(e, range)),
            Err(near) => {
                missed = true;
                eprintln!("no entry `{name}`; nearest: {}", near.join(", "));
            }
        }
    }
    ExitCode::from(u8::from(missed))
}

fn print_entry(e: &Entry, range: bool) {
    let (a, b) = e.span;
    if range {
        println!("{} offset={a} limit={}", e.path.display(), b - a + 1);
        return;
    }
    println!("{}:{a}", e.path.display());
    let Ok(src) = std::fs::read_to_string(&e.path) else {
        return;
    };
    for (i, line) in src.lines().enumerate().skip(a - 1).take(b - a + 1) {
        println!("{:>5}\t{line}", i + 1);
    }
}
