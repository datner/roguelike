//! Content loads in one phase: each kind of content is a [`Table`] its module
//! owns, a [`Loader`] builds the ones asked for (and what they need) once each
//! from one [`Source`], and only the source touches the disk (ADR 0042).

use std::any::{Any, TypeId};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::de::DeserializeOwned;

use crate::base::blueprint::BlueprintError;
use crate::base::blueprints::ron_options;
use crate::damage_type::DamageTypeTable;

/// Where content comes from. Paths are relative to the content root and
/// `/`-separated (`"entities"`, `"telling/angles.ron"`).
pub trait Source {
    /// The text of the file; `None` when it is absent.
    fn read(&self, path: &str) -> Result<Option<String>, BlueprintError>;
    /// The sorted stems of the `*.ron` files in `dir`; `None` when there is no
    /// such folder.
    fn list(&self, dir: &str) -> Result<Option<Vec<String>>, BlueprintError>;
    /// The directory on disk the content sits in, if any: the one thing a
    /// table may resolve a path against (`tiles.ron`'s atlas image).
    fn root(&self) -> Option<&Path> {
        None
    }
}

/// A directory on disk.
pub struct Dir {
    root: PathBuf,
}

impl Dir {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn path(&self, rel: &str) -> PathBuf {
        rel.split('/')
            .fold(self.root.clone(), |path, part| path.join(part))
    }
}

impl Source for Dir {
    fn root(&self) -> Option<&Path> {
        Some(&self.root)
    }

    fn read(&self, path: &str) -> Result<Option<String>, BlueprintError> {
        let full = self.path(path);
        match std::fs::read_to_string(&full) {
            Ok(text) => Ok(Some(text)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(BlueprintError::Io(full, err)),
        }
    }

    fn list(&self, dir: &str) -> Result<Option<Vec<String>>, BlueprintError> {
        let full = self.path(dir);
        let entries = match std::fs::read_dir(&full) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(BlueprintError::Io(full, err)),
        };
        let mut stems = Vec::new();
        for entry in entries {
            let path = entry
                .map_err(|err| BlueprintError::Io(full.clone(), err))?
                .path();
            if path.extension().is_none_or(|ext| ext != "ron") {
                continue;
            }
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                stems.push(stem.to_string());
            }
        }
        stems.sort();
        Ok(Some(stems))
    }
}

/// Files in memory, by path: for tests and tools that never touch the disk.
#[derive(Default)]
pub struct Files {
    files: BTreeMap<String, String>,
}

impl Files {
    pub fn new<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        Self {
            files: files
                .into_iter()
                .map(|(path, text)| (path.to_string(), text.to_string()))
                .collect(),
        }
    }
}

impl Source for Files {
    fn read(&self, path: &str) -> Result<Option<String>, BlueprintError> {
        Ok(self.files.get(path).cloned())
    }

    fn list(&self, dir: &str) -> Result<Option<Vec<String>>, BlueprintError> {
        let prefix = format!("{}/", dir.trim_end_matches('/'));
        let mut any = false;
        let mut stems = Vec::new();
        for path in self.files.keys() {
            let Some(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            any = true;
            if let Some(stem) = rest.strip_suffix(".ron")
                && !stem.contains('/')
            {
                stems.push(stem.to_string());
            }
        }
        stems.sort();
        Ok(any.then_some(stems))
    }
}

fn parse<T: DeserializeOwned>(path: &str, text: &str) -> Result<T, BlueprintError> {
    ron_options()
        .from_str(text)
        .map_err(|err| BlueprintError::Parse(PathBuf::from(path), Box::new(err)))
}

/// A file that must be there: absent is an `Io` error naming the path.
pub fn required<T: DeserializeOwned>(src: &dyn Source, path: &str) -> Result<T, BlueprintError> {
    match src.read(path)? {
        Some(text) => parse(path, &text),
        None => Err(BlueprintError::Io(
            Path::new(path).to_path_buf(),
            std::io::Error::new(std::io::ErrorKind::NotFound, "no such file"),
        )),
    }
}

/// A file with a default: absent is `None`.
pub fn optional<T: DeserializeOwned>(
    src: &dyn Source,
    path: &str,
) -> Result<Option<T>, BlueprintError> {
    src.read(path)?.map(|text| parse(path, &text)).transpose()
}

/// Every `*.ron` file in a folder, by stem; empty when the folder is absent.
pub fn folder<T: DeserializeOwned>(
    src: &dyn Source,
    dir: &str,
) -> Result<BTreeMap<String, T>, BlueprintError> {
    let mut out = BTreeMap::new();
    for stem in src.list(dir)?.unwrap_or_default() {
        let path = format!("{dir}/{stem}.ron");
        out.insert(stem, required(src, &path)?);
    }
    Ok(out)
}

/// What a table that names damage types needs: the loader builds it inside
/// `damage_type::scoped`.
pub fn after_damage_types() -> Vec<TypeId> {
    vec![TypeId::of::<DamageTypeTable>()]
}

/// One kind of content, owned by the module that reads it.
pub trait Table: Clone + Send + Sync + 'static {
    const NAME: &'static str;

