//! `find`, `refs` and `twin`: text searches over the entries, and the data/fixtures diff.

use crate::index::{Entry, Index};
use crate::tree::{Comment, Kind, Node};
use std::path::{Path, PathBuf};

/// Caps recursive tree/directory walks and every iterator over dynamic data.
const MAX_ITERATIONS: usize = 1_000_000;
const MAX_DEPTH: usize = 64;

/// The Rust trees `refs` reads for string literals.
pub const RUST_DIRS: [&str; 5] = [
    "game-core/src",
    "game/src",
    "front/src",
    "gui/src",
    "bench/src",
];

/// Calls `f(field_path, node)` on every node under `n`, `n` itself with an empty path.
fn walk<'a>(n: &'a Node, path: &str, depth: usize, f: &mut dyn FnMut(&str, &'a Node)) {
    if depth > MAX_DEPTH {
        return;
    }
    f(path, n);
    let is_map = n.kind == Kind::Map;
    for (i, c) in n.children.iter().take(MAX_ITERATIONS).enumerate() {
        let seg = match (&c.key, is_map) {
            (Some(k), _) => format!("{path}.{k}"),
            (None, true) if i % 2 == 0 => format!("{path}.{{key}}"),
            (None, true) => format!("{path}.{{value}}"),
            (None, false) => format!("{path}[{i}]"),
        };
        walk(c, &seg, depth + 1, f);
    }
}

fn comments(n: &Node) -> impl Iterator<Item = &Comment> {
    n.leading
        .iter()
        .chain(n.trailing.iter())
        .chain(n.dangling.iter())
}

fn hit(e: &Entry, field: &str, line: usize, text: &str) -> String {
    format!(
        "{} {field}\t{}:{line}\t{}",
        e.address,
        e.path.display(),
        text.trim()
    )
}

/// Case-insensitive `text` in strings and comments; one line per hit.
pub fn find(index: &Index, text: &str) -> Vec<String> {
    let needle = text.to_lowercase();
    let mut out = Vec::new();
    for e in index.entries.iter().take(MAX_ITERATIONS) {
        walk(&e.node, "", 0, &mut |field, n| {
            if n.kind == Kind::Str && n.text.to_lowercase().contains(&needle) {
                out.push(hit(e, field, n.span.0, &n.text));
            }
            for c in comments(n) {
                if c.text.to_lowercase().contains(&needle) {
                    out.push(hit(e, field, c.line, &c.text));
                }
            }
        });
    }
    out
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > MAX_DEPTH || out.len() >= MAX_ITERATIONS {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .take(MAX_ITERATIONS)
        .collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            rust_files(&p, out, depth + 1);
        } else if p.extension().is_some_and(|e| e == "rs") {
            out.push(p);
        }
    }
}

/// Data strings equal to `name`, then Rust string literals `"name"` under `rust_roots`.
pub fn refs(index: &Index, name: &str, rust_roots: &[&Path]) -> Vec<String> {
    let mut out = Vec::new();
    for e in index.entries.iter().take(MAX_ITERATIONS) {
        walk(&e.node, "", 0, &mut |field, n| {
            if n.kind == Kind::Str && n.text == name {
                out.push(hit(e, field, n.span.0, &format!("\"{name}\"")));
            }
        });
    }
    let literal = format!("\"{name}\"");
    let mut files = Vec::new();
    for root in rust_roots {
        rust_files(root, &mut files, 0);
    }
    for path in files.into_iter().take(MAX_ITERATIONS) {
        let Ok(src) = std::fs::read_to_string(&path) else {
            continue;
        };
        for (i, line) in src.lines().take(MAX_ITERATIONS).enumerate() {
            if line.contains(&literal) {
                out.push(format!("{}:{}\t{}", path.display(), i + 1, line.trim()));
            }
        }
    }
    out
}

fn source_lines(e: &Entry) -> Vec<String> {
    let (a, b) = e.span;
    std::fs::read_to_string(&e.path)
        .map(|s| {
            s.lines()
                .skip(a - 1)
                .take(b - a + 1)
                .map(|l| l.trim_end().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// Entries whose source differs between `data` and `fixtures`, each as its address and the
/// first differing line of each side. `names` limits it to those keys or addresses.
pub fn twin(data: &Index, fixtures: &Index, names: &[String]) -> Vec<String> {
    let wanted =
        |e: &Entry| names.is_empty() || names.iter().any(|n| *n == e.address || *n == e.key);
    let mut out = Vec::new();
    for e in data.entries.iter().filter(|e| wanted(e)) {
        let Some(f) = fixtures.entries.iter().find(|f| f.address == e.address) else {
            out.push(format!(
                "{}\n  data: present\n  fixtures: missing",
                e.address
            ));
            continue;
        };
        let (a, b) = (source_lines(e), source_lines(f));
        if a == b {
            continue;
        }
        let i = (0..a.len().max(b.len()))
            .find(|&i| a.get(i) != b.get(i))
            .unwrap_or(0);
        let side = |l: &[String], e: &Entry| match l.get(i) {
            Some(t) => format!("{}:{}: {}", e.path.display(), e.span.0 + i, t.trim()),
            None => format!("{}: (ends)", e.path.display()),
        };
        out.push(format!(
            "{}\n  data: {}\n  fixtures: {}",
            e.address,
            side(&a, e),
            side(&b, f)
        ));
    }
    for f in fixtures.entries.iter().filter(|e| wanted(e)) {
        if !data.entries.iter().any(|e| e.address == f.address) {
            out.push(format!(
                "{}\n  data: missing\n  fixtures: present",
                f.address
            ));
        }
    }
    out
}
