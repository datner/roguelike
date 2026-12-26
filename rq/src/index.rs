//! The entries of a content tree, each with its address, and the name lookup.

use crate::tree::{Kind, Node, parse};
use std::path::{Path, PathBuf};

const MAX_ITERATIONS: usize = 1_000_000;
const MAX_DEPTH: usize = 64;

/// Directories whose files are one entry each, keyed by file stem (the loader's rule).
const STEM_DIRS: [&str; 3] = ["entities", "vaults", "dungeons"];
/// Fields that name a list file's row, in order.
const KEY_FIELDS: [&str; 5] = ["name", "blueprint", "recipe", "trigger", "id"];

#[derive(Clone, Debug)]
pub struct Entry {
    /// `group/key`; a file that is one entry with no key (a struct root) is just `group`.
    pub address: String,
    pub group: String,
    pub key: String,
    /// The file, as printed (`data/entities/Goblin.ron`).
    pub path: PathBuf,
    /// First and last line, 1-based; comments that lead a list row are not part of it.
    pub span: (usize, usize),
    pub node: Node,
}

pub struct Index {
    pub entries: Vec<Entry>,
    /// Files that failed to parse, with the error.
    pub errors: Vec<(PathBuf, String)>,
}

fn files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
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
            files(&p, out, depth + 1);
        } else if p.extension().is_some_and(|e| e == "ron") {
            out.push(p);
        }
    }
}

/// A row's own lines: its leading comments often head a section, not the row.
fn start_of(n: &Node) -> usize {
    n.span.0
}

fn row_key(row: &Node, index: usize) -> String {
    for f in KEY_FIELDS {
        if let Some(c) = row.children.iter().find(|c| c.key.as_deref() == Some(f))
            && c.kind == Kind::Str
        {
            return c.text.clone();
        }
    }
    format!("#{index}")
}

impl Index {
    /// Reads every `.ron` under `root` (`data` or `fixtures/data`).
    pub fn load(root: &Path) -> Index {
        let mut paths = Vec::new();
        files(root, &mut paths, 0);
        let mut index = Index {
            entries: Vec::new(),
            errors: Vec::new(),
        };
        for path in paths.into_iter().take(MAX_ITERATIONS) {
            let src = match std::fs::read_to_string(&path) {
                Ok(s) => s,
                Err(e) => {
                    index.errors.push((path, e.to_string()));
                    continue;
                }
            };
            let node = match parse(&src) {
                Ok(n) => n,
                Err(e) => {
                    index.errors.push((path, e.to_string()));
                    continue;
                }
            };
            index.add_file(root, path, src.lines().count().max(1), node);
        }
        index
    }

    fn add_file(&mut self, root: &Path, path: PathBuf, lines: usize, node: Node) {
        let rel = path.strip_prefix(root).unwrap_or(&path).with_extension("");
        let parts: Vec<String> = rel
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        let stem = parts.last().cloned().unwrap_or_default();
        if parts.len() == 2 && STEM_DIRS.contains(&parts[0].as_str()) {
            self.push(parts[0].clone(), stem, path, (1, lines), node);
            return;
        }
        // Any other file is a group named by its path (`skills`, `telling/angles`).
        let group = parts.join("/");
        match node.kind {
            Kind::List => {
                for (i, row) in node.children.iter().take(MAX_ITERATIONS).enumerate() {
                    let key = row_key(row, i);
                    let span = (start_of(row), row.span.1);
                    self.push(group.clone(), key, path.clone(), span, row.clone());
                }
            }
            Kind::Map => {
                for pair in node.children.chunks(2).take(MAX_ITERATIONS) {
                    let [k, v] = pair else { continue };
                    let span = (start_of(k), v.span.1);
                    self.push(group.clone(), k.text.clone(), path.clone(), span, v.clone());
                }
            }
            _ => self.push(group, String::new(), path, (1, lines), node),
        }
    }

    fn push(
        &mut self,
        group: String,
        key: String,
        path: PathBuf,
        span: (usize, usize),
        node: Node,
    ) {
        let address = if key.is_empty() {
            group.clone()
        } else {
            format!("{group}/{key}")
        };
        self.entries.push(Entry {
            address,
            group,
            key,
            path,
            span,
            node,
        });
    }

    /// `(group, count)` in file order.
    pub fn groups(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        for e in &self.entries {
            match out.last_mut() {
                Some((g, n)) if *g == e.group => *n += 1,
                _ => out.push((e.group.clone(), 1)),
            }
        }
        out
    }

    /// Resolves a name: exact, then case-insensitive, then substring; the first stage with a
    /// hit wins. `Err` carries the five nearest addresses by edit distance.
    pub fn lookup(&self, name: &str) -> Result<Vec<&Entry>, Vec<String>> {
        let full = name.contains('/');
        let subject = |e: &Entry| {
            if full {
                e.address.clone()
            } else {
                e.key.clone()
            }
        };
        let lower = name.to_lowercase();
        let stages: [&dyn Fn(&str) -> bool; 3] =
            [&|s| s == name, &|s| s.to_lowercase() == lower, &|s| {
                !lower.is_empty() && s.to_lowercase().contains(&lower)
            }];
        for stage in stages {
            let hits: Vec<&Entry> = self.entries.iter().filter(|e| stage(&subject(e))).collect();
            if !hits.is_empty() {
                return Ok(hits);
            }
        }
        let mut scored: Vec<(usize, String)> = self
            .entries
            .iter()
            .map(|e| {
                let s = subject(e);
                (edit_distance(&s.to_lowercase(), &lower), s)
            })
            .filter(|(_, s)| !s.is_empty())
            .collect();
        scored.sort();
        scored.dedup_by(|a, b| a.1 == b.1);
        Err(scored.into_iter().take(5).map(|(_, s)| s).collect())
    }
}

pub fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != *cb);
            cur.push(sub.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}