    /// The tables `build` reads from `got` (built with `TypeId::of`).
    fn needs() -> Vec<TypeId> {
        Vec::new()
    }

    fn build(src: &dyn Source, got: &Content) -> Result<Self, BlueprintError>;
}

/// The tables built so far, cloned cheaply. A `BTreeMap` keeps iteration
/// deterministic (ADR 0005).
#[derive(Clone, Default)]
pub struct Content {
    tables: BTreeMap<TypeId, Arc<dyn Any + Send + Sync>>,
}

/// Lists how many tables it holds: the tables are not all `Debug`.
impl std::fmt::Debug for Content {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Content({} tables)", self.tables.len())
    }
}

impl Content {
    /// `T` need not be a `Table` yet: the loader reads `DamageTypeTable` here
    /// before slice 2 makes it one.
    pub fn get<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.tables
            .get(&TypeId::of::<T>())
            .and_then(|table| table.downcast_ref::<T>())
    }

    /// Stores `value` by its type, replacing any earlier one.
    pub fn insert<T: Any + Send + Sync>(&mut self, value: T) {
        self.tables.insert(TypeId::of::<T>(), Arc::new(value));
    }

    pub fn require<T: Table>(&self) -> Result<&T, BlueprintError> {
        self.get::<T>().ok_or(BlueprintError::Missing(T::NAME))
    }
}

type BuildFn = fn(&dyn Source, &Content) -> Result<Arc<dyn Any + Send + Sync>, BlueprintError>;

struct Entry {
    id: TypeId,
    name: &'static str,
    needs: Vec<TypeId>,
    build: BuildFn,
}

/// Collects the tables asked for, adds what they need and builds each once.
#[derive(Default)]
pub struct Loader {
    registered: Vec<Entry>,
    pub wanted: Vec<TypeId>,
}

impl Loader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes `T` known, in registration order (which breaks ordering ties).
    pub fn register<T: Table>(&mut self) -> &mut Self {
        let id = TypeId::of::<T>();
        if !self.registered.iter().any(|entry| entry.id == id) {
            self.registered.push(Entry {
                id,
                name: T::NAME,
                needs: T::needs(),
                build: |src, got| Ok(Arc::new(T::build(src, got)?)),
            });
        }
        self
    }

    pub fn want<T: Table>(&mut self) -> &mut Self {
        self.wanted.push(TypeId::of::<T>());
        self
    }

    /// Builds what was wanted and what it needs, needs first. A need that is
    /// not registered, or a cycle, is `Missing` and refused before any read.
    pub fn load(&self, src: &dyn Source) -> Result<Content, BlueprintError> {
        let order = self.order()?;
        let damage = TypeId::of::<DamageTypeTable>();
        let mut got = Content::default();
        for entry in order {
            let built = if entry.needs.contains(&damage) {
                let table = got
                    .get::<DamageTypeTable>()
                    .ok_or(BlueprintError::Missing(entry.name))?
                    .clone();
                crate::damage_type::scoped(&table, || (entry.build)(src, &got))?
            } else {
                (entry.build)(src, &got)?
            };
            got.tables.insert(entry.id, built);
        }
        Ok(got)
    }

    /// The wanted tables and their needs, each after its needs; ties by
    /// registration order.
    fn order(&self) -> Result<Vec<&Entry>, BlueprintError> {
        let find = |id: &TypeId, by: &'static str| {
            self.registered
                .iter()
                .position(|entry| entry.id == *id)
                .ok_or(BlueprintError::Missing(by))
        };
        let mut include = vec![false; self.registered.len()];
        let mut stack = Vec::new();
        for id in self.wanted.iter().take(crate::MAX_ITERATIONS) {
            stack.push(find(id, "wanted table")?);
        }
        let mut steps = 0usize;
        while let Some(index) = stack.pop() {
            steps += 1;
            if steps > crate::MAX_ITERATIONS {
                return Err(BlueprintError::Missing("a content table"));
            }
            if std::mem::replace(&mut include[index], true) {
                continue;
            }
            let entry = &self.registered[index];
            for need in entry.needs.iter().take(crate::MAX_ITERATIONS) {
                stack.push(find(need, entry.name)?);
            }
        }
        let mut done = vec![false; self.registered.len()];
        let mut order = Vec::new();
        let mut passes = 0usize;
        loop {
            passes += 1;
            if passes > crate::MAX_ITERATIONS {
                return Err(BlueprintError::Missing("a content table"));
            }
            let next = (0..self.registered.len()).find(|&i| {
                include[i]
                    && !done[i]
                    && self.registered[i].needs.iter().all(|need| {
                        self.registered
                            .iter()
                            .position(|entry| entry.id == *need)
                            .is_some_and(|j| done[j])
                    })
            });
            match next {
                Some(i) => {
                    done[i] = true;
                    order.push(&self.registered[i]);
                }
                None => break,
            }
        }
        if let Some(stuck) = (0..self.registered.len()).find(|&i| include[i] && !done[i]) {
            return Err(BlueprintError::Missing(self.registered[stuck].name));
        }
        Ok(order)
    }
}
