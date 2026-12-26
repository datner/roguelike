//! Inheritance on `rq`'s own tree, by `game`'s rule (`resolve_one` in `game/src/blueprint.rs`),
//! and the commands built on it: `show --resolved`, `tree`, `has`, `values`, `fields`.
//!
//! The rule is pinned against `game::assembly::content::load` by `rq/tests/resolve.rs`.

use crate::index::{Entry, Index};
use crate::tree::{Kind, Node};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where a printed part is cut.
const CUT: usize = 160;
const GROUP: &str = "entities";

/// One resolved component and where it was written.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    /// The entity whose file wrote it (a parent's, when inherited).
    pub origin: String,
    pub path: PathBuf,
    pub node: Node,
}

impl Part {
    pub fn line(&self) -> usize {
        self.node.span.0
    }
}

/// An `equipment`, `spells` or `techniques` list and where it was written.
#[derive(Clone, Debug)]
pub struct Listed {
    pub items: Vec<String>,
    pub origin: String,
    pub path: PathBuf,
    pub line: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Resolved {
    /// The entity, then its parents up to the root.
    pub chain: Vec<String>,
    pub parts: Vec<Part>,
    pub equipment: Option<Listed>,
    pub spells: Option<Listed>,
    pub techniques: Option<Listed>,
    /// A cycle or a missing parent, as a hit (`path:line message`).
    pub problems: Vec<String>,
}

/// Reads file lines once per run.
#[derive(Default)]
pub struct Sources {
    cache: BTreeMap<PathBuf, Vec<String>>,
}

impl Sources {
    /// The lines `span` covers, comment lines dropped, joined on one line and cut.
    pub fn one_line(&mut self, path: &Path, span: (usize, usize)) -> String {
        let lines = self.cache.entry(path.to_path_buf()).or_insert_with(|| {
            std::fs::read_to_string(path)
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect()
        });
        let text: Vec<&str> = lines
            .iter()
            .skip(span.0.saturating_sub(1))
            .take((span.1 + 1).saturating_sub(span.0))
            .map(|l| l.trim())
            .filter(|l| !l.starts_with("//"))
            .collect();
        cut(text.join(" ").trim_end_matches(',').to_owned())
    }
}

fn cut(s: String) -> String {
    if s.chars().count() <= CUT {
        return s;
    }
    let mut out: String = s.chars().take(CUT).collect();
    out.push('…');
    out
}

fn entities(index: &Index) -> impl Iterator<Item = &Entry> {
    index.entries.iter().filter(|e| e.group == GROUP)
}

fn field<'a>(node: &'a Node, key: &str) -> Option<&'a Node> {
    node.children.iter().find(|c| c.key.as_deref() == Some(key))
}

fn part_name(n: &Node) -> Option<String> {
    match n.kind {
        Kind::Ident => Some(n.text.clone()),
        Kind::Struct | Kind::Tuple => n.name.clone(),
        _ => None,
    }
}

/// Looks through `Some(..)`, which `IMPLICIT_SOME` makes optional.
fn unwrapped(n: &Node) -> Option<&Node> {
    if n.kind == Kind::Tuple && n.name.as_deref() == Some("Some") {
        n.children.first()
    } else {
        Some(n)
    }
}

/// The parent an entity names, with the line it names it on.
fn parent_of(e: &Entry) -> Option<(&str, usize)> {
    let n = unwrapped(field(&e.node, "inherits")?)?;
    (n.kind == Kind::Str).then_some((n.text.as_str(), n.span.0))
}

fn list_of(e: &Entry, key: &str) -> Option<Listed> {
    let n = unwrapped(field(&e.node, key)?)?;
    if n.kind != Kind::List {
        return None; // `None`: absent inherits.
    }
    Some(Listed {
        items: n.children.iter().map(|c| c.text.clone()).collect(),
        origin: e.key.clone(),
        path: e.path.clone(),
        line: n.span.0,
    })
}

/// Caps loops and recursion over content graphs and trees.
const MAX_ITERATIONS: usize = 1_000_000;
const MAX_DEPTH: usize = 64;

fn by_key<'a>(index: &'a Index, key: &str) -> Option<&'a Entry> {
    entities(index).find(|e| e.key == key)
}

