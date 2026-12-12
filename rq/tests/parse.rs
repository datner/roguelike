//! Pins that `rq`'s hand parser reads what the game reads, on the real content, and the
//! first commands' output.

use ron::Value;
use ron::extensions::Extensions;
use ron::value::{Map, Number};
use rq::tree::{Kind, Node, parse};
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn ron_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            ron_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "ron") {
            out.push(p);
        }
    }
}

/// The same options as `game`'s `ron_options()` (game/src/blueprint.rs), which is `pub(crate)`.
fn game_options() -> ron::Options {
    ron::Options::default()
        .with_default_extension(Extensions::UNWRAP_VARIANT_NEWTYPES | Extensions::IMPLICIT_SOME)
}

/// A tree with comments and spans dropped, as `ron::Value` shows it.
fn to_value(n: &Node) -> Value {
    match n.kind {
        Kind::Str => Value::String(n.text.clone()),
        Kind::Char => Value::Char(n.text.chars().next().unwrap()),
        Kind::Num => {
            let t = n.text.replace('_', "");
            if let Ok(i) = t.parse::<i64>() {
                Value::Number(Number::from(i))
            } else if let Ok(u) = t.parse::<u64>() {
                Value::Number(Number::from(u))
            } else {
                Value::Number(Number::from(t.parse::<f64>().unwrap()))
            }
        }
        Kind::Ident => match n.text.as_str() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            "None" => Value::Option(None),
            _ => Value::Unit,
        },
        Kind::List | Kind::Tuple if n.name.as_deref() == Some("Some") => {
            Value::Option(Some(Box::new(to_value(&n.children[0]))))
        }
        Kind::Tuple if n.name.is_none() && n.children.is_empty() => Value::Unit,
        Kind::List | Kind::Tuple => Value::Seq(n.children.iter().map(to_value).collect()),
        // `Some(into: .., method: ..)`: an option holding a struct.
        Kind::Struct if n.name.as_deref() == Some("Some") => {
            let mut inner = n.clone();
            inner.name = None;
            Value::Option(Some(Box::new(to_value(&inner))))
        }
        Kind::Struct => {
            let mut m = Map::new();
            for c in &n.children {
                m.insert(Value::String(c.key.clone().unwrap()), to_value(c));
            }
            Value::Map(m)
        }
        Kind::Map => {
            let mut m = Map::new();
            for pair in n.children.chunks(2) {
                m.insert(to_value(&pair[0]), to_value(&pair[1]));
            }
            Value::Map(m)
        }
    }
}

/// `ron::Value` sizes its numbers by what fits (`U8`, `F32`); the tree keeps the text, so
/// both sides are compared with numbers as `f64`.
fn norm(v: Value) -> Value {
    match v {
        Value::Number(n) => Value::Number(Number::from(n.into_f64())),
        Value::Seq(s) => Value::Seq(s.into_iter().map(norm).collect()),
        Value::Option(o) => Value::Option(o.map(|b| Box::new(norm(*b)))),
        Value::Map(m) => {
            let mut out = Map::new();
            for (k, v) in m.into_iter() {
                out.insert(norm(k), norm(v));
            }
            Value::Map(out)
        }
        other => other,
    }
}

#[test]
fn every_file_parses_and_equals_ron_value() {
    let mut files = Vec::new();
    ron_files(&root().join("data"), &mut files);
    ron_files(&root().join("fixtures/data"), &mut files);
    assert!(files.len() > 100, "found {} files", files.len());
    let mut bad = Vec::new();
    for f in files {
        let src = std::fs::read_to_string(&f).unwrap();
        let tree = match parse(&src) {
            Ok(t) => t,
            Err(e) => {
                bad.push(format!("{}: {e}", f.display()));
                continue;
            }
        };
        let want: Value = game_options().from_str(&src).unwrap();
        if norm(to_value(&tree)) != norm(want) {
            bad.push(format!("{}: tree differs from ron::Value", f.display()));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn rq(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_rq"))
        .args(args)
        .current_dir(root())
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn show_prints_the_file_numbered() {
    let (code, out, _) = rq(&["show", "Goblin"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("data/entities/Goblin.ron:1\n"), "{out}");
    assert!(out.contains("    1\t(\n"), "{out}");
    assert!(out.contains("inherits: \"Humanoid\""), "{out}");
}

#[test]
fn show_matches_case_insensitively() {
    let (code, out, _) = rq(&["show", "goblinbrute"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("data/entities/GoblinBrute.ron"), "{out}");
}

#[test]
fn show_miss_names_the_nearest() {
    let (code, _, err) = rq(&["show", "Gobbo"]);
    assert_eq!(code, 1);
    assert!(err.contains("Goblin"), "{err}");
}

#[test]
fn show_a_list_entry_by_address() {
    let (code, out, _) = rq(&["show", "skills/Melee"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("(name: \"Melee\", domain: Martial, weight: 1),"),
        "{out}"
    );
    assert_eq!(out.lines().count(), 2, "{out}");
}

#[test]
fn range_and_usage() {
    let (code, out, _) = rq(&["show", "Goblin", "--range"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("data/entities/Goblin.ron offset=1 limit="),
        "{out}"
    );
    assert_eq!(rq(&["bogus"]).0, 2);
    assert_eq!(rq(&[]).0, 2);
}

#[test]
fn names_lists_the_groups() {
    let (code, out, _) = rq(&["names"]);
    assert_eq!(code, 0);
    assert!(out.contains("entities ("), "{out}");
    assert!(out.contains("skills ("), "{out}");
}
