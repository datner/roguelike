//! `cargo rq <command> [args]`: queries over the RON content (docs/plans/rq.md).

use rq::index::{Entry, Index};
use rq::resolve;
use rq::search;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: rq [--fixtures] <command> [args]
  names [GROUP]            the groups, or a group's keys
  show NAME... [--range]   the entries, numbered; --range prints `path offset=N limit=M`
  find TEXT                strings and comments containing TEXT, case-insensitive
  refs NAME                data strings equal to NAME, then Rust literals `\"NAME\"`
  twin [NAME...]           entries that differ between data and fixtures/data
  show NAME... --resolved  an entity's chain and parts, each with the file:line that wrote it
  tree [NAME]              the inheritance tree, or one entity's ancestors and descendants
  has PART [--written]     entities with the part (resolved; --written: only where written)
  values PART.FIELD        the field per entity, sorted, `-` where the part lacks it
  fields PART              the fields written in every use of the part";

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let fixtures = take_flag(&mut args, "--fixtures");
    let range = take_flag(&mut args, "--range");
    let resolved = take_flag(&mut args, "--resolved");
    let written = take_flag(&mut args, "--written");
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
        "show" if !args.is_empty() && resolved && !range => show_resolved(&index, &args),
        "show" if !args.is_empty() && !resolved => show(&index, &args, range),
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
        "tree" if args.len() <= 1 => lines(resolve::tree(&index, args.first().map(String::as_str))),
        "has" if args.len() == 1 => {
            let out = resolve::has(&index, &args[0], written);
            if out.is_empty() {
                eprintln!("no entity has `{}`", args[0]);
                return ExitCode::from(1);
            }
            out.iter().for_each(|l| println!("{l}"));
            ExitCode::SUCCESS
        }
        "values" if args.len() == 1 => match resolve::values(&index, &args[0]) {
            Ok(out) => {
                out.iter().for_each(|l| println!("{l}"));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(2)
            }
        },
        "fields" if args.len() == 1 => {
            let out = resolve::fields(&index, &args[0]);
            if out.is_empty() {
                eprintln!("no entity uses `{}`", args[0]);
                return ExitCode::from(1);
            }
            out.iter().for_each(|l| println!("{l}"));
            ExitCode::SUCCESS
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

fn lines(r: Result<Vec<String>, Vec<String>>) -> ExitCode {
    match r {
        Ok(out) => {
            out.iter().for_each(|l| println!("{l}"));
            ExitCode::SUCCESS
        }
        Err(near) => {
            eprintln!("no entity by that name; nearest: {}", near.join(", "));
            ExitCode::from(1)
        }
    }
}

fn show_resolved(index: &Index, names: &[String]) -> ExitCode {
    let mut missed = false;
    for name in names {
        match resolve::show_name(index, name) {
            Ok(out) => out.iter().for_each(|l| println!("{l}")),
            Err(near) => {
                missed = true;
                eprintln!("no entity `{name}`; nearest: {}", near.join(", "));
            }
        }
    }
    ExitCode::from(u8::from(missed))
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