/// `entity`'s parts: the parent's, replaced in place by a child's of the same variant, new ones
/// appended; each list absent inherits, present replaces.
pub fn resolve(index: &Index, entity: &Entry) -> Resolved {
    let mut out = Resolved::default();
    let mut walk = vec![entity];
    let mut steps = 0usize;
    while let Some(&last) = walk.last() {
        steps += 1;
        if steps > MAX_ITERATIONS {
            out.problems.push(format!(
                "{}: inheritance chain is too long",
                last.path.display()
            ));
            break;
        }
        out.chain.push(last.key.clone());
        let Some((parent, line)) = parent_of(last) else {
            break;
        };
        let at = format!("{}:{line}", last.path.display());
        if let Some(p) = out.chain.iter().position(|c| c == parent) {
            let mut cycle = out.chain[p..].to_vec();
            cycle.push(parent.to_owned());
            out.problems
                .push(format!("{at} inheritance cycle: {}", cycle.join(" -> ")));
            break;
        }
        match by_key(index, parent) {
            Some(p) => walk.push(p),
            None => {
                out.problems
                    .push(format!("{at} inherits `{parent}`: no such entity"));
                break;
            }
        }
    }
    for e in walk.into_iter().rev() {
        if let Some(components) = field(&e.node, "components") {
            for c in &components.children {
                let Some(name) = part_name(c) else { continue };
                let part = Part {
                    name,
                    origin: e.key.clone(),
                    path: e.path.clone(),
                    node: c.clone(),
                };
                match out.parts.iter_mut().find(|p| p.name == part.name) {
                    Some(slot) => *slot = part,
                    None => out.parts.push(part),
                }
            }
        }
        for (key, slot) in [
            ("equipment", &mut out.equipment),
            ("spells", &mut out.spells),
            ("techniques", &mut out.techniques),
        ] {
            if let Some(l) = list_of(e, key) {
                *slot = Some(l);
            }
        }
    }
    out
}

fn part_line(src: &mut Sources, p: &Part) -> String {
    format!(
        "{}:{}  {}",
        p.path.display(),
        p.line(),
        src.one_line(&p.path, p.node.span)
    )
}

/// Entities a name resolves to; `Err` carries the nearest entity names.
pub fn find_entities<'a>(index: &'a Index, name: &str) -> Result<Vec<&'a Entry>, Vec<String>> {
    if let Ok(hits) = index.lookup(name) {
        let own: Vec<&Entry> = hits.into_iter().filter(|e| e.group == GROUP).collect();
        if !own.is_empty() {
            return Ok(own);
        }
    }
    let lower = name.to_lowercase();
    let mut near: Vec<(usize, String)> = entities(index)
        .map(|e| {
            (
                crate::index::edit_distance(&e.key.to_lowercase(), &lower),
                e.key.clone(),
            )
        })
        .collect();
    near.sort();
    Err(near.into_iter().take(5).map(|(_, k)| k).collect())
}

/// `show --resolved`: the chain, then each part with the file and line it came from.
pub fn show_resolved(index: &Index, entity: &Entry) -> Vec<String> {
    let r = resolve(index, entity);
    let mut src = Sources::default();
    let mut out = vec![format!(
        "{}:{}  {}",
        entity.path.display(),
        entity.span.0,
        r.chain.join(" -> ")
    )];
    out.extend(r.problems.iter().cloned());
    for p in &r.parts {
        out.push(format!("{}  [{}]", part_line(&mut src, p), p.origin));
    }
    for (key, l) in [
        ("equipment", &r.equipment),
        ("spells", &r.spells),
        ("techniques", &r.techniques),
    ] {
        if let Some(l) = l {
            out.push(format!(
                "{}:{}  {key}: [{}]  [{}]",
                l.path.display(),
                l.line,
                l.items.join(", "),
                l.origin
            ));
        }
    }
    out
}

/// `show NAME --resolved` for a fuzzy name.
pub fn show_name(index: &Index, name: &str) -> Result<Vec<String>, Vec<String>> {
    Ok(find_entities(index, name)?
        .into_iter()
        .flat_map(|e| show_resolved(index, e))
        .collect())
}

fn tree_line(index: &Index, e: &Entry, depth: usize) -> String {
    let note = match parent_of(e) {
        Some((p, _)) if by_key(index, p).is_none() => format!("  (missing parent `{p}`)"),
        _ => String::new(),
    };
    format!(
        "{}:{}  {}{}{note}",
        e.path.display(),
        e.span.0,
        "  ".repeat(depth),
        e.key
    )
}

fn descend<'a>(
    index: &Index,
    kids: &BTreeMap<&str, Vec<&'a Entry>>,
    e: &'a Entry,
    depth: usize,
    seen: &mut Vec<&'a str>,
    out: &mut Vec<String>,
) {
    if depth > MAX_DEPTH || out.len() >= MAX_ITERATIONS {
        return;
    }
    seen.push(&e.key);
    out.push(tree_line(index, e, depth));
    for k in kids
        .get(e.key.as_str())
        .into_iter()
        .flatten()
        .take(MAX_ITERATIONS)
    {
        if !seen.contains(&k.key.as_str()) {
            descend(index, kids, k, depth + 1, seen, out);
        }
    }
}

/// `tree`: every entity under its parent; or, with a name, its ancestors and descendants.
pub fn tree(index: &Index, name: Option<&str>) -> Result<Vec<String>, Vec<String>> {
    let mut kids: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
    let mut roots = Vec::new();
    for e in entities(index) {
        match parent_of(e)
            .map(|(p, _)| p)
            .filter(|p| by_key(index, p).is_some())
        {
            Some(p) => kids.entry(p).or_default().push(e),
            None => roots.push(e),
        }
    }
    let mut out = Vec::new();
    let Some(name) = name else {
        let mut seen: Vec<&str> = Vec::new();
        for r in roots {
            descend(index, &kids, r, 0, &mut seen, &mut out);
        }
        // What no root reaches sits on a cycle.
        for e in entities(index) {
            if !seen.contains(&e.key.as_str()) {
                out.extend(resolve(index, e).problems);
                seen.push(&e.key);
            }
        }
        return Ok(out);
    };
    for e in find_entities(index, name)? {
        let r = resolve(index, e);
        out.extend(r.problems.iter().cloned());
        let ancestors = r.chain.len() - 1;
        for (depth, key) in r.chain.iter().skip(1).rev().enumerate() {
            if let Some(a) = by_key(index, key) {
                out.push(tree_line(index, a, depth));
            }
        }
        descend(index, &kids, e, ancestors, &mut Vec::new(), &mut out);
    }
    Ok(out)
}

fn from_note(p: &Part, e: &Entry) -> String {
    if p.origin == e.key {
        String::new()
    } else {
        format!("  (from {})", p.origin)
    }
}

/// `has PART`: each entity with the part, resolved unless `written`, with where it was written.
pub fn has(index: &Index, part: &str, written: bool) -> Vec<String> {
    let mut src = Sources::default();
    let mut out = Vec::new();
    for e in entities(index) {
        let r = resolve(index, e);
        let Some(p) = r.parts.iter().find(|p| p.name == part) else {
            continue;
        };
        if written && p.origin != e.key {
            continue;
        }
        out.push(format!(
            "{}  [{}]{}",
            part_line(&mut src, p),
            e.key,
            from_note(p, e)
        ));
    }
    out
}

fn field_of<'a>(part: &'a Node, name: &str) -> Option<&'a Node> {
    match part.kind {
        Kind::Tuple => part.children.get(name.parse::<usize>().ok()?),
        _ => field(part, name),
    }
}

fn show_value(src: &mut Sources, path: &Path, n: &Node) -> String {
    match n.kind {
        Kind::Str => format!("{:?}", n.text),
        Kind::Num | Kind::Ident | Kind::Char => n.text.clone(),
        _ => {
            let t = src.one_line(path, n.span);
            match n
                .key
                .as_deref()
                .and_then(|k| t.strip_prefix(&format!("{k}:")))
            {
                Some(rest) => rest.trim().to_owned(),
                None => t,
            }
        }
    }
}

/// `values PART.FIELD`: the field per entity, numbers sorted numerically, `-` where absent.
pub fn values(index: &Index, spec: &str) -> Result<Vec<String>, String> {
    let (part, name) = spec
        .split_once('.')
        .ok_or_else(|| format!("`{spec}` is not PART.FIELD"))?;
    let mut src = Sources::default();
    // (rank, number, text, line)
    let mut rows: Vec<(u8, f64, String, String)> = Vec::new();
    for e in entities(index) {
        let r = resolve(index, e);
        let Some(p) = r.parts.iter().find(|p| p.name == part) else {
            continue;
        };
        let (rank, num, value, line) = match field_of(&p.node, name) {
            Some(n) => {
                let num = (n.kind == Kind::Num)
                    .then(|| n.text.replace('_', "").parse::<f64>().ok())
                    .flatten();
                (
                    if num.is_some() { 0 } else { 1 },
                    num.unwrap_or(0.0),
                    show_value(&mut src, &p.path, n),
                    n.span.0,
                )
            }
            None => (2, 0.0, "-".to_owned(), p.line()),
        };
        let text = format!(
            "{}:{line}  {value}  [{}]{}",
            p.path.display(),
            e.key,
            from_note(p, e)
        );
        rows.push((rank, num, value, text));
    }
    rows.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.3.cmp(&b.3))
    });
    Ok(rows.into_iter().map(|r| r.3).collect())
}

/// `fields PART`: the fields written in every use of the part, with counts and one example.
pub fn fields(index: &Index, part: &str) -> Vec<String> {
    let mut uses = 0usize;
    let mut seen: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut src = Sources::default();
    let mut first = None;
    for e in entities(index) {
        let Some(components) = field(&e.node, "components") else {
            continue;
        };
        for c in components
            .children
            .iter()
            .filter(|c| part_name(c).as_deref() == Some(part))
        {
            uses += 1;
            first.get_or_insert_with(|| format!("{}:{}", e.path.display(), c.span.0));
            for (i, f) in c.children.iter().enumerate() {
                let key = f.key.clone().unwrap_or_else(|| i.to_string());
                if !seen.contains_key(&key) {
                    order.push(key.clone());
                    let v = show_value(&mut src, &e.path, f);
                    seen.insert(
                        key.clone(),
                        (0, format!("{}:{}  {v}", e.path.display(), f.span.0)),
                    );
                }
                if let Some(entry) = seen.get_mut(&key) {
                    entry.0 += 1;
                }
            }
        }
    }
    let mut out = Vec::new();
    if let Some(at) = first {
        out.push(format!("{at}  {part}: {uses} uses"));
    }
    for k in order {
        let (n, example) = &seen[&k];
        out.push(format!("{k}  {n}/{uses}  e.g. {example}"));
    }
    out
}
